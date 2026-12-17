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
    }

    let settings_count: i64 = conn.query_row("SELECT COUNT(*) FROM app_settings WHERE key = 'settings'", [], |r| r.get(0))?;
    if settings_count == 0 {
        let s = serde_json::to_string(&AppSettings::default())?;
        conn.execute(
            "INSERT OR IGNORE INTO app_settings (key, value_json) VALUES ('settings', ?1)",
            params![s],
        )?;
    }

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
            "ai_ollama_local",
            "Ollama محلی (مدل متن‌باز رایگان)",
            "ollama",
            "http://127.0.0.1:11434/v1",
            None::<&str>,
            "qwen2.5:7b",
            1,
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
