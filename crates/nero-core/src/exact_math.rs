use crate::engine::LedgerEngine;
use crate::error::{CoreError, CoreResult};
use crate::jalali::{normalize_digits, parse_any_date_to_jdn};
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

// =============================================================================
// 3. HAMILTON / LARGEST-REMAINDER EXACT INTEGER ALLOCATION (تسهیم بدون خطای رند)
// =============================================================================

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AllocationWeight {
    pub label: String,
    pub weight: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AllocationInput {
    pub total_irt: i128,
    pub items: Vec<AllocationWeight>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AllocatedShare {
    pub label: String,
    pub weight: f64,
    pub share_pct: f64,
    pub allocated_irt: i128,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AllocationResult {
    pub total_irt: i128,
    pub sum_check_irt: i128,
    pub allocations: Vec<AllocatedShare>,
}

/// Hamilton (Largest Remainder) exact integer Toman allocation.
/// Guarantees `sum(allocated_irt) == total_irt` with zero rounding drift!
pub fn allocate_exact_irt(input: AllocationInput) -> CoreResult<AllocationResult> {
    if input.items.is_empty() {
        return Err(CoreError::Validation("لیست سهم‌ها خالی است".into()));
    }
    let total_w: f64 = input.items.iter().map(|i| i.weight.max(0.0)).sum();
    if total_w <= 0.0 {
        return Err(CoreError::Validation("مجموع وزن‌ها باید مثبت باشد".into()));
    }

    let sign: i128 = if input.total_irt < 0 { -1 } else { 1 };
    let abs_total = input.total_irt.unsigned_abs() as u128;

    let mut shares: Vec<(usize, f64, u128, f64)> = input
        .items
        .iter()
        .enumerate()
        .map(|(idx, item)| {
            let w = item.weight.max(0.0);
            let exact = (abs_total as f64) * (w / total_w);
            let floor_v = exact.floor() as u128;
            let rem = exact - (floor_v as f64);
            (idx, w, floor_v, rem)
        })
        .collect();

    let sum_floors: u128 = shares.iter().map(|x| x.2).sum();
    let mut leftover = abs_total.saturating_sub(sum_floors) as usize;

    // Distribute remaining 1-Toman units strictly in descending order of fractional remainder
    let mut order: Vec<usize> = (0..shares.len()).collect();
    order.sort_by(|&a, &b| {
        shares[b]
            .3
            .partial_cmp(&shares[a].3)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| shares[b].1.partial_cmp(&shares[a].1).unwrap_or(std::cmp::Ordering::Equal))
    });
    for idx in order {
        if leftover == 0 {
            break;
        }
        shares[idx].2 += 1;
        leftover -= 1;
    }

    let mut out = Vec::with_capacity(input.items.len());
    let mut sum_check: i128 = 0;
    for (idx, w, qty, _) in shares {
        let alloc = (qty as i128) * sign;
        sum_check += alloc;
        out.push(AllocatedShare {
            label: input.items[idx].label.clone(),
            weight: w,
            share_pct: ((w / total_w) * 1000.0).round() / 10.0,
            allocated_irt: alloc,
        });
    }

    Ok(AllocationResult {
        total_irt: input.total_irt,
        sum_check_irt: sum_check,
        allocations: out,
    })
}

// =============================================================================
// 4. SAFEGUARDED NEWTON-RAPHSON + BISECTION XIRR SOLVER (بازده واقعی پروژه/سرمایه‌گذاری)
// =============================================================================

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CashflowEvent {
    pub date: String, // ISO YYYY-MM-DD or Jalali YYYY/MM/DD
    pub amount_irt: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct XirrResult {
    pub annual_irr_pct: f64,
    pub npv_at_zero_irt: f64,
    pub total_invested_irt: f64,
    pub total_returned_irt: f64,
    pub profit_multiple: f64,
    pub iterations: usize,
    pub converged: bool,
}

/// Computes annualized Internal Rate of Return for irregular cashflows (XIRR) using
/// safeguarded Newton-Raphson with automatic bisection fallback inside `[-0.999, 100.0]`.
pub fn calculate_xirr(events: &[CashflowEvent]) -> CoreResult<XirrResult> {
    if events.len() < 2 {
        return Err(CoreError::Validation("حداقل دو جریان نقدی (خروجی و ورودی) نیاز است".into()));
    }
    let mut parsed: Vec<(i32, f64)> = Vec::with_capacity(events.len());
    for ev in events {
        let jdn = parse_any_date_to_jdn(&ev.date)
            .ok_or_else(|| CoreError::Validation(format!("تاریخ نامعتبر در جریان نقدی: {}", ev.date)))?;
        if ev.amount_irt.is_finite() && ev.amount_irt != 0.0 {
            parsed.push((jdn, ev.amount_irt));
        }
    }
    if parsed.len() < 2 {
        return Err(CoreError::Validation("حداقل دو جریان نقدی غیرصفر نیاز است".into()));
    }

    let total_invested: f64 = parsed.iter().filter(|(_, a)| *a < 0.0).map(|(_, a)| -*a).sum();
    let total_returned: f64 = parsed.iter().filter(|(_, a)| *a > 0.0).map(|(_, a)| *a).sum();
    if total_invested <= 0.0 || total_returned <= 0.0 {
        return Err(CoreError::Validation("برای محاسبه XIRR باید حداقل یک پرداخت منفی و یک دریافت مثبت وجود داشته باشد".into()));
    }

    let jdn0 = parsed.iter().map(|(d, _)| *d).min().unwrap_or(0);
    let yrs: Vec<(f64, f64)> = parsed
        .iter()
        .map(|(jdn, cf)| (((*jdn - jdn0) as f64) / 365.0, *cf))
        .collect();

    let eval_f = |r: f64| -> (f64, f64) {
        let base = 1.0 + r;
        if base <= 1e-9 {
            return (f64::NAN, f64::NAN);
        }
        let mut f = 0.0;
        let mut df = 0.0;
        for &(t, cf) in &yrs {
            let disc = base.powf(-t);
            f += cf * disc;
            df -= t * cf * disc / base;
        }
        (f, df)
    };

    let npv0 = eval_f(0.0).0;
    let mut lo = -0.999_f64;
    let mut hi = 50.0_f64;
    let f_lo = eval_f(lo).0;
    while eval_f(hi).0.is_finite() && eval_f(hi).0 * f_lo > 0.0 && hi < 1000.0 {
        hi *= 2.0;
    }

    let mut r = if npv0 >= 0.0 { 0.15 } else { -0.15 };
    let mut converged = false;
    let mut iters = 0usize;

    for i in 1..=120 {
        iters = i;
        let (f, df) = eval_f(r);
        if !f.is_finite() {
            r = 0.5 * (lo + hi);
            continue;
        }
        if f.abs() < 1e-5 {
            converged = true;
            break;
        }
        if f_lo.is_finite() {
            if f * f_lo <= 0.0 {
                hi = r;
            } else {
                lo = r;
            }
        }

        let mut next_r = if df.abs() > 1e-12 {
            r - f / df
        } else {
            0.5 * (lo + hi)
        };
        if !next_r.is_finite() || next_r <= lo || next_r >= hi {
            next_r = 0.5 * (lo + hi);
        }
        if (next_r - r).abs() < 1e-9 {
            r = next_r;
            converged = true;
            break;
        }
        r = next_r;
    }

    Ok(XirrResult {
        annual_irr_pct: (r * 10000.0).round() / 100.0,
        npv_at_zero_irt: npv0.round(),
        total_invested_irt: total_invested.round(),
        total_returned_irt: total_returned.round(),
        profit_multiple: ((total_returned / total_invested) * 100.0).round() / 100.0,
        iterations: iters,
        converged,
    })
}

// =============================================================================
// 5. DEBT PAYOFF STRATEGY OPTIMIZER (AVALANCHE vs SNOWBALL SIMULATOR)
// =============================================================================

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DebtItemInput {
    pub id: Option<String>,
    pub title: String,
    pub balance_irt: f64,
    #[serde(default)]
    pub annual_rate_pct: f64,
    #[serde(default)]
    pub min_monthly_payment_irt: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DebtOptimizeInput {
    #[serde(default)]
    pub debts: Vec<DebtItemInput>,
    pub monthly_budget_irt: f64,
    #[serde(default = "default_debt_rate")]
    pub default_annual_rate_pct: f64,
}
fn default_debt_rate() -> f64 {
    23.0
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DebtPayoffOrderRow {
    pub title: String,
    pub initial_balance_irt: f64,
    pub annual_rate_pct: f64,
    pub paid_off_month: usize,
    pub total_interest_paid_irt: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DebtStrategySummary {
    pub strategy: String,
    pub total_months: usize,
    pub total_interest_paid_irt: f64,
    pub total_paid_irt: f64,
    pub payoff_order: Vec<DebtPayoffOrderRow>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DebtOptimizeResult {
    pub monthly_budget_irt: f64,
    pub total_principal_irt: f64,
    pub avalanche: DebtStrategySummary,
    pub snowball: DebtStrategySummary,
    pub recommended_strategy: String,
    pub interest_saved_by_avalanche_irt: f64,
    pub months_saved_by_avalanche: i32,
    pub advice_fa: String,
}

fn simulate_debt_strategy(debts: &[DebtItemInput], budget: f64, strategy: &str) -> DebtStrategySummary {
    struct State {
        title: String,
        init_bal: f64,
        bal: f64,
        rate_m: f64,
        annual_pct: f64,
        min_pay: f64,
        interest_paid: f64,
        paid_month: Option<usize>,
    }

    let mut st: Vec<State> = debts
        .iter()
        .filter(|d| d.balance_irt > 0.5)
        .map(|d| State {
            title: d.title.clone(),
            init_bal: d.balance_irt,
            bal: d.balance_irt,
            rate_m: (d.annual_rate_pct.max(0.0) / 100.0) / 12.0,
            annual_pct: d.annual_rate_pct.max(0.0),
            min_pay: d.min_monthly_payment_irt.max(d.balance_irt * 0.03).max(100_000.0),
            interest_paid: 0.0,
            paid_month: None,
        })
        .collect();

    let mut total_interest = 0.0_f64;
    let mut total_paid = 0.0_f64;
    let mut months = 0usize;

    while months < 360 && st.iter().any(|s| s.bal > 0.5) {
        months += 1;
        // 1. Accrue monthly interest
        for s in &mut st {
            if s.bal > 0.5 {
                let intr = s.bal * s.rate_m;
                s.bal += intr;
                s.interest_paid += intr;
                total_interest += intr;
            }
        }

        // 2. Pay minimum payments first
        let mut avail = budget;
        for s in &mut st {
            if s.bal > 0.5 && avail > 0.0 {
                let p = s.min_pay.min(s.bal).min(avail);
                s.bal -= p;
                avail -= p;
                total_paid += p;
                if s.bal <= 0.5 && s.paid_month.is_none() {
                    s.bal = 0.0;
                    s.paid_month = Some(months);
                }
            }
        }

        // 3. Allocate surplus strictly according to Avalanche or Snowball priority
        while avail > 0.5 && st.iter().any(|s| s.bal > 0.5) {
            let target_idx = if strategy == "avalanche" {
                st.iter()
                    .enumerate()
                    .filter(|(_, s)| s.bal > 0.5)
                    .max_by(|(_, a), (_, b)| {
                        a.annual_pct
                            .partial_cmp(&b.annual_pct)
                            .unwrap_or(std::cmp::Ordering::Equal)
                            .then_with(|| b.bal.partial_cmp(&a.bal).unwrap_or(std::cmp::Ordering::Equal))
                    })
                    .map(|(i, _)| i)
            } else {
                st.iter()
                    .enumerate()
                    .filter(|(_, s)| s.bal > 0.5)
                    .min_by(|(_, a), (_, b)| {
                        a.bal
                            .partial_cmp(&b.bal)
                            .unwrap_or(std::cmp::Ordering::Equal)
                    })
                    .map(|(i, _)| i)
            };
            let Some(i) = target_idx else { break };
            let s = &mut st[i];
            let p = avail.min(s.bal);
            s.bal -= p;
            avail -= p;
            total_paid += p;
            if s.bal <= 0.5 && s.paid_month.is_none() {
                s.bal = 0.0;
                s.paid_month = Some(months);
            }
        }
    }

    let mut order: Vec<DebtPayoffOrderRow> = st
        .into_iter()
        .map(|s| DebtPayoffOrderRow {
            title: s.title,
            initial_balance_irt: s.init_bal.round(),
            annual_rate_pct: s.annual_pct,
            paid_off_month: s.paid_month.unwrap_or(months),
            total_interest_paid_irt: s.interest_paid.round(),
        })
        .collect();
    order.sort_by_key(|o| o.paid_off_month);

    DebtStrategySummary {
        strategy: strategy.to_string(),
        total_months: months,
        total_interest_paid_irt: total_interest.round(),
        total_paid_irt: total_paid.round(),
        payoff_order: order,
    }
}

pub fn optimize_debt_payoff(debts: &[DebtItemInput], monthly_budget_irt: f64) -> CoreResult<DebtOptimizeResult> {
    let active: Vec<DebtItemInput> = debts
        .iter()
        .filter(|d| d.balance_irt > 0.5)
        .cloned()
        .collect();
    if active.is_empty() {
        return Err(CoreError::Validation("هیچ بدهی بازی برای بهینه‌سازی وجود ندارد".into()));
    }
    let total_principal: f64 = active.iter().map(|d| d.balance_irt).sum();
    let min_sum: f64 = active
        .iter()
        .map(|d| d.min_monthly_payment_irt.max(d.balance_irt * 0.03).max(100_000.0))
        .sum();
    let budget = monthly_budget_irt.max(min_sum).round();

    let av = simulate_debt_strategy(&active, budget, "avalanche");
    let sb = simulate_debt_strategy(&active, budget, "snowball");

    let saved = (sb.total_interest_paid_irt - av.total_interest_paid_irt).round();
    let m_saved = sb.total_months as i32 - av.total_months as i32;
    let rec = if saved > 1_000.0 || m_saved > 0 {
        "avalanche"
    } else {
        "snowball"
    }
    .to_string();
    let advice_fa = if saved > 1_000.0 {
        format!(
            "روش بهمن (Avalanche — تمرکز روی بالاترین نرخ سود) حدود {:.0} تومان سود کمتری نسبت به گلوله برفی پرداخت می‌کند.",
            saved
        )
    } else {
        "هر دو روش تقریباً هزینه سود یکسانی دارند؛ گلوله برفی (Snowball) انگیزه روانی سریع‌تری با بستن بدهی‌های کوچک‌تر می‌دهد.".into()
    };

    Ok(DebtOptimizeResult {
        monthly_budget_irt: budget,
        total_principal_irt: total_principal.round(),
        avalanche: av,
        snowball: sb,
        recommended_strategy: rec,
        interest_saved_by_avalanche_irt: saved.max(0.0),
        months_saved_by_avalanche: m_saved,
        advice_fa,
    })
}

impl LedgerEngine {
    pub fn optimize_open_debts(&self, mut input: DebtOptimizeInput) -> CoreResult<DebtOptimizeResult> {
        if input.debts.is_empty() {
            let open_debts = self.list_debts()?;
            let rates = Self::rates_map_pub(&*self.lock_conn()?)?;
            input.debts = open_debts
                .into_iter()
                .filter(|d| d.kind == "payable" && d.status != "settled" && d.remaining_amount > 0.5)
                .map(|d| {
                    let bal_irt = Self::to_irt_pub(d.remaining_amount, &d.currency, &rates);
                    DebtItemInput {
                        id: Some(d.id),
                        title: format!("{} ({})", d.title, d.person_name),
                        balance_irt: bal_irt,
                        annual_rate_pct: input.default_annual_rate_pct,
                        min_monthly_payment_irt: (bal_irt * 0.05).max(500_000.0).round(),
                    }
                })
                .collect();
        }
        optimize_debt_payoff(&input.debts, input.monthly_budget_irt)
    }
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

    #[test]
    fn test_hamilton_exact_allocation_xirr_and_debt_optimizer() {
        // 1. Hamilton exact allocation: 100 / 3 -> [34, 33, 33], sum === 100
        let alloc = allocate_exact_irt(AllocationInput {
            total_irt: 100,
            items: vec![
                AllocationWeight { label: "الف".into(), weight: 1.0 },
                AllocationWeight { label: "ب".into(), weight: 1.0 },
                AllocationWeight { label: "ج".into(), weight: 1.0 },
            ],
        })
        .unwrap();
        assert_eq!(alloc.sum_check_irt, 100);
        assert_eq!(alloc.allocations[0].allocated_irt, 34);
        assert_eq!(alloc.allocations[1].allocated_irt, 33);

        // 2. XIRR exact 25.00% annualized return over 365 days
        let xirr = calculate_xirr(&[
            CashflowEvent { date: "2026-01-01".into(), amount_irt: -100_000_000.0 },
            CashflowEvent { date: "2027-01-01".into(), amount_irt: 125_000_000.0 },
        ])
        .unwrap();
        assert!(xirr.converged);
        assert!((xirr.annual_irr_pct - 25.0).abs() < 0.05, "got {}", xirr.annual_irr_pct);

        // 3. Avalanche strictly saves significant interest over Snowball when larger loan carries higher APR
        let opt = optimize_debt_payoff(
            &[
                DebtItemInput {
                    id: None,
                    title: "بدهی کوچک ۴٪".into(),
                    balance_irt: 20_000_000.0,
                    annual_rate_pct: 4.0,
                    min_monthly_payment_irt: 1_000_000.0,
                },
                DebtItemInput {
                    id: None,
                    title: "تسهیلات ۳۰٪".into(),
                    balance_irt: 80_000_000.0,
                    annual_rate_pct: 30.0,
                    min_monthly_payment_irt: 2_500_000.0,
                },
            ],
            4_500_000.0,
        )
        .unwrap();
        assert_eq!(opt.recommended_strategy, "avalanche");
        assert!(opt.interest_saved_by_avalanche_irt > 1_000_000.0, "saved={}", opt.interest_saved_by_avalanche_irt);
    }
}
