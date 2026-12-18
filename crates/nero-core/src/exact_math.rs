use crate::error::{CoreError, CoreResult};
use crate::jalali::normalize_digits;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MathEvalResult {
    pub input: String,
    pub normalized_expr: String,
    pub value: f64,
    pub rounded_irt: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StatutoryBenefitsInput {
    pub monthly_base_salary_irt: f64,
    pub days_worked_in_year: i32,
    #[serde(default = "default_365")]
    pub year_days: i32,
    #[serde(default = "default_min_daily_wage_irt")]
    pub statutory_min_daily_wage_irt: f64,
    #[serde(default)]
    pub years_of_service: f64,
    #[serde(default = "default_eid_tax_exempt_irt")]
    pub eid_annual_tax_exempt_irt: f64,
}

fn default_365() -> i32 {
    365
}
fn default_min_daily_wage_irt() -> f64 {
    346_365.0
}
fn default_eid_tax_exempt_irt() -> f64 {
    24_000_000.0
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StatutoryBenefitsResult {
    pub daily_base_wage_irt: f64,
    pub eid_raw_irt: f64,
    pub eid_statutory_cap_irt: f64,
    pub eid_gross_irt: f64,
    pub eid_tax_irt: f64,
    pub eid_net_irt: f64,
    pub annual_severance_irt: f64,
    pub total_accrued_severance_irt: f64,
    pub total_payable_net_irt: f64,
    pub legal_basis_fa: String,
}

#[derive(Debug, Clone, PartialEq)]
enum Tok {
    Num(f64),
    Plus,
    Minus,
    Mul,
    Div,
    Pct,
    LParen,
    RParen,
}

/// Evaluates deterministic financial math expressions (no eval/regex overhead):
/// Supports Persian/Arabic digits, `+ - * / ()`, `k`/`m`/`b`, `هزار`/`میلیون`/`میلیارد`, `ریال` (÷10),
/// and smart percentage modifiers (`450000*3 + 10%` -> `1,485,000`, `1.5m - 10%` -> `1,350,000`).
pub fn eval_financial_expr(raw: &str) -> CoreResult<MathEvalResult> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(CoreError::Validation("عبارت محاسباتی خالی است".into()));
    }

    let mut s = normalize_digits(trimmed)
        .replace('ي', "ی")
        .replace('ك', "ک")
        .replace('\u{200c}', " ")
        .replace(',', "")
        .replace('٬', "")
        .replace('_', "")
        .replace('×', "*")
        .replace('÷', "/")
        .replace("تومان", "")
        .replace("تومن", "")
        .replace("ریال", "/10")
        .replace("میلیارد", "*1000000000")
        .replace("ملیارد", "*1000000000")
        .replace("میلیون", "*1000000")
        .replace("ملیون", "*1000000")
        .replace("هزار", "*1000");

    if let Some(rest) = s.trim().strip_prefix('=') {
        s = rest.to_string();
    }
    let normalized_expr = s.trim().to_string();
    let tokens = tokenize_expr(&normalized_expr)?;
    if tokens.is_empty() {
        return Err(CoreError::Validation("عبارت محاسباتی معتبر نیست".into()));
    }

    let mut parser = ExprParser {
        tokens: &tokens,
        pos: 0,
        depth: 0,
    };
    let val = parser.parse_expr()?;
    if parser.pos < parser.tokens.len() {
        return Err(CoreError::Validation("ساختار عبارت ریاضی نامعتبر است (کاراکتر اضافه)".into()));
    }
    if !val.is_finite() {
        return Err(CoreError::Validation("نتیجه محاسبه نامحدود یا نامعتبر است".into()));
    }

    Ok(MathEvalResult {
        input: raw.to_string(),
        normalized_expr,
        value: (val * 100.0).round() / 100.0,
        rounded_irt: val.round(),
    })
}

fn tokenize_expr(s: &str) -> CoreResult<Vec<Tok>> {
    let bytes = s.as_bytes();
    let mut i = 0usize;
    let mut out = Vec::new();

    while i < bytes.len() {
        let ch = bytes[i] as char;
        if ch.is_ascii_whitespace() {
            i += 1;
            continue;
        }
        if ch.is_ascii_digit() || ch == '.' {
            let start = i;
            let mut dots = if ch == '.' { 1 } else { 0 };
            i += 1;
            while i < bytes.len() {
                let c = bytes[i] as char;
                if c.is_ascii_digit() {
                    i += 1;
                } else if c == '.' {
                    dots += 1;
                    if dots > 1 {
                        return Err(CoreError::Validation("عدد اعشاری نامعتبر است".into()));
                    }
                    i += 1;
                } else {
                    break;
                }
            }
            let mut num: f64 = s[start..i]
                .parse()
                .map_err(|_| CoreError::Validation("عدد نامعتبر در عبارت".into()))?;
            if i < bytes.len() {
                let suf = (bytes[i] as char).to_ascii_lowercase();
                if suf == 'k' {
                    num *= 1_000.0;
                    i += 1;
                } else if suf == 'm' {
                    num *= 1_000_000.0;
                    i += 1;
                } else if suf == 'b' {
                    num *= 1_000_000_000.0;
                    i += 1;
                }
            }
            out.push(Tok::Num(num));
            continue;
        }
        match ch {
            '+' => out.push(Tok::Plus),
            '-' => out.push(Tok::Minus),
            '*' | 'x' | 'X' => out.push(Tok::Mul),
            '/' => out.push(Tok::Div),
            '%' => out.push(Tok::Pct),
            '(' => out.push(Tok::LParen),
            ')' => out.push(Tok::RParen),
            other => {
                return Err(CoreError::Validation(format!(
                    "نماد غیرمجاز در عبارت ریاضی: '{}'",
                    other
                )));
            }
        }
        i += 1;
    }

    Ok(out)
}

struct ExprParser<'a> {
    tokens: &'a [Tok],
    pos: usize,
    depth: usize,
}

impl<'a> ExprParser<'a> {
    fn peek(&self) -> Option<&Tok> {
        self.tokens.get(self.pos)
    }

    fn parse_expr(&mut self) -> CoreResult<f64> {
        self.depth += 1;
        if self.depth > 64 {
            return Err(CoreError::Validation("عمق پرانتزها بیش از حد مجاز است".into()));
        }
        let mut lhs = self.parse_term()?;
        while let Some(op) = self.peek().cloned() {
            match op {
                Tok::Plus | Tok::Minus => {
                    self.pos += 1;
                    let (rhs, is_pct) = self.parse_term_with_pct_flag()?;
                    if matches!(op, Tok::Plus) {
                        if is_pct {
                            lhs *= 1.0 + (rhs / 100.0);
                        } else {
                            lhs += rhs;
                        }
                    } else if is_pct {
                        lhs *= 1.0 - (rhs / 100.0);
                    } else {
                        lhs -= rhs;
                    }
                }
                _ => break,
            }
        }
        self.depth -= 1;
        Ok(lhs)
    }

    /// Parses a term and signals whether it ended as a direct percentage literal (`B%`),
    /// allowing `A + B%` -> `A * (1 + B/100)` while `A * B%` -> `A * (B/100)`.
    fn parse_term_with_pct_flag(&mut self) -> CoreResult<(f64, bool)> {
        let mut val = self.parse_unary()?;
        let mut direct_pct = false;
        if matches!(self.peek(), Some(Tok::Pct)) {
            self.pos += 1;
            direct_pct = true;
        }
        let mut has_mul_div = false;
        while let Some(op) = self.peek().cloned() {
            match op {
                Tok::Mul | Tok::Div => {
                    has_mul_div = true;
                    if direct_pct {
                        val /= 100.0;
                        direct_pct = false;
                    }
                    self.pos += 1;
                    let rhs = self.parse_postfix_factor()?;
                    if matches!(op, Tok::Mul) {
                        val *= rhs;
                    } else {
                        if rhs.abs() < 1e-12 {
                            return Err(CoreError::Validation("تقسیم بر صفر مجاز نیست".into()));
                        }
                        val /= rhs;
                    }
                }
                _ => break,
            }
        }
        if has_mul_div {
            direct_pct = false;
        }
        Ok((val, direct_pct))
    }

    fn parse_term(&mut self) -> CoreResult<f64> {
        let mut val = self.parse_postfix_factor()?;
        while let Some(op) = self.peek().cloned() {
            match op {
                Tok::Mul | Tok::Div => {
                    self.pos += 1;
                    let rhs = self.parse_postfix_factor()?;
                    if matches!(op, Tok::Mul) {
                        val *= rhs;
                    } else {
                        if rhs.abs() < 1e-12 {
                            return Err(CoreError::Validation("تقسیم بر صفر مجاز نیست".into()));
                        }
                        val /= rhs;
                    }
                }
                _ => break,
            }
        }
        Ok(val)
    }

    fn parse_postfix_factor(&mut self) -> CoreResult<f64> {
        let mut val = self.parse_unary()?;
        while matches!(self.peek(), Some(Tok::Pct)) {
            self.pos += 1;
            val /= 100.0;
        }
        Ok(val)
    }

    fn parse_unary(&mut self) -> CoreResult<f64> {
        match self.peek().cloned() {
            Some(Tok::Plus) => {
                self.pos += 1;
                self.parse_unary()
            }
            Some(Tok::Minus) => {
                self.pos += 1;
                Ok(-self.parse_unary()?)
            }
            _ => self.parse_primary(),
        }
    }

    fn parse_primary(&mut self) -> CoreResult<f64> {
        match self.peek().cloned() {
            Some(Tok::Num(n)) => {
                self.pos += 1;
                Ok(n)
            }
            Some(Tok::LParen) => {
                self.pos += 1;
                let inner = self.parse_expr()?;
                if !matches!(self.peek(), Some(Tok::RParen)) {
                    return Err(CoreError::Validation("پرانتز بسته نشده است".into()));
                }
                self.pos += 1;
                Ok(inner)
            }
            _ => Err(CoreError::Validation("مقدار عددی یا پرانتز مورد انتظار بود".into())),
        }
    }
}

/// Calculates statutory Iranian Eid Bonus (عیدی: 60 days base capped at 90x statutory min daily wage, 10% tax above exemption)
/// and Severance (سنوات: 1 month base salary per year pro-rated, 100% tax-exempt under Direct Taxes Act Art. 91).
pub fn calculate_statutory_benefits(input: StatutoryBenefitsInput) -> CoreResult<StatutoryBenefitsResult> {
    if input.monthly_base_salary_irt <= 0.0 {
        return Err(CoreError::Validation("حقوق پایه ماهانه باید مثبت باشد".into()));
    }
    let year_days = input.year_days.clamp(365, 366) as f64;
    let worked = (input.days_worked_in_year.max(0) as f64).min(year_days);
    let ratio = worked / year_days;

    let daily_base = (input.monthly_base_salary_irt / 30.0).round();
    let eid_raw = (daily_base * 60.0 * ratio).round();
    let eid_cap = (input.statutory_min_daily_wage_irt.max(0.0) * 90.0 * ratio).round();
    let eid_gross = eid_raw.min(eid_cap);
    let eid_tax = ((eid_gross - input.eid_annual_tax_exempt_irt.max(0.0)).max(0.0) * 0.10).round();
    let eid_net = (eid_gross - eid_tax).max(0.0);

    let annual_sev = (input.monthly_base_salary_irt * ratio).round();
    let total_accrued_sev =
        (input.monthly_base_salary_irt * (input.years_of_service.max(0.0) + ratio)).round();

    Ok(StatutoryBenefitsResult {
        daily_base_wage_irt: daily_base,
        eid_raw_irt: eid_raw,
        eid_statutory_cap_irt: eid_cap,
        eid_gross_irt: eid_gross,
        eid_tax_irt: eid_tax,
        eid_net_irt: eid_net,
        annual_severance_irt: annual_sev,
        total_accrued_severance_irt: total_accrued_sev,
        total_payable_net_irt: (eid_net + annual_sev).round(),
        legal_basis_fa: "قانون مربوط به تعیین عیدی و پاداش سالانه کارگران (۶۰ تا سقف ۹۰ روز حداقل مزد) + ماده ۲۴ قانون کار (سنوات) + ماده ۹۱ ق.م.م".into(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_financial_expression_evaluator() {
        let r1 = eval_financial_expr("=450000*3 + 10%").unwrap();
        assert_eq!(r1.rounded_irt, 1_485_000.0);

        let r2 = eval_financial_expr("1.5m + 250k - 10%").unwrap();
        assert_eq!(r2.rounded_irt, 1_575_000.0);

        let r3 = eval_financial_expr("۲ میلیون + ۵۰۰ هزار").unwrap();
        assert_eq!(r3.rounded_irt, 2_500_000.0);

        let r4 = eval_financial_expr("(1,200,000 + 800,000) / 2").unwrap();
        assert_eq!(r4.rounded_irt, 1_000_000.0);

        let r5 = eval_financial_expr("4,500,000 ریال").unwrap();
        assert_eq!(r5.rounded_irt, 450_000.0);

        assert!(eval_financial_expr("100 / 0").is_err());
        assert!(eval_financial_expr("100 +").is_err());
    }

    #[test]
    fn test_statutory_eid_and_severance_cap() {
        let res = calculate_statutory_benefits(StatutoryBenefitsInput {
            monthly_base_salary_irt: 30_000_000.0,
            days_worked_in_year: 365,
            year_days: 365,
            statutory_min_daily_wage_irt: 346_365.0,
            years_of_service: 2.0,
            eid_annual_tax_exempt_irt: 24_000_000.0,
        })
        .unwrap();

        // Raw Eid = (30M/30)*60 = 60M, capped at 90 * 346,365 = 31,172,850
        assert_eq!(res.eid_raw_irt, 60_000_000.0);
        assert_eq!(res.eid_statutory_cap_irt, 31_172_850.0);
        assert_eq!(res.eid_gross_irt, 31_172_850.0);
        // Tax = (31,172,850 - 24,000,000) * 10% = 717,285
        assert_eq!(res.eid_tax_irt, 717_285.0);
        assert_eq!(res.eid_net_irt, 30_455_565.0);
        assert_eq!(res.annual_severance_irt, 30_000_000.0);
        assert_eq!(res.total_accrued_severance_irt, 90_000_000.0);
    }
}
