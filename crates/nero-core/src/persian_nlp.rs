use crate::jalali::normalize_digits;
use crate::models::{Account, Category, ParsedPersianTx};

/// Deterministic offline Persian natural-language transaction parser.
/// Examples:
/// - "۲۵۰ هزار تومن قهوه از بلوبانک"
/// - "دریافت ۱۵ میلیون از کارفرما آرتا بابت طراحی سایت به ملت"
/// - "انتقال ۳ میلیون از ملت به بلو"
/// - "خرید سرور ۲۵ دلار از تتر"
pub fn parse_persian_transaction(
    input: &str,
    accounts: &[Account],
    categories: &[Category],
) -> ParsedPersianTx {
    let raw_text = input.trim().to_string();
    let norm = normalize_digits(&raw_text)
        .replace('ي', "ی")
        .replace('ك', "ک")
        .replace('\u{200c}', " ");
    let lower = norm.to_lowercase();

    // 1. Detect kind (strip "فروشگاه" before matching "فروش" so store receipts stay expenses!)
    let lower_for_income = lower.replace("فروشگاه", "");
    let kind = if contains_any(&lower, &["انتقال", "کارت به کارت", "جابه جایی", "جابجایی", "transfer"]) {
        "transfer".to_string()
    } else if contains_any(
        &lower_for_income,
        &[
            "دریافت", "واریز", "درآمد", "حقوق", "پیش پرداخت", "تسویه پروژه",
            "گرفتم", "اومد", "واریزی", "فروش", "پروژه", "income", "paid",
        ],
    ) && !contains_any(&lower, &["خرید", "خرج", "پرداخت کردم", "هزینه", "کرایه", "اجاره", "فروشگاه", "پذیرنده"])
    {
        "income".to_string()
    } else {
        "expense".to_string()
    };

    // 2. Detect currency
    let currency = if contains_any(&lower, &["تتر", "usdt"]) {
        "USDT".to_string()
    } else if contains_any(&lower, &["دلار", "usd", "$"]) {
        "USD".to_string()
    } else if contains_any(&lower, &["یورو", "eur", "€"]) {
        "EUR".to_string()
    } else if contains_any(&lower, &["درهم", "aed"]) {
        "AED".to_string()
    } else {
        "IRT".to_string()
    };

    let is_rial = lower.contains("ریال") || lower.contains("irr");

    // 3. Extract numeric amount + Persian scale multiplier (+ colloquial fractional phrases!)
    let norm_fractional = norm
        .replace("یک و نیم میلیون", "1500000")
        .replace("دو و نیم میلیون", "2500000")
        .replace("سه و نیم میلیون", "3500000")
        .replace("چهار و نیم میلیون", "4500000")
        .replace("پنج و نیم میلیون", "5500000")
        .replace("نیم میلیون", "500000");
    let tokens: Vec<&str> = norm_fractional.split_whitespace().collect();
    let mut amount: Option<f64> = None;
    let mut amount_idx: Option<usize> = None;

    for (i, tok) in tokens.iter().enumerate() {
        let cleaned = tok
            .replace(',', "")
            .replace('٬', "")
            .replace("تومن", "")
            .replace("تومان", "")
            .replace("ریال", "")
            .replace('$', "");
        let (num_part, suffix) = split_number_and_suffix(&cleaned);
        if let Ok(mut val) = num_part.parse::<f64>() {
            if val > 0.0 {
                // Check suffix on same token
                let mut mult = match suffix.as_str() {
                    "k" | "K" | "ت" => 1_000.0,
                    "m" | "M" | "م" => 1_000_000.0,
                    _ => 1.0,
                };
                // Check next token for scale words
                if mult == 1.0 {
                    if let Some(next) = tokens.get(i + 1) {
                        let nl = next.to_lowercase();
                        if nl.starts_with("میلیارد") || nl.starts_with("ملیارد") {
                            mult = 1_000_000_000.0;
                        } else if nl.starts_with("میلیون") || nl.starts_with("ملیون") || nl == "میل" {
                            mult = 1_000_000.0;
                        } else if nl.starts_with("هزار") || nl == "ت" {
                            mult = 1_000.0;
                        }
                    }
                }
                // Handle "۱۵ میلیون و ۵۰۰ هزار"
                if let (Some(&"و"), Some(extra_tok)) = (tokens.get(i + 2), tokens.get(i + 3)) {
                    let extra_clean = extra_tok.replace(',', "");
                    if let Ok(extra_num) = extra_clean.parse::<f64>() {
                        let extra_mult = if let Some(u) = tokens.get(i + 4) {
                            if u.starts_with("هزار") {
                                1_000.0
                            } else if mult >= 1_000_000.0 && extra_num < 1000.0 {
                                1_000.0
                            } else {
                                1.0
                            }
                        } else if mult >= 1_000_000.0 && extra_num < 1000.0 {
                            1_000.0
                        } else {
                            1.0
                        };
                        val = val * mult + extra_num * extra_mult;
                        mult = 1.0;
                    }
                }
                val *= mult;
                if is_rial && currency == "IRT" {
                    val /= 10.0;
                }
                amount = Some(val);
                amount_idx = Some(i);
                break;
            }
        }
    }

    // 4. Match accounts (for transfer: "از X به Y", for income/expense: any mentioned account)
    let mut matched_account_id: Option<String> = None;
    let mut matched_to_account_id: Option<String> = None;
    let mut account_hint: Option<String> = None;
    let mut to_account_hint: Option<String> = None;

    if kind == "transfer" {
        if let Some((from_part, to_part)) = split_az_be(&lower) {
            if let Some(acc) = match_account_in_text(&from_part, accounts) {
                matched_account_id = Some(acc.id.clone());
                account_hint = Some(acc.name.clone());
            }
            if let Some(acc) = match_account_in_text(&to_part, accounts) {
                matched_to_account_id = Some(acc.id.clone());
                to_account_hint = Some(acc.name.clone());
            }
        }
    }

    if matched_account_id.is_none() {
        if let Some(acc) = match_account_in_text(&lower, accounts) {
            matched_account_id = Some(acc.id.clone());
            account_hint = Some(acc.name.clone());
        } else if let Some(acc) = accounts
            .iter()
            .find(|a| !a.is_archived && a.currency == currency && a.is_default)
            .or_else(|| accounts.iter().find(|a| !a.is_archived && a.currency == currency))
            .or_else(|| accounts.iter().find(|a| !a.is_archived))
        {
            matched_account_id = Some(acc.id.clone());
            account_hint = Some(acc.name.clone());
        }
    }

    // 5. Match category via keyword heuristics + direct category names
    let (matched_category_id, matched_category_name) = if kind == "transfer" {
        (None, None)
    } else {
        match_category(&lower, &kind, categories)
    };

    // 6. Build clean title
    let title = extract_clean_title(&tokens, amount_idx, &kind, matched_category_name.as_deref());

    let mut confidence = 0.45_f32;
    if amount.is_some() {
        confidence += 0.30;
    }
    if matched_account_id.is_some() {
        confidence += 0.15;
    }
    if matched_category_id.is_some() || kind == "transfer" {
        confidence += 0.10;
    }

    ParsedPersianTx {
        raw_text,
        kind,
        amount,
        currency,
        title,
        account_hint,
        to_account_hint,
        matched_account_id,
        matched_to_account_id,
        matched_category_id,
        matched_category_name,
        confidence: confidence.min(0.99),
    }
}

fn contains_any(text: &str, patterns: &[&str]) -> bool {
    patterns.iter().any(|p| text.contains(p))
}

fn split_number_and_suffix(s: &str) -> (String, String) {
    let mut num = String::new();
    let mut rest = String::new();
    let mut in_num = true;
    for ch in s.chars() {
        if in_num && (ch.is_ascii_digit() || ch == '.') {
            num.push(ch);
        } else {
            in_num = false;
            rest.push(ch);
        }
    }
    (num, rest)
}

fn split_az_be(text: &str) -> Option<(String, String)> {
    let az_pos = text.find("از ")?;
    let after_az = &text[az_pos + "از ".len()..];
    let be_pos = after_az.find(" به ")?;
    let from_part = after_az[..be_pos].trim().to_string();
    let to_part = after_az[be_pos + " به ".len()..].trim().to_string();
    Some((from_part, to_part))
}

fn match_account_in_text<'a>(text: &str, accounts: &'a [Account]) -> Option<&'a Account> {
    let bank_aliases: &[(&str, &[&str])] = &[
        ("بلو", &["بلوبانک", "بلو", "blu"]),
        ("ملت", &["ملت", "mellat"]),
        ("سامان", &["سامان", "saman"]),
        ("ملی", &["ملی", "melli"]),
        ("پاسارگاد", &["پاسارگاد", "pasargad"]),
        ("تجارت", &["تجارت", "tejarat"]),
        ("سپه", &["سپه", "sepah"]),
        ("تتر", &["تتر", "usdt", "کریپتو", "تراست"]),
        ("نقد", &["نقد", "نقدی", "جیب", "کیف پول نقد"]),
    ];

    for acc in accounts.iter().filter(|a| !a.is_archived) {
        let acc_name = acc.name.to_lowercase().replace('\u{200c}', " ");
        if text.contains(&acc_name) {
            return Some(acc);
        }
        if let Some(bank) = &acc.bank_name {
            let bl = bank.to_lowercase().replace('\u{200c}', " ");
            if !bl.is_empty() && text.contains(&bl) {
                return Some(acc);
            }
        }
    }

    for (key, aliases) in bank_aliases {
        if aliases.iter().any(|a| text.contains(a)) {
            if let Some(acc) = accounts.iter().filter(|a| !a.is_archived).find(|a| {
                a.name.to_lowercase().contains(key)
                    || a.bank_name
                        .as_deref()
                        .unwrap_or("")
                        .to_lowercase()
                        .contains(key)
            }) {
                return Some(acc);
            }
        }
    }

    None
}

fn match_category(text: &str, kind: &str, categories: &[Category]) -> (Option<String>, Option<String>) {
    // Direct category name match
    for cat in categories.iter().filter(|c| c.kind == kind) {
        let cname = cat.name.to_lowercase().replace('\u{200c}', " ");
        for part in cname.split(|c: char| c == 'و' || c == '/' || c == ' ') {
            if part.chars().count() >= 3 && text.contains(part) {
                return (Some(cat.id.clone()), Some(cat.name.clone()));
            }
        }
    }

    let keyword_map: &[(&str, &str, &[&str])] = &[
        ("expense", "cat_exp_food", &["قهوه", "کافه", "ناهار", "شام", "صبحانه", "رستوران", "غذا", "پیتزا", "ساندویچ", "سوپرمارکت", "میوه", "نان", "اسنپ فود", "هایپراستار", "مارکت"]),
        ("expense", "cat_exp_transport", &["اسنپ", "تپسی", "تاکسی", "مترو", "بنزین", "اتوبوس", "پرواز", "بلیط", "پارکینگ"]),
        ("expense", "cat_exp_installment", &["قسط", "وام", "تسهیلات", "اقساط", "بدهی بانک"]),
        ("expense", "cat_exp_tools", &["سرور", "هاست", "دامنه", "اشتراک", "چت جی پی تی", "کلود", "api", "فیگما", "گیتهاب", "نرم افزار", "اینترنت", "وی پی ان", "vpn", "openai", "openrouter"]),
        ("expense", "cat_exp_housing", &["اجاره", "قبض", "برق", "آب", "گاز", "شارژ ساختمان", "موبایل", "بسته"]),
        ("expense", "cat_exp_health", &["دکتر", "دارو", "داروخانه", "باشگاه", "ورزش", "دندانپزشک", "آزمایش", "چکاپ"]),
        ("expense", "cat_exp_shopping", &["لباس", "کفش", "دیجی کالا", "خرید", "لوازم", "هدیه", "کتاب"]),
        ("expense", "cat_exp_fun", &["سینما", "سفر", "هتل", "کنسرت", "تفریح", "بازی"]),
        ("income", "cat_inc_salary", &["حقوق", "دستمزد", "پاداش", "اضافه کاری", "یارانه", "عیدی"]),
        ("income", "cat_inc_freelance", &["پروژه", "کارفرما", "طراحی", "برنامه نویسی", "کدنویسی", "سایت", "اپ", "فاکتور", "فریلنس", "پیش پرداخت"]),
        ("income", "cat_inc_consulting", &["مشاوره", "منتورینگ", "آموزش", "کلاس", "تدریس", "وبینار"]),
        ("income", "cat_inc_fx", &["دلار", "تتر", "usdt", "ارزی", "خارجی", "upwork", "fiverr"]),
        ("income", "cat_inc_invest", &["سود", "بورس", "رمزارز", "طلا", "تبدیل"]),
    ];

    for (k, cat_id, words) in keyword_map {
        if *k == kind && words.iter().any(|w| text.contains(w)) {
            if let Some(cat) = categories.iter().find(|c| c.kind == kind && c.id == *cat_id) {
                return (Some(cat.id.clone()), Some(cat.name.clone()));
            }
        }
    }

    // Fallback to first matching kind category
    if let Some(cat) = categories.iter().find(|c| c.kind == kind) {
        return (Some(cat.id.clone()), Some(cat.name.clone()));
    }
    (None, None)
}

fn extract_clean_title(
    tokens: &[&str],
    amount_idx: Option<usize>,
    kind: &str,
    cat_name: Option<&str>,
) -> String {
    let stop_words = [
        "تومن", "تومان", "ریال", "هزار", "میلیون", "ملیون", "میلیارد",
        "دلار", "تتر", "یورو", "درهم", "از", "به", "با", "در", "برای", "بابت",
        "کارت", "حساب", "بانک", "بلوبانک", "بلو", "ملت", "سامان", "ملی",
        "پاسارگاد", "تجارت", "سپه", "کیف", "پول", "نقد", "نقدی", "کردم", "شد", "و",
    ];

    let mut kept = Vec::new();
    for (i, &t) in tokens.iter().enumerate() {
        if Some(i) == amount_idx {
            continue;
        }
        let tl = t.to_lowercase();
        if stop_words.contains(&tl.as_str()) {
            continue;
        }
        if t.chars().all(|c| c.is_ascii_digit() || c == ',' || c == '.') {
            continue;
        }
        kept.push(t);
    }

    let joined = kept.join(" ").trim().to_string();
    if !joined.is_empty() {
        joined
    } else if kind == "transfer" {
        "انتقال بین حساب‌ها".to_string()
    } else {
        cat_name.unwrap_or("تراکنش جدید").to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_persian_expense() {
        let accounts = vec![
            Account {
                id: "acc_blu".into(),
                name: "کارت بلوبانک".into(),
                account_type: "bank_card".into(),
                currency: "IRT".into(),
                balance: 10_000_000.0,
                balance_irt: 10_000_000.0,
                bank_name: Some("بلوبانک".into()),
                card_number: None,
                sheba: None,
                color: "blue".into(),
                icon: "credit-card".into(),
                is_default: true,
                is_archived: false,
                created_at: "".into(),
            },
        ];
        let categories = vec![Category {
            id: "cat_food".into(),
            name: "خوراک و کافه".into(),
            kind: "expense".into(),
            icon: "coffee".into(),
            color: "#F59E0B".into(),
            is_system: true,
            sort_order: 1,
        }];

        let res = parse_persian_transaction("۲۵۰ هزار تومن قهوه از بلوبانک", &accounts, &categories);
        assert_eq!(res.kind, "expense");
        assert_eq!(res.amount, Some(250_000.0));
        assert_eq!(res.currency, "IRT");
        assert_eq!(res.matched_account_id.as_deref(), Some("acc_blu"));
        assert_eq!(res.matched_category_id.as_deref(), Some("cat_food"));

        let res2 = parse_persian_transaction("دو و نیم میلیون هزینه اجاره", &accounts, &categories);
        assert_eq!(res2.amount, Some(2_500_000.0));
    }

    pub fn _keep_tests_clean() {}
}

/// Resolves relative Persian date expressions ("امروز", "دیروز", "پریروز", "هفته پیش") to ISO YYYY-MM-DD.
pub fn extract_relative_persian_date(text: &str) -> Option<String> {
    let norm = crate::reconcile_algo::normalize_fuzzy_text(text);
    let today = chrono::Utc::now().date_naive();
    if norm.contains("پریروز") {
        Some((today - chrono::Duration::days(2)).format("%Y-%m-%d").to_string())
    } else if norm.contains("دیروز") {
        Some((today - chrono::Duration::days(1)).format("%Y-%m-%d").to_string())
    } else if norm.contains("هفته پیش") || norm.contains("هفته قبل") {
        Some((today - chrono::Duration::days(7)).format("%Y-%m-%d").to_string())
    } else if norm.contains("امروز") {
        Some(today.format("%Y-%m-%d").to_string())
    } else {
        None
    }
}
