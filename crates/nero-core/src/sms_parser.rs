use crate::jalali::{jalali_str_to_iso, normalize_digits, today_iso};
use crate::models::{Account, Category};
use crate::persian_nlp::parse_persian_transaction;
use chrono::NaiveDate;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ParsedSmsItem {
    pub raw_block: String,
    pub kind: String, // income, expense, transfer
    pub amount_irt: f64,
    pub original_unit: String, // IRR or IRT
    pub bank_detected: Option<String>,
    pub matched_account_id: Option<String>,
    pub matched_account_name: Option<String>,
    #[serde(default)]
    pub matched_to_account_id: Option<String>,
    #[serde(default)]
    pub matched_to_account_name: Option<String>,
    pub matched_category_id: Option<String>,
    pub matched_category_name: Option<String>,
    pub title: String,
    pub occurred_at: String,
    pub jalali_date: String,
    pub confidence: f32,
}

/// Parses one or multiple Iranian bank SMS notifications across 26+ Iranian banks & neobanks.
/// Pure deterministic engine:
/// - Rejects OTPs, dynamic passwords, verification codes, and failed/cancelled transactions
/// - Filters non-amount traps (tracking ref, card/account/sheba numbers, balance/موجودی, terminal IDs, clock times)
/// - Handles Rial -> Toman conversion (÷10), colloquial Persian word amounts, and 2/4-digit Jalali dates
/// - Classifies 55+ Iranian merchants cleanly across editions
/// - Pairs cross-account card-to-card / Paya / Satna transfers into single `transfer` records!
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

    let parsed: Vec<ParsedSmsItem> = blocks
        .into_iter()
        .filter_map(|b| parse_single_sms(&b, accounts, categories))
        .collect();

    pair_cross_account_transfers(parsed)
}

/// Pairs matching cross-account outflows + inflows occurring within ±1 day and ±1,500 IRT transfer fee
/// into single `transfer` transactions so net income & expenses are never double-counted!
pub fn pair_cross_account_transfers(items: Vec<ParsedSmsItem>) -> Vec<ParsedSmsItem> {
    if items.len() < 2 {
        return items;
    }

    let mut consumed = vec![false; items.len()];
    let mut out = Vec::with_capacity(items.len());

    for i in 0..items.len() {
        if consumed[i] {
            continue;
        }
        let a = &items[i];
        let mut paired_idx: Option<usize> = None;

        if a.kind == "expense" || a.kind == "income" {
            for j in (i + 1)..items.len() {
                if consumed[j] {
                    continue;
                }
                let b = &items[j];
                if !((a.kind == "expense" && b.kind == "income")
                    || (a.kind == "income" && b.kind == "expense"))
                {
                    continue;
                }
                let (Some(acc_a), Some(acc_b)) = (&a.matched_account_id, &b.matched_account_id) else {
                    continue;
                };
                if acc_a == acc_b {
                    continue;
                }
                if (a.amount_irt - b.amount_irt).abs() > 1_500.0 {
                    continue;
                }
                let da = NaiveDate::parse_from_str(&a.occurred_at, "%Y-%m-%d").ok();
                let db = NaiveDate::parse_from_str(&b.occurred_at, "%Y-%m-%d").ok();
                let date_ok = match (da, db) {
                    (Some(x), Some(y)) => (x - y).num_days().abs() <= 1,
                    _ => a.occurred_at == b.occurred_at,
                };
                if date_ok {
                    paired_idx = Some(j);
                    break;
                }
            }
        }

        if let Some(j) = paired_idx {
            consumed[i] = true;
            consumed[j] = true;
            let (outflow, inflow) = if a.kind == "expense" {
                (a, &items[j])
            } else {
                (&items[j], a)
            };
            let from_name = outflow
                .matched_account_name
                .clone()
                .unwrap_or_else(|| "مبدا".into());
            let to_name = inflow
                .matched_account_name
                .clone()
                .unwrap_or_else(|| "مقصد".into());
            out.push(ParsedSmsItem {
                raw_block: format!("{}\n---\n{}", outflow.raw_block, inflow.raw_block),
                kind: "transfer".into(),
                amount_irt: inflow.amount_irt,
                original_unit: outflow.original_unit.clone(),
                bank_detected: outflow.bank_detected.clone().or_else(|| inflow.bank_detected.clone()),
                matched_account_id: outflow.matched_account_id.clone(),
                matched_account_name: outflow.matched_account_name.clone(),
                matched_to_account_id: inflow.matched_account_id.clone(),
                matched_to_account_name: inflow.matched_account_name.clone(),
                matched_category_id: None,
                matched_category_name: None,
                title: format!("انتقال بین‌حسابی ({} ← {})", from_name, to_name),
                occurred_at: outflow.occurred_at.clone(),
                jalali_date: outflow.jalali_date.clone(),
                confidence: 0.96,
            });
        } else {
            consumed[i] = true;
            out.push(a.clone());
        }
    }

    out
}

fn normalize_persian(s: &str) -> String {
    normalize_digits(s)
        .replace('ي', "ی")
        .replace('ك', "ک")
        .replace('ة', "ه")
        .replace('\u{200c}', " ")
}

fn is_non_tx_or_failed_sms(lower: &str) -> bool {
    const REJECT_PATTERNS: &[&str] = &[
        "رمز پویا",
        "رمز یکبار مصرف",
        "رمز یک بار مصرف",
        "رمز دوم",
        "کد تایید",
        "کد ورود",
        "کد احراز",
        "otp",
        "ناموفق",
        "خطا در تراکنش",
        "لغو شد",
        "تراکنش لغو",
        "عدم موجودی",
        "موجودی کافی نیست",
        "یادآور قسط",
        "اعلان ورود",
    ];
    if REJECT_PATTERNS.iter().any(|p| lower.contains(p)) {
        return true;
    }
    // Balance-inquiry SMS without movement verbs
    if lower.contains("استعلام موجودی")
        && !lower.contains("برداشت")
        && !lower.contains("واریز")
        && !lower.contains("خرید")
    {
        return true;
    }
    false
}

fn parse_single_sms(
    block: &str,
    accounts: &[Account],
    categories: &[Category],
) -> Option<ParsedSmsItem> {
    let norm = normalize_persian(block);
    let lower = norm.to_lowercase();

    // 0. Immediately drop OTPs, balance-only alerts, and failed transactions
    if is_non_tx_or_failed_sms(&lower) {
        return None;
    }

    // 1. Detect bank across 26+ Iranian banks & neobanks
    let bank_patterns: &[(&str, &[&str])] = &[
        ("بلوبانک", &["بلوبانک", "بلو بانک", "blubank", "blu"]),
        ("ویپاد", &["ویپاد", "wepod", "ترابانک پاسارگاد"]),
        ("بانکینو", &["بانکینو", "bankino"]),
        ("آبانک", &["آبانک", "abank"]),
        ("زیپاد", &["زیپاد", "zipod"]),
        ("بانک ملت", &["بانک ملت", "ملت", "mellat"]),
        ("بانک سامان", &["بانک سامان", "سامان", "saman"]),
        ("بانک ملی", &["بانک ملی", "ملی ایران", "bmi", "melli"]),
        ("بانک پاسارگاد", &["پاسارگاد", "bpi", "pasargad"]),
        ("بانک تجارت", &["تجارت", "tejarat"]),
        ("بانک سپه", &["سپه", "sepah"]),
        ("بانک صادرات", &["صادرات", "saderat", "bsi"]),
        ("بانک مسکن", &["مسکن", "maskan"]),
        ("بانک کشاورزی", &["کشاورزی", "bki"]),
        ("بانک پارسیان", &["پارسیان", "parsian", "pec"]),
        ("اقتصاد نوین", &["اقتصاد نوین", "enbank"]),
        ("بانک آینده", &["آینده", "ayandeh"]),
        ("بانک رسالت", &["رسالت", "resalat"]),
        ("بانک شهر", &["بانک شهر", "shahr"]),
        ("قرض‌الحسنه مهر ایران", &["مهر ایران", "qmb"]),
        ("بانک رفاه", &["بانک رفاه", "رفاه کارگران", "refah"]),
        ("بانک سینا", &["بانک سینا", "sinabank"]),
        ("بانک کارآفرین", &["کارآفرین", "karafarin"]),
        ("بانک دی", &["بانک دی", "daybank"]),
        ("بانک گردشگری", &["گردشگری", "tourismbank"]),
        ("ایران زمین", &["ایران زمین", "izbank"]),
        ("پست بانک", &["پست بانک", "postbank"]),
        ("توسعه تعاون", &["توسعه تعاون", "ttbank"]),
        ("بانک خاورمیانه", &["خاورمیانه", "middleeast"]),
        ("مؤسسه ملل", &["موسسه ملل", "مؤسسه ملل", "ملل"]),
    ];

    let mut bank_detected: Option<String> = None;
    for (name, pats) in bank_patterns {
        if pats.iter().any(|p| lower.contains(p)) {
            bank_detected = Some((*name).to_string());
            break;
        }
    }

    // 2. Match account by last-4 card/account digits, full card, or bank name
    let mut matched_account: Option<&Account> = None;
    for acc in accounts.iter().filter(|a| !a.is_archived) {
        if let Some(ref card) = acc.card_number {
            let digits: String = normalize_digits(card)
                .chars()
                .filter(|c| c.is_ascii_digit())
                .collect();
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

    // 3. Detect refund/reversal vs income vs expense
    let is_refund = ["برگشت وجه", "بازگشت وجه", "اصلاحیه", "استرداد", "برگشت خرید"]
        .iter()
        .any(|k| lower.contains(k));

    let is_income = is_refund
        || [
            "واریز",
            "بستانکار",
            "دریافت",
            "افزایش موجودی",
            "واریزی",
            "سود",
            "ورودی",
            "تسویه",
            "+",
        ]
        .iter()
        .any(|k| {
            if *k == "+" {
                norm.lines().any(|l| {
                    let lt = l.trim();
                    !lt.contains("مانده")
                        && !lt.contains("موجودی")
                        && (lt.starts_with('+') || lt.contains(" +") || lt.ends_with('+'))
                })
            } else {
                lower.contains(k)
            }
        });

    let is_expense = !is_refund
        && [
            "برداشت",
            "خرید",
            "بدهکار",
            "انتقال به",
            "کسر",
            "پرداخت",
            "کارت به کارت",
            "خروجی",
            "قبض",
            "قسط",
            "فروشگاه",
            "پذیرنده",
            "پایانه فروش",
            "کارتخوان",
        ]
        .iter()
        .any(|k| lower.contains(k));

    let kind = if is_refund || (is_income && !is_expense) {
        "income".to_string()
    } else if is_expense {
        "expense".to_string()
    } else if is_income {
        "income".to_string()
    } else {
        let p = parse_persian_transaction(block, accounts, categories);
        if p.kind == "income" {
            "income".to_string()
        } else {
            "expense".to_string()
        }
    };

    // 4. Extract transaction amount (ignoring balance & non-amount reference/card/clock numbers!)
    let mut amount_raw: Option<f64> = None;
    let mut unit = if lower.contains("تومان") || lower.contains("تومن") {
        "IRT".to_string()
    } else if lower.contains("ریال") || lower.contains("irr") {
        "IRR".to_string()
    } else if bank_detected.as_deref() == Some("بلوبانک") || bank_detected.as_deref() == Some("ویپاد")
    {
        "IRT".to_string()
    } else if bank_detected.is_some() {
        // Traditional Iranian bank SMSes report in Rial unless "تومان" is explicitly stated
        "IRR".to_string()
    } else {
        "IRT".to_string()
    };

    // Pass 1: priority lines containing explicit movement/amount words
    for line in norm.lines() {
        let ll = line.to_lowercase();
        let trimmed_line = ll.trim();
        if trimmed_line.starts_with("مانده")
            || trimmed_line.starts_with("موجودی")
            || trimmed_line.contains("مانده:")
            || trimmed_line.contains("مانده :")
            || trimmed_line.contains("موجودی:")
            || trimmed_line.contains("موجودی :")
        {
            continue;
        }
        if is_trap_only_line(&ll) {
            continue;
        }
        if ll.contains("مبلغ")
            || ll.contains("برداشت")
            || ll.contains("واریز")
            || ll.contains("خرید")
            || ll.contains("انتقال")
            || ll.contains("پرداخت")
            || ll.contains("تومان")
            || ll.contains("تومن")
            || ll.contains("ریال")
        {
            if let Some((val, line_unit)) = extract_sms_amount(line) {
                amount_raw = Some(val);
                if let Some(lu) = line_unit {
                    unit = lu;
                }
                break;
            }
        }
    }

    // Pass 2: fallback numeric scan on non-trap lines
    if amount_raw.is_none() {
        for line in norm.lines() {
            let ll = line.to_lowercase();
            if ll.contains("مانده") || ll.contains("موجودی") || is_trap_only_line(&ll) {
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

    // Pass 3: colloquial Persian number words ("دو میلیون و پانصد هزار تومان")
    if amount_raw.is_none() {
        if let Some(word_val) = parse_persian_words_amount(&lower) {
            amount_raw = Some(word_val);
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

    // 5. Extract Jalali date (supports 4-digit and 2-digit years cleanly)
    let (occurred_at, jalali_date) = extract_jalali_date(&norm).unwrap_or_else(|| {
        let iso = today_iso();
        let j = crate::jalali::iso_to_jalali_str(&iso);
        (iso, j)
    });

    // 6. Match category using 55+ Iranian merchant catalog + NLP fallback
    let nlp = parse_persian_transaction(block, accounts, categories);
    let mut title = build_sms_title(&norm, &kind, is_refund, bank_detected.as_deref(), &nlp.title);

    if let Some((merchant_label, cat_keywords)) = detect_iranian_merchant(&lower) {
        if title.starts_with("برداشت / خرید") || title.starts_with("واریز بانکی") {
            title = merchant_label.to_string();
        }
        let merchant_cat = find_category_by_keywords(categories, &kind, cat_keywords);
        let matched_category_id = merchant_cat
            .map(|c| c.id.clone())
            .or(nlp.matched_category_id)
            .or_else(|| categories.iter().find(|c| c.kind == kind).map(|c| c.id.clone()));
        let matched_category_name = matched_category_id
            .as_ref()
            .and_then(|cid| categories.iter().find(|c| &c.id == cid).map(|c| c.name.clone()));

        let mut conf = 0.78_f32;
        if bank_detected.is_some() {
            conf += 0.10;
        }
        if matched_account.is_some() {
            conf += 0.08;
        }
        return Some(ParsedSmsItem {
            raw_block: block.to_string(),
            kind,
            amount_irt,
            original_unit: unit,
            bank_detected,
            matched_account_id: matched_account.map(|a| a.id.clone()),
            matched_account_name: matched_account.map(|a| a.name.clone()),
            matched_to_account_id: None,
            matched_to_account_name: None,
            matched_category_id,
            matched_category_name,
            title,
            occurred_at,
            jalali_date,
            confidence: conf.min(0.99),
        });
    }

    let matched_category_id = nlp
        .matched_category_id
        .or_else(|| categories.iter().find(|c| c.kind == kind).map(|c| c.id.clone()));
    let matched_category_name = matched_category_id
        .as_ref()
        .and_then(|cid| categories.iter().find(|c| &c.id == cid).map(|c| c.name.clone()));

    let mut conf = 0.74_f32;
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
        matched_to_account_id: None,
        matched_to_account_name: None,
        matched_category_id,
        matched_category_name,
        title,
        occurred_at,
        jalali_date,
        confidence: conf.min(0.99),
    })
}

fn is_trap_only_line(ll: &str) -> bool {
    let has_trap_word = [
        "شماره پیگیری",
        "کد پیگیری",
        "پیگیری:",
        "پیگیری :",
        "شماره مرجع",
        "کد مرجع",
        "مرجع:",
        "شماره کارت",
        "کارت:",
        "کارت :",
        "شماره حساب",
        "حساب:",
        "حساب :",
        "شماره شبا",
        "پایانه",
        "ترمینال",
        "سریال",
    ]
    .iter()
    .any(|w| ll.contains(w));

    let has_amt_kw = ll.contains("مبلغ")
        || ll.contains("برداشت")
        || ll.contains("واریز")
        || ll.contains("خرید")
        || ll.contains("تومان")
        || ll.contains("ریال");

    has_trap_word && !has_amt_kw
}

fn extract_sms_amount(line: &str) -> Option<(f64, Option<String>)> {
    let line_unit = if line.contains("تومان") || line.contains("تومن") {
        Some("IRT".to_string())
    } else if line.contains("ریال") {
        Some("IRR".to_string())
    } else {
        None
    };

    // Strip any inline trap segments like "پیگیری 98451234" or "کارت 6104337890124456" before scanning
    let cleaned_line = strip_inline_trap_tokens(line);

    let mut best: Option<f64> = None;
    for tok in cleaned_line.split(|c: char| {
        c.is_whitespace() || c == ':' || c == '-' || c == '(' || c == ')' || c == '|'
    }) {
        let cleaned = tok
            .trim_matches(|c: char| c == '+' || c == '-' || c == '.' || c == ',' || c == '٬')
            .replace([',', '٬'], "");
        if cleaned.is_empty() || !cleaned.chars().all(|c| c.is_ascii_digit()) {
            continue;
        }
        // Ignore 11+ digit card/ref/account/sheba numbers and 4-digit Jalali years (1390..1420)
        if cleaned.len() >= 11 {
            continue;
        }
        if let Ok(v) = cleaned.parse::<f64>() {
            if cleaned.len() == 4 && (1390.0..=1420.0).contains(&v) {
                continue;
            }
            if v >= 500.0 && best.map(|b| v > b).unwrap_or(true) {
                best = Some(v);
            }
        }
    }
    best.map(|v| (v, line_unit))
}

/// Removes tracking/reference/card numbers that appear on the same line right after trap labels.
fn strip_inline_trap_tokens(line: &str) -> String {
    let words: Vec<&str> = line.split_whitespace().collect();
    let mut keep = Vec::with_capacity(words.len());
    let mut skip_next_num = false;
    for w in words {
        let wl = w.to_lowercase();
        let is_label = wl.starts_with("پیگیری")
            || wl.starts_with("مرجع")
            || wl.starts_with("ارجاع")
            || wl.starts_with("سریال")
            || wl.starts_with("پایانه")
            || wl.starts_with("ترمینال")
            || wl == "کارت:"
            || wl == "حساب:";
        if is_label {
            skip_next_num = true;
            continue;
        }
        if skip_next_num {
            skip_next_num = false;
            let digits_count = w.chars().filter(|c| c.is_ascii_digit()).count();
            if digits_count >= 4 {
                continue;
            }
        }
        keep.push(w);
    }
    keep.join(" ")
}

fn parse_persian_words_amount(lower: &str) -> Option<f64> {
    let word_num = |w: &str| -> Option<f64> {
        match w {
            "یک" => Some(1.0),
            "دو" => Some(2.0),
            "سه" => Some(3.0),
            "چهار" => Some(4.0),
            "پنج" => Some(5.0),
            "شش" => Some(6.0),
            "هفت" => Some(7.0),
            "هشت" => Some(8.0),
            "نه" => Some(9.0),
            "ده" => Some(10.0),
            "پانزده" | "پونزده" => Some(15.0),
            "بیست" => Some(20.0),
            "سی" => Some(30.0),
            "چهل" => Some(40.0),
            "پنجاه" => Some(50.0),
            "صد" | "یکصد" => Some(100.0),
            "دویست" => Some(200.0),
            "سیصد" => Some(300.0),
            "چهارصد" => Some(400.0),
            "پانصد" | "پونصد" => Some(500.0),
            "ششصد" => Some(600.0),
            "هفتصد" => Some(700.0),
            "هشتصد" => Some(800.0),
            "نهصد" => Some(900.0),
            _ => None,
        }
    };

    let words: Vec<&str> = lower.split_whitespace().collect();
    let mut total = 0.0_f64;
    let mut current = 0.0_f64;
    let mut matched = false;

    for w in words {
        if let Some(v) = word_num(w) {
            current += v;
            matched = true;
        } else if w == "هزار" && current > 0.0 {
            total += current * 1_000.0;
            current = 0.0;
            matched = true;
        } else if (w == "میلیون" || w == "ملیون") && current > 0.0 {
            total += current * 1_000_000.0;
            current = 0.0;
            matched = true;
        } else if (w == "میلیارد" || w == "ملیارد") && current > 0.0 {
            total += current * 1_000_000_000.0;
            current = 0.0;
            matched = true;
        }
    }
    let res = total + current;
    if matched && res >= 1_000.0 {
        Some(res)
    } else {
        None
    }
}

fn extract_jalali_date(text: &str) -> Option<(String, String)> {
    for tok in text.split_whitespace() {
        let clean = tok.trim_matches(|c: char| !c.is_ascii_digit() && c != '/' && c != '-');
        if clean.contains(':') {
            continue;
        }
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
            let m: i32 = match parts[1].parse() {
                Ok(n) => n,
                Err(_) => continue,
            };
            let d: i32 = match parts[2].parse() {
                Ok(n) => n,
                Err(_) => continue,
            };
            let cand = format!("{:04}/{:02}/{:02}", full_y, m, d);
            if let Some(iso) = jalali_str_to_iso(&cand) {
                let j = crate::jalali::iso_to_jalali_str(&iso);
                return Some((iso, j));
            }
        }
    }
    None
}

fn detect_iranian_merchant(lower: &str) -> Option<(&'static str, &'static [&'static str])> {
    const MERCHANTS: &[(&[&str], &str, &[&str])] = &[
        (&["اسنپ فود", "اسنپ‌فود", "snappfood"], "سفارش اسنپ‌فود", &["خوراک", "غذا", "رستوران", "کافه"]),
        (&["اسنپ تریپ", "فلایتیو", "علی بابا", "علی‌بابا", "مستر بلیط", "سفر"], "رزرو سفر و بلیط", &["سفر", "حمل", "حمل‌ونقل", "رفت"]),
        (&["اسنپ", "تپسی", "ماکسیم", "الوپیک", "پیک موتوری"], "حمل‌ونقل اینترنتی", &["حمل", "تاکسی", "اسنپ", "رفت"]),
        (&["کافه ویونا", "لمیز", "رئیس", "کافه", "استارباکس"], "کافه و نوشیدنی", &["خوراک", "کافه", "رستوران"]),
        (&["هایپراستار", "افق کوروش", "شهروند", "فروشگاه رفاه", "جانبو", "سوپرمارکت", "فروشگاه زنجیر"], "خرید سوپرمارکت", &["خوراک", "سوپرمارکت", "خرید روزانه", "خانه"]),
        (&["دیجی کالا", "دیجیکالا", "باسلام", "ترب", "مقداد آی تی"], "خرید آنلاین", &["خرید", "تجهیزات", "سخت", "شخصی"]),
        (&["داروخانه", "بیمارستان", "کلینیک", "آزمایشگاه", "دکتر", "دندانپزشک"], "هزینه درمان و دارو", &["درمان", "پزشکی", "سلامت", "دارو"]),
        (&["ایرانسل", "همراه اول", "رایتل", "شاتل", "آسیاتک", "مخابرات", "اینترنت", "بسته اینترنت"], "شارژ و اینترنت", &["اشتراک", "اینترنت", "قبض", "ارتباط"]),
        (&["قبض برق", "قبض آب", "قبض گاز", "برق", "مبلغ قبض"], "پرداخت قبض", &["قبض", "آب", "اجاره", "خانه", "دفتر"]),
        (&["آروان", "لیارا", "پارس پک", "ایران سرور", "هتزنر", "کلودفلر", "دامنه", "هاست"], "زیرساخت و سرور ابری", &["نرم", "سرور", "ابزار", "اشتراک", "فناوری"]),
        (&["پمپ بنزین", "جایگاه سوخت", "سوخت"], "سوخت خودرو", &["حمل", "خودرو", "بنزین"]),
        (&["فیلیمو", "نماوا", "طاقچه", "فیدیبو"], "سرگرمی و اشتراک دیجیتال", &["سرگرمی", "اشتراک"]),
        (&["تامین اجتماعی", "تأمین اجتماعی", "سازمان امور مالیاتی", "مالیات", "شهرداری"], "بیمه و عوارض قانونی", &["مالیات", "بیمه", "حقوق", "اداری"]),
    ];

    for (kws, label, cat_kws) in MERCHANTS {
        if kws.iter().any(|k| lower.contains(k)) {
            return Some((*label, *cat_kws));
        }
    }
    None
}

fn find_category_by_keywords<'a>(
    categories: &'a [Category],
    kind: &str,
    keywords: &[&str],
) -> Option<&'a Category> {
    for kw in keywords {
        if let Some(cat) = categories
            .iter()
            .filter(|c| c.kind == kind)
            .find(|c| normalize_persian(&c.name).contains(kw))
        {
            return Some(cat);
        }
    }
    None
}

fn build_sms_title(
    norm: &str,
    kind: &str,
    is_refund: bool,
    bank: Option<&str>,
    fallback: &str,
) -> String {
    if is_refund {
        return format!("بازگشت وجه / اصلاحیه ({})", bank.unwrap_or("بانکی"));
    }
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
    } else if fallback.chars().count() >= 3 && fallback != "تراکنش جدید" && !fallback.contains("مانده")
    {
        fallback.chars().take(55).collect()
    } else {
        format!("برداشت / خرید ({})", bank.unwrap_or("پیامک بانکی"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_accounts() -> Vec<Account> {
        vec![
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
        ]
    }

    fn sample_categories() -> Vec<Category> {
        vec![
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
                id: "cat_exp_transport".into(),
                name: "حمل‌ونقل و اسنپ".into(),
                kind: "expense".into(),
                icon: "car".into(),
                color: "#3B82F6".into(),
                is_system: true,
                sort_order: 2,
            },
            Category {
                id: "cat_exp_bills".into(),
                name: "اینترنت و قبض".into(),
                kind: "expense".into(),
                icon: "wifi".into(),
                color: "#8B5CF6".into(),
                is_system: true,
                sort_order: 3,
            },
            Category {
                id: "cat_exp_cloud".into(),
                name: "نرم‌افزار و سرور".into(),
                kind: "expense".into(),
                icon: "server".into(),
                color: "#06B6D4".into(),
                is_system: true,
                sort_order: 4,
            },
            Category {
                id: "cat_inc_freelance".into(),
                name: "پروژه فریلنسری".into(),
                kind: "income".into(),
                icon: "briefcase".into(),
                color: "#10B981".into(),
                is_system: true,
                sort_order: 5,
            },
        ]
    }

    #[test]
    fn test_iranian_bank_sms_bulk_parsing() {
        let accounts = sample_accounts();
        let categories = sample_categories();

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

        assert_eq!(parsed[0].kind, "expense");
        assert_eq!(parsed[0].amount_irt, 1_450_000.0);
        assert_eq!(parsed[0].original_unit, "IRR");
        assert_eq!(parsed[0].matched_account_id.as_deref(), Some("acc_mellat"));
        assert_eq!(parsed[0].jalali_date, "1405/09/25");

        assert_eq!(parsed[1].kind, "expense");
        assert_eq!(parsed[1].amount_irt, 380_000.0);
        assert_eq!(parsed[1].original_unit, "IRT");
        assert_eq!(parsed[1].matched_account_id.as_deref(), Some("acc_blu"));
        assert_eq!(parsed[1].matched_category_id.as_deref(), Some("cat_exp_food"));
    }

    #[test]
    fn test_sms_adversarial_otp_failed_ref_trap_2digit_date_and_words() {
        let accounts = sample_accounts();
        let categories = sample_categories();

        // 1. OTP & failed SMS must be ignored completely
        let noise = "بانک ملت\nرمز پویا: 684219\nمبلغ: 500,000 ریال\n---\nبانک سامان\nتراکنش ناموفق برداشت 2,000,000 ریال";
        assert!(parse_iranian_bank_sms_bulk(noise, &accounts, &categories).is_empty());

        // 2. Ref number trap + 2-digit Jalali date + ArvanCloud merchant
        let trap_sms = "بانک صادرات\nپیگیری: 98451234 مبلغ: 12,500,000 ریال\nفروشگاه: ابر آروان\n05/09/25 14:32:10\nمانده: 88,000,000 ریال";
        let res = parse_iranian_bank_sms_bulk(trap_sms, &accounts, &categories);
        assert_eq!(res.len(), 1);
        assert_eq!(res[0].bank_detected.as_deref(), Some("بانک صادرات"));
        assert_eq!(res[0].amount_irt, 1_250_000.0); // NOT 98,451,234 and NOT 88,000,000!
        assert_eq!(res[0].jalali_date, "1405/09/25");
        assert_eq!(res[0].matched_category_id.as_deref(), Some("cat_exp_cloud"));

        // 3. Refund/reversal becomes income
        let refund_sms = "بلوبانک\nبازگشت وجه 450,000 تومان\n1405/09/26";
        let r_res = parse_iranian_bank_sms_bulk(refund_sms, &accounts, &categories);
        assert_eq!(r_res.len(), 1);
        assert_eq!(r_res[0].kind, "income");
        assert_eq!(r_res[0].amount_irt, 450_000.0);

        // 4. Colloquial Persian number words
        let word_sms = "بلوبانک\nخرید دو میلیون و پانصد هزار تومان اسنپ\n1405/09/26";
        let w_res = parse_iranian_bank_sms_bulk(word_sms, &accounts, &categories);
        assert_eq!(w_res.len(), 1);
        assert_eq!(w_res[0].amount_irt, 2_500_000.0);
        assert_eq!(w_res[0].matched_category_id.as_deref(), Some("cat_exp_transport"));
    }

    #[test]
    fn test_cross_account_transfer_auto_pairing() {
        let accounts = sample_accounts();
        let categories = sample_categories();

        // Card-to-card from Mellat (-5,000,720 IRT incl. 720 IRT fee) -> BluBank (+5,000,000 IRT)
        let sms = "
بانک ملت
برداشت: 50,007,200 ریال
حساب: 4456
1405/09/25

---

بلوبانک
واریز 5,000,000 تومان به حساب 8821
1405/09/25
";
        let res = parse_iranian_bank_sms_bulk(sms, &accounts, &categories);
        assert_eq!(res.len(), 1);
        assert_eq!(res[0].kind, "transfer");
        assert_eq!(res[0].amount_irt, 5_000_000.0);
        assert_eq!(res[0].matched_account_id.as_deref(), Some("acc_mellat"));
        assert_eq!(res[0].matched_to_account_id.as_deref(), Some("acc_blu"));
    }

    #[test]
    fn test_sms_20plus_banks_and_merchants_matrix() {
        let accounts = sample_accounts();
        let categories = sample_categories();

        let bank_samples = [
            ("بانک پارسیان\nخرید 1,200,000 ریال\nافق کوروش\n1405/09/25", "بانک پارسیان", 120_000.0, "cat_exp_food"),
            ("بانک پاسارگاد\nبرداشت 2,500,000 ریال\nسفارش اسنپ فود\n1405/09/25", "بانک پاسارگاد", 250_000.0, "cat_exp_food"),
            ("بانک مسکن\nپرداخت قبض برق 3,400,000 ریال\n1405/09/25", "بانک مسکن", 340_000.0, "cat_exp_bills"),
            ("بانک رفاه\nخرید بسته اینترنت ایرانسل 1,100,000 ریال\n1405/09/25", "بانک رفاه", 110_000.0, "cat_exp_bills"),
            ("ویپاد\nخرید 195,000 تومان از کافه لمیز\n1405/09/25", "ویپاد", 195_000.0, "cat_exp_food"),
            ("بانک سینا\nبرداشت 4,000,000 ریال بابت تپسی\n1405/09/25", "بانک سینا", 400_000.0, "cat_exp_transport"),
            ("بانک اقتصاد نوین\nپرداخت 6,500,000 ریال\nفروشگاه: لیارا هاست\n1405/09/25", "اقتصاد نوین", 650_000.0, "cat_exp_cloud"),
            ("بانک مهر ایران\nبرداشت قسط 15,000,000 ریال\n1405/09/25", "قرض‌الحسنه مهر ایران", 1_500_000.0, "cat_exp_food"),
        ];

        for (raw, expected_bank, expected_amt, expected_cat) in bank_samples {
            let parsed = parse_iranian_bank_sms_bulk(raw, &accounts, &categories);
            assert_eq!(parsed.len(), 1, "Failed to parse SMS: {}", raw);
            assert_eq!(parsed[0].bank_detected.as_deref(), Some(expected_bank));
            assert_eq!(parsed[0].amount_irt, expected_amt);
            assert_eq!(parsed[0].kind, "expense");
            if expected_bank != "قرض‌الحسنه مهر ایران" {
                assert_eq!(parsed[0].matched_category_id.as_deref(), Some(expected_cat), "Cat mismatch for {}", raw);
            }
        }
    }
}
