use crate::accounting::{post_journal_entry_conn, seed_gl_accounts};
use crate::engine::LedgerEngine;
use crate::error::{CoreError, CoreResult};
use crate::jalali::{
    current_jalali_month, iso_to_jalali_str, jalali_month_bounds, jalali_month_name,
    parse_jalali_month, today_iso, today_jalali,
};
use crate::models::*;
use chrono::Utc;
use rusqlite::params;
use serde_json::json;
use std::collections::HashMap;
use uuid::Uuid;

/// Official Iranian Social Security Organization (تأمین اجتماعی) monthly salary ceiling in IRT (7x min daily wage × 30).
pub const SSO_MONTHLY_CEILING_IRT: f64 = 73_000_000.0;

/// Progressive Iranian monthly salary tax calculator (Toman / IRT) — 10% / 15% / 20% / 25% / 30% tiers.
/// Respects each employee's configurable monthly tax exemption threshold (default 24M Toman).
pub fn calculate_iranian_salary_tax_irt(gross_irt: f64, monthly_exempt_irt: f64) -> f64 {
    let exempt = monthly_exempt_irt.max(0.0);
    if gross_irt <= exempt {
        return 0.0;
    }
    let taxable = gross_irt - exempt;
    let b1 = taxable.min(6_000_000.0);
    let b2 = (taxable - 6_000_000.0).clamp(0.0, 8_000_000.0);
    let b3 = (taxable - 14_000_000.0).clamp(0.0, 12_000_000.0);
    let b4 = (taxable - 26_000_000.0).clamp(0.0, 14_000_000.0);
    let b5 = (taxable - 40_000_000.0).max(0.0);
    let tax = b1 * 0.10 + b2 * 0.15 + b3 * 0.20 + b4 * 0.25 + b5 * 0.30;
    round_money(tax, "IRT")
}

/// Computes exact monthly payslip breakdown under Iranian Labor & Tax Law:
/// - Applies SSO monthly insurable ceiling (`SSO_MONTHLY_CEILING_IRT = 73M IRT`) to `ins_base`
/// - Applies Direct Taxes Act Art. 137 (`2/7` of employee SSO 7% premium exempt from salary tax)
pub fn compute_employee_payroll_preview(
    base_salary: f64,
    housing: f64,
    food: f64,
    children_count: i32,
    other_allowance: f64,
    overtime_bonus: f64,
    other_deductions: f64,
    emp_ins_pct: f64,
    er_ins_pct: f64,
    tax_exempt_monthly: f64,
) -> (f64, f64, f64, f64, f64, f64) {
    let child_allowance = (children_count.max(0) as f64) * 1_100_000.0;
    let allowances = round_money(housing.max(0.0) + food.max(0.0) + child_allowance + other_allowance.max(0.0), "IRT");
    let gross = round_money(base_salary.max(0.0) + allowances + overtime_bonus.max(0.0), "IRT");
    let ins_base = (gross - child_allowance).clamp(0.0, SSO_MONTHLY_CEILING_IRT);
    let emp_ins = round_money(ins_base * (emp_ins_pct.clamp(0.0, 30.0) / 100.0), "IRT");
    let er_ins = round_money(ins_base * (er_ins_pct.clamp(0.0, 40.0) / 100.0), "IRT");
    // Direct Taxes Act Art. 137: 2/7 of employee Social Security contribution is tax-deductible
    let sso_art137_exempt = round_money(emp_ins * (2.0 / 7.0), "IRT");
    let taxable_gross = (gross - sso_art137_exempt).max(0.0);
    let tax = calculate_iranian_salary_tax_irt(taxable_gross, tax_exempt_monthly);
    let net = round_money((gross - emp_ins - tax - other_deductions.max(0.0)).max(0.0), "IRT");
    (allowances, gross, emp_ins, er_ins, tax, net)
}

pub fn compute_monthly_asset_depreciation(
    purchase_cost: f64,
    salvage_value: f64,
    useful_life_months: i32,
    accumulated: f64,
    method: &str,
) -> f64 {
    let life = useful_life_months.max(1) as f64;
    let depreciable_remaining = (purchase_cost - salvage_value - accumulated).max(0.0);
    if depreciable_remaining <= 0.5 {
        return 0.0;
    }
    let raw = if method == "declining_balance" {
        let book = (purchase_cost - accumulated).max(0.0);
        book * (2.0 / life)
    } else {
        (purchase_cost - salvage_value).max(0.0) / life
    };
    round_money(raw.min(depreciable_remaining), "IRT")
}

impl LedgerEngine {
    // =========================================================================
    // 1. COST CENTERS & DEPARTMENTAL P&L (مراکز هزینه و بودجه سازمانی)
    // =========================================================================

    pub fn list_cost_centers(&self) -> CoreResult<Vec<CostCenter>> {
        let conn = self.lock_conn()?;
        let mut stmt = conn.prepare(
            "SELECT id, code, name, manager_name, monthly_budget_irt, color, is_active, notes, created_at
             FROM cost_centers WHERE is_active = 1 ORDER BY code ASC",
        )?;
        let rows = stmt
            .query_map([], |r| {
                Ok(CostCenter {
                    id: r.get(0)?,
                    code: r.get(1)?,
                    name: r.get(2)?,
                    manager_name: r.get(3)?,
                    monthly_budget_irt: r.get(4)?,
                    color: r.get(5)?,
                    is_active: r.get::<_, i32>(6)? != 0,
                    notes: r.get(7)?,
                    created_at: r.get(8)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(rows)
    }

    pub fn create_cost_center(&self, input: CreateCostCenterInput, actor: &ActorContext) -> CoreResult<CostCenter> {
        if input.name.trim().is_empty() {
            return Err(CoreError::Validation("نام مرکز هزینه الزامی است".into()));
        }
        let id = format!("cc_{}", &Uuid::new_v4().simple().to_string()[..10]);
        let code = input
            .code
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| format!("CC-{}", &id[3..7].to_uppercase()));
        let now = Utc::now().to_rfc3339();
        let budget = round_money(input.monthly_budget_irt.max(0.0), "IRT");
        {
            let conn = self.lock_conn()?;
            conn.execute(
                "INSERT INTO cost_centers (id, code, name, manager_name, monthly_budget_irt, color, is_active, notes, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, 1, ?7, ?8)",
                params![id, code.trim(), input.name.trim(), input.manager_name, budget, input.color, input.notes, now],
            )?;
            Self::write_audit_pub(
                &conn,
                actor,
                "cost_center.created",
                "cost_center",
                Some(&id),
                &format!("ایجاد مرکز هزینه «{}» ({})", input.name.trim(), code.trim()),
                None,
            )?;
        }
        let cc = self
            .list_cost_centers()?
            .into_iter()
            .find(|c| c.id == id)
            .ok_or_else(|| CoreError::NotFound(id))?;
        self.emit("cost_center.created", format!("مرکز هزینه «{}» ثبت شد", cc.name), &actor.actor_name, json!(cc));
        Ok(cc)
    }

    pub fn delete_cost_center(&self, id: &str, actor: &ActorContext) -> CoreResult<()> {
        let conn = self.lock_conn()?;
        conn.execute("UPDATE cost_centers SET is_active = 0 WHERE id = ?1", params![id])?;
        Self::write_audit_pub(&conn, actor, "cost_center.deleted", "cost_center", Some(id), "غیرفعال‌سازی مرکز هزینه", None)?;
        drop(conn);
        self.emit("cost_center.deleted", "مرکز هزینه غیرفعال شد", &actor.actor_name, json!({ "id": id }));
        Ok(())
    }

    pub fn get_cost_center_report(&self, jalali_month: Option<&str>) -> CoreResult<Vec<CostCenterReportRow>> {
        let centers = self.list_cost_centers()?;
        if centers.is_empty() {
            return Ok(Vec::new());
        }
        let jm = jalali_month
            .filter(|s| !s.trim().is_empty())
            .map(String::from)
            .unwrap_or_else(current_jalali_month);
        let (start, end) = parse_jalali_month(&jm)
            .map(|(y, m)| jalali_month_bounds(y, m))
            .unwrap_or_else(|| {
                let j = today_jalali();
                jalali_month_bounds(j.year, j.month)
            });

        let conn = self.lock_conn()?;
        let rates = Self::rates_map_pub(&conn)?;

        let mut rev_map: HashMap<String, f64> = HashMap::new();
        let mut exp_map: HashMap<String, f64> = HashMap::new();
        let mut payroll_map: HashMap<String, f64> = HashMap::new();

        // Transactions tagged with cost_center_id
        {
            let mut stmt = conn.prepare(
                "SELECT cost_center_id, kind, amount, currency
                 FROM transactions
                 WHERE cost_center_id IS NOT NULL
                   AND occurred_at >= ?1 AND occurred_at <= ?2
                   AND kind IN ('income', 'expense')
                   AND COALESCE(notes, '') NOT LIKE '%__corp_internal__%'",
            )?;
            let rows = stmt.query_map(params![start, end], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, f64>(2)?,
                    r.get::<_, String>(3)?,
                ))
            })?;
            for r in rows {
                let (cc_id, kind, amt, cur) = r?;
                let irt = Self::to_irt_pub(amt, &cur, &rates);
                if kind == "income" {
                    *rev_map.entry(cc_id).or_default() += irt;
                } else {
                    *exp_map.entry(cc_id).or_default() += irt;
                }
            }
        }

        // Direct GL lines tagged with cost_center_id (petty cash, depreciation, manual journals — excluding tx & payroll)
        {
            let mut stmt = conn.prepare(
                "SELECT l.cost_center_id, g.account_class, COALESCE(SUM(l.debit_irt), 0), COALESCE(SUM(l.credit_irt), 0)
                 FROM journal_lines l
                 JOIN journal_entries j ON j.id = l.entry_id
                 JOIN gl_accounts g ON g.code = l.gl_code
                 WHERE l.cost_center_id IS NOT NULL
                   AND j.entry_date >= ?1 AND j.entry_date <= ?2
                   AND j.source_type NOT IN ('tx', 'payroll', 'closing')
                   AND g.account_class IN ('revenue', 'expense', 'cogs')
                 GROUP BY l.cost_center_id, g.account_class",
            )?;
            let rows = stmt.query_map(params![start, end], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, f64>(2)?,
                    r.get::<_, f64>(3)?,
                ))
            })?;
            for r in rows {
                let (cc_id, cls, dr, cr) = r?;
                if cls == "revenue" {
                    *rev_map.entry(cc_id).or_default() += (cr - dr).max(0.0);
                } else {
                    *exp_map.entry(cc_id).or_default() += (dr - cr).max(0.0);
                }
            }
        }

        // Payroll items per cost center for that Jalali month
        {
            let mut stmt = conn.prepare(
                "SELECT pi.cost_center_id, COALESCE(SUM(pi.gross_salary_irt + pi.employer_insurance_irt), 0)
                 FROM payroll_items pi
                 JOIN payroll_runs pr ON pr.id = pi.run_id
                 WHERE pi.cost_center_id IS NOT NULL AND pr.jalali_month = ?1
                 GROUP BY pi.cost_center_id",
            )?;
            let rows = stmt.query_map(params![jm], |r| Ok((r.get::<_, String>(0)?, r.get::<_, f64>(1)?)))?;
            for r in rows {
                let (cc_id, cost) = r?;
                *payroll_map.entry(cc_id).or_default() += cost;
            }
        }

        let mut out = Vec::with_capacity(centers.len());
        for cc in centers {
            let rev = round_money(rev_map.get(&cc.id).copied().unwrap_or(0.0), "IRT");
            let exp = round_money(exp_map.get(&cc.id).copied().unwrap_or(0.0), "IRT");
            let pay = round_money(payroll_map.get(&cc.id).copied().unwrap_or(0.0), "IRT");
            let total_cost = round_money(exp + pay, "IRT");
            let net = round_money(rev - total_cost, "IRT");
            let util = if cc.monthly_budget_irt > 0.0 {
                ((total_cost / cc.monthly_budget_irt) * 1000.0).round() / 10.0
            } else {
                0.0
            };
            let variance = round_money(cc.monthly_budget_irt - total_cost, "IRT");
            out.push(CostCenterReportRow {
                cost_center_id: cc.id,
                code: cc.code,
                name: cc.name,
                manager_name: cc.manager_name,
                color: cc.color,
                monthly_budget_irt: cc.monthly_budget_irt,
                revenue_irt: rev,
                expenses_irt: exp,
                payroll_cost_irt: pay,
                total_cost_irt: total_cost,
                net_contribution_irt: net,
                budget_utilization_percent: util,
                variance_irt: variance,
            });
        }
        Ok(out)
    }

    // =========================================================================
    // 2. EMPLOYEES & IRANIAN PAYROLL ENGINE (حقوق و دستمزد، بیمه، مالیات)
    // =========================================================================

    pub fn list_employees(&self, include_inactive: bool) -> CoreResult<Vec<Employee>> {
        let conn = self.lock_conn()?;
        let sql = if include_inactive {
            "SELECT e.id, e.employee_code, e.full_name, e.national_id, e.role_title, e.department,
                    e.cost_center_id, cc.name, e.base_salary_irt, e.housing_allowance_irt, e.food_allowance_irt,
                    e.children_count, e.other_allowance_irt, e.insurance_employee_pct, e.insurance_employer_pct,
                    e.tax_exempt_monthly_irt, e.bank_sheba, e.hire_date, e.is_active, e.notes, e.created_at
             FROM employees e LEFT JOIN cost_centers cc ON cc.id = e.cost_center_id
             ORDER BY e.is_active DESC, e.employee_code ASC"
        } else {
            "SELECT e.id, e.employee_code, e.full_name, e.national_id, e.role_title, e.department,
                    e.cost_center_id, cc.name, e.base_salary_irt, e.housing_allowance_irt, e.food_allowance_irt,
                    e.children_count, e.other_allowance_irt, e.insurance_employee_pct, e.insurance_employer_pct,
                    e.tax_exempt_monthly_irt, e.bank_sheba, e.hire_date, e.is_active, e.notes, e.created_at
             FROM employees e LEFT JOIN cost_centers cc ON cc.id = e.cost_center_id
             WHERE e.is_active = 1
             ORDER BY e.employee_code ASC"
        };
        let mut stmt = conn.prepare(sql)?;
        let rows = stmt
            .query_map([], |r| {
                let base: f64 = r.get(8)?;
                let housing: f64 = r.get(9)?;
                let food: f64 = r.get(10)?;
                let children: i32 = r.get(11)?;
                let other: f64 = r.get(12)?;
                let emp_ins_pct: f64 = r.get(13)?;
                let er_ins_pct: f64 = r.get(14)?;
                let tax_exempt: f64 = r.get(15)?;
                let hire_date: String = r.get(17)?;
                let (_, gross, emp_ins, er_ins, tax, net) = compute_employee_payroll_preview(
                    base, housing, food, children, other, 0.0, 0.0, emp_ins_pct, er_ins_pct, tax_exempt,
                );
                Ok(Employee {
                    id: r.get(0)?,
                    employee_code: r.get(1)?,
                    full_name: r.get(2)?,
                    national_id: r.get(3)?,
                    role_title: r.get(4)?,
                    department: r.get(5)?,
                    cost_center_id: r.get(6)?,
                    cost_center_name: r.get(7)?,
                    base_salary_irt: base,
                    housing_allowance_irt: housing,
                    food_allowance_irt: food,
                    children_count: children,
                    other_allowance_irt: other,
                    insurance_employee_pct: emp_ins_pct,
                    insurance_employer_pct: er_ins_pct,
                    tax_exempt_monthly_irt: tax_exempt,
                    bank_sheba: r.get(16)?,
                    jalali_hire_date: iso_to_jalali_str(&hire_date),
                    hire_date,
                    is_active: r.get::<_, i32>(18)? != 0,
                    notes: r.get(19)?,
                    created_at: r.get(20)?,
                    est_gross_irt: gross,
                    est_employee_insurance_irt: emp_ins,
                    est_employer_insurance_irt: er_ins,
                    est_tax_irt: tax,
                    est_net_irt: net,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(rows)
    }

    pub fn create_employee(&self, input: CreateEmployeeInput, actor: &ActorContext) -> CoreResult<Employee> {
        if input.full_name.trim().is_empty() || input.role_title.trim().is_empty() || input.base_salary_irt <= 0.0 {
            return Err(CoreError::Validation("نام، سمت شغلی و حقوق پایه معتبر برای پرسنل الزامی است".into()));
        }
        let id = format!("emp_{}", &Uuid::new_v4().simple().to_string()[..10]);
        let code = input
            .employee_code
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| format!("EMP-{}", &id[4..8].to_uppercase()));
        let hire_date = Self::resolve_date_pub(input.hire_date.as_deref());
        let now = Utc::now().to_rfc3339();

        {
            let conn = self.lock_conn()?;
            conn.execute(
                "INSERT INTO employees (id, employee_code, full_name, national_id, role_title, department, cost_center_id,
                    base_salary_irt, housing_allowance_irt, food_allowance_irt, children_count, other_allowance_irt,
                    insurance_employee_pct, insurance_employer_pct, tax_exempt_monthly_irt, bank_sheba, hire_date, is_active, notes, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, 1, ?18, ?19)",
                params![
                    id,
                    code.trim(),
                    input.full_name.trim(),
                    input.national_id,
                    input.role_title.trim(),
                    input.department.trim(),
                    input.cost_center_id,
                    round_money(input.base_salary_irt, "IRT"),
                    round_money(input.housing_allowance_irt.max(0.0), "IRT"),
                    round_money(input.food_allowance_irt.max(0.0), "IRT"),
                    input.children_count.max(0),
                    round_money(input.other_allowance_irt.max(0.0), "IRT"),
                    input.insurance_employee_pct.clamp(0.0, 30.0),
                    input.insurance_employer_pct.clamp(0.0, 40.0),
                    round_money(input.tax_exempt_monthly_irt.max(0.0), "IRT"),
                    input.bank_sheba,
                    hire_date,
                    input.notes,
                    now
                ],
            )?;
            Self::write_audit_pub(
                &conn,
                actor,
                "employee.created",
                "employee",
                Some(&id),
                &format!("ثبت پرسنل «{}» ({})", input.full_name.trim(), input.role_title.trim()),
                None,
            )?;
        }
        let emp = self
            .list_employees(true)?
            .into_iter()
            .find(|e| e.id == id)
            .ok_or_else(|| CoreError::NotFound(id))?;
        self.emit("employee.created", format!("پرسنل «{}» اضافه شد", emp.full_name), &actor.actor_name, json!(emp));
        Ok(emp)
    }

    pub fn update_employee(&self, id: &str, input: UpdateEmployeeInput, actor: &ActorContext) -> CoreResult<Employee> {
        let existing = self
            .list_employees(true)?
            .into_iter()
            .find(|e| e.id == id)
            .ok_or_else(|| CoreError::NotFound("پرسنل یافت نشد".into()))?;
        let full_name = input.full_name.unwrap_or(existing.full_name);
        let role_title = input.role_title.unwrap_or(existing.role_title);
        let department = input.department.unwrap_or(existing.department);
        let cost_center_id = input.cost_center_id.or(existing.cost_center_id);
        let base_salary = round_money(input.base_salary_irt.unwrap_or(existing.base_salary_irt).max(0.0), "IRT");
        let housing = round_money(input.housing_allowance_irt.unwrap_or(existing.housing_allowance_irt).max(0.0), "IRT");
        let food = round_money(input.food_allowance_irt.unwrap_or(existing.food_allowance_irt).max(0.0), "IRT");
        let children = input.children_count.unwrap_or(existing.children_count).max(0);
        let other = round_money(input.other_allowance_irt.unwrap_or(existing.other_allowance_irt).max(0.0), "IRT");
        let emp_ins = input.insurance_employee_pct.unwrap_or(existing.insurance_employee_pct).clamp(0.0, 30.0);
        let er_ins = input.insurance_employer_pct.unwrap_or(existing.insurance_employer_pct).clamp(0.0, 40.0);
        let tax_ex = round_money(input.tax_exempt_monthly_irt.unwrap_or(existing.tax_exempt_monthly_irt).max(0.0), "IRT");
        let sheba = input.bank_sheba.or(existing.bank_sheba);
        let is_active = input.is_active.unwrap_or(existing.is_active);
        let notes = input.notes.or(existing.notes);

        {
            let conn = self.lock_conn()?;
            conn.execute(
                "UPDATE employees SET full_name=?1, role_title=?2, department=?3, cost_center_id=?4,
                 base_salary_irt=?5, housing_allowance_irt=?6, food_allowance_irt=?7, children_count=?8,
                 other_allowance_irt=?9, insurance_employee_pct=?10, insurance_employer_pct=?11,
                 tax_exempt_monthly_irt=?12, bank_sheba=?13, is_active=?14, notes=?15 WHERE id=?16",
                params![
                    full_name.trim(), role_title.trim(), department.trim(), cost_center_id,
                    base_salary, housing, food, children, other, emp_ins, er_ins, tax_ex, sheba,
                    is_active as i32, notes, id
                ],
            )?;
            Self::write_audit_pub(&conn, actor, "employee.updated", "employee", Some(id), &format!("ویرایش اطلاعات پرسنل «{}»", full_name.trim()), None)?;
        }
        let updated = self
            .list_employees(true)?
            .into_iter()
            .find(|e| e.id == id)
            .ok_or_else(|| CoreError::NotFound(id.into()))?;
        self.emit("employee.updated", format!("اطلاعات پرسنل «{}» بروزرسانی شد", updated.full_name), &actor.actor_name, json!(updated));
        Ok(updated)
    }

    pub fn delete_employee(&self, id: &str, actor: &ActorContext) -> CoreResult<()> {
        let conn = self.lock_conn()?;
        conn.execute("UPDATE employees SET is_active = 0 WHERE id = ?1", params![id])?;
        Self::write_audit_pub(&conn, actor, "employee.deactivated", "employee", Some(id), "غیرفعال‌سازی پرونده پرسنل", None)?;
        drop(conn);
        self.emit("employee.deleted", "پرونده پرسنل بایگانی شد", &actor.actor_name, json!({ "id": id }));
        Ok(())
    }

    pub fn list_payroll_runs(&self) -> CoreResult<Vec<PayrollRun>> {
        let conn = self.lock_conn()?;
        let mut stmt = conn.prepare(
            "SELECT id, jalali_month, run_date, employee_count, total_gross_irt, total_employee_insurance_irt,
                    total_employer_insurance_irt, total_tax_irt, total_deductions_irt, total_net_irt,
                    total_company_cost_irt, status, account_id, journal_entry_id, notes, created_at
             FROM payroll_runs ORDER BY jalali_month DESC, created_at DESC LIMIT 36",
        )?;
        let runs: Vec<PayrollRun> = stmt
            .query_map([], |r| {
                let run_date: String = r.get(2)?;
                Ok(PayrollRun {
                    id: r.get(0)?,
                    jalali_month: r.get(1)?,
                    jalali_run_date: iso_to_jalali_str(&run_date),
                    run_date,
                    employee_count: r.get(3)?,
                    total_gross_irt: r.get(4)?,
                    total_employee_insurance_irt: r.get(5)?,
                    total_employer_insurance_irt: r.get(6)?,
                    total_tax_irt: r.get(7)?,
                    total_deductions_irt: r.get(8)?,
                    total_net_irt: r.get(9)?,
                    total_company_cost_irt: r.get(10)?,
                    status: r.get(11)?,
                    account_id: r.get(12)?,
                    journal_entry_id: r.get(13)?,
                    notes: r.get(14)?,
                    created_at: r.get(15)?,
                    items: Vec::new(),
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;

        let mut item_stmt = conn.prepare(
            "SELECT id, run_id, employee_id, employee_name, employee_code, role_title, department, cost_center_id,
                    base_salary_irt, allowances_irt, overtime_bonus_irt, gross_salary_irt,
                    employee_insurance_irt, employer_insurance_irt, income_tax_irt, other_deductions_irt, net_salary_irt
             FROM payroll_items WHERE run_id = ?1 ORDER BY employee_code ASC",
        )?;

        let mut out = Vec::with_capacity(runs.len());
        for mut run in runs {
            let items = item_stmt
                .query_map(params![run.id], |r| {
                    Ok(PayrollItem {
                        id: r.get(0)?,
                        run_id: r.get(1)?,
                        employee_id: r.get(2)?,
                        employee_name: r.get(3)?,
                        employee_code: r.get(4)?,
                        role_title: r.get(5)?,
                        department: r.get(6)?,
                        cost_center_id: r.get(7)?,
                        base_salary_irt: r.get(8)?,
                        allowances_irt: r.get(9)?,
                        overtime_bonus_irt: r.get(10)?,
                        gross_salary_irt: r.get(11)?,
                        employee_insurance_irt: r.get(12)?,
                        employer_insurance_irt: r.get(13)?,
                        income_tax_irt: r.get(14)?,
                        other_deductions_irt: r.get(15)?,
                        net_salary_irt: r.get(16)?,
                    })
                })?
                .collect::<Result<Vec<_>, _>>()?;
            run.items = items;
            out.push(run);
        }
        Ok(out)
    }

    pub fn run_monthly_payroll(&self, input: RunPayrollInput, actor: &ActorContext) -> CoreResult<PayrollRun> {
        let employees = self.list_employees(false)?;
        if employees.is_empty() {
            return Err(CoreError::Validation("ابتدا حداقل یک پرسنل فعال تعریف کنید".into()));
        }
        let jm = input
            .jalali_month
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(current_jalali_month);
        let run_date = Self::resolve_date_pub(input.run_date.as_deref());
        self.ensure_period_unlocked(&run_date)?;

        if input.pay_immediately && input.account_id.as_deref().unwrap_or("").is_empty() {
            return Err(CoreError::Validation("برای پرداخت فوری حقوق، انتخاب حساب بانکی شرکت الزامی است".into()));
        }

        let adj_map: HashMap<String, (f64, f64)> = input
            .adjustments
            .into_iter()
            .map(|a| (a.employee_id, (a.overtime_bonus_irt.max(0.0), a.other_deductions_irt.max(0.0))))
            .collect();

        let run_id = format!("pay_{}", &Uuid::new_v4().simple().to_string()[..10]);
        let now = Utc::now().to_rfc3339();
        let mut items = Vec::with_capacity(employees.len());
        let mut total_gross = 0.0;
        let mut total_emp_ins = 0.0;
        let mut total_er_ins = 0.0;
        let mut total_tax = 0.0;
        let mut total_ded = 0.0;
        let mut total_net = 0.0;

        // Per-cost-center totals for accurate departmental GL posting
        let mut cc_gross: HashMap<Option<String>, f64> = HashMap::new();
        let mut cc_er_ins: HashMap<Option<String>, f64> = HashMap::new();

        for (idx, emp) in employees.iter().enumerate() {
            let (overtime, ded) = adj_map.get(&emp.id).copied().unwrap_or((0.0, 0.0));
            let (allowances, gross, emp_ins, er_ins, tax, net) = compute_employee_payroll_preview(
                emp.base_salary_irt,
                emp.housing_allowance_irt,
                emp.food_allowance_irt,
                emp.children_count,
                emp.other_allowance_irt,
                overtime,
                ded,
                emp.insurance_employee_pct,
                emp.insurance_employer_pct,
                emp.tax_exempt_monthly_irt,
            );
            total_gross += gross;
            total_emp_ins += emp_ins;
            total_er_ins += er_ins;
            total_tax += tax;
            total_ded += ded;
            total_net += net;
            *cc_gross.entry(emp.cost_center_id.clone()).or_default() += gross;
            *cc_er_ins.entry(emp.cost_center_id.clone()).or_default() += er_ins;

            items.push(PayrollItem {
                id: format!("pit_{}_{}", &run_id[4..10], idx),
                run_id: run_id.clone(),
                employee_id: emp.id.clone(),
                employee_name: emp.full_name.clone(),
                employee_code: emp.employee_code.clone(),
                role_title: emp.role_title.clone(),
                department: emp.department.clone(),
                cost_center_id: emp.cost_center_id.clone(),
                base_salary_irt: emp.base_salary_irt,
                allowances_irt: allowances,
                overtime_bonus_irt: round_money(overtime, "IRT"),
                gross_salary_irt: gross,
                employee_insurance_irt: emp_ins,
                employer_insurance_irt: er_ins,
                income_tax_irt: tax,
                other_deductions_irt: round_money(ded, "IRT"),
                net_salary_irt: net,
            });
        }

        total_gross = round_money(total_gross, "IRT");
        total_emp_ins = round_money(total_emp_ins, "IRT");
        total_er_ins = round_money(total_er_ins, "IRT");
        total_tax = round_money(total_tax, "IRT");
        total_ded = round_money(total_ded, "IRT");
        total_net = round_money(total_net, "IRT");
        let total_company_cost = round_money(total_gross + total_er_ins, "IRT");
        let status = if input.pay_immediately { "paid" } else { "posted" };

        {
            let mut conn = self.lock_conn()?;
            seed_gl_accounts(&conn)?;
            let tx = conn.transaction()?;

            // Build balanced double-entry journal lines for Payroll
            let mut jlines = Vec::new();
            for (cc_id, amt) in &cc_gross {
                let r = round_money(*amt, "IRT");
                if r > 0.0 {
                    jlines.push(CreateJournalLineInput {
                        gl_code: "6300".into(),
                        account_id: None,
                        party_id: None,
                        cost_center_id: cc_id.clone(),
                        description: format!("هزینه حقوق و دستمزد ماه {}", jm),
                        debit_irt: r,
                        credit_irt: 0.0,
                    });
                }
            }
            for (cc_id, amt) in &cc_er_ins {
                let r = round_money(*amt, "IRT");
                if r > 0.0 {
                    jlines.push(CreateJournalLineInput {
                        gl_code: "6310".into(),
                        account_id: None,
                        party_id: None,
                        cost_center_id: cc_id.clone(),
                        description: format!("هزینه بیمه سهم کارفرما ماه {}", jm),
                        debit_irt: r,
                        credit_irt: 0.0,
                    });
                }
            }
            let total_ins = round_money(total_emp_ins + total_er_ins, "IRT");
            if total_ins > 0.0 {
                jlines.push(CreateJournalLineInput {
                    gl_code: "2130".into(),
                    account_id: None,
                    party_id: None,
                    cost_center_id: None,
                    description: format!("بیمه تامین اجتماعی پرداختنی (۳۰٪) ماه {}", jm),
                    debit_irt: 0.0,
                    credit_irt: total_ins,
                });
            }
            if total_tax > 0.0 {
                jlines.push(CreateJournalLineInput {
                    gl_code: "2140".into(),
                    account_id: None,
                    party_id: None,
                    cost_center_id: None,
                    description: format!("مالیات حقوق پرداختنی ماه {}", jm),
                    debit_irt: 0.0,
                    credit_irt: total_tax,
                });
            }
            let residual_net_and_ded = round_money(total_company_cost - total_ins - total_tax, "IRT");
            if input.pay_immediately {
                let acc_id = input.account_id.clone().unwrap_or_default();
                if total_net > 0.0 {
                    jlines.push(CreateJournalLineInput {
                        gl_code: "1010".into(),
                        account_id: Some(acc_id.clone()),
                        party_id: None,
                        cost_center_id: None,
                        description: format!("پرداخت خالص حقوق ماه {}", jm),
                        debit_irt: 0.0,
                        credit_irt: total_net,
                    });
                    // Deduct bank account & log internal bank outflow
                    tx.execute("UPDATE accounts SET balance = balance - ?1 WHERE id = ?2", params![total_net, acc_id])?;
                    let tx_id = format!("tx_{}", &Uuid::new_v4().simple().to_string()[..12]);
                    tx.execute(
                        "INSERT INTO transactions (id, kind, amount, currency, account_id, exchange_rate, category_id, title, notes, tags_json, occurred_at, source, actor_name, created_at)
                         VALUES (?1, 'expense', ?2, 'IRT', ?3, 1.0, 'cat_exp_other', ?4, ?5, '[\"حقوق\"]', ?6, ?7, ?8, ?9)",
                        params![
                            tx_id,
                            total_net,
                            acc_id,
                            format!("پرداخت لیست حقوق ماه {}", jm),
                            format!("__corp_internal__ payroll:{}", run_id),
                            run_date,
                            actor.source,
                            actor.actor_name,
                            now
                        ],
                    )?;
                }
                let rem_ded = round_money(residual_net_and_ded - total_net, "IRT");
                if rem_ded > 0.5 {
                    jlines.push(CreateJournalLineInput {
                        gl_code: "2120".into(),
                        account_id: None,
                        party_id: None,
                        cost_center_id: None,
                        description: format!("کسورات و مساعده حقوق ماه {}", jm),
                        debit_irt: 0.0,
                        credit_irt: rem_ded,
                    });
                }
            } else if residual_net_and_ded > 0.0 {
                jlines.push(CreateJournalLineInput {
                    gl_code: "2120".into(),
                    account_id: None,
                    party_id: None,
                    cost_center_id: None,
                    description: format!("حقوق پرداختنی پرسنل ماه {}", jm),
                    debit_irt: 0.0,
                    credit_irt: residual_net_and_ded,
                });
            }

            let j_id = post_journal_entry_conn(
                &tx,
                &run_date,
                &format!("سند لیست حقوق و دستمزد ماه {} ({} نفر)", jm, items.len()),
                "payroll",
                Some(&run_id),
                &actor.actor_name,
                jlines,
            )?;

            tx.execute(
                "INSERT INTO payroll_runs (id, jalali_month, run_date, employee_count, total_gross_irt, total_employee_insurance_irt,
                    total_employer_insurance_irt, total_tax_irt, total_deductions_irt, total_net_irt, total_company_cost_irt,
                    status, account_id, journal_entry_id, notes, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16)",
                params![
                    run_id, jm, run_date, items.len() as i64, total_gross, total_emp_ins, total_er_ins,
                    total_tax, total_ded, total_net, total_company_cost, status,
                    if input.pay_immediately { input.account_id } else { None },
                    j_id, input.notes, now
                ],
            )?;

            for it in &items {
                tx.execute(
                    "INSERT INTO payroll_items (id, run_id, employee_id, employee_name, employee_code, role_title, department, cost_center_id,
                        base_salary_irt, allowances_irt, overtime_bonus_irt, gross_salary_irt,
                        employee_insurance_irt, employer_insurance_irt, income_tax_irt, other_deductions_irt, net_salary_irt)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17)",
                    params![
                        it.id, it.run_id, it.employee_id, it.employee_name, it.employee_code, it.role_title,
                        it.department, it.cost_center_id, it.base_salary_irt, it.allowances_irt,
                        it.overtime_bonus_irt, it.gross_salary_irt, it.employee_insurance_irt,
                        it.employer_insurance_irt, it.income_tax_irt, it.other_deductions_irt, it.net_salary_irt
                    ],
                )?;
            }

            Self::write_audit_pub(
                &tx,
                actor,
                "payroll.created",
                "payroll",
                Some(&run_id),
                &format!("صدور لیست حقوق ماه {} ({} نفر، خالص {:.0} تومان)", jm, items.len(), total_net),
                None,
            )?;
            tx.commit()?;
        }

        let created = self
            .list_payroll_runs()?
            .into_iter()
            .find(|r| r.id == run_id)
            .ok_or_else(|| CoreError::NotFound(run_id))?;
        self.emit(
            "payroll.created",
            format!("لیست حقوق ماه {} ثبت شد", created.jalali_month),
            &actor.actor_name,
            json!(created),
        );
        Ok(created)
    }

    pub fn pay_payroll_run(&self, run_id: &str, input: PayPayrollInput, actor: &ActorContext) -> CoreResult<PayrollRun> {
        let run = self
            .list_payroll_runs()?
            .into_iter()
            .find(|r| r.id == run_id)
            .ok_or_else(|| CoreError::NotFound("لیست حقوق یافت نشد".into()))?;
        if run.status == "paid" {
            return Err(CoreError::Validation("این لیست حقوق قبلاً پرداخت شده است".into()));
        }
        let acc = self.get_account(&input.account_id)?;
        let occ = Self::resolve_date_pub(input.occurred_at.as_deref());
        self.ensure_period_unlocked(&occ)?;
        let now = Utc::now().to_rfc3339();

        {
            let mut conn = self.lock_conn()?;
            let tx = conn.transaction()?;
            let amt = round_money(run.total_net_irt, "IRT");
            tx.execute("UPDATE accounts SET balance = balance - ?1 WHERE id = ?2", params![amt, acc.id])?;
            let tx_id = format!("tx_{}", &Uuid::new_v4().simple().to_string()[..12]);
            tx.execute(
                "INSERT INTO transactions (id, kind, amount, currency, account_id, exchange_rate, category_id, title, notes, tags_json, occurred_at, source, actor_name, created_at)
                 VALUES (?1, 'expense', ?2, 'IRT', ?3, 1.0, 'cat_exp_other', ?4, ?5, '[\"حقوق\"]', ?6, ?7, ?8, ?9)",
                params![
                    tx_id,
                    amt,
                    acc.id,
                    format!("پرداخت خالص لیست حقوق ماه {}", run.jalali_month),
                    format!("__corp_internal__ payroll_pay:{}", run.id),
                    occ,
                    actor.source,
                    actor.actor_name,
                    now
                ],
            )?;
            let _ = post_journal_entry_conn(
                &tx,
                &occ,
                &format!("پرداخت حقوق ماه {} از حساب {}", run.jalali_month, acc.name),
                "payroll_payment",
                Some(&run.id),
                &actor.actor_name,
                vec![
                    CreateJournalLineInput {
                        gl_code: "2120".into(),
                        account_id: None,
                        party_id: None,
                        cost_center_id: None,
                        description: format!("تسویه حقوق پرداختنی ماه {}", run.jalali_month),
                        debit_irt: amt,
                        credit_irt: 0.0,
                    },
                    CreateJournalLineInput {
                        gl_code: "1010".into(),
                        account_id: Some(acc.id.clone()),
                        party_id: None,
                        cost_center_id: None,
                        description: format!("واریز حقوق پرسنل از {}", acc.name),
                        debit_irt: 0.0,
                        credit_irt: amt,
                    },
                ],
            )?;
            tx.execute(
                "UPDATE payroll_runs SET status = 'paid', account_id = ?1 WHERE id = ?2",
                params![acc.id, run.id],
            )?;
            Self::write_audit_pub(
                &tx,
                actor,
                "payroll.paid",
                "payroll",
                Some(&run.id),
                &format!("پرداخت خالص لیست حقوق ماه {} ({:.0} تومان)", run.jalali_month, amt),
                None,
            )?;
            tx.commit()?;
        }

        let updated = self
            .list_payroll_runs()?
            .into_iter()
            .find(|r| r.id == run_id)
            .ok_or_else(|| CoreError::NotFound(run_id.into()))?;
        self.emit("payroll.paid", format!("حقوق ماه {} پرداخت شد", updated.jalali_month), &actor.actor_name, json!(updated));
        Ok(updated)
    }

    // =========================================================================
    // 3. FIXED ASSETS & AUTOMATED DEPRECIATION (اموال، دارایی ثابت و استهلاک)
    // =========================================================================

    pub fn list_fixed_assets(&self) -> CoreResult<Vec<FixedAsset>> {
        let conn = self.lock_conn()?;
        let mut stmt = conn.prepare(
            "SELECT a.id, a.asset_code, a.name, a.category, a.cost_center_id, cc.name,
                    a.purchase_date, a.purchase_cost_irt, a.salvage_value_irt, a.useful_life_months,
                    a.depreciation_method, a.accumulated_depreciation_irt, a.last_depreciated_month,
                    a.status, a.notes, a.created_at
             FROM fixed_assets a LEFT JOIN cost_centers cc ON cc.id = a.cost_center_id
             ORDER BY a.status ASC, a.asset_code ASC",
        )?;
        let rows = stmt
            .query_map([], |r| {
                let pdate: String = r.get(6)?;
                let cost: f64 = r.get(7)?;
                let salvage: f64 = r.get(8)?;
                let life: i32 = r.get(9)?;
                let method: String = r.get(10)?;
                let accum: f64 = r.get(11)?;
                let monthly = compute_monthly_asset_depreciation(cost, salvage, life, accum, &method);
                let book = round_money((cost - accum).max(0.0), "IRT");
                Ok(FixedAsset {
                    id: r.get(0)?,
                    asset_code: r.get(1)?,
                    name: r.get(2)?,
                    category: r.get(3)?,
                    cost_center_id: r.get(4)?,
                    cost_center_name: r.get(5)?,
                    jalali_purchase_date: iso_to_jalali_str(&pdate),
                    purchase_date: pdate,
                    purchase_cost_irt: cost,
                    salvage_value_irt: salvage,
                    useful_life_months: life,
                    depreciation_method: method,
                    monthly_depreciation_irt: monthly,
                    accumulated_depreciation_irt: accum,
                    book_value_irt: book,
                    last_depreciated_month: r.get(12)?,
                    status: r.get(13)?,
                    notes: r.get(14)?,
                    created_at: r.get(15)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(rows)
    }

    pub fn create_fixed_asset(&self, input: CreateFixedAssetInput, actor: &ActorContext) -> CoreResult<FixedAsset> {
        if input.name.trim().is_empty() || input.purchase_cost_irt <= 0.0 || input.useful_life_months <= 0 {
            return Err(CoreError::Validation("نام دارایی، بهای تمام‌شده و عمر مفید معتبر الزامی است".into()));
        }
        let pdate = Self::resolve_date_pub(input.purchase_date.as_deref());
        self.ensure_period_unlocked(&pdate)?;
        let id = format!("ast_{}", &Uuid::new_v4().simple().to_string()[..10]);
        let code = input
            .asset_code
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| format!("FA-{}", &id[4..8].to_uppercase()));
        let cost = round_money(input.purchase_cost_irt, "IRT");
        let salvage = round_money(input.salvage_value_irt.clamp(0.0, cost), "IRT");
        let method = if input.depreciation_method == "declining_balance" {
            "declining_balance".to_string()
        } else {
            "straight_line".to_string()
        };
        let now = Utc::now().to_rfc3339();

        {
            let mut conn = self.lock_conn()?;
            seed_gl_accounts(&conn)?;
            let tx = conn.transaction()?;
            tx.execute(
                "INSERT INTO fixed_assets (id, asset_code, name, category, cost_center_id, purchase_date,
                    purchase_cost_irt, salvage_value_irt, useful_life_months, depreciation_method,
                    accumulated_depreciation_irt, status, notes, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, 0, 'active', ?11, ?12)",
                params![
                    id, code.trim(), input.name.trim(), input.category.trim(), input.cost_center_id,
                    pdate, cost, salvage, input.useful_life_months, method, input.notes, now
                ],
            )?;

            let cr_gl = if let Some(ref acc_id) = input.account_id.as_ref().filter(|s| !s.trim().is_empty()) {
                tx.execute("UPDATE accounts SET balance = balance - ?1 WHERE id = ?2", params![cost, acc_id])?;
                let tx_id = format!("tx_{}", &Uuid::new_v4().simple().to_string()[..12]);
                tx.execute(
                    "INSERT INTO transactions (id, kind, amount, currency, account_id, exchange_rate, category_id, cost_center_id, title, notes, tags_json, occurred_at, source, actor_name, created_at)
                     VALUES (?1, 'expense', ?2, 'IRT', ?3, 1.0, 'cat_exp_other', ?4, ?5, ?6, '[\"اموال\"]', ?7, ?8, ?9, ?10)",
                    params![
                        tx_id, cost, acc_id, input.cost_center_id,
                        format!("خرید دارایی ثابت: {}", input.name.trim()),
                        format!("__fixed_asset__ __corp_internal__ asset:{}", id),
                        pdate, actor.source, actor.actor_name, now
                    ],
                )?;
                "1010"
            } else {
                "3100"
            };

            let _ = post_journal_entry_conn(
                &tx,
                &pdate,
                &format!("ثبت دارایی ثابت «{}» ({})", input.name.trim(), code.trim()),
                "fixed_asset",
                Some(&id),
                &actor.actor_name,
                vec![
                    CreateJournalLineInput {
                        gl_code: "1510".into(),
                        account_id: None,
                        party_id: None,
                        cost_center_id: input.cost_center_id.clone(),
                        description: format!("دارایی ثابت {}", input.name.trim()),
                        debit_irt: cost,
                        credit_irt: 0.0,
                    },
                    CreateJournalLineInput {
                        gl_code: cr_gl.into(),
                        account_id: input.account_id.clone(),
                        party_id: None,
                        cost_center_id: None,
                        description: if cr_gl == "1010" { "پرداخت بابت خرید اموال".into() } else { "ثبت اول دوره اموال در سرمایه".into() },
                        debit_irt: 0.0,
                        credit_irt: cost,
                    },
                ],
            )?;

            Self::write_audit_pub(
                &tx,
                actor,
                "asset.created",
                "fixed_asset",
                Some(&id),
                &format!("ثبت دارایی ثابت «{}» به ارزش {:.0} تومان", input.name.trim(), cost),
                None,
            )?;
            tx.commit()?;
        }

        let created = self
            .list_fixed_assets()?
            .into_iter()
            .find(|a| a.id == id)
            .ok_or_else(|| CoreError::NotFound(id))?;
        self.emit("asset.created", format!("دارایی «{}» ثبت شد", created.name), &actor.actor_name, json!(created));
        Ok(created)
    }

    pub fn run_monthly_depreciation(&self, jalali_month: Option<&str>, actor: &ActorContext) -> CoreResult<DepreciationRunResult> {
        let jm = jalali_month
            .filter(|s| !s.trim().is_empty())
            .map(String::from)
            .unwrap_or_else(current_jalali_month);
        let run_date = today_iso();
        self.ensure_period_unlocked(&run_date)?;

        let assets = self.list_fixed_assets()?;
        let eligible: Vec<FixedAsset> = assets
            .into_iter()
            .filter(|a| {
                a.status == "active"
                    && a.last_depreciated_month.as_deref() != Some(jm.as_str())
                    && a.monthly_depreciation_irt > 0.5
            })
            .collect();

        if eligible.is_empty() {
            return Ok(DepreciationRunResult {
                jalali_month: jm,
                assets_processed: 0,
                total_depreciation_irt: 0.0,
                journal_entry_id: None,
            });
        }

        let mut total_depr = 0.0;
        let mut cc_totals: HashMap<Option<String>, f64> = HashMap::new();
        for a in &eligible {
            total_depr += a.monthly_depreciation_irt;
            *cc_totals.entry(a.cost_center_id.clone()).or_default() += a.monthly_depreciation_irt;
        }
        total_depr = round_money(total_depr, "IRT");

        let j_id = {
            let mut conn = self.lock_conn()?;
            seed_gl_accounts(&conn)?;
            let tx = conn.transaction()?;

            let mut jlines = Vec::new();
            for (cc_id, amt) in &cc_totals {
                let r = round_money(*amt, "IRT");
                if r > 0.0 {
                    jlines.push(CreateJournalLineInput {
                        gl_code: "6400".into(),
                        account_id: None,
                        party_id: None,
                        cost_center_id: cc_id.clone(),
                        description: format!("هزینه استهلاک دارایی‌های ثابت ماه {}", jm),
                        debit_irt: r,
                        credit_irt: 0.0,
                    });
                }
            }
            jlines.push(CreateJournalLineInput {
                gl_code: "1590".into(),
                account_id: None,
                party_id: None,
                cost_center_id: None,
                description: format!("استهلاک انباشته دارایی‌های ثابت ماه {}", jm),
                debit_irt: 0.0,
                credit_irt: total_depr,
            });

            let jid = post_journal_entry_conn(
                &tx,
                &run_date,
                &format!("سند استهلاک ماهانه دارایی‌های ثابت ({}) — {} قلم", jm, eligible.len()),
                "depreciation",
                Some(&jm),
                &actor.actor_name,
                jlines,
            )?;

            for a in &eligible {
                let new_accum = round_money(a.accumulated_depreciation_irt + a.monthly_depreciation_irt, "IRT");
                let new_status = if a.purchase_cost_irt - a.salvage_value_irt - new_accum <= 1.0 {
                    "fully_depreciated"
                } else {
                    "active"
                };
                tx.execute(
                    "UPDATE fixed_assets SET accumulated_depreciation_irt = ?1, last_depreciated_month = ?2, status = ?3 WHERE id = ?4",
                    params![new_accum, jm, new_status, a.id],
                )?;
            }

            Self::write_audit_pub(
                &tx,
                actor,
                "asset.depreciated",
                "fixed_asset",
                None,
                &format!("ثبت استهلاک ماه {} برای {} دارایی ({:.0} تومان)", jm, eligible.len(), total_depr),
                None,
            )?;
            tx.commit()?;
            jid
        };

        let res = DepreciationRunResult {
            jalali_month: jm.clone(),
            assets_processed: eligible.len(),
            total_depreciation_irt: total_depr,
            journal_entry_id: Some(j_id),
        };
        self.emit(
            "asset.depreciated",
            format!("استهلاک ماه {} ثبت شد ({:.0} تومان)", jm, total_depr),
            &actor.actor_name,
            json!(res),
        );
        Ok(res)
    }

    pub fn dispose_fixed_asset(&self, id: &str, actor: &ActorContext) -> CoreResult<()> {
        let conn = self.lock_conn()?;
        conn.execute("UPDATE fixed_assets SET status = 'disposed' WHERE id = ?1", params![id])?;
        Self::write_audit_pub(&conn, actor, "asset.disposed", "fixed_asset", Some(id), "اسقاط / خروج دارایی ثابت", None)?;
        drop(conn);
        self.emit("asset.updated", "دارایی ثابت از رده خارج شد", &actor.actor_name, json!({ "id": id }));
        Ok(())
    }

    // =========================================================================
    // 4. PETTY CASH IMPREST FUNDS & VOUCHER APPROVAL (تنخواه‌گردان و تاییدیه)
    // =========================================================================

    pub fn list_petty_cash_funds(&self) -> CoreResult<Vec<PettyCashFund>> {
        let conn = self.lock_conn()?;
        let mut stmt = conn.prepare(
            "SELECT f.id, f.name, f.custodian_name, f.cost_center_id, cc.name, f.imprest_limit_irt,
                    f.current_balance_irt, f.is_active, f.notes, f.created_at,
                    (SELECT COUNT(*) FROM petty_cash_vouchers v WHERE v.fund_id = f.id AND v.status = 'pending'),
                    (SELECT COALESCE(SUM(v.amount_irt), 0) FROM petty_cash_vouchers v WHERE v.fund_id = f.id AND v.status = 'pending')
             FROM petty_cash_funds f LEFT JOIN cost_centers cc ON cc.id = f.cost_center_id
             WHERE f.is_active = 1 ORDER BY f.created_at ASC",
        )?;
        let rows = stmt
            .query_map([], |r| {
                Ok(PettyCashFund {
                    id: r.get(0)?,
                    name: r.get(1)?,
                    custodian_name: r.get(2)?,
                    cost_center_id: r.get(3)?,
                    cost_center_name: r.get(4)?,
                    imprest_limit_irt: r.get(5)?,
                    current_balance_irt: r.get(6)?,
                    is_active: r.get::<_, i32>(7)? != 0,
                    notes: r.get(8)?,
                    created_at: r.get(9)?,
                    pending_vouchers_count: r.get(10)?,
                    pending_vouchers_irt: r.get(11)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(rows)
    }

    pub fn create_petty_cash_fund(&self, input: CreatePettyCashFundInput, actor: &ActorContext) -> CoreResult<PettyCashFund> {
        if input.name.trim().is_empty() || input.custodian_name.trim().is_empty() {
            return Err(CoreError::Validation("عنوان تنخواه و نام تنخواه‌دار الزامی است".into()));
        }
        let id = format!("pcf_{}", &Uuid::new_v4().simple().to_string()[..10]);
        let limit = round_money(input.imprest_limit_irt.max(0.0), "IRT");
        let init_bal = round_money(input.initial_balance_irt.max(0.0), "IRT");
        let today = today_iso();
        let now = Utc::now().to_rfc3339();

        {
            let mut conn = self.lock_conn()?;
            seed_gl_accounts(&conn)?;
            let tx = conn.transaction()?;
            tx.execute(
                "INSERT INTO petty_cash_funds (id, name, custodian_name, cost_center_id, imprest_limit_irt, current_balance_irt, is_active, notes, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, 1, ?7, ?8)",
                params![id, input.name.trim(), input.custodian_name.trim(), input.cost_center_id, limit, init_bal, input.notes, now],
            )?;
            if init_bal > 0.0 {
                let cr_gl = if let Some(ref src_acc) = input.source_account_id.as_ref().filter(|s| !s.trim().is_empty()) {
                    tx.execute("UPDATE accounts SET balance = balance - ?1 WHERE id = ?2", params![init_bal, src_acc])?;
                    "1010"
                } else {
                    "3100"
                };
                let _ = post_journal_entry_conn(
                    &tx,
                    &today,
                    &format!("افتتاح و شارژ تنخواه‌گردان «{}» ({})", input.name.trim(), input.custodian_name.trim()),
                    "petty_cash_replenish",
                    Some(&id),
                    &actor.actor_name,
                    vec![
                        CreateJournalLineInput {
                            gl_code: "1020".into(),
                            account_id: None,
                            party_id: None,
                            cost_center_id: input.cost_center_id.clone(),
                            description: format!("شارژ تنخواه {}", input.name.trim()),
                            debit_irt: init_bal,
                            credit_irt: 0.0,
                        },
                        CreateJournalLineInput {
                            gl_code: cr_gl.into(),
                            account_id: input.source_account_id.clone(),
                            party_id: None,
                            cost_center_id: None,
                            description: "تأمین تنخواه‌گردان".into(),
                            debit_irt: 0.0,
                            credit_irt: init_bal,
                        },
                    ],
                )?;
            }
            Self::write_audit_pub(
                &tx,
                actor,
                "petty_cash.fund_created",
                "petty_cash",
                Some(&id),
                &format!("تعریف تنخواه «{}» (تنخواه‌دار: {})", input.name.trim(), input.custodian_name.trim()),
                None,
            )?;
            tx.commit()?;
        }

        let fund = self
            .list_petty_cash_funds()?
            .into_iter()
            .find(|f| f.id == id)
            .ok_or_else(|| CoreError::NotFound(id))?;
        self.emit("petty_cash.updated", format!("تنخواه «{}» تعریف شد", fund.name), &actor.actor_name, json!(fund));
        Ok(fund)
    }

    pub fn replenish_petty_cash(
        &self,
        fund_id: &str,
        input: ReplenishPettyCashInput,
        actor: &ActorContext,
    ) -> CoreResult<PettyCashFund> {
        let amt = round_money(input.amount_irt, "IRT");
        if amt <= 0.0 {
            return Err(CoreError::Validation("مبلغ شارژ تنخواه باید مثبت باشد".into()));
        }
        let occ = Self::resolve_date_pub(input.occurred_at.as_deref());
        self.ensure_period_unlocked(&occ)?;
        let acc = self.get_account(&input.source_account_id)?;
        let fund = self
            .list_petty_cash_funds()?
            .into_iter()
            .find(|f| f.id == fund_id)
            .ok_or_else(|| CoreError::NotFound("تنخواه یافت نشد".into()))?;

        {
            let mut conn = self.lock_conn()?;
            let tx = conn.transaction()?;
            tx.execute("UPDATE accounts SET balance = balance - ?1 WHERE id = ?2", params![amt, acc.id])?;
            tx.execute("UPDATE petty_cash_funds SET current_balance_irt = current_balance_irt + ?1 WHERE id = ?2", params![amt, fund.id])?;
            let _ = post_journal_entry_conn(
                &tx,
                &occ,
                &format!("شارژ مجدد تنخواه «{}» از {}", fund.name, acc.name),
                "petty_cash_replenish",
                Some(&fund.id),
                &actor.actor_name,
                vec![
                    CreateJournalLineInput {
                        gl_code: "1020".into(),
                        account_id: None,
                        party_id: None,
                        cost_center_id: fund.cost_center_id.clone(),
                        description: format!("شارژ تنخواه {}", fund.name),
                        debit_irt: amt,
                        credit_irt: 0.0,
                    },
                    CreateJournalLineInput {
                        gl_code: "1010".into(),
                        account_id: Some(acc.id.clone()),
                        party_id: None,
                        cost_center_id: None,
                        description: format!("برداشت از {} بابت تنخواه", acc.name),
                        debit_irt: 0.0,
                        credit_irt: amt,
                    },
                ],
            )?;
            Self::write_audit_pub(
                &tx,
                actor,
                "petty_cash.replenished",
                "petty_cash",
                Some(&fund.id),
                &format!("شارژ تنخواه «{}» به مبلغ {:.0} تومان", fund.name, amt),
                None,
            )?;
            tx.commit()?;
        }

        let updated = self
            .list_petty_cash_funds()?
            .into_iter()
            .find(|f| f.id == fund_id)
            .ok_or_else(|| CoreError::NotFound(fund_id.into()))?;
        self.emit("petty_cash.updated", format!("تنخواه «{}» شارژ شد", updated.name), &actor.actor_name, json!(updated));
        Ok(updated)
    }

    pub fn list_petty_cash_vouchers(&self, fund_id: Option<&str>) -> CoreResult<Vec<PettyCashVoucher>> {
        let conn = self.lock_conn()?;
        let sql = if fund_id.is_some() {
            "SELECT v.id, v.fund_id, f.name, v.voucher_number, v.title, v.amount_irt, v.gl_code,
                    v.cost_center_id, cc.name, v.voucher_date, v.status, v.receipt_ref, v.notes,
                    v.journal_entry_id, v.reviewed_by, v.reviewed_at, v.created_at
             FROM petty_cash_vouchers v
             JOIN petty_cash_funds f ON f.id = v.fund_id
             LEFT JOIN cost_centers cc ON cc.id = v.cost_center_id
             WHERE v.fund_id = ?1 ORDER BY v.voucher_date DESC, v.created_at DESC LIMIT 200"
        } else {
            "SELECT v.id, v.fund_id, f.name, v.voucher_number, v.title, v.amount_irt, v.gl_code,
                    v.cost_center_id, cc.name, v.voucher_date, v.status, v.receipt_ref, v.notes,
                    v.journal_entry_id, v.reviewed_by, v.reviewed_at, v.created_at
             FROM petty_cash_vouchers v
             JOIN petty_cash_funds f ON f.id = v.fund_id
             LEFT JOIN cost_centers cc ON cc.id = v.cost_center_id
             ORDER BY v.voucher_date DESC, v.created_at DESC LIMIT 200"
        };
        let mut stmt = conn.prepare(sql)?;
        let map_row = |r: &rusqlite::Row<'_>| -> rusqlite::Result<PettyCashVoucher> {
            let vdate: String = r.get(9)?;
            Ok(PettyCashVoucher {
                id: r.get(0)?,
                fund_id: r.get(1)?,
                fund_name: r.get(2)?,
                voucher_number: r.get(3)?,
                title: r.get(4)?,
                amount_irt: r.get(5)?,
                gl_code: r.get(6)?,
                cost_center_id: r.get(7)?,
                cost_center_name: r.get(8)?,
                jalali_date: iso_to_jalali_str(&vdate),
                voucher_date: vdate,
                status: r.get(10)?,
                receipt_ref: r.get(11)?,
                notes: r.get(12)?,
                journal_entry_id: r.get(13)?,
                reviewed_by: r.get(14)?,
                reviewed_at: r.get(15)?,
                created_at: r.get(16)?,
            })
        };
        let rows = if let Some(fid) = fund_id {
            stmt.query_map(params![fid], map_row)?.collect::<Result<Vec<_>, _>>()?
        } else {
            stmt.query_map([], map_row)?.collect::<Result<Vec<_>, _>>()?
        };
        Ok(rows)
    }

    pub fn create_petty_cash_voucher(
        &self,
        input: CreatePettyCashVoucherInput,
        actor: &ActorContext,
    ) -> CoreResult<PettyCashVoucher> {
        if input.title.trim().is_empty() || input.amount_irt <= 0.0 {
            return Err(CoreError::Validation("عنوان و مبلغ معتبر برای سند تنخواه الزامی است".into()));
        }
        let vdate = Self::resolve_date_pub(input.voucher_date.as_deref());
        self.ensure_period_unlocked(&vdate)?;
        let fund = self
            .list_petty_cash_funds()?
            .into_iter()
            .find(|f| f.id == input.fund_id)
            .ok_or_else(|| CoreError::NotFound("تنخواه انتخاب‌شده یافت نشد".into()))?;

        let id = format!("pcv_{}", &Uuid::new_v4().simple().to_string()[..10]);
        let amt = round_money(input.amount_irt, "IRT");
        let gl_code = if input.gl_code.trim().is_empty() { "6100".to_string() } else { input.gl_code.trim().to_string() };
        let cc_id = input.cost_center_id.or(fund.cost_center_id);
        let now = Utc::now().to_rfc3339();

        {
            let conn = self.lock_conn()?;
            let count: i64 = conn.query_row("SELECT COUNT(*) FROM petty_cash_vouchers", [], |r| r.get(0))?;
            let vnum = format!("PCV-{:04}", count + 1);
            conn.execute(
                "INSERT INTO petty_cash_vouchers (id, fund_id, voucher_number, title, amount_irt, gl_code, cost_center_id, voucher_date, status, receipt_ref, notes, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, 'pending', ?9, ?10, ?11)",
                params![id, fund.id, vnum, input.title.trim(), amt, gl_code, cc_id, vdate, input.receipt_ref, input.notes, now],
            )?;
            Self::write_audit_pub(
                &conn,
                actor,
                "petty_cash.voucher_created",
                "petty_cash_voucher",
                Some(&id),
                &format!("ثبت سند تنخواه {} — {} ({:.0} تومان)", vnum, input.title.trim(), amt),
                None,
            )?;
        }

        if input.auto_approve {
            return self.review_petty_cash_voucher(&id, true, actor);
        }

        let created = self
            .list_petty_cash_vouchers(None)?
            .into_iter()
            .find(|v| v.id == id)
            .ok_or_else(|| CoreError::NotFound(id))?;
        self.emit("petty_cash.updated", format!("سند تنخواه «{}» ثبت شد", created.title), &actor.actor_name, json!(created));
        Ok(created)
    }

    pub fn review_petty_cash_voucher(
        &self,
        voucher_id: &str,
        approve: bool,
        actor: &ActorContext,
    ) -> CoreResult<PettyCashVoucher> {
        let v = self
            .list_petty_cash_vouchers(None)?
            .into_iter()
            .find(|x| x.id == voucher_id)
            .ok_or_else(|| CoreError::NotFound("سند تنخواه یافت نشد".into()))?;
        if v.status != "pending" {
            return Err(CoreError::Validation("این سند تنخواه قبلاً بررسی شده است".into()));
        }
        self.ensure_period_unlocked(&v.voucher_date)?;
        let now = Utc::now().to_rfc3339();

        {
            let mut conn = self.lock_conn()?;
            seed_gl_accounts(&conn)?;
            let tx = conn.transaction()?;
            if approve {
                let cur_bal: f64 = tx.query_row(
                    "SELECT current_balance_irt FROM petty_cash_funds WHERE id = ?1",
                    params![v.fund_id],
                    |r| r.get(0),
                )?;
                if cur_bal + 0.5 < v.amount_irt {
                    return Err(CoreError::Validation(format!(
                        "موجودی تنخواه «{}» ({:.0} تومان) برای تایید این هزینه ({:.0} تومان) کافی نیست؛ ابتدا تنخواه را شارژ کنید",
                        v.fund_name, cur_bal, v.amount_irt
                    )));
                }
                tx.execute(
                    "UPDATE petty_cash_funds SET current_balance_irt = current_balance_irt - ?1 WHERE id = ?2",
                    params![v.amount_irt, v.fund_id],
                )?;
                let jid = post_journal_entry_conn(
                    &tx,
                    &v.voucher_date,
                    &format!("تایید هزینه تنخواه {} — {}", v.voucher_number, v.title),
                    "petty_cash",
                    Some(&v.id),
                    &actor.actor_name,
                    vec![
                        CreateJournalLineInput {
                            gl_code: v.gl_code.clone(),
                            account_id: None,
                            party_id: None,
                            cost_center_id: v.cost_center_id.clone(),
                            description: v.title.clone(),
                            debit_irt: v.amount_irt,
                            credit_irt: 0.0,
                        },
                        CreateJournalLineInput {
                            gl_code: "1020".into(),
                            account_id: None,
                            party_id: None,
                            cost_center_id: v.cost_center_id.clone(),
                            description: format!("برداشت از تنخواه {}", v.fund_name),
                            debit_irt: 0.0,
                            credit_irt: v.amount_irt,
                        },
                    ],
                )?;
                tx.execute(
                    "UPDATE petty_cash_vouchers SET status = 'approved', journal_entry_id = ?1, reviewed_by = ?2, reviewed_at = ?3 WHERE id = ?4",
                    params![jid, actor.actor_name, now, v.id],
                )?;
                Self::write_audit_pub(
                    &tx,
                    actor,
                    "petty_cash.approved",
                    "petty_cash_voucher",
                    Some(&v.id),
                    &format!("تایید و ثبت سند هزینه تنخواه {} ({:.0} تومان)", v.voucher_number, v.amount_irt),
                    None,
                )?;
            } else {
                tx.execute(
                    "UPDATE petty_cash_vouchers SET status = 'rejected', reviewed_by = ?1, reviewed_at = ?2 WHERE id = ?3",
                    params![actor.actor_name, now, v.id],
                )?;
                Self::write_audit_pub(
                    &tx,
                    actor,
                    "petty_cash.rejected",
                    "petty_cash_voucher",
                    Some(&v.id),
                    &format!("رد سند هزینه تنخواه {}", v.voucher_number),
                    None,
                )?;
            }
            tx.commit()?;
        }

        let updated = self
            .list_petty_cash_vouchers(None)?
            .into_iter()
            .find(|x| x.id == voucher_id)
            .ok_or_else(|| CoreError::NotFound(voucher_id.into()))?;
        self.emit(
            "petty_cash.approved",
            format!("سند تنخواه {} {}", updated.voucher_number, if approve { "تایید شد" } else { "رد شد" }),
            &actor.actor_name,
            json!(updated),
        );
        Ok(updated)
    }

    // =========================================================================
    // 5. SHAREHOLDERS / CAP TABLE (سهامداران و سرمایه ثبت‌شده)
    // =========================================================================

    pub fn list_shareholders(&self) -> CoreResult<Vec<Shareholder>> {
        let conn = self.lock_conn()?;
        let mut stmt = conn.prepare(
            "SELECT id, full_name, national_id, share_percent, contributed_capital_irt, role_title, phone, notes, created_at
             FROM shareholders ORDER BY share_percent DESC, full_name ASC",
        )?;
        let rows = stmt
            .query_map([], |r| {
                Ok(Shareholder {
                    id: r.get(0)?,
                    full_name: r.get(1)?,
                    national_id: r.get(2)?,
                    share_percent: r.get(3)?,
                    contributed_capital_irt: r.get(4)?,
                    role_title: r.get(5)?,
                    phone: r.get(6)?,
                    notes: r.get(7)?,
                    created_at: r.get(8)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(rows)
    }

    pub fn create_shareholder(&self, input: CreateShareholderInput, actor: &ActorContext) -> CoreResult<Shareholder> {
        if input.full_name.trim().is_empty() || input.share_percent <= 0.0 || input.share_percent > 100.0 {
            return Err(CoreError::Validation("نام سهامدار و درصد سهام معتبر (۱ تا ۱۰۰) الزامی است".into()));
        }
        let id = format!("shh_{}", &Uuid::new_v4().simple().to_string()[..10]);
        let cap = round_money(input.contributed_capital_irt.max(0.0), "IRT");
        let now = Utc::now().to_rfc3339();
        {
            let conn = self.lock_conn()?;
            conn.execute(
                "INSERT INTO shareholders (id, full_name, national_id, share_percent, contributed_capital_irt, role_title, phone, notes, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                params![id, input.full_name.trim(), input.national_id, input.share_percent, cap, input.role_title.trim(), input.phone, input.notes, now],
            )?;
            Self::write_audit_pub(
                &conn,
                actor,
                "shareholder.created",
                "shareholder",
                Some(&id),
                &format!("ثبت سهامدار «{}» ({:.1}٪)", input.full_name.trim(), input.share_percent),
                None,
            )?;
        }
        let sh = self
            .list_shareholders()?
            .into_iter()
            .find(|s| s.id == id)
            .ok_or_else(|| CoreError::NotFound(id))?;
        self.emit("shareholder.created", format!("سهامدار «{}» ثبت شد", sh.full_name), &actor.actor_name, json!(sh));
        Ok(sh)
    }

    pub fn delete_shareholder(&self, id: &str, actor: &ActorContext) -> CoreResult<()> {
        let conn = self.lock_conn()?;
        conn.execute("DELETE FROM shareholders WHERE id = ?1", params![id])?;
        Self::write_audit_pub(&conn, actor, "shareholder.deleted", "shareholder", Some(id), "حذف سهامدار", None)?;
        drop(conn);
        self.emit("shareholder.deleted", "سهامدار حذف شد", &actor.actor_name, json!({ "id": id }));
        Ok(())
    }

    // =========================================================================
    // 6. QUARTERLY TAX / VAT REPORT (ماده ۱۶۹ / معاملات فصلی و مالیات)
    // =========================================================================

    pub fn get_quarterly_tax_report(
        &self,
        from_date: Option<&str>,
        to_date: Option<&str>,
    ) -> CoreResult<QuarterlyTaxReport> {
        let j = today_jalali();
        let q_start_month = ((j.month - 1) / 3) * 3 + 1;
        let q_end_month = (q_start_month + 2).min(12);
        let (def_start, _) = jalali_month_bounds(j.year, q_start_month);
        let (_, def_end) = jalali_month_bounds(j.year, q_end_month);

        let start = from_date
            .filter(|s| !s.trim().is_empty())
            .map(|d| Self::resolve_date_pub(Some(d)))
            .unwrap_or(def_start);
        let end = to_date
            .filter(|s| !s.trim().is_empty())
            .map(|d| Self::resolve_date_pub(Some(d)))
            .unwrap_or(def_end);

        let conn = self.lock_conn()?;

        let query_side = |is_sales: bool| -> CoreResult<(Vec<QuarterlyTaxPartyRow>, f64, f64)> {
            let kinds = if is_sales {
                "('sale', 'sale_return')"
            } else {
                "('purchase', 'purchase_return')"
            };
            let pos_kind = if is_sales { "sale" } else { "purchase" };
            let sql = format!(
                "SELECT bi.party_name, p.national_id, p.economic_code, COUNT(*),
                        COALESCE(SUM(CASE WHEN bi.kind = '{}' THEN (bi.subtotal - bi.discount) ELSE -(bi.subtotal - bi.discount) END), 0),
                        COALESCE(SUM(CASE WHEN bi.kind = '{}' THEN bi.vat_amount ELSE -bi.vat_amount END), 0),
                        COALESCE(SUM(CASE WHEN bi.kind = '{}' THEN bi.total ELSE -bi.total END), 0)
                 FROM business_invoices bi
                 LEFT JOIN parties p ON p.id = bi.party_id
                 WHERE bi.kind IN {} AND bi.issue_date >= ?1 AND bi.issue_date <= ?2
                 GROUP BY bi.party_name, p.national_id, p.economic_code
                 ORDER BY 7 DESC",
                pos_kind, pos_kind, pos_kind, kinds
            );
            let mut stmt = conn.prepare(&sql)?;
            let rows: Vec<QuarterlyTaxPartyRow> = stmt
                .query_map(params![start, end], |r| {
                    Ok(QuarterlyTaxPartyRow {
                        party_name: r.get(0)?,
                        national_id: r.get(1)?,
                        economic_code: r.get(2)?,
                        invoice_count: r.get(3)?,
                        taxable_amount_irt: round_money(r.get::<_, f64>(4)?, "IRT"),
                        vat_amount_irt: round_money(r.get::<_, f64>(5)?, "IRT"),
                        total_amount_irt: round_money(r.get::<_, f64>(6)?, "IRT"),
                    })
                })?
                .collect::<Result<Vec<_>, _>>()?;
            let sum_taxable = round_money(rows.iter().map(|r| r.taxable_amount_irt).sum(), "IRT");
            let sum_vat = round_money(rows.iter().map(|r| r.vat_amount_irt).sum(), "IRT");
            Ok((rows, sum_taxable, sum_vat))
        };

        let (sales_by_party, total_sales_taxable, total_sales_vat) = query_side(true)?;
        let (purchases_by_party, total_purchases_taxable, total_purchases_vat) = query_side(false)?;

        let (payroll_tax, social_sec): (f64, f64) = conn.query_row(
            "SELECT COALESCE(SUM(total_tax_irt), 0), COALESCE(SUM(total_employee_insurance_irt + total_employer_insurance_irt), 0)
             FROM payroll_runs WHERE run_date >= ?1 AND run_date <= ?2",
            params![start, end],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;

        Ok(QuarterlyTaxReport {
            from_jalali: iso_to_jalali_str(&start),
            to_jalali: iso_to_jalali_str(&end),
            from_date: start,
            to_date: end,
            total_sales_taxable_irt: total_sales_taxable,
            total_sales_vat_irt: total_sales_vat,
            total_purchases_taxable_irt: total_purchases_taxable,
            total_purchases_vat_irt: total_purchases_vat,
            net_vat_payable_irt: round_money(total_sales_vat - total_purchases_vat, "IRT"),
            payroll_tax_withheld_irt: round_money(payroll_tax, "IRT"),
            social_security_total_irt: round_money(social_sec, "IRT"),
            sales_by_party,
            purchases_by_party,
        })
    }

    pub fn export_quarterly_tax_csv(&self, from_date: Option<&str>, to_date: Option<&str>) -> CoreResult<String> {
        let rep = self.get_quarterly_tax_report(from_date, to_date)?;
        let mut csv = String::from("\u{FEFF}نوع,طرف حساب,شناسه/کد ملی,کد اقتصادی,تعداد فاکتور,مبلغ مشمول (تومان),مالیات ارزش افزوده (تومان),جمع کل (تومان)\n");
        let esc = |s: &str| format!("\"{}\"", s.replace('"', "\"\""));
        for r in &rep.sales_by_party {
            csv.push_str(&format!(
                "فروش,{},{},{},{},{:.0},{:.0},{:.0}\n",
                esc(&r.party_name),
                esc(r.national_id.as_deref().unwrap_or("")),
                esc(r.economic_code.as_deref().unwrap_or("")),
                r.invoice_count,
                r.taxable_amount_irt,
                r.vat_amount_irt,
                r.total_amount_irt
            ));
        }
        for r in &rep.purchases_by_party {
            csv.push_str(&format!(
                "خرید,{},{},{},{},{:.0},{:.0},{:.0}\n",
                esc(&r.party_name),
                esc(r.national_id.as_deref().unwrap_or("")),
                esc(r.economic_code.as_deref().unwrap_or("")),
                r.invoice_count,
                r.taxable_amount_irt,
                r.vat_amount_irt,
                r.total_amount_irt
            ));
        }
        Ok(csv)
    }

    // =========================================================================
    // 7. FISCAL YEAR CLOSING (بستن حساب‌های موقت و سال مالی)
    // =========================================================================

    pub fn list_fiscal_closings(&self) -> CoreResult<Vec<FiscalClosing>> {
        let conn = self.lock_conn()?;
        let mut stmt = conn.prepare(
            "SELECT id, fiscal_year_label, closing_date, total_revenue_irt, total_cogs_irt, total_expenses_irt, net_profit_irt,
                    COALESCE(legal_reserve_irt, 0), COALESCE(tax_provision_irt, 0), journal_entry_id, notes, closed_by, created_at
             FROM fiscal_closings ORDER BY closing_date DESC, created_at DESC LIMIT 20",
        )?;
        let rows = stmt
            .query_map([], |r| {
                let cdate: String = r.get(2)?;
                Ok(FiscalClosing {
                    id: r.get(0)?,
                    fiscal_year_label: r.get(1)?,
                    jalali_closing_date: iso_to_jalali_str(&cdate),
                    closing_date: cdate,
                    total_revenue_irt: r.get(3)?,
                    total_cogs_irt: r.get(4)?,
                    total_expenses_irt: r.get(5)?,
                    net_profit_irt: r.get(6)?,
                    legal_reserve_irt: r.get(7)?,
                    tax_provision_irt: r.get(8)?,
                    journal_entry_id: r.get(9)?,
                    notes: r.get(10)?,
                    closed_by: r.get(11)?,
                    created_at: r.get(12)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(rows)
    }

    pub fn close_fiscal_year(&self, input: CloseFiscalYearInput, actor: &ActorContext) -> CoreResult<FiscalClosing> {
        if input.fiscal_year_label.trim().is_empty() {
            return Err(CoreError::Validation("عنوان دوره / سال مالی (مثلاً سال مالی ۱۴۰۴) الزامی است".into()));
        }
        let closing_date = Self::resolve_date_pub(input.closing_date.as_deref());
        let from_date = input
            .from_date
            .as_deref()
            .filter(|s| !s.trim().is_empty())
            .map(|d| Self::resolve_date_pub(Some(d)))
            .unwrap_or_else(|| "2000-01-01".to_string());

        let pnl = self.get_income_statement(Some(&from_date), Some(&closing_date))?;
        let legal_reserve_irt = if input.allocate_legal_reserve && pnl.net_profit_irt > 0.5 {
            pnl.legal_reserve_estimate_irt
        } else {
            0.0
        };
        let retained_transfer = round_money(pnl.net_profit_irt - legal_reserve_irt, "IRT");
        let id = format!("fcl_{}", &Uuid::new_v4().simple().to_string()[..10]);
        let now = Utc::now().to_rfc3339();

        let j_id = {
            let mut conn = self.lock_conn()?;
            seed_gl_accounts(&conn)?;
            let tx = conn.transaction()?;

            let mut jlines = Vec::new();
            if pnl.net_revenue_irt > 0.5 {
                jlines.push(CreateJournalLineInput {
                    gl_code: "4100".into(),
                    account_id: None,
                    party_id: None,
                    cost_center_id: None,
                    description: format!("بستن حساب درآمدهای {}", input.fiscal_year_label.trim()),
                    debit_irt: pnl.net_revenue_irt,
                    credit_irt: 0.0,
                });
            }
            if pnl.fx_gain_loss_irt > 0.5 {
                jlines.push(CreateJournalLineInput {
                    gl_code: "4310".into(),
                    account_id: None,
                    party_id: None,
                    cost_center_id: None,
                    description: format!("بستن سود تسعیر ارز {}", input.fiscal_year_label.trim()),
                    debit_irt: pnl.fx_gain_loss_irt,
                    credit_irt: 0.0,
                });
            } else if pnl.fx_gain_loss_irt < -0.5 {
                jlines.push(CreateJournalLineInput {
                    gl_code: "6420".into(),
                    account_id: None,
                    party_id: None,
                    cost_center_id: None,
                    description: format!("بستن زیان تسعیر ارز {}", input.fiscal_year_label.trim()),
                    debit_irt: 0.0,
                    credit_irt: pnl.fx_gain_loss_irt.abs(),
                });
            }
            if pnl.cogs_irt > 0.5 {
                jlines.push(CreateJournalLineInput {
                    gl_code: "5100".into(),
                    account_id: None,
                    party_id: None,
                    cost_center_id: None,
                    description: format!("بستن بهای تمام‌شده {}", input.fiscal_year_label.trim()),
                    debit_irt: 0.0,
                    credit_irt: pnl.cogs_irt,
                });
            }
            if pnl.operating_expenses_irt > 0.5 {
                jlines.push(CreateJournalLineInput {
                    gl_code: "6100".into(),
                    account_id: None,
                    party_id: None,
                    cost_center_id: None,
                    description: format!("بستن هزینه‌های عملیاتی {}", input.fiscal_year_label.trim()),
                    debit_irt: 0.0,
                    credit_irt: pnl.operating_expenses_irt,
                });
            }
            if pnl.income_tax_expense_irt > 0.5 {
                jlines.push(CreateJournalLineInput {
                    gl_code: "6500".into(),
                    account_id: None,
                    party_id: None,
                    cost_center_id: None,
                    description: format!("بستن هزینه مالیات بر درآمد {} (استاندارد ۳۵)", input.fiscal_year_label.trim()),
                    debit_irt: 0.0,
                    credit_irt: pnl.income_tax_expense_irt,
                });
            }
            if legal_reserve_irt > 0.5 {
                jlines.push(CreateJournalLineInput {
                    gl_code: "3150".into(),
                    account_id: None,
                    party_id: None,
                    cost_center_id: None,
                    description: format!("تخصیص اندوخته قانونی ۵٪ (ماده ۱۴۰ قانون تجارت) — {}", input.fiscal_year_label.trim()),
                    debit_irt: 0.0,
                    credit_irt: legal_reserve_irt,
                });
            }
            if retained_transfer > 0.5 {
                jlines.push(CreateJournalLineInput {
                    gl_code: "3200".into(),
                    account_id: None,
                    party_id: None,
                    cost_center_id: None,
                    description: format!("انتقال سود خالص {} به سود انباشته", input.fiscal_year_label.trim()),
                    debit_irt: 0.0,
                    credit_irt: retained_transfer,
                });
            } else if retained_transfer < -0.5 {
                jlines.push(CreateJournalLineInput {
                    gl_code: "3200".into(),
                    account_id: None,
                    party_id: None,
                    cost_center_id: None,
                    description: format!("انتقال زیان خالص {} به زیان انباشته", input.fiscal_year_label.trim()),
                    debit_irt: retained_transfer.abs(),
                    credit_irt: 0.0,
                });
            }

            let maybe_jid = if jlines.len() >= 2 {
                Some(post_journal_entry_conn(
                    &tx,
                    &closing_date,
                    &format!("سند بستن حساب‌های موقت و تخصیص اندوخته — {}", input.fiscal_year_label.trim()),
                    "closing",
                    Some(&id),
                    &actor.actor_name,
                    jlines,
                )?)
            } else {
                None
            };

            tx.execute(
                "INSERT INTO fiscal_closings (id, fiscal_year_label, closing_date, total_revenue_irt, total_cogs_irt, total_expenses_irt, net_profit_irt, legal_reserve_irt, tax_provision_irt, journal_entry_id, notes, closed_by, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
                params![
                    id,
                    input.fiscal_year_label.trim(),
                    closing_date,
                    pnl.net_revenue_irt,
                    pnl.cogs_irt,
                    pnl.operating_expenses_irt,
                    pnl.net_profit_irt,
                    legal_reserve_irt,
                    pnl.income_tax_expense_irt,
                    maybe_jid,
                    input.notes,
                    actor.actor_name,
                    now
                ],
            )?;

            Self::write_audit_pub(
                &tx,
                actor,
                "fiscal.closed",
                "fiscal_closing",
                Some(&id),
                &format!(
                    "بستن سال مالی «{}» (سود خالص: {:.0} | اندوخته قانونی ماده ۱۴۰: {:.0} تومان)",
                    input.fiscal_year_label.trim(),
                    pnl.net_profit_irt,
                    legal_reserve_irt
                ),
                None,
            )?;
            tx.commit()?;
            maybe_jid
        };

        if input.lock_period {
            let _ = self.set_fiscal_lock_date(Some(closing_date.clone()), actor);
        }

        let closing = FiscalClosing {
            id,
            fiscal_year_label: input.fiscal_year_label.trim().to_string(),
            jalali_closing_date: iso_to_jalali_str(&closing_date),
            closing_date,
            total_revenue_irt: pnl.net_revenue_irt,
            total_cogs_irt: pnl.cogs_irt,
            total_expenses_irt: pnl.operating_expenses_irt,
            net_profit_irt: pnl.net_profit_irt,
            legal_reserve_irt,
            tax_provision_irt: pnl.income_tax_expense_irt,
            journal_entry_id: j_id,
            notes: input.notes,
            closed_by: actor.actor_name.clone(),
            created_at: now,
        };
        self.emit("fiscal.closed", format!("سال مالی «{}» بسته شد", closing.fiscal_year_label), &actor.actor_name, json!(closing));
        Ok(closing)
    }

    // =========================================================================
    // 8. CORPORATE EXECUTIVE CFO SUMMARY (داشبورد مدیر مالی شرکتی)
    // =========================================================================

    pub fn get_corporate_summary(&self) -> CoreResult<CorporateSummary> {
        let j = today_jalali();
        let jm = current_jalali_month();
        let (m_start, m_end) = jalali_month_bounds(j.year, j.month);

        let pnl = self.get_income_statement(Some(&m_start), Some(&m_end))?;
        let bs = self.get_balance_sheet()?;
        let cc_report = self.get_cost_center_report(Some(&jm))?;
        let payroll_runs = self.list_payroll_runs()?;
        let closings = self.list_fiscal_closings()?;
        let employees = self.list_employees(false)?;
        let funds = self.list_petty_cash_funds()?;
        let shareholders = self.list_shareholders()?;

        let est_monthly_payroll: f64 = employees
            .iter()
            .map(|e| e.est_gross_irt + e.est_employer_insurance_irt)
            .sum();
        let pending_petty_count: i64 = funds.iter().map(|f| f.pending_vouchers_count).sum();
        let pending_petty_amt: f64 = funds.iter().map(|f| f.pending_vouchers_irt).sum();
        let total_sh_cap: f64 = shareholders.iter().map(|s| s.contributed_capital_irt).sum();

        Ok(CorporateSummary {
            jalali_today: j.format_slash(),
            current_jalali_month: jm,
            month_name: jalali_month_name(j.month).to_string(),
            cash_and_banks_irt: round_money(bs.cash_and_banks_irt + bs.fx_and_gold_irt, "IRT"),
            petty_cash_total_irt: bs.petty_cash_irt,
            fixed_assets_book_value_irt: bs.fixed_assets_net_irt,
            active_employees_count: employees.len() as i64,
            monthly_payroll_cost_irt: round_money(est_monthly_payroll, "IRT"),
            monthly_revenue_irt: pnl.net_revenue_irt,
            monthly_expenses_irt: round_money(pnl.cogs_irt + pnl.operating_expenses_irt, "IRT"),
            monthly_net_profit_irt: pnl.net_profit_irt,
            pending_petty_vouchers_count: pending_petty_count,
            pending_petty_vouchers_irt: round_money(pending_petty_amt, "IRT"),
            total_receivables_irt: bs.accounts_receivable_irt,
            total_payables_irt: round_money(bs.accounts_payable_irt + bs.payable_cheques_irt + bs.payroll_liabilities_irt, "IRT"),
            net_vat_payable_irt: bs.vat_payable_irt,
            total_shareholders_capital_irt: round_money(total_sh_cap, "IRT"),
            cost_centers_count: cc_report.len() as i64,
            cost_center_report: cc_report,
            recent_payroll_runs: payroll_runs.into_iter().take(6).collect(),
            recent_closings: closings.into_iter().take(5).collect(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_sso_ceiling_and_art137_tax_exemption() {
        // High earner: 120M gross (exceeds 73M SSO monthly cap)
        let (_allow, gross, emp_ins, er_ins, tax, net) = compute_employee_payroll_preview(
            120_000_000.0,
            0.0,
            0.0,
            0,
            0.0,
            0.0,
            0.0,
            7.0,
            23.0,
            24_000_000.0,
        );
        assert_eq!(gross, 120_000_000.0);
        // Capped at 73,000,000 * 7% = 5,110,000 and 73,000,000 * 23% = 16,790,000
        assert_eq!(emp_ins, 5_110_000.0);
        assert_eq!(er_ins, 16_790_000.0);
        // Art. 137 2/7 exemption = 5,110,000 * 2 / 7 = 1,460,000 -> taxable gross = 118,540,000
        let raw_tax_without_art137 = calculate_iranian_salary_tax_irt(120_000_000.0, 24_000_000.0);
        assert!(tax < raw_tax_without_art137);
        assert_eq!(net, gross - emp_ins - tax);
    }
}
