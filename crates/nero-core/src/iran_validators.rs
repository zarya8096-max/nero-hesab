use crate::jalali::normalize_digits;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ValidationResult {
    pub kind: String,
    pub normalized: String,
    pub valid: bool,
    pub bank_name: Option<String>,
    pub message_fa: String,
}

/// Validates a 10-digit Iranian National Code (کد ملی) using the official Mod-11 check digit algorithm.
pub fn validate_iranian_national_code(raw: &str) -> ValidationResult {
    let digits: String = normalize_digits(raw)
        .chars()
        .filter(|c| c.is_ascii_digit())
        .collect();

    if digits.len() != 10 {
        return ValidationResult {
            kind: "national_code".into(),
            normalized: digits,
            valid: false,
            bank_name: None,
            message_fa: "کد ملی باید دقیقاً ۱۰ رقم باشد".into(),
        };
    }

    let bytes = digits.as_bytes();
    if bytes.iter().all(|&b| b == bytes[0]) {
        return ValidationResult {
            kind: "national_code".into(),
            normalized: digits,
            valid: false,
            bank_name: None,
            message_fa: "کد ملی با ارقام تکراری معتبر نیست".into(),
        };
    }

    let sum: u32 = bytes[..9]
        .iter()
        .enumerate()
        .map(|(i, &b)| (b - b'0') as u32 * (10 - i as u32))
        .sum();
    let rem = sum % 11;
    let check = (bytes[9] - b'0') as u32;
    let valid = (rem < 2 && check == rem) || (rem >= 2 && check == 11 - rem);

    ValidationResult {
        kind: "national_code".into(),
        normalized: digits,
        valid,
        bank_name: None,
        message_fa: if valid {
            "کد ملی معتبر است (Mod-11)".into()
        } else {
            "رقم کنترل کد ملی نادرست است".into()
        },
    }
}

/// Validates an 11-digit Iranian Corporate Legal National ID (شناسه ملی اشخاص حقوقی).
pub fn validate_iranian_legal_id(raw: &str) -> ValidationResult {
    let digits: String = normalize_digits(raw)
        .chars()
        .filter(|c| c.is_ascii_digit())
        .collect();

    if digits.len() != 11 {
        return ValidationResult {
            kind: "legal_id".into(),
            normalized: digits,
            valid: false,
            bank_name: None,
            message_fa: "شناسه ملی شرکتی باید دقیقاً ۱۱ رقم باشد".into(),
        };
    }

    let bytes = digits.as_bytes();
    if bytes.iter().all(|&b| b == bytes[0]) {
        return ValidationResult {
            kind: "legal_id".into(),
            normalized: digits,
            valid: false,
            bank_name: None,
            message_fa: "شناسه ملی با ارقام تکراری معتبر نیست".into(),
        };
    }

    let dec = (bytes[9] - b'0') as u32 + 2;
    let weights = [29u32, 27, 23, 19, 17, 29, 27, 23, 19, 17];
    let sum: u32 = bytes[..10]
        .iter()
        .enumerate()
        .map(|(i, &b)| ((b - b'0') as u32 + dec) * weights[i])
        .sum();
    let mut rem = sum % 11;
    if rem == 10 {
        rem = 0;
    }
    let check = (bytes[10] - b'0') as u32;
    let valid = rem == check;

    ValidationResult {
        kind: "legal_id".into(),
        normalized: digits,
        valid,
        bank_name: None,
        message_fa: if valid {
            "شناسه ملی حقوقی معتبر است".into()
        } else {
            "رقم کنترل شناسه ملی حقوقی نادرست است".into()
        },
    }
}

/// Maps 6-digit (and 8-digit neobank) Iranian Shetab card BINs to official bank names.
pub fn lookup_iranian_card_bin(digits: &str) -> Option<&'static str> {
    if digits.len() >= 8 && &digits[..8] == "62198619" {
        return Some("بلوبانک (سامان)");
    }
    if digits.len() < 6 {
        return None;
    }
    match &digits[..6] {
        "603799" => Some("بانک ملی ایران"),
        "589210" => Some("بانک سپه"),
        "627648" | "207177" => Some("بانک توسعه صادرات"),
        "627961" => Some("بانک صنعت و معدن"),
        "603770" | "639217" => Some("بانک کشاورزی"),
        "628023" => Some("بانک مسکن"),
        "627760" => Some("پست بانک ایران"),
        "502908" => Some("بانک توسعه تعاون"),
        "627412" => Some("بانک اقتصاد نوین"),
        "622106" | "639194" | "627884" => Some("بانک پارسیان"),
        "502229" | "639347" => Some("بانک پاسارگاد"),
        "627488" | "502910" => Some("بانک کارآفرین"),
        "621986" => Some("بانک سامان"),
        "639346" => Some("بانک سینا"),
        "639607" => Some("بانک سرمایه"),
        "504706" | "502806" => Some("بانک شهر"),
        "502938" => Some("بانک دی"),
        "603769" => Some("بانک صادرات ایران"),
        "610433" | "991975" => Some("بانک ملت"),
        "627353" | "585983" => Some("بانک تجارت"),
        "589463" => Some("بانک رفاه کارگران"),
        "627381" => Some("بانک انصار (سپه)"),
        "639370" => Some("بانک مهر اقتصاد (سپه)"),
        "606373" => Some("بانک قرض‌الحسنه مهر ایران"),
        "504172" => Some("بانک قرض‌الحسنه رسالت"),
        "636214" => Some("بانک آینده"),
        "505785" => Some("بانک ایران زمین"),
        "505416" => Some("بانک گردشگری"),
        "636949" => Some("بانک حکمت ایرانیان (سپه)"),
        "505801" => Some("بانک کوثر (سپه)"),
        "585947" => Some("بانک خاورمیانه"),
        "628157" => Some("مؤسسه اعتباری ملل"),
        "639599" => Some("بانک قوامین (سپه)"),
        _ => None,
    }
}

/// Validates a 16-digit Iranian bank card via Luhn checksum and resolves issuing bank from BIN.
pub fn validate_iranian_card(raw: &str) -> ValidationResult {
    let digits: String = normalize_digits(raw)
        .chars()
        .filter(|c| c.is_ascii_digit())
        .collect();

    if digits.len() != 16 {
        return ValidationResult {
            kind: "card".into(),
            normalized: digits,
            valid: false,
            bank_name: None,
            message_fa: "شماره کارت بانکی باید ۱۶ رقم باشد".into(),
        };
    }

    let formatted = format!(
        "{}-{}-{}-{}",
        &digits[0..4],
        &digits[4..8],
        &digits[8..12],
        &digits[12..16]
    );
    let bank = lookup_iranian_card_bin(&digits).map(String::from);

    let sum: u32 = digits
        .bytes()
        .enumerate()
        .map(|(i, b)| {
            let mut d = (b - b'0') as u32;
            if i % 2 == 0 {
                d *= 2;
                if d > 9 {
                    d -= 9;
                }
            }
            d
        })
        .sum();
    let valid = sum % 10 == 0 && !digits.bytes().all(|b| b == digits.as_bytes()[0]);

    let message_fa = if valid {
        match &bank {
            Some(b) => format!("{} — شماره کارت معتبر است (Luhn)", b),
            None => "شماره کارت معتبر است (Luhn)".into(),
        }
    } else {
        "رقم کنترل شماره کارت نادرست است (Luhn نامعتبر)".into()
    };

    ValidationResult {
        kind: "card".into(),
        normalized: formatted,
        valid,
        bank_name: bank,
        message_fa,
    }
}

/// Maps 3-digit Central Bank of Iran (CBI) Sheba bank code to official bank name.
pub fn lookup_iranian_sheba_bank(code3: &str) -> Option<&'static str> {
    match code3 {
        "010" => Some("بانک مرکزی"),
        "011" => Some("بانک صنعت و معدن"),
        "012" => Some("بانک ملت"),
        "013" => Some("بانک رفاه کارگران"),
        "014" => Some("بانک مسکن"),
        "015" => Some("بانک سپه"),
        "016" => Some("بانک کشاورزی"),
        "017" => Some("بانک ملی ایران"),
        "018" => Some("بانک تجارت"),
        "019" => Some("بانک صادرات ایران"),
        "020" => Some("بانک توسعه صادرات"),
        "021" => Some("پست بانک ایران"),
        "022" => Some("بانک توسعه تعاون"),
        "051" => Some("مؤسسه اعتباری توسعه"),
        "052" => Some("بانک قوامین (سپه)"),
        "053" => Some("بانک کارآفرین"),
        "054" => Some("بانک پارسیان"),
        "055" => Some("بانک اقتصاد نوین"),
        "056" => Some("بانک سامان"),
        "057" => Some("بانک پاسارگاد"),
        "058" => Some("بانک سرمایه"),
        "059" => Some("بانک سینا"),
        "060" => Some("بانک قرض‌الحسنه مهر ایران"),
        "061" => Some("بانک شهر"),
        "062" => Some("بانک آینده"),
        "063" => Some("بانک انصار (سپه)"),
        "064" => Some("بانک گردشگری"),
        "065" => Some("بانک حکمت ایرانیان (سپه)"),
        "066" => Some("بانک دی"),
        "069" => Some("بانک ایران زمین"),
        "070" => Some("بانک قرض‌الحسنه رسالت"),
        "073" => Some("بانک کوثر (سپه)"),
        "075" => Some("مؤسسه اعتباری ملل"),
        "078" => Some("بانک خاورمیانه"),
        "079" => Some("بانک مهر اقتصاد (سپه)"),
        "080" => Some("مؤسسه اعتباری نور"),
        _ => None,
    }
}

/// Validates a 26-character Iranian Sheba / IBAN (`IR` + 24 digits) using ISO 7064 Mod-97.
pub fn validate_iranian_sheba(raw: &str) -> ValidationResult {
    let mut norm: String = normalize_digits(raw)
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .collect::<String>()
        .to_ascii_uppercase();

    if norm.len() == 24 && norm.bytes().all(|b| b.is_ascii_digit()) {
        norm = format!("IR{}", norm);
    }

    if norm.len() != 26 || !norm.starts_with("IR") || !norm[2..].bytes().all(|b| b.is_ascii_digit()) {
        return ValidationResult {
            kind: "sheba".into(),
            normalized: norm,
            valid: false,
            bank_name: None,
            message_fa: "شماره شبا باید با IR شروع شود و مجموعاً ۲۶ کاراکتر (IR + ۲۴ رقم) باشد".into(),
        };
    }

    let bank = lookup_iranian_sheba_bank(&norm[4..7]).map(String::from);

    // ISO 7064 Mod-97: move IRxx to end -> digits[4..] + "1827" + digits[2..4]
    let mut rem: u32 = 0;
    let tail = &norm[4..];
    let check_part = &norm[2..4];
    for ch in tail.bytes().chain("1827".bytes()).chain(check_part.bytes()) {
        let d = (ch - b'0') as u32;
        rem = (rem * 10 + d) % 97;
    }
    let valid = rem == 1;

    let message_fa = if valid {
        match &bank {
            Some(b) => format!("{} — شماره شبا معتبر است (ISO Mod-97)", b),
            None => "شماره شبا معتبر است (ISO Mod-97)".into(),
        }
    } else {
        "رقم کنترل شبا نامعتبر است (Mod-97 با ۱ برابر نیست)".into()
    };

    ValidationResult {
        kind: "sheba".into(),
        normalized: norm,
        valid,
        bank_name: bank,
        message_fa,
    }
}

/// Validates a 16-digit Iranian Sayad cheque identifier (شناسه ۱۶ رقمی صیاد).
pub fn validate_sayad_id(raw: &str) -> ValidationResult {
    let digits: String = normalize_digits(raw)
        .chars()
        .filter(|c| c.is_ascii_digit())
        .collect();
    let valid = digits.len() == 16 && !digits.bytes().all(|b| b == digits.as_bytes()[0]);
    ValidationResult {
        kind: "sayad".into(),
        normalized: digits,
        valid,
        bank_name: None,
        message_fa: if valid {
            "شناسه ۱۶ رقمی صیاد از نظر ساختار معتبر است".into()
        } else {
            "شناسه صیاد باید ۱۶ رقم غیرتکراری باشد".into()
        },
    }
}

/// Unified dispatcher supporting explicit `kind` or `"auto"` format detection.
pub fn validate_iranian_identifier(kind: &str, value: &str) -> ValidationResult {
    let k = kind.trim().to_ascii_lowercase();
    match k.as_str() {
        "national_code" | "melli" => validate_iranian_national_code(value),
        "legal_id" | "corporate_id" => validate_iranian_legal_id(value),
        "card" | "bank_card" => validate_iranian_card(value),
        "sheba" | "iban" => validate_iranian_sheba(value),
        "sayad" => validate_sayad_id(value),
        _ => {
            let trimmed = normalize_digits(value).trim().to_ascii_uppercase();
            if trimmed.starts_with("IR") {
                return validate_iranian_sheba(value);
            }
            let digits_only: String = trimmed.chars().filter(|c| c.is_ascii_digit()).collect();
            match digits_only.len() {
                10 => validate_iranian_national_code(value),
                11 => validate_iranian_legal_id(value),
                16 => validate_iranian_card(value),
                24 | 26 => validate_iranian_sheba(value),
                _ => ValidationResult {
                    kind: "auto".into(),
                    normalized: digits_only,
                    valid: false,
                    bank_name: None,
                    message_fa: "فرمت قابل تشخیص نیست (کد ملی ۱۰ رقم، شناسه حقوقی ۱۱ رقم، کارت ۱۶ رقم یا شبا ۲۶ کاراکتر)".into(),
                },
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn build_valid_sheba(bban22: &str) -> String {
        assert_eq!(bban22.len(), 22);
        let mut rem: u32 = 0;
        for ch in bban22.bytes().chain("182700".bytes()) {
            rem = (rem * 10 + (ch - b'0') as u32) % 97;
        }
        let check = 98 - rem;
        format!("IR{:02}{}", check, bban22)
    }

    fn build_valid_luhn_card(prefix15: &str) -> String {
        assert_eq!(prefix15.len(), 15);
        for d in 0..=9u8 {
            let cand = format!("{}{}", prefix15, d);
            if validate_iranian_card(&cand).valid {
                return cand;
            }
        }
        unreachable!()
    }

    fn build_valid_legal_id(prefix10: &str) -> String {
        assert_eq!(prefix10.len(), 10);
        let bytes = prefix10.as_bytes();
        let dec = (bytes[9] - b'0') as u32 + 2;
        let weights = [29u32, 27, 23, 19, 17, 29, 27, 23, 19, 17];
        let sum: u32 = bytes
            .iter()
            .enumerate()
            .map(|(i, &b)| ((b - b'0') as u32 + dec) * weights[i])
            .sum();
        let mut rem = sum % 11;
        if rem == 10 {
            rem = 0;
        }
        format!("{}{}", prefix10, rem)
    }

    #[test]
    fn test_national_code_validation() {
        assert!(validate_iranian_national_code("0013542419").valid);
        assert!(validate_iranian_national_code("۰۰۱۳۵۴۲۴۱۹").valid);
        assert!(!validate_iranian_national_code("0013542418").valid);
        assert!(!validate_iranian_national_code("1111111111").valid);
        assert!(!validate_iranian_national_code("12345").valid);
    }

    #[test]
    fn test_legal_id_validation() {
        let valid_id = build_valid_legal_id("1010324041");
        assert!(validate_iranian_legal_id(&valid_id).valid);
        let mut bad = valid_id.clone();
        let last = bad.pop().unwrap();
        bad.push(if last == '0' { '1' } else { '0' });
        assert!(!validate_iranian_legal_id(&bad).valid);
        assert!(!validate_iranian_legal_id("22222222222").valid);
    }

    #[test]
    fn test_card_luhn_and_bin_lookup() {
        let blu_card = build_valid_luhn_card("621986194410882");
        let res = validate_iranian_card(&blu_card);
        assert!(res.valid);
        assert_eq!(res.bank_name.as_deref(), Some("بلوبانک (سامان)"));

        let mellat_card = build_valid_luhn_card("610433789012445");
        let mres = validate_iranian_card(&mellat_card);
        assert!(mres.valid);
        assert_eq!(mres.bank_name.as_deref(), Some("بانک ملت"));

        let bad_card = "6104337890124450".to_string();
        if validate_iranian_card(&bad_card).valid {
            assert!(!validate_iranian_card("6104337890124451").valid);
        } else {
            assert!(!validate_iranian_card(&bad_card).valid);
        }
    }

    #[test]
    fn test_sheba_mod97_and_cbi_lookup() {
        let valid_sheba = build_valid_sheba("0120000000001234567890");
        let res = validate_iranian_sheba(&valid_sheba);
        assert!(res.valid);
        assert_eq!(res.bank_name.as_deref(), Some("بانک ملت"));

        // Corrupt a check digit
        let mut chars: Vec<char> = valid_sheba.chars().collect();
        chars[2] = if chars[2] == '9' { '1' } else { '9' };
        let bad_sheba: String = chars.into_iter().collect();
        assert!(!validate_iranian_sheba(&bad_sheba).valid);
    }

    #[test]
    fn test_sayad_and_auto_dispatch() {
        assert!(validate_sayad_id("1234567890123456").valid);
        assert!(!validate_sayad_id("0000000000000000").valid);
        assert!(validate_iranian_identifier("auto", "0013542419").valid);
    }
}
