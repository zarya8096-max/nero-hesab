use crate::edition::AppEdition;
use crate::engine::LedgerEngine;
use crate::error::CoreResult;
use crate::jalali::{jalali_month_name, today_jalali};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SmartAlert {
    pub id: String,
    pub severity: String, // info, success, warning, critical
    pub category: String, // budget, freelance, bills, runway, savings, agent
    pub title: String,
    pub message: String,
    pub action_page: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HealthBreakdown {
    pub savings_score: i32,    // 0..25
    pub runway_score: i32,     // 0..25
    pub budget_score: i32,     // 0..25
    pub freelance_score: i32,  // 0..25
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FinancialInsights {
    pub health_score: i32, // 0..100
    pub health_grade: String, // عالی، خوب، نیاز به توجه، هشدار
    pub breakdown: HealthBreakdown,
    pub avg_monthly_income_irt: f64,
    pub avg_monthly_expense_irt: f64,
    pub projected_month_end_net_irt: f64,
    pub alerts: Vec<SmartAlert>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ForecastRequest {
    #[serde(default = "default_months")]
    pub months: usize,
    #[serde(default)]
    pub extra_monthly_income_irt: f64,
    #[serde(default)]
    pub expense_reduction_percent: f64,
    #[serde(default = "default_true")]
    pub include_open_invoices: bool,
}
fn default_months() -> usize {
    6
}
fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ForecastPoint {
    pub month_index: usize,
    pub jalali_month: String,
    pub month_name: String,
    pub projected_income_irt: f64,
    pub projected_expense_irt: f64,
    pub projected_net_irt: f64,
    pub projected_net_worth_irt: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CashflowForecast {
    pub base_net_worth_irt: f64,
    pub base_monthly_income_irt: f64,
    pub base_monthly_expense_irt: f64,
    pub ending_net_worth_irt: f64,
    pub total_projected_savings_irt: f64,
    pub points: Vec<ForecastPoint>,
}

pub fn compute_insights(engine: &LedgerEngine) -> CoreResult<FinancialInsights> {
    let ov = engine.get_overview()?;
    let budgets = engine.list_budgets(None)?;
    let invoices = if engine.edition() == AppEdition::Freelance {
        engine.list_invoices(None)?
    } else {
        vec![]
    };
    let recurring = engine.list_recurring()?;
    let debts = engine.list_debts()?;
    let cheques = engine.list_cheques(Some("pending"))?;

    // 3-month active averages
    let recent: Vec<_> = ov.monthly_trend.iter().rev().take(3).collect();
    let inc_months = recent.iter().filter(|m| m.income_irt > 0.0).count().max(1) as f64;
    let exp_months = recent.iter().filter(|m| m.expense_irt > 0.0).count().max(1) as f64;
    let avg_inc = (recent.iter().map(|m| m.income_irt).sum::<f64>() / inc_months).round();
    let avg_exp = (recent.iter().map(|m| m.expense_irt).sum::<f64>() / exp_months).round();

    // 1. Savings score (0..25)
    let savings_score = if ov.savings_rate_percent >= 40.0 {
        25
    } else if ov.savings_rate_percent >= 25.0 {
        21
    } else if ov.savings_rate_percent >= 10.0 {
        16
    } else if ov.savings_rate_percent > 0.0 {
        10
    } else {
        4
    };

    // 2. Runway score (0..25)
    let runway_score = if ov.runway_months >= 6.0 {
        25
    } else if ov.runway_months >= 3.0 {
        19
    } else if ov.runway_months >= 1.5 {
        12
    } else {
        5
    };

    // 3. Budget adherence score (0..25)
    let exceeded_cnt = budgets.iter().filter(|b| b.status == "exceeded").count();
    let warning_cnt = budgets.iter().filter(|b| b.status == "warning").count();
    let budget_score = (25 - (exceeded_cnt as i32 * 8) - (warning_cnt as i32 * 3)).clamp(4, 25);

    // 4. Freelance & receivables health (0..25)
    let overdue_cnt = ov.overdue_invoices_count;
    let debt_ratio = if ov.total_net_worth_irt > 0.0 {
        ov.total_payables_irt / ov.total_net_worth_irt
    } else {
        0.0
    };
    let freelance_score = (25 - (overdue_cnt as i32 * 7) - if debt_ratio > 0.3 { 6 } else { 0 }).clamp(5, 25);

    let health_score = (savings_score + runway_score + budget_score + freelance_score).clamp(0, 100);
    let health_grade = if health_score >= 82 {
        "عالی"
    } else if health_score >= 65 {
        "خوب و متعادل"
    } else if health_score >= 45 {
        "نیاز به مدیریت"
    } else {
        "هشدار مالی"
    }
    .to_string();

    // Smart actionable Persian alerts
    let mut alerts = Vec::new();

    if ov.pending_proposals_count > 0 {
        alerts.push(SmartAlert {
            id: "al_agent_queue".into(),
            severity: "info".into(),
            category: "agent".into(),
            title: format!("{} پیشنهاد ایجنت منتظر تایید شماست", ov.pending_proposals_count),
            message: "ایجنت‌های متصل به MCP یا API پیشنهادهایی ثبت کرده‌اند که با یک کلیک می‌توانید بررسی و اجرا کنید.".into(),
            action_page: Some("agents".into()),
        });
    }

    for b in budgets.iter().filter(|b| b.status == "exceeded" || b.status == "warning").take(2) {
        alerts.push(SmartAlert {
            id: format!("al_bdg_{}", b.category_id),
            severity: if b.status == "exceeded" { "critical" } else { "warning" }.into(),
            category: "budget".into(),
            title: if b.status == "exceeded" {
                format!("عبور از سقف بودجه «{}» ({}٪)", b.category_name, b.percent_used)
            } else {
                format!("نزدیک شدن به سقف بودجه «{}» ({}٪)", b.category_name, b.percent_used)
            },
            message: format!(
                "تاکنون {} تومان از سقف {} تومان در این ماه هزینه شده است.",
                b.spent_amount as i64, b.limit_amount as i64
            ),
            action_page: Some("budgets".into()),
        });
    }

    // Urgent Sayad Cheque Due-Soon Alert (within 7 days or overdue)
    let soon_cheques: Vec<_> = cheques.iter().filter(|c| c.days_until_due <= 7).collect();
    if let Some(first_chq) = soon_cheques.first() {
        let kind_fa = if first_chq.kind == "payable" { "پرداختی به" } else { "دریافتی از" };
        alerts.push(SmartAlert {
            id: format!("al_cheque_{}", first_chq.id),
            severity: if first_chq.days_until_due <= 2 { "critical" } else { "warning" }.into(),
            category: "cheques".into(),
            title: format!("یادآوری سررسید چک صیادی ({} چک نزدیک)", soon_cheques.len()),
            message: format!(
                "چک {} {} به مبلغ {} تومان در تاریخ {} ({} روز مانده) سررسید دارد.",
                kind_fa,
                first_chq.party_name,
                first_chq.amount as i64,
                first_chq.jalali_due_date,
                first_chq.days_until_due.max(0)
            ),
            action_page: Some("debts".into()),
        });
    }

    let open_invs: Vec<_> = invoices.iter().filter(|i| i.remaining_amount > 0.0).collect();
    if engine.edition() == AppEdition::Freelance && !open_invs.is_empty() {
        alerts.push(SmartAlert {
            id: "al_freelance_inv".into(),
            severity: if overdue_cnt > 0 { "warning" } else { "info" }.into(),
            category: "freelance".into(),
            title: format!("{} صورتحساب فریلنسری باز دارید", open_invs.len()),
            message: format!(
                "مجموع مطالبات باز فاکتورها حدود {} تومان است. از بخش پروژه‌ها و فاکتور می‌توانید پیگیری یا تسویه کنید.",
                ov.freelance_outstanding_irt as i64
            ),
            action_page: Some("freelance".into()),
        });
    }

    // Nero Business specific alerts: Low-stock inventory + Customer receivables
    if engine.edition() == AppEdition::Business {
        if let Ok(bs) = engine.get_business_summary() {
            if bs.low_stock_count > 0 {
                let first_names: Vec<String> = bs.low_stock_products.iter().take(2).map(|p| p.name.clone()).collect();
                alerts.push(SmartAlert {
                    id: "al_biz_low_stock".into(),
                    severity: "critical".into(),
                    category: "inventory".into(),
                    title: format!("هشدار اتمام موجودی انبار ({} کالا)", bs.low_stock_count),
                    message: format!("کالاهای زیر به نقطه سفارش رسیده‌اند: {}.", first_names.join("، ")),
                    action_page: Some("inventory".into()),
                });
            }
            if bs.total_customer_receivables_irt > 0.0 {
                alerts.push(SmartAlert {
                    id: "al_biz_receivables".into(),
                    severity: "warning".into(),
                    category: "parties".into(),
                    title: "مطالبات نسیه مشتریان باز است".into(),
                    message: format!(
                        "مجموع طلب شما از مشتریان {} تومان است. از بخش فاکتورها و اشخاص می‌توانید پیگیری و تسویه کنید.",
                        bs.total_customer_receivables_irt as i64
                    ),
                    action_page: Some("parties".into()),
                });
            }
        }
    }

    // Nero Corporate CFO alerts: Pending petty cash vouchers & cost-center budget overruns
    if engine.edition() == AppEdition::Corporate {
        if let Ok(cs) = engine.get_corporate_summary() {
            if cs.pending_petty_vouchers_count > 0 {
                alerts.push(SmartAlert {
                    id: "al_corp_petty".into(),
                    severity: "warning".into(),
                    category: "petty_cash".into(),
                    title: format!("{} سند هزینه تنخواه منتظر تایید مدیر مالی", cs.pending_petty_vouchers_count),
                    message: format!(
                        "مجموع اسناد تنخواه در انتظار بررسی {} تومان است. از بخش اموال و تنخواه‌گردان بررسی و تایید کنید.",
                        cs.pending_petty_vouchers_irt as i64
                    ),
                    action_page: Some("assets_petty".into()),
                });
            }
            if let Some(over_cc) = cs.cost_center_report.iter().find(|r| r.budget_utilization_percent >= 90.0) {
                alerts.push(SmartAlert {
                    id: format!("al_cc_{}", over_cc.cost_center_id),
                    severity: if over_cc.budget_utilization_percent >= 100.0 { "critical" } else { "warning" }.into(),
                    category: "cost_center".into(),
                    title: format!("هشدار بودجه مرکز هزینه «{}» ({}٪)", over_cc.name, over_cc.budget_utilization_percent),
                    message: format!(
                        "هزینه ماهانه واحد {} به {} تومان از بودجه {} تومان رسیده است.",
                        over_cc.name, over_cc.total_cost_irt as i64, over_cc.monthly_budget_irt as i64
                    ),
                    action_page: Some("payroll".into()),
                });
            }
        }
    }

    let active_bills = recurring.iter().filter(|r| r.is_active).count();
    if active_bills > 0 {
        alerts.push(SmartAlert {
            id: "al_recurring".into(),
            severity: "info".into(),
            category: "bills".into(),
            title: if engine.edition() == AppEdition::Personal {
                format!("{} قسط، اجاره و قبض ماهانه فعال", active_bills)
            } else {
                format!("{} اشتراک و هزینه دوره‌ای فعال", active_bills)
            },
            message: format!(
                "نزدیک‌ترین سررسید: «{}» در تاریخ {}",
                recurring[0].title, recurring[0].jalali_next_due_date
            ),
            action_page: Some("debts".into()),
        });
    }

    let open_rec_debts = debts.iter().filter(|d| d.kind == "receivable" && d.status != "settled").count();
    if ov.savings_rate_percent >= 35.0 && alerts.len() < 4 {
        alerts.push(SmartAlert {
            id: "al_great_savings".into(),
            severity: "success".into(),
            category: "savings".into(),
            title: format!("نرخ پس‌انداز درخشان ({}٪)", ov.savings_rate_percent),
            message: format!(
                "با باند مالی {} ماهه در وضعیت بسیار پایداری هستید.{}",
                ov.runway_months,
                if open_rec_debts > 0 { " یادآوری: چند طلب شخصی باز هم برای وصول دارید." } else { "" }
            ),
            action_page: Some("reports".into()),
        });
    }

    Ok(FinancialInsights {
        health_score,
        health_grade,
        breakdown: HealthBreakdown {
            savings_score,
            runway_score,
            budget_score,
            freelance_score,
        },
        avg_monthly_income_irt: avg_inc,
        avg_monthly_expense_irt: avg_exp,
        projected_month_end_net_irt: (ov.monthly_income_irt - ov.monthly_expense_irt).round(),
        alerts,
    })
}

pub fn simulate_forecast(engine: &LedgerEngine, req: ForecastRequest) -> CoreResult<CashflowForecast> {
    let ov = engine.get_overview()?;
    let insights = compute_insights(engine)?;
    let months = req.months.clamp(1, 24);

    let base_inc = if insights.avg_monthly_income_irt > 0.0 {
        insights.avg_monthly_income_irt
    } else {
        ov.monthly_income_irt
    };
    let base_exp = if insights.avg_monthly_expense_irt > 0.0 {
        insights.avg_monthly_expense_irt
    } else {
        ov.monthly_expense_irt
    };

    let reduction = (req.expense_reduction_percent.clamp(-100.0, 90.0)) / 100.0;
    let sim_exp = (base_exp * (1.0 - reduction)).max(0.0).round();
    let sim_inc = (base_inc + req.extra_monthly_income_irt).max(0.0).round();

    let today_j = today_jalali();
    let mut jy = today_j.year;
    let mut jm = today_j.month;
    let mut nw = ov.total_net_worth_irt;
    let mut points = Vec::with_capacity(months);
    let mut total_savings = 0.0;

    for idx in 1..=months {
        jm += 1;
        if jm > 12 {
            jm = 1;
            jy += 1;
        }
        // Factor in open freelance receivables in month 1 if enabled (Freelance edition only)
        let month_inc = if engine.edition() == AppEdition::Freelance && idx == 1 && req.include_open_invoices {
            sim_inc + (ov.freelance_outstanding_irt * 0.7).round()
        } else {
            sim_inc
        };
        let net = (month_inc - sim_exp).round();
        nw = (nw + net).round();
        total_savings += net;

        points.push(ForecastPoint {
            month_index: idx,
            jalali_month: format!("{:04}/{:02}", jy, jm),
            month_name: jalali_month_name(jm).to_string(),
            projected_income_irt: month_inc,
            projected_expense_irt: sim_exp,
            projected_net_irt: net,
            projected_net_worth_irt: nw,
        });
    }

    Ok(CashflowForecast {
        base_net_worth_irt: ov.total_net_worth_irt,
        base_monthly_income_irt: base_inc,
        base_monthly_expense_irt: base_exp,
        ending_net_worth_irt: nw,
        total_projected_savings_irt: total_savings.round(),
        points,
    })
}
