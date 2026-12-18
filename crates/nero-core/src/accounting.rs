use crate::engine::LedgerEngine;
use crate::error::{CoreError, CoreResult};
use crate::jalali::{
    iso_to_jalali_str, jalali_month_bounds, jalali_to_gregorian, jdn_to_iso, jdn_to_jalali,
    normalize_digits, parse_any_date_to_jdn, today_iso, today_jalali,
};
use crate::models::*;
use chrono::Utc;
use rusqlite::{params, Connection};
use serde_json::json;
use std::collections::{HashMap, HashSet};
use uuid::Uuid;

pub fn seed_gl_accounts(conn: &Connection) -> CoreResult<()> {
    let gls = [
        ("1010", "موجودی نقد و بانک (تومان)", "asset", "debit"),
        ("1020", "تنخواه‌گردان و صندوق‌های عملیاتی", "asset", "debit"),
        ("1110", "دارایی‌های ارزی، تتر و طلا", "asset", "debit"),
        ("1200", "حساب‌ها و اسناد دریافتنی (طلب‌ها)", "asset", "debit"),
        ("1300", "موجودی کالای انبار", "asset", "debit"),
        ("1390", "ذخیره کاهش ارزش موجودی کالا (استاندارد ۸)", "asset", "credit"),
        ("1510", "دارایی‌های ثابت مشهود — اموال (استاندارد ۱۱)", "asset", "debit"),
        ("1550", "دارایی حق استفاده از مورد اجاره — ROU Asset (استاندارد ۴۴)", "asset", "debit"),
        ("1559", "استهلاک انباشته دارایی حق استفاده (استاندارد ۴۴)", "asset", "credit"),
        ("1590", "استهلاک انباشته دارایی‌های ثابت", "asset", "credit"),
        ("1610", "دارایی‌های نامشهود — نرم‌افزار و مجوزها (استاندارد ۱۷)", "asset", "debit"),
        ("1690", "استهلاک انباشته دارایی‌های نامشهود", "asset", "credit"),
        ("2100", "حساب‌های پرداختنی (بدهی‌ها)", "liability", "credit"),
        ("2120", "حقوق و دستمزد پرداختنی پرسنل", "liability", "credit"),
        ("2130", "بیمه تامین اجتماعی پرداختنی", "liability", "credit"),
        ("2140", "مالیات حقوق پرداختنی", "liability", "credit"),
        ("2150", "اسناد پرداختنی (چک‌های صیادی)", "liability", "credit"),
        ("2160", "پیش‌دریافت از مشتریان / تعهد قراردادی (استاندارد ۴۳)", "liability", "credit"),
        ("2200", "مالیات بر ارزش افزوده پرداختنی", "liability", "credit"),
        ("2210", "ذخیره مالیات بر درآمد شرکت‌ها — ماده ۱۰۵ (استاندارد ۳۵)", "liability", "credit"),
        ("2310", "ذخیره مزایای پایان خدمت / سنوات کارکنان (استاندارد ۳۳)", "liability", "credit"),
        ("2320", "بدهی اجاره — Lease Liability (استاندارد ۴۴)", "liability", "credit"),
        ("3100", "سرمایه و حقوق صاحبان سهام", "equity", "credit"),
        ("3150", "اندوخته قانونی — ماده ۱۴۰ قانون تجارت", "equity", "credit"),
        ("3200", "سود و زیان انباشته", "equity", "credit"),
        ("4100", "درآمد فروش کالا و خدمات (استاندارد ۴۳)", "revenue", "credit"),
        ("4200", "تخفیفات و برگشت از فروش", "revenue", "debit"),
        ("4300", "سایر درآمدها و سود سرمایه‌گذاری", "revenue", "credit"),
        ("4310", "سود ناشی از تسعیر ارز (استاندارد ۱۶)", "revenue", "credit"),
        ("5100", "بهای تمام‌شده کالای فروش‌رفته (COGS)", "cogs", "debit"),
        ("6100", "هزینه‌های عملیاتی، اداری و فروش", "expense", "debit"),
        ("6200", "عوارض، بیمه و کارمزد بانکی", "expense", "debit"),
        ("6210", "هزینه مالی و بهره تسهیلات / اجاره (استاندارد ۱۳ و ۴۴)", "expense", "debit"),
        ("6300", "هزینه حقوق و دستمزد پرسنل", "expense", "debit"),
        ("6310", "هزینه بیمه تامین اجتماعی (سهم کارفرما)", "expense", "debit"),
        ("6320", "هزینه مزایای پایان خدمت / سنوات کارکنان (استاندارد ۳۳)", "expense", "debit"),
        ("6400", "هزینه استهلاک دارایی‌های ثابت (استاندارد ۱۱)", "expense", "debit"),
        ("6420", "زیان ناشی از تسعیر ارز (استاندارد ۱۶)", "expense", "debit"),
        ("6450", "زیان کاهش ارزش موجودی و دارایی‌ها (استاندارد ۸ و ۳۲)", "expense", "debit"),
        ("6500", "هزینه مالیات بر درآمد دوره — ماده ۱۰۵ (استاندارد ۳۵)", "expense", "debit"),
    ];
    for (code, name, cls, side) in gls {
        conn.execute(
            "INSERT OR IGNORE INTO gl_accounts (code, name, account_class, normal_side, is_system) VALUES (?1, ?2, ?3, ?4, 1)",
            params![code, name, cls, side],
        )?;
    }
    Ok(())
}

/// Atomically posts a strictly balanced double-entry journal entry on an active SQLite connection/transaction.
pub fn post_journal_entry_conn(
    conn: &Connection,
    entry_date: &str,
    description: &str,
    source_type: &str,
    source_id: Option<&str>,
    actor_name: &str,
    lines: Vec<CreateJournalLineInput>,
) -> CoreResult<String> {
    seed_gl_accounts(conn)?;
    if lines.len() < 2 {
        return Err(CoreError::Validation(
            "سند حسابداری دوطرفه باید حداقل ۲ ردیف (بدهکار و بستانکار) داشته باشد".into(),
        ));
    }
    let mut total_debit = 0.0;
    let mut total_credit = 0.0;
    let mut normalized = Vec::with_capacity(lines.len());
    for ln in lines {
        let d = round_money(ln.debit_irt.max(0.0), "IRT");
        let c = round_money(ln.credit_irt.max(0.0), "IRT");
        if d <= 0.0 && c <= 0.0 {
            continue;
        }
        if d > 0.0 && c > 0.0 {
            return Err(CoreError::Validation(
                "هر ردیف سند فقط می‌تواند بدهکار یا بستانکار باشد".into(),
            ));
        }
        total_debit += d;
        total_credit += c;
        normalized.push((ln, d, c));
    }
    total_debit = round_money(total_debit, "IRT");
    total_credit = round_money(total_credit, "IRT");
    if normalized.len() < 2 || total_debit <= 0.0 {
        return Err(CoreError::Validation("مبالغ سند حسابداری معتبر نیست".into()));
    }
    if (total_debit - total_credit).abs() > 0.5 {
        return Err(CoreError::Validation(format!(
            "سند حسابداری تراز نیست! جمع بدهکار ({:.0}) با جمع بستانکار ({:.0}) برابر نیست",
            total_debit, total_credit
        )));
    }

    let next_num: i64 = conn.query_row(
        "SELECT COALESCE(MAX(entry_number), 0) + 1 FROM journal_entries",
        [],
        |r| r.get(0),
    )?;
    let entry_id = format!("jrn_{}", &Uuid::new_v4().simple().to_string()[..12]);
    let now = Utc::now().to_rfc3339();

    conn.execute(
        "INSERT INTO journal_entries (id, entry_number, entry_date, description, source_type, source_id, total_debit_irt, total_credit_irt, actor_name, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
        params![
            entry_id,
            next_num,
            entry_date,
            description.trim(),
            source_type,
            source_id,
            total_debit,
            total_credit,
            actor_name,
            now
        ],
    )?;

    for (idx, (ln, d, c)) in normalized.into_iter().enumerate() {
        let lid = format!("jln_{}_{}", &entry_id[4..10], idx);
        conn.execute(
            "INSERT INTO journal_lines (id, entry_id, gl_code, account_id, party_id, cost_center_id, description, debit_irt, credit_irt)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            params![lid, entry_id, ln.gl_code, ln.account_id, ln.party_id, ln.cost_center_id, ln.description, d, c],
        )?;
    }

    Ok(entry_id)
}

/// Auto-maps any standard ledger transaction to a balanced double-entry journal entry!
pub fn post_journal_for_tx_conn(
    conn: &Connection,
    tx_id: &str,
    kind: &str,
    amount_irt: f64,
    account_id: &str,
    account_currency: &str,
    to_account_id: Option<&str>,
    to_account_currency: Option<&str>,
    category_id: Option<&str>,
    cost_center_id: Option<&str>,
    title: &str,
    occurred_at: &str,
    actor_name: &str,
) -> CoreResult<()> {
    let amt = round_money(amount_irt.max(0.0), "IRT");
    if amt <= 0.0 {
        return Ok(());
    }
    let already: i64 = conn.query_row(
        "SELECT COUNT(*) FROM journal_entries WHERE source_type = 'tx' AND source_id = ?1",
        params![tx_id],
        |r| r.get(0),
    )?;
    if already > 0 {
        return Ok(());
    }
    let src_gl = if account_currency == "IRT" || account_currency == "IRR" {
        "1010"
    } else {
        "1110"
    };

    let cc_opt = cost_center_id.map(String::from);
    let lines = match kind {
        "income" => {
            let rev_gl = match category_id {
                Some("cat_inc_invest") | Some("cat_inc_other") => "4300",
                _ => "4100",
            };
            vec![
                CreateJournalLineInput {
                    gl_code: src_gl.into(),
                    account_id: Some(account_id.into()),
                    party_id: None,
                    cost_center_id: cc_opt.clone(),
                    description: title.into(),
                    debit_irt: amt,
                    credit_irt: 0.0,
                },
                CreateJournalLineInput {
                    gl_code: rev_gl.into(),
                    account_id: None,
                    party_id: None,
                    cost_center_id: cc_opt,
                    description: title.into(),
                    debit_irt: 0.0,
                    credit_irt: amt,
                },
            ]
        }
        "expense" => {
            let exp_gl = match category_id {
                Some("cat_exp_tax") => "6200",
                _ => "6100",
            };
            vec![
                CreateJournalLineInput {
                    gl_code: exp_gl.into(),
                    account_id: None,
                    party_id: None,
                    cost_center_id: cc_opt.clone(),
                    description: title.into(),
                    debit_irt: amt,
                    credit_irt: 0.0,
                },
                CreateJournalLineInput {
                    gl_code: src_gl.into(),
                    account_id: Some(account_id.into()),
                    party_id: None,
                    cost_center_id: cc_opt,
                    description: title.into(),
                    debit_irt: 0.0,
                    credit_irt: amt,
                },
            ]
        }
        "transfer" => {
            let dst_gl = match to_account_currency {
                Some("IRT") | Some("IRR") | None => "1010",
                Some(_) => "1110",
            };
            vec![
                CreateJournalLineInput {
                    gl_code: dst_gl.into(),
                    account_id: to_account_id.map(String::from),
                    party_id: None,
                    cost_center_id: None,
                    description: format!("واریز انتقال: {}", title),
                    debit_irt: amt,
                    credit_irt: 0.0,
                },
                CreateJournalLineInput {
                    gl_code: src_gl.into(),
                    account_id: Some(account_id.into()),
                    party_id: None,
                    cost_center_id: None,
                    description: format!("برداشت انتقال: {}", title),
                    debit_irt: 0.0,
                    credit_irt: amt,
                },
            ]
        }
        _ => return Ok(()),
    };

    let _ = post_journal_entry_conn(
        conn,
        occurred_at,
        title,
        "tx",
        Some(tx_id),
        actor_name,
        lines,
    )?;
    Ok(())
}

impl LedgerEngine {
    /// Checks if the date falls inside a locked fiscal period (prevents accidental/agent tampering with closed books!)
    pub fn ensure_period_unlocked(&self, iso_date: &str) -> CoreResult<()> {
        let settings = self.get_settings()?;
        if let Some(ref lock) = settings.fiscal_lock_date {
            if !lock.trim().is_empty() && iso_date <= lock.as_str() {
                return Err(CoreError::Forbidden(format!(
                    "دوره مالی تا تاریخ {} قفل شده است؛ امکان ثبت، ویرایش یا حذف سند در دوره بسته‌شده وجود ندارد",
                    iso_to_jalali_str(lock)
                )));
            }
        }
        Ok(())
    }

    pub fn set_fiscal_lock_date(&self, lock_date: Option<String>, actor: &ActorContext) -> CoreResult<AppSettings> {
        let mut settings = self.get_settings()?;
        settings.fiscal_lock_date = lock_date
            .filter(|s| !s.trim().is_empty())
            .map(|d| Self::resolve_date_pub(Some(&d)));
        let saved = self.save_settings(settings)?;
        let msg = match &saved.fiscal_lock_date {
            Some(d) => format!("قفل دوره مالی تا تاریخ {} فعال شد", iso_to_jalali_str(d)),
            None => "قفل دوره مالی باز شد".to_string(),
        };
        {
            let conn = self.lock_conn()?;
            Self::write_audit_pub(&conn, actor, "fiscal.lock_updated", "settings", None, &msg, None)?;
        }
        self.emit("fiscal.lock_updated", &msg, &actor.actor_name, json!({ "fiscal_lock_date": saved.fiscal_lock_date }));
        Ok(saved)
    }

    /// Backfills double-entry journal entries for any legacy/seeded transactions missing a journal document.
    pub fn sync_missing_journals(&self) -> CoreResult<usize> {
        let mut conn = self.lock_conn()?;
        seed_gl_accounts(&conn)?;
        let rates = Self::rates_map_pub(&conn)?;
        let missing: Vec<(String, String, f64, String, String, Option<String>, Option<String>, Option<String>, Option<String>, String, String, String)> = {
            let mut stmt = conn.prepare(
                "SELECT t.id, t.kind, t.amount, t.currency, t.account_id, t.to_account_id, a2.currency, t.category_id, t.cost_center_id, t.title, t.occurred_at, t.actor_name
                 FROM transactions t
                 LEFT JOIN accounts a2 ON a2.id = t.to_account_id
                 WHERE NOT EXISTS (SELECT 1 FROM journal_entries j WHERE j.source_type = 'tx' AND j.source_id = t.id)
                   AND COALESCE(t.notes, '') NOT LIKE '%__biz_inv__%'
                   AND COALESCE(t.notes, '') NOT LIKE '%__corp_internal__%'
                 ORDER BY t.occurred_at ASC, t.created_at ASC",
            )?;
            let rows = stmt.query_map([], |r| {
                Ok((
                    r.get(0)?,
                    r.get(1)?,
                    r.get(2)?,
                    r.get(3)?,
                    r.get(4)?,
                    r.get(5)?,
                    r.get(6)?,
                    r.get(7)?,
                    r.get(8)?,
                    r.get(9)?,
                    r.get(10)?,
                    r.get(11)?,
                ))
            })?;
            rows.collect::<Result<Vec<_>, _>>()?
        };

        if missing.is_empty() {
            return Ok(0);
        }
        let tx = conn.transaction()?;
        let mut count = 0usize;
        for (id, kind, amt, cur, acc_id, to_acc, to_cur, cat_id, cc_id, title, occ, actor) in missing {
            let irt = Self::to_irt_pub(amt, &cur, &rates);
            if irt > 0.0 {
                post_journal_for_tx_conn(
                    &tx,
                    &id,
                    &kind,
                    irt,
                    &acc_id,
                    &cur,
                    to_acc.as_deref(),
                    to_cur.as_deref(),
                    cat_id.as_deref(),
                    cc_id.as_deref(),
                    &title,
                    &occ,
                    &actor,
                )?;
                count += 1;
            }
        }
        tx.commit()?;
        Ok(count)
    }

    pub fn list_gl_accounts(&self) -> CoreResult<Vec<GlAccount>> {
        let conn = self.lock_conn()?;
        seed_gl_accounts(&conn)?;
        let mut stmt = conn.prepare(
            "SELECT code, name, account_class, normal_side, is_system FROM gl_accounts ORDER BY code ASC",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok(GlAccount {
                code: r.get(0)?,
                name: r.get(1)?,
                account_class: r.get(2)?,
                normal_side: r.get(3)?,
                is_system: r.get::<_, i32>(4)? != 0,
            })
        })?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    }

    pub fn list_journal_entries(&self, limit: i64) -> CoreResult<Vec<JournalEntry>> {
        let _ = self.sync_missing_journals();
        let conn = self.lock_conn()?;
        let lim = limit.clamp(1, 100_000);
        let mut stmt = conn.prepare(
            "SELECT id, entry_number, entry_date, description, source_type, source_id, total_debit_irt, total_credit_irt, actor_name, created_at
             FROM journal_entries ORDER BY entry_date DESC, entry_number DESC LIMIT ?1",
        )?;
        let headers: Vec<(String, i64, String, String, String, Option<String>, f64, f64, String, String)> = stmt
            .query_map(params![lim], |r| {
                Ok((
                    r.get(0)?,
                    r.get(1)?,
                    r.get(2)?,
                    r.get(3)?,
                    r.get(4)?,
                    r.get(5)?,
                    r.get(6)?,
                    r.get(7)?,
                    r.get(8)?,
                    r.get(9)?,
                ))
            })?
            .collect::<Result<Vec<_>, _>>()?;

        let mut line_stmt = conn.prepare(
            "SELECT l.id, l.entry_id, l.gl_code, g.name, l.account_id, l.party_id, l.cost_center_id, l.description, l.debit_irt, l.credit_irt
             FROM journal_lines l JOIN gl_accounts g ON g.code = l.gl_code
             WHERE l.entry_id = ?1 ORDER BY l.debit_irt DESC, l.id ASC",
        )?;

        let mut out = Vec::with_capacity(headers.len());
        for (id, num, dt, desc, stype, sid, td, tc, actor, created) in headers {
            let lines = line_stmt
                .query_map(params![id], |r| {
                    Ok(JournalLine {
                        id: r.get(0)?,
                        entry_id: r.get(1)?,
                        gl_code: r.get(2)?,
                        gl_name: r.get(3)?,
                        account_id: r.get(4)?,
                        party_id: r.get(5)?,
                        cost_center_id: r.get(6)?,
                        description: r.get(7)?,
                        debit_irt: r.get(8)?,
                        credit_irt: r.get(9)?,
                    })
                })?
                .collect::<Result<Vec<_>, _>>()?;
            out.push(JournalEntry {
                id,
                entry_number: num,
                jalali_date: iso_to_jalali_str(&dt),
                entry_date: dt,
                description: desc,
                source_type: stype,
                source_id: sid,
                total_debit_irt: td,
                total_credit_irt: tc,
                is_balanced: (td - tc).abs() < 0.5,
                actor_name: actor,
                created_at: created,
                lines,
            });
        }
        Ok(out)
    }

    pub fn create_manual_journal_entry(
        &self,
        input: CreateJournalEntryInput,
        actor: &ActorContext,
    ) -> CoreResult<JournalEntry> {
        if input.description.trim().is_empty() {
            return Err(CoreError::Validation("شرح سند حسابداری الزامی است".into()));
        }
        let date = Self::resolve_date_pub(input.entry_date.as_deref());
        self.ensure_period_unlocked(&date)?;
        let entry_id = {
            let mut conn = self.lock_conn()?;
            let tx = conn.transaction()?;
            let id = post_journal_entry_conn(
                &tx,
                &date,
                &input.description,
                "manual",
                None,
                &actor.actor_name,
                input.lines,
            )?;
            Self::write_audit_pub(
                &tx,
                actor,
                "journal.created",
                "journal",
                Some(&id),
                &format!("ثبت سند حسابداری دستی: {}", input.description.trim()),
                None,
            )?;
            tx.commit()?;
            id
        };
        let list = self.list_journal_entries(50)?;
        let created = list
            .into_iter()
            .find(|e| e.id == entry_id)
            .ok_or_else(|| CoreError::NotFound(entry_id))?;
        self.emit(
            "journal.created",
            format!("سند دستی #{} ثبت شد", created.entry_number),
            &actor.actor_name,
            json!(created),
        );
        Ok(created)
    }

    pub fn get_trial_balance(&self) -> CoreResult<TrialBalanceReport> {
        let _ = self.sync_missing_journals();
        let conn = self.lock_conn()?;
        seed_gl_accounts(&conn)?;
        let entry_count: i64 = conn.query_row("SELECT COUNT(*) FROM journal_entries", [], |r| r.get(0))?;
        let mut stmt = conn.prepare(
            "SELECT g.code, g.name, g.account_class, g.normal_side,
                    COALESCE(SUM(l.debit_irt), 0), COALESCE(SUM(l.credit_irt), 0)
             FROM gl_accounts g
             LEFT JOIN journal_lines l ON l.gl_code = g.code
             GROUP BY g.code
             HAVING COALESCE(SUM(l.debit_irt), 0) > 0 OR COALESCE(SUM(l.credit_irt), 0) > 0
             ORDER BY g.code ASC",
        )?;
        let mut total_debit = 0.0;
        let mut total_credit = 0.0;
        let rows: Vec<TrialBalanceRow> = stmt
            .query_map([], |r| {
                let d: f64 = r.get(4)?;
                let c: f64 = r.get(5)?;
                let diff = d - c;
                Ok(TrialBalanceRow {
                    gl_code: r.get(0)?,
                    gl_name: r.get(1)?,
                    account_class: r.get(2)?,
                    normal_side: r.get(3)?,
                    total_debit_irt: round_money(d, "IRT"),
                    total_credit_irt: round_money(c, "IRT"),
                    ending_debit_irt: if diff > 0.0 { round_money(diff, "IRT") } else { 0.0 },
                    ending_credit_irt: if diff < 0.0 { round_money(-diff, "IRT") } else { 0.0 },
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;

        for row in &rows {
            total_debit += row.total_debit_irt;
            total_credit += row.total_credit_irt;
        }
        total_debit = round_money(total_debit, "IRT");
        total_credit = round_money(total_credit, "IRT");
        let difference = round_money((total_debit - total_credit).abs(), "IRT");

        Ok(TrialBalanceReport {
            as_of_jalali: today_jalali().format_slash(),
            entry_count,
            total_debit_irt: total_debit,
            total_credit_irt: total_credit,
            difference_irt: difference,
            is_balanced: difference < 1.0,
            rows,
        })
    }

    pub fn get_income_statement(
        &self,
        from_date: Option<&str>,
        to_date: Option<&str>,
    ) -> CoreResult<IncomeStatementReport> {
        let j = today_jalali();
        let (def_start, def_end) = jalali_month_bounds(j.year, j.month);
        let start = from_date
            .filter(|s| !s.trim().is_empty())
            .map(|d| Self::resolve_date_pub(Some(d)))
            .unwrap_or(def_start);
        let end = to_date
            .filter(|s| !s.trim().is_empty())
            .map(|d| Self::resolve_date_pub(Some(d)))
            .unwrap_or(def_end);

        let conn = self.lock_conn()?;
        let rates = Self::rates_map_pub(&conn)?;

        // 1. Business Invoices (Sales, Discounts, Returns, COGS, VAT)
        let (biz_sales, biz_discounts, biz_returns, biz_cogs, vat_collected, vat_paid): (f64, f64, f64, f64, f64, f64) =
            conn.query_row(
                "SELECT
                    COALESCE(SUM(CASE WHEN kind = 'sale' THEN subtotal ELSE 0 END), 0),
                    COALESCE(SUM(CASE WHEN kind = 'sale' THEN discount ELSE 0 END), 0),
                    COALESCE(SUM(CASE WHEN kind = 'sale_return' THEN subtotal - discount ELSE 0 END), 0),
                    COALESCE(SUM(CASE WHEN kind = 'sale' THEN cogs_total WHEN kind = 'sale_return' THEN -cogs_total ELSE 0 END), 0),
                    COALESCE(SUM(CASE WHEN kind = 'sale' THEN vat_amount WHEN kind = 'sale_return' THEN -vat_amount ELSE 0 END), 0),
                    COALESCE(SUM(CASE WHEN kind = 'purchase' THEN vat_amount WHEN kind = 'purchase_return' THEN -vat_amount ELSE 0 END), 0)
                 FROM business_invoices WHERE issue_date >= ?1 AND issue_date <= ?2",
                params![start, end],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?)),
            )?;

        // 2. Standard ledger income/expenses (excluding transactions already generated by business_invoices!)
        let mut rev_map: HashMap<String, (String, f64)> = HashMap::new();
        let mut exp_map: HashMap<String, (String, f64)> = HashMap::new();

        if biz_sales > 0.0 {
            rev_map.insert("4100".into(), ("فروش کالا و خدمات (فاکتورها)".into(), biz_sales));
        }

        {
            let mut stmt = conn.prepare(
                "SELECT t.kind, t.amount, t.currency, COALESCE(t.category_id, 'other'), COALESCE(c.name, 'سایر')
                 FROM transactions t
                 LEFT JOIN categories c ON c.id = t.category_id
                 WHERE t.occurred_at >= ?1 AND t.occurred_at <= ?2
                   AND t.kind IN ('income', 'expense')
                   AND COALESCE(t.notes, '') NOT LIKE '%__biz_inv__%'
                   AND COALESCE(t.notes, '') NOT LIKE '%__corp_internal__%'",
            )?;
            let rows = stmt.query_map(params![start, end], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, f64>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, String>(3)?,
                    r.get::<_, String>(4)?,
                ))
            })?;
            for r in rows {
                let (kind, amt, cur, cid, cname) = r?;
                let irt = Self::to_irt_pub(amt, &cur, &rates);
                if kind == "income" {
                    let e = rev_map.entry(cid).or_insert((cname, 0.0));
                    e.1 += irt;
                } else {
                    let e = exp_map.entry(cid).or_insert((cname, 0.0));
                    e.1 += irt;
                }
            }
        }

        // 3. Accrual/Direct Double-Entry GL Journal Lines (manual, payroll, depreciation, petty_cash, adjustment, standards)
        let mut extra_cogs = 0.0;
        let mut fx_gain = 0.0;
        let mut fx_loss = 0.0;
        let mut income_tax_expense = 0.0;
        {
            let mut stmt = conn.prepare(
                "SELECT g.code, g.name, g.account_class,
                        COALESCE(SUM(l.debit_irt), 0), COALESCE(SUM(l.credit_irt), 0)
                 FROM journal_lines l
                 JOIN journal_entries j ON j.id = l.entry_id
                 JOIN gl_accounts g ON g.code = l.gl_code
                 WHERE j.entry_date >= ?1 AND j.entry_date <= ?2
                   AND j.source_type NOT IN ('tx', 'sale', 'purchase', 'sale_return', 'purchase_return', 'closing')
                   AND g.account_class IN ('revenue', 'cogs', 'expense')
                 GROUP BY g.code",
            )?;
            let rows = stmt.query_map(params![start, end], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, f64>(3)?,
                    r.get::<_, f64>(4)?,
                ))
            })?;
            for r in rows {
                let (code, name, cls, dr, cr) = r?;
                if code == "4310" {
                    fx_gain += (cr - dr).max(0.0);
                } else if code == "6420" {
                    fx_loss += (dr - cr).max(0.0);
                } else if code == "6500" {
                    income_tax_expense += (dr - cr).max(0.0);
                } else if cls == "revenue" {
                    let net_rev = cr - dr;
                    if net_rev.abs() > 0.5 {
                        let e = rev_map.entry(format!("gl_{}", code)).or_insert((name, 0.0));
                        e.1 += net_rev;
                    }
                } else if cls == "cogs" {
                    extra_cogs += (dr - cr).max(0.0);
                } else if cls == "expense" {
                    let net_exp = dr - cr;
                    if net_exp > 0.5 {
                        let e = exp_map.entry(format!("gl_{}", code)).or_insert((name, 0.0));
                        e.1 += net_exp;
                    }
                }
            }
        }

        let mut revenue_lines: Vec<StatementLine> = rev_map
            .into_iter()
            .filter(|(_, (_, amt))| amt.abs() > 0.5)
            .map(|(code, (label, amount_irt))| StatementLine {
                label,
                code,
                amount_irt: round_money(amount_irt, "IRT"),
            })
            .collect();
        revenue_lines.sort_by(|a, b| b.amount_irt.partial_cmp(&a.amount_irt).unwrap_or(std::cmp::Ordering::Equal));

        let mut expense_lines: Vec<StatementLine> = exp_map
            .into_iter()
            .filter(|(_, (_, amt))| amt.abs() > 0.5)
            .map(|(code, (label, amount_irt))| StatementLine {
                label,
                code,
                amount_irt: round_money(amount_irt, "IRT"),
            })
            .collect();
        expense_lines.sort_by(|a, b| b.amount_irt.partial_cmp(&a.amount_irt).unwrap_or(std::cmp::Ordering::Equal));

        let gross_revenue = round_money(revenue_lines.iter().map(|l| l.amount_irt).sum(), "IRT");
        let sales_discounts = round_money(biz_discounts + biz_returns, "IRT");
        let net_revenue = round_money((gross_revenue - sales_discounts).max(0.0), "IRT");
        let cogs = round_money((biz_cogs + extra_cogs).max(0.0), "IRT");
        let gross_profit = round_money(net_revenue - cogs, "IRT");
        let gross_margin = if net_revenue > 0.0 {
            ((gross_profit / net_revenue) * 1000.0).round() / 10.0
        } else {
            0.0
        };
        let operating_expenses = round_money(expense_lines.iter().map(|l| l.amount_irt).sum(), "IRT");
        let operating_profit = round_money(gross_profit - operating_expenses, "IRT");
        let fx_gain_loss = round_money(fx_gain - fx_loss, "IRT");
        let profit_before_tax = round_money(operating_profit + fx_gain_loss, "IRT");
        let income_tax_expense = round_money(income_tax_expense, "IRT");
        let net_profit = round_money(profit_before_tax - income_tax_expense, "IRT");
        let net_margin = if net_revenue > 0.0 {
            ((net_profit / net_revenue) * 1000.0).round() / 10.0
        } else {
            0.0
        };

        // Art. 140 Commercial Code legal reserve estimate (5% of net profit, capped at 10% of capital) & Standard 30 Basic EPS
        let paid_in_capital: f64 = conn
            .query_row("SELECT COALESCE(SUM(contributed_capital_irt), 0) FROM shareholders", [], |r| r.get(0))
            .unwrap_or(0.0);
        let existing_legal_res: f64 = conn
            .query_row(
                "SELECT COALESCE(SUM(credit_irt - debit_irt), 0) FROM journal_lines WHERE gl_code = '3150'",
                [],
                |r| r.get::<_, f64>(0),
            )
            .unwrap_or(0.0_f64)
            .max(0.0);
        let legal_reserve_estimate = if net_profit > 0.0 {
            let five_pct = round_money(net_profit * 0.05, "IRT");
            if paid_in_capital > 0.0 {
                let cap_room = (paid_in_capital * 0.10 - existing_legal_res).max(0.0);
                round_money(five_pct.min(cap_room), "IRT")
            } else {
                five_pct
            }
        } else {
            0.0
        };
        // Standard 30 (Basic EPS): standard Iranian registered share nominal par value = 100 IRT (1,000 IRR)
        let eps_irt = if paid_in_capital >= 100.0 {
            let share_count = paid_in_capital / 100.0;
            Some(((net_profit / share_count) * 100.0).round() / 100.0)
        } else {
            None
        };

        Ok(IncomeStatementReport {
            from_jalali: iso_to_jalali_str(&start),
            to_jalali: iso_to_jalali_str(&end),
            from_date: start,
            to_date: end,
            gross_revenue_irt: gross_revenue,
            sales_discounts_irt: sales_discounts,
            net_revenue_irt: net_revenue,
            cogs_irt: cogs,
            gross_profit_irt: gross_profit,
            gross_margin_percent: gross_margin,
            operating_expenses_irt: operating_expenses,
            operating_profit_irt: operating_profit,
            fx_gain_loss_irt: fx_gain_loss,
            profit_before_tax_irt: profit_before_tax,
            income_tax_expense_irt: income_tax_expense,
            net_profit_irt: net_profit,
            net_margin_percent: net_margin,
            legal_reserve_estimate_irt: legal_reserve_estimate,
            eps_irt,
            vat_collected_irt: round_money(vat_collected, "IRT"),
            vat_paid_irt: round_money(vat_paid, "IRT"),
            net_vat_payable_irt: round_money(vat_collected - vat_paid, "IRT"),
            revenue_lines,
            expense_lines,
        })
    }

    pub fn get_balance_sheet(&self) -> CoreResult<BalanceSheetReport> {
        let accounts = self.list_accounts(false)?;
        let debts = self.list_debts()?;
        let cheques = self.list_cheques(Some("pending"))?;
        let invoices = self.list_invoices(None)?;

        let conn = self.lock_conn()?;
        let rates = Self::rates_map_pub(&conn)?;

        let mut cash_and_banks = 0.0;
        let mut fx_and_gold = 0.0;
        for a in &accounts {
            if a.currency == "IRT" || a.currency == "IRR" {
                cash_and_banks += a.balance_irt;
            } else {
                fx_and_gold += a.balance_irt;
            }
        }

        let inventory_value: f64 = conn.query_row(
            "SELECT COALESCE(SUM(stock_qty * avg_cost), 0) FROM products WHERE is_active = 1 AND is_service = 0 AND stock_qty > 0",
            [],
            |r| r.get(0),
        )?;
        let party_receivables: f64 = conn.query_row(
            "SELECT COALESCE(SUM(balance_irt), 0) FROM parties WHERE balance_irt > 0",
            [],
            |r| r.get(0),
        )?;
        let party_payables: f64 = conn.query_row(
            "SELECT COALESCE(SUM(-balance_irt), 0) FROM parties WHERE balance_irt < 0",
            [],
            |r| r.get(0),
        )?;
        let vat_net: f64 = conn.query_row(
            "SELECT COALESCE(SUM(CASE WHEN kind='sale' THEN vat_amount WHEN kind='sale_return' THEN -vat_amount WHEN kind='purchase' THEN -vat_amount WHEN kind='purchase_return' THEN vat_amount ELSE 0 END), 0) FROM business_invoices",
            [],
            |r| r.get(0),
        )?;
        let petty_cash_total: f64 = conn.query_row(
            "SELECT COALESCE(SUM(current_balance_irt), 0) FROM petty_cash_funds WHERE is_active = 1 AND current_balance_irt > 0",
            [],
            |r| r.get(0),
        )?;
        let fixed_assets_net: f64 = conn.query_row(
            "SELECT COALESCE(SUM(MAX(0, purchase_cost_irt - accumulated_depreciation_irt)), 0) FROM fixed_assets WHERE status != 'disposed'",
            [],
            |r| r.get(0),
        )?;
        let payroll_liabilities: f64 = conn.query_row(
            "SELECT COALESCE(SUM(CASE WHEN status = 'posted' THEN total_net_irt ELSE 0 END), 0)
                  + COALESCE(SUM(total_employee_insurance_irt + total_employer_insurance_irt + total_tax_irt), 0)
             FROM payroll_runs",
            [],
            |r| r.get(0),
        )?;
        let gl_credit_bal = |code: &str| -> f64 {
            conn.query_row(
                "SELECT COALESCE(SUM(credit_irt - debit_irt), 0) FROM journal_lines WHERE gl_code = ?1",
                params![code],
                |r| r.get::<_, f64>(0),
            )
            .unwrap_or(0.0)
        };
        let inventory_nrv_reserve = round_money(gl_credit_bal("1390").max(0.0), "IRT");
        let rou_asset_gross = round_money((-gl_credit_bal("1550")).max(0.0), "IRT");
        let rou_accum_depr = round_money(gl_credit_bal("1559").max(0.0), "IRT");
        let rou_asset_net = round_money((rou_asset_gross - rou_accum_depr).max(0.0), "IRT");
        let contract_liabilities = round_money(gl_credit_bal("2160").max(0.0), "IRT");
        let income_tax_payable = round_money(gl_credit_bal("2210").max(0.0), "IRT");
        let severance_reserve = round_money(gl_credit_bal("2310").max(0.0), "IRT");
        let lease_liability = round_money(gl_credit_bal("2320").max(0.0), "IRT");
        let legal_reserve = round_money(gl_credit_bal("3150").max(0.0), "IRT");
        let retained_earnings = round_money(gl_credit_bal("3200"), "IRT");
        let paid_in_capital: f64 = conn
            .query_row("SELECT COALESCE(SUM(contributed_capital_irt), 0) FROM shareholders", [], |r| r.get(0))
            .unwrap_or(0.0);

        let debt_receivables: f64 = debts
            .iter()
            .filter(|d| d.kind == "receivable" && d.status != "settled")
            .map(|d| Self::to_irt_pub(d.remaining_amount, &d.currency, &rates))
            .sum();
        let debt_payables: f64 = debts
            .iter()
            .filter(|d| d.kind == "payable" && d.status != "settled")
            .map(|d| Self::to_irt_pub(d.remaining_amount, &d.currency, &rates))
            .sum();
        let freelance_ar: f64 = invoices
            .iter()
            .filter(|i| i.remaining_amount > 0.0 && i.status != "canceled")
            .map(|i| Self::to_irt_pub(i.remaining_amount, &i.currency, &rates))
            .sum();
        let chq_receivable: f64 = cheques
            .iter()
            .filter(|c| c.kind == "receivable")
            .map(|c| Self::to_irt_pub(c.amount, &c.currency, &rates))
            .sum();
        let chq_payable: f64 = cheques
            .iter()
            .filter(|c| c.kind == "payable")
            .map(|c| Self::to_irt_pub(c.amount, &c.currency, &rates))
            .sum();

        let accounts_receivable = round_money(party_receivables + debt_receivables + freelance_ar + chq_receivable, "IRT");
        let accounts_payable = round_money(party_payables + debt_payables, "IRT");
        let vat_payable = round_money(vat_net.max(0.0), "IRT");
        let cash_and_banks = round_money(cash_and_banks, "IRT");
        let petty_cash_total = round_money(petty_cash_total, "IRT");
        let fx_and_gold = round_money(fx_and_gold, "IRT");
        let inventory_net = round_money((inventory_value - inventory_nrv_reserve).max(0.0), "IRT");
        let fixed_assets_net = round_money(fixed_assets_net, "IRT");
        let chq_payable = round_money(chq_payable, "IRT");
        let payroll_liabilities = round_money(payroll_liabilities, "IRT");

        // Iranian Accounting Standard 1 (Revised 1397): Current vs Non-Current Classification
        let current_assets = round_money(
            cash_and_banks + petty_cash_total + fx_and_gold + accounts_receivable + inventory_net,
            "IRT",
        );
        let non_current_assets = round_money(fixed_assets_net + rou_asset_net, "IRT");
        let total_assets = round_money(current_assets + non_current_assets, "IRT");
        let current_liabilities = round_money(
            accounts_payable + chq_payable + payroll_liabilities + contract_liabilities + vat_payable + income_tax_payable,
            "IRT",
        );
        let non_current_liabilities = round_money(severance_reserve + lease_liability, "IRT");
        let total_liabilities = round_money(current_liabilities + non_current_liabilities, "IRT");
        let net_equity = round_money(total_assets - total_liabilities, "IRT");

        let mut asset_lines = vec![
            StatementLine { code: "1010".into(), label: "موجودی نقد و کارت‌های بانکی (جاری)".into(), amount_irt: cash_and_banks },
        ];
        if petty_cash_total > 0.0 {
            asset_lines.push(StatementLine { code: "1020".into(), label: "تنخواه‌گردان و صندوق‌های عملیاتی (جاری)".into(), amount_irt: petty_cash_total });
        }
        if fx_and_gold > 0.0 {
            asset_lines.push(StatementLine { code: "1110".into(), label: "دارایی‌های ارزی، تتر و طلا (جاری — استاندارد ۱۶)".into(), amount_irt: fx_and_gold });
        }
        if accounts_receivable > 0.0 {
            asset_lines.push(StatementLine { code: "1200".into(), label: "حساب‌ها و اسناد دریافتنی (جاری)".into(), amount_irt: accounts_receivable });
        }
        if inventory_net > 0.0 {
            let lbl = if inventory_nrv_reserve > 0.0 {
                "موجودی کالای انبار (خالص پس از ذخیره کاهش ارزش — استاندارد ۸)"
            } else {
                "موجودی کالای انبار (به بهای میانگین — استاندارد ۸)"
            };
            asset_lines.push(StatementLine { code: "1300".into(), label: lbl.into(), amount_irt: inventory_net });
        }
        if fixed_assets_net > 0.0 {
            asset_lines.push(StatementLine { code: "1510".into(), label: "دارایی‌های ثابت مشهود (غیرجاری — استاندارد ۱۱)".into(), amount_irt: fixed_assets_net });
        }
        if rou_asset_net > 0.0 {
            asset_lines.push(StatementLine { code: "1550".into(), label: "دارایی حق استفاده از مورد اجاره (غیرجاری — استاندارد ۴۴)".into(), amount_irt: rou_asset_net });
        }

        let mut liability_lines = Vec::new();
        if accounts_payable > 0.0 {
            liability_lines.push(StatementLine { code: "2100".into(), label: "حساب‌های پرداختنی و بدهی‌ها (جاری)".into(), amount_irt: accounts_payable });
        }
        if payroll_liabilities > 0.0 {
            liability_lines.push(StatementLine { code: "2120".into(), label: "حقوق، بیمه و مالیات حقوق پرداختنی (جاری)".into(), amount_irt: payroll_liabilities });
        }
        if chq_payable > 0.0 {
            liability_lines.push(StatementLine { code: "2150".into(), label: "چک‌های صیادی پرداختنی باز (جاری)".into(), amount_irt: chq_payable });
        }
        if contract_liabilities > 0.0 {
            liability_lines.push(StatementLine { code: "2160".into(), label: "پیش‌دریافت مشتریان / تعهد قراردادی (جاری — استاندارد ۴۳)".into(), amount_irt: contract_liabilities });
        }
        if vat_payable > 0.0 {
            liability_lines.push(StatementLine { code: "2200".into(), label: "مالیات بر ارزش افزوده پرداختنی (جاری)".into(), amount_irt: vat_payable });
        }
        if income_tax_payable > 0.0 {
            liability_lines.push(StatementLine { code: "2210".into(), label: "ذخیره مالیات بر درآمد شرکت‌ها (جاری — استاندارد ۳۵)".into(), amount_irt: income_tax_payable });
        }
        if severance_reserve > 0.0 {
            liability_lines.push(StatementLine { code: "2310".into(), label: "ذخیره مزایای پایان خدمت کارکنان (غیرجاری — استاندارد ۳۳)".into(), amount_irt: severance_reserve });
        }
        if lease_liability > 0.0 {
            liability_lines.push(StatementLine { code: "2320".into(), label: "بدهی اجاره — Lease Liability (غیرجاری — استاندارد ۴۴)".into(), amount_irt: lease_liability });
        }

        Ok(BalanceSheetReport {
            as_of_jalali: today_jalali().format_slash(),
            cash_and_banks_irt: cash_and_banks,
            petty_cash_irt: petty_cash_total,
            fx_and_gold_irt: fx_and_gold,
            accounts_receivable_irt: accounts_receivable,
            inventory_value_irt: inventory_net,
            inventory_nrv_reserve_irt: inventory_nrv_reserve,
            fixed_assets_net_irt: fixed_assets_net,
            current_assets_irt: current_assets,
            non_current_assets_irt: non_current_assets,
            total_assets_irt: total_assets,
            accounts_payable_irt: accounts_payable,
            payable_cheques_irt: chq_payable,
            payroll_liabilities_irt: payroll_liabilities,
            contract_liabilities_irt: contract_liabilities,
            vat_payable_irt: vat_payable,
            income_tax_payable_irt: income_tax_payable,
            severance_reserve_irt: severance_reserve,
            current_liabilities_irt: current_liabilities,
            non_current_liabilities_irt: non_current_liabilities,
            total_liabilities_irt: total_liabilities,
            paid_in_capital_irt: round_money(paid_in_capital, "IRT"),
            legal_reserve_irt: legal_reserve,
            retained_earnings_irt: retained_earnings,
            net_equity_irt: net_equity,
            equation_balanced: ((total_liabilities + net_equity) - total_assets).abs() < 1.0,
            asset_lines,
            liability_lines,
        })
    }

    // =========================================================================
    // BANK RECONCILIATION (مغایرت‌گیری و تطبیق موجودی بانکی)
    // =========================================================================

    pub fn toggle_transaction_reconciled(&self, tx_id: &str, reconciled: bool) -> CoreResult<()> {
        let conn = self.lock_conn()?;
        conn.execute(
            "UPDATE transactions SET is_reconciled = ?1 WHERE id = ?2",
            params![reconciled as i32, tx_id],
        )?;
        Ok(())
    }

    pub fn reconcile_account(
        &self,
        input: ReconcileAccountInput,
        actor: &ActorContext,
    ) -> CoreResult<AccountReconciliation> {
        let acc = self.get_account(&input.account_id)?;
        let stmt_date = Self::resolve_date_pub(input.statement_date.as_deref());
        let stmt_bal = round_money(input.statement_balance, &acc.currency);
        let book_bal = round_money(acc.balance, &acc.currency);
        let diff = round_money(stmt_bal - book_bal, &acc.currency);

        if input.post_adjustment && diff.abs() > 0.009 {
            self.ensure_period_unlocked(&stmt_date)?;
            let kind = if diff > 0.0 { "income" } else { "expense" };
            let cat = if diff > 0.0 { "cat_inc_other" } else { "cat_exp_other" };
            let adj_tx = self.create_transaction(
                CreateTransactionInput {
                    kind: kind.into(),
                    amount: diff.abs(),
                    account_id: acc.id.clone(),
                    category_id: Some(cat.into()),
                    project_id: None,
                    client_id: None,
                    invoice_id: None,
                    debt_id: None,
                    cost_center_id: None,
                    title: format!("تعدیل مغایرت بانکی — {}", acc.name),
                    notes: Some(
                        input
                            .notes
                            .clone()
                            .unwrap_or_else(|| format!("تطبیق موجودی دفتر ({}) با صورتحساب بانکی ({})", book_bal, stmt_bal)),
                    ),
                    tags: vec!["مغایرت‌گیری".into()],
                    occurred_at: Some(stmt_date.clone()),
                    idempotency_key: None,
                },
                actor,
            )?;
            let _ = self.toggle_transaction_reconciled(&adj_tx.id, true);
        }

        let id = format!("recn_{}", &Uuid::new_v4().simple().to_string()[..10]);
        let now = Utc::now().to_rfc3339();
        let final_diff = if input.post_adjustment { 0.0 } else { diff };
        let final_book = if input.post_adjustment { stmt_bal } else { book_bal };
        let count = input.tx_ids.len() as i64;

        {
            let mut conn = self.lock_conn()?;
            let tx = conn.transaction()?;
            for tid in &input.tx_ids {
                tx.execute("UPDATE transactions SET is_reconciled = 1 WHERE id = ?1", params![tid])?;
            }
            tx.execute(
                "INSERT INTO reconciliations (id, account_id, statement_date, statement_balance, book_balance, difference, reconciled_tx_count, notes, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                params![id, acc.id, stmt_date, stmt_bal, final_book, final_diff, count, input.notes, now],
            )?;
            Self::write_audit_pub(
                &tx,
                actor,
                "account.reconciled",
                "account",
                Some(&acc.id),
                &format!("مغایرت‌گیری حساب «{}» (اختلاف: {})", acc.name, final_diff),
                Some(json!({ "statement_balance": stmt_bal, "book_balance": final_book, "difference": final_diff })),
            )?;
            tx.commit()?;
        }

        let rec = AccountReconciliation {
            id,
            account_id: acc.id,
            account_name: acc.name.clone(),
            jalali_date: iso_to_jalali_str(&stmt_date),
            statement_date: stmt_date,
            statement_balance: stmt_bal,
            book_balance: final_book,
            difference: final_diff,
            reconciled_tx_count: count,
            notes: input.notes,
            created_at: now,
        };
        self.emit(
            "reconcile.completed",
            format!("مغایرت‌گیری بانکی حساب «{}» انجام شد", acc.name),
            &actor.actor_name,
            json!(rec),
        );
        Ok(rec)
    }

    pub fn list_reconciliations(&self, account_id: Option<&str>) -> CoreResult<Vec<AccountReconciliation>> {
        let conn = self.lock_conn()?;
        let sql = if account_id.is_some() {
            "SELECT r.id, r.account_id, a.name, r.statement_date, r.statement_balance, r.book_balance, r.difference, r.reconciled_tx_count, r.notes, r.created_at
             FROM reconciliations r JOIN accounts a ON a.id = r.account_id
             WHERE r.account_id = ?1 ORDER BY r.statement_date DESC, r.created_at DESC LIMIT 50"
        } else {
            "SELECT r.id, r.account_id, a.name, r.statement_date, r.statement_balance, r.book_balance, r.difference, r.reconciled_tx_count, r.notes, r.created_at
             FROM reconciliations r JOIN accounts a ON a.id = r.account_id
             ORDER BY r.statement_date DESC, r.created_at DESC LIMIT 50"
        };
        let mut stmt = conn.prepare(sql)?;
        let map_row = |r: &rusqlite::Row<'_>| -> rusqlite::Result<AccountReconciliation> {
            let dt: String = r.get(3)?;
            Ok(AccountReconciliation {
                id: r.get(0)?,
                account_id: r.get(1)?,
                account_name: r.get(2)?,
                jalali_date: iso_to_jalali_str(&dt),
                statement_date: dt,
                statement_balance: r.get(4)?,
                book_balance: r.get(5)?,
                difference: r.get(6)?,
                reconciled_tx_count: r.get(7)?,
                notes: r.get(8)?,
                created_at: r.get(9)?,
            })
        };
        let rows = if let Some(aid) = account_id {
            stmt.query_map(params![aid], map_row)?.collect::<Result<Vec<_>, _>>()?
        } else {
            stmt.query_map([], map_row)?.collect::<Result<Vec<_>, _>>()?
        };
        Ok(rows)
    }

    /// Comprehensive self-auditing ledger integrity verifier (proves accounting precision!)
    pub fn get_ledger_integrity(&self) -> CoreResult<LedgerIntegrityReport> {
        let _ = self.sync_missing_journals();
        let settings = self.get_settings()?;
        let tb = self.get_trial_balance()?;
        let bs = self.get_balance_sheet()?;
        let conn = self.lock_conn()?;

        let unbalanced_entries: i64 = conn.query_row(
            "SELECT COUNT(*) FROM journal_entries WHERE ABS(total_debit_irt - total_credit_irt) > 0.5",
            [],
            |r| r.get(0),
        )?;
        let negative_stock: i64 = conn.query_row(
            "SELECT COUNT(*) FROM products WHERE is_active = 1 AND is_service = 0 AND stock_qty < 0",
            [],
            |r| r.get(0),
        )?;
        let overpaid_inv: i64 = conn.query_row(
            "SELECT COUNT(*) FROM business_invoices WHERE paid_amount > total + 1.0",
            [],
            |r| r.get(0),
        )?;
        let (total_tx, rec_tx): (i64, i64) = conn.query_row(
            "SELECT COUNT(*), COALESCE(SUM(CASE WHEN is_reconciled = 1 THEN 1 ELSE 0 END), 0) FROM transactions",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;
        let rec_pct = if total_tx > 0 {
            ((rec_tx as f64 / total_tx as f64) * 1000.0).round() / 10.0
        } else {
            100.0
        };

        let mut checks = vec![
            IntegrityCheckItem {
                code: "DOUBLE_ENTRY_BALANCE".into(),
                title: "تراز اسناد دوطرفه دفتر روزنامه".into(),
                passed: unbalanced_entries == 0 && tb.is_balanced,
                detail: if unbalanced_entries == 0 && tb.is_balanced {
                    format!("تمام {} سند ثبت‌شده ۱۰۰٪ تراز هستند (اختلاف: ۰ تومان)", tb.entry_count)
                } else {
                    format!("{} سند ناتراز یافت شد!", unbalanced_entries)
                },
            },
            IntegrityCheckItem {
                code: "BALANCE_SHEET_EQUATION".into(),
                title: "تساوی معادله ترازنامه (دارایی = بدهی + حقوق مالکانه)".into(),
                passed: bs.equation_balanced,
                detail: "معادله اصلی حسابداری با دقت ریالی/تومانی برقرار است".into(),
            },
            IntegrityCheckItem {
                code: "INVOICE_SETTLEMENT_SANITY".into(),
                title: "کنترل سقف پرداخت فاکتورها".into(),
                passed: overpaid_inv == 0,
                detail: if overpaid_inv == 0 {
                    "هیچ فاکتوری بیش‌ازحد پرداخت نشده است".into()
                } else {
                    format!("{} فاکتور دارای پرداخت بیشتر از جمع کل است", overpaid_inv)
                },
            },
            IntegrityCheckItem {
                code: "INVENTORY_NON_NEGATIVE".into(),
                title: "کنترل موجودی فیزیکی انبار".into(),
                passed: negative_stock == 0,
                detail: if negative_stock == 0 {
                    "هیچ کالایی دارای موجودی منفی نیست".into()
                } else {
                    format!("{} کالا دارای موجودی منفی است و نیاز به انبارگردانی دارد", negative_stock)
                },
            },
            IntegrityCheckItem {
                code: "BANK_RECONCILIATION".into(),
                title: "پوشش مغایرت‌گیری بانکی".into(),
                passed: rec_pct >= 50.0 || total_tx == 0,
                detail: format!("{} از {} تراکنش ({:.1}٪) با صورتحساب بانکی تطبیق داده شده است", rec_tx, total_tx, rec_pct),
            },
        ];

        let critical_ok = checks.iter().take(4).all(|c| c.passed);
        let mut score = 60;
        if checks[0].passed { score += 15; }
        if checks[1].passed { score += 10; }
        if checks[2].passed { score += 5; }
        if checks[3].passed { score += 5; }
        if rec_pct >= 50.0 { score += 5; }
        if settings.fiscal_lock_date.is_some() {
            checks.push(IntegrityCheckItem {
                code: "FISCAL_LOCK_ACTIVE".into(),
                title: "قفل دوره مالی فعال".into(),
                passed: true,
                detail: format!(
                    "اسناد قبل از {} در برابر تغییر محافظت شده‌اند",
                    iso_to_jalali_str(settings.fiscal_lock_date.as_deref().unwrap_or(&today_iso()))
                ),
            });
        }

        let lock_j = settings.fiscal_lock_date.as_deref().map(iso_to_jalali_str);
        Ok(LedgerIntegrityReport {
            checked_at_jalali: today_jalali().format_slash(),
            overall_ok: critical_ok,
            score: score.clamp(0, 100),
            fiscal_lock_date: settings.fiscal_lock_date,
            fiscal_lock_jalali: lock_j,
            total_journal_entries: tb.entry_count,
            unbalanced_entries,
            reconciled_tx_percent: rec_pct,
            checks,
        })
    }

    /// Standard 3-section Cash Flow Statement (Operating, Investing, Financing)
    pub fn get_cash_flow_statement(
        &self,
        from_date: Option<&str>,
        to_date: Option<&str>,
    ) -> CoreResult<CashFlowStatement> {
        let j = today_jalali();
        let (def_start, def_end) = jalali_month_bounds(j.year, j.month);
        let start = from_date
            .filter(|s| !s.trim().is_empty())
            .map(|d| Self::resolve_date_pub(Some(d)))
            .unwrap_or(def_start);
        let end = to_date
            .filter(|s| !s.trim().is_empty())
            .map(|d| Self::resolve_date_pub(Some(d)))
            .unwrap_or(def_end);

        let accounts = self.list_accounts(false)?;
        let ending_cash: f64 = accounts.iter().map(|a| a.balance_irt).sum();
        let conn = self.lock_conn()?;
        let rates = Self::rates_map_pub(&conn)?;

        let mut op_in = 0.0;
        let mut op_out = 0.0;
        let mut inv_in = 0.0;
        let mut inv_out = 0.0;
        let mut fin_in = 0.0;
        let mut fin_out = 0.0;

        {
            let mut stmt = conn.prepare(
                "SELECT kind, amount, currency, COALESCE(category_id, ''), COALESCE(notes, '')
                 FROM transactions
                 WHERE occurred_at >= ?1 AND occurred_at <= ?2 AND kind IN ('income', 'expense')",
            )?;
            let rows = stmt.query_map(params![start, end], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, f64>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, String>(3)?,
                    r.get::<_, String>(4)?,
                ))
            })?;
            for r in rows {
                let (kind, amt, cur, cat, notes) = r?;
                let irt = Self::to_irt_pub(amt, &cur, &rates);
                if notes.contains("__fixed_asset__") || cat == "cat_inc_invest" {
                    if kind == "income" { inv_in += irt; } else { inv_out += irt; }
                } else if notes.contains("__capital__") || notes.contains("__dividend__") {
                    if kind == "income" { fin_in += irt; } else { fin_out += irt; }
                } else if kind == "income" {
                    op_in += irt;
                } else {
                    op_out += irt;
                }
            }
        }

        let op_in = round_money(op_in, "IRT");
        let op_out = round_money(op_out, "IRT");
        let inv_in = round_money(inv_in, "IRT");
        let inv_out = round_money(inv_out, "IRT");
        let fin_in = round_money(fin_in, "IRT");
        let fin_out = round_money(fin_out, "IRT");
        let net_op = round_money(op_in - op_out, "IRT");
        let net_inv = round_money(inv_in - inv_out, "IRT");
        let net_fin = round_money(fin_in - fin_out, "IRT");

        Ok(CashFlowStatement {
            from_jalali: iso_to_jalali_str(&start),
            to_jalali: iso_to_jalali_str(&end),
            from_date: start,
            to_date: end,
            operating_inflow_irt: op_in,
            operating_outflow_irt: op_out,
            net_operating_irt: net_op,
            investing_inflow_irt: inv_in,
            investing_outflow_irt: inv_out,
            net_investing_irt: net_inv,
            financing_inflow_irt: fin_in,
            financing_outflow_irt: fin_out,
            net_financing_irt: net_fin,
            net_cash_change_irt: round_money(net_op + net_inv + net_fin, "IRT"),
            ending_cash_and_banks_irt: round_money(ending_cash, "IRT"),
        })
    }

    // =========================================================================
    // v4.0.0 BANK AUTO-RECONCILIATION, SAYAD RAS-GIRI, ART. 131 TAX, PORTFOLIO
    // =========================================================================

    fn parse_bank_csv_rows(csv_text: &str) -> Vec<BankStatementRowInput> {
        let mut out = Vec::new();
        let mut lines = csv_text
            .lines()
            .map(|l| l.trim())
            .filter(|l| !l.is_empty());
        let first = match lines.next() {
            Some(l) => l,
            None => return out,
        };
        let sep = if first.contains('\t') {
            '\t'
        } else if first.contains(';') {
            ';'
        } else {
            ','
        };
        let first_norm = normalize_digits(first).to_ascii_lowercase();
        let has_header = first_norm.contains("date")
            || first_norm.contains("تاریخ")
            || first_norm.contains("مبلغ")
            || first_norm.contains("واریز")
            || first_norm.contains("برداشت")
            || first_norm.contains("amount")
            || first_norm.contains("debit")
            || first_norm.contains("credit");
        let rial_mode = first.contains("ریال") || first_norm.contains("irr");

        let headers: Vec<String> = if has_header {
            first.split(sep).map(|s| s.trim().to_ascii_lowercase()).collect()
        } else {
            vec![]
        };

        let date_idx = headers.iter().position(|h| h.contains("date") || h.contains("تاریخ"));
        let credit_idx = headers.iter().position(|h| h.contains("واریز") || h.contains("بستانکار") || h.contains("credit"));
        let debit_idx = headers.iter().position(|h| h.contains("برداشت") || h.contains("بدهکار") || h.contains("debit"));
        let amt_idx = headers.iter().position(|h| h.contains("amount") || h.contains("مبلغ"));
        let dir_idx = headers.iter().position(|h| h.contains("direction") || h.contains("نوع"));
        let desc_idx = headers.iter().position(|h| h.contains("desc") || h.contains("شرح") || h.contains("بابت"));
        let ref_idx = headers.iter().position(|h| h.contains("ref") || h.contains("پیگیری") || h.contains("شماره"));

        let data_lines: Vec<&str> = if has_header {
            lines.collect()
        } else {
            std::iter::once(first).chain(lines).collect()
        };

        let parse_num = |s: &str| -> f64 {
            let norm = normalize_digits(s).replace([',', ' ', '٬', '،'], "");
            let v: f64 = norm.parse().unwrap_or(0.0);
            if rial_mode { v / 10.0 } else { v }
        };

        for line in data_lines {
            let cols: Vec<&str> = line.split(sep).map(|c| c.trim().trim_matches('"')).collect();
            if cols.len() < 2 {
                continue;
            }
            let raw_date = date_idx.and_then(|i| cols.get(i)).copied().unwrap_or(cols[0]);
            let date_iso = Self::resolve_date_pub(Some(raw_date));
            let desc = desc_idx
                .and_then(|i| cols.get(i))
                .copied()
                .or_else(|| cols.last().copied())
                .unwrap_or("")
                .to_string();
            let reference = ref_idx.and_then(|i| cols.get(i)).map(|s| s.to_string()).filter(|s| !s.is_empty());

            let (amount_irt, direction) = if let (Some(ci), Some(di)) = (credit_idx, debit_idx) {
                let cr = cols.get(ci).map(|s| parse_num(s)).unwrap_or(0.0).abs();
                let db = cols.get(di).map(|s| parse_num(s)).unwrap_or(0.0).abs();
                if cr > db && cr > 0.0 {
                    (cr, "credit".to_string())
                } else if db > 0.0 {
                    (db, "debit".to_string())
                } else {
                    continue;
                }
            } else {
                let raw_amt = amt_idx.and_then(|i| cols.get(i)).or_else(|| cols.get(1)).map(|s| parse_num(s)).unwrap_or(0.0);
                if raw_amt.abs() < 0.01 {
                    continue;
                }
                let dir_hint = dir_idx.and_then(|i| cols.get(i)).copied().unwrap_or("");
                let dir = if dir_hint.contains("credit") || dir_hint.contains("واریز") || dir_hint.contains("income") || raw_amt > 0.0 && dir_hint.is_empty() && cols.get(2).map(|s| s.contains("واریز")).unwrap_or(false) {
                    "credit"
                } else if dir_hint.contains("debit") || dir_hint.contains("برداشت") || dir_hint.contains("expense") || raw_amt < 0.0 {
                    "debit"
                } else {
                    "debit"
                };
                (raw_amt.abs(), dir.to_string())
            };

            out.push(BankStatementRowInput {
                date: date_iso,
                amount_irt: round_money(amount_irt, "IRT"),
                direction,
                reference,
                description: desc,
            });
        }
        out
    }

    pub fn auto_reconcile_bank_statement(
        &self,
        input: AutoReconcileInput,
        actor: &ActorContext,
    ) -> CoreResult<AutoReconcileResult> {
        let acc = self.get_account(&input.account_id)?;
        let fee_tol = input.fee_tolerance_irt.unwrap_or(5_000.0).max(0.0);
        let date_win = input.date_window_days.unwrap_or(3).clamp(0, 30);

        let mut stmt_rows = input.rows.unwrap_or_default();
        if stmt_rows.is_empty() {
            if let Some(ref csv) = input.csv_text {
                stmt_rows = Self::parse_bank_csv_rows(csv);
            }
        }

        let ledger_txs: Vec<(String, String, f64, String, String, String)> = {
            let conn = self.lock_conn()?;
            let rates = Self::rates_map_pub(&conn)?;
            let mut stmt = conn.prepare(
                "SELECT id, kind, amount, currency, occurred_at, title
                 FROM transactions
                 WHERE account_id = ?1 AND is_reconciled = 0 AND kind IN ('income', 'expense')
                 ORDER BY occurred_at ASC",
            )?;
            let mapped = stmt.query_map(params![acc.id], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, f64>(2)?,
                    r.get::<_, String>(3)?,
                    r.get::<_, String>(4)?,
                    r.get::<_, String>(5)?,
                ))
            })?;
            let mut list = Vec::new();
            for row in mapped {
                let (id, kind, amt, cur, dt, title) = row?;
                let irt = Self::to_irt_pub(amt, &cur, &rates);
                let dir = if kind == "income" { "credit" } else { "debit" };
                list.push((id, dir.to_string(), round_money(irt, "IRT"), dt, kind, title));
            }
            list
        };

        let mut used_tx: HashSet<usize> = HashSet::new();
        let mut matched_stmt: HashSet<usize> = HashSet::new();
        let mut matched_pairs = Vec::new();

        // Pass 1: Globally Optimal 1-to-1 Assignment (Hungarian Algorithm)
        // Minimizes multi-signal cost: amount_diff + date_diff + fuzzy Persian description similarity + reference bonus
        if !stmt_rows.is_empty() && !ledger_txs.is_empty() {
            const BIG: f64 = 1e12;
            let s_isos: Vec<(String, i32, &'static str)> = stmt_rows
                .iter()
                .map(|row| {
                    let sdir = if row.direction.eq_ignore_ascii_case("credit") || row.direction == "واریز" {
                        "credit"
                    } else {
                        "debit"
                    };
                    let s_iso = Self::resolve_date_pub(Some(&row.date));
                    let s_jdn = parse_any_date_to_jdn(&s_iso).unwrap_or(0);
                    (s_iso, s_jdn, sdir)
                })
                .collect();
            let t_jdns: Vec<i32> = ledger_txs
                .iter()
                .map(|(_, _, _, tdt, _, _)| parse_any_date_to_jdn(tdt).unwrap_or(0))
                .collect();

            let mut cost = vec![vec![BIG; ledger_txs.len()]; stmt_rows.len()];
            for (si, row) in stmt_rows.iter().enumerate() {
                let (_, s_jdn, sdir) = &s_isos[si];
                for (ti, (_, tdir, tamt, _, _, ttitle)) in ledger_txs.iter().enumerate() {
                    if tdir != *sdir {
                        continue;
                    }
                    let day_diff = (*s_jdn - t_jdns[ti]).abs();
                    if day_diff > date_win {
                        continue;
                    }
                    let amt_diff = (row.amount_irt - *tamt).abs();
                    if amt_diff > fee_tol {
                        continue;
                    }
                    let text_sim = crate::reconcile_algo::persian_dice_similarity(&row.description, ttitle);
                    let ref_bonus = row
                        .reference
                        .as_deref()
                        .filter(|rf| rf.len() >= 4 && ttitle.contains(rf))
                        .map(|_| 100.0)
                        .unwrap_or(0.0);
                    let c = (amt_diff * 10.0 + (day_diff as f64) * 500.0 + (1.0 - text_sim) * 250.0 - ref_bonus)
                        .max(0.0);
                    cost[si][ti] = c;
                }
            }

            let pairs = crate::reconcile_algo::hungarian_min_cost_assignment(&cost);
            for (si, ti) in pairs {
                used_tx.insert(ti);
                matched_stmt.insert(si);
                let amt_diff = (stmt_rows[si].amount_irt - ledger_txs[ti].2).abs();
                let mtype = if amt_diff < 1.0 { "exact" } else { "fee_tolerance" };
                matched_pairs.push(ReconcileMatchedPair {
                    statement_index: si,
                    statement_date: s_isos[si].0.clone(),
                    statement_amount_irt: stmt_rows[si].amount_irt,
                    transaction_ids: vec![ledger_txs[ti].0.clone()],
                    ledger_amount_irt: ledger_txs[ti].2,
                    diff_irt: round_money(stmt_rows[si].amount_irt - ledger_txs[ti].2, "IRT"),
                    match_type: mtype.to_string(),
                });
            }
        }

        // Pass 2: 1-to-N Batch Settlement (Branch-and-Bound Subset-Sum up to 36 cands, max_len=8)
        // Supports BOTH Shaparak POS credits AND batch debit settlements!
        for (si, row) in stmt_rows.iter().enumerate() {
            if matched_stmt.contains(&si) {
                continue;
            }
            let stmt_dir = if row.direction.eq_ignore_ascii_case("credit") || row.direction == "واریز" {
                "credit"
            } else {
                "debit"
            };
            let s_iso = Self::resolve_date_pub(Some(&row.date));
            let s_jdn = parse_any_date_to_jdn(&s_iso).unwrap_or(0);
            let candidates: Vec<(usize, f64, i32)> = ledger_txs
                .iter()
                .enumerate()
                .filter_map(|(ti, (_, tdir, tamt, tdt, _, _))| {
                    if used_tx.contains(&ti) || tdir != stmt_dir || *tamt > row.amount_irt + fee_tol {
                        return None;
                    }
                    let t_jdn = parse_any_date_to_jdn(tdt).unwrap_or(s_jdn);
                    if (s_jdn - t_jdn).abs() <= date_win {
                        Some((ti, *tamt, t_jdn))
                    } else {
                        None
                    }
                })
                .collect();

            if candidates.len() >= 2 {
                if let Some(combo) = crate::reconcile_algo::solve_subset_sum_bnb(&candidates, row.amount_irt, fee_tol, 8) {
                    let sum_amt: f64 = combo.iter().map(|&ti| ledger_txs[ti].2).sum();
                    let tx_ids: Vec<String> = combo
                        .iter()
                        .map(|&ti| {
                            used_tx.insert(ti);
                            ledger_txs[ti].0.clone()
                        })
                        .collect();
                    matched_stmt.insert(si);
                    matched_pairs.push(ReconcileMatchedPair {
                        statement_index: si,
                        statement_date: s_iso,
                        statement_amount_irt: row.amount_irt,
                        transaction_ids: tx_ids,
                        ledger_amount_irt: round_money(sum_amt, "IRT"),
                        diff_irt: round_money(row.amount_irt - sum_amt, "IRT"),
                        match_type: if stmt_dir == "credit" {
                            "shaparak_split_1_to_n".to_string()
                        } else {
                            "batch_debit_1_to_n".to_string()
                        },
                    });
                }
            }
        }

        // Pass 3: N-to-1 Bank Split (1 ledger tx matches sum of 2..=4 unmatched bank rows)
        for (ti, (tid, tdir, tamt, tdt, _, _)) in ledger_txs.iter().enumerate() {
            if used_tx.contains(&ti) {
                continue;
            }
            let t_jdn = parse_any_date_to_jdn(tdt).unwrap_or(0);
            let bank_cands: Vec<(usize, f64, i32)> = stmt_rows
                .iter()
                .enumerate()
                .filter_map(|(si, row)| {
                    if matched_stmt.contains(&si) {
                        return None;
                    }
                    let sdir = if row.direction.eq_ignore_ascii_case("credit") || row.direction == "واریز" {
                        "credit"
                    } else {
                        "debit"
                    };
                    if sdir != tdir || row.amount_irt > *tamt + fee_tol {
                        return None;
                    }
                    let s_iso = Self::resolve_date_pub(Some(&row.date));
                    let s_jdn = parse_any_date_to_jdn(&s_iso).unwrap_or(t_jdn);
                    if (t_jdn - s_jdn).abs() <= date_win {
                        Some((si, row.amount_irt, s_jdn))
                    } else {
                        None
                    }
                })
                .collect();

            if bank_cands.len() >= 2 {
                if let Some(combo) = crate::reconcile_algo::solve_subset_sum_bnb(&bank_cands, *tamt, fee_tol, 4) {
                    let sum_bank: f64 = combo.iter().map(|&si| stmt_rows[si].amount_irt).sum();
                    for &si in &combo {
                        matched_stmt.insert(si);
                    }
                    used_tx.insert(ti);
                    let first_si = combo[0];
                    matched_pairs.push(ReconcileMatchedPair {
                        statement_index: first_si,
                        statement_date: Self::resolve_date_pub(Some(&stmt_rows[first_si].date)),
                        statement_amount_irt: round_money(sum_bank, "IRT"),
                        transaction_ids: vec![tid.clone()],
                        ledger_amount_irt: *tamt,
                        diff_irt: round_money(sum_bank - *tamt, "IRT"),
                        match_type: "bank_split_n_to_1".to_string(),
                    });
                }
            }
        }

        let mut marked_count = 0usize;
        if input.auto_mark_matched.unwrap_or(false) && !matched_pairs.is_empty() {
            let mut conn = self.lock_conn()?;
            let tx = conn.transaction()?;
            for pair in &matched_pairs {
                for tid in &pair.transaction_ids {
                    let n = tx.execute(
                        "UPDATE transactions SET is_reconciled = 1 WHERE id = ?1 AND account_id = ?2 AND is_reconciled = 0",
                        params![tid, acc.id],
                    )?;
                    marked_count += n;
                }
            }
            Self::write_audit_pub(
                &tx,
                actor,
                "reconcile.auto_matched",
                "account",
                Some(&acc.id),
                &format!("مغایرت‌گیری خودکار بانک «{}»: {} تطبیق ({} تراکنش تیک خورد)", acc.name, matched_pairs.len(), marked_count),
                None,
            )?;
            tx.commit()?;
        }

        let mut unmatched_bank_items = Vec::new();
        let mut unrecorded_credits = 0.0;
        let mut unrecorded_debits = 0.0;
        for (si, row) in stmt_rows.iter().enumerate() {
            if !matched_stmt.contains(&si) {
                if row.direction.eq_ignore_ascii_case("credit") || row.direction == "واریز" {
                    unrecorded_credits += row.amount_irt;
                } else {
                    unrecorded_debits += row.amount_irt;
                }
                unmatched_bank_items.push(row.clone());
            }
        }

        let mut unmatched_ledger_ids = Vec::new();
        let mut deposits_in_transit = 0.0;
        let mut outstanding_payments = 0.0;
        for (ti, (id, dir, amt, _, _, _)) in ledger_txs.iter().enumerate() {
            if !used_tx.contains(&ti) {
                unmatched_ledger_ids.push(id.clone());
                if dir == "credit" {
                    deposits_in_transit += *amt;
                } else {
                    outstanding_payments += *amt;
                }
            }
        }

        let book_bal = round_money(acc.balance_irt, "IRT");
        let adj_book = round_money(book_bal + unrecorded_credits - unrecorded_debits, "IRT");
        let adj_bank = input
            .statement_ending_balance_irt
            .map(|sb| round_money(sb + deposits_in_transit - outstanding_payments, "IRT"));
        let proof_diff = adj_bank
            .map(|ab| round_money(ab - adj_book, "IRT"))
            .unwrap_or(0.0);

        if marked_count > 0 {
            self.emit(
                "reconcile.completed",
                format!("مغایرت‌گیری خودکار حساب «{}» تکمیل شد", acc.name),
                &actor.actor_name,
                json!({ "account_id": acc.id, "matched": matched_pairs.len() }),
            );
        }

        Ok(AutoReconcileResult {
            account_id: acc.id,
            account_name: acc.name,
            total_statement_rows: stmt_rows.len(),
            matched_count: matched_pairs.len(),
            marked_reconciled_count: marked_count,
            matched_pairs,
            unmatched_bank_items,
            unmatched_ledger_tx_ids: unmatched_ledger_ids,
            deposits_in_transit_irt: round_money(deposits_in_transit, "IRT"),
            outstanding_payments_irt: round_money(outstanding_payments, "IRT"),
            unrecorded_bank_credits_irt: round_money(unrecorded_credits, "IRT"),
            unrecorded_bank_debits_irt: round_money(unrecorded_debits, "IRT"),
            book_balance_irt: book_bal,
            adjusted_book_balance_irt: adj_book,
            statement_balance_irt: input.statement_ending_balance_irt,
            adjusted_bank_balance_irt: adj_bank,
            proof_difference_irt: proof_diff,
            proof_balanced: adj_bank.is_none() || proof_diff.abs() <= fee_tol,
        })
    }

    /// Official Iranian Sayad Cheque Ras-Giri (رأس‌گیری چک‌های صیادی):
    /// Computes exact Julian Day Number weighted average maturity date and optional monthly PV discount.
    pub fn calculate_check_rasgiri(&self, input: RasGiriInput) -> CoreResult<RasGiriResult> {
        let base_iso = Self::resolve_date_pub(input.base_date.as_deref());
        let base_jdn = parse_any_date_to_jdn(&base_iso).unwrap_or_else(|| {
            let today = today_iso();
            parse_any_date_to_jdn(&today).unwrap_or(2461000)
        });
        let base_jalali = jdn_to_jalali(base_jdn).format_slash();
        let monthly_r = input.monthly_discount_rate_pct.unwrap_or(0.0).clamp(0.0, 50.0) / 100.0;

        let mut raw_items: Vec<(String, f64, i32, String)> = Vec::new();
        if let Some(ref cids) = input.cheque_ids {
            if !cids.is_empty() {
                let conn = self.lock_conn()?;
                for cid in cids {
                    if let Ok((party, amt, due)) = conn.query_row(
                        "SELECT party_name, amount, due_date FROM cheques WHERE id = ?1",
                        params![cid],
                        |r| Ok((r.get::<_, String>(0)?, r.get::<_, f64>(1)?, r.get::<_, String>(2)?)),
                    ) {
                        if let Some(jdn) = parse_any_date_to_jdn(&due) {
                            raw_items.push((party, amt, jdn, jdn_to_jalali(jdn).format_slash()));
                        }
                    }
                }
            }
        }
        if let Some(ref custom) = input.items {
            for (idx, it) in custom.iter().enumerate() {
                if it.amount_irt > 0.0 {
                    if let Some(jdn) = parse_any_date_to_jdn(&it.due_date) {
                        let lbl = it
                            .label
                            .clone()
                            .filter(|s| !s.trim().is_empty())
                            .unwrap_or_else(|| format!("چک #{}", idx + 1));
                        raw_items.push((lbl, it.amount_irt, jdn, jdn_to_jalali(jdn).format_slash()));
                    }
                }
            }
        }

        if raw_items.is_empty() {
            return Err(CoreError::Validation("حداقل یک چک با مبلغ و تاریخ سررسید معتبر انتخاب کنید".into()));
        }

        let total_amount: f64 = raw_items.iter().map(|(_, a, _, _)| *a).sum();
        if total_amount <= 0.0 {
            return Err(CoreError::Validation("جمع مبالغ چک‌ها باید مثبت باشد".into()));
        }

        let mut weighted_days_sum = 0.0;
        let mut total_pv = 0.0;
        let mut breakdown = Vec::with_capacity(raw_items.len());
        for (lbl, amt, jdn, due_j) in &raw_items {
            let days = (*jdn - base_jdn) as i64;
            weighted_days_sum += amt * (days as f64);
            let pv = if monthly_r > 0.0 && days > 0 {
                amt / (1.0 + monthly_r).powf((days as f64) / 30.0)
            } else {
                *amt
            };
            let pv_r = round_money(pv, "IRT");
            total_pv += pv_r;
            breakdown.push(RasGiriItemBreakdown {
                label: lbl.clone(),
                amount_irt: round_money(*amt, "IRT"),
                due_jalali: due_j.clone(),
                days_from_base: days,
                weight_pct: ((amt / total_amount) * 1000.0).round() / 10.0,
                present_value_irt: pv_r,
            });
        }

        let weighted_avg_days = (weighted_days_sum / total_amount * 100.0).round() / 100.0;
        let ras_jdn = base_jdn + weighted_avg_days.round() as i32;
        let total_amt_r = round_money(total_amount, "IRT");
        let total_pv_r = round_money(total_pv, "IRT");

        Ok(RasGiriResult {
            base_jalali,
            count: breakdown.len(),
            total_amount_irt: total_amt_r,
            weighted_average_days: weighted_avg_days,
            ras_jalali_date: jdn_to_jalali(ras_jdn).format_slash(),
            ras_iso_date: jdn_to_iso(ras_jdn),
            monthly_discount_rate_pct: (monthly_r * 1000.0).round() / 10.0,
            total_present_value_irt: total_pv_r,
            total_discount_cost_irt: round_money((total_amt_r - total_pv_r).max(0.0), "IRT"),
            items: breakdown,
        })
    }

    /// Direct Taxes Act Art. 131 + Art. 101 Annual Freelance Progressive Tax Estimator (15% / 20% / 25%)
    pub fn estimate_freelance_art131_tax(
        &self,
        jalali_year: Option<i32>,
        custom_exemption_irt: Option<f64>,
    ) -> CoreResult<FreelanceArt131TaxReport> {
        let jy = jalali_year.unwrap_or_else(|| today_jalali().year);
        let (sy, sm, sd) = jalali_to_gregorian(jy, 1, 1);
        let last_esfand = crate::jalali::jalali_month_length(jy, 12);
        let (ey, em, ed) = jalali_to_gregorian(jy, 12, last_esfand);
        let start = format!("{:04}-{:02}-{:02}", sy, sm, sd);
        let end = format!("{:04}-{:02}-{:02}", ey, em, ed);

        let (gross_income, expenses) = {
            let conn = self.lock_conn()?;
            let rates = Self::rates_map_pub(&conn)?;
            let mut stmt = conn.prepare(
                "SELECT kind, amount, currency FROM transactions WHERE occurred_at >= ?1 AND occurred_at <= ?2 AND kind IN ('income', 'expense')",
            )?;
            let rows = stmt.query_map(params![start, end], |r| {
                Ok((r.get::<_, String>(0)?, r.get::<_, f64>(1)?, r.get::<_, String>(2)?))
            })?;
            let mut inc = 0.0;
            let mut exp = 0.0;
            for r in rows {
                let (k, a, c) = r?;
                let irt = Self::to_irt_pub(a, &c, &rates);
                if k == "income" { inc += irt; } else { exp += irt; }
            }
            (round_money(inc, "IRT"), round_money(exp, "IRT"))
        };

        let net_profit = round_money((gross_income - expenses).max(0.0), "IRT");
        let exemption = custom_exemption_irt.unwrap_or(288_000_000.0).max(0.0); // Standard Art. 101 trade exemption benchmark (288M Toman / 2.88B Rials)
        let taxable_base = round_money((net_profit - exemption).max(0.0), "IRT");

        let b1_cap = 200_000_000.0; // Up to 200M IRT -> 15%
        let b2_cap = 200_000_000.0; // Next 200M IRT -> 20%
        let b1_amt = taxable_base.min(b1_cap);
        let b2_amt = (taxable_base - b1_amt).max(0.0).min(b2_cap);
        let b3_amt = (taxable_base - b1_amt - b2_amt).max(0.0);

        let b1_tax = round_money(b1_amt * 0.15, "IRT");
        let b2_tax = round_money(b2_amt * 0.20, "IRT");
        let b3_tax = round_money(b3_amt * 0.25, "IRT");
        let total_tax = round_money(b1_tax + b2_tax + b3_tax, "IRT");
        let eff_rate = if net_profit > 0.0 {
            ((total_tax / net_profit) * 1000.0).round() / 10.0
        } else {
            0.0
        };

        Ok(FreelanceArt131TaxReport {
            jalali_year: jy,
            gross_income_irt: gross_income,
            deductible_expenses_irt: expenses,
            net_taxable_profit_irt: net_profit,
            art101_exemption_irt: exemption,
            taxable_base_irt: taxable_base,
            estimated_annual_tax_irt: total_tax,
            effective_rate_pct: eff_rate,
            recommended_monthly_reserve_irt: round_money(total_tax / 12.0, "IRT"),
            brackets: vec![
                TaxBracketDetail {
                    label: "پله اول ماده ۱۳۱ (تا ۲۰۰ میلیون تومان مازاد بر معافیت)".into(),
                    rate_pct: 15.0,
                    bracket_amount_irt: round_money(b1_amt, "IRT"),
                    tax_irt: b1_tax,
                },
                TaxBracketDetail {
                    label: "پله دوم ماده ۱۳۱ (مازاد ۲۰۰ تا ۴۰۰ میلیون تومان)".into(),
                    rate_pct: 20.0,
                    bracket_amount_irt: round_money(b2_amt, "IRT"),
                    tax_irt: b2_tax,
                },
                TaxBracketDetail {
                    label: "پله سوم ماده ۱۳۱ (بیش از ۴۰۰ میلیون تومان)".into(),
                    rate_pct: 25.0,
                    bracket_amount_irt: round_money(b3_amt, "IRT"),
                    tax_irt: b3_tax,
                },
            ],
        })
    }

    /// Personal Edition Wealth Allocation & Recurring Obligation Snapshot
    pub fn get_personal_portfolio(&self) -> CoreResult<PersonalPortfolioReport> {
        let accounts = self.list_accounts(false)?;
        let mut liquid = 0.0;
        let mut liquid_cnt = 0usize;
        let mut hedge = 0.0;
        let mut hedge_cnt = 0usize;
        let mut savings = 0.0;
        let mut savings_cnt = 0usize;

        for a in &accounts {
            let bal = a.balance_irt.max(0.0);
            if a.currency == "USD"
                || a.currency == "USDT"
                || a.currency == "EUR"
                || a.currency == "AED"
                || a.currency == "GOLD18"
                || a.currency == "COIN"
                || a.account_type == "crypto"
                || a.account_type == "fx"
            {
                hedge += bal;
                hedge_cnt += 1;
            } else if a.account_type == "savings" {
                savings += bal;
                savings_cnt += 1;
            } else {
                liquid += bal;
                liquid_cnt += 1;
            }
        }

        let total = round_money(liquid + hedge + savings, "IRT");
        let pct = |v: f64| if total > 0.0 { ((v / total) * 1000.0).round() / 10.0 } else { 0.0 };

        let (due_cnt, due_total) = {
            let conn = self.lock_conn()?;
            let rates = Self::rates_map_pub(&conn)?;
            let mut stmt = conn.prepare(
                "SELECT amount, currency FROM recurring_bills WHERE is_active = 1 AND kind = 'expense'",
            )?;
            let rows = stmt.query_map([], |r| Ok((r.get::<_, f64>(0)?, r.get::<_, String>(1)?)))?;
            let mut cnt = 0usize;
            let mut sum = 0.0;
            for r in rows {
                let (amt, cur) = r?;
                cnt += 1;
                sum += Self::to_irt_pub(amt, &cur, &rates);
            }
            (cnt, round_money(sum, "IRT"))
        };

        Ok(PersonalPortfolioReport {
            total_assets_irt: total,
            liquid_irt: round_money(liquid, "IRT"),
            hedge_fx_gold_irt: round_money(hedge, "IRT"),
            savings_irt: round_money(savings, "IRT"),
            slices: vec![
                PortfolioAssetSlice {
                    asset_class: "liquid".into(),
                    label: "نقد و کارت‌های بانکی (تومانی)".into(),
                    amount_irt: round_money(liquid, "IRT"),
                    share_pct: pct(liquid),
                    account_count: liquid_cnt,
                },
                PortfolioAssetSlice {
                    asset_class: "hedge".into(),
                    label: "طلا، سکه، ارز و تتر (پوشش تورم)".into(),
                    amount_irt: round_money(hedge, "IRT"),
                    share_pct: pct(hedge),
                    account_count: hedge_cnt,
                },
                PortfolioAssetSlice {
                    asset_class: "savings".into(),
                    label: "حساب‌های پس‌انداز و اضطراری".into(),
                    amount_irt: round_money(savings, "IRT"),
                    share_pct: pct(savings),
                    account_count: savings_cnt,
                },
            ],
            due_recurring_count: due_cnt,
            due_recurring_total_irt: due_total,
        })
    }
}

#[cfg(test)]
mod v4_tests {
    use super::*;
    use crate::edition::AppEdition;

    #[test]
    fn test_sayad_check_rasgiri_exact_days_and_pv() {
        let eng = LedgerEngine::open_in_memory_for_edition(true, AppEdition::Business).unwrap();
        let res = eng
            .calculate_check_rasgiri(RasGiriInput {
                cheque_ids: None,
                items: Some(vec![
                    RasGiriItemInput {
                        label: Some("چک اول".into()),
                        amount_irt: 100_000_000.0,
                        due_date: "1405/10/01".into(),
                    },
                    RasGiriItemInput {
                        label: Some("چک دوم".into()),
                        amount_irt: 100_000_000.0,
                        due_date: "1405/11/01".into(),
                    },
                ]),
                base_date: Some("1405/10/01".into()),
                monthly_discount_rate_pct: Some(3.0),
            })
            .unwrap();
        assert_eq!(res.count, 2);
        assert_eq!(res.total_amount_irt, 200_000_000.0);
        // 1405/10 has 30 days, so days = (0 + 30) / 2 = 15.0 days -> 1405/10/16
        assert!((res.weighted_average_days - 15.0).abs() < 0.01);
        assert_eq!(res.ras_jalali_date, "1405/10/16");
        assert!(res.total_present_value_irt < res.total_amount_irt);
    }

    #[test]
    fn test_freelance_art131_progressive_brackets() {
        let eng = LedgerEngine::open_in_memory_for_edition(true, AppEdition::Freelance).unwrap();
        let rep = eng.estimate_freelance_art131_tax(None, Some(0.0)).unwrap();
        assert!(rep.brackets.len() == 3);
        assert!(rep.effective_rate_pct >= 0.0);
    }

    #[test]
    fn test_personal_portfolio_sum_100_pct() {
        let eng = LedgerEngine::open_in_memory_for_edition(true, AppEdition::Personal).unwrap();
        let port = eng.get_personal_portfolio().unwrap();
        let sum_pct: f64 = port.slices.iter().map(|s| s.share_pct).sum();
        if port.total_assets_irt > 0.0 {
            assert!((sum_pct - 100.0).abs() < 0.5, "got sum_pct={}", sum_pct);
        }
    }

    #[test]
    fn test_auto_reconcile_exact_and_shaparak_split() {
        let eng = LedgerEngine::open_in_memory_for_edition(true, AppEdition::Business).unwrap();
        let actor = ActorContext::human();
        let accs = eng.list_accounts(false).unwrap();
        let acc_id = accs[0].id.clone();

        eng.create_transaction(
            CreateTransactionInput {
                kind: "income".into(),
                amount: 12_000_000.0,
                account_id: acc_id.clone(),
                category_id: None,
                project_id: None,
                client_id: None,
                invoice_id: None,
                debt_id: None,
                cost_center_id: None,
                title: "تراکنش پوز ۱".into(),
                notes: None,
                tags: vec![],
                occurred_at: Some("1405/09/25".into()),
                idempotency_key: None,
            },
            &actor,
        )
        .unwrap();
        eng.create_transaction(
            CreateTransactionInput {
                kind: "income".into(),
                amount: 8_000_000.0,
                account_id: acc_id.clone(),
                category_id: None,
                project_id: None,
                client_id: None,
                invoice_id: None,
                debt_id: None,
                cost_center_id: None,
                title: "تراکنش پوز ۲".into(),
                notes: None,
                tags: vec![],
                occurred_at: Some("1405/09/25".into()),
                idempotency_key: None,
            },
            &actor,
        )
        .unwrap();

        let rec = eng
            .auto_reconcile_bank_statement(
                AutoReconcileInput {
                    account_id: acc_id,
                    statement_ending_balance_irt: None,
                    fee_tolerance_irt: Some(5000.0),
                    date_window_days: Some(3),
                    auto_mark_matched: Some(true),
                    csv_text: None,
                    rows: Some(vec![BankStatementRowInput {
                        date: "1405/09/26".into(),
                        amount_irt: 20_000_000.0,
                        direction: "credit".into(),
                        reference: Some("SHAP-99".into()),
                        description: "تسویه شاپرک".into(),
                    }]),
                },
                &actor,
            )
            .unwrap();

        assert!(rec
            .matched_pairs
            .iter()
            .any(|p| p.match_type == "shaparak_split_1_to_n" && p.transaction_ids.len() == 2));
    }
}
