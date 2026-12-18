use crate::edition::AppEdition;
use crate::engine::LedgerEngine;
use crate::error::CoreResult;
use crate::insights::{CashflowForecast, ForecastPoint, ForecastRequest};
use crate::jalali::{iso_to_jalali_str, jalali_month_name, today_jalali};
use crate::reconcile_algo::{normalize_fuzzy_text, persian_dice_similarity};
use chrono::{Duration, NaiveDate};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DetectedRecurringPattern {
    pub normalized_title: String,
    pub display_title: String,
    pub kind: String, // expense, income
    pub frequency: String, // weekly, biweekly, monthly, quarterly, yearly
    pub frequency_fa: String,
    pub avg_interval_days: f64,
    pub avg_amount_irt: f64,
    pub occurrences: usize,
    pub last_occurred_iso: String,
    pub last_occurred_jalali: String,
    pub predicted_next_iso: String,
    pub predicted_next_jalali: String,
    pub confidence: f32,
    pub already_tracked: bool,
}

/// Fits Holt's Damped Double Exponential Smoothing (`alpha=0.45, beta=0.22, phi=0.85`)
/// on a historical monthly series, returning `(level, trend, sigma_residual)`.
pub fn fit_holt_damped(series: &[f64]) -> (f64, f64, f64) {
    let active: Vec<f64> = series
        .iter()
        .copied()
        .skip_while(|v| *v <= 0.0)
        .collect();
    if active.is_empty() {
        return (0.0, 0.0, 0.0);
    }
    if active.len() == 1 {
        let l = active[0].max(0.0);
        return (l, 0.0, (l * 0.12).round());
    }

    let alpha = 0.45_f64;
    let beta = 0.22_f64;
    let phi = 0.85_f64;

    let mut level = active[0];
    let mut trend = (active[1] - active[0]).clamp(-active[0].max(1.0) * 0.35, active[0].max(1.0) * 0.35);
    let mut sq_err = 0.0_f64;
    let mut err_n = 0usize;

    for &y in &active[1..] {
        let forecast_1 = (level + phi * trend).max(0.0);
        let err = y - forecast_1;
        sq_err += err * err;
        err_n += 1;

        let next_level = alpha * y + (1.0 - alpha) * (level + phi * trend);
        let next_trend = beta * (next_level - level) + (1.0 - beta) * phi * trend;
        level = next_level.max(0.0);
        trend = next_trend.clamp(-level.max(1.0) * 0.4, level.max(1.0) * 0.4);
    }

    let sigma = if err_n > 0 {
        (sq_err / err_n as f64).sqrt()
    } else {
        level * 0.10
    };
    let sigma_floor = level * 0.06;
    (level.round(), trend.round(), sigma.max(sigma_floor).round())
}

fn damped_step_sum(phi: f64, horizon: usize) -> f64 {
    let mut sum = 0.0;
    let mut p = phi;
    for _ in 0..horizon {
        sum += p;
        p *= phi;
    }
    sum
}

/// Runs Institutional Holt Damped Cashflow Forecast layered with:
/// - Actual pending Sayad cheques (receivable minus payable) matched to each future Jalali `YYYY/MM`
/// - Monthly active recurring bills baseline
/// - P10 (10th percentile pessimistic) / P50 (median) / P90 (90th percentile optimistic) confidence fan
pub fn run_holt_cashflow_forecast(
    engine: &LedgerEngine,
    req: &ForecastRequest,
) -> CoreResult<CashflowForecast> {
    let ov = engine.get_overview()?;
    let months = req.months.clamp(1, 24);

    let hist_inc: Vec<f64> = ov.monthly_trend.iter().map(|m| m.income_irt).collect();
    let hist_exp: Vec<f64> = ov.monthly_trend.iter().map(|m| m.expense_irt).collect();

    let (inc_level, inc_slope, inc_sigma) = fit_holt_damped(&hist_inc);
    let (exp_level, exp_slope, exp_sigma) = fit_holt_damped(&hist_exp);

    let base_inc = if inc_level > 0.0 {
        inc_level
    } else {
        ov.monthly_income_irt
    };
    let base_exp = if exp_level > 0.0 {
        exp_level
    } else {
        ov.monthly_expense_irt
    };

    // Map pending Sayad cheques (converted to IRT) to exact Jalali YYYY/MM
    let rates = LedgerEngine::rates_map_pub(&*engine.lock_conn()?)?;
    let cheques = engine.list_cheques(Some("pending"))?;
    let mut cheque_net_by_month: HashMap<String, f64> = HashMap::new();
    for c in &cheques {
        let jm: String = c.jalali_due_date.chars().take(7).collect();
        let irt = LedgerEngine::to_irt_pub(c.amount, &c.currency, &rates);
        let delta = if c.kind == "receivable" { irt } else { -irt };
        *cheque_net_by_month.entry(jm).or_default() += delta;
    }

    // Active recurring obligations monthly baseline
    let recurring = engine.list_recurring()?;
    let monthly_rec_exp: f64 = recurring
        .iter()
        .filter(|r| r.is_active && r.kind == "expense")
        .map(|r| {
            let mult = match r.frequency.as_str() {
                "weekly" => 4.33,
                "yearly" => 1.0 / 12.0,
                _ => 1.0,
            };
            r.amount * mult
        })
        .sum();
    let monthly_rec_exp = monthly_rec_exp.round();

    let reduction = (req.expense_reduction_percent.clamp(-100.0, 90.0)) / 100.0;
    let combined_sigma = (inc_sigma * inc_sigma + exp_sigma * exp_sigma).sqrt().max(1.0);
    let z_90 = 1.28155_f64;
    let phi = 0.85_f64;

    let today_j = today_jalali();
    let mut jy = today_j.year;
    let mut jm = today_j.month;
    let mut nw_p50 = ov.total_net_worth_irt;
    let mut points = Vec::with_capacity(months);
    let mut total_savings = 0.0;
    let mut crunch_month: Option<String> = None;

    for idx in 1..=months {
        jm += 1;
        if jm > 12 {
            jm = 1;
            jy += 1;
        }
        let ym = format!("{:04}/{:02}", jy, jm);
        let damping = damped_step_sum(phi, idx);

        let raw_inc = (base_inc + inc_slope * damping).max(0.0);
        let raw_exp = (base_exp + exp_slope * damping).max(monthly_rec_exp * 0.5);

        let mut month_inc = (raw_inc + req.extra_monthly_income_irt).max(0.0).round();
        if engine.edition() == AppEdition::Freelance && idx == 1 && req.include_open_invoices {
            month_inc += (ov.freelance_outstanding_irt * 0.7).round();
        }
        let month_exp = (raw_exp * (1.0 - reduction)).max(0.0).round();
        let chq_net = cheque_net_by_month.get(&ym).copied().unwrap_or(0.0).round();

        let net = (month_inc - month_exp + chq_net).round();
        nw_p50 = (nw_p50 + net).round();
        total_savings += net;

        let band = (z_90 * combined_sigma * (idx as f64).sqrt()).round();
        let p10 = (nw_p50 - band).round();
        let p90 = (nw_p50 + band).round();

        if crunch_month.is_none() && (p10 < 0.0 || nw_p50 < 0.0) {
            crunch_month = Some(ym.clone());
        }

        points.push(ForecastPoint {
            month_index: idx,
            jalali_month: ym,
            month_name: jalali_month_name(jm).to_string(),
            projected_income_irt: month_inc,
            projected_expense_irt: month_exp,
            projected_net_irt: net,
            projected_net_worth_irt: nw_p50,
            p10_net_worth_irt: p10,
            p90_net_worth_irt: p90,
            scheduled_cheques_net_irt: chq_net,
            recurring_bills_irt: monthly_rec_exp,
        });
    }

    let p10_end = points.last().map(|p| p.p10_net_worth_irt).unwrap_or(nw_p50);
    let p90_end = points.last().map(|p| p.p90_net_worth_irt).unwrap_or(nw_p50);

    Ok(CashflowForecast {
        base_net_worth_irt: ov.total_net_worth_irt,
        base_monthly_income_irt: base_inc,
        base_monthly_expense_irt: base_exp,
        ending_net_worth_irt: nw_p50,
        total_projected_savings_irt: total_savings.round(),
        income_trend_slope_irt: inc_slope,
        expense_trend_slope_irt: exp_slope,
        monthly_volatility_irt: combined_sigma.round(),
        p10_ending_net_worth_irt: p10_end,
        p90_ending_net_worth_irt: p90_end,
        crunch_month_jalali: crunch_month,
        model_label_fa: "مدل هولت با روند میرا (Holt Damped Trend) + سررسید چک صیادی + باند P10/P50/P90".into(),
        points,
    })
}

impl LedgerEngine {
    /// Detects hidden periodic bills, subscriptions, rent, or salary inflows directly from transaction history
    /// using normalized title clustering + inter-arrival CV periodicity analysis!
    pub fn detect_recurring_patterns(&self) -> CoreResult<Vec<DetectedRecurringPattern>> {
        let rows: Vec<(String, String, f64, String)> = {
            let conn = self.lock_conn()?;
            let rates = Self::rates_map_pub(&conn)?;
            let mut stmt = conn.prepare(
                "SELECT title, kind, amount, currency, occurred_at
                 FROM transactions
                 WHERE kind IN ('expense', 'income')
                   AND COALESCE(notes, '') NOT LIKE '%__corp_internal__%'
                 ORDER BY occurred_at ASC
                 LIMIT 2000",
            )?;
            let mapped = stmt.query_map([], |r| {
                let title: String = r.get(0)?;
                let kind: String = r.get(1)?;
                let amt: f64 = r.get(2)?;
                let cur: String = r.get(3)?;
                let dt: String = r.get(4)?;
                Ok((title, kind, Self::to_irt_pub(amt, &cur, &rates), dt))
            })?;
            mapped.collect::<Result<Vec<_>, _>>()?
        };

        let existing_bills = self.list_recurring().unwrap_or_default();

        // Cluster by (kind, normalized title) merging near-identical titles via Dice >= 0.78
        struct Cluster {
            key: String,
            display_title: String,
            kind: String,
            items: Vec<(NaiveDate, f64, String)>,
        }
        let mut clusters: Vec<Cluster> = Vec::new();

        for (title, kind, amt_irt, dt_str) in rows {
            let Ok(date) = NaiveDate::parse_from_str(dt_str.trim(), "%Y-%m-%d") else {
                continue;
            };
            if amt_irt < 1_000.0 {
                continue;
            }
            let norm = normalize_fuzzy_text(&title);
            if norm.chars().count() < 3 {
                continue;
            }

            if let Some(cl) = clusters.iter_mut().find(|c| {
                c.kind == kind && (c.key == norm || persian_dice_similarity(&c.key, &norm) >= 0.78)
            }) {
                cl.items.push((date, amt_irt, dt_str));
            } else {
                clusters.push(Cluster {
                    key: norm,
                    display_title: title,
                    kind,
                    items: vec![(date, amt_irt, dt_str)],
                });
            }
        }

        let mut patterns = Vec::new();
        for mut cl in clusters {
            cl.items.sort_by_key(|(d, _, _)| *d);
            // Collapse same-day entries or require at least 3 distinct dates
            let mut distinct_dates: Vec<(NaiveDate, f64, String)> = Vec::new();
            for item in cl.items {
                if let Some(last) = distinct_dates.last_mut() {
                    if last.0 == item.0 {
                        last.1 += item.1;
                        continue;
                    }
                }
                distinct_dates.push(item);
            }
            if distinct_dates.len() < 3 {
                continue;
            }

            let mut gaps = Vec::with_capacity(distinct_dates.len() - 1);
            for w in distinct_dates.windows(2) {
                gaps.push((w[1].0 - w[0].0).num_days() as f64);
            }
            let mean_gap = gaps.iter().sum::<f64>() / (gaps.len() as f64);
            if mean_gap < 4.5 {
                continue;
            }
            let gap_var = gaps
                .iter()
                .map(|g| {
                    let d = g - mean_gap;
                    d * d
                })
                .sum::<f64>()
                / (gaps.len() as f64);
            let gap_cv = gap_var.sqrt() / mean_gap;
            if gap_cv > 0.30 {
                continue;
            }

            let (freq, freq_fa) = if (5.0..=9.0).contains(&mean_gap) {
                ("weekly", "هفتگی")
            } else if (12.0..=17.0).contains(&mean_gap) {
                ("biweekly", "دو هفته یک‌بار")
            } else if (24.0..=36.0).contains(&mean_gap) {
                ("monthly", "ماهانه")
            } else if (80.0..=105.0).contains(&mean_gap) {
                ("quarterly", "فصلی (۳ ماهه)")
            } else if (350.0..=380.0).contains(&mean_gap) {
                ("yearly", "سالانه")
            } else {
                continue;
            };

            let mean_amt = distinct_dates.iter().map(|x| x.1).sum::<f64>() / (distinct_dates.len() as f64);
            let amt_var = distinct_dates
                .iter()
                .map(|x| {
                    let d = x.1 - mean_amt;
                    d * d
                })
                .sum::<f64>()
                / (distinct_dates.len() as f64);
            let amt_cv = if mean_amt > 0.0 { amt_var.sqrt() / mean_amt } else { 1.0 };
            if amt_cv > 0.35 {
                continue;
            }

            let last = distinct_dates.last().unwrap();
            let next_date = last.0 + Duration::days(mean_gap.round() as i64);
            let next_iso = next_date.format("%Y-%m-%d").to_string();
            let next_j = iso_to_jalali_str(&next_iso);
            let last_j = iso_to_jalali_str(&last.2);

            let tracked = existing_bills.iter().any(|b| {
                b.is_active && persian_dice_similarity(&b.title, &cl.display_title) >= 0.65
            });
            let conf = (0.97 - gap_cv as f32 * 0.6 - amt_cv as f32 * 0.3).clamp(0.65, 0.99);

            patterns.push(DetectedRecurringPattern {
                normalized_title: cl.key,
                display_title: cl.display_title,
                kind: cl.kind,
                frequency: freq.to_string(),
                frequency_fa: freq_fa.to_string(),
                avg_interval_days: (mean_gap * 10.0).round() / 10.0,
                avg_amount_irt: mean_amt.round(),
                occurrences: distinct_dates.len(),
                last_occurred_iso: last.2.clone(),
                last_occurred_jalali: last_j,
                predicted_next_iso: next_iso,
                predicted_next_jalali: next_j,
                confidence: (conf * 100.0).round() / 100.0,
                already_tracked: tracked,
            });
        }

        patterns.sort_by(|a, b| {
            a.already_tracked
                .cmp(&b.already_tracked)
                .then_with(|| b.occurrences.cmp(&a.occurrences))
        });
        Ok(patterns)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::edition::AppEdition;
    use crate::models::{ActorContext, CreateTransactionInput};

    #[test]
    fn test_holt_damped_fit_and_confidence_fan_order() {
        let up_series = [10_000_000.0, 12_000_000.0, 14_500_000.0, 17_000_000.0, 20_000_000.0];
        let (lvl, slope, sigma) = fit_holt_damped(&up_series);
        assert!(lvl > 15_000_000.0);
        assert!(slope > 0.0);
        assert!(sigma > 0.0);

        let eng = LedgerEngine::open_in_memory_for_edition(true, AppEdition::Personal).unwrap();
        let fc = run_holt_cashflow_forecast(
            &eng,
            &ForecastRequest {
                months: 6,
                extra_monthly_income_irt: 0.0,
                expense_reduction_percent: 0.0,
                include_open_invoices: true,
            },
        )
        .unwrap();
        assert_eq!(fc.points.len(), 6);
        assert!(!fc.model_label_fa.is_empty());
        for pt in &fc.points {
            assert!(pt.p10_net_worth_irt <= pt.projected_net_worth_irt);
            assert!(pt.projected_net_worth_irt <= pt.p90_net_worth_irt);
        }
    }

    #[test]
    fn test_detect_hidden_monthly_recurring_pattern() {
        let human = ActorContext::human();
        let eng = LedgerEngine::open_in_memory_for_edition(true, AppEdition::Personal).unwrap();
        let acc = eng.list_accounts(false).unwrap().into_iter().next().unwrap();

        for d in ["2026-08-05", "2026-09-05", "2026-10-05", "2026-11-05"] {
            eng.create_transaction(
                CreateTransactionInput {
                    kind: "expense".into(),
                    amount: 490_000.0,
                    account_id: acc.id.clone(),
                    category_id: None,
                    project_id: None,
                    client_id: None,
                    invoice_id: None,
                    debt_id: None,
                    cost_center_id: None,
                    title: "اشتراک اینترنت فیبر شاتل".into(),
                    notes: None,
                    tags: vec![],
                    occurred_at: Some(d.into()),
                    idempotency_key: None,
                },
                &human,
            )
            .unwrap();
        }

        let detected = eng.detect_recurring_patterns().unwrap();
        let shatel = detected.iter().find(|p| p.display_title.contains("شاتل")).unwrap();
        assert_eq!(shatel.frequency, "monthly");
        assert_eq!(shatel.occurrences, 4);
        assert_eq!(shatel.predicted_next_iso, "2026-12-06");
        assert!(!shatel.already_tracked);
    }
}
