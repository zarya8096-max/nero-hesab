use crate::accounting::{post_journal_entry_conn, seed_gl_accounts};
use crate::edition::AppEdition;
use crate::engine::LedgerEngine;
use crate::error::{CoreError, CoreResult};
use crate::jalali::{iso_to_jalali_str, jalali_month_bounds, jalali_to_gregorian, today_iso, today_jalali};
use crate::models::*;
use chrono::{NaiveDate, Utc};
use rusqlite::params;
use serde_json::json;
use uuid::Uuid;

impl LedgerEngine {
    // =========================================================================
    // STANDARD 8 — INVENTORY LCNRV (اقل بهای تمام‌شده و خالص ارزش فروش)
    // =========================================================================

    pub fn evaluate_inventory_lcnrv(&self) -> CoreResult<InventoryLcnrvResult> {
        let today = today_iso();
        let conn = self.lock_conn()?;
        let mut stmt = conn.prepare(
            "SELECT id, sku, name, stock_qty, avg_cost, sell_price
             FROM products
             WHERE is_active = 1 AND is_service = 0 AND stock_qty > 0
             ORDER BY name ASC",
        )?;
        let mut affected = Vec::new();
        let mut target_reserve = 0.0;
        let rows = stmt.query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, f64>(3)?,
                r.get::<_, f64>(4)?,
                r.get::<_, f64>(5)?,
            ))
        })?;
        for r in rows {
            let (pid, sku, name, qty, avg_cost, sell_price) = r?;
            if sell_price > 0.0 && avg_cost > sell_price + 0.5 {
                let wd = round_money((avg_cost - sell_price) * qty, "IRT");
                if wd > 0.5 {
                    target_reserve += wd;
                    affected.push(InventoryLcnrvItem {
                        product_id: pid,
                        sku,
                        name,
                        stock_qty: qty,
                        avg_cost,
                        nrv_price: sell_price,
                        writedown_irt: wd,
                    });
                }
            }
        }
        let previous_reserve: f64 = conn
            .query_row(
                "SELECT COALESCE(SUM(credit_irt - debit_irt), 0) FROM journal_lines WHERE gl_code = '1390'",
                [],
                |r| r.get::<_, f64>(0),
            )
            .unwrap_or(0.0_f64)
            .max(0.0);

        Ok(InventoryLcnrvResult {
            as_of_date: today.clone(),
            jalali_date: iso_to_jalali_str(&today),
            affected_items: affected,
            target_reserve_irt: round_money(target_reserve, "IRT"),
            previous_reserve_irt: round_money(previous_reserve, "IRT"),
            adjustment_posted_irt: 0.0,
            journal_entry_id: None,
        })
    }

    pub fn post_inventory_lcnrv_adjustment(
        &self,
        as_of_date: Option<&str>,
        actor: &ActorContext,
    ) -> CoreResult<InventoryLcnrvResult> {
        let mut eval = self.evaluate_inventory_lcnrv()?;
        let entry_date = Self::resolve_date_pub(as_of_date);
        eval.as_of_date = entry_date.clone();
        eval.jalali_date = iso_to_jalali_str(&entry_date);

        let delta = round_money(eval.target_reserve_irt - eval.previous_reserve_irt, "IRT");
        if delta.abs() < 1.0 {
            return Ok(eval);
        }
        self.ensure_period_unlocked(&entry_date)?;

        let jid = {
            let mut conn = self.lock_conn()?;
            seed_gl_accounts(&conn)?;
            let tx = conn.transaction()?;
            let lines = if delta > 0.0 {
                vec![
                    CreateJournalLineInput {
                        gl_code: "6450".into(),
                        account_id: None,
                        party_id: None,
                        cost_center_id: None,
                        description: "شناسایی زیان کاهش ارزش موجودی کالا به خالص ارزش فروش (استاندارد ۸)".into(),
                        debit_irt: delta,
                        credit_irt: 0.0,
                    },
                    CreateJournalLineInput {
                        gl_code: "1390".into(),
                        account_id: None,
                        party_id: None,
                        cost_center_id: None,
                        description: "تعدیل ذخیره کاهش ارزش موجودی کالا (LCNRV)".into(),
                        debit_irt: 0.0,
                        credit_irt: delta,
                    },
                ]
            } else {
                let rev = delta.abs();
                vec![
                    CreateJournalLineInput {
                        gl_code: "1390".into(),
                        account_id: None,
                        party_id: None,
                        cost_center_id: None,
                        description: "برگشت مازاد ذخیره کاهش ارزش موجودی کالا (استاندارد ۸)".into(),
                        debit_irt: rev,
                        credit_irt: 0.0,
                    },
                    CreateJournalLineInput {
                        gl_code: "4300".into(),
                        account_id: None,
                        party_id: None,
                        cost_center_id: None,
                        description: "بازیافت کاهش ارزش موجودی کالا (استاندارد ۸)".into(),
                        debit_irt: 0.0,
                        credit_irt: rev,
                    },
                ]
            };
            let jid = post_journal_entry_conn(
                &tx,
                &entry_date,
                "سند تعدیل اقل بهای تمام‌شده و خالص ارزش فروش موجودی (استاندارد حسابداری ۸)",
                "adjustment",
                Some("std8_lcnrv"),
                &actor.actor_name,
                lines,
            )?;
            Self::write_audit_pub(
                &tx,
                actor,
                "standards.lcnrv_posted",
                "journal_entry",
                Some(&jid),
                &format!("ثبت تعدیل استاندارد ۸ موجودی کالا ({:.0} تومان)", delta),
                None,
            )?;
            tx.commit()?;
            jid
        };

        eval.adjustment_posted_irt = delta;
        eval.journal_entry_id = Some(jid);
        self.emit(
            "journal.created",
            "تعدیل کاهش ارزش موجودی (استاندارد ۸) ثبت شد",
            &actor.actor_name,
            json!(eval),
        );
        Ok(eval)
    }

    // =========================================================================
    // STANDARD 16 — PERIOD-END FOREIGN CURRENCY REVALUATION (تسعیر ارز پایان دوره)
    // =========================================================================

    pub fn preview_fx_revaluation(&self) -> CoreResult<FxRevaluationResult> {
        let today = today_iso();
        let accounts = self.list_accounts(false)?;
        let fx_accounts: Vec<&Account> = accounts
            .iter()
            .filter(|a| a.currency != "IRT" && a.currency != "IRR" && a.balance.abs() > 0.0001)
            .collect();

        let conn = self.lock_conn()?;
        let mut total_gain = 0.0;
        let mut total_loss = 0.0;
        for acc in &fx_accounts {
            let market_irt = round_money(acc.balance_irt, "IRT");
            // Carrying GL 1110 balance recorded specifically for this account
            let carrying_irt: f64 = conn
                .query_row(
                    "SELECT COALESCE(SUM(debit_irt - credit_irt), 0)
                     FROM journal_lines WHERE gl_code = '1110' AND account_id = ?1",
                    params![acc.id],
                    |r| r.get(0),
                )
                .unwrap_or(market_irt);
            let diff = round_money(market_irt - carrying_irt, "IRT");
            if diff > 1.0 {
                total_gain += diff;
            } else if diff < -1.0 {
                total_loss += diff.abs();
            }
        }
        Ok(FxRevaluationResult {
            entry_date: today.clone(),
            jalali_date: iso_to_jalali_str(&today),
            accounts_revalued: fx_accounts.len(),
            total_gain_irt: round_money(total_gain, "IRT"),
            total_loss_irt: round_money(total_loss, "IRT"),
            net_effect_irt: round_money(total_gain - total_loss, "IRT"),
            journal_entry_id: None,
        })
    }

    pub fn run_fx_revaluation(
        &self,
        entry_date: Option<&str>,
        actor: &ActorContext,
    ) -> CoreResult<FxRevaluationResult> {
        let edate = Self::resolve_date_pub(entry_date);
        let accounts = self.list_accounts(false)?;
        let fx_accounts: Vec<&Account> = accounts
            .iter()
            .filter(|a| a.currency != "IRT" && a.currency != "IRR" && a.balance.abs() > 0.0001)
            .collect();

        let mut jlines = Vec::new();
        let mut total_gain = 0.0;
        let mut total_loss = 0.0;
        let mut revalued_cnt = 0usize;

        {
            let conn = self.lock_conn()?;
            for acc in &fx_accounts {
                let market_irt = round_money(acc.balance_irt, "IRT");
                let carrying_irt: f64 = conn
                    .query_row(
                        "SELECT COALESCE(SUM(debit_irt - credit_irt), 0)
                         FROM journal_lines WHERE gl_code = '1110' AND account_id = ?1",
                        params![acc.id],
                        |r| r.get(0),
                    )
                    .unwrap_or(market_irt);
                let diff = round_money(market_irt - carrying_irt, "IRT");
                if diff > 1.0 {
                    revalued_cnt += 1;
                    total_gain += diff;
                    jlines.push(CreateJournalLineInput {
                        gl_code: "1110".into(),
                        account_id: Some(acc.id.clone()),
                        party_id: None,
                        cost_center_id: None,
                        description: format!("افزایش تسعیر ارز حساب {} ({})", acc.name, acc.currency),
                        debit_irt: diff,
                        credit_irt: 0.0,
                    });
                    jlines.push(CreateJournalLineInput {
                        gl_code: "4310".into(),
                        account_id: Some(acc.id.clone()),
                        party_id: None,
                        cost_center_id: None,
                        description: format!("سود تسعیر ارز پایان دوره — {} (استاندارد ۱۶)", acc.name),
                        debit_irt: 0.0,
                        credit_irt: diff,
                    });
                } else if diff < -1.0 {
                    let loss = diff.abs();
                    revalued_cnt += 1;
                    total_loss += loss;
                    jlines.push(CreateJournalLineInput {
                        gl_code: "6420".into(),
                        account_id: Some(acc.id.clone()),
                        party_id: None,
                        cost_center_id: None,
                        description: format!("زیان تسعیر ارز پایان دوره — {} (استاندارد ۱۶)", acc.name),
                        debit_irt: loss,
                        credit_irt: 0.0,
                    });
                    jlines.push(CreateJournalLineInput {
                        gl_code: "1110".into(),
                        account_id: Some(acc.id.clone()),
                        party_id: None,
                        cost_center_id: None,
                        description: format!("کاهش تسعیر ارز حساب {} ({})", acc.name, acc.currency),
                        debit_irt: 0.0,
                        credit_irt: loss,
                    });
                }
            }
        }

        if jlines.is_empty() {
            return Ok(FxRevaluationResult {
                entry_date: edate.clone(),
                jalali_date: iso_to_jalali_str(&edate),
                accounts_revalued: 0,
                total_gain_irt: 0.0,
                total_loss_irt: 0.0,
                net_effect_irt: 0.0,
                journal_entry_id: None,
            });
        }

        self.ensure_period_unlocked(&edate)?;
        let jid = {
            let mut conn = self.lock_conn()?;
            seed_gl_accounts(&conn)?;
            let tx = conn.transaction()?;
            let jid = post_journal_entry_conn(
                &tx,
                &edate,
                "سند تسعیر دارایی‌های ارزی و طلا به نرخ روز (استاندارد حسابداری ۱۶)",
                "fx_revaluation",
                Some("std16_fx"),
                &actor.actor_name,
                jlines,
            )?;
            Self::write_audit_pub(
                &tx,
                actor,
                "standards.fx_revalued",
                "journal_entry",
                Some(&jid),
                &format!("تسعیر ارز استاندارد ۱۶ برای {} حساب (خالص: {:.0} تومان)", revalued_cnt, total_gain - total_loss),
                None,
            )?;
            tx.commit()?;
            jid
        };

        let res = FxRevaluationResult {
            entry_date: edate.clone(),
            jalali_date: iso_to_jalali_str(&edate),
            accounts_revalued: revalued_cnt,
            total_gain_irt: round_money(total_gain, "IRT"),
            total_loss_irt: round_money(total_loss, "IRT"),
            net_effect_irt: round_money(total_gain - total_loss, "IRT"),
            journal_entry_id: Some(jid),
        };
        self.emit("journal.created", "سند تسعیر ارز (استاندارد ۱۶) ثبت شد", &actor.actor_name, json!(res));
        Ok(res)
    }

    // =========================================================================
    // STANDARD 33 & IRANIAN LABOR LAW — EMPLOYEE SEVERANCE RESERVE (ذخیره سنوات خدمت)
    // =========================================================================

    pub fn preview_employee_severance(&self, as_of_date: Option<&str>) -> CoreResult<SeveranceAccrualResult> {
        let edate = Self::resolve_date_pub(as_of_date);
        let ref_date = NaiveDate::parse_from_str(&edate, "%Y-%m-%d")
            .unwrap_or_else(|_| Utc::now().date_naive());
        let employees = self.list_employees(false)?;

        // Iranian Labor Law Art. 24 + Standard 33: 1 month base salary per full year of service (pro-rated daily, min 1/12 month)
        let mut target_reserve = 0.0;
        for e in &employees {
            let hire = NaiveDate::parse_from_str(&e.hire_date, "%Y-%m-%d").unwrap_or(ref_date);
            let days = (ref_date - hire).num_days().max(30) as f64;
            let years = (days / 365.0).max(1.0 / 12.0);
            target_reserve += e.base_salary_irt * years;
        }
        let target_reserve = round_money(target_reserve, "IRT");

        let previous_reserve: f64 = {
            let conn = self.lock_conn()?;
            conn.query_row(
                "SELECT COALESCE(SUM(credit_irt - debit_irt), 0) FROM journal_lines WHERE gl_code = '2310'",
                [],
                |r| r.get::<_, f64>(0),
            )
            .unwrap_or(0.0_f64)
            .max(0.0)
        };

        Ok(SeveranceAccrualResult {
            as_of_date: edate.clone(),
            jalali_date: iso_to_jalali_str(&edate),
            employees_count: employees.len(),
            target_reserve_irt: target_reserve,
            previous_reserve_irt: round_money(previous_reserve, "IRT"),
            adjustment_posted_irt: 0.0,
            journal_entry_id: None,
        })
    }

    pub fn post_severance_accrual(
        &self,
        as_of_date: Option<&str>,
        actor: &ActorContext,
    ) -> CoreResult<SeveranceAccrualResult> {
        let mut prev = self.preview_employee_severance(as_of_date)?;
        let delta = round_money(prev.target_reserve_irt - prev.previous_reserve_irt, "IRT");
        if delta <= 1.0 {
            return Ok(prev);
        }
        self.ensure_period_unlocked(&prev.as_of_date)?;

        let jid = {
            let mut conn = self.lock_conn()?;
            seed_gl_accounts(&conn)?;
            let tx = conn.transaction()?;
            let jid = post_journal_entry_conn(
                &tx,
                &prev.as_of_date,
                &format!("سند ذخیره مزایای پایان خدمت / سنوات {} پرسنل (استاندارد ۳۳ و قانون کار)", prev.employees_count),
                "payroll",
                Some("std33_severance"),
                &actor.actor_name,
                vec![
                    CreateJournalLineInput {
                        gl_code: "6320".into(),
                        account_id: None,
                        party_id: None,
                        cost_center_id: None,
                        description: "هزینه مزایای پایان خدمت / سنوات دوره (استاندارد ۳۳)".into(),
                        debit_irt: delta,
                        credit_irt: 0.0,
                    },
                    CreateJournalLineInput {
                        gl_code: "2310".into(),
                        account_id: None,
                        party_id: None,
                        cost_center_id: None,
                        description: "ذخیره مزایای پایان خدمت کارکنان (بدهی غیرجاری)".into(),
                        debit_irt: 0.0,
                        credit_irt: delta,
                    },
                ],
            )?;
            Self::write_audit_pub(
                &tx,
                actor,
                "standards.severance_posted",
                "journal_entry",
                Some(&jid),
                &format!("ثبت ذخیره سنوات خدمت کارکنان ({:.0} تومان)", delta),
                None,
            )?;
            tx.commit()?;
            jid
        };

        prev.adjustment_posted_irt = delta;
        prev.journal_entry_id = Some(jid);
        self.emit("journal.created", "ذخیره سنوات خدمت (استاندارد ۳۳) ثبت شد", &actor.actor_name, json!(prev));
        Ok(prev)
    }

    // =========================================================================
    // STANDARD 35 & DIRECT TAX LAW ART. 105 — CORPORATE INCOME TAX PROVISION (25%)
    // =========================================================================

    pub fn post_corporate_tax_provision(
        &self,
        from_date: Option<&str>,
        as_of_date: Option<&str>,
        tax_rate_percent: Option<f64>,
        actor: &ActorContext,
    ) -> CoreResult<TaxProvisionResult> {
        let edate = Self::resolve_date_pub(as_of_date);
        let start = from_date
            .filter(|s| !s.trim().is_empty())
            .map(|d| Self::resolve_date_pub(Some(d)))
            .unwrap_or_else(|| "2000-01-01".to_string());
        let rate = tax_rate_percent.unwrap_or(25.0).clamp(0.0, 50.0);

        let pnl = self.get_income_statement(Some(&start), Some(&edate))?;
        let taxable = pnl.profit_before_tax_irt.max(0.0);
        let target = round_money(taxable * (rate / 100.0), "IRT");

        let previous: f64 = {
            let conn = self.lock_conn()?;
            conn.query_row(
                "SELECT COALESCE(SUM(credit_irt - debit_irt), 0) FROM journal_lines WHERE gl_code = '2210'",
                [],
                |r| r.get::<_, f64>(0),
            )
            .unwrap_or(0.0_f64)
            .max(0.0)
        };
        let delta = round_money(target - previous, "IRT");
        if delta <= 1.0 {
            return Ok(TaxProvisionResult {
                as_of_date: edate.clone(),
                jalali_date: iso_to_jalali_str(&edate),
                taxable_profit_irt: taxable,
                tax_rate_percent: rate,
                target_provision_irt: target,
                previous_provision_irt: round_money(previous, "IRT"),
                adjustment_posted_irt: 0.0,
                journal_entry_id: None,
            });
        }
        self.ensure_period_unlocked(&edate)?;

        let jid = {
            let mut conn = self.lock_conn()?;
            seed_gl_accounts(&conn)?;
            let tx = conn.transaction()?;
            let jid = post_journal_entry_conn(
                &tx,
                &edate,
                &format!("سند ذخیره مالیات بر درآمد شرکت ({:.0}٪ ماده ۱۰۵ — استاندارد ۳۵)", rate),
                "adjustment",
                Some("std35_tax"),
                &actor.actor_name,
                vec![
                    CreateJournalLineInput {
                        gl_code: "6500".into(),
                        account_id: None,
                        party_id: None,
                        cost_center_id: None,
                        description: format!("هزینه مالیات بر درآمد دوره ({:.0}٪ سود مشمول)", rate),
                        debit_irt: delta,
                        credit_irt: 0.0,
                    },
                    CreateJournalLineInput {
                        gl_code: "2210".into(),
                        account_id: None,
                        party_id: None,
                        cost_center_id: None,
                        description: "ذخیره مالیات بر درآمد پرداختنی (ماده ۱۰۵)".into(),
                        debit_irt: 0.0,
                        credit_irt: delta,
                    },
                ],
            )?;
            Self::write_audit_pub(
                &tx,
                actor,
                "standards.tax_provision_posted",
                "journal_entry",
                Some(&jid),
                &format!("ثبت ذخیره مالیات عملکرد استاندارد ۳۵ ({:.0} تومان)", delta),
                None,
            )?;
            tx.commit()?;
            jid
        };

        let res = TaxProvisionResult {
            as_of_date: edate.clone(),
            jalali_date: iso_to_jalali_str(&edate),
            taxable_profit_irt: taxable,
            tax_rate_percent: rate,
            target_provision_irt: target,
            previous_provision_irt: round_money(previous, "IRT"),
            adjustment_posted_irt: delta,
            journal_entry_id: Some(jid),
        };
        self.emit("journal.created", "ذخیره مالیات بر درآمد (استاندارد ۳۵) ثبت شد", &actor.actor_name, json!(res));
        Ok(res)
    }

    // =========================================================================
    // STANDARD 43 (IFRS 15 — EFFECTIVE 1404) — REVENUE CONTRACTS & OBLIGATIONS
    // =========================================================================

    pub fn list_revenue_contracts(&self) -> CoreResult<Vec<RevenueContract>> {
        let conn = self.lock_conn()?;
        let mut stmt = conn.prepare(
            "SELECT id, contract_number, party_id, customer_name, title, total_price_irt, advance_received_irt, recognized_revenue_irt, start_date, end_date, status, notes, created_at
             FROM revenue_contracts ORDER BY start_date DESC, created_at DESC",
        )?;
        let rows: Vec<RevenueContract> = stmt
            .query_map([], |r| {
                let sdate: String = r.get(8)?;
                let adv: f64 = r.get(6)?;
                let rec: f64 = r.get(7)?;
                Ok(RevenueContract {
                    id: r.get(0)?,
                    contract_number: r.get(1)?,
                    party_id: r.get(2)?,
                    customer_name: r.get(3)?,
                    title: r.get(4)?,
                    total_price_irt: r.get(5)?,
                    advance_received_irt: adv,
                    recognized_revenue_irt: rec,
                    deferred_liability_irt: round_money((adv - rec).max(0.0), "IRT"),
                    jalali_start_date: iso_to_jalali_str(&sdate),
                    start_date: sdate,
                    end_date: r.get(9)?,
                    status: r.get(10)?,
                    notes: r.get(11)?,
                    obligations: Vec::new(),
                    created_at: r.get(12)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;

        let mut out = Vec::with_capacity(rows.len());
        let mut ostmt = conn.prepare(
            "SELECT id, contract_id, title, allocated_price_irt, satisfaction_method, progress_percent, recognized_irt, status, satisfied_date, journal_entry_id, sort_order, created_at
             FROM contract_obligations WHERE contract_id = ?1 ORDER BY sort_order ASC, created_at ASC",
        )?;
        for mut c in rows {
            let obs: Vec<ContractObligation> = ostmt
                .query_map(params![c.id], |r| {
                    let sdate: Option<String> = r.get(8)?;
                    Ok(ContractObligation {
                        id: r.get(0)?,
                        contract_id: r.get(1)?,
                        title: r.get(2)?,
                        allocated_price_irt: r.get(3)?,
                        satisfaction_method: r.get(4)?,
                        progress_percent: r.get(5)?,
                        recognized_irt: r.get(6)?,
                        status: r.get(7)?,
                        jalali_satisfied_date: sdate.as_deref().map(iso_to_jalali_str),
                        satisfied_date: sdate,
                        journal_entry_id: r.get(9)?,
                        sort_order: r.get(10)?,
                        created_at: r.get(11)?,
                    })
                })?
                .collect::<Result<Vec<_>, _>>()?;
            c.obligations = obs;
            out.push(c);
        }
        Ok(out)
    }

    pub fn create_revenue_contract(
        &self,
        input: CreateRevenueContractInput,
        actor: &ActorContext,
    ) -> CoreResult<RevenueContract> {
        if input.customer_name.trim().is_empty() || input.title.trim().is_empty() {
            return Err(CoreError::Validation("نام مشتری و عنوان قرارداد استاندارد ۴۳ الزامی است".into()));
        }
        if input.obligations.is_empty() {
            return Err(CoreError::Validation("حداقل یک تعهد عملکردی (مرحله ۲ استاندارد ۴۳) باید تعریف شود".into()));
        }
        let sdate = Self::resolve_date_pub(input.start_date.as_deref());
        let total_price = round_money(
            input.obligations.iter().map(|o| o.allocated_price_irt.max(0.0)).sum(),
            "IRT",
        );
        if total_price <= 0.0 {
            return Err(CoreError::Validation("جمع مبلغ تخصیص‌یافته به تعهدات عملکردی باید مثبت باشد".into()));
        }
        let adv = round_money(input.initial_advance_irt.max(0.0), "IRT");
        if adv > 0.0 {
            self.ensure_period_unlocked(&sdate)?;
        }

        let cid = format!("cnt_{}", &Uuid::new_v4().simple().to_string()[..10]);
        let cnum = input
            .contract_number
            .as_deref()
            .filter(|s| !s.trim().is_empty())
            .map(|s| s.trim().to_string())
            .unwrap_or_else(|| format!("CNT-{}", &cid[4..10].to_uppercase()));
        let now = Utc::now().to_rfc3339();

        {
            let mut conn = self.lock_conn()?;
            seed_gl_accounts(&conn)?;
            let tx = conn.transaction()?;
            tx.execute(
                "INSERT INTO revenue_contracts (id, contract_number, party_id, customer_name, title, total_price_irt, advance_received_irt, recognized_revenue_irt, start_date, end_date, status, notes, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 0, ?8, ?9, 'active', ?10, ?11)",
                params![
                    cid,
                    cnum,
                    input.party_id,
                    input.customer_name.trim(),
                    input.title.trim(),
                    total_price,
                    adv,
                    sdate,
                    input.end_date,
                    input.notes,
                    now
                ],
            )?;
            for (idx, ob) in input.obligations.iter().enumerate() {
                let oid = format!("cob_{}_{}", &cid[4..10], idx);
                let method = if ob.satisfaction_method == "over_time" {
                    "over_time"
                } else {
                    "point_in_time"
                };
                tx.execute(
                    "INSERT INTO contract_obligations (id, contract_id, title, allocated_price_irt, satisfaction_method, progress_percent, recognized_irt, status, sort_order, created_at)
                     VALUES (?1, ?2, ?3, ?4, ?5, 0, 0, 'pending', ?6, ?7)",
                    params![oid, cid, ob.title.trim(), round_money(ob.allocated_price_irt.max(0.0), "IRT"), method, idx as i32, now],
                )?;
            }

            if adv > 0.0 {
                // Step 5 guard: Advance payment is a Contract Liability (GL 2160), NOT revenue!
                let acc_id: Option<String> = match input.account_id.as_deref().filter(|s| !s.is_empty()) {
                    Some(a) => Some(a.to_string()),
                    None => tx
                        .query_row("SELECT id FROM accounts WHERE is_archived = 0 ORDER BY is_default DESC LIMIT 1", [], |r| r.get(0))
                        .ok(),
                };
                if let Some(ref aid) = acc_id {
                    tx.execute("UPDATE accounts SET balance = balance + ?1 WHERE id = ?2", params![adv, aid])?;
                }
                post_journal_entry_conn(
                    &tx,
                    &sdate,
                    &format!("دریافت پیش‌پرداخت قرارداد {} — {} (تعهد قراردادی استاندارد ۴۳)", cnum, input.customer_name.trim()),
                    "contract_std43",
                    Some(&cid),
                    &actor.actor_name,
                    vec![
                        CreateJournalLineInput {
                            gl_code: "1010".into(),
                            account_id: acc_id,
                            party_id: input.party_id.clone(),
                            cost_center_id: None,
                            description: format!("واریز پیش‌دریافت قرارداد {}", cnum),
                            debit_irt: adv,
                            credit_irt: 0.0,
                        },
                        CreateJournalLineInput {
                            gl_code: "2160".into(),
                            account_id: None,
                            party_id: input.party_id.clone(),
                            cost_center_id: None,
                            description: "پیش‌دریافت از مشتریان / تعهد قراردادی (استاندارد ۴۳)".into(),
                            debit_irt: 0.0,
                            credit_irt: adv,
                        },
                    ],
                )?;
            }

            Self::write_audit_pub(
                &tx,
                actor,
                "contract.created",
                "revenue_contract",
                Some(&cid),
                &format!("ثبت قرارداد استاندارد ۴۳ «{}» ({:.0} تومان)", input.title.trim(), total_price),
                None,
            )?;
            tx.commit()?;
        }

        let created = self
            .list_revenue_contracts()?
            .into_iter()
            .find(|c| c.id == cid)
            .ok_or_else(|| CoreError::NotFound(cid))?;
        self.emit("contract.updated", format!("قرارداد «{}» ثبت شد", created.title), &actor.actor_name, json!(created));
        Ok(created)
    }

    pub fn receive_contract_advance(
        &self,
        contract_id: &str,
        input: ReceiveContractAdvanceInput,
        actor: &ActorContext,
    ) -> CoreResult<RevenueContract> {
        let amt = round_money(input.amount_irt, "IRT");
        if amt <= 0.0 {
            return Err(CoreError::Validation("مبلغ پیش‌دریافت باید مثبت باشد".into()));
        }
        let edate = Self::resolve_date_pub(input.occurred_at.as_deref());
        self.ensure_period_unlocked(&edate)?;
        let c = self
            .list_revenue_contracts()?
            .into_iter()
            .find(|x| x.id == contract_id)
            .ok_or_else(|| CoreError::NotFound("قرارداد یافت نشد".into()))?;

        {
            let mut conn = self.lock_conn()?;
            seed_gl_accounts(&conn)?;
            let tx = conn.transaction()?;
            tx.execute(
                "UPDATE revenue_contracts SET advance_received_irt = advance_received_irt + ?1 WHERE id = ?2",
                params![amt, c.id],
            )?;
            tx.execute(
                "UPDATE accounts SET balance = balance + ?1 WHERE id = ?2",
                params![amt, input.account_id],
            )?;
            post_journal_entry_conn(
                &tx,
                &edate,
                &format!("دریافت پیش‌پرداخت قرارداد {} — {} (استاندارد ۴۳)", c.contract_number, c.customer_name),
                "contract_std43",
                Some(&c.id),
                &actor.actor_name,
                vec![
                    CreateJournalLineInput {
                        gl_code: "1010".into(),
                        account_id: Some(input.account_id.clone()),
                        party_id: c.party_id.clone(),
                        cost_center_id: None,
                        description: format!("واریز پیش‌دریافت قرارداد {}", c.contract_number),
                        debit_irt: amt,
                        credit_irt: 0.0,
                    },
                    CreateJournalLineInput {
                        gl_code: "2160".into(),
                        account_id: None,
                        party_id: c.party_id.clone(),
                        cost_center_id: None,
                        description: "پیش‌دریافت از مشتریان / تعهد قراردادی (استاندارد ۴۳)".into(),
                        debit_irt: 0.0,
                        credit_irt: amt,
                    },
                ],
            )?;
            tx.commit()?;
        }

        let updated = self
            .list_revenue_contracts()?
            .into_iter()
            .find(|x| x.id == contract_id)
            .ok_or_else(|| CoreError::NotFound(contract_id.into()))?;
        self.emit("contract.updated", format!("پیش‌دریافت قرارداد {} ثبت شد", updated.contract_number), &actor.actor_name, json!(updated));
        Ok(updated)
    }

    /// Standard 43 Step 5: Recognize revenue upon satisfying a performance obligation!
    pub fn satisfy_contract_obligation(
        &self,
        obligation_id: &str,
        input: SatisfyObligationInput,
        actor: &ActorContext,
    ) -> CoreResult<RevenueContract> {
        let pct = input.progress_percent.clamp(1.0, 100.0);
        let sdate = Self::resolve_date_pub(input.satisfied_date.as_deref());
        self.ensure_period_unlocked(&sdate)?;

        let all = self.list_revenue_contracts()?;
        let (contract, ob) = all
            .into_iter()
            .find_map(|c| {
                c.obligations
                    .iter()
                    .find(|o| o.id == obligation_id)
                    .cloned()
                    .map(|o| (c, o))
            })
            .ok_or_else(|| CoreError::NotFound("تعهد عملکردی یافت نشد".into()))?;

        let target_rec = round_money(ob.allocated_price_irt * (pct / 100.0), "IRT");
        let delta_rec = round_money(target_rec - ob.recognized_irt, "IRT");
        if delta_rec <= 0.5 {
            return Err(CoreError::Validation("این تعهد عملکردی قبلاً به این میزان شناسایی شده است".into()));
        }

        let avail_deferred = (contract.advance_received_irt - contract.recognized_revenue_irt).max(0.0);
        let from_deferred = round_money(delta_rec.min(avail_deferred), "IRT");
        let from_receivable = round_money((delta_rec - from_deferred).max(0.0), "IRT");

        {
            let mut conn = self.lock_conn()?;
            seed_gl_accounts(&conn)?;
            let tx = conn.transaction()?;

            let mut jlines = Vec::new();
            if from_deferred > 0.5 {
                jlines.push(CreateJournalLineInput {
                    gl_code: "2160".into(),
                    account_id: None,
                    party_id: contract.party_id.clone(),
                    cost_center_id: input.cost_center_id.clone(),
                    description: format!("تسویه تعهد قراردادی (پیش‌دریافت) — {}", ob.title),
                    debit_irt: from_deferred,
                    credit_irt: 0.0,
                });
            }
            if from_receivable > 0.5 {
                jlines.push(CreateJournalLineInput {
                    gl_code: "1200".into(),
                    account_id: None,
                    party_id: contract.party_id.clone(),
                    cost_center_id: input.cost_center_id.clone(),
                    description: format!("حساب دریافتنی بابت تحقق تعهد — {}", ob.title),
                    debit_irt: from_receivable,
                    credit_irt: 0.0,
                });
                if let Some(ref pid) = contract.party_id {
                    tx.execute(
                        "UPDATE parties SET balance_irt = balance_irt + ?1 WHERE id = ?2",
                        params![from_receivable, pid],
                    )?;
                }
            }
            jlines.push(CreateJournalLineInput {
                gl_code: "4100".into(),
                account_id: None,
                party_id: contract.party_id.clone(),
                cost_center_id: input.cost_center_id.clone(),
                description: format!("شناسایی درآمد قراردادی {} — {} (مرحله ۵ استاندارد ۴۳)", contract.contract_number, ob.title),
                debit_irt: 0.0,
                credit_irt: delta_rec,
            });

            let jid = post_journal_entry_conn(
                &tx,
                &sdate,
                &format!("شناسایی درآمد استاندارد ۴۳ — قرارداد {} ({})", contract.contract_number, ob.title),
                "contract_std43",
                Some(&ob.id),
                &actor.actor_name,
                jlines,
            )?;

            let new_status = if pct >= 99.9 { "satisfied" } else { "partial" };
            tx.execute(
                "UPDATE contract_obligations SET progress_percent = ?1, recognized_irt = ?2, status = ?3, satisfied_date = ?4, journal_entry_id = ?5 WHERE id = ?6",
                params![pct, target_rec, new_status, sdate, jid, ob.id],
            )?;
            let new_total_rec = round_money(contract.recognized_revenue_irt + delta_rec, "IRT");
            let c_status = if new_total_rec + 1.0 >= contract.total_price_irt {
                "completed"
            } else {
                "active"
            };
            tx.execute(
                "UPDATE revenue_contracts SET recognized_revenue_irt = ?1, status = ?2 WHERE id = ?3",
                params![new_total_rec, c_status, contract.id],
            )?;
            Self::write_audit_pub(
                &tx,
                actor,
                "contract.revenue_recognized",
                "contract_obligation",
                Some(&ob.id),
                &format!("شناسایی درآمد استاندارد ۴۳ به مبلغ {:.0} تومان برای «{}»", delta_rec, ob.title),
                None,
            )?;
            tx.commit()?;
        }

        let updated = self
            .list_revenue_contracts()?
            .into_iter()
            .find(|c| c.id == contract.id)
            .ok_or_else(|| CoreError::NotFound(contract.id))?;
        self.emit(
            "contract.updated",
            format!("درآمد تعهد «{}» طبق استاندارد ۴۳ شناسایی شد", ob.title),
            &actor.actor_name,
            json!(updated),
        );
        Ok(updated)
    }

    // =========================================================================
    // OFFICIAL IRANIAN NATIONAL ACCOUNTING STANDARDS 1–43 LIVE COMPLIANCE ENGINE
    // (سازمان حسابرسی — استانداردهای حسابداری ایران ۱ تا ۴۳)
    // =========================================================================

    pub fn get_iranian_standards_compliance(&self) -> CoreResult<IranianStandardsReport> {
        let edition = self.edition();
        let is_corp = matches!(edition, AppEdition::Corporate);
        let is_biz = matches!(edition, AppEdition::Business);

        let tb = self.get_trial_balance()?;
        let bs = self.get_balance_sheet()?;
        let pnl = self.get_income_statement(Some("2000-01-01"), None)?;
        let integ = self.get_ledger_integrity()?;
        let fx_prev = self.preview_fx_revaluation()?;
        let sev_prev = self.preview_employee_severance(None)?;
        let lcnrv_prev = self.evaluate_inventory_lcnrv()?;
        let contracts = self.list_revenue_contracts()?;

        let est_tax_base = pnl.profit_before_tax_irt.max(0.0);
        let est_tax_25 = round_money(est_tax_base * 0.25, "IRT");
        let sev_gap = round_money((sev_prev.target_reserve_irt - sev_prev.previous_reserve_irt).max(0.0), "IRT");
        let lcnrv_gap = round_money((lcnrv_prev.target_reserve_irt - lcnrv_prev.previous_reserve_irt).max(0.0), "IRT");
        let legal_cap = round_money(bs.paid_in_capital_irt * 0.10, "IRT");
        let pending_contract_liab: f64 = contracts.iter().map(|c| c.deferred_liability_irt).sum();

        let quick_actions = StandardsQuickActions {
            fx_accounts_count: fx_prev.accounts_revalued,
            estimated_fx_revaluation_diff_irt: fx_prev.net_effect_irt,
            estimated_severance_total_irt: sev_prev.target_reserve_irt,
            recorded_severance_reserve_irt: sev_prev.previous_reserve_irt,
            estimated_severance_gap_irt: sev_gap,
            estimated_tax_base_irt: est_tax_base,
            estimated_tax_provision_25pct_irt: est_tax_25,
            recorded_tax_provision_irt: bs.income_tax_payable_irt,
            lcnrv_affected_products_count: lcnrv_prev.affected_items.len(),
            estimated_lcnrv_writedown_irt: lcnrv_gap,
            active_contracts_count: contracts.iter().filter(|c| c.status == "active").count(),
            pending_contract_liability_irt: round_money(pending_contract_liab, "IRT"),
            current_legal_reserve_irt: bs.legal_reserve_irt,
            legal_reserve_cap_irt: legal_cap,
        };

        // =========================================================================
        // STANDARD 44 (IFRS 16 — LEASES, EFFECTIVE 1405): ROU ASSET (1550) / LEASE LIABILITY (2320)
        // =========================================================================

        // Complete, Audit-Organization-of-Iran (audit.org.ir) verified registry of ALL 44 Official Iranian National Accounting Standards (1 to 44)!
        let defs: Vec<(u32, &str, &str, &str, bool, Vec<&str>, String, String)> = vec![
            (1, "نحوه ارائه صورت‌های مالی", "تجدیدنظرشده ۱۳۹۷", "presentation", true, vec!["1010", "1510", "2100", "2310", "3100", "3150", "3200"],
             if tb.is_balanced && bs.equation_balanced { "compliant".into() } else { "action_recommended".into() },
             "صورت وضعیت مالی طبقه‌بندی‌شده (جاری/غیرجاری)، صورت سود و زیان چندمرحله‌ای، حقوق مالکانه (شامل ادغام استانداردهای ۶ و ۱۴) فعال و تراز است.".into()),
            (2, "صورت جریان‌های نقدی", "تجدیدنظرشده ۱۳۹۷", "presentation", true, vec!["1010", "1020"],
             "compliant".into(),
             "صورت جریان وجوه نقد ۳بخشی (عملیاتی، سرمایه‌گذاری، تأمین مالی) منطبق با تجدیدنظر ۱۳۹۷ سازمان حسابرسی فعال است.".into()),
            (3, "درآمد عملیاتی", "کنار گذاشته شده — جایگزین با ۴۳ (۱۴۰۴)", "revenue_inventory", false, vec!["4100"],
             "superseded".into(),
             "از ابتدای سال مالی ۱۴۰۴ کنار گذاشته شد و به‌طور کامل با استاندارد حسابداری شماره ۴۳ (IFRS 15) جایگزین گردید.".into()),
            (4, "ذخایر، بدهی‌های احتمالی و دارایی‌های احتمالی", "تجدیدنظرشده ۱۳۸۴", "payroll_tax_equity", true, vec!["2210", "2310", "1390"],
             "compliant".into(),
             "شناخت ذخایر قانونی، سنوات، مالیات و کاهش ارزش و کنترل تراز اسناد ذخایر پشتیبانی می‌شود.".into()),
            (5, "رویدادهای بعد از تاریخ ترازنامه", "تجدیدنظرشده ۱۳۸۴", "presentation", true, vec![],
             if integ.fiscal_lock_date.is_some() { "compliant".into() } else { "action_recommended".into() },
             if integ.fiscal_lock_date.is_some() {
                 "قفل دوره مالی فعال است و رویدادهای پس از تاریخ ترازنامه به‌صورت شفاف در دوره بعد ثبت می‌شوند.".into()
             } else {
                 "پیشنهاد می‌شود پس از پایان دوره مالی، تاریخ قفل دوره را فعال کنید تا رویدادهای پس از ترازنامه تفکیک شوند.".into()
             }),
            (6, "گزارش عملکرد مالی", "کنار گذاشته شده — ادغام در استاندارد ۱", "presentation", false, vec!["3200"],
             "superseded".into(),
             "طبق اصلاحات ۱۳۹۷/۱۳۹۸ سازمان حسابرسی کنار گذاشته شد و الزامات آن (صورت سود و زیان جامع و تغییرات حقوق مالکانه) در استاندارد ۱ ادغام گردید.".into()),
            (7, "حسابداری مخارج تحقیق و توسعه", "حذف‌شده — ادغام در استاندارد ۱۷", "assets_fx", false, vec!["1610"],
             "superseded".into(),
             "کنار گذاشته شد و ضوابط شناخت مخارج تحقیق و توسعه به‌طور کامل در استاندارد حسابداری شماره ۱۷ (دارایی‌های نامشهود) ادغام گردید.".into()),
            (8, "حسابداری موجودی مواد و کالا", "مصوب سازمان حسابرسی", "revenue_inventory", is_biz || is_corp, vec!["1300", "1390", "5100", "6450"],
             if lcnrv_gap <= 1.0 { "compliant".into() } else { "action_recommended".into() },
             if lcnrv_gap <= 1.0 {
                 "ارزشیابی موجودی به روش میانگین موزون (WAC) و آزمون اقل بهای تمام‌شده و خالص ارزش فروش (LCNRV) منطبق و بدون کسری است.".into()
             } else {
                 format!("{} قلم کالا بهای تمام‌شده بالاتر از خالص ارزش فروش دارد؛ ثبت ذخیره کاهش ارزش ({:.0} تومان) توصیه می‌شود.", lcnrv_prev.affected_items.len(), lcnrv_gap)
             }),
            (9, "حسابداری پیمان‌های بلندمدت", "کنار گذاشته شده — جایگزین با ۴۳ (۱۴۰۴)", "revenue_inventory", false, vec!["2160", "4100"],
             "superseded".into(),
             "از ابتدای ۱۴۰۴ کنار گذاشته شد و شناسایی درآمد پیمان‌های بلندمدت تحت مدل ۵مرحله‌ای استاندارد ۴۳ انجام می‌شود.".into()),
            (10, "حسابداری کمک‌های بلاعوض دولت", "مصوب سازمان حسابرسی", "specialized", false, vec!["4300"],
             "specialized_manual_gl".into(),
             "در صورت دریافت کمک بلاعوض دولتی، از طریق سند دستی دوطرفه (`1010` / `4300`) قابل ثبت و افشا است.".into()),
            (11, "دارایی‌های ثابت مشهود", "تجدیدنظرشده ۱۳۸۶", "assets_fx", is_corp, vec!["1510", "1590", "6400"],
             "compliant".into(),
             "دفتر اموال، محاسبه استهلاک خط مستقیم و نزولی، و ثبت خودکار و Idempotent سند استهلاک ماهانه (`6400`/`1590`) فعال است.".into()),
            (12, "افشای اطلاعات اشخاص وابسته", "تجدیدنظرشده ۱۳۸۶", "presentation", is_corp, vec!["1200", "2100"],
             "compliant".into(),
             "تفکیک اشخاص حقوقی و سهامداران با شناسه ملی و کد اقتصادی در معاملات فصلی و دفتر معین اشخاص فعال است.".into()),
            (13, "حسابداری مخارج تأمین مالی", "مصوب سازمان حسابرسی", "specialized", false, vec!["6210", "6200"],
             "specialized_manual_gl".into(),
             "سرفصل اختصاصی هزینه مالی و بهره تسهیلات (`6210`) و کارمزد بانکی (`6200`) در دفتر کل تعریف و فعال است.".into()),
            (14, "نحوه ارائه دارایی‌های جاری و بدهی‌های جاری", "کنار گذاشته شده — ادغام در استاندارد ۱", "presentation", false, vec!["1010", "2100"],
             "superseded".into(),
             "کنار گذاشته شد و ضوابط طبقه‌بندی دارایی‌های جاری/غیرجاری و بدهی‌های جاری/غیرجاری در استاندارد شماره ۱ (تجدیدنظرشده ۱۳۹۷) ادغام گردید.".into()),
            (15, "حسابداری سرمایه‌گذاری‌ها", "مصوب سازمان حسابرسی", "assets_fx", is_corp, vec!["1110", "4300"],
             "compliant".into(),
             "نگهداری دارایی‌های سرمایه‌ای/طلا و شناسایی سود و زیان سرمایه‌گذاری در سرفصل‌های `1110` و `4300` پشتیبانی می‌شود.".into()),
            (16, "آثار تغییر در نرخ ارز", "تجدیدنظرشده ۱۴۰۰", "assets_fx", true, vec!["1110", "4310", "6420"],
             if fx_prev.net_effect_irt.abs() <= 1.0 { "compliant".into() } else { "action_recommended".into() },
             if fx_prev.net_effect_irt.abs() <= 1.0 {
                 "حساب‌های ارزی با نرخ روز تطبیق دارند و موتور تسعیر پایان دوره (`4310` سود / `6420` زیان تسعیر) فعال است.".into()
             } else {
                 format!("تفاوت تسعیر ارز شناسایی‌نشده به مبلغ خالص {:.0} تومان برای {} حساب وجود دارد؛ اجرای تسعیر پایان دوره توصیه می‌شود.", fx_prev.net_effect_irt, fx_prev.accounts_revalued)
             }),
            (17, "دارایی‌های نامشهود", "تجدیدنظرشده ۱۳۸۶", "assets_fx", is_corp, vec!["1610", "1690", "6400"],
             "compliant".into(),
             "سرفصل‌های دارایی نامشهود (`1610` نرم‌افزار، مجوزها و توسعه) و استهلاک انباشته آن (`1690`) در دفتر کل فعال است.".into()),
            (18, "صورت‌های مالی جداگانه", "تجدیدنظرشده ۱۳۹۸ (معادل IAS 27)", "specialized", false, vec![],
             "specialized_manual_gl".into(),
             "مختص ارائه صورت‌های مالی جداگانه شرکت‌های اصلی دارای سرمایه‌گذاری در واحدهای فرعی یا وابسته.".into()),
            (19, "ترکیب‌های تجاری (قبلی)", "کنار گذاشته شده — جایگزین با ۳۸", "specialized", false, vec![],
             "superseded".into(),
             "از ابتدای سال ۱۴۰۰ کنار گذاشته شد و به‌طور کامل با استاندارد حسابداری شماره ۳۸ (معادل IFRS 3) جایگزین گردید.".into()),
            (20, "سرمایه‌گذاری در واحدهای تجاری وابسته و مشارکت‌های خاص", "تجدیدنظرشده ۱۳۹۸ (معادل IAS 28)", "specialized", false, vec![],
             "specialized_manual_gl".into(),
             "مختص سرمایه‌گذاری با نفوذ قابل ملاحظه (روش ارزش ویژه) و مشارکت‌های خاص.".into()),
            (21, "حسابداری اجاره‌ها (قبلی)", "کنار گذاشته شده — جایگزین با ۴۴ (۱۴۰۵)", "assets_fx", false, vec!["1550", "2320"],
             "superseded".into(),
             "از ابتدای سال ۱۴۰۵ کنار گذاشته شد و به‌طور کامل با استاندارد حسابداری شماره ۴۴ (اجاره‌ها — معادل IFRS 16) جایگزین گردید.".into()),
            (22, "گزارشگری مالی میان‌دوره‌ای", "تجدیدنظرشده ۱۴۰۰", "presentation", is_corp, vec![],
             "compliant".into(),
             "تهیه گزارش‌های میان‌دوره‌ای (ماهانه، فصلی و بازه دلخواه شمسی) برای سود و زیان، جریان نقدی و معاملات فصلی فعال است.".into()),
            (23, "حسابداری مشارکت‌های خاص (قبلی)", "کنار گذاشته شده — جایگزین با ۴۰", "specialized", false, vec![],
             "superseded".into(),
             "از ابتدای سال ۱۴۰۰ کنار گذاشته شد و به‌طور کامل با استاندارد حسابداری شماره ۴۰ (مشارکت‌ها — معادل IFRS 11) جایگزین گردید.".into()),
            (24, "گزارشگری مالی واحدهای تجاری در مرحله قبل از بهره‌برداری", "مصوب سازمان حسابرسی", "specialized", false, vec![],
             "specialized_manual_gl".into(),
             "مختص شرکت‌های تازه‌تأسیس در مرحله پیش از آغاز فعالیت تجاری اصلی.".into()),
            (25, "گزارشگری برحسب قسمت‌های مختلف", "مصوب سازمان حسابرسی", "presentation", is_corp, vec!["6100", "6300"],
             "compliant".into(),
             "گزارش سود و زیان و انحراف بودجه به تفکیک مراکز هزینه و دپارتمان‌ها (Segment Reporting) به‌طور زنده فعال است.".into()),
            (26, "فعالیت‌های کشاورزی", "مصوب سازمان حسابرسی", "specialized", false, vec![],
             "specialized_manual_gl".into(),
             "مختص واحدهای فعال در حوزه کشاورزی، دامپروری و دارایی‌های زیستی.".into()),
            (27, "طرح‌های مزایای بازنشستگی", "مصوب سازمان حسابرسی", "specialized", false, vec![],
             "specialized_manual_gl".into(),
             "مختص گزارشگری صندوق‌ها و طرح‌های بازنشستگی (بیمه تأمین اجتماعی ۷٪ و ۲۳٪ شرکت‌ها در ماژول حقوق و دستمزد فعال است).".into()),
            (28, "فعالیت‌های بیمه عمومی", "مصوب سازمان حسابرسی", "specialized", false, vec![],
             "specialized_manual_gl".into(),
             "مختص شرکت‌های بیمه‌گر و مؤسسات بیمه عمومی.".into()),
            (29, "فعالیت‌های ساخت املاک", "کنار گذاشته شده — جایگزین با ۴۳ (۱۴۰۴)", "revenue_inventory", false, vec!["2160", "4100"],
             "superseded".into(),
             "از ابتدای ۱۴۰۴ کنار گذاشته شد و شناسایی درآمد ساخت املاک نیز تحت مدل ۵مرحله‌ای استاندارد ۴۳ انجام می‌شود.".into()),
            (30, "سود هر سهم (EPS)", "مصوب سازمان حسابرسی", "payroll_tax_equity", is_corp, vec!["3100", "3200"],
             if bs.paid_in_capital_irt >= 100.0 { "compliant".into() } else { "action_recommended".into() },
             if let Some(eps) = pnl.eps_irt {
                 format!("سود هر سهم پایه (ارزش اسمی ۱۰۰ تومان / ۱٬۰۰۰ ریال) به‌صورت زنده محاسبه شد: {:.2} تومان.", eps)
             } else {
                 "برای محاسبه خودکار سود هر سهم (EPS)، سرمایه ثبت‌شده سهامداران را وارد کنید.".into()
             }),
            (31, "دارایی‌های غیرجاری نگهداری‌شده برای فروش و عملیات متوقف‌شده", "مصوب سازمان حسابرسی", "specialized", false, vec!["1510"],
             "specialized_manual_gl".into(),
             "در صورت تصمیم به واگذاری اموال ثابت، عملیات خروج/واگذاری در دفتر اموال و ثبت سند تفکیکی فراهم است.".into()),
            (32, "کاهش ارزش دارایی‌ها", "مصوب سازمان حسابرسی", "assets_fx", is_corp, vec!["6450", "1590", "1390"],
             "compliant".into(),
             "سرفصل زیان کاهش ارزش (`6450`) و ذخیره کاهش ارزش در دفتر کل و صورت سود و زیان پشتیبانی می‌شود.".into()),
            (33, "مزایای بازنشستگی کارکنان (و ذخیره سنوات پایان خدمت)", "معادل IAS 19", "payroll_tax_equity", is_corp, vec!["6300", "6310", "6320", "2310"],
             if sev_gap <= 1.0 { "compliant".into() } else { "action_recommended".into() },
             if sev_gap <= 1.0 {
                 "ذخیره مزایای پایان خدمت / سنوات پرسنل (`2310` — بدهی غیرجاری) متناسب با سابقه خدمت و حقوق پایه به‌روز است.".into()
             } else {
                 format!("کسری ذخیره سنوات خدمت کارکنان معادل {:.0} تومان محاسبه شد؛ ثبت سند تعدیل استاندارد ۳۳ توصیه می‌شود.", sev_gap)
             }),
            (34, "رویه‌های حسابداری، تغییر در برآوردهای حسابداری و اشتباهات", "مصوب سازمان حسابرسی", "presentation", true, vec![],
             if integ.overall_ok { "compliant".into() } else { "action_recommended".into() },
             "ممنوعیت حذف اسناد خودکار، ثبت اسناد اصلاحی دوطرفه، قفل دوره مالی و گزارش ممیزی کامل (Audit Log) فعال است.".into()),
            (35, "مالیات بر درآمد", "مصوب سازمان حسابرسی", "payroll_tax_equity", is_corp || is_biz, vec!["6500", "2210", "2140", "2200"],
             if !is_corp || est_tax_25 <= 1.0 || bs.income_tax_payable_irt + 1.0 >= est_tax_25 { "compliant".into() } else { "action_recommended".into() },
             if !is_corp {
                 "تفکیک مالیات بر ارزش افزوده (بدهی دولت `2200`) از درآمد و گزارش مالیات فصلی فعال است.".into()
             } else if est_tax_25 <= 1.0 || bs.income_tax_payable_irt + 1.0 >= est_tax_25 {
                 "ذخیره مالیات عملکرد شرکت (۲۵٪ ماده ۱۰۵ — `2210`) و مالیات حقوق (`2140`) منطبق است.".into()
             } else {
                 format!("سود قبل از مالیات مثبت است؛ ذخیره مالیات ۲۵٪ پیشنهادی ({:.0} تومان) هنوز کامل ثبت نشده است.", est_tax_25 - bs.income_tax_payable_irt)
             }),
            (36, "ابزارهای مالی: ارائه", "مصوب سازمان حسابرسی", "specialized", false, vec!["1110", "2150"],
             "specialized_manual_gl".into(),
             "تفکیک دارایی‌های مالی، بدهی‌های مالی (چک‌های صیادی `2150`) و ابزارهای حقوق مالکانه رعایت شده است.".into()),
            (37, "ابزارهای مالی: افشا", "مصوب سازمان حسابرسی", "specialized", false, vec!["1110", "1200", "2150"],
             "specialized_manual_gl".into(),
             "افشای سررسید چک‌ها، سقف اعتبار مشتریان (ریسک اعتباری) و ریسک ارزی در گزارش‌ها فراهم است.".into()),
            (38, "ترکیب‌های تجاری", "مصوب ۱۳۹۸ (معادل IFRS 3 — جایگزین ۱۹)", "specialized", false, vec![],
             "specialized_manual_gl".into(),
             "مختص ادغام و تحصیل واحدهای تجاری؛ جایگزین استاندارد ۱۹ از ابتدای سال ۱۴۰۰.".into()),
            (39, "صورت‌های مالی تلفیقی", "مصوب ۱۳۹۸ (معادل IFRS 10)", "specialized", false, vec![],
             "specialized_manual_gl".into(),
             "مختص هلدینگ‌ها و گروه‌های شرکتی دارای واحد تجاری فرعی (لازم‌الاجرا از ۱۴۰۰).".into()),
            (40, "مشارکت‌ها", "مصوب ۱۳۹۸ (معادل IFRS 11 — جایگزین ۲۳)", "specialized", false, vec![],
             "specialized_manual_gl".into(),
             "مختص عملیات مشترک و مشارکت‌های خاص؛ جایگزین استاندارد ۲۳ از ابتدای سال ۱۴۰۰.".into()),
            (41, "افشای منافع در واحدهای تجاری دیگر", "مصوب ۱۳۹۸ (معادل IFRS 12)", "specialized", false, vec![],
             "specialized_manual_gl".into(),
             "مختص افشای منافع در واحدهای فرعی، وابسته و مشارکت‌ها (لازم‌الاجرا از ۱۴۰۰).".into()),
            (42, "اندازه‌گیری ارزش منصفانه", "مصوب ۱۳۹۹ (معادل IFRS 13)", "assets_fx", is_corp, vec!["1110", "1300"],
             "compliant".into(),
             "ارزشیابی دارایی‌های ارزی و طلا با نرخ بازار روز (سطح ۱ ارزش منصفانه) و مقایسه با ارزش دفتری فعال است.".into()),
            (43, "درآمد عملیاتی حاصل از قرارداد با مشتریان", "لازم‌الاجرا از ۱۴۰۴ (معادل IFRS 15 — جایگزین ۳، ۹ و ۲۹)", "revenue_inventory", true, vec!["2160", "4100", "4200"],
             "compliant".into(),
             if is_corp {
                 format!("مدل ۵مرحله‌ای استاندارد ۴۳ (تعریف قرارداد، تفکیک تعهدات عملکردی، پیش‌دریافت در ۲۱۶۰ و شناسایی درآمد هنگام تحقق) فعال است ({} قرارداد فعال).", quick_actions.active_contracts_count)
             } else {
                 "شناسایی درآمد خالص پس از کسر تخفیفات و برگشت از فروش (`4200`) و جداسازی ارزش افزوده (`2200`) به‌طور خودکار رعایت می‌شود.".into()
             }),
            (44, "اجاره‌ها", "لازم‌الاجرا از ۱۴۰۵ (معادل IFRS 16 — جایگزین ۲۱)", "assets_fx", is_corp, vec!["1550", "1559", "2320", "6210"],
             "compliant".into(),
             "پشتیبانی از شناسایی دارایی حق استفاده (`1550` ROU Asset) و بدهی اجاره (`2320` Lease Liability) به ارزش فعلی اقساط اجاره (PV) و هزینه مالی (`6210`) فعال است.".into()),
        ];

        let mut standards: Vec<IranianStandardItem> = defs
            .into_iter()
            .map(|(number, title, rev, cat, applies, gls, status, detail)| IranianStandardItem {
                number,
                title_fa: title.into(),
                revision_fa: rev.into(),
                category: cat.into(),
                status,
                applies_to_edition: applies,
                gl_codes: gls.into_iter().map(String::from).collect(),
                detail_fa: detail,
            })
            .collect();

        // For Business edition, return ONLY the clean subset of relevant commercial/SME standards so Business is never bloated!
        if is_biz {
            standards.retain(|s| s.applies_to_edition || matches!(s.number, 1 | 2 | 4 | 5 | 8 | 16 | 34 | 35 | 43));
        }

        let applicable: Vec<&IranianStandardItem> = standards.iter().filter(|s| s.applies_to_edition).collect();
        let applicable_count = applicable.len();
        let compliant_count = applicable.iter().filter(|s| s.status == "compliant").count();
        let action_recommended_count = applicable.iter().filter(|s| s.status == "action_recommended").count();
        let superseded_count = standards.iter().filter(|s| s.status == "superseded").count();
        let specialized_count = standards.iter().filter(|s| s.status == "specialized_manual_gl").count();
        let compliance_percent = if applicable_count > 0 {
            ((compliant_count as f64 / applicable_count as f64) * 1000.0).round() / 10.0
        } else {
            100.0
        };

        let effective_note_fa = if is_corp {
            "منطبق با مجموعه رسمی ۴۴ استاندارد حسابداری ایران (سازمان حسابرسی — audit.org.ir)، شامل استاندارد ۴۳ (از ۱۴۰۴) و استاندارد ۴۴ اجاره‌ها (از ۱۴۰۵)، ماده ۱۴۰ قانون تجارت و ماده ۱۰۵ ق.م.م".into()
        } else {
            "منطبق با استانداردهای کلیدی بازرگانی ایران (۱، ۲، ۸، ۱۶، ۳۴، ۳۵ و ۴۳) — بدون پیچیدگی‌های غیرضروری شرکت‌های سهامی".into()
        };

        Ok(IranianStandardsReport {
            edition: edition.as_str().to_string(),
            checked_at_jalali: today_jalali().format_slash(),
            total_official_standards: 44,
            applicable_count,
            compliant_count,
            action_recommended_count,
            superseded_count,
            specialized_count,
            compliance_percent,
            effective_note_fa,
            quick_actions,
            standards,
        })
    }

    /// Standard 44 (IFRS 16 — Leases, effective 1405): Computes Present Value of lease payments
    /// PV = PMT * (1 - (1 + r)^(-n)) / r and posts balanced journal Dr 1550 (ROU Asset) / Cr 2320 (Lease Liability).
    pub fn recognize_lease_rou_asset(
        &self,
        input: RecognizeLeaseInput,
        actor: &ActorContext,
    ) -> CoreResult<LeaseRecognitionResult> {
        if input.title.trim().is_empty() || input.monthly_rent_irt <= 0.0 || input.term_months < 1 {
            return Err(CoreError::Validation("عنوان قرارداد اجاره، اجاره ماهانه مثبت و مدت اجاره (ماه) الزامی است".into()));
        }
        let sdate = Self::resolve_date_pub(input.start_date.as_deref());
        self.ensure_period_unlocked(&sdate)?;
        let n = input.term_months.clamp(1, 360);
        let annual_r = input.annual_discount_rate_pct.clamp(0.0, 100.0);
        let monthly_r = (annual_r / 100.0) / 12.0;
        let pv = if monthly_r > 1e-9 {
            input.monthly_rent_irt * (1.0 - (1.0 + monthly_r).powi(-n)) / monthly_r
        } else {
            input.monthly_rent_irt * (n as f64)
        };
        let pv = round_money(pv, "IRT");
        let monthly_depr = round_money(pv / (n as f64), "IRT");

        let jid = {
            let mut conn = self.lock_conn()?;
            seed_gl_accounts(&conn)?;
            let tx = conn.transaction()?;
            let jid = post_journal_entry_conn(
                &tx,
                &sdate,
                &format!("شناخت دارایی حق استفاده و بدهی اجاره — {} (استاندارد ۴۴ / IFRS 16)", input.title.trim()),
                "lease_std44",
                Some("std44_lease"),
                &actor.actor_name,
                vec![
                    CreateJournalLineInput {
                        gl_code: "1550".into(),
                        account_id: None,
                        party_id: None,
                        cost_center_id: input.cost_center_id.clone(),
                        description: format!("دارایی حق استفاده (ROU Asset) — {} ({} ماه)", input.title.trim(), n),
                        debit_irt: pv,
                        credit_irt: 0.0,
                    },
                    CreateJournalLineInput {
                        gl_code: "2320".into(),
                        account_id: None,
                        party_id: None,
                        cost_center_id: input.cost_center_id.clone(),
                        description: format!("بدهی اجاره به ارزش فعلی (نرخ تنزیل {:.1}٪ سالانه)", annual_r),
                        debit_irt: 0.0,
                        credit_irt: pv,
                    },
                ],
            )?;
            Self::write_audit_pub(
                &tx,
                actor,
                "standards.lease_recognized",
                "journal_entry",
                Some(&jid),
                &format!("شناخت قرارداد اجاره استاندارد ۴۴ «{}» به ارزش فعلی {:.0} تومان", input.title.trim(), pv),
                None,
            )?;
            tx.commit()?;
            jid
        };

        let res = LeaseRecognitionResult {
            title: input.title.trim().to_string(),
            jalali_start_date: iso_to_jalali_str(&sdate),
            start_date: sdate,
            monthly_rent_irt: round_money(input.monthly_rent_irt, "IRT"),
            term_months: n,
            annual_discount_rate_pct: annual_r,
            present_value_irt: pv,
            monthly_rou_depreciation_irt: monthly_depr,
            journal_entry_id: jid,
        };
        self.emit("journal.created", format!("قرارداد اجاره «{}» طبق استاندارد ۴۴ ثبت شد", res.title), &actor.actor_name, json!(res));
        Ok(res)
    }

    /// Standard 44 (IFRS 16) Full Month-by-Month ROU Asset & Lease Liability Amortization Schedule
    pub fn calculate_std44_lease_schedule(&self, input: LeaseScheduleInput) -> CoreResult<LeaseScheduleReport> {
        if input.asset_title.trim().is_empty() || input.monthly_payment_irt <= 0.0 || input.term_months == 0 {
            return Err(CoreError::Validation("عنوان اجاره، مبلغ قسط ماهانه مثبت و مدت قرارداد الزامی است".into()));
        }
        let n = input.term_months.clamp(1, 360);
        let monthly_r = (input.annual_discount_rate_pct.clamp(0.0, 100.0) / 100.0) / 12.0;
        let pv = if monthly_r > 1e-9 {
            input.monthly_payment_irt * (1.0 - (1.0 + monthly_r).powi(-(n as i32))) / monthly_r
        } else {
            input.monthly_payment_irt * (n as f64)
        };
        let initial_pv = round_money(pv, "IRT");
        let monthly_rou_amort = round_money(initial_pv / (n as f64), "IRT");

        let mut rows = Vec::with_capacity(n as usize);
        let mut liab = initial_pv;
        let mut rou_nbv = initial_pv;
        let mut total_payments = 0.0;
        let mut total_interest = 0.0;

        for m in 1..=n {
            let opening_liab = round_money(liab, "IRT");
            let mut interest = round_money(opening_liab * monthly_r, "IRT");
            let payment = round_money(input.monthly_payment_irt, "IRT");
            let (principal, closing_liab) = if m == n {
                // Final month settles remaining liability cleanly to 0
                interest = round_money((payment - opening_liab).max(0.0), "IRT");
                (opening_liab, 0.0)
            } else {
                let p = round_money(payment - interest, "IRT");
                (p, round_money((opening_liab - p).max(0.0), "IRT"))
            };
            let amort = if m == n { rou_nbv } else { monthly_rou_amort.min(rou_nbv) };
            rou_nbv = round_money((rou_nbv - amort).max(0.0), "IRT");
            liab = closing_liab;
            total_payments += payment;
            total_interest += interest;
            rows.push(LeaseScheduleRow {
                month: m,
                opening_liability_irt: opening_liab,
                interest_irt: interest,
                payment_irt: payment,
                principal_irt: principal,
                closing_liability_irt: closing_liab,
                rou_amortization_irt: round_money(amort, "IRT"),
                closing_rou_nbv_irt: rou_nbv,
            });
        }

        Ok(LeaseScheduleReport {
            asset_title: input.asset_title.trim().to_string(),
            initial_rou_and_liability_irt: initial_pv,
            total_payments_irt: round_money(total_payments, "IRT"),
            total_interest_irt: round_money(total_interest, "IRT"),
            monthly_rou_amortization_irt: monthly_rou_amort,
            rows,
        })
    }

    /// Standard 32 (Impairment of Assets): Recoverable Amount = max(FV less costs to sell, Value in Use)
    pub fn test_asset_impairment_std32(
        &self,
        input: AssetImpairmentInput,
        actor: &ActorContext,
    ) -> CoreResult<AssetImpairmentResult> {
        let (name, cost, acc_depr) = {
            let conn = self.lock_conn()?;
            conn.query_row(
                "SELECT name, purchase_cost_irt, accumulated_depreciation_irt FROM fixed_assets WHERE id = ?1",
                params![input.asset_id],
                |r| Ok((r.get::<_, String>(0)?, r.get::<_, f64>(1)?, r.get::<_, f64>(2)?)),
            )
            .map_err(|_| CoreError::NotFound(format!("دارایی ثابت '{}' یافت نشد", input.asset_id)))?
        };

        let carrying = round_money((cost - acc_depr).max(0.0), "IRT");
        let recoverable = round_money(input.fair_value_less_disposal_irt.max(input.value_in_use_irt).max(0.0), "IRT");
        let loss = round_money((carrying - recoverable).max(0.0), "IRT");
        let impaired = loss > 0.5;
        let mut jid_out = None;

        if impaired && input.post_voucher.unwrap_or(false) {
            let today = today_iso();
            self.ensure_period_unlocked(&today)?;
            let mut conn = self.lock_conn()?;
            seed_gl_accounts(&conn)?;
            let tx = conn.transaction()?;
            let jid = post_journal_entry_conn(
                &tx,
                &today,
                &format!("شناسایی زیان کاهش ارزش دارایی ثابت «{}» (استاندارد ۳۲)", name),
                "adjustment",
                Some(&input.asset_id),
                &actor.actor_name,
                vec![
                    CreateJournalLineInput {
                        gl_code: "6450".into(),
                        account_id: None,
                        party_id: None,
                        cost_center_id: None,
                        description: format!("زیان کاهش ارزش «{}» (استاندارد ۳۲)", name),
                        debit_irt: loss,
                        credit_irt: 0.0,
                    },
                    CreateJournalLineInput {
                        gl_code: "1590".into(),
                        account_id: None,
                        party_id: None,
                        cost_center_id: None,
                        description: format!("ذخیره / استهلاک انباشته کاهش ارزش «{}»", name),
                        debit_irt: 0.0,
                        credit_irt: loss,
                    },
                ],
            )?;
            tx.execute(
                "UPDATE fixed_assets SET accumulated_depreciation_irt = accumulated_depreciation_irt + ?1 WHERE id = ?2",
                params![loss, input.asset_id],
            )?;
            Self::write_audit_pub(
                &tx,
                actor,
                "standards.asset_impairment_std32",
                "fixed_asset",
                Some(&input.asset_id),
                &format!("ثبت زیان کاهش ارزش استاندارد ۳۲ «{}» به مبلغ {:.0} تومان", name, loss),
                None,
            )?;
            tx.commit()?;
            jid_out = Some(jid);
            self.emit("asset.updated", format!("سند کاهش ارزش «{}» ثبت شد", name), &actor.actor_name, json!({ "asset_id": input.asset_id, "loss_irt": loss }));
        }

        Ok(AssetImpairmentResult {
            asset_id: input.asset_id,
            asset_name: name,
            carrying_amount_irt: carrying,
            recoverable_amount_irt: recoverable,
            impairment_loss_irt: loss,
            impaired,
            journal_entry_id: jid_out,
        })
    }

    /// Iranian 1400 VAT Act Art. 8 Pro-Rata Input VAT Return & Optional Closing Journal Voucher
    pub fn compute_vat_pro_rata_return(
        &self,
        input: VatReturnInput,
        actor: &ActorContext,
    ) -> CoreResult<VatReturnReport> {
        let j = today_jalali();
        let q_start_month = match j.month {
            1..=3 => 1,
            4..=6 => 4,
            7..=9 => 7,
            _ => 10,
        };
        let q_end_month = q_start_month + 2;
        let (def_start, _) = jalali_month_bounds(j.year, q_start_month);
        let (_, def_end) = jalali_month_bounds(j.year, q_end_month);

        let start = input
            .from_date
            .as_deref()
            .filter(|s| !s.trim().is_empty())
            .map(|d| Self::resolve_date_pub(Some(d)))
            .unwrap_or(def_start);
        let end = input
            .to_date
            .as_deref()
            .filter(|s| !s.trim().is_empty())
            .map(|d| Self::resolve_date_pub(Some(d)))
            .unwrap_or(def_end);

        let (taxable_sales, output_vat, total_input_vat) = {
            let conn = self.lock_conn()?;
            let s_sales: f64 = conn.query_row(
                "SELECT COALESCE(SUM(subtotal - discount), 0) FROM business_invoices WHERE kind = 'sale' AND issue_date >= ?1 AND issue_date <= ?2",
                params![start, end],
                |r| r.get(0),
            )?;
            let out_v: f64 = conn.query_row(
                "SELECT COALESCE(SUM(CASE WHEN kind = 'sale' THEN vat_amount WHEN kind = 'sale_return' THEN -vat_amount ELSE 0 END), 0)
                 FROM business_invoices WHERE issue_date >= ?1 AND issue_date <= ?2",
                params![start, end],
                |r| r.get(0),
            )?;
            let in_v: f64 = conn.query_row(
                "SELECT COALESCE(SUM(CASE WHEN kind = 'purchase' THEN vat_amount WHEN kind = 'purchase_return' THEN -vat_amount ELSE 0 END), 0)
                 FROM business_invoices WHERE issue_date >= ?1 AND issue_date <= ?2",
                params![start, end],
                |r| r.get(0),
            )?;
            (
                round_money(s_sales.max(0.0), "IRT"),
                round_money(out_v.max(0.0), "IRT"),
                round_money(in_v.max(0.0), "IRT"),
            )
        };

        let exempt_sales = round_money(input.exempt_sales_irt.unwrap_or(0.0).max(0.0), "IRT");
        let denom = taxable_sales + exempt_sales;
        let ratio = if denom > 0.0 {
            (taxable_sales / denom).clamp(0.0, 1.0)
        } else {
            1.0
        };
        let deductible_input = round_money(total_input_vat * ratio, "IRT");
        let non_deductible_input = round_money((total_input_vat - deductible_input).max(0.0), "IRT");
        let prior_credit = round_money(input.prior_credit_irt.unwrap_or(0.0).max(0.0), "IRT");
        let raw_net = output_vat - deductible_input - prior_credit;
        let net_payable = round_money(raw_net.max(0.0), "IRT");
        let carry_forward = round_money((-raw_net).max(0.0), "IRT");

        let mut jid_out = None;
        if input.post_closing_voucher.unwrap_or(false) && (net_payable > 1.0 || non_deductible_input > 1.0) {
            let today = today_iso();
            self.ensure_period_unlocked(&today)?;
            let mut conn = self.lock_conn()?;
            seed_gl_accounts(&conn)?;
            let tx = conn.transaction()?;
            let mut lines = Vec::new();
            if net_payable > 1.0 {
                lines.push(CreateJournalLineInput {
                    gl_code: "2200".into(),
                    account_id: None,
                    party_id: None,
                    cost_center_id: None,
                    description: "بستن و پرداخت مالیات بر ارزش افزوده فصلی".into(),
                    debit_irt: net_payable,
                    credit_irt: 0.0,
                });
                lines.push(CreateJournalLineInput {
                    gl_code: "1010".into(),
                    account_id: None,
                    party_id: None,
                    cost_center_id: None,
                    description: "پرداخت خالص ارزش افزوده دوره".into(),
                    debit_irt: 0.0,
                    credit_irt: net_payable,
                });
            }
            if non_deductible_input > 1.0 {
                lines.push(CreateJournalLineInput {
                    gl_code: "6200".into(),
                    account_id: None,
                    party_id: None,
                    cost_center_id: None,
                    description: "مالیات ارزش افزوده خرید غیرقابل تهاتر (نسبت معاف)".into(),
                    debit_irt: non_deductible_input,
                    credit_irt: 0.0,
                });
                lines.push(CreateJournalLineInput {
                    gl_code: "2200".into(),
                    account_id: None,
                    party_id: None,
                    cost_center_id: None,
                    description: "تعدیل اعتبار ارزش افزوده سهم فروش معاف".into(),
                    debit_irt: 0.0,
                    credit_irt: non_deductible_input,
                });
            }
            if lines.len() >= 2 {
                let jid = post_journal_entry_conn(
                    &tx,
                    &today,
                    "سند بستن و تسهیم مالیات بر ارزش افزوده فصلی (ماده ۸ قانون ۱۴۰۰)",
                    "adjustment",
                    Some("vat_return"),
                    &actor.actor_name,
                    lines,
                )?;
                tx.commit()?;
                jid_out = Some(jid.clone());
                self.emit("journal.created", "سند مالیات بر ارزش افزوده فصلی ثبت شد", &actor.actor_name, json!({ "journal_entry_id": jid }));
            }
        }

        let _ = jalali_to_gregorian(j.year, q_start_month, 1);

        Ok(VatReturnReport {
            from_jalali: iso_to_jalali_str(&start),
            to_jalali: iso_to_jalali_str(&end),
            taxable_sales_irt: taxable_sales,
            exempt_sales_irt: exempt_sales,
            output_vat_irt: output_vat,
            total_input_vat_irt: total_input_vat,
            deductible_ratio_pct: ((ratio * 1000.0).round() / 10.0),
            deductible_input_vat_irt: deductible_input,
            non_deductible_input_vat_irt: non_deductible_input,
            prior_credit_irt: prior_credit,
            net_vat_payable_irt: net_payable,
            carry_forward_credit_irt: carry_forward,
            journal_entry_id: jid_out,
        })
    }
}

#[cfg(test)]
mod v4_standards_tests {
    use super::*;

    #[test]
    fn test_std44_lease_schedule_settles_to_zero() {
        let eng = LedgerEngine::open_in_memory_for_edition(true, AppEdition::Corporate).unwrap();
        let rep = eng
            .calculate_std44_lease_schedule(LeaseScheduleInput {
                asset_title: "دفتر مرکزی".into(),
                monthly_payment_irt: 50_000_000.0,
                term_months: 12,
                annual_discount_rate_pct: 24.0,
                start_date: Some("1405/01/01".into()),
            })
            .unwrap();
        assert_eq!(rep.rows.len(), 12);
        let last = rep.rows.last().unwrap();
        assert_eq!(last.closing_liability_irt, 0.0);
        assert_eq!(last.closing_rou_nbv_irt, 0.0);
    }

    #[test]
    fn test_std32_asset_impairment_posts_balanced_voucher() {
        let eng = LedgerEngine::open_in_memory_for_edition(true, AppEdition::Corporate).unwrap();
        let actor = ActorContext::human();
        let assets = eng.list_fixed_assets().unwrap();
        let target = &assets[0];
        let carrying = (target.purchase_cost_irt - target.accumulated_depreciation_irt).max(0.0);
        let res = eng
            .test_asset_impairment_std32(
                AssetImpairmentInput {
                    asset_id: target.id.clone(),
                    fair_value_less_disposal_irt: carrying * 0.5,
                    value_in_use_irt: carrying * 0.6,
                    post_voucher: Some(true),
                },
                &actor,
            )
            .unwrap();
        assert!(res.impaired);
        assert!(res.impairment_loss_irt > 0.0);
        assert!(res.journal_entry_id.is_some());
        assert!(eng.get_trial_balance().unwrap().is_balanced);
    }

    #[test]
    fn test_vat_pro_rata_return() {
        let eng = LedgerEngine::open_in_memory_for_edition(true, AppEdition::Business).unwrap();
        let actor = ActorContext::human();
        let rep = eng
            .compute_vat_pro_rata_return(
                VatReturnInput {
                    from_date: None,
                    to_date: None,
                    exempt_sales_irt: Some(100_000_000.0),
                    prior_credit_irt: Some(0.0),
                    post_closing_voucher: Some(false),
                },
                &actor,
            )
            .unwrap();
        assert!(rep.deductible_ratio_pct >= 0.0 && rep.deductible_ratio_pct <= 100.0);
    }
}
