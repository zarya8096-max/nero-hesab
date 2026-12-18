use crate::edition::AppEdition;
use crate::error::CoreResult;
use crate::jalali::{current_jalali_month, prev_jalali_months, jalali_to_gregorian};
use crate::models::AppSettings;
use chrono::{Duration, Local, Utc};
use rusqlite::{params, Connection};
use serde_json::json;

pub fn seed_defaults_if_empty(conn: &Connection) -> CoreResult<()> {
    let rate_count: i64 = conn.query_row("SELECT COUNT(*) FROM exchange_rates", [], |r| r.get(0))?;
    if rate_count == 0 {
        let now = Utc::now().to_rfc3339();
        let rates = [
            ("IRT", 1.0, "system"),
            ("IRR", 0.1, "system"),
            ("USD", 82_500.0, "default"),
            ("USDT", 82_800.0, "default"),
            ("EUR", 89_200.0, "default"),
            ("AED", 22_450.0, "default"),
            ("GOLD18", 6_850_000.0, "default"),
            ("COIN", 74_500_000.0, "default"),
        ];
        for (c, r, s) in rates {
            conn.execute(
                "INSERT OR IGNORE INTO exchange_rates (currency, rate_to_irt, updated_at, source) VALUES (?1, ?2, ?3, ?4)",
                params![c, r, now, s],
            )?;
        }
    }

    let cat_count: i64 = conn.query_row("SELECT COUNT(*) FROM categories", [], |r| r.get(0))?;
    if cat_count == 0 {
        seed_categories(conn)?;
    }

    let ai_count: i64 = conn.query_row("SELECT COUNT(*) FROM ai_providers", [], |r| r.get(0))?;
    if ai_count == 0 {
        seed_ai_providers(conn)?;
    } else {
        // Ensure Nero Local AI (127.0.0.1:4790) preset is available for existing installations too
        let now = Utc::now().to_rfc3339();
        conn.execute(
            "INSERT OR IGNORE INTO ai_providers (id, name, provider_type, base_url, api_key, model, is_default, temperature, max_tokens, created_at)
             VALUES ('ai_nero_local', 'نِرو AI محلی (SIMD OCR + Qwen3/VL حسابداری)', 'openai_compat', 'http://127.0.0.1:4790/v1', NULL, 'nero-accounting-auto', 0, 0.15, 3072, ?1)",
            params![now],
        )?;
    }

    let settings_count: i64 = conn.query_row("SELECT COUNT(*) FROM app_settings WHERE key = 'settings'", [], |r| r.get(0))?;
    if settings_count == 0 {
        let s = serde_json::to_string(&AppSettings::default())?;
        conn.execute(
            "INSERT OR IGNORE INTO app_settings (key, value_json) VALUES ('settings', ?1)",
            params![s],
        )?;
    }

    crate::accounting::seed_gl_accounts(conn)?;

    Ok(())
}

pub fn seed_categories(conn: &Connection) -> CoreResult<()> {
    let categories = [
        // Income (everyday + freelance)
        ("cat_inc_salary", "حقوق و دستمزد", "income", "wallet", "#10B981", 0),
        ("cat_inc_freelance", "پروژه فریلنسری", "income", "briefcase", "#10B981", 1),
        ("cat_inc_consulting", "مشاوره و آموزش", "income", "graduation-cap", "#06B6D4", 2),
        ("cat_inc_fx", "درآمد دلاری و ارزی", "income", "globe", "#8B5CF6", 3),
        ("cat_inc_invest", "سود و سرمایه‌گذاری", "income", "trending-up", "#F59E0B", 4),
        ("cat_inc_other", "سایر درآمدها", "income", "plus-circle", "#64748B", 5),
        // Expense (everyday + personal + work)
        ("cat_exp_food", "خوراک و سوپرمارکت", "expense", "coffee", "#F59E0B", 10),
        ("cat_exp_housing", "مسکن، اجاره و قبوض", "expense", "home", "#EC4899", 11),
        ("cat_exp_transport", "حمل‌ونقل و اسنپ", "expense", "car", "#3B82F6", 12),
        ("cat_exp_installment", "قسط و وام", "expense", "landmark", "#F97316", 13),
        ("cat_exp_health", "سلامت و دارو", "expense", "heart-pulse", "#10B981", 14),
        ("cat_exp_shopping", "خرید و پوشاک", "expense", "shopping-bag", "#A855F7", 15),
        ("cat_exp_fun", "کافه، تفریح و سفر", "expense", "plane", "#14B8A6", 16),
        ("cat_exp_tools", "اینترنت و اشتراک‌ها", "expense", "cpu", "#6366F1", 17),
        ("cat_exp_tax", "مالیات و کارمزد", "expense", "receipt", "#EF4444", 18),
        ("cat_exp_other", "سایر هزینه‌ها", "expense", "more-horizontal", "#64748B", 19),
    ];

    for (id, name, kind, icon, color, order) in categories {
        conn.execute(
            "INSERT OR IGNORE INTO categories (id, name, kind, icon, color, is_system, sort_order) VALUES (?1, ?2, ?3, ?4, ?5, 1, ?6)",
            params![id, name, kind, icon, color, order],
        )?;
    }
    Ok(())
}

pub fn seed_ai_providers(conn: &Connection) -> CoreResult<()> {
    let now = Utc::now().to_rfc3339();
    let presets = [
        (
            "ai_nero_local",
            "نِرو AI محلی (SIMD OCR + Qwen3/VL حسابداری — 4790)",
            "openai_compat",
            "http://127.0.0.1:4790/v1",
            None::<&str>,
            "nero-accounting-auto",
            1,
        ),
        (
            "ai_ollama_local",
            "Ollama محلی (مدل متن‌باز رایگان)",
            "ollama",
            "http://127.0.0.1:11434/v1",
            None::<&str>,
            "qwen3:8b",
            0,
        ),
        (
            "ai_lmstudio",
            "LM Studio محلی",
            "lm_studio",
            "http://127.0.0.1:1234/v1",
            None::<&str>,
            "local-model",
            0,
        ),
        (
            "ai_openrouter",
            "OpenRouter (DeepSeek / Qwen / Claude / Gemini)",
            "openrouter",
            "https://openrouter.ai/api/v1",
            None::<&str>,
            "qwen/qwen-2.5-72b-instruct",
            0,
        ),
        (
            "ai_avalai",
            "AvalAI / سرور سازگار با OpenAI",
            "openai_compat",
            "https://api.avalai.ir/v1",
            None::<&str>,
            "gpt-4o-mini",
            0,
        ),
    ];

    for (id, name, ptype, url, key, model, is_def) in presets {
        conn.execute(
            "INSERT OR IGNORE INTO ai_providers (id, name, provider_type, base_url, api_key, model, is_default, temperature, max_tokens, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 0.2, 2048, ?8)",
            params![id, name, ptype, url, key, model, is_def, now],
        )?;
    }
    Ok(())
}

/// Everyday Personal Edition seed data tailored for ordinary Iranian individuals & families (zero freelance jargon!).
pub fn seed_personal_demo_data(conn: &Connection) -> CoreResult<()> {
    seed_defaults_if_empty(conn)?;
    let now = Utc::now().to_rfc3339();
    let today = Local::now().date_naive();
    let cur_jmonth = current_jalali_month();
    let d_ago = |days: i64| (today - Duration::days(days)).format("%Y-%m-%d").to_string();
    let d_ahead = |days: i64| (today + Duration::days(days)).format("%Y-%m-%d").to_string();

    // Everyday Personal Accounts
    let accounts = [
        ("acc_blu", "کارت بلوبانک (خرج روزمره)", "bank_card", "IRT", 18_650_000.0, Some("بلوبانک سامان"), Some("6219-8619-4410-8821"), Some("IR820560611828005412987601"), "sky", "credit-card", 1),
        ("acc_melli", "بانک ملی (حقوق و پس‌انداز)", "bank_card", "IRT", 64_200_000.0, Some("بانک ملی ایران"), Some("6037-9974-2210-3390"), Some("IR420170000000334455667788"), "emerald", "landmark", 0),
        ("acc_saving", "حساب پس‌انداز و روز مبادا", "savings", "IRT", 52_000_000.0, Some("پس‌انداز شخصی"), None, None, "indigo", "piggy-bank", 0),
        ("acc_gold", "پس‌انداز طلای ۱۸ عیار", "savings", "GOLD18", 4.5, Some("طلای شخصی (گرم)"), None, None, "amber", "coins", 0),
        ("acc_cash", "کیف‌پول نقدی", "cash", "IRT", 2_350_000.0, Some("نقدی"), None, None, "rose", "wallet", 0),
    ];
    for (id, name, atype, cur, bal, bank, card, sheba, color, icon, is_def) in accounts {
        conn.execute(
            "INSERT OR REPLACE INTO accounts (id, name, account_type, currency, balance, bank_name, card_number, sheba, color, icon, is_default, is_archived, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, 0, ?12)",
            params![id, name, atype, cur, bal, bank, card, sheba, color, icon, is_def, now],
        )?;
    }

    // Past 4 months personal salary + living costs for clean cashflow charts
    let months = prev_jalali_months(5);
    let mut seq = 1;
    let mut add_tx = |kind: &str, amt: f64, acc: &str, cat: &str, title: &str, dt: &str, src: &str, actor: &str| -> CoreResult<()> {
        let id = format!("tx_per_{:03}", seq);
        seq += 1;
        conn.execute(
            "INSERT OR REPLACE INTO transactions (id, kind, amount, currency, account_id, exchange_rate, category_id, title, tags_json, occurred_at, source, actor_name, created_at)
             VALUES (?1, ?2, ?3, 'IRT', ?4, 1, ?5, ?6, '[]', ?7, ?8, ?9, ?10)",
            params![id, kind, amt, acc, cat, title, dt, src, actor, now],
        )?;
        Ok(())
    };

    let hist = [
        (38_000_000.0, 26_500_000.0),
        (40_500_000.0, 28_200_000.0),
        (39_000_000.0, 25_800_000.0),
        (42_000_000.0, 29_400_000.0),
    ];
    for (idx, &(jy, jm)) in months.iter().take(4).enumerate() {
        let (inc, exp) = hist[idx];
        let (y1, m1, d1) = jalali_to_gregorian(jy, jm, 3);
        let (y2, m2, d2) = jalali_to_gregorian(jy, jm, 12);
        let (y3, m3, d3) = jalali_to_gregorian(jy, jm, 21);
        add_tx("income", inc, "acc_melli", "cat_inc_salary", "حقوق ماهانه", &format!("{:04}-{:02}-{:02}", y1, m1, d1), "human_ui", "کاربر")?;
        add_tx("expense", exp * 0.52, "acc_melli", "cat_exp_housing", "اجاره خانه و قبوض", &format!("{:04}-{:02}-{:02}", y2, m2, d2), "human_ui", "کاربر")?;
        add_tx("expense", exp * 0.48, "acc_blu", "cat_exp_food", "خوراک، سوپرمارکت و خرج روزمره", &format!("{:04}-{:02}-{:02}", y3, m3, d3), "human_ui", "کاربر")?;
    }

    // Current month realistic everyday personal transactions
    let cur_txs: Vec<(&str, f64, &str, &str, &str, String)> = vec![
        ("income", 44_000_000.0, "acc_melli", "cat_inc_salary", "واریز حقوق ماهانه", d_ago(14)),
        ("income", 4_500_000.0, "acc_blu", "cat_inc_other", "پاداش و اضافه‌کاری", d_ago(6)),
        ("expense", 13_500_000.0, "acc_melli", "cat_exp_housing", "اجاره ماهانه خانه", d_ago(13)),
        ("expense", 4_200_000.0, "acc_melli", "cat_exp_installment", "قسط ماهانه وام بانک ملی", d_ago(11)),
        ("expense", 2_450_000.0, "acc_blu", "cat_exp_food", "خرید هفتگی سوپرمارکت و میوه", d_ago(9)),
        ("expense", 680_000.0, "acc_blu", "cat_exp_transport", "اسنپ و بنزین هفته", d_ago(8)),
        ("expense", 1_150_000.0, "acc_blu", "cat_exp_health", "داروخانه و چکاپ", d_ago(7)),
        ("expense", 3_400_000.0, "acc_blu", "cat_exp_shopping", "خرید کفش و لباس پاییزی", d_ago(5)),
        ("expense", 920_000.0, "acc_blu", "cat_exp_fun", "شام و کافه با دوستان", d_ago(4)),
        ("expense", 640_000.0, "acc_blu", "cat_exp_tools", "اینترنت خانه و بسته موبایل", d_ago(3)),
        ("expense", 1_680_000.0, "acc_blu", "cat_exp_food", "خرید مواد غذایی و نانوایی", d_ago(2)),
        ("expense", 390_000.0, "acc_blu", "cat_exp_transport", "کرایه اسنپ و تاکسی", d_ago(1)),
        ("expense", 240_000.0, "acc_blu", "cat_exp_fun", "قهوه و میان‌وعده امروز", d_ago(0)),
    ];
    for (k, amt, acc, cat, title, dt) in cur_txs {
        add_tx(k, amt, acc, cat, title, &dt, "human_ui", "کاربر")?;
    }

    // Personal Budgets
    let budgets = [
        ("bdg_p_food", "cat_exp_food", 7_500_000.0),
        ("bdg_p_trans", "cat_exp_transport", 2_800_000.0),
        ("bdg_p_shop", "cat_exp_shopping", 5_000_000.0),
        ("bdg_p_fun", "cat_exp_fun", 3_500_000.0),
        ("bdg_p_health", "cat_exp_health", 2_500_000.0),
    ];
    for (id, cat, lim) in budgets {
        conn.execute(
            "INSERT OR REPLACE INTO budgets (id, category_id, jalali_month, limit_amount, currency) VALUES (?1, ?2, ?3, ?4, 'IRT')",
            params![id, cat, cur_jmonth, lim],
        )?;
    }

    // Personal Savings Goals
    let goals = [
        ("goal_p_emerg", "صندوق روز مبادا و اضطراری", 100_000_000.0, 52_000_000.0, "IRT", Some(d_ahead(180)), "#10B981", "shield-check", Some("ذخیره امن برای شرایط پیش‌بینی‌نشده")),
        ("goal_p_phone", "خرید گوشی جدید", 48_000_000.0, 31_000_000.0, "IRT", Some(d_ahead(75)), "#6366F1", "smartphone", Some("پس‌انداز ماهانه ۴ میلیون تومان")),
        ("goal_p_trip", "سفر نوروز با خانواده", 35_000_000.0, 21_500_000.0, "IRT", Some(d_ahead(100)), "#F59E0B", "plane", None),
    ];
    for (id, title, target, cur_amt, cur, td, color, icon, notes) in goals {
        conn.execute(
            "INSERT OR REPLACE INTO savings_goals (id, title, target_amount, current_amount, currency, target_date, color, icon, notes, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
            params![id, title, target, cur_amt, cur, td, color, icon, notes, now],
        )?;
    }

    // Personal Installments & Debts
    let debts = [
        ("debt_p_loan", "payable", "بانک ملی (وام ضروری)", "اقساط باقی‌مانده وام ۵۰ میلیونی", 50_000_000.0, 29_000_000.0, "IRT", Some(d_ahead(150)), "partial", Some("ماهی ۴٬۲۰۰٬۰۰۰ تومان قسط")),
        ("debt_p_friend", "receivable", "رضا کاظمی", "قرض دوستانه ماه پیش", 3_500_000.0, 0.0, "IRT", Some(d_ahead(10)), "open", None),
    ];
    for (id, kind, person, title, tot, paid, cur, dd, st, notes) in debts {
        conn.execute(
            "INSERT OR REPLACE INTO debts (id, kind, person_name, title, total_amount, paid_amount, currency, due_date, status, notes, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
            params![id, kind, person, title, tot, paid, cur, dd, st, notes, now],
        )?;
    }

    // Recurring Bills & Installments
    let bills = [
        ("rec_p_rent", "اجاره ماهانه خانه", "expense", 13_500_000.0, "IRT", Some("acc_melli"), Some("cat_exp_housing"), "monthly", 1, d_ahead(5), Some("سررسید اول هر ماه")),
        ("rec_p_loan", "قسط وام بانک ملی", "expense", 4_200_000.0, "IRT", Some("acc_melli"), Some("cat_exp_installment"), "monthly", 10, d_ahead(9), None),
        ("rec_p_net", "اینترنت خانه و موبایل", "expense", 640_000.0, "IRT", Some("acc_blu"), Some("cat_exp_tools"), "monthly", 20, d_ahead(4), None),
        ("rec_p_util", "قبض برق، آب و گاز", "expense", 850_000.0, "IRT", Some("acc_blu"), Some("cat_exp_housing"), "monthly", 25, d_ahead(12), None),
    ];
    for (id, title, kind, amt, cur, aid, cid, freq, dom, next_d, notes) in bills {
        conn.execute(
            "INSERT OR REPLACE INTO recurring_bills (id, title, kind, amount, currency, account_id, category_id, frequency, day_of_month, next_due_date, is_active, notes, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, 1, ?11, ?12)",
            params![id, title, kind, amt, cur, aid, cid, freq, dom, next_d, notes, now],
        )?;
    }

    // Personal Sayad Cheques (Payable & Receivable)
    let p_cheques = [
        ("chq_p_1", "payable", Some("1029384756102938"), "بانک ملی", "فروشگاه لوازم خانگی پارس", 6_500_000.0, "IRT", d_ahead(6), "pending", Some("acc_melli"), Some("قسط سوم خرید ماشین لباسشویی — ثبت در صیاد")),
        ("chq_p_2", "receivable", Some("9988776655443322"), "بانک سامان", "سعید مرادی", 12_000_000.0, "IRT", d_ahead(14), "pending", Some("acc_blu"), Some("بابت فروش گوشی قبلی")),
    ];
    for (id, kind, sayad, bank, party, amt, cur, due, st, acc, notes) in p_cheques {
        conn.execute(
            "INSERT OR REPLACE INTO cheques (id, kind, sayad_id, bank_name, party_name, amount, currency, due_date, status, account_id, notes, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
            params![id, kind, sayad, bank, party, amt, cur, due, st, acc, notes, now],
        )?;
    }

    // Save personal edition settings cleanly
    let mut s = AppSettings::default();
    s.workspace_mode = "personal".to_string();
    s.show_developer_hub = false;
    s.onboarding_completed = true;
    s.api_port = AppEdition::Personal.default_port();
    s.freelancer_name = "کاربر نِرو شخصی".to_string();
    s.freelancer_title = "مدیریت مالی شخصی و خانواده".to_string();
    conn.execute(
        "INSERT INTO app_settings (key, value_json) VALUES ('settings', ?1) ON CONFLICT(key) DO UPDATE SET value_json = excluded.value_json",
        params![serde_json::to_string(&s)?],
    )?;

    conn.execute(
        "INSERT OR REPLACE INTO audit_logs (id, actor_type, actor_name, action, entity_type, summary, created_at)
         VALUES ('aud_p_1', 'system', 'نِرو شخصی', 'workspace.personal_ready', 'system', 'اپلیکیشن نِرو شخصی با داده‌های نمونه آماده شد', ?1)",
        params![now],
    )?;

    Ok(())
}

/// Seeds the right edition demo data if the database has no accounts yet.
pub fn seed_for_edition_if_brand_new(conn: &Connection, edition: AppEdition) -> CoreResult<()> {
    seed_defaults_if_empty(conn)?;
    let acc_count: i64 = conn.query_row("SELECT COUNT(*) FROM accounts", [], |r| r.get(0))?;
    if acc_count > 0 {
        return Ok(());
    }
    match edition {
        AppEdition::Personal => seed_personal_demo_data(conn)?,
        AppEdition::Freelance => seed_demo_data(conn)?,
        AppEdition::Business => seed_business_demo_data(conn)?,
        AppEdition::Corporate => seed_corporate_demo_data(conn)?,
    }
    Ok(())
}

/// Backwards-compatible helper used in legacy code paths.
pub fn seed_demo_data_if_brand_new(conn: &Connection) -> CoreResult<()> {
    seed_for_edition_if_brand_new(conn, AppEdition::Freelance)
}

pub fn seed_demo_data(conn: &Connection) -> CoreResult<()> {
    seed_defaults_if_empty(conn)?;
    let now = Utc::now().to_rfc3339();
    let today = Local::now().date_naive();
    let cur_jmonth = current_jalali_month();

    // 1. Accounts (Iranian Bank Cards + USDT + Cash)
    let accounts = [
        (
            "acc_blu",
            "کارت بلوبانک (روزمره)",
            "bank_card",
            "IRT",
            28_450_000.0,
            Some("بلوبانک سامان"),
            Some("6219-8619-4410-8821"),
            Some("IR820560611828005412987601"),
            "sky",
            "credit-card",
            1,
        ),
        (
            "acc_mellat",
            "بانک ملت (واریز پروژه‌ها)",
            "bank_card",
            "IRT",
            96_800_000.0,
            Some("بانک ملت"),
            Some("6104-3378-9012-4456"),
            Some("IR140120020000008491023456"),
            "rose",
            "landmark",
            0,
        ),
        (
            "acc_saman",
            "پس‌انداز بانک سامان",
            "savings",
            "IRT",
            145_000_000.0,
            Some("بانک سامان"),
            Some("6219-8610-3302-7741"),
            Some("IR910560081180001928374601"),
            "emerald",
            "piggy-bank",
            0,
        ),
        (
            "acc_usdt",
            "کیف‌پول تتر (پروژه‌های بین‌المللی)",
            "crypto",
            "USDT",
            1_850.0,
            Some("TRC20 / TON Wallet"),
            None,
            None,
            "violet",
            "coins",
            0,
        ),
        (
            "acc_cash",
            "صندوق نقدی شخصی",
            "cash",
            "IRT",
            4_200_000.0,
            Some("نقدی"),
            None,
            None,
            "amber",
            "wallet",
            0,
        ),
    ];

    for (id, name, atype, cur, bal, bank, card, sheba, color, icon, is_def) in accounts {
        conn.execute(
            "INSERT OR REPLACE INTO accounts (id, name, account_type, currency, balance, bank_name, card_number, sheba, color, icon, is_default, is_archived, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, 0, ?12)",
            params![id, name, atype, cur, bal, bank, card, sheba, color, icon, is_def, now],
        )?;
    }

    // 2. Freelance Clients
    let clients = [
        ("cli_arta", "سارا محمدی", Some("استودیو معماری آرتا"), Some("sara@arta-arch.ir"), Some("0912-345-6789"), Some("@sara_arta"), Some("کارفرمای خوش‌حساب، پرداخت در ۲ قسط")),
        ("cli_parstech", "مهندس رادین کریمی", Some("شرکت فناوری پارس‌تک"), Some("radin@parstech.io"), Some("0912-880-1122"), Some("@radin_pt"), Some("پروژه‌های مداوم داشبورد و API")),
        ("cli_nava", "امیرحسین مرادی", Some("استارتاپ نوا"), Some("amir@nava.app"), Some("0935-441-9900"), Some("@amir_nava"), Some("مشاوره فنی ساعتی و طراحی رابط")),
        ("cli_novalabs", "Alex Mercer", Some("NovaLabs Europe"), Some("alex@novalabs.dev"), None, Some("@alex_novalabs"), Some("تسویه با تتر USDT در پایان هر اسپرینت")),
    ];
    for (id, name, comp, email, phone, tg, notes) in clients {
        conn.execute(
            "INSERT OR REPLACE INTO clients (id, name, company, email, phone, telegram, notes, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![id, name, comp, email, phone, tg, notes, now],
        )?;
    }

    // 3. Freelance Projects
    let d_ago = |days: i64| (today - Duration::days(days)).format("%Y-%m-%d").to_string();
    let d_ahead = |days: i64| (today + Duration::days(days)).format("%Y-%m-%d").to_string();

    let projects = [
        (
            "prj_arta_web", "cli_arta", "بازطراحی وب‌سایت و پرتفولیو آرتا",
            Some("طراحی UI/UX مدرن با سیستم مدیریت پروژه و گالری سه‌بعدی"),
            "fixed", 65_000_000.0, "IRT", None::<f64>, 0.0, "active", 72,
            d_ago(32), Some(d_ahead(12)), r#"["UI/UX","React","وب‌سایت"]"#,
        ),
        (
            "prj_parstech_dash", "cli_parstech", "پنل تحلیل داده و اتصال ایجنت پارس‌تک",
            Some("توسعه فرانت‌اند React + نمودارهای زنده و اتصال به API هوش مصنوعی"),
            "fixed", 95_000_000.0, "IRT", None::<f64>, 0.0, "review", 90,
            d_ago(48), Some(d_ahead(4)), r#"["داشبورد","AI","TypeScript"]"#,
        ),
        (
            "prj_nava_consult", "cli_nava", "مشاوره معماری و بهینه‌سازی اپ نوا",
            Some("جلسات هفتگی کدریویو و معماری میکروسرویس"),
            "hourly", 24_000_000.0, "IRT", Some(1_200_000.0), 14.5, "active", 60,
            d_ago(20), Some(d_ahead(20)), r#"["مشاوره","ساعتی"]"#,
        ),
        (
            "prj_nova_sdk", "cli_novalabs", "توسعه MCP Server و SDK اختصاصی NovaLabs",
            Some("پیاده‌سازی سرور MCP با Rust و مستندات OpenAPI"),
            "fixed", 1_400.0, "USDT", None::<f64>, 0.0, "completed", 100,
            d_ago(55), Some(d_ago(6)), r#"["Rust","MCP","دلاری"]"#,
        ),
    ];
    for (id, cid, title, desc, ptype, amt, cur, hr, hrs, st, prog, sd, dd, tags) in projects {
        conn.execute(
            "INSERT OR REPLACE INTO projects (id, client_id, title, description, pricing_type, contract_amount, currency, hourly_rate, logged_hours, status, progress, start_date, due_date, tags_json, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15)",
            params![id, cid, title, desc, ptype, amt, cur, hr, hrs, st, prog, sd, dd, tags, now],
        )?;
    }

    // 4. Freelance Invoices
    let inv1_items = json!([
        {"description": "قسط اول طراحی UI/UX وب‌سایت آرتا", "quantity": 1, "unit_price": 35000000, "total": 35000000}
    ]).to_string();
    let inv2_items = json!([
        {"description": "پیاده‌سازی ماژول داشبورد تحلیلی", "quantity": 1, "unit_price": 55000000, "total": 55000000},
        {"description": "اتصال وب‌هوک و مستندسازی API", "quantity": 1, "unit_price": 40000000, "total": 40000000}
    ]).to_string();
    let inv3_items = json!([
        {"description": "مشاوره تخصصی معماری نرم‌افزار (ساعتی)", "quantity": 12, "unit_price": 1200000, "total": 14400000}
    ]).to_string();
    let inv4_items = json!([
        {"description": "Rust MCP Server Implementation & Tests", "quantity": 1, "unit_price": 1400, "total": 1400}
    ]).to_string();

    let payment_note = "کارت بانک ملت: ۶۱۰۴-۳۳۷۸-۹۰۱۲-۴۴۵۶ | به نام آرمان رضایی";
    let invoices = [
        ("inv_001", "NH-1405-001", "cli_arta", Some("prj_arta_web"), "پیش‌پرداخت پروژه وب‌سایت آرتا", "IRT", inv1_items, 35_000_000.0, 0.0, 0.0, 0.0, 35_000_000.0, 35_000_000.0, "paid", d_ago(28), d_ago(20), Some("پرداخت به موقع انجام شد"), Some(payment_note)),
        ("inv_002", "NH-1405-002", "cli_parstech", Some("prj_parstech_dash"), "صورتحساب فاز اصلی پنل پارس‌تک", "IRT", inv2_items, 95_000_000.0, 5_000_000.0, 0.0, 0.0, 90_000_000.0, 45_000_000.0, "partial", d_ago(14), d_ahead(5), Some("۵۰٪ پیش‌پرداخت واریز شده؛ مانده هنگام تحویل نهایی"), Some(payment_note)),
        ("inv_003", "NH-1405-003", "cli_nava", Some("prj_nava_consult"), "صورتحساب مشاوره آبان و آذر نوا", "IRT", inv3_items, 14_400_000.0, 0.0, 0.0, 0.0, 14_400_000.0, 0.0, "sent", d_ago(5), d_ahead(7), Some("گزارش ساعات مشاوره پیوست شد"), Some(payment_note)),
        ("inv_004", "NH-1405-004", "cli_novalabs", Some("prj_nova_sdk"), "NovaLabs MCP Server Final Milestone", "USDT", inv4_items, 1_400.0, 0.0, 0.0, 0.0, 1_400.0, 1_400.0, "paid", d_ago(12), d_ago(5), Some("Paid via USDT TRC20"), Some("TRC20 Wallet")),
    ];
    for (id, num, cid, pid, title, cur, items, sub, disc, tp, ta, tot, paid, st, idate, ddate, notes, pinfo) in invoices {
        conn.execute(
            "INSERT OR REPLACE INTO invoices (id, invoice_number, client_id, project_id, title, currency, items_json, subtotal, discount, tax_percent, tax_amount, total, paid_amount, status, issue_date, due_date, notes, payment_info, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19)",
            params![id, num, cid, pid, title, cur, items, sub, disc, tp, ta, tot, paid, st, idate, ddate, notes, pinfo, now],
        )?;
    }

    // 5. Historical & Current Month Transactions across last 5 Jalali months
    let months = prev_jalali_months(5);
    let mut tx_seq = 1;
    let mut insert_tx = |kind: &str,
                         amount: f64,
                         currency: &str,
                         account_id: &str,
                         category_id: Option<&str>,
                         project_id: Option<&str>,
                         client_id: Option<&str>,
                         invoice_id: Option<&str>,
                         title: &str,
                         occurred_at: &str,
                         source: &str,
                         actor: &str|
     -> CoreResult<()> {
        let id = format!("tx_seed_{:03}", tx_seq);
        tx_seq += 1;
        conn.execute(
            "INSERT OR REPLACE INTO transactions (id, kind, amount, currency, account_id, exchange_rate, category_id, project_id, client_id, invoice_id, title, tags_json, occurred_at, source, actor_name, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, 1, ?6, ?7, ?8, ?9, ?10, '[]', ?11, ?12, ?13, ?14)",
            params![id, kind, amount, currency, account_id, category_id, project_id, client_id, invoice_id, title, occurred_at, source, actor, now],
        )?;
        Ok(())
    };

    // Past 4 months summary entries so cashflow trend chart looks super rich and authentic
    let hist_data = [
        (58_000_000.0, 29_500_000.0, "تسویه پروژه اپلیکیشن فروشگاهی", "اجاره و هزینه‌های ماهانه"),
        (72_000_000.0, 34_200_000.0, "طراحی سیستم دیزاین و مشاوره", "هزینه‌های جاری و خرید تجهیزات"),
        (64_500_000.0, 31_800_000.0, "فاز اول پروژه پارس‌تک و آرتا", "اجاره، خوراک و اشتراک‌های کاری"),
        (88_000_000.0, 38_400_000.0, "درآمد پروژه‌های فریلنسری ماه قبل", "هزینه‌های زندگی و ابزارهای ابری"),
    ];
    for (idx, &(jy, jm)) in months.iter().take(4).enumerate() {
        let (inc, exp, inc_title, exp_title) = hist_data[idx];
        let (gy1, gm1, gd1) = jalali_to_gregorian(jy, jm, 8);
        let (gy2, gm2, gd2) = jalali_to_gregorian(jy, jm, 15);
        let (gy3, gm3, gd3) = jalali_to_gregorian(jy, jm, 22);
        let d1 = format!("{:04}-{:02}-{:02}", gy1, gm1, gd1);
        let d2 = format!("{:04}-{:02}-{:02}", gy2, gm2, gd2);
        let d3 = format!("{:04}-{:02}-{:02}", gy3, gm3, gd3);
        insert_tx("income", inc, "IRT", "acc_mellat", Some("cat_inc_freelance"), None, None, None, inc_title, &d1, "human_ui", "کاربر")?;
        insert_tx("expense", exp * 0.55, "IRT", "acc_blu", Some("cat_exp_housing"), None, None, None, exp_title, &d2, "human_ui", "کاربر")?;
        insert_tx("expense", exp * 0.45, "IRT", "acc_blu", Some("cat_exp_food"), None, None, None, "خوراک، کافه و رفت‌وآمد ماهانه", &d3, "human_ui", "کاربر")?;
    }

    // Current month detailed realistic transactions
    let cur_txs: Vec<(&str, f64, &str, &str, Option<&str>, Option<&str>, Option<&str>, Option<&str>, &str, String, &str, &str)> = vec![
        ("income", 45_000_000.0, "IRT", "acc_mellat", Some("cat_inc_freelance"), Some("prj_parstech_dash"), Some("cli_parstech"), Some("inv_002"), "پیش‌پرداخت پنل تحلیلی پارس‌تک", d_ago(11), "human_ui", "کاربر"),
        ("income", 35_000_000.0, "IRT", "acc_mellat", Some("cat_inc_freelance"), Some("prj_arta_web"), Some("cli_arta"), Some("inv_001"), "قسط اول وب‌سایت استودیو آرتا", d_ago(9), "human_ui", "کاربر"),
        ("income", 450.0, "USDT", "acc_usdt", Some("cat_inc_fx"), Some("prj_nova_sdk"), Some("cli_novalabs"), Some("inv_004"), "بخش دوم تسویه پروژه NovaLabs (تتر)", d_ago(5), "mcp_agent", "Claude Desktop"),
        ("income", 6_500_000.0, "IRT", "acc_blu", Some("cat_inc_consulting"), Some("prj_nava_consult"), Some("cli_nava"), None, "جلسات مشاوره فنی استارتاپ نوا", d_ago(3), "human_ui", "کاربر"),
        ("expense", 18_500_000.0, "IRT", "acc_mellat", Some("cat_exp_housing"), None, None, None, "اجاره ماهانه دفتر کار خانگی", d_ago(10), "recurring", "سیستم خودکار"),
        ("expense", 3_850_000.0, "IRT", "acc_blu", Some("cat_exp_tools"), None, None, None, "شارژ اعتبار API (OpenRouter و سرور Hetzner)", d_ago(8), "ai_copilot", "دستیار هوشمند نِرو"),
        ("expense", 1_450_000.0, "IRT", "acc_blu", Some("cat_exp_food"), None, None, None, "خرید هفتگی سوپرمارکت و میوه", d_ago(7), "human_ui", "کاربر"),
        ("expense", 420_000.0, "IRT", "acc_blu", Some("cat_exp_food"), None, None, None, "قهوه و جلسه کاری با کارفرما در کافه ویونا", d_ago(6), "human_ui", "کاربر"),
        ("expense", 2_200_000.0, "IRT", "acc_blu", Some("cat_exp_health"), None, None, None, "شهریه باشگاه بدنسازی و استخر", d_ago(5), "human_ui", "کاربر"),
        ("expense", 980_000.0, "IRT", "acc_blu", Some("cat_exp_transport"), None, None, None, "هزینه اسنپ و رفت‌وآمد هفته", d_ago(4), "human_ui", "کاربر"),
        ("expense", 4_600_000.0, "IRT", "acc_blu", Some("cat_exp_shopping"), None, None, None, "خرید کیبورد مکانیکال Keychron برای کار", d_ago(3), "human_ui", "کاربر"),
        ("expense", 760_000.0, "IRT", "acc_blu", Some("cat_exp_food"), None, None, None, "ناهار و سفارش غذا", d_ago(2), "human_ui", "کاربر"),
        ("expense", 1_150_000.0, "IRT", "acc_blu", Some("cat_exp_tools"), None, None, None, "تمدید اینترنت فیبر نوری و دامنه", d_ago(1), "human_ui", "کاربر"),
        ("expense", 285_000.0, "IRT", "acc_blu", Some("cat_exp_food"), None, None, None, "اسپرسو و میان‌وعده عصر", d_ago(0), "ai_copilot", "دستیار هوشمند نِرو"),
    ];

    for (k, amt, cur, acc, cat, prj, cli, inv, title, dt, src, act) in cur_txs {
        insert_tx(k, amt, cur, acc, cat, prj, cli, inv, title, &dt, src, act)?;
    }

    // 6. Monthly Budgets (Current Jalali Month)
    let budgets = [
        ("bdg_food", "cat_exp_food", 6_500_000.0),
        ("bdg_tools", "cat_exp_tools", 6_000_000.0),
        ("bdg_transport", "cat_exp_transport", 3_000_000.0),
        ("bdg_shopping", "cat_exp_shopping", 5_500_000.0),
        ("bdg_health", "cat_exp_health", 3_500_000.0),
        ("bdg_fun", "cat_exp_fun", 4_000_000.0),
    ];
    for (id, cat_id, limit) in budgets {
        conn.execute(
            "INSERT OR REPLACE INTO budgets (id, category_id, jalali_month, limit_amount, currency) VALUES (?1, ?2, ?3, ?4, 'IRT')",
            params![id, cat_id, cur_jmonth, limit],
        )?;
    }

    // 7. Savings Goals
    let goals = [
        ("goal_emergency", "صندوق اضطراری ۶ ماهه", 220_000_000.0, 145_000_000.0, "IRT", Some(d_ahead(140)), "#10B981", "shield-check", Some("نگهداری در حساب پس‌انداز سامان")),
        ("goal_macbook", "ارتقا سیستم و مانیتور 4K استودیو", 130_000_000.0, 78_000_000.0, "IRT", Some(d_ahead(90)), "#6366F1", "laptop", Some("برای سرعت بیشتر در پروژه‌های AI")),
        ("goal_travel", "سفر کاری و استراحت بهار", 45_000_000.0, 29_500_000.0, "IRT", Some(d_ahead(105)), "#F59E0B", "plane", Some("برنامه‌ریزی سفر فروردین")),
    ];
    for (id, title, target, current, cur, tdate, color, icon, notes) in goals {
        conn.execute(
            "INSERT OR REPLACE INTO savings_goals (id, title, target_amount, current_amount, currency, target_date, color, icon, notes, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
            params![id, title, target, current, cur, tdate, color, icon, notes, now],
        )?;
    }

    // 8. Debts & Receivables
    let debts = [
        ("debt_1", "receivable", "آژانس دیجیتال سپهر", "باقیمانده طراحی لندینگ پیج پاییز", 12_000_000.0, 4_000_000.0, "IRT", Some(d_ahead(8)), "partial", Some("قول تسویه تا پایان هفته")),
        ("debt_2", "payable", "بانک سامان (وام تجهیزات)", "قسط تسهیلات خرید لپ‌تاپ", 48_000_000.0, 24_000_000.0, "IRT", Some(d_ahead(15)), "partial", Some("۱۲ قسط ماهانه ۴ میلیون تومانی")),
        ("debt_3", "receivable", "پویا کریمی", "سهم مشترک خرید سرور تست", 2_400_000.0, 0.0, "IRT", Some(d_ahead(4)), "open", None),
    ];
    for (id, kind, person, title, total, paid, cur, ddate, st, notes) in debts {
        conn.execute(
            "INSERT OR REPLACE INTO debts (id, kind, person_name, title, total_amount, paid_amount, currency, due_date, status, notes, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
            params![id, kind, person, title, total, paid, cur, ddate, st, notes, now],
        )?;
    }

    // 9. Recurring Bills
    let bills = [
        ("rec_rent", "اجاره ماهانه فضای کار", "expense", 18_500_000.0, "IRT", Some("acc_mellat"), Some("cat_exp_housing"), "monthly", 1, d_ahead(6), Some("واریز اول هر ماه شمسی")),
        ("rec_ai", "اشتراک سرور ابری و OpenRouter", "expense", 35.0, "USDT", Some("acc_usdt"), Some("cat_exp_tools"), "monthly", 15, d_ahead(3), Some("تمدید خودکار سرور و اعتبار API")),
        ("rec_net", "اینترنت فیبر نوری ۱ گیگابیت", "expense", 890_000.0, "IRT", Some("acc_blu"), Some("cat_exp_tools"), "monthly", 25, d_ahead(9), None),
        ("rec_loan", "قسط وام تجهیزات سامان", "expense", 4_000_000.0, "IRT", Some("acc_saman"), Some("cat_exp_other"), "monthly", 10, d_ahead(14), None),
    ];
    for (id, title, kind, amt, cur, aid, cid, freq, dom, next_d, notes) in bills {
        conn.execute(
            "INSERT OR REPLACE INTO recurring_bills (id, title, kind, amount, currency, account_id, category_id, frequency, day_of_month, next_due_date, is_active, notes, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, 1, ?11, ?12)",
            params![id, title, kind, amt, cur, aid, cid, freq, dom, next_d, notes, now],
        )?;
    }

    // 10. Pending Agent Proposals (Human-in-the-Loop Showcase!)
    let prop1_payload = json!({
        "kind": "expense",
        "amount": 1650000.0,
        "account_id": "acc_blu",
        "category_id": "cat_exp_tools",
        "title": "تمدید اشتراک GitHub Copilot و دامنه nero.ir",
        "notes": "استخراج شده از ایمیل رسید خرید توسط ایجنت MCP",
        "tags": ["اشتراک", "خودکار"],
        "occurred_at": today.format("%Y-%m-%d").to_string()
    }).to_string();

    let prop2_payload = json!({
        "invoice_id": "inv_003",
        "account_id": "acc_mellat",
        "amount": 14400000.0,
        "notes": "پیامک واریزی ۱۴٬۴۰۰٬۰۰۰ تومان از استارتاپ نوا شناسایی شد"
    }).to_string();

    conn.execute(
        "INSERT OR REPLACE INTO agent_proposals (id, agent_name, source, action_type, summary_fa, reason, payload_json, estimated_amount_irt, status, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, 'pending', ?9)",
        params![
            "prop_demo_1",
            "Hermes Personal Agent",
            "mcp_agent",
            "record_transaction",
            "ثبت هزینه ۱٬۶۵۰٬۰۰۰ تومان بابت «تمدید اشتراک GitHub Copilot و دامنه nero.ir» از کارت بلوبانک",
            "این رسید از صندوق ایمیل شما خوانده شد و برای حفظ کنترل کامل، منتظر تایید شماست.",
            prop1_payload,
            1_650_000.0,
            now
        ],
    )?;

    conn.execute(
        "INSERT OR REPLACE INTO agent_proposals (id, agent_name, source, action_type, summary_fa, reason, payload_json, estimated_amount_irt, status, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, 'pending', ?9)",
        params![
            "prop_demo_2",
            "Telegram Receipt Bot",
            "rest_api",
            "mark_invoice_paid",
            "ثبت تسویه فاکتور NH-1405-003 (استارتاپ نوا) به مبلغ ۱۴٬۴۰۰٬۰۰۰ تومان و واریز به بانک ملت",
            "مبلغ واریزی جدید با صورتحساب باز استارتاپ نوا مطابقت کامل دارد.",
            prop2_payload,
            14_400_000.0,
            now
        ],
    )?;

    // 10b. Freelance Project Milestones & Corporate Sayad Cheques
    let milestones = [
        ("ms_f_1", "prj_arta_web", "فاز ۱: وایرفریم و دیزاین سیستم", 19_500_000.0, "IRT", Some(d_ago(20)), "paid", 1, Some("پیش‌پرداخت دریافت شد")),
        ("ms_f_2", "prj_arta_web", "فاز ۲: طراحی پنل کاربری و موبایل", 25_500_000.0, "IRT", Some(d_ago(4)), "paid", 2, Some("تسویه شده")),
        ("ms_f_3", "prj_arta_web", "فاز ۳: تحویل نهایی فیگما و هاندآف", 20_000_000.0, "IRT", Some(d_ahead(12)), "in_progress", 3, Some("تحویل پایان ماه")),
        ("ms_f_4", "prj_parstech_dash", "فاز ۱: پیاده‌سازی داشبورد و API", 55_000_000.0, "IRT", Some(d_ago(15)), "paid", 1, None),
        ("ms_f_5", "prj_parstech_dash", "فاز ۲: تحویل نهایی و استقرار", 40_000_000.0, "IRT", Some(d_ahead(4)), "delivered", 2, None),
    ];
    for (id, pid, title, amt, cur, due, st, order, notes) in milestones {
        conn.execute(
            "INSERT OR REPLACE INTO project_milestones (id, project_id, title, amount, currency, due_date, status, sort_order, notes, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
            params![id, pid, title, amt, cur, due, st, order, notes, now],
        )?;
    }

    let f_cheques = [
        ("chq_f_1", "receivable", Some("4455667788990011"), "بانک ملت", "شرکت فناوری آرتا", 20_000_000.0, "IRT", d_ahead(12), "pending", Some("acc_mellat"), Some("چک صیادی بابت فاز پایانی پروژه طراحی")),
    ];
    for (id, kind, sayad, bank, party, amt, cur, due, st, acc, notes) in f_cheques {
        conn.execute(
            "INSERT OR REPLACE INTO cheques (id, kind, sayad_id, bank_name, party_name, amount, currency, due_date, status, account_id, notes, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
            params![id, kind, sayad, bank, party, amt, cur, due, st, acc, notes, now],
        )?;
    }

    let mut fs = AppSettings::default();
    fs.workspace_mode = "freelance".to_string();
    fs.show_developer_hub = true;
    fs.onboarding_completed = true;
    fs.api_port = AppEdition::Freelance.default_port();
    fs.freelancer_name = "آرمان رضایی".to_string();
    fs.freelancer_title = "طراح محصول و توسعه‌دهنده فول‌استک".to_string();
    conn.execute(
        "INSERT INTO app_settings (key, value_json) VALUES ('settings', ?1) ON CONFLICT(key) DO UPDATE SET value_json = excluded.value_json",
        params![serde_json::to_string(&fs)?],
    )?;

    // 11. Initial Audit Log entries
    let logs = [
        ("aud_1", "system", "نِرو حساب", "workspace.initialized", "system", "دیتابیس حسابداری شخصی و فریلنسری با داده‌های نمونه آماده شد"),
        ("aud_2", "agent", "Claude Desktop", "transaction.recorded", "transaction", "ثبت درآمد ۴۵۰ تتر از پروژه NovaLabs از طریق پروتکل MCP"),
        ("aud_3", "agent", "Hermes Personal Agent", "proposal.created", "proposal", "پیشنهاد ثبت هزینه ۱٬۶۵۰٬۰۰۰ تومان در صف تایید انسان قرار گرفت"),
    ];
    for (id, atype, aname, act, etype, sum) in logs {
        conn.execute(
            "INSERT OR REPLACE INTO audit_logs (id, actor_type, actor_name, action, entity_type, summary, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![id, atype, aname, act, etype, sum, now],
        )?;
    }

    Ok(())
}

/// Realistic Iranian Retail Store & Small Business Demo Seed for Nero Business (نِرو بیزینس)!
pub fn seed_business_demo_data(conn: &Connection) -> CoreResult<()> {
    seed_defaults_if_empty(conn)?;
    let now = Utc::now().to_rfc3339();
    let today = Local::now().date_naive();
    let cur_jmonth = current_jalali_month();
    let d_ago = |days: i64| (today - Duration::days(days)).format("%Y-%m-%d").to_string();
    let d_ahead = |days: i64| (today + Duration::days(days)).format("%Y-%m-%d").to_string();

    // 1. Store Bank / POS / Cash / Reserve Accounts
    let accounts = [
        ("acc_pos", "کارتخوان فروشگاه (بانک ملت)", "bank_card", "IRT", 148_500_000.0, Some("بانک ملت"), Some("6104-3378-5510-2201"), Some("IR140120020000008491099881"), "amber", "credit-card", 1),
        ("acc_cash", "صندوق نقدی فروشگاه", "cash", "IRT", 14_200_000.0, Some("صندوق شعبه"), None, None, "emerald", "wallet", 0),
        ("acc_saman_biz", "حساب جاری تجاری (بانک سامان)", "bank_card", "IRT", 265_000_000.0, Some("بانک سامان"), Some("6219-8610-9910-4402"), Some("IR820560611828005412900112"), "indigo", "landmark", 0),
        ("acc_gold_res", "ذخیره طلای کسب‌وکار", "savings", "GOLD18", 12.0, Some("ذخیره ارزشی"), None, None, "rose", "coins", 0),
    ];
    for (id, name, atype, cur, bal, bank, card, sheba, color, icon, is_def) in accounts {
        conn.execute(
            "INSERT OR REPLACE INTO accounts (id, name, account_type, currency, balance, bank_name, card_number, sheba, color, icon, is_default, is_archived, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, 0, ?12)",
            params![id, name, atype, cur, bal, bank, card, sheba, color, icon, is_def, now],
        )?;
    }

    // 2. Inventory Products & Services (10 realistic items, 2 low-stock!)
    let products = [
        ("prd_airpods", "SKU-1001", Some("6260010001"), "ایرپاد پرو نسل ۲ (اورجینال)", "صوتی و هندزفری", "عدد", 9_800_000.0, 12_500_000.0, 14.0, 5.0, 0, 0),
        ("prd_charger", "SKU-1002", Some("6260010002"), "آداپتور فست شارژ ۲۰ وات اصلی", "لوازم جانبی", "عدد", 780_000.0, 1_150_000.0, 42.0, 10.0, 0, 0),
        ("prd_cable", "SKU-1003", Some("6260010003"), "کابل تایپ‌سی بافته‌شده ۲ متری", "لوازم جانبی", "عدد", 240_000.0, 420_000.0, 65.0, 15.0, 0, 0),
        ("prd_powerbank", "SKU-1004", Some("6260010004"), "پاوربانک ۲۰٬۰۰۰ فست‌شارژ", "پاوربانک", "عدد", 1_650_000.0, 2_350_000.0, 3.0, 6.0, 0, 0),
        ("prd_kb", "SKU-1005", Some("6260010005"), "کیبورد مکانیکال بی‌سیم RGB", "جانبی کامپیوتر", "عدد", 3_100_000.0, 4_250_000.0, 9.0, 4.0, 0, 0),
        ("prd_mouse", "SKU-1006", Some("6260010006"), "ماوس ارگونومیک بی‌سیم", "جانبی کامپیوتر", "عدد", 1_150_000.0, 1_690_000.0, 18.0, 5.0, 0, 0),
        ("prd_ssd", "SKU-1007", Some("6260010007"), "هارد SSD اکسترنال ۱ ترابایت", "ذخیره‌سازی", "عدد", 5_400_000.0, 6_850_000.0, 2.0, 5.0, 0, 0),
        ("prd_glass", "SKU-1008", Some("6260010008"), "گلس سرامیکی تمام‌صفحه", "محافظ", "عدد", 85_000.0, 220_000.0, 90.0, 20.0, 0, 0),
        ("prd_case", "SKU-1009", Some("6260010009"), "کاور سیلیکونی مگ‌سیف", "محافظ", "عدد", 210_000.0, 450_000.0, 34.0, 10.0, 0, 0),
        ("prd_service", "SRV-2001", Some("6260010010"), "نصب تخصصی نرم‌افزار و راه‌اندازی", "خدمات فنی", "سرویس", 0.0, 650_000.0, 0.0, 0.0, 0, 1),
    ];
    for (id, sku, bc, name, cat, unit, buy, sell, qty, min_q, vat_ex, is_srv) in products {
        conn.execute(
            "INSERT OR REPLACE INTO products (id, sku, barcode, name, category, unit, buy_price, avg_cost, sell_price, stock_qty, min_stock_alert, vat_exempt, is_service, is_active, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?7, ?8, ?9, ?10, ?11, ?12, 1, ?13, ?13)",
            params![id, sku, bc, name, cat, unit, buy, sell, qty, min_q, vat_ex, is_srv, now],
        )?;
        if is_srv == 0 && qty > 0.0 {
            conn.execute(
                "INSERT OR REPLACE INTO stock_movements (id, product_id, kind, qty_delta, unit_cost, balance_after, ref_type, ref_id, notes, occurred_at, created_at)
                 VALUES (?1, ?2, 'opening', ?3, ?4, ?3, 'product', ?2, 'موجودی اول دوره انبار', ?5, ?6)",
                params![format!("smv_open_{}", id), id, qty, buy, d_ago(20), now],
            )?;
        }
    }

    // 3. Business Parties (Customers & Suppliers)
    let parties = [
        ("pty_c1", "customer", "شرکت فناوری سپهر", Some("سپهر سیستم"), Some("021-88442211"), Some("14005544332"), 120_000_000.0, 18_500_000.0),
        ("pty_c2", "customer", "آرش حسینی (مشتری ثابت)", None, Some("0912-441-8890"), None, 30_000_000.0, 4_250_000.0),
        ("pty_c3", "customer", "کافه و استودیو راد", Some("گروه راد"), Some("0912-772-3310"), None, 50_000_000.0, 0.0),
        ("pty_s1", "supplier", "پخش عمده دیجیتال پارس", Some("پارس تجارت"), Some("021-66778899"), Some("10104433221"), 0.0, -32_000_000.0),
        ("pty_s2", "supplier", "بازرگانی الکترونیک آریا", Some("آریا کالا"), Some("021-66991122"), Some("10109988776"), 0.0, 0.0),
    ];
    for (id, kind, name, comp, phone, nid, clim, bal) in parties {
        conn.execute(
            "INSERT OR REPLACE INTO parties (id, kind, name, company, phone, national_id, credit_limit_irt, balance_irt, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            params![id, kind, name, comp, phone, nid, clim, bal, now],
        )?;
    }

    // 4. Sample Business Invoices (POS Sales + Supplier Purchases) with exact COGS & VAT!
    let s1_items = json!([
        {"product_id":"prd_airpods","sku":"SKU-1001","name":"ایرپاد پرو نسل ۲ (اورجینال)","unit":"عدد","quantity":2,"unit_price":12500000,"cost_price":9800000,"discount":0,"vat_exempt":false,"line_total":25000000,"line_cogs":19600000},
        {"product_id":"prd_charger","sku":"SKU-1002","name":"آداپتور فست شارژ ۲۰ وات اصلی","unit":"عدد","quantity":3,"unit_price":1150000,"cost_price":780000,"discount":0,"vat_exempt":false,"line_total":3450000,"line_cogs":2340000}
    ]);
    let s2_items = json!([
        {"product_id":"prd_ssd","sku":"SKU-1007","name":"هارد SSD اکسترنال ۱ ترابایت","unit":"عدد","quantity":3,"unit_price":6850000,"cost_price":5400000,"discount":550000,"vat_exempt":false,"line_total":20000000,"line_cogs":16200000},
        {"product_id":"prd_kb","sku":"SKU-1005","name":"کیبورد مکانیکال بی‌سیم RGB","unit":"عدد","quantity":2,"unit_price":4250000,"cost_price":3100000,"discount":0,"vat_exempt":false,"line_total":8500000,"line_cogs":6200000}
    ]);
    let s3_items = json!([
        {"product_id":"prd_powerbank","sku":"SKU-1004","name":"پاوربانک ۲۰٬۰۰۰ فست‌شارژ","unit":"عدد","quantity":2,"unit_price":2350000,"cost_price":1650000,"discount":0,"vat_exempt":false,"line_total":4700000,"line_cogs":3300000},
        {"product_id":"prd_cable","sku":"SKU-1003","name":"کابل تایپ‌سی بافته‌شده ۲ متری","unit":"عدد","quantity":4,"unit_price":420000,"cost_price":240000,"discount":0,"vat_exempt":false,"line_total":1680000,"line_cogs":960000},
        {"product_id":"prd_service","sku":"SRV-2001","name":"نصب تخصصی نرم‌افزار و راه‌اندازی","unit":"سرویس","quantity":1,"unit_price":650000,"cost_price":0,"discount":0,"vat_exempt":false,"line_total":650000,"line_cogs":0}
    ]);
    let s4_items = json!([
        {"product_id":"prd_mouse","sku":"SKU-1006","name":"ماوس ارگونومیک بی‌سیم","unit":"عدد","quantity":2,"unit_price":1690000,"cost_price":1150000,"discount":0,"vat_exempt":false,"line_total":3380000,"line_cogs":2300000},
        {"product_id":"prd_glass","sku":"SKU-1008","name":"گلس سرامیکی تمام‌صفحه","unit":"عدد","quantity":5,"unit_price":220000,"cost_price":85000,"discount":0,"vat_exempt":false,"line_total":1100000,"line_cogs":425000}
    ]);
    let p1_items = json!([
        {"product_id":"prd_airpods","sku":"SKU-1001","name":"ایرپاد پرو نسل ۲ (اورجینال)","unit":"عدد","quantity":5,"unit_price":9800000,"cost_price":9800000,"discount":0,"vat_exempt":false,"line_total":49000000,"line_cogs":49000000},
        {"product_id":"prd_charger","sku":"SKU-1002","name":"آداپتور فست شارژ ۲۰ وات اصلی","unit":"عدد","quantity":20,"unit_price":780000,"cost_price":780000,"discount":0,"vat_exempt":false,"line_total":15600000,"line_cogs":15600000}
    ]);

    let biz_invs = [
        ("binv_s1", "S-1405-0001", "sale", Some("pty_c3"), "کافه و استودیو راد", s1_items.to_string(), 28_450_000.0, 0.0, 10.0, 2_845_000.0, 31_295_000.0, 31_295_000.0, 21_940_000.0, 6_510_000.0, "pos_card", Some("acc_pos"), "paid", d_ago(5)),
        ("binv_s2", "S-1405-0002", "sale", Some("pty_c1"), "شرکت فناوری سپهر", s2_items.to_string(), 28_500_000.0, 0.0, 10.0, 2_850_000.0, 31_350_000.0, 12_850_000.0, 22_400_000.0, 6_100_000.0, "transfer", Some("acc_saman_biz"), "partial", d_ago(3)),
        ("binv_s3", "S-1405-0003", "sale", Some("pty_c2"), "آرش حسینی (مشتری ثابت)", s3_items.to_string(), 7_030_000.0, 0.0, 10.0, 703_000.0, 7_733_000.0, 7_733_000.0, 4_260_000.0, 2_770_000.0, "pos_card", Some("acc_pos"), "paid", d_ago(0)),
        ("binv_s4", "S-1405-0004", "sale", None, "مشتری رهگذر (نقدی)", s4_items.to_string(), 4_480_000.0, 0.0, 10.0, 448_000.0, 4_928_000.0, 4_928_000.0, 2_725_000.0, 1_755_000.0, "cash", Some("acc_cash"), "paid", d_ago(0)),
        ("binv_p1", "P-1405-0001", "purchase", Some("pty_s1"), "پخش عمده دیجیتال پارس", p1_items.to_string(), 64_600_000.0, 0.0, 10.0, 6_460_000.0, 71_060_000.0, 39_060_000.0, 64_600_000.0, 0.0, "transfer", Some("acc_saman_biz"), "partial", d_ago(7)),
    ];
    for (id, num, kind, pid, pname, items_j, sub, disc, vp, va, tot, paid, cogs, gp, pm, acc, st, dt) in biz_invs {
        conn.execute(
            "INSERT OR REPLACE INTO business_invoices (id, invoice_number, kind, party_id, party_name, items_json, subtotal, discount, vat_percent, vat_amount, total, paid_amount, cogs_total, gross_profit, payment_method, account_id, status, issue_date, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19)",
            params![id, num, kind, pid, pname, items_j, sub, disc, vp, va, tot, paid, cogs, gp, pm, acc, st, dt, now],
        )?;
    }

    // 5. Operating Expenses & Historical Cashflow (for clean P&L & 6-month charts)
    let months = prev_jalali_months(5);
    let mut seq = 1;
    let hist = [
        (165_000_000.0, 128_000_000.0),
        (182_000_000.0, 139_000_000.0),
        (195_000_000.0, 146_000_000.0),
        (215_000_000.0, 158_000_000.0),
    ];
    for (idx, &(jy, jm)) in months.iter().take(4).enumerate() {
        let (inc, exp) = hist[idx];
        let (y1, m1, d1) = jalali_to_gregorian(jy, jm, 15);
        let (y2, m2, d2) = jalali_to_gregorian(jy, jm, 25);
        conn.execute(
            "INSERT OR REPLACE INTO transactions (id, kind, amount, currency, account_id, exchange_rate, category_id, title, tags_json, occurred_at, source, actor_name, is_reconciled, created_at)
             VALUES (?1, 'income', ?2, 'IRT', 'acc_pos', 1, 'cat_inc_other', 'فروش تجمیعی ماهانه فروشگاه', '[\"فروش\"]', ?3, 'human_ui', 'مدیر فروشگاه', 1, ?4)",
            params![format!("tx_biz_{:03}", seq), inc, format!("{:04}-{:02}-{:02}", y1, m1, d1), now],
        )?;
        seq += 1;
        conn.execute(
            "INSERT OR REPLACE INTO transactions (id, kind, amount, currency, account_id, exchange_rate, category_id, title, tags_json, occurred_at, source, actor_name, is_reconciled, created_at)
             VALUES (?1, 'expense', ?2, 'IRT', 'acc_saman_biz', 1, 'cat_exp_housing', 'خرید کالا، اجاره و هزینه‌های ماهانه', '[\"عملیاتی\"]', ?3, 'human_ui', 'مدیر فروشگاه', 1, ?4)",
            params![format!("tx_biz_{:03}", seq), exp, format!("{:04}-{:02}-{:02}", y2, m2, d2), now],
        )?;
        seq += 1;
    }

    let opex = [
        ("expense", 22_000_000.0, "acc_saman_biz", "cat_exp_housing", "اجاره ماهانه مغازه و شارژ پاساژ", d_ago(10), 1),
        ("expense", 18_500_000.0, "acc_saman_biz", "cat_exp_other", "حقوق فروشنده و کارمند انبار", d_ago(6), 1),
        ("expense", 1_850_000.0, "acc_pos", "cat_exp_tools", "اینترنت فیبر، نرم‌افزار و قبض برق فروشگاه", d_ago(4), 0),
        ("expense", 1_400_000.0, "acc_cash", "cat_exp_transport", "پیک موتوری، تیپاکس و بسته‌بندی سفارشات", d_ago(2), 0),
    ];
    for (kind, amt, acc, cat, title, dt, rec) in opex {
        conn.execute(
            "INSERT OR REPLACE INTO transactions (id, kind, amount, currency, account_id, exchange_rate, category_id, title, tags_json, occurred_at, source, actor_name, is_reconciled, created_at)
             VALUES (?1, ?2, ?3, 'IRT', ?4, 1, ?5, ?6, '[\"هزینه جاری\"]', ?7, 'human_ui', 'مدیر فروشگاه', ?8, ?9)",
            params![format!("tx_biz_{:03}", seq), kind, amt, acc, cat, title, dt, rec, now],
        )?;
        seq += 1;
    }

    // 6. Commercial Sayad Cheques & Operating Budgets
    let biz_cheques = [
        ("chq_b_1", "payable", Some("8877665544332211"), "بانک سامان", "پخش عمده دیجیتال پارس", 32_000_000.0, "IRT", d_ahead(6), "pending", Some("acc_saman_biz"), Some("چک صیادی تسویه فاکتور خرید P-1405-0001")),
        ("chq_b_2", "receivable", Some("2233445566778899"), "بانک ملت", "شرکت فناوری سپهر", 18_500_000.0, "IRT", d_ahead(14), "pending", Some("acc_pos"), Some("چک صیادی بابت مانده فاکتور S-1405-0002")),
    ];
    for (id, kind, sayad, bank, party, amt, cur, due, st, acc, notes) in biz_cheques {
        conn.execute(
            "INSERT OR REPLACE INTO cheques (id, kind, sayad_id, bank_name, party_name, amount, currency, due_date, status, account_id, notes, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
            params![id, kind, sayad, bank, party, amt, cur, due, st, acc, notes, now],
        )?;
    }

    let budgets = [
        ("bdg_b_1", "cat_exp_housing", 25_000_000.0),
        ("bdg_b_2", "cat_exp_transport", 4_000_000.0),
        ("bdg_b_3", "cat_exp_tools", 3_500_000.0),
    ];
    for (id, cid, lim) in budgets {
        conn.execute(
            "INSERT OR REPLACE INTO budgets (id, category_id, jalali_month, limit_amount, currency) VALUES (?1, ?2, ?3, ?4, 'IRT')",
            params![id, cid, cur_jmonth, lim],
        )?;
    }

    let mut bs = AppSettings::default();
    bs.workspace_mode = "business".to_string();
    bs.show_developer_hub = true;
    bs.onboarding_completed = true;
    bs.api_port = AppEdition::Business.default_port();
    bs.freelancer_name = "فروشگاه دیجیتال نِرو".to_string();
    bs.freelancer_title = "فروش و خدمات تجهیزات دیجیتال و هوشمند".to_string();
    bs.freelancer_phone = "021-88994422".to_string();
    bs.business_name = "فروشگاه دیجیتال نِرو (شعبه ولیعصر)".to_string();
    bs.business_national_id = "14011223344".to_string();
    bs.business_economic_code = "411567890123".to_string();
    bs.business_address = "تهران، خیابان ولیعصر، مرکز فناوری، واحد ۲۰۴".to_string();
    bs.default_vat_percent = 10.0;
    conn.execute(
        "INSERT INTO app_settings (key, value_json) VALUES ('settings', ?1) ON CONFLICT(key) DO UPDATE SET value_json = excluded.value_json",
        params![serde_json::to_string(&bs)?],
    )?;

    conn.execute(
        "INSERT OR REPLACE INTO audit_logs (id, actor_type, actor_name, action, entity_type, summary, created_at)
         VALUES ('aud_b_1', 'system', 'نِرو بیزینس', 'workspace.business_ready', 'system', 'اپلیکیشن حسابداری فروشگاهی نِرو بیزینس با انبار، صندوق POS و دفتر کل آماده شد', ?1)",
        params![now],
    )?;

    Ok(())
}

/// Seeds realistic Iranian Corporate / Company demo data for **نِرو شرکتی (Nero Corporate)**!
pub fn seed_corporate_demo_data(conn: &Connection) -> CoreResult<()> {
    seed_defaults_if_empty(conn)?;
    crate::accounting::seed_gl_accounts(conn)?;
    let now = Utc::now().to_rfc3339();
    let today = Local::now().date_naive();
    let d_ago = |days: i64| (today - Duration::days(days)).format("%Y-%m-%d").to_string();
    let d_ahead = |days: i64| (today + Duration::days(days)).format("%Y-%m-%d").to_string();

    // 1. Corporate Bank Accounts & Foreign Currency Treasury
    let accounts = [
        ("acc_corp_saman", "حساب جاری حقوقی سامان", "bank_card", "IRT", 1_480_000_000.0, Some("بانک سامان (شعبه ونک)"), Some("6219-8619-1100-9901"), Some("IR520560080100000112233445"), "indigo", "building-2", 1),
        ("acc_corp_mellat", "حساب عملیاتی و حقوق ملت", "bank_card", "IRT", 640_000_000.0, Some("بانک ملت (شعبه جردن)"), Some("6104-3378-2200-8812"), Some("IR810120020000004455667788"), "sky", "landmark", 0),
        ("acc_corp_fx", "خزانه ارزی (تتر / صادرات خدمات)", "crypto", "USDT", 8_500.0, Some("خزانه ارزی شرکت"), None, None, "emerald", "coins", 0),
    ];
    for (id, name, atype, cur, bal, bank, card, sheba, col, icon, is_def) in accounts {
        conn.execute(
            "INSERT OR REPLACE INTO accounts (id, name, account_type, currency, balance, bank_name, card_number, sheba, color, icon, is_default, is_archived, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, 0, ?12)",
            params![id, name, atype, cur, bal, bank, card, sheba, col, icon, is_def, now],
        )?;
    }

    // 2. Cost Centers (مراکز هزینه سازمانی)
    let cost_centers = [
        ("cc_tech", "CC-100", "فنی، مهندسی و محصول", Some("مهندس آرش تهرانی"), 280_000_000.0, "#6366F1"),
        ("cc_sales", "CC-200", "فروش، بازاریابی و قراردادها", Some("سارا کریمی"), 150_000_000.0, "#10B981"),
        ("cc_admin", "CC-300", "اداری، مالی و منابع انسانی", Some("رضا محمدی"), 110_000_000.0, "#F59E0B"),
        ("cc_ops", "CC-400", "عملیات، پشتیبانی و زیرساخت", Some("مهدی نوری"), 95_000_000.0, "#06B6D4"),
    ];
    for (id, code, name, mgr, budget, color) in cost_centers {
        conn.execute(
            "INSERT OR REPLACE INTO cost_centers (id, code, name, manager_name, monthly_budget_irt, color, is_active, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, 1, ?7)",
            params![id, code, name, mgr, budget, color, now],
        )?;
    }

    // 3. Employees (پرسنل شرکت با محاسبه دقیق بیمه و مالیات پلکانی ایران)
    let employees = [
        ("emp_1", "EMP-101", "آرش تهرانی", "0012345678", "مدیر فنی (CTO)", "فنی و مهندسی", "cc_tech", 42_000_000.0, 2_500_000.0, 2_200_000.0, 1, 8_000_000.0, "IR110560000000100100100101"),
        ("emp_2", "EMP-102", "نیلوفر شریفی", "0023456789", "برنامه‌نویس ارشد بک‌اند", "فنی و مهندسی", "cc_tech", 34_000_000.0, 2_500_000.0, 2_200_000.0, 0, 5_000_000.0, "IR220120000000200200200202"),
        ("emp_3", "EMP-103", "سارا کریمی", "0034567890", "مدیر فروش سازمانی", "فروش و بازاریابی", "cc_sales", 30_000_000.0, 2_500_000.0, 2_200_000.0, 0, 6_000_000.0, "IR330170000000300300300303"),
        ("emp_4", "EMP-104", "رضا محمدی", "0045678901", "حسابدار ارشد و مدیر مالی", "اداری و مالی", "cc_admin", 32_000_000.0, 2_500_000.0, 2_200_000.0, 2, 4_000_000.0, "IR440560000000400400400404"),
        ("emp_5", "EMP-105", "مهدی نوری", "0056789012", "کارشناس DevOps و پشتیبانی", "عملیات و زیرساخت", "cc_ops", 26_000_000.0, 2_500_000.0, 2_200_000.0, 1, 3_000_000.0, "IR550120000000500500500505"),
    ];
    for (id, code, name, nid, role, dept, cc, base, house, food, kids, other, sheba) in employees {
        conn.execute(
            "INSERT OR REPLACE INTO employees (id, employee_code, full_name, national_id, role_title, department, cost_center_id,
                base_salary_irt, housing_allowance_irt, food_allowance_irt, children_count, other_allowance_irt,
                insurance_employee_pct, insurance_employer_pct, tax_exempt_monthly_irt, bank_sheba, hire_date, is_active, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, 7.0, 23.0, 24000000.0, ?13, ?14, 1, ?15)",
            params![id, code, name, nid, role, dept, cc, base, house, food, kids, other, sheba, d_ago(320), now],
        )?;
    }

    // 4. Fixed Assets (اموال و دارایی‌های ثابت شرکت)
    let assets = [
        ("ast_1", "FA-1001", "سرور HP ProLiant DL380 Gen10 (دیتاسنتر)", "سرور و شبکه", "cc_ops", d_ago(240), 380_000_000.0, 38_000_000.0, 60, "straight_line", 45_600_000.0),
        ("ast_2", "FA-1002", "۶ دستگاه مک‌بوک پرو تیم مهندسی", "تجهیزات اداری و IT", "cc_tech", d_ago(180), 480_000_000.0, 60_000_000.0, 48, "straight_line", 52_500_000.0),
        ("ast_3", "FA-1003", "مبلمان، میزهای کنفرانس و پارتیشن دفتر مرکزی", "اثاثیه و منصوبات", "cc_admin", d_ago(300), 210_000_000.0, 20_000_000.0, 84, "straight_line", 22_600_000.0),
        ("ast_4", "FA-1004", "خودرو سازمانی تارا اتوماتیک", "وسایل نقلیه", "cc_sales", d_ago(150), 920_000_000.0, 220_000_000.0, 96, "straight_line", 36_450_000.0),
    ];
    for (id, code, name, cat, cc, pdate, cost, salvage, life, method, accum) in assets {
        conn.execute(
            "INSERT OR REPLACE INTO fixed_assets (id, asset_code, name, category, cost_center_id, purchase_date, purchase_cost_irt, salvage_value_irt, useful_life_months, depreciation_method, accumulated_depreciation_irt, status, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, 'active', ?12)",
            params![id, code, name, cat, cc, pdate, cost, salvage, life, method, accum, now],
        )?;
    }

    // 5. Petty Cash Funds & Vouchers (تنخواه‌گردان و اسناد تنخواه)
    conn.execute(
        "INSERT OR REPLACE INTO petty_cash_funds (id, name, custodian_name, cost_center_id, imprest_limit_irt, current_balance_irt, is_active, notes, created_at)
         VALUES ('pcf_admin', 'تنخواه اداری دفتر مرکزی', 'رضا محمدی', 'cc_admin', 30000000, 21400000, 1, 'خرید ملزومات اداری، پذیرایی و پیک', ?1)",
        params![now],
    )?;
    conn.execute(
        "INSERT OR REPLACE INTO petty_cash_funds (id, name, custodian_name, cost_center_id, imprest_limit_irt, current_balance_irt, is_active, notes, created_at)
         VALUES ('pcf_ops', 'تنخواه عملیات و دیتاسنتر', 'مهدی نوری', 'cc_ops', 20000000, 15800000, 1, 'تجهیزات شبکه، کابل و تعمیرات فوری', ?1)",
        params![now],
    )?;

    conn.execute(
        "INSERT OR REPLACE INTO petty_cash_vouchers (id, fund_id, voucher_number, title, amount_irt, gl_code, cost_center_id, voucher_date, status, receipt_ref, created_at)
         VALUES ('pcv_1', 'pcf_admin', 'PCV-0001', 'خرید کارتریج پرینتر، کاغذ A4 و لوازم تحریر', 3200000, '6100', 'cc_admin', ?1, 'pending', 'F-8821', ?2)",
        params![d_ago(2), now],
    )?;
    conn.execute(
        "INSERT OR REPLACE INTO petty_cash_vouchers (id, fund_id, voucher_number, title, amount_irt, gl_code, cost_center_id, voucher_date, status, receipt_ref, created_at)
         VALUES ('pcv_2', 'pcf_ops', 'PCV-0002', 'خرید سوئیچ شبکه ۸ پورت و پچ‌کورد دیتاسنتر', 4600000, '6100', 'cc_ops', ?1, 'pending', 'F-8840', ?2)",
        params![d_ago(1), now],
    )?;

    // 6. Shareholders / Cap Table (سهامداران و سرمایه شرکت)
    let shareholders = [
        ("shh_1", "مهندس کیانوش پارسا", "0061122334", 50.0, 1_500_000_000.0, "رئیس هیئت‌مدیره و مدیرعامل", "0912-111-2233"),
        ("shh_2", "دکتر الهام رادمنش", "0062233445", 30.0, 900_000_000.0, "نایب‌رئیس هیئت‌مدیره", "0912-222-3344"),
        ("shh_3", "شرکت سرمایه‌گذاری نوآوران افق", "14009988776", 20.0, 600_000_000.0, "سهامدار حقوقی (سرمایه‌گذار)", "021-88776655"),
    ];
    for (id, name, nid, pct, cap, role, phone) in shareholders {
        conn.execute(
            "INSERT OR REPLACE INTO shareholders (id, full_name, national_id, share_percent, contributed_capital_irt, role_title, phone, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![id, name, nid, pct, cap, role, phone, now],
        )?;
    }

    // 7. B2B Formal Parties & Invoices (طرف‌حساب‌های حقوقی با شناسه ملی و کد اقتصادی + فاکتورهای رسمی VAT)
    let parties = [
        ("pty_c1", "customer", "شرکت پرداخت الکترونیک سپهر", Some("پرداخت الکترونیک سپهر (سهامی عام)"), Some("021-42001100"), Some("10102233445"), Some("411122334455"), Some("تهران، جردن، برج سپهر"), 1_000_000_000.0, 145_000_000.0),
        ("pty_c2", "customer", "گروه صنعتی و لجستیک پارس‌ترابر", Some("پارس‌ترابر"), Some("021-88112233"), Some("14003344556"), Some("411334455667"), Some("تهران، سعادت‌آباد"), 800_000_000.0, 0.0),
        ("pty_s1", "supplier", "ابرآروان / دیتاسنتر ایرانیان", Some("زیرساخت ابری ایرانیان"), Some("021-91009090"), Some("14005566778"), Some("411556677889"), Some("تهران، پارک فناوری پردیس"), 300_000_000.0, -48_000_000.0),
    ];
    for (id, kind, name, comp, phone, nid, eco, addr, clim, bal) in parties {
        conn.execute(
            "INSERT OR REPLACE INTO parties (id, kind, name, company, phone, national_id, economic_code, address, credit_limit_irt, balance_irt, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
            params![id, kind, name, comp, phone, nid, eco, addr, clim, bal, now],
        )?;
    }

    let inv1_items = json!([
        {"name": "قرارداد پیاده‌سازی و لایسنس سالانه سامانه هوشمند سازمانی", "unit": "قرارداد", "quantity": 1, "unit_price": 420_000_000.0, "cost_price": 0.0, "discount": 0.0, "vat_exempt": false, "line_total": 420_000_000.0, "line_cogs": 0.0}
    ]).to_string();
    let inv2_items = json!([
        {"name": "پشتیبانی فنی و SLA سه‌ماهه سامانه لجستیک", "unit": "دوره", "quantity": 1, "unit_price": 260_000_000.0, "cost_price": 0.0, "discount": 10_000_000.0, "vat_exempt": false, "line_total": 250_000_000.0, "line_cogs": 0.0}
    ]).to_string();
    let pur1_items = json!([
        {"name": "اجاره کلاستر سرور اختصاصی و پهنای باند سازمانی", "unit": "دوره", "quantity": 1, "unit_price": 80_000_000.0, "cost_price": 80_000_000.0, "discount": 0.0, "vat_exempt": false, "line_total": 80_000_000.0, "line_cogs": 0.0}
    ]).to_string();

    conn.execute(
        "INSERT OR REPLACE INTO business_invoices (id, invoice_number, kind, party_id, party_name, items_json, subtotal, discount, vat_percent, vat_amount, total, paid_amount, cogs_total, gross_profit, payment_method, account_id, status, issue_date, due_date, notes, created_at)
         VALUES ('binv_c1', 'C-1405-0001', 'sale', 'pty_c1', 'شرکت پرداخت الکترونیک سپهر', ?1, 420000000, 0, 10, 42000000, 462000000, 317000000, 0, 420000000, 'transfer', 'acc_corp_saman', 'partial', ?2, ?3, 'فاکتور رسمی فروش نرم‌افزار با ۱۰٪ ارزش افزوده', ?4)",
        params![inv1_items, d_ago(9), d_ahead(12), now],
    )?;
    conn.execute(
        "INSERT OR REPLACE INTO business_invoices (id, invoice_number, kind, party_id, party_name, items_json, subtotal, discount, vat_percent, vat_amount, total, paid_amount, cogs_total, gross_profit, payment_method, account_id, status, issue_date, due_date, notes, created_at)
         VALUES ('binv_c2', 'C-1405-0002', 'sale', 'pty_c2', 'گروه صنعتی و لجستیک پارس‌ترابر', ?1, 260000000, 10000000, 10, 25000000, 275000000, 275000000, 0, 250000000, 'transfer', 'acc_corp_saman', 'paid', ?2, ?2, 'تسویه کامل حواله ساتنا', ?3)",
        params![inv2_items, d_ago(4), now],
    )?;
    conn.execute(
        "INSERT OR REPLACE INTO business_invoices (id, invoice_number, kind, party_id, party_name, items_json, subtotal, discount, vat_percent, vat_amount, total, paid_amount, cogs_total, gross_profit, payment_method, account_id, status, issue_date, due_date, notes, created_at)
         VALUES ('binv_c3', 'CP-1405-0001', 'purchase', 'pty_s1', 'ابرآروان / دیتاسنتر ایرانیان', ?1, 80000000, 0, 10, 8000000, 88000000, 40000000, 0, 0, 'transfer', 'acc_corp_mellat', 'partial', ?2, ?3, 'فاکتور رسمی خدمات ابری (اعتبار مالیاتی ۸ میلیون تومان)', ?4)",
        params![pur1_items, d_ago(6), d_ahead(10), now],
    )?;

    // 8. Historical & Current-Month Departmental Transactions (Cost-Center tagged!)
    let months = prev_jalali_months(5);
    let mut seq = 1;
    let hist = [
        (540_000_000.0, 390_000_000.0),
        (610_000_000.0, 415_000_000.0),
        (585_000_000.0, 408_000_000.0),
        (690_000_000.0, 445_000_000.0),
    ];
    for (idx, &(jy, jm)) in months.iter().take(4).enumerate() {
        let (inc, exp) = hist[idx];
        let (y1, m1, d1) = jalali_to_gregorian(jy, jm, 12);
        let (y2, m2, d2) = jalali_to_gregorian(jy, jm, 26);
        conn.execute(
            "INSERT OR REPLACE INTO transactions (id, kind, amount, currency, account_id, exchange_rate, category_id, cost_center_id, title, tags_json, occurred_at, source, actor_name, is_reconciled, created_at)
             VALUES (?1, 'income', ?2, 'IRT', 'acc_corp_saman', 1, 'cat_inc_other', 'cc_sales', 'درآمد قراردادها و خدمات سازمانی ماهانه', '[\"قرارداد\"]', ?3, 'human_ui', 'مدیر مالی', 1, ?4)",
            params![format!("tx_corp_{:03}", seq), inc, format!("{:04}-{:02}-{:02}", y1, m1, d1), now],
        )?;
        seq += 1;
        conn.execute(
            "INSERT OR REPLACE INTO transactions (id, kind, amount, currency, account_id, exchange_rate, category_id, cost_center_id, title, tags_json, occurred_at, source, actor_name, is_reconciled, created_at)
             VALUES (?1, 'expense', ?2, 'IRT', 'acc_corp_mellat', 1, 'cat_exp_housing', 'cc_admin', 'حقوق، اجاره دفتر و هزینه‌های عملیاتی ماهانه', '[\"عملیاتی\"]', ?3, 'human_ui', 'مدیر مالی', 1, ?4)",
            params![format!("tx_corp_{:03}", seq), exp, format!("{:04}-{:02}-{:02}", y2, m2, d2), now],
        )?;
        seq += 1;
    }

    let cur_opex = [
        ("expense", 68_000_000.0, "acc_corp_mellat", "cat_exp_housing", "cc_admin", "اجاره ماهانه دفتر مرکزی ونک", d_ago(11), 1),
        ("expense", 42_000_000.0, "acc_corp_saman", "cat_exp_tools", "cc_tech", "لایسنس ابزارهای توسعه، کلود و API هوش مصنوعی", d_ago(7), 1),
        ("expense", 34_500_000.0, "acc_corp_saman", "cat_exp_other", "cc_sales", "کمپین تبلیغات سازمانی و همایش فین‌تک", d_ago(5), 1),
        ("expense", 19_200_000.0, "acc_corp_mellat", "cat_exp_tools", "cc_ops", "پشتیبانی شبکه، برق اضطراری و اینترنت اختصاصی", d_ago(3), 0),
        ("expense", 11_800_000.0, "acc_corp_mellat", "cat_exp_tax", "cc_admin", "مشاوره مالیاتی، حقوقی و کارمزد ساتنا", d_ago(1), 0),
    ];
    for (kind, amt, acc, cat, cc, title, dt, rec) in cur_opex {
        conn.execute(
            "INSERT OR REPLACE INTO transactions (id, kind, amount, currency, account_id, exchange_rate, category_id, cost_center_id, title, tags_json, occurred_at, source, actor_name, is_reconciled, created_at)
             VALUES (?1, ?2, ?3, 'IRT', ?4, 1, ?5, ?6, ?7, '[\"شرکتی\"]', ?8, 'human_ui', 'مدیر مالی', ?9, ?10)",
            params![format!("tx_corp_{:03}", seq), kind, amt, acc, cat, cc, title, dt, rec, now],
        )?;
        seq += 1;
    }

    // 9. Standard 43 (IFRS 15 — effective 1404) Enterprise Customer Contract + Deferred Liability (GL 2160)
    conn.execute(
        "INSERT OR REPLACE INTO revenue_contracts (id, contract_number, party_id, customer_name, title, total_price_irt, advance_received_irt, recognized_revenue_irt, start_date, end_date, status, notes, created_at)
         VALUES ('cnt_c_1', 'CNT-1405-01', 'pty_c1', 'شرکت پرداخت الکترونیک سپهر', 'طراحی و استقرار سامانه هوش مالی سازمانی (استاندارد ۴۳)', 650000000.0, 260000000.0, 0.0, ?1, ?2, 'active', 'پیش‌دریافت ۴۰٪ در حساب تعهد قراردادی ۲۱۶۰ نگهداری می‌شود تا زمان تحقق تعهدات عملکردی', ?3)",
        params![d_ago(14), d_ahead(75), now],
    )?;
    conn.execute(
        "INSERT OR REPLACE INTO contract_obligations (id, contract_id, title, allocated_price_irt, satisfaction_method, progress_percent, recognized_irt, status, sort_order, created_at)
         VALUES ('cob_c_1a', 'cnt_c_1', 'فاز ۱: تحلیل، معماری و استقرار هسته', 260000000.0, 'point_in_time', 0.0, 0.0, 'pending', 0, ?1)",
        params![now],
    )?;
    conn.execute(
        "INSERT OR REPLACE INTO contract_obligations (id, contract_id, title, allocated_price_irt, satisfaction_method, progress_percent, recognized_irt, status, sort_order, created_at)
         VALUES ('cob_c_1b', 'cnt_c_1', 'فاز ۲: آموزش، تحویل نهایی و پشتیبانی یک‌ساله', 390000000.0, 'over_time', 0.0, 0.0, 'pending', 1, ?1)",
        params![now],
    )?;
    let _ = crate::accounting::post_journal_entry_conn(
        conn,
        &d_ago(14),
        "دریافت پیش‌پرداخت قرارداد CNT-1405-01 — تعهد قراردادی (استاندارد ۴۳)",
        "contract_std43",
        Some("cnt_c_1"),
        "مدیر مالی",
        vec![
            crate::models::CreateJournalLineInput {
                gl_code: "1010".into(),
                account_id: Some("acc_corp_saman".into()),
                party_id: Some("pty_c1".into()),
                cost_center_id: None,
                description: "واریز پیش‌پرداخت ۴۰٪ قرارداد CNT-1405-01".into(),
                debit_irt: 260_000_000.0,
                credit_irt: 0.0,
            },
            crate::models::CreateJournalLineInput {
                gl_code: "2160".into(),
                account_id: None,
                party_id: Some("pty_c1".into()),
                cost_center_id: None,
                description: "پیش‌دریافت از مشتریان / تعهد قراردادی (استاندارد ۴۳)".into(),
                debit_irt: 0.0,
                credit_irt: 260_000_000.0,
            },
        ],
    );

    // 10. Corporate Sayad Cheques & Settings
    let corp_cheques = [
        ("chq_c_1", "receivable", Some("9911223344556677"), "بانک سامان", "شرکت پرداخت الکترونیک سپهر", 145_000_000.0, "IRT", d_ahead(11), "pending", Some("acc_corp_saman"), Some("چک صیادی تسویه مانده فاکتور C-1405-0001")),
        ("chq_c_2", "payable", Some("7766554433221100"), "بانک ملت", "ابرآروان / دیتاسنتر ایرانیان", 48_000_000.0, "IRT", d_ahead(8), "pending", Some("acc_corp_mellat"), Some("چک صیادی تسویه خدمات ابری")),
    ];
    for (id, kind, sayad, bank, party, amt, cur, due, st, acc, notes) in corp_cheques {
        conn.execute(
            "INSERT OR REPLACE INTO cheques (id, kind, sayad_id, bank_name, party_name, amount, currency, due_date, status, account_id, notes, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
            params![id, kind, sayad, bank, party, amt, cur, due, st, acc, notes, now],
        )?;
    }

    let mut cs = AppSettings::default();
    cs.workspace_mode = "corporate".to_string();
    cs.show_developer_hub = true;
    cs.onboarding_completed = true;
    cs.api_port = AppEdition::Corporate.default_port();
    cs.freelancer_name = "مهندس کیانوش پارسا".to_string();
    cs.freelancer_title = "مدیرعامل — پارس‌داده نِرو".to_string();
    cs.freelancer_phone = "021-88776600".to_string();
    cs.freelancer_email = "finance@parsdata-nero.ir".to_string();
    cs.business_name = "شرکت فناوری و مهندسی پارس‌داده نِرو (سهامی خاص)".to_string();
    cs.business_national_id = "14011889900".to_string();
    cs.business_economic_code = "411678901234".to_string();
    cs.business_address = "تهران، میدان ونک، برج فناوری آفرینش، طبقه ۹، واحد ۹۰۲".to_string();
    cs.default_vat_percent = 10.0;
    conn.execute(
        "INSERT INTO app_settings (key, value_json) VALUES ('settings', ?1) ON CONFLICT(key) DO UPDATE SET value_json = excluded.value_json",
        params![serde_json::to_string(&cs)?],
    )?;

    conn.execute(
        "INSERT OR REPLACE INTO audit_logs (id, actor_type, actor_name, action, entity_type, summary, created_at)
         VALUES ('aud_c_1', 'system', 'نِرو شرکتی', 'workspace.corporate_ready', 'system', 'سامانه جامع حسابداری شرکتی نِرو (حقوق و دستمزد، مراکز هزینه، اموال، تنخواه و دفتر دوطرفه) آماده شد', ?1)",
        params![now],
    )?;

    Ok(())
}
