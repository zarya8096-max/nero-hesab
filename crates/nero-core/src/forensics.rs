use crate::engine::LedgerEngine;
use crate::error::CoreResult;
use crate::jalali::today_jalali;
use crate::reconcile_algo::persian_dice_similarity;
use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BenfordDigitStat {
    pub digit: u8,
    pub observed_count: usize,
    pub observed_pct: f64,
    pub expected_pct: f64,
    pub diff_pct: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BenfordReport {
    pub sample_size: usize,
    pub sufficient_sample: bool,
    pub chi_square: f64,
    pub mad: f64,
    pub conformity: String,
    pub conformity_fa: String,
    pub digits: Vec<BenfordDigitStat>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ForensicFinding {
    pub code: String,
    pub severity: String, // high, medium, low, info
    pub title_fa: String,
    pub detail_fa: String,
    pub affected_ids: Vec<String>,
    pub amount_irt: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FinancialRatios {
    pub current_ratio: Option<f64>,
    pub cash_ratio: Option<f64>,
    #[serde(default)]
    pub quick_ratio: Option<f64>,
    #[serde(default)]
    pub working_capital_irt: f64,
    pub debt_to_equity: Option<f64>,
    pub gross_margin_pct: f64,
    pub net_margin_pct: f64,
    pub operating_cashflow_ratio: Option<f64>,
    pub receivables_share_pct: f64,
    #[serde(default)]
    pub altman_z_double_prime: Option<f64>,
    #[serde(default)]
    pub altman_zone_fa: Option<String>,
    #[serde(default)]
    pub dso_days: Option<f64>,
    #[serde(default)]
    pub dio_days: Option<f64>,
    #[serde(default)]
    pub dpo_days: Option<f64>,
    #[serde(default)]
    pub cash_conversion_cycle_days: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ForensicAuditReport {
    pub audited_at_jalali: String,
    pub score: u8,
    pub grade: String,
    pub transactions_analyzed: usize,
    pub benford: BenfordReport,
    pub benford_second_digit: BenfordReport,
    pub findings: Vec<ForensicFinding>,
    pub ratios: FinancialRatios,
}

#[derive(Clone)]
struct TxRow {
    id: String,
    kind: String,
    amount_irt: f64,
    title: String,
    category_id: Option<String>,
    occurred_at: String,
    date: Option<NaiveDate>,
    account_id: String,
}

fn round2(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}

fn round1(v: f64) -> f64 {
    (v * 10.0).round() / 10.0
}

fn second_significant_digit(amount: f64) -> Option<u8> {
    if !amount.is_finite() || amount < 10.0 {
        return None;
    }
    let s = format!("{:.0}", amount.abs());
    let mut non_zero_seen = false;
    for b in s.bytes() {
        if !non_zero_seen {
            if (b'1'..=b'9').contains(&b) {
                non_zero_seen = true;
            }
        } else if (b'0'..=b'9').contains(&b) {
            return Some(b - b'0');
        }
    }
    None
}

fn benford_second_digit_expected(d: u8) -> f64 {
    (1u32..=9)
        .map(|k| (1.0 + 1.0 / (10.0 * k as f64 + d as f64)).log10())
        .sum()
}

fn median_sorted(sorted: &[f64]) -> f64 {
    let n = sorted.len();
    if n == 0 {
        return 0.0;
    }
    if n % 2 == 1 {
        sorted[n / 2]
    } else {
        (sorted[n / 2 - 1] + sorted[n / 2]) * 0.5
    }
}

fn first_nonzero_digit(amount: f64) -> Option<u8> {
    if !amount.is_finite() || amount < 1.0 {
        return None;
    }
    let s = format!("{:.0}", amount.abs());
    for b in s.bytes() {
        if (b'1'..=b'9').contains(&b) {
            return Some(b - b'0');
        }
    }
    None
}

fn normalize_title_key(s: &str) -> String {
    s.trim()
        .to_lowercase()
        .replace('ي', "ی")
        .replace('ك', "ک")
        .replace('\u{200c}', " ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn titles_similar(a: &str, b: &str) -> bool {
    if a.is_empty() || b.is_empty() {
        return false;
    }
    if a == b {
        return true;
    }
    let ac = a.chars().count();
    let bc = b.chars().count();
    if ac >= 4 && bc >= 4 && (a.contains(b) || b.contains(a)) {
        return true;
    }
    let ap: String = a.chars().take(8).collect();
    let bp: String = b.chars().take(8).collect();
    ap.chars().count() >= 5 && ap == bp
}

impl LedgerEngine {
    /// Runs a pure-algorithmic Forensic Accounting & Anomaly Detection Audit:
    /// 1. Benford's Law First-Digit Distribution Test (χ² + MAD)
    /// 2. Duplicate Payment Detection (same IRT amount within 3 days)
    /// 3. Statistical Expense Outliers (Z-Score >= 2.5σ per category)
    /// 4. Split-Below-Threshold Fraud Detection
    /// 5. Round-Number Bias Check
    /// 6. Institutional Financial Ratios (Current, Cash, D/E, Margins, OCF, Receivables Share)
    pub fn run_forensic_audit(&self) -> CoreResult<ForensicAuditReport> {
        let txs: Vec<TxRow> = {
            let conn = self.lock_conn()?;
            let rates = Self::rates_map_pub(&conn)?;
            let mut stmt = conn.prepare(
                "SELECT id, kind, amount, currency, title, category_id, occurred_at, account_id
                 FROM transactions
                 WHERE COALESCE(notes, '') NOT LIKE '%__corp_internal__%'
                 ORDER BY occurred_at DESC, created_at DESC
                 LIMIT 2000",
            )?;
            let rows = stmt
                .query_map([], |r| {
                    let amt: f64 = r.get(2)?;
                    let cur: String = r.get(3)?;
                    let occ: String = r.get(6)?;
                    let amount_irt = Self::to_irt_pub(amt, &cur, &rates);
                    let date = NaiveDate::parse_from_str(occ.trim(), "%Y-%m-%d").ok();
                    Ok(TxRow {
                        id: r.get(0)?,
                        kind: r.get(1)?,
                        amount_irt,
                        title: r.get(4)?,
                        category_id: r.get(5)?,
                        occurred_at: occ,
                        date,
                        account_id: r.get(7)?,
                    })
                })?
                .collect::<Result<Vec<_>, _>>()?;
            rows
        };

        let mut findings: Vec<ForensicFinding> = Vec::new();

        // ---------------------------------------------------------------------
        // 1. BENFORD'S LAW FIRST-DIGIT TEST (amounts >= 1,000 IRT)
        // ---------------------------------------------------------------------
        let mut counts = [0usize; 10];
        let mut benford_sample = 0usize;
        for tx in &txs {
            if tx.amount_irt >= 1_000.0 {
                if let Some(d) = first_nonzero_digit(tx.amount_irt) {
                    counts[d as usize] += 1;
                    benford_sample += 1;
                }
            }
        }

        let mut digits = Vec::with_capacity(9);
        let mut chi_square = 0.0_f64;
        let mut abs_diff_sum = 0.0_f64;
        for d in 1u8..=9 {
            let expected_prob = (1.0 + 1.0 / (d as f64)).log10();
            let obs_count = counts[d as usize];
            let obs_prob = if benford_sample > 0 {
                (obs_count as f64) / (benford_sample as f64)
            } else {
                0.0
            };
            if benford_sample > 0 {
                let exp_count = expected_prob * (benford_sample as f64);
                if exp_count > 0.0 {
                    let diff_c = (obs_count as f64) - exp_count;
                    chi_square += (diff_c * diff_c) / exp_count;
                }
                abs_diff_sum += (obs_prob - expected_prob).abs();
            }
            digits.push(BenfordDigitStat {
                digit: d,
                observed_count: obs_count,
                observed_pct: round2(obs_prob * 100.0),
                expected_pct: round2(expected_prob * 100.0),
                diff_pct: round2((obs_prob - expected_prob) * 100.0),
            });
        }

        let mad = if benford_sample > 0 {
            (abs_diff_sum / 9.0 * 10000.0).round() / 10000.0
        } else {
            0.0
        };
        let sufficient_sample = benford_sample >= 15;
        let (conformity, conformity_fa) = if !sufficient_sample {
            (
                "insufficient".to_string(),
                "حجم نمونه کمتر از ۱۵ تراکنش است (برای قضاوت آماری بنفورد داده بیشتری نیاز است)".to_string(),
            )
        } else if mad <= 0.006 {
            (
                "close".to_string(),
                "انطباق عالی با قانون بنفورد — توزیع ارقام کاملاً طبیعی است".to_string(),
            )
        } else if mad <= 0.012 {
            (
                "acceptable".to_string(),
                "انطباق قابل قبول با قانون بنفورد".to_string(),
            )
        } else if mad <= 0.015 {
            (
                "marginal".to_string(),
                "انحراف مرزی از قانون بنفورد — توصیه به بررسی ارقام تکرارشونده".to_string(),
            )
        } else {
            findings.push(ForensicFinding {
                code: "BENFORD_NONCONFORMITY".into(),
                severity: "medium".into(),
                title_fa: "انحراف آماری معنادار از توزیع طبیعی بنفورد".into(),
                detail_fa: format!(
                    "میانگین انحراف مطلق (MAD = {:.4} > ۰.۰۱۵) و کای‌اسکوئر {:.1} در {} تراکنش نشان‌دهنده تمرکز غیرطبیعی روی برخی ارقام ابتدایی است.",
                    mad, chi_square, benford_sample
                ),
                affected_ids: vec![],
                amount_irt: 0.0,
            });
            (
                "nonconforming".to_string(),
                "انحراف معنادار از قانون بنفورد — نیاز به بازبینی ممیزی".to_string(),
            )
        };

        let benford = BenfordReport {
            sample_size: benford_sample,
            sufficient_sample,
            chi_square: round2(chi_square),
            mad,
            conformity,
            conformity_fa,
            digits,
        };

        // ---------------------------------------------------------------------
        // 1B. BENFORD'S LAW SECOND-DIGIT TEST (0..=9 on amounts >= 10,000 IRT)
        // ---------------------------------------------------------------------
        let mut counts2 = [0usize; 10];
        let mut sample2 = 0usize;
        for tx in &txs {
            if tx.amount_irt >= 10_000.0 {
                if let Some(d2) = second_significant_digit(tx.amount_irt) {
                    counts2[d2 as usize] += 1;
                    sample2 += 1;
                }
            }
        }
        let mut digits2 = Vec::with_capacity(10);
        let mut chi2 = 0.0_f64;
        let mut abs_diff2 = 0.0_f64;
        for d in 0u8..=9 {
            let exp_p = benford_second_digit_expected(d);
            let obs_c = counts2[d as usize];
            let obs_p = if sample2 > 0 { obs_c as f64 / sample2 as f64 } else { 0.0 };
            if sample2 > 0 {
                let exp_c = exp_p * sample2 as f64;
                if exp_c > 0.0 {
                    let df = obs_c as f64 - exp_c;
                    chi2 += (df * df) / exp_c;
                }
                abs_diff2 += (obs_p - exp_p).abs();
            }
            digits2.push(BenfordDigitStat {
                digit: d,
                observed_count: obs_c,
                observed_pct: round2(obs_p * 100.0),
                expected_pct: round2(exp_p * 100.0),
                diff_pct: round2((obs_p - exp_p) * 100.0),
            });
        }
        let mad2 = if sample2 > 0 { (abs_diff2 / 10.0 * 10000.0).round() / 10000.0 } else { 0.0 };
        let suff2 = sample2 >= 20;
        let (conf2, conf2_fa) = if !suff2 {
            ("insufficient".to_string(), "حجم نمونه رقم دوم کمتر از ۲۰ تراکنش است".to_string())
        } else if mad2 <= 0.008 {
            ("close".to_string(), "انطباق عالی رقم دوم با قانون بنفورد".to_string())
        } else if mad2 <= 0.012 {
            ("acceptable".to_string(), "انطباق قابل قبول رقم دوم بنفورد".to_string())
        } else {
            findings.push(ForensicFinding {
                code: "BENFORD_SECOND_DIGIT_ANOMALY".into(),
                severity: "low".into(),
                title_fa: "تمرکز غیرطبیعی روی ارقام دوم (رندسازی / اعداد ساختگی)".into(),
                detail_fa: format!("آزمون رقم دوم بنفورد در {} تراکنش مقدار MAD = {:.4} را نشان می‌دهد.", sample2, mad2),
                affected_ids: vec![],
                amount_irt: 0.0,
            });
            ("nonconforming".to_string(), "انحراف رقم دوم از توزیع طبیعی بنفورد".to_string())
        };
        let benford_second_digit = BenfordReport {
            sample_size: sample2,
            sufficient_sample: suff2,
            chi_square: round2(chi2),
            mad: mad2,
            conformity: conf2,
            conformity_fa: conf2_fa,
            digits: digits2,
        };

        // Expense slice for duplicate / outlier / split checks
        let expenses: Vec<&TxRow> = txs
            .iter()
            .filter(|t| t.kind == "expense" && t.amount_irt >= 1_000.0)
            .collect();

        // ---------------------------------------------------------------------
        // 2. DUPLICATE PAYMENT DETECTOR (within ±1 IRT & <= 3 days)
        // ---------------------------------------------------------------------
        let mut dup_seen: std::collections::HashSet<(String, String)> = std::collections::HashSet::new();
        let mut dup_count = 0usize;
        for i in 0..expenses.len() {
            if dup_count >= 15 {
                break;
            }
            let a = expenses[i];
            let ta = normalize_title_key(&a.title);
            for j in (i + 1)..expenses.len() {
                let b = expenses[j];
                if (a.amount_irt - b.amount_irt).abs() > 1.0 {
                    continue;
                }
                let within_3_days = match (a.date, b.date) {
                    (Some(da), Some(db)) => (da - db).num_days().abs() <= 3,
                    _ => a.occurred_at == b.occurred_at,
                };
                if !within_3_days {
                    continue;
                }
                let tb = normalize_title_key(&b.title);
                if a.account_id == b.account_id || titles_similar(&ta, &tb) {
                    let key = if a.id < b.id {
                        (a.id.clone(), b.id.clone())
                    } else {
                        (b.id.clone(), a.id.clone())
                    };
                    if dup_seen.insert(key) {
                        findings.push(ForensicFinding {
                            code: "DUPLICATE_PAYMENT".into(),
                            severity: "high".into(),
                            title_fa: format!("احتمال پرداخت تکراری: {:.0} تومان", a.amount_irt),
                            detail_fa: format!(
                                "دو هزینه هم‌مبلغ («{}» در {} و «{}» در {}) در بازه ۳ روزه یافت شد.",
                                a.title, a.occurred_at, b.title, b.occurred_at
                            ),
                            affected_ids: vec![a.id.clone(), b.id.clone()],
                            amount_irt: a.amount_irt,
                        });
                        dup_count += 1;
                        break;
                    }
                }
            }
        }

        // ---------------------------------------------------------------------
        // 2B. FUZZY NEAR-DUPLICATE PAYMENTS (<=5 days, <=1.5% delta, Dice>=0.70)
        // ---------------------------------------------------------------------
        let mut fuzzy_dup_cnt = 0usize;
        for i in 0..expenses.len() {
            if fuzzy_dup_cnt >= 10 {
                break;
            }
            let a = expenses[i];
            for j in (i + 1)..expenses.len() {
                let b = expenses[j];
                let key = if a.id < b.id { (a.id.clone(), b.id.clone()) } else { (b.id.clone(), a.id.clone()) };
                if dup_seen.contains(&key) {
                    continue;
                }
                let max_amt = a.amount_irt.max(b.amount_irt);
                let rel_diff = (a.amount_irt - b.amount_irt).abs() / max_amt;
                if rel_diff > 0.015 {
                    continue;
                }
                let within_5_days = match (a.date, b.date) {
                    (Some(da), Some(db)) => (da - db).num_days().abs() <= 5,
                    _ => a.occurred_at == b.occurred_at,
                };
                if !within_5_days {
                    continue;
                }
                let sim = persian_dice_similarity(&a.title, &b.title);
                if sim >= 0.70 && dup_seen.insert(key) {
                    findings.push(ForensicFinding {
                        code: "NEAR_DUPLICATE_PAYMENT".into(),
                        severity: "medium".into(),
                        title_fa: format!("پرداخت شبه‌تکراری با اختلاف جزئی: «{}»", a.title),
                        detail_fa: format!(
                            "تراکنش‌های {:.0} و {:.0} تومان (تشابه {:.0}٪) طی ۵ روز ثبت شده‌اند؛ احتمال پرداخت مضاعف یا کسر کارمزد.",
                            a.amount_irt, b.amount_irt, sim * 100.0
                        ),
                        affected_ids: vec![a.id.clone(), b.id.clone()],
                        amount_irt: max_amt,
                    });
                    fuzzy_dup_cnt += 1;
                    break;
                }
            }
        }

        // ---------------------------------------------------------------------
        // 3. ROBUST MODIFIED Z-SCORE (MEDIAN + MAD) & TUKEY IQR OUTLIER DETECTOR
        // ---------------------------------------------------------------------
        let mut by_cat: HashMap<String, Vec<&TxRow>> = HashMap::new();
        for e in &expenses {
            let key = e.category_id.clone().unwrap_or_else(|| "uncategorized".into());
            by_cat.entry(key).or_default().push(e);
        }
        let mut outlier_count = 0usize;
        for group in by_cat.values() {
            if group.len() < 4 || outlier_count >= 10 {
                continue;
            }
            let mut vals: Vec<f64> = group.iter().map(|t| t.amount_irt).collect();
            vals.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
            let med = median_sorted(&vals);
            let mut abs_devs: Vec<f64> = vals.iter().map(|v| (v - med).abs()).collect();
            abs_devs.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
            let mad_val = median_sorted(&abs_devs);

            let n = vals.len() as f64;
            let mean = vals.iter().sum::<f64>() / n;
            let std_dev = (vals.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / n).sqrt();
            let q1 = vals[vals.len() / 4];
            let q3 = vals[(vals.len() * 3) / 4];
            let tukey_upper = q3 + 1.5 * (q3 - q1);

            for t in group {
                let (is_out, label_metric) = if mad_val > 1.0 {
                    let mz = 0.6745 * (t.amount_irt - med) / mad_val;
                    (mz >= 3.5, format!("Z_m = {:.1}", mz))
                } else if q3 > q1 && t.amount_irt > tukey_upper && t.amount_irt > med * 2.0 {
                    (true, "Tukey IQR > 1.5×".into())
                } else if std_dev > 1.0 {
                    let z = (t.amount_irt - mean) / std_dev;
                    (z >= 2.5, format!("Z = {:.1}σ", z))
                } else {
                    (false, String::new())
                };

                if is_out {
                    findings.push(ForensicFinding {
                        code: "Z_SCORE_OUTLIER".into(),
                        severity: "medium".into(),
                        title_fa: format!("هزینه جهشی غیرعادی ({}): {}", label_metric, t.title),
                        detail_fa: format!(
                            "مبلغ {:.0} تومان انحراف معنادار از میانه این دسته ({:.0} تومان) دارد.",
                            t.amount_irt, med
                        ),
                        affected_ids: vec![t.id.clone()],
                        amount_irt: t.amount_irt,
                    });
                    outlier_count += 1;
                    if outlier_count >= 10 {
                        break;
                    }
                }
            }
        }

        // ---------------------------------------------------------------------
        // 4. SPLIT-BELOW-THRESHOLD FRAUD CHECK
        // ---------------------------------------------------------------------
        let thresholds = [5_000_000.0_f64, 10_000_000.0, 20_000_000.0, 50_000_000.0, 100_000_000.0];
        let mut by_day_cat: HashMap<(String, String), Vec<&TxRow>> = HashMap::new();
        for e in &expenses {
            let ck = e
                .category_id
                .clone()
                .unwrap_or_else(|| normalize_title_key(&e.title));
            by_day_cat.entry((e.occurred_at.clone(), ck)).or_default().push(e);
        }
        for ((day, _), grp) in by_day_cat {
            if grp.len() < 2 {
                continue;
            }
            for &thresh in &thresholds {
                let near_below: Vec<&TxRow> = grp
                    .iter()
                    .copied()
                    .filter(|t| t.amount_irt >= thresh * 0.75 && t.amount_irt < thresh)
                    .collect();
                if near_below.len() >= 2 {
                    let sum: f64 = near_below.iter().map(|t| t.amount_irt).sum();
                    if sum > thresh {
                        findings.push(ForensicFinding {
                            code: "SPLIT_BELOW_THRESHOLD".into(),
                            severity: "high".into(),
                            title_fa: format!(
                                "خردکردن مبلغ زیر سقف کنترلی ({:.0} میلیون تومان)",
                                thresh / 1_000_000.0
                            ),
                            detail_fa: format!(
                                "{} هزینه جداگانه در تاریخ {} هرکدام درست زیر سقف {:.0} تومان (مجموعاً {:.0} تومان) ثبت شده‌اند.",
                                near_below.len(),
                                day,
                                thresh,
                                sum
                            ),
                            affected_ids: near_below.iter().map(|t| t.id.clone()).collect(),
                            amount_irt: sum,
                        });
                        break;
                    }
                }
            }
        }

        // ---------------------------------------------------------------------
        // 5. ROUND-NUMBER BIAS CHECK
        // ---------------------------------------------------------------------
        if expenses.len() >= 10 {
            let exact_millions = expenses
                .iter()
                .filter(|t| (t.amount_irt % 1_000_000.0).abs() < 1.0)
                .count();
            let ratio = (exact_millions as f64) / (expenses.len() as f64);
            if ratio > 0.85 {
                findings.push(ForensicFinding {
                    code: "ROUND_NUMBER_BIAS".into(),
                    severity: "low".into(),
                    title_fa: "غلبه شدید اعداد رند میلیونی در هزینه‌ها".into(),
                    detail_fa: format!(
                        "{:.0}٪ از هزینه‌ها مضرب دقیق یک میلیون تومان هستند؛ ممکن است مبالغ به‌جای فاکتور دقیق به‌صورت تخمینی ثبت شده باشند.",
                        ratio * 100.0
                    ),
                    affected_ids: vec![],
                    amount_irt: 0.0,
                });
            }
        }

        // ---------------------------------------------------------------------
        // 6. INSTITUTIONAL FINANCIAL RATIOS SUITE
        // ---------------------------------------------------------------------
        let bs = self.get_balance_sheet()?;
        let pnl = self.get_income_statement(None, None)?;
        let cf = self.get_cash_flow_statement(None, None)?;

        let current_assets = if bs.current_assets_irt > 0.0 {
            bs.current_assets_irt
        } else {
            bs.cash_and_banks_irt
                + bs.petty_cash_irt
                + bs.fx_and_gold_irt
                + bs.accounts_receivable_irt
                + bs.inventory_value_irt
        };
        let current_liabilities = if bs.current_liabilities_irt > 0.0 {
            bs.current_liabilities_irt
        } else {
            bs.total_liabilities_irt
        };
        let liquid_cash = bs.cash_and_banks_irt + bs.petty_cash_irt + bs.fx_and_gold_irt;
        let working_capital = (current_assets - current_liabilities).round();
        let quick_assets = (current_assets - bs.inventory_value_irt).max(0.0);

        // Altman Emerging-Market Z''-Score: 6.56*X1 + 3.26*X2 + 6.72*X3 + 1.05*X4
        let (altman_z, altman_zone) = if bs.total_assets_irt > 1.0 && bs.total_liabilities_irt > 1.0 {
            let x1 = working_capital / bs.total_assets_irt;
            let ret_earn = if bs.retained_earnings_irt.abs() > 1.0 {
                bs.retained_earnings_irt
            } else {
                bs.net_equity_irt
            };
            let x2 = ret_earn / bs.total_assets_irt;
            let ebit = if pnl.operating_profit_irt.abs() > 1.0 {
                pnl.operating_profit_irt
            } else {
                pnl.net_profit_irt
            };
            let x3 = ebit / bs.total_assets_irt;
            let x4 = bs.net_equity_irt / bs.total_liabilities_irt;
            let z = round2(6.56 * x1 + 3.26 * x2 + 6.72 * x3 + 1.05 * x4);
            let zone = if z > 2.60 {
                "منطقه امن مالی (Safe Zone)".to_string()
            } else if z >= 1.10 {
                "منطقه خاکستری — نیازمند کنترل نقدینگی (Grey Zone)".to_string()
            } else {
                "منطقه هشدار نکول مالی (Distress Zone)".to_string()
            };
            (Some(z), Some(zone))
        } else {
            (None, None)
        };

        // Working Capital Cash Conversion Cycle (DSO + DIO - DPO)
        let dso = (pnl.net_revenue_irt > 1.0).then(|| round1((bs.accounts_receivable_irt / pnl.net_revenue_irt) * 365.0));
        let dio = (pnl.cogs_irt > 1.0).then(|| round1((bs.inventory_value_irt / pnl.cogs_irt) * 365.0));
        let dpo = (pnl.cogs_irt > 1.0).then(|| round1((bs.accounts_payable_irt / pnl.cogs_irt) * 365.0));
        let ccc = match (dso, dio, dpo) {
            (Some(a), Some(b), Some(c)) => Some(round1(a + b - c)),
            _ => None,
        };

        let ratios = FinancialRatios {
            current_ratio: (current_liabilities > 1.0).then(|| round2(current_assets / current_liabilities)),
            cash_ratio: (current_liabilities > 1.0).then(|| round2(liquid_cash / current_liabilities)),
            quick_ratio: (current_liabilities > 1.0).then(|| round2(quick_assets / current_liabilities)),
            working_capital_irt: working_capital,
            debt_to_equity: (bs.net_equity_irt.abs() > 1.0)
                .then(|| round2(bs.total_liabilities_irt / bs.net_equity_irt)),
            gross_margin_pct: pnl.gross_margin_percent,
            net_margin_pct: pnl.net_margin_percent,
            operating_cashflow_ratio: (current_liabilities > 1.0)
                .then(|| round2(cf.net_operating_irt / current_liabilities)),
            receivables_share_pct: if bs.total_assets_irt > 1.0 {
                round1((bs.accounts_receivable_irt / bs.total_assets_irt) * 100.0)
            } else {
                0.0
            },
            altman_z_double_prime: altman_z,
            altman_zone_fa: altman_zone,
            dso_days: dso,
            dio_days: dio,
            dpo_days: dpo,
            cash_conversion_cycle_days: ccc,
        };

        // ---------------------------------------------------------------------
        // 7. FORENSIC SCORE & GRADE
        // ---------------------------------------------------------------------
        let mut penalty = 0i32;
        for f in &findings {
            penalty += match f.severity.as_str() {
                "high" => 15,
                "medium" => 7,
                "low" => 3,
                _ => 0,
            };
        }
        let score = (100 - penalty).clamp(0, 100) as u8;
        let grade = match score {
            90..=100 => "A+",
            80..=89 => "A",
            70..=79 => "B",
            55..=69 => "C",
            _ => "D",
        }
        .to_string();

        Ok(ForensicAuditReport {
            audited_at_jalali: today_jalali().format_slash(),
            score,
            grade,
            transactions_analyzed: txs.len(),
            benford,
            benford_second_digit,
            findings,
            ratios,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::edition::AppEdition;
    use crate::engine::LedgerEngine;
    use crate::models::{ActorContext, CreateTransactionInput};

    #[test]
    fn test_forensic_duplicate_outlier_and_split_detection() {
        let human = ActorContext::human();
        let eng = LedgerEngine::open_in_memory_for_edition(true, AppEdition::Business).unwrap();
        let acc = eng.list_accounts(false).unwrap().into_iter().next().unwrap();
        let exp_cat = eng
            .list_categories(Some("expense"))
            .unwrap()
            .into_iter()
            .next()
            .unwrap();

        // Seed 6 baseline small expenses in category for Z-score stats
        for i in 0..6 {
            eng.create_transaction(
                CreateTransactionInput {
                    kind: "expense".into(),
                    amount: 200_000.0 + (i as f64) * 15_000.0,
                    account_id: acc.id.clone(),
                    category_id: Some(exp_cat.id.clone()),
                    project_id: None,
                    client_id: None,
                    invoice_id: None,
                    debt_id: None,
                    cost_center_id: None,
                    title: format!("خرید مصرفی شماره {}", i + 1),
                    notes: None,
                    tags: vec![],
                    occurred_at: Some("2026-12-01".into()),
                    idempotency_key: None,
                },
                &human,
            )
            .unwrap();
        }

        // Inject duplicate payment within 1 day
        for d in ["2026-12-10", "2026-12-11"] {
            eng.create_transaction(
                CreateTransactionInput {
                    kind: "expense".into(),
                    amount: 1_234_567.0,
                    account_id: acc.id.clone(),
                    category_id: Some(exp_cat.id.clone()),
                    project_id: None,
                    client_id: None,
                    invoice_id: None,
                    debt_id: None,
                    cost_center_id: None,
                    title: "قبض اینترنت دفتر".into(),
                    notes: None,
                    tags: vec![],
                    occurred_at: Some(d.into()),
                    idempotency_key: None,
                },
                &human,
            )
            .unwrap();
        }

        // Inject split-below-10M payments on same day + massive outlier
        for title in ["تجهیز پارت الف", "تجهیز پارت ب"] {
            eng.create_transaction(
                CreateTransactionInput {
                    kind: "expense".into(),
                    amount: 9_600_000.0,
                    account_id: acc.id.clone(),
                    category_id: Some(exp_cat.id.clone()),
                    project_id: None,
                    client_id: None,
                    invoice_id: None,
                    debt_id: None,
                    cost_center_id: None,
                    title: title.into(),
                    notes: None,
                    tags: vec![],
                    occurred_at: Some("2026-12-14".into()),
                    idempotency_key: None,
                },
                &human,
            )
            .unwrap();
        }

        eng.create_transaction(
            CreateTransactionInput {
                kind: "expense".into(),
                amount: 85_000_000.0,
                account_id: acc.id.clone(),
                category_id: Some(exp_cat.id.clone()),
                project_id: None,
                client_id: None,
                invoice_id: None,
                debt_id: None,
                cost_center_id: None,
                title: "هزینه جهشی غیرعادی".into(),
                notes: None,
                tags: vec![],
                occurred_at: Some("2026-12-15".into()),
                idempotency_key: None,
            },
            &human,
        )
        .unwrap();

        let report = eng.run_forensic_audit().unwrap();
        assert!(report.transactions_analyzed >= 11);
        assert!(report.findings.iter().any(|f| f.code == "DUPLICATE_PAYMENT"));
        assert!(report.findings.iter().any(|f| f.code == "SPLIT_BELOW_THRESHOLD"));
        assert!(report.findings.iter().any(|f| f.code == "Z_SCORE_OUTLIER"));
        assert!(report.score < 100);
        assert_eq!(report.benford.digits.len(), 9);
    }

    #[test]
    fn test_forensic_corporate_ratios_and_benford() {
        let corp = LedgerEngine::open_in_memory_for_edition(true, AppEdition::Corporate).unwrap();
        let report = corp.run_forensic_audit().unwrap();
        assert_eq!(report.benford.digits.len(), 9);
        assert_eq!(report.benford_second_digit.digits.len(), 10);
        assert!(report.ratios.current_ratio.is_some());
        assert!(report.ratios.quick_ratio.is_some());
        assert!(report.ratios.cash_ratio.is_some());
        assert!(report.ratios.debt_to_equity.is_some());
        assert!(report.ratios.altman_z_double_prime.is_some());
    }

    #[test]
    fn test_benford_second_digit_law_sums_to_1_and_fuzzy_near_dup() {
        let sum: f64 = (0u8..=9).map(benford_second_digit_expected).sum();
        assert!((sum - 1.0).abs() < 1e-9);

        let human = ActorContext::human();
        let eng = LedgerEngine::open_in_memory_for_edition(true, AppEdition::Personal).unwrap();
        let acc = eng.list_accounts(false).unwrap().into_iter().next().unwrap();

        eng.create_transaction(
            CreateTransactionInput {
                kind: "expense".into(),
                amount: 2_000_000.0,
                account_id: acc.id.clone(),
                category_id: None,
                project_id: None,
                client_id: None,
                invoice_id: None,
                debt_id: None,
                cost_center_id: None,
                title: "پرداخت هاست ابری آروان".into(),
                notes: None,
                tags: vec![],
                occurred_at: Some("2026-12-10".into()),
                idempotency_key: None,
            },
            &human,
        )
        .unwrap();
        eng.create_transaction(
            CreateTransactionInput {
                kind: "expense".into(),
                amount: 2_015_000.0, // +0.75% slight difference within 5 days!
                account_id: acc.id,
                category_id: None,
                project_id: None,
                client_id: None,
                invoice_id: None,
                debt_id: None,
                cost_center_id: None,
                title: "پرداخت هاست ابری اروان".into(),
                notes: None,
                tags: vec![],
                occurred_at: Some("2026-12-12".into()),
                idempotency_key: None,
            },
            &human,
        )
        .unwrap();

        let report = eng.run_forensic_audit().unwrap();
        assert!(report.findings.iter().any(|f| f.code == "NEAR_DUPLICATE_PAYMENT"));
    }
}
