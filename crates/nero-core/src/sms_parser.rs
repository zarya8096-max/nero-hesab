use crate::jalali::{jalali_str_to_iso, normalize_digits, today_iso};
use crate::models::{Account, Category};
use crate::persian_nlp::parse_persian_transaction;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ParsedSmsItem {
    pub raw_block: String,
    pub kind: String, // income, expense
    pub amount_irt: f64,
    pub original_unit: String, // IRR or IRT
    pub bank_detected: Option<String>,
    pub matched_account_id: Option<String>,
    pub matched_account_name: Option<String>,
    pub matched_category_id: Option<String>,
    pub matched_category_name: Option<String>,
    pub title: String,
    pub occurred_at: String,
    pub jalali_date: String,
    pub confidence: f32,
}

/// Parses one or multiple Iranian bank SMS notifications (Mellat, BluBank, Saman, Melli, Pasargad, Tejarat, Sepah, Resalat, Ayandeh, Keshavarzi, etc.)
/// Automatically handles Rial -> Toman conversion (÷10), detects income vs expense, matches user accounts & categories, and extracts Jalali dates!
pub fn parse_iranian_bank_sms_bulk(
    raw_input: &str,
    accounts: &[Account],
    categories: &[Category],
) -> Vec<ParsedSmsItem> {
    let trimmed = raw_input.trim();
    if trimmed.is_empty() {
        return vec![];
    }

    // Split multiple SMS messages by blank lines or `---` separators; if single block, keep together
    let mut blocks: Vec<String> = Vec::new();
    let mut current = Vec::new();
    for line in trimmed.lines() {
        let l = line.trim();
        if l.is_empty() || l == "---" || l == "===" {
            if !current.is_empty() {
                blocks.push(current.join("\n"));
                current.clear();
            }
        } else {
            current.push(l);
        }
    }
    if !current.is_empty() {
        blocks.push(current.join("\n"));
    }

    // If user pasted 1-line-per-SMS with no blank lines (e.g. multiple lines each having a big amount), split per line
    if blocks.len() == 1 && blocks[0].lines().count() > 2 {
        let lines: Vec<&str> = blocks[0].lines().collect();
        let amount_lines = lines
            .iter()
            .filter(|l| extract_sms_amount(&normalize_digits(l)).is_some())
            .count();
        let has_balance_line = lines
            .iter()
            .any(|l| l.contains("مانده") || l.contains("موجودی"));
        if amount_lines >= 2 && !has_balance_line {
            blocks = lines.into_iter().map(String::from).collect();
        }
    }

    blocks
        .into_iter()
        .filter_map(|b| parse_single_sms(&b, accounts, categories))
        .collect()
}

fn parse_single_sms(
    block: &str,
    accounts: &[Account],
    categories: &[Category],
) -> Option<ParsedSmsItem> {
    let norm = normalize_digits(block)
        .replace('ي', "ی")
        .replace('ك', "ک")
        .replace('\u{200c}', " ");
    let lower = norm.to_lowercase();

    // 1. Detect bank
    let bank_patterns: &[(&str, &[&str])] = &[
        ("بلوبانک", &["بلوبانک", "بلو بانک", "blubank", "blu"]),
        ("بانک ملت", &["بانک ملت", "ملت", "mellat"]),
        ("بانک سامان", &["بانک سامان", "سامان", "saman"]),
        ("بانک ملی", &["بانک ملی", "ملی ایران", "bmi", "melli"]),
        ("بانک پاسارگاد", &["پاسارگاد", "bpi", "pasargad"]),
        ("بانک تجارت", &["تجارت", "tejarat"]),
        ("بانک سپه", &["سپه", "sepah"]),
        ("بانک کشاورزی", &["کشاورزی", "bki"]),
        ("بانک آینده", &["آینده", "ayandeh"]),
        ("بانک رسالت", &["رسالت", "resalat"]),
        ("بانک شهر", &["بانک شهر", "shahr"]),
    ];

    let mut bank_detected: Option<String> = None;
    for (name, pats) in bank_patterns {
        if pats.iter().any(|p| lower.contains(p)) {
            bank_detected = Some((*name).to_string());
            break;
        }
    }

    // 2. Match account by last-4 card/account digits or bank name
    let mut matched_account: Option<&Account> = None;
    for acc in accounts.iter().filter(|a| !a.is_archived) {
        if let Some(ref card) = acc.card_number {
            let digits: String = normalize_digits(card).chars().filter(|c| c.is_ascii_digit()).collect();
            if digits.len() >= 4 {
                let last4 = &digits[digits.len() - 4..];
                if norm.contains(last4) {
                    matched_account = Some(acc);
                    break;
                }
            }
        }
    }
    if matched_account.is_none() {
        if let Some(ref bank) = bank_detected {
            let b_short = bank.replace("بانک ", "");
            matched_account = accounts.iter().filter(|a| !a.is_archived).find(|a| {
                a.name.contains(&b_short)
                    || a.bank_name.as_deref().unwrap_or("").contains(&b_short)
            });
        }
    }
    if matched_account.is_none() {
        matched_account = accounts
            .iter()
            .find(|a| !a.is_archived && a.currency == "IRT" && a.is_default)
            .or_else(|| accounts.iter().find(|a| !a.is_archived && a.currency == "IRT"));
    }

    // 3. Detect kind (income vs expense)
    let is_income = [
        "واریز", "بستانکار", "دریافت", "افزایش موجودی", "واریزی", "سود", "بازگشت وجه", "ورودی", "+",
    ]
    .iter()
    .any(|k| {
        if *k == "+" {
            norm.lines().any(|l| {
                let lt = l.trim();
                !lt.contains("مانده") && (lt.starts_with('+') || lt.contains(" +") || lt.ends_with('+'))
            })
        } else {
            lower.contains(k)
        }
    });

    let is_expense = [
        "برداشت", "خرید", "بدهکار", "انتقال به", "کسر", "پرداخت", "کارت به کارت", "خروجی", "قبض",
    ]
    .iter()
    .any(|k| lower.contains(k));

    let kind = if is_income && !is_expense {
        "income".to_string()
    } else if is_expense {
        "expense".to_string()
    } else if is_income {
        "income".to_string()
    } else {
        // Fallback to general Persian NLP
        let p = parse_persian_transaction(block, accounts, categories);
        if p.kind == "income" {
            "income".to_string()
        } else {
            "expense".to_string()
        }
    };

    // 4. Extract transaction amount (explicitly IGNORING "مانده" / "موجودی" lines!)
    let mut amount_raw: Option<f64> = None;
    let mut unit = if lower.contains("تومان") || lower.contains("تومن") {
        "IRT".to_string()
    } else if lower.contains("ریال") || lower.contains("irr") || bank_detected.as_deref() != Some("بلوبانک") {
        // Almost all traditional Iranian bank SMSes are in Rial unless "تومان" is explicitly written
        if lower.contains("تومان") || lower.contains("تومن") {
            "IRT".to_string()
        } else if lower.contains("ریال") || bank_detected.is_some() {
            "IRR".to_string()
        } else {
            "IRT".to_string()
        }
    } else {
        "IRT".to_string()
    };

    // Prefer lines mentioning برداشت / واریز / مبلغ / خرید / انتقال
    for line in norm.lines() {
        let ll = line.to_lowercase();
        if ll.contains("مانده") || ll.contains("موجودی") || ll.contains("حساب") && !ll.contains("مبلغ") && !ll.contains("برداشت") && !ll.contains("واریز") {
            continue;
        }
        if ll.contains("مبلغ") || ll.contains("برداشت") || ll.contains("واریز") || ll.contains("خرید") || ll.contains("انتقال") || ll.contains("پرداخت") || ll.contains("تومان") || ll.contains("ریال") {
            if let Some((val, line_unit)) = extract_sms_amount(line) {
                amount_raw = Some(val);
                if let Some(lu) = line_unit {
                    unit = lu;
                }
                break;
            }
        }
    }

    // Fallback: any non-balance line with a plausible monetary number
    if amount_raw.is_none() {
        for line in norm.lines() {
            let ll = line.to_lowercase();
            if ll.contains("مانده") || ll.contains("موجودی") || ll.contains("شماره کارت") || ll.contains("پیگیری") {
                continue;
            }
            if let Some((val, line_unit)) = extract_sms_amount(line) {
                amount_raw = Some(val);
                if let Some(lu) = line_unit {
                    unit = lu;
                }
                break;
            }
        }
    }

    let raw_val = amount_raw?;
    let amount_irt = if unit == "IRR" {
        (raw_val / 10.0).round()
    } else {
        raw_val.round()
    };
    if amount_irt <= 0.0 {
        return None;
    }

    // 5. Extract Jalali date if present (e.g. 1405/09/26 or 05/09/26)
    let (occurred_at, jalali_date) = extract_jalali_date(&norm).unwrap_or_else(|| {
        let iso = today_iso();
        let j = crate::jalali::iso_to_jalali_str(&iso);
        (iso, j)
    });

    // 6. Match category & build clean Persian title
    let nlp = parse_persian_transaction(block, accounts, categories);
    let title = build_sms_title(&norm, &kind, bank_detected.as_deref(), &nlp.title);

    let matched_category_id = nlp.matched_category_id.or_else(|| {
        categories
            .iter()
            .find(|c| c.kind == kind)
            .map(|c| c.id.clone())
    });
    let matched_category_name = matched_category_id
        .as_ref()
        .and_then(|cid| categories.iter().find(|c| &c.id == cid).map(|c| c.name.clone()));

    let mut conf = 0.72_f32;
    if bank_detected.is_some() {
        conf += 0.12;
    }
    if matched_account.is_some() {
        conf += 0.10;
    }

    Some(ParsedSmsItem {
        raw_block: block.to_string(),
        kind,
        amount_irt,
        original_unit: unit,
        bank_detected,
        matched_account_id: matched_account.map(|a| a.id.clone()),
        matched_account_name: matched_account.map(|a| a.name.clone()),
        matched_category_id,
        matched_category_name,
        title,
        occurred_at,
        jalali_date,
        confidence: conf.min(0.98),
    })
}

fn extract_sms_amount(line: &str) -> Option<(f64, Option<String>)> {
    let line_unit = if line.contains("تومان") || line.contains("تومن") {
        Some("IRT".to_string())
    } else if line.contains("ریال") {
        Some("IRR".to_string())
    } else {
        None
    };

    // Scan tokens for numeric value (ignore 4-digit years like 1405 or card numbers 16-digit or times 14:30)
    let mut best: Option<f64> = None;
    for tok in line.split(|c: char| c.is_whitespace() || c == ':' || c == '-' || c == '(' || c == ')') {
        let cleaned = tok
            .trim_matches(|c: char| c == '+' || c == '-' || c == '.' || c == ',')
            .replace(',', "");
        if cleaned.is_empty() || !cleaned.chars().all(|c| c.is_ascii_digit()) {
            continue;
        }
        // Ignore 16-digit card numbers, 10+ digit ref codes, or 4-digit Jalali years 1390..1420
        if cleaned.len() >= 11 {
            continue;
        }
        if let Ok(v) = cleaned.parse::<f64>() {
            if (1390.0..=1420.0).contains(&v) {
                continue;
            }
            if v >= 1_000.0 && best.map(|b| v > b).unwrap_or(true) {
                best = Some(v);
            }
        }
    }
    best.map(|v| (v, line_unit))
}

fn extract_jalali_date(text: &str) -> Option<(String, String)> {
    for tok in text.split_whitespace() {
        let clean = tok.trim_matches(|c: char| !c.is_ascii_digit() && c != '/' && c != '-');
        let parts: Vec<&str> = clean.split(|c| c == '/' || c == '-').collect();
        if parts.len() == 3 {
            let y: i32 = match parts[0].parse() {
                Ok(n) => n,
                Err(_) => continue,
            };
            let full_y = if (0..=99).contains(&y) { 1400 + y } else { y };
            if !(1395..=1420).contains(&full_y) {
                continue;
            }
            let cand = format!("{:04}/{}/{}", full_y, parts[1], parts[2]);
            if let Some(iso) = jalali_str_to_iso(&cand) {
                let j = crate::jalali::iso_to_jalali_str(&iso);
                return Some((iso, j));
            }
        }
    }
    None
}

fn build_sms_title(norm: &str, kind: &str, bank: Option<&str>, fallback: &str) -> String {
    // Look for explicit merchant/description lines: "از ...", "در ...", "به ...", "شرح: ..."
    for line in norm.lines() {
        let l = line.trim();
        for prefix in ["شرح:", "شرح :", "فروشگاه:", "فروشگاه :", "پذیرنده:", "بابت:", "بابت "] {
            if let Some(rest) = l.strip_prefix(prefix) {
                let r = rest.trim();
                if r.chars().count() >= 2 {
                    return r.chars().take(60).collect();
                }
            }
        }
        if let Some(pos) = l.find(" از ") {
            let after = l[pos + " از ".len()..].trim();
            if after.chars().count() >= 3
                && !after.starts_with("حساب")
                && !after.starts_with("کارت")
                && !after.chars().next().unwrap_or('0').is_ascii_digit()
            {
                return after.chars().take(55).collect();
            }
        }
    }

    if kind == "income" {
        format!("واریز بانکی ({})", bank.unwrap_or("پیامک"))
    } else if fallback.chars().count() >= 3 && fallback != "تراکنش جدید" && !fallback.contains("مانده") {
        fallback.chars().take(55).collect()
    } else {
        format!("برداشت / خرید ({})", bank.unwrap_or("پیامک بانکی"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_iranian_bank_sms_bulk_parsing() {
        let accounts = vec![
            Account {
                id: "acc_mellat".into(),
                name: "بانک ملت".into(),
                account_type: "bank_card".into(),
                currency: "IRT".into(),
                balance: 90_000_000.0,
                balance_irt: 90_000_000.0,
                bank_name: Some("بانک ملت".into()),
                card_number: Some("6104-3378-9012-4456".into()),
                sheba: None,
                color: "rose".into(),
                icon: "landmark".into(),
                is_default: false,
                is_archived: false,
                created_at: "".into(),
            },
            Account {
                id: "acc_blu".into(),
                name: "بلوبانک".into(),
                account_type: "bank_card".into(),
                currency: "IRT".into(),
                balance: 20_000_000.0,
                balance_irt: 20_000_000.0,
                bank_name: Some("بلوبانک".into()),
                card_number: Some("6219-8619-4410-8821".into()),
                sheba: None,
                color: "sky".into(),
                icon: "credit-card".into(),
                is_default: true,
                is_archived: false,
                created_at: "".into(),
            },
        ];
        let categories = vec![
            Category {
                id: "cat_exp_food".into(),
                name: "خوراک و کافه".into(),
                kind: "expense".into(),
                icon: "coffee".into(),
                color: "#F59E0B".into(),
                is_system: true,
                sort_order: 1,
            },
            Category {
                id: "cat_inc_freelance".into(),
                name: "پروژه فریلنسری".into(),
                kind: "income".into(),
                icon: "briefcase".into(),
                color: "#10B981".into(),
                is_system: true,
                sort_order: 2,
            },
        ];

        let sms_text = "
بانک ملت
برداشت: 14,500,000 ریال
حساب: 4456
مانده: 95,350,000 ریال
1405/09/25

---

بلوبانک
خرید 380,000 تومان از کافه ویونا
مانده: 28,070,000 تومان
";

        let parsed = parse_iranian_bank_sms_bulk(sms_text, &accounts, &categories);
        assert_eq!(parsed.len(), 2);

        // 1st: Mellat Rial -> auto converted to 1,450,000 Toman!
        assert_eq!(parsed[0].kind, "expense");
        assert_eq!(parsed[0].amount_irt, 1_450_000.0);
        assert_eq!(parsed[0].original_unit, "IRR");
        assert_eq!(parsed[0].matched_account_id.as_deref(), Some("acc_mellat"));
        assert_eq!(parsed[0].jalali_date, "1405/09/25");

        // 2nd: BluBank Toman -> stays 380,000 Toman & matches Food/Cafe!
        assert_eq!(parsed[1].kind, "expense");
        assert_eq!(parsed[1].amount_irt, 380_000.0);
        assert_eq!(parsed[1].original_unit, "IRT");
        assert_eq!(parsed[1].matched_account_id.as_deref(), Some("acc_blu"));
        assert_eq!(parsed[1].matched_category_id.as_deref(), Some("cat_exp_food"));
    }
}
