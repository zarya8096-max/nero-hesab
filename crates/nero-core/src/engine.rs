use crate::db::{open_connection, open_in_memory};
use crate::edition::AppEdition;
use crate::error::{CoreError, CoreResult};
use crate::jalali::{
    current_jalali_month, iso_to_jalali_str, jalali_month_bounds, jalali_month_length,
    jalali_month_name, jalali_str_to_iso, jalali_to_gregorian, parse_jalali_month,
    prev_jalali_months, today_iso, today_jalali,
};
use crate::models::*;
use crate::persian_nlp::parse_persian_transaction;
use crate::seed::{
    seed_business_demo_data, seed_corporate_demo_data, seed_defaults_if_empty, seed_demo_data,
    seed_for_edition_if_brand_new, seed_personal_demo_data,
};
use chrono::{Datelike, Duration, NaiveDate, Utc};
use rand::Rng;
use rusqlite::{params, Connection, OptionalExtension};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, Mutex};
use uuid::Uuid;

pub type EventListener = Arc<dyn Fn(DomainEvent) + Send + Sync>;

#[derive(Clone)]
pub struct LedgerEngine {
    conn: Arc<Mutex<Connection>>,
    listeners: Arc<Mutex<Vec<EventListener>>>,
    edition: AppEdition,
}

impl LedgerEngine {
    pub fn open(path: &Path) -> CoreResult<Self> {
        Self::open_for_edition(path, AppEdition::from_env_or(AppEdition::Freelance))
    }

    pub fn open_for_edition(path: &Path, edition: AppEdition) -> CoreResult<Self> {
        let conn = open_connection(path)?;
        seed_for_edition_if_brand_new(&conn, edition)?;
        Ok(Self {
            conn: Arc::new(Mutex::new(conn)),
            listeners: Arc::new(Mutex::new(Vec::new())),
            edition,
        })
    }

    pub fn open_in_memory(with_demo: bool) -> CoreResult<Self> {
        Self::open_in_memory_for_edition(with_demo, AppEdition::Freelance)
    }

    pub fn open_in_memory_for_edition(with_demo: bool, edition: AppEdition) -> CoreResult<Self> {
        let conn = open_in_memory()?;
        if with_demo {
            match edition {
                AppEdition::Personal => seed_personal_demo_data(&conn)?,
                AppEdition::Freelance => seed_demo_data(&conn)?,
                AppEdition::Business => seed_business_demo_data(&conn)?,
                AppEdition::Corporate => seed_corporate_demo_data(&conn)?,
            }
        } else {
            seed_defaults_if_empty(&conn)?;
        }
        Ok(Self {
            conn: Arc::new(Mutex::new(conn)),
            listeners: Arc::new(Mutex::new(Vec::new())),
            edition,
        })
    }

    pub fn edition(&self) -> AppEdition {
        self.edition
    }

    pub fn subscribe(&self, listener: EventListener) {
        if let Ok(mut guard) = self.listeners.lock() {
            guard.push(listener);
        }
    }

    pub(crate) fn emit(&self, event_type: &str, summary_fa: impl Into<String>, actor: impl Into<String>, payload: Value) {
        let evt = DomainEvent {
            event_type: event_type.to_string(),
            summary_fa: summary_fa.into(),
            actor: actor.into(),
            payload,
            timestamp: Utc::now().to_rfc3339(),
        };
        if let Ok(guard) = self.listeners.lock() {
            for l in guard.iter() {
                l(evt.clone());
            }
        }
    }

    pub(crate) fn lock_conn(&self) -> CoreResult<std::sync::MutexGuard<'_, Connection>> {
        self.conn
            .lock()
            .map_err(|_| CoreError::Internal("Database lock poisoned".into()))
    }

    pub(crate) fn resolve_date_pub(input: Option<&str>) -> String {
        Self::resolve_date(input)
    }

    pub(crate) fn rates_map_pub(conn: &Connection) -> CoreResult<HashMap<String, f64>> {
        Self::rates_map(conn)
    }

    pub(crate) fn to_irt_pub(amount: f64, currency: &str, rates: &HashMap<String, f64>) -> f64 {
        Self::to_irt(amount, currency, rates)
    }

    pub(crate) fn write_audit_pub(
        conn: &Connection,
        actor: &ActorContext,
        action: &str,
        entity_type: &str,
        entity_id: Option<&str>,
        summary: &str,
        details: Option<Value>,
    ) -> CoreResult<()> {
        Self::write_audit(conn, actor, action, entity_type, entity_id, summary, details)
    }

    fn resolve_date(input: Option<&str>) -> String {
        match input.map(str::trim).filter(|s| !s.is_empty()) {
            None => today_iso(),
            Some(s) => {
                if s.contains('/') {
                    jalali_str_to_iso(s).unwrap_or_else(today_iso)
                } else if NaiveDate::parse_from_str(s.get(0..10).unwrap_or(s), "%Y-%m-%d").is_ok() {
                    s.get(0..10).unwrap_or(s).to_string()
                } else {
                    today_iso()
                }
            }
        }
    }

    fn rates_map(conn: &Connection) -> CoreResult<HashMap<String, f64>> {
        let mut stmt = conn.prepare("SELECT currency, rate_to_irt FROM exchange_rates")?;
        let mut map = HashMap::new();
        map.insert("IRT".to_string(), 1.0);
        map.insert("IRR".to_string(), 0.1);
        let rows = stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, f64>(1)?)))?;
        for r in rows {
            let (c, v) = r?;
            map.insert(c, v);
        }
        Ok(map)
    }

    fn to_irt(amount: f64, currency: &str, rates: &HashMap<String, f64>) -> f64 {
        let cur = normalize_currency(currency);
        let rate = rates.get(&cur).copied().unwrap_or(1.0);
        round_money(amount * rate, "IRT")
    }

    fn write_audit(
        conn: &Connection,
        actor: &ActorContext,
        action: &str,
        entity_type: &str,
        entity_id: Option<&str>,
        summary: &str,
        details: Option<Value>,
    ) -> CoreResult<()> {
        let id = format!("aud_{}", Uuid::new_v4().simple());
        let actor_type = if actor.is_human {
            "human"
        } else if actor.source == "ai_copilot" {
            "ai_copilot"
        } else {
            "agent"
        };
        let details_json = details.map(|d| d.to_string());
        conn.execute(
            "INSERT INTO audit_logs (id, actor_type, actor_name, action, entity_type, entity_id, summary, details_json, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            params![id, actor_type, actor.actor_name, action, entity_type, entity_id, summary, details_json, Utc::now().to_rfc3339()],
        )?;
        Ok(())
    }

    // =========================================================================
    // EXCHANGE RATES
    // =========================================================================

    pub fn list_exchange_rates(&self) -> CoreResult<Vec<ExchangeRate>> {
        let conn = self.lock_conn()?;
        let mut stmt = conn.prepare(
            "SELECT currency, rate_to_irt, updated_at, source FROM exchange_rates ORDER BY CASE currency WHEN 'IRT' THEN 1 WHEN 'USD' THEN 2 WHEN 'USDT' THEN 3 WHEN 'EUR' THEN 4 WHEN 'AED' THEN 5 ELSE 6 END",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok(ExchangeRate {
                currency: r.get(0)?,
                rate_to_irt: r.get(1)?,
                updated_at: r.get(2)?,
                source: r.get(3)?,
            })
        })?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    }

    pub fn upsert_exchange_rate(&self, currency: &str, rate_to_irt: f64, source: &str, actor: &ActorContext) -> CoreResult<ExchangeRate> {
        if !rate_to_irt.is_finite() || rate_to_irt <= 0.0 {
            return Err(CoreError::Validation("نرخ ارز باید عددی مثبت باشد".into()));
        }
        let cur = normalize_currency(currency);
        let now = Utc::now().to_rfc3339();
        {
            let conn = self.lock_conn()?;
            conn.execute(
                "INSERT INTO exchange_rates (currency, rate_to_irt, updated_at, source)
                 VALUES (?1, ?2, ?3, ?4)
                 ON CONFLICT(currency) DO UPDATE SET rate_to_irt = excluded.rate_to_irt, updated_at = excluded.updated_at, source = excluded.source",
                params![cur, rate_to_irt, now, source],
            )?;
            let summary = format!("بروزرسانی نرخ ارز {} به {} تومان", cur, rate_to_irt as i64);
            Self::write_audit(&conn, actor, "rate.updated", "exchange_rate", Some(&cur), &summary, None)?;
        }
        let rate = ExchangeRate {
            currency: cur.clone(),
            rate_to_irt,
            updated_at: now,
            source: source.to_string(),
        };
        self.emit("rate.updated", format!("نرخ {} بروزرسانی شد", cur), &actor.actor_name, json!(rate));
        Ok(rate)
    }

    // =========================================================================
    // ACCOUNTS
    // =========================================================================

    pub fn list_accounts(&self, include_archived: bool) -> CoreResult<Vec<Account>> {
        let conn = self.lock_conn()?;
        let rates = Self::rates_map(&conn)?;
        let sql = if include_archived {
            "SELECT id, name, account_type, currency, balance, bank_name, card_number, sheba, color, icon, is_default, is_archived, created_at FROM accounts ORDER BY is_default DESC, created_at ASC"
        } else {
            "SELECT id, name, account_type, currency, balance, bank_name, card_number, sheba, color, icon, is_default, is_archived, created_at FROM accounts WHERE is_archived = 0 ORDER BY is_default DESC, created_at ASC"
        };
        let mut stmt = conn.prepare(sql)?;
        let rows = stmt.query_map([], |r| {
            let cur: String = r.get(3)?;
            let bal: f64 = r.get(4)?;
            Ok(Account {
                id: r.get(0)?,
                name: r.get(1)?,
                account_type: r.get(2)?,
                balance_irt: Self::to_irt(bal, &cur, &rates),
                currency: cur,
                balance: bal,
                bank_name: r.get(5)?,
                card_number: r.get(6)?,
                sheba: r.get(7)?,
                color: r.get(8)?,
                icon: r.get(9)?,
                is_default: r.get::<_, i32>(10)? != 0,
                is_archived: r.get::<_, i32>(11)? != 0,
                created_at: r.get(12)?,
            })
        })?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    }

    pub fn get_account(&self, id: &str) -> CoreResult<Account> {
        let conn = self.lock_conn()?;
        let rates = Self::rates_map(&conn)?;
        conn.query_row(
            "SELECT id, name, account_type, currency, balance, bank_name, card_number, sheba, color, icon, is_default, is_archived, created_at FROM accounts WHERE id = ?1",
            params![id],
            |r| {
                let cur: String = r.get(3)?;
                let bal: f64 = r.get(4)?;
                Ok(Account {
                    id: r.get(0)?,
                    name: r.get(1)?,
                    account_type: r.get(2)?,
                    balance_irt: Self::to_irt(bal, &cur, &rates),
                    currency: cur,
                    balance: bal,
                    bank_name: r.get(5)?,
                    card_number: r.get(6)?,
                    sheba: r.get(7)?,
                    color: r.get(8)?,
                    icon: r.get(9)?,
                    is_default: r.get::<_, i32>(10)? != 0,
                    is_archived: r.get::<_, i32>(11)? != 0,
                    created_at: r.get(12)?,
                })
            },
        )
        .optional()?
        .ok_or_else(|| CoreError::NotFound(format!("حساب '{}' یافت نشد", id)))
    }

    pub fn create_account(&self, input: CreateAccountInput, actor: &ActorContext) -> CoreResult<Account> {
        if input.name.trim().is_empty() {
            return Err(CoreError::Validation("نام حساب نمی‌تواند خالی باشد".into()));
        }
        let currency = normalize_currency(&input.currency);
        let bal = round_money(input.initial_balance, &currency);
        let id = format!("acc_{}", &Uuid::new_v4().simple().to_string()[..10]);
        let now = Utc::now().to_rfc3339();

        {
            let conn = self.lock_conn()?;
            if input.is_default {
                conn.execute("UPDATE accounts SET is_default = 0 WHERE currency = ?1", params![currency])?;
            }
            conn.execute(
                "INSERT INTO accounts (id, name, account_type, currency, balance, bank_name, card_number, sheba, color, icon, is_default, is_archived, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, 0, ?12)",
                params![
                    id,
                    input.name.trim(),
                    input.account_type,
                    currency,
                    bal,
                    input.bank_name,
                    input.card_number,
                    input.sheba,
                    input.color,
                    input.icon,
                    if input.is_default { 1 } else { 0 },
                    now
                ],
            )?;
            let summary = format!("ایجاد حساب جدید «{}» ({})", input.name.trim(), currency);
            Self::write_audit(&conn, actor, "account.created", "account", Some(&id), &summary, None)?;
        }

        let acc = self.get_account(&id)?;
        self.emit("account.created", format!("حساب «{}» اضافه شد", acc.name), &actor.actor_name, json!(acc));
        Ok(acc)
    }

    pub fn update_account(&self, id: &str, input: UpdateAccountInput, actor: &ActorContext) -> CoreResult<Account> {
        let existing = self.get_account(id)?;
        let name = input.name.unwrap_or(existing.name);
        let bank_name = input.bank_name.or(existing.bank_name);
        let card_number = input.card_number.or(existing.card_number);
        let sheba = input.sheba.or(existing.sheba);
        let color = input.color.unwrap_or(existing.color);
        let icon = input.icon.unwrap_or(existing.icon);
        let is_default = input.is_default.unwrap_or(existing.is_default);
        let is_archived = input.is_archived.unwrap_or(existing.is_archived);

        {
            let conn = self.lock_conn()?;
            if is_default {
                conn.execute("UPDATE accounts SET is_default = 0 WHERE currency = ?1", params![existing.currency])?;
            }
            conn.execute(
                "UPDATE accounts SET name = ?1, bank_name = ?2, card_number = ?3, sheba = ?4, color = ?5, icon = ?6, is_default = ?7, is_archived = ?8 WHERE id = ?9",
                params![name, bank_name, card_number, sheba, color, icon, is_default as i32, is_archived as i32, id],
            )?;
            Self::write_audit(&conn, actor, "account.updated", "account", Some(id), &format!("ویرایش حساب «{}»", name), None)?;
        }

        let acc = self.get_account(id)?;
        self.emit("account.updated", format!("حساب «{}» ویرایش شد", acc.name), &actor.actor_name, json!(acc));
        Ok(acc)
    }

    pub fn delete_account(&self, id: &str, actor: &ActorContext) -> CoreResult<()> {
        let acc = self.get_account(id)?;
        {
            let conn = self.lock_conn()?;
            let tx_count: i64 = conn.query_row(
                "SELECT COUNT(*) FROM transactions WHERE account_id = ?1 OR to_account_id = ?1",
                params![id],
                |r| r.get(0),
            )?;
            if tx_count > 0 {
                conn.execute("UPDATE accounts SET is_archived = 1, is_default = 0 WHERE id = ?1", params![id])?;
                Self::write_audit(&conn, actor, "account.archived", "account", Some(id), &format!("بایگانی حساب «{}» (دارای تراکنش)", acc.name), None)?;
            } else {
                conn.execute("DELETE FROM accounts WHERE id = ?1", params![id])?;
                Self::write_audit(&conn, actor, "account.deleted", "account", Some(id), &format!("حذف حساب «{}»", acc.name), None)?;
            }
        }
        self.emit("account.deleted", format!("حساب «{}» حذف/بایگانی شد", acc.name), &actor.actor_name, json!({"id": id}));
        Ok(())
    }

    // =========================================================================
    // CATEGORIES
    // =========================================================================

    pub fn list_categories(&self, kind: Option<&str>) -> CoreResult<Vec<Category>> {
        let conn = self.lock_conn()?;
        let mut out = Vec::new();
        if let Some(k) = kind {
            let mut stmt = conn.prepare(
                "SELECT id, name, kind, icon, color, is_system, sort_order FROM categories WHERE kind = ?1 ORDER BY sort_order ASC, name ASC",
            )?;
            let rows = stmt.query_map(params![k], |r| {
                Ok(Category {
                    id: r.get(0)?,
                    name: r.get(1)?,
                    kind: r.get(2)?,
                    icon: r.get(3)?,
                    color: r.get(4)?,
                    is_system: r.get::<_, i32>(5)? != 0,
                    sort_order: r.get(6)?,
                })
            })?;
            for r in rows {
                out.push(r?);
            }
        } else {
            let mut stmt = conn.prepare(
                "SELECT id, name, kind, icon, color, is_system, sort_order FROM categories ORDER BY kind ASC, sort_order ASC, name ASC",
            )?;
            let rows = stmt.query_map([], |r| {
                Ok(Category {
                    id: r.get(0)?,
                    name: r.get(1)?,
                    kind: r.get(2)?,
                    icon: r.get(3)?,
                    color: r.get(4)?,
                    is_system: r.get::<_, i32>(5)? != 0,
                    sort_order: r.get(6)?,
                })
            })?;
            for r in rows {
                out.push(r?);
            }
        }
        Ok(out)
    }

    pub fn create_category(&self, input: CreateCategoryInput, actor: &ActorContext) -> CoreResult<Category> {
        if input.name.trim().is_empty() {
            return Err(CoreError::Validation("نام دسته‌بندی نمی‌تواند خالی باشد".into()));
        }
        if input.kind != "income" && input.kind != "expense" {
            return Err(CoreError::Validation("نوع دسته‌بندی باید income یا expense باشد".into()));
        }
        let id = format!("cat_{}", &Uuid::new_v4().simple().to_string()[..10]);
        let cat = Category {
            id: id.clone(),
            name: input.name.trim().to_string(),
            kind: input.kind,
            icon: input.icon,
            color: input.color,
            is_system: false,
            sort_order: 50,
        };
        {
            let conn = self.lock_conn()?;
            conn.execute(
                "INSERT INTO categories (id, name, kind, icon, color, is_system, sort_order) VALUES (?1, ?2, ?3, ?4, ?5, 0, 50)",
                params![cat.id, cat.name, cat.kind, cat.icon, cat.color],
            )?;
            Self::write_audit(&conn, actor, "category.created", "category", Some(&id), &format!("ایجاد دسته‌بندی «{}»", cat.name), None)?;
        }
        Ok(cat)
    }

    // =========================================================================
    // TRANSACTIONS & TRANSFERS
    // =========================================================================

    pub fn list_transactions(&self, filter: TransactionFilter) -> CoreResult<Vec<Transaction>> {
        let conn = self.lock_conn()?;
        let rates = Self::rates_map(&conn)?;

        let mut sql = String::from(
            "SELECT t.id, t.kind, t.amount, t.currency, t.account_id, a.name,
                    t.to_account_id, ta.name, t.to_amount, t.exchange_rate,
                    t.category_id, c.name, c.icon, c.color,
                    t.project_id, p.title, t.client_id, cl.name,
                    t.invoice_id, t.debt_id, t.title, t.notes, t.tags_json,
                    t.occurred_at, t.source, t.actor_name, t.idempotency_key, t.created_at, t.is_reconciled,
                    t.cost_center_id, cc.name
             FROM transactions t
             LEFT JOIN accounts a ON a.id = t.account_id
             LEFT JOIN accounts ta ON ta.id = t.to_account_id
             LEFT JOIN categories c ON c.id = t.category_id
             LEFT JOIN projects p ON p.id = t.project_id
             LEFT JOIN clients cl ON cl.id = t.client_id
             LEFT JOIN cost_centers cc ON cc.id = t.cost_center_id
             WHERE 1=1",
        );

        let mut bind_vals: Vec<rusqlite::types::Value> = Vec::new();

        if let Some(k) = filter.kind.filter(|s| !s.is_empty() && s != "all") {
            sql.push_str(" AND t.kind = ?");
            bind_vals.push(k.into());
        }
        if let Some(aid) = filter.account_id.filter(|s| !s.is_empty()) {
            sql.push_str(" AND (t.account_id = ? OR t.to_account_id = ?)");
            bind_vals.push(aid.clone().into());
            bind_vals.push(aid.into());
        }
        if let Some(cid) = filter.category_id.filter(|s| !s.is_empty()) {
            sql.push_str(" AND t.category_id = ?");
            bind_vals.push(cid.into());
        }
        if let Some(pid) = filter.project_id.filter(|s| !s.is_empty()) {
            sql.push_str(" AND t.project_id = ?");
            bind_vals.push(pid.into());
        }
        if let Some(clid) = filter.client_id.filter(|s| !s.is_empty()) {
            sql.push_str(" AND t.client_id = ?");
            bind_vals.push(clid.into());
        }
        if let Some(ccid) = filter.cost_center_id.filter(|s| !s.is_empty()) {
            sql.push_str(" AND t.cost_center_id = ?");
            bind_vals.push(ccid.into());
        }
        if let Some(src) = filter.source.filter(|s| !s.is_empty()) {
            sql.push_str(" AND t.source = ?");
            bind_vals.push(src.into());
        }
        if let Some(jm) = filter.jalali_month.filter(|s| !s.is_empty()) {
            if let Some((jy, month)) = parse_jalali_month(&jm) {
                let (s, e) = jalali_month_bounds(jy, month);
                sql.push_str(" AND t.occurred_at >= ? AND t.occurred_at <= ?");
                bind_vals.push(s.into());
                bind_vals.push(e.into());
            }
        }
        if let Some(fd) = filter.from_date.filter(|s| !s.is_empty()) {
            sql.push_str(" AND t.occurred_at >= ?");
            bind_vals.push(Self::resolve_date(Some(&fd)).into());
        }
        if let Some(td) = filter.to_date.filter(|s| !s.is_empty()) {
            sql.push_str(" AND t.occurred_at <= ?");
            bind_vals.push(Self::resolve_date(Some(&td)).into());
        }
        if let Some(q) = filter.search.filter(|s| !s.trim().is_empty()) {
            let pat = format!("%{}%", q.trim());
            sql.push_str(" AND (t.title LIKE ? OR COALESCE(t.notes, '') LIKE ? OR COALESCE(c.name, '') LIKE ? OR COALESCE(p.title, '') LIKE ? OR COALESCE(cl.name, '') LIKE ?)");
            for _ in 0..5 {
                bind_vals.push(pat.clone().into());
            }
        }

        let limit = filter.limit.unwrap_or(200).min(1000) as i64;
        let offset = filter.offset.unwrap_or(0) as i64;
        sql.push_str(" ORDER BY t.occurred_at DESC, t.created_at DESC LIMIT ? OFFSET ?");
        bind_vals.push(limit.into());
        bind_vals.push(offset.into());

        let mut stmt = conn.prepare(&sql)?;
        let rows = stmt.query_map(rusqlite::params_from_iter(bind_vals), |r| {
            let amount: f64 = r.get(2)?;
            let currency: String = r.get(3)?;
            let tags_str: String = r.get(22)?;
            let tags: Vec<String> = serde_json::from_str(&tags_str).unwrap_or_default();
            let occurred_at: String = r.get(23)?;
            Ok(Transaction {
                id: r.get(0)?,
                kind: r.get(1)?,
                amount_irt: Self::to_irt(amount, &currency, &rates),
                amount,
                currency,
                account_id: r.get(4)?,
                account_name: r.get(5)?,
                to_account_id: r.get(6)?,
                to_account_name: r.get(7)?,
                to_amount: r.get(8)?,
                exchange_rate: r.get(9)?,
                category_id: r.get(10)?,
                category_name: r.get(11)?,
                category_icon: r.get(12)?,
                category_color: r.get(13)?,
                project_id: r.get(14)?,
                project_title: r.get(15)?,
                client_id: r.get(16)?,
                client_name: r.get(17)?,
                invoice_id: r.get(18)?,
                debt_id: r.get(19)?,
                cost_center_id: r.get(29).ok().flatten(),
                cost_center_name: r.get(30).ok().flatten(),
                title: r.get(20)?,
                notes: r.get(21)?,
                tags,
                jalali_date: iso_to_jalali_str(&occurred_at),
                occurred_at,
                source: r.get(24)?,
                actor_name: r.get(25)?,
                idempotency_key: r.get(26)?,
                is_reconciled: r.get::<_, i32>(28).unwrap_or(0) != 0,
                created_at: r.get(27)?,
            })
        })?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    }

    pub fn get_transaction(&self, id: &str) -> CoreResult<Transaction> {
        let conn = self.lock_conn()?;
        let rates = Self::rates_map(&conn)?;
        conn.query_row(
            "SELECT t.id, t.kind, t.amount, t.currency, t.account_id, a.name,
                    t.to_account_id, ta.name, t.to_amount, t.exchange_rate,
                    t.category_id, c.name, c.icon, c.color,
                    t.project_id, p.title, t.client_id, cl.name,
                    t.invoice_id, t.debt_id, t.title, t.notes, t.tags_json,
                    t.occurred_at, t.source, t.actor_name, t.idempotency_key, t.created_at, t.is_reconciled,
                    t.cost_center_id, cc.name
             FROM transactions t
             LEFT JOIN accounts a ON a.id = t.account_id
             LEFT JOIN accounts ta ON ta.id = t.to_account_id
             LEFT JOIN categories c ON c.id = t.category_id
             LEFT JOIN projects p ON p.id = t.project_id
             LEFT JOIN clients cl ON cl.id = t.client_id
             LEFT JOIN cost_centers cc ON cc.id = t.cost_center_id
             WHERE t.id = ?1",
            params![id],
            |r| {
                let amount: f64 = r.get(2)?;
                let currency: String = r.get(3)?;
                let tags_str: String = r.get(22)?;
                let tags: Vec<String> = serde_json::from_str(&tags_str).unwrap_or_default();
                let occurred_at: String = r.get(23)?;
                Ok(Transaction {
                    id: r.get(0)?,
                    kind: r.get(1)?,
                    amount_irt: Self::to_irt(amount, &currency, &rates),
                    amount,
                    currency,
                    account_id: r.get(4)?,
                    account_name: r.get(5)?,
                    to_account_id: r.get(6)?,
                    to_account_name: r.get(7)?,
                    to_amount: r.get(8)?,
                    exchange_rate: r.get(9)?,
                    category_id: r.get(10)?,
                    category_name: r.get(11)?,
                    category_icon: r.get(12)?,
                    category_color: r.get(13)?,
                    project_id: r.get(14)?,
                    project_title: r.get(15)?,
                    client_id: r.get(16)?,
                    client_name: r.get(17)?,
                    invoice_id: r.get(18)?,
                    debt_id: r.get(19)?,
                    cost_center_id: r.get(29).ok().flatten(),
                    cost_center_name: r.get(30).ok().flatten(),
                    title: r.get(20)?,
                    notes: r.get(21)?,
                    tags,
                    jalali_date: iso_to_jalali_str(&occurred_at),
                    occurred_at,
                    source: r.get(24)?,
                    actor_name: r.get(25)?,
                    idempotency_key: r.get(26)?,
                    is_reconciled: r.get::<_, i32>(28).unwrap_or(0) != 0,
                    created_at: r.get(27)?,
                })
            },
        )
        .optional()?
        .ok_or_else(|| CoreError::NotFound(format!("تراکنش '{}' یافت نشد", id)))
    }

    pub fn update_transaction(&self, id: &str, input: UpdateTransactionInput, actor: &ActorContext) -> CoreResult<Transaction> {
        let existing = self.get_transaction(id)?;
        self.ensure_period_unlocked(&existing.occurred_at)?;
        if existing.kind == "transfer" && (input.amount.is_some() || input.account_id.is_some()) {
            return Err(CoreError::Validation("برای تغییر مبلغ یا حساب انتقال، لطفاً آن را حذف و مجدد ثبت کنید".into()));
        }

        let new_account_id = input.account_id.unwrap_or_else(|| existing.account_id.clone());
        let new_acc = self.get_account(&new_account_id)?;
        let new_amount = match input.amount {
            Some(a) => {
                if !a.is_finite() || a <= 0.0 {
                    return Err(CoreError::Validation("مبلغ باید عددی مثبت باشد".into()));
                }
                round_money(a, &new_acc.currency)
            }
            None => existing.amount,
        };
        let new_title = input
            .title
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| existing.title.clone());
        let new_cat = input.category_id.or(existing.category_id.clone());
        let new_proj = input.project_id.or(existing.project_id.clone());
        let new_client = input.client_id.or(existing.client_id.clone());
        let new_cc = input.cost_center_id.or(existing.cost_center_id.clone());
        let new_notes = input.notes.or(existing.notes.clone());
        let new_tags = serde_json::to_string(&input.tags.unwrap_or_else(|| existing.tags.clone()))?;
        let new_occurred = input
            .occurred_at
            .as_deref()
            .map(|d| Self::resolve_date(Some(d)))
            .unwrap_or_else(|| existing.occurred_at.clone());
        self.ensure_period_unlocked(&new_occurred)?;

        {
            let mut conn = self.lock_conn()?;
            let rates = Self::rates_map(&conn)?;
            let tx = conn.transaction()?;

            // Atomically reverse old balance impact and apply new balance impact
            if existing.kind == "income" || existing.kind == "expense" {
                let old_delta = if existing.kind == "income" { -existing.amount } else { existing.amount };
                tx.execute("UPDATE accounts SET balance = balance + ?1 WHERE id = ?2", params![old_delta, existing.account_id])?;
                let new_delta = if existing.kind == "income" { new_amount } else { -new_amount };
                tx.execute("UPDATE accounts SET balance = balance + ?1 WHERE id = ?2", params![new_delta, new_account_id])?;
            }

            tx.execute(
                "UPDATE transactions
                 SET amount = ?1, currency = ?2, account_id = ?3, category_id = ?4, project_id = ?5,
                     client_id = ?6, cost_center_id = ?7, title = ?8, notes = ?9, tags_json = ?10, occurred_at = ?11
                 WHERE id = ?12",
                params![
                    new_amount,
                    new_acc.currency,
                    new_account_id,
                    new_cat,
                    new_proj,
                    new_client,
                    new_cc,
                    new_title,
                    new_notes,
                    new_tags,
                    new_occurred,
                    id
                ],
            )?;

            tx.execute("DELETE FROM journal_entries WHERE source_type = 'tx' AND source_id = ?1", params![id])?;
            let new_irt = Self::to_irt(new_amount, &new_acc.currency, &rates);
            let notes_ref = new_notes.as_deref().unwrap_or("");
            let is_internal = notes_ref.contains("__biz_inv__") || notes_ref.contains("__corp_internal__");
            if !is_internal && (existing.kind == "income" || existing.kind == "expense") {
                crate::accounting::post_journal_for_tx_conn(
                    &tx,
                    id,
                    &existing.kind,
                    new_irt,
                    &new_account_id,
                    &new_acc.currency,
                    None,
                    None,
                    new_cat.as_deref(),
                    new_cc.as_deref(),
                    &new_title,
                    &new_occurred,
                    &actor.actor_name,
                )?;
            }

            Self::write_audit(
                &tx,
                actor,
                "transaction.updated",
                "transaction",
                Some(id),
                &format!("ویرایش تراکنش «{}» ({} {})", new_title, new_amount, new_acc.currency),
                None,
            )?;
            tx.commit()?;
        }

        let updated = self.get_transaction(id)?;
        self.emit("transaction.updated", format!("تراکنش «{}» ویرایش شد", updated.title), &actor.actor_name, json!(updated));
        Ok(updated)
    }

    pub fn create_transaction(&self, input: CreateTransactionInput, actor: &ActorContext) -> CoreResult<Transaction> {
        if input.kind != "income" && input.kind != "expense" {
            return Err(CoreError::Validation("نوع تراکنش باید income یا expense باشد".into()));
        }
        if !input.amount.is_finite() || input.amount <= 0.0 {
            return Err(CoreError::Validation("مبلغ تراکنش باید عددی مثبت باشد".into()));
        }
        if input.title.trim().is_empty() {
            return Err(CoreError::Validation("عنوان تراکنش نمی‌تواند خالی باشد".into()));
        }

        // Check idempotency key first
        if let Some(ref ikey) = input.idempotency_key {
            let conn = self.lock_conn()?;
            let existing: Option<String> = conn
                .query_row("SELECT id FROM transactions WHERE idempotency_key = ?1", params![ikey], |r| r.get(0))
                .optional()?;
            if let Some(eid) = existing {
                drop(conn);
                return self.get_transaction(&eid);
            }
        }

        let acc = self.get_account(&input.account_id)?;
        let amount = round_money(input.amount, &acc.currency);
        let occurred_at = Self::resolve_date(input.occurred_at.as_deref());
        self.ensure_period_unlocked(&occurred_at)?;
        let id = format!("tx_{}", &Uuid::new_v4().simple().to_string()[..12]);
        let now = Utc::now().to_rfc3339();
        let tags_json = serde_json::to_string(&input.tags)?;

        {
            let mut conn = self.lock_conn()?;
            let rates = Self::rates_map(&conn)?;
            let rate = rates.get(&acc.currency).copied().unwrap_or(1.0);
            let tx = conn.transaction()?;

            tx.execute(
                "INSERT INTO transactions (id, kind, amount, currency, account_id, exchange_rate, category_id, project_id, client_id, invoice_id, debt_id, cost_center_id, title, notes, tags_json, occurred_at, source, actor_name, idempotency_key, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20)",
                params![
                    id,
                    input.kind,
                    amount,
                    acc.currency,
                    input.account_id,
                    rate,
                    input.category_id,
                    input.project_id,
                    input.client_id,
                    input.invoice_id,
                    input.debt_id,
                    input.cost_center_id,
                    input.title.trim(),
                    input.notes,
                    tags_json,
                    occurred_at,
                    actor.source,
                    actor.actor_name,
                    input.idempotency_key,
                    now
                ],
            )?;

            let delta = if input.kind == "income" { amount } else { -amount };
            tx.execute(
                "UPDATE accounts SET balance = balance + ?1 WHERE id = ?2",
                params![delta, input.account_id],
            )?;

            let notes_ref = input.notes.as_deref().unwrap_or("");
            let is_internal = notes_ref.contains("__biz_inv__") || notes_ref.contains("__corp_internal__");
            if !is_internal {
                let amount_irt = Self::to_irt(amount, &acc.currency, &rates);
                crate::accounting::post_journal_for_tx_conn(
                    &tx,
                    &id,
                    &input.kind,
                    amount_irt,
                    &input.account_id,
                    &acc.currency,
                    None,
                    None,
                    input.category_id.as_deref(),
                    input.cost_center_id.as_deref(),
                    input.title.trim(),
                    &occurred_at,
                    &actor.actor_name,
                )?;
            }

            let kind_fa = if input.kind == "income" { "درآمد" } else { "هزینه" };
            let summary = format!("ثبت {} {} {} — {}", kind_fa, amount, acc.currency, input.title.trim());
            Self::write_audit(&tx, actor, "transaction.created", "transaction", Some(&id), &summary, None)?;
            tx.commit()?;
        }

        let created = self.get_transaction(&id)?;
        let kind_fa = if created.kind == "income" { "درآمد" } else { "هزینه" };
        self.emit(
            "transaction.created",
            format!("{} جدید: {} ({})", kind_fa, created.title, created.account_name.as_deref().unwrap_or("")),
            &actor.actor_name,
            json!(created),
        );
        Ok(created)
    }

    pub fn transfer_funds(&self, input: TransferInput, actor: &ActorContext) -> CoreResult<Transaction> {
        if input.from_account_id == input.to_account_id {
            return Err(CoreError::Validation("حساب مبدا و مقصد نمی‌توانند یکسان باشند".into()));
        }
        if !input.amount.is_finite() || input.amount <= 0.0 {
            return Err(CoreError::Validation("مبلغ انتقال باید مثبت باشد".into()));
        }

        if let Some(ref ikey) = input.idempotency_key {
            let conn = self.lock_conn()?;
            let existing: Option<String> = conn
                .query_row("SELECT id FROM transactions WHERE idempotency_key = ?1", params![ikey], |r| r.get(0))
                .optional()?;
            if let Some(eid) = existing {
                drop(conn);
                return self.get_transaction(&eid);
            }
        }

        let from_acc = self.get_account(&input.from_account_id)?;
        let to_acc = self.get_account(&input.to_account_id)?;
        let amount = round_money(input.amount, &from_acc.currency);
        let occurred_at = Self::resolve_date(input.occurred_at.as_deref());
        self.ensure_period_unlocked(&occurred_at)?;
        let id = format!("tx_{}", &Uuid::new_v4().simple().to_string()[..12]);
        let now = Utc::now().to_rfc3339();

        let (to_amount, eff_rate) = {
            let conn = self.lock_conn()?;
            let rates = Self::rates_map(&conn)?;
            if from_acc.currency == to_acc.currency {
                (amount, 1.0)
            } else if let Some(explicit_to) = input.to_amount {
                if !explicit_to.is_finite() || explicit_to <= 0.0 {
                    return Err(CoreError::Validation("مبلغ مقصد نامعتبر است".into()));
                }
                let rounded = round_money(explicit_to, &to_acc.currency);
                (rounded, rounded / amount)
            } else {
                let from_irt = Self::to_irt(amount, &from_acc.currency, &rates);
                let to_rate = rates.get(&to_acc.currency).copied().unwrap_or(1.0);
                let converted = round_money(from_irt / to_rate, &to_acc.currency);
                (converted, converted / amount)
            }
        };

        let title = input
            .title
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| format!("انتقال از {} به {}", from_acc.name, to_acc.name));

        {
            let mut conn = self.lock_conn()?;
            let tx = conn.transaction()?;

            tx.execute(
                "INSERT INTO transactions (id, kind, amount, currency, account_id, to_account_id, to_amount, exchange_rate, title, notes, tags_json, occurred_at, source, actor_name, idempotency_key, created_at)
                 VALUES (?1, 'transfer', ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, '[]', ?10, ?11, ?12, ?13, ?14)",
                params![
                    id,
                    amount,
                    from_acc.currency,
                    from_acc.id,
                    to_acc.id,
                    to_amount,
                    eff_rate,
                    title,
                    input.notes,
                    occurred_at,
                    actor.source,
                    actor.actor_name,
                    input.idempotency_key,
                    now
                ],
            )?;

            tx.execute("UPDATE accounts SET balance = balance - ?1 WHERE id = ?2", params![amount, from_acc.id])?;
            tx.execute("UPDATE accounts SET balance = balance + ?1 WHERE id = ?2", params![to_amount, to_acc.id])?;

            let rates = Self::rates_map(&tx)?;
            let from_irt = Self::to_irt(amount, &from_acc.currency, &rates);
            crate::accounting::post_journal_for_tx_conn(
                &tx,
                &id,
                "transfer",
                from_irt,
                &from_acc.id,
                &from_acc.currency,
                Some(&to_acc.id),
                Some(&to_acc.currency),
                None,
                None,
                &title,
                &occurred_at,
                &actor.actor_name,
            )?;

            let summary = format!("انتقال {} {} از {} به {}", amount, from_acc.currency, from_acc.name, to_acc.name);
            Self::write_audit(&tx, actor, "transaction.transfer", "transaction", Some(&id), &summary, None)?;
            tx.commit()?;
        }

        let created = self.get_transaction(&id)?;
        self.emit("transaction.transfer", format!("انتقال انجام شد: {}", created.title), &actor.actor_name, json!(created));
        Ok(created)
    }

    pub fn delete_transaction(&self, id: &str, actor: &ActorContext) -> CoreResult<()> {
        let existing = self.get_transaction(id)?;
        self.ensure_period_unlocked(&existing.occurred_at)?;
        let notes_ref = existing.notes.as_deref().unwrap_or("");
        if notes_ref.contains("__biz_inv__") {
            return Err(CoreError::Validation(
                "این تراکنش متعلق به فاکتور فروش/خرید است؛ برای اصلاح یا برگشت، از صفحه «فاکتورها و اشخاص» گزینه برگشت از فروش را ثبت کنید".into(),
            ));
        }
        if notes_ref.contains("__corp_internal__") {
            return Err(CoreError::Validation(
                "این تراکنش توسط ماژول حقوق/اموال شرکتی ثبت شده است و برای حفظ تراز دفترکل قابل حذف مستقیم نیست".into(),
            ));
        }
        {
            let mut conn = self.lock_conn()?;
            let tx = conn.transaction()?;

            match existing.kind.as_str() {
                "income" => {
                    tx.execute("UPDATE accounts SET balance = balance - ?1 WHERE id = ?2", params![existing.amount, existing.account_id])?;
                }
                "expense" => {
                    tx.execute("UPDATE accounts SET balance = balance + ?1 WHERE id = ?2", params![existing.amount, existing.account_id])?;
                }
                "transfer" => {
                    tx.execute("UPDATE accounts SET balance = balance + ?1 WHERE id = ?2", params![existing.amount, existing.account_id])?;
                    if let (Some(to_id), Some(to_amt)) = (&existing.to_account_id, existing.to_amount) {
                        tx.execute("UPDATE accounts SET balance = balance - ?1 WHERE id = ?2", params![to_amt, to_id])?;
                    }
                }
                _ => {}
            }

            tx.execute("DELETE FROM journal_entries WHERE source_type = 'tx' AND source_id = ?1", params![id])?;
            tx.execute("DELETE FROM transactions WHERE id = ?1", params![id])?;
            Self::write_audit(
                &tx,
                actor,
                "transaction.deleted",
                "transaction",
                Some(id),
                &format!("حذف و برگشت موجودی تراکنش «{}»", existing.title),
                None,
            )?;
            tx.commit()?;
        }

        self.emit("transaction.deleted", format!("تراکنش «{}» حذف شد", existing.title), &actor.actor_name, json!({"id": id}));
        Ok(())
    }

    // =========================================================================
    // FREELANCE: CLIENTS, PROJECTS, INVOICES
    // =========================================================================

    pub fn list_clients(&self) -> CoreResult<Vec<Client>> {
        let conn = self.lock_conn()?;
        let rates = Self::rates_map(&conn)?;
        let mut stmt = conn.prepare(
            "SELECT id, name, company, email, phone, telegram, notes, created_at FROM clients ORDER BY created_at DESC",
        )?;
        let raw_clients: Vec<(String, String, Option<String>, Option<String>, Option<String>, Option<String>, Option<String>, String)> = stmt
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?, r.get(7)?)))?
            .collect::<Result<Vec<_>, _>>()?;

        let mut out = Vec::with_capacity(raw_clients.len());
        for (id, name, company, email, phone, telegram, notes, created_at) in raw_clients {
            let projects_count: i64 = conn.query_row("SELECT COUNT(*) FROM projects WHERE client_id = ?1", params![id], |r| r.get(0))?;
            let mut inv_stmt = conn.prepare("SELECT total, paid_amount, currency FROM invoices WHERE client_id = ?1")?;
            let inv_rows = inv_stmt.query_map(params![id], |r| Ok((r.get::<_, f64>(0)?, r.get::<_, f64>(1)?, r.get::<_, String>(2)?)))?;
            let mut total_billed_irt = 0.0;
            let mut total_paid_irt = 0.0;
            for row in inv_rows {
                let (tot, paid, cur) = row?;
                total_billed_irt += Self::to_irt(tot, &cur, &rates);
                total_paid_irt += Self::to_irt(paid, &cur, &rates);
            }
            out.push(Client {
                id,
                name,
                company,
                email,
                phone,
                telegram,
                notes,
                projects_count,
                total_billed_irt,
                total_paid_irt,
                outstanding_irt: (total_billed_irt - total_paid_irt).max(0.0),
                created_at,
            });
        }
        Ok(out)
    }

    pub fn create_client(&self, input: CreateClientInput, actor: &ActorContext) -> CoreResult<Client> {
        if input.name.trim().is_empty() {
            return Err(CoreError::Validation("نام کارفرما نمی‌تواند خالی باشد".into()));
        }
        let id = format!("cli_{}", &Uuid::new_v4().simple().to_string()[..10]);
        let now = Utc::now().to_rfc3339();
        {
            let conn = self.lock_conn()?;
            conn.execute(
                "INSERT INTO clients (id, name, company, email, phone, telegram, notes, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                params![id, input.name.trim(), input.company, input.email, input.phone, input.telegram, input.notes, now],
            )?;
            Self::write_audit(&conn, actor, "client.created", "client", Some(&id), &format!("افزودن کارفرمای جدید «{}»", input.name.trim()), None)?;
        }
        let client = Client {
            id,
            name: input.name.trim().to_string(),
            company: input.company,
            email: input.email,
            phone: input.phone,
            telegram: input.telegram,
            notes: input.notes,
            projects_count: 0,
            total_billed_irt: 0.0,
            total_paid_irt: 0.0,
            outstanding_irt: 0.0,
            created_at: now,
        };
        self.emit("client.created", format!("کارفرمای «{}» ثبت شد", client.name), &actor.actor_name, json!(client));
        Ok(client)
    }

    pub fn list_projects(&self, status: Option<&str>) -> CoreResult<Vec<Project>> {
        let conn = self.lock_conn()?;
        let rates = Self::rates_map(&conn)?;
        let sql = if status.is_some() {
            "SELECT p.id, p.client_id, c.name, p.title, p.description, p.pricing_type, p.contract_amount, p.currency, p.hourly_rate, p.logged_hours, p.status, p.progress, p.start_date, p.due_date, p.tags_json, p.created_at
             FROM projects p JOIN clients c ON c.id = p.client_id WHERE p.status = ?1 ORDER BY p.created_at DESC"
        } else {
            "SELECT p.id, p.client_id, c.name, p.title, p.description, p.pricing_type, p.contract_amount, p.currency, p.hourly_rate, p.logged_hours, p.status, p.progress, p.start_date, p.due_date, p.tags_json, p.created_at
             FROM projects p JOIN clients c ON c.id = p.client_id ORDER BY CASE p.status WHEN 'active' THEN 1 WHEN 'review' THEN 2 WHEN 'lead' THEN 3 WHEN 'paused' THEN 4 ELSE 5 END, p.created_at DESC"
        };

        let mut stmt = conn.prepare(sql)?;
        let map_row = |r: &rusqlite::Row<'_>| -> rusqlite::Result<(String, String, String, String, Option<String>, String, f64, String, Option<f64>, f64, String, i32, String, Option<String>, String, String)> {
            Ok((
                r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?,
                r.get(6)?, r.get(7)?, r.get(8)?, r.get(9)?, r.get(10)?, r.get(11)?,
                r.get(12)?, r.get(13)?, r.get(14)?, r.get(15)?,
            ))
        };

        let raw = if let Some(st) = status {
            stmt.query_map(params![st], map_row)?.collect::<Result<Vec<_>, _>>()?
        } else {
            stmt.query_map([], map_row)?.collect::<Result<Vec<_>, _>>()?
        };

        let mut out = Vec::with_capacity(raw.len());
        for (id, client_id, client_name, title, description, pricing_type, contract_amount, currency, hourly_rate, logged_hours, status, progress, start_date, due_date, tags_json, created_at) in raw {
            // Sum income transactions linked to this project (converted to project currency)
            let mut t_stmt = conn.prepare("SELECT amount, currency FROM transactions WHERE project_id = ?1 AND kind = 'income'")?;
            let t_rows = t_stmt.query_map(params![id], |r| Ok((r.get::<_, f64>(0)?, r.get::<_, String>(1)?)))?;
            let proj_rate = rates.get(&currency).copied().unwrap_or(1.0);
            let mut received_amount = 0.0;
            for tr in t_rows {
                let (amt, tcur) = tr?;
                if tcur == currency {
                    received_amount += amt;
                } else {
                    received_amount += Self::to_irt(amt, &tcur, &rates) / proj_rate;
                }
            }
            received_amount = round_money(received_amount, &currency);
            let remaining_amount = round_money((contract_amount - received_amount).max(0.0), &currency);
            let tags: Vec<String> = serde_json::from_str(&tags_json).unwrap_or_default();

            out.push(Project {
                id,
                client_id,
                client_name,
                title,
                description,
                pricing_type,
                contract_amount_irt: Self::to_irt(contract_amount, &currency, &rates),
                contract_amount,
                currency,
                hourly_rate,
                logged_hours,
                status,
                progress,
                jalali_start_date: iso_to_jalali_str(&start_date),
                jalali_due_date: due_date.as_deref().map(iso_to_jalali_str),
                start_date,
                due_date,
                received_amount,
                remaining_amount,
                tags,
                created_at,
            });
        }
        Ok(out)
    }

    pub fn create_project(&self, input: CreateProjectInput, actor: &ActorContext) -> CoreResult<Project> {
        if input.title.trim().is_empty() {
            return Err(CoreError::Validation("عنوان پروژه نمی‌تواند خالی باشد".into()));
        }
        let currency = normalize_currency(&input.currency);
        let id = format!("prj_{}", &Uuid::new_v4().simple().to_string()[..10]);
        let start_date = Self::resolve_date(input.start_date.as_deref());
        let due_date = input.due_date.as_deref().map(|d| Self::resolve_date(Some(d)));
        let tags_json = serde_json::to_string(&input.tags)?;
        let now = Utc::now().to_rfc3339();

        {
            let conn = self.lock_conn()?;
            conn.execute(
                "INSERT INTO projects (id, client_id, title, description, pricing_type, contract_amount, currency, hourly_rate, logged_hours, status, progress, start_date, due_date, tags_json, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, 0, ?9, ?10, ?11, ?12, ?13, ?14)",
                params![
                    id,
                    input.client_id,
                    input.title.trim(),
                    input.description,
                    input.pricing_type,
                    round_money(input.contract_amount, &currency),
                    currency,
                    input.hourly_rate,
                    input.status,
                    input.progress.clamp(0, 100),
                    start_date,
                    due_date,
                    tags_json,
                    now
                ],
            )?;
            Self::write_audit(&conn, actor, "project.created", "project", Some(&id), &format!("ایجاد پروژه فریلنسری «{}»", input.title.trim()), None)?;
        }

        let proj = self
            .list_projects(None)?
            .into_iter()
            .find(|p| p.id == id)
            .ok_or_else(|| CoreError::Internal("پروژه ایجاد شد ولی بارگذاری نشد".into()))?;
        self.emit("project.created", format!("پروژه جدید «{}» ایجاد شد", proj.title), &actor.actor_name, json!(proj));
        Ok(proj)
    }

    pub fn update_project(&self, id: &str, input: UpdateProjectInput, actor: &ActorContext) -> CoreResult<Project> {
        let existing = self
            .list_projects(None)?
            .into_iter()
            .find(|p| p.id == id)
            .ok_or_else(|| CoreError::NotFound(format!("پروژه '{}' یافت نشد", id)))?;

        let title = input.title.unwrap_or(existing.title);
        let desc = input.description.or(existing.description);
        let contract = input.contract_amount.unwrap_or(existing.contract_amount);
        let hourly = input.hourly_rate.or(existing.hourly_rate);
        let hours = input.logged_hours.unwrap_or(existing.logged_hours);
        let status = input.status.unwrap_or(existing.status);
        let progress = input.progress.unwrap_or(existing.progress).clamp(0, 100);
        let due_date = input
            .due_date
            .map(|d| Self::resolve_date(Some(&d)))
            .or(existing.due_date);
        let tags_json = serde_json::to_string(&input.tags.unwrap_or(existing.tags))?;

        {
            let conn = self.lock_conn()?;
            conn.execute(
                "UPDATE projects SET title = ?1, description = ?2, contract_amount = ?3, hourly_rate = ?4, logged_hours = ?5, status = ?6, progress = ?7, due_date = ?8, tags_json = ?9 WHERE id = ?10",
                params![title, desc, contract, hourly, hours, status, progress, due_date, tags_json, id],
            )?;
            Self::write_audit(&conn, actor, "project.updated", "project", Some(id), &format!("بروزرسانی پروژه «{}» ({}%)", title, progress), None)?;
        }

        let updated = self
            .list_projects(None)?
            .into_iter()
            .find(|p| p.id == id)
            .ok_or_else(|| CoreError::NotFound(id.into()))?;
        self.emit("project.updated", format!("پروژه «{}» بروزرسانی شد", updated.title), &actor.actor_name, json!(updated));
        Ok(updated)
    }

    pub fn list_invoices(&self, status: Option<&str>) -> CoreResult<Vec<Invoice>> {
        let conn = self.lock_conn()?;
        let sql = if status.is_some() {
            "SELECT i.id, i.invoice_number, i.client_id, c.name, i.project_id, p.title, i.title, i.currency, i.items_json, i.subtotal, i.discount, i.tax_percent, i.tax_amount, i.total, i.paid_amount, i.status, i.issue_date, i.due_date, i.notes, i.payment_info, i.created_at
             FROM invoices i JOIN clients c ON c.id = i.client_id LEFT JOIN projects p ON p.id = i.project_id WHERE i.status = ?1 ORDER BY i.created_at DESC"
        } else {
            "SELECT i.id, i.invoice_number, i.client_id, c.name, i.project_id, p.title, i.title, i.currency, i.items_json, i.subtotal, i.discount, i.tax_percent, i.tax_amount, i.total, i.paid_amount, i.status, i.issue_date, i.due_date, i.notes, i.payment_info, i.created_at
             FROM invoices i JOIN clients c ON c.id = i.client_id LEFT JOIN projects p ON p.id = i.project_id ORDER BY i.created_at DESC"
        };

        let mut stmt = conn.prepare(sql)?;
        let map_row = |r: &rusqlite::Row<'_>| -> rusqlite::Result<Invoice> {
            let items_str: String = r.get(8)?;
            let items: Vec<InvoiceItem> = serde_json::from_str(&items_str).unwrap_or_default();
            let total: f64 = r.get(13)?;
            let paid: f64 = r.get(14)?;
            let issue_date: String = r.get(16)?;
            let due_date: String = r.get(17)?;
            Ok(Invoice {
                id: r.get(0)?,
                invoice_number: r.get(1)?,
                client_id: r.get(2)?,
                client_name: r.get(3)?,
                project_id: r.get(4)?,
                project_title: r.get(5)?,
                title: r.get(6)?,
                currency: r.get(7)?,
                items,
                subtotal: r.get(9)?,
                discount: r.get(10)?,
                tax_percent: r.get(11)?,
                tax_amount: r.get(12)?,
                total,
                paid_amount: paid,
                remaining_amount: (total - paid).max(0.0),
                status: r.get(15)?,
                jalali_issue_date: iso_to_jalali_str(&issue_date),
                jalali_due_date: iso_to_jalali_str(&due_date),
                issue_date,
                due_date,
                notes: r.get(18)?,
                payment_info: r.get(19)?,
                created_at: r.get(20)?,
            })
        };

        let rows = if let Some(st) = status {
            stmt.query_map(params![st], map_row)?.collect::<Result<Vec<_>, _>>()?
        } else {
            stmt.query_map([], map_row)?.collect::<Result<Vec<_>, _>>()?
        };
        Ok(rows)
    }

    pub fn create_invoice(&self, input: CreateInvoiceInput, actor: &ActorContext) -> CoreResult<Invoice> {
        if input.items.is_empty() {
            return Err(CoreError::Validation("فاکتور باید حداقل یک ردیف داشته باشد".into()));
        }
        let currency = normalize_currency(&input.currency);
        let mut items = input.items;
        let mut subtotal = 0.0;
        for it in &mut items {
            it.total = round_money(it.quantity * it.unit_price, &currency);
            subtotal += it.total;
        }
        subtotal = round_money(subtotal, &currency);
        let discount = round_money(input.discount.max(0.0), &currency);
        let taxable = (subtotal - discount).max(0.0);
        let tax_amount = round_money(taxable * (input.tax_percent.max(0.0) / 100.0), &currency);
        let total = round_money(taxable + tax_amount, &currency);

        let issue_date = Self::resolve_date(input.issue_date.as_deref());
        let due_date = input
            .due_date
            .as_deref()
            .map(|d| Self::resolve_date(Some(d)))
            .unwrap_or_else(|| {
                let d = NaiveDate::parse_from_str(&issue_date, "%Y-%m-%d").unwrap_or_else(|_| chrono::Local::now().date_naive());
                (d + Duration::days(10)).format("%Y-%m-%d").to_string()
            });

        let id = format!("inv_{}", &Uuid::new_v4().simple().to_string()[..10]);
        let now = Utc::now().to_rfc3339();
        let jyear = today_jalali().year;

        let payment_info = input
            .payment_info
            .or_else(|| Some(self.get_settings().unwrap_or_default().default_payment_info));

        {
            let conn = self.lock_conn()?;
            let count: i64 = conn.query_row("SELECT COUNT(*) FROM invoices", [], |r| r.get(0))?;
            let invoice_number = format!("NH-{}-{:03}", jyear, count + 1);
            let items_json = serde_json::to_string(&items)?;
            conn.execute(
                "INSERT INTO invoices (id, invoice_number, client_id, project_id, title, currency, items_json, subtotal, discount, tax_percent, tax_amount, total, paid_amount, status, issue_date, due_date, notes, payment_info, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, 0, ?13, ?14, ?15, ?16, ?17, ?18)",
                params![
                    id,
                    invoice_number,
                    input.client_id,
                    input.project_id,
                    input.title.trim(),
                    currency,
                    items_json,
                    subtotal,
                    discount,
                    input.tax_percent,
                    tax_amount,
                    total,
                    input.status,
                    issue_date,
                    due_date,
                    input.notes,
                    payment_info,
                    now
                ],
            )?;
            Self::write_audit(&conn, actor, "invoice.created", "invoice", Some(&id), &format!("صدور صورتحساب {} ({})", invoice_number, input.title.trim()), None)?;
        }

        let inv = self
            .list_invoices(None)?
            .into_iter()
            .find(|i| i.id == id)
            .ok_or_else(|| CoreError::Internal("فاکتور ثبت شد ولی بارگذاری نشد".into()))?;
        self.emit("invoice.created", format!("صورتحساب {} صادر شد", inv.invoice_number), &actor.actor_name, json!(inv));
        Ok(inv)
    }

    pub fn pay_invoice(&self, input: PayInvoiceInput, actor: &ActorContext) -> CoreResult<Value> {
        let inv = self
            .list_invoices(None)?
            .into_iter()
            .find(|i| i.id == input.invoice_id)
            .ok_or_else(|| CoreError::NotFound(format!("فاکتور '{}' یافت نشد", input.invoice_id)))?;

        if inv.remaining_amount <= 0.0 {
            return Err(CoreError::Conflict("این صورتحساب قبلاً به‌طور کامل تسویه شده است".into()));
        }

        let pay_amount = input.amount.unwrap_or(inv.remaining_amount).min(inv.remaining_amount);
        if pay_amount <= 0.0 {
            return Err(CoreError::Validation("مبلغ پرداخت باید مثبت باشد".into()));
        }

        // Convert to target account currency if needed
        let acc = self.get_account(&input.account_id)?;
        let tx_amount = if acc.currency == inv.currency {
            pay_amount
        } else {
            let conn = self.lock_conn()?;
            let rates = Self::rates_map(&conn)?;
            let irt = Self::to_irt(pay_amount, &inv.currency, &rates);
            let acc_rate = rates.get(&acc.currency).copied().unwrap_or(1.0);
            round_money(irt / acc_rate, &acc.currency)
        };

        let tx_created = self.create_transaction(
            CreateTransactionInput {
                kind: "income".to_string(),
                amount: tx_amount,
                account_id: input.account_id,
                category_id: Some("cat_inc_freelance".to_string()),
                project_id: inv.project_id.clone(),
                client_id: Some(inv.client_id.clone()),
                invoice_id: Some(inv.id.clone()),
                debt_id: None,
                cost_center_id: None,
                title: format!("تسویه صورتحساب {} — {}", inv.invoice_number, inv.client_name),
                notes: input.notes,
                tags: vec!["فاکتور".into(), inv.invoice_number.clone()],
                occurred_at: input.occurred_at,
                idempotency_key: None,
            },
            actor,
        )?;

        let new_paid = round_money(inv.paid_amount + pay_amount, &inv.currency);
        let new_status = if new_paid >= inv.total - 0.01 { "paid" } else { "partial" };

        {
            let conn = self.lock_conn()?;
            conn.execute(
                "UPDATE invoices SET paid_amount = ?1, status = ?2 WHERE id = ?3",
                params![new_paid, new_status, inv.id],
            )?;
            Self::write_audit(
                &conn,
                actor,
                "invoice.paid",
                "invoice",
                Some(&inv.id),
                &format!("پرداخت {} {} برای صورتحساب {}", pay_amount, inv.currency, inv.invoice_number),
                None,
            )?;
        }

        let updated_inv = self
            .list_invoices(None)?
            .into_iter()
            .find(|i| i.id == inv.id)
            .ok_or_else(|| CoreError::NotFound(inv.id.clone()))?;

        self.emit("invoice.paid", format!("صورتحساب {} پرداخت شد", updated_inv.invoice_number), &actor.actor_name, json!({
            "invoice": updated_inv,
            "transaction": tx_created
        }));

        Ok(json!({
            "invoice": updated_inv,
            "transaction": tx_created
        }))
    }

    // =========================================================================
    // BUDGETS, GOALS, DEBTS, RECURRING BILLS
    // =========================================================================

    pub fn list_budgets(&self, jalali_month: Option<&str>) -> CoreResult<Vec<Budget>> {
        let jm = jalali_month
            .filter(|s| !s.trim().is_empty())
            .map(String::from)
            .unwrap_or_else(current_jalali_month);
        let (start_iso, end_iso) = parse_jalali_month(&jm)
            .map(|(y, m)| jalali_month_bounds(y, m))
            .unwrap_or_else(|| {
                let t = today_jalali();
                jalali_month_bounds(t.year, t.month)
            });

        let conn = self.lock_conn()?;
        let rates = Self::rates_map(&conn)?;

        let mut stmt = conn.prepare(
            "SELECT b.id, b.category_id, c.name, c.icon, c.color, b.jalali_month, b.limit_amount, b.currency
             FROM budgets b JOIN categories c ON c.id = b.category_id
             WHERE b.jalali_month = ?1 ORDER BY c.sort_order ASC",
        )?;

        let rows: Vec<(String, String, String, String, String, String, f64, String)> = stmt
            .query_map(params![jm], |r| {
                Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?, r.get(7)?))
            })?
            .collect::<Result<Vec<_>, _>>()?;

        // Single batched SQL aggregation instead of N+1 queries!
        let mut spent_by_cat: HashMap<String, f64> = HashMap::new();
        {
            let mut s_stmt = conn.prepare(
                "SELECT category_id, currency, SUM(amount)
                 FROM transactions
                 WHERE kind = 'expense' AND category_id IS NOT NULL AND occurred_at >= ?1 AND occurred_at <= ?2
                 GROUP BY category_id, currency",
            )?;
            let agg_rows = s_stmt.query_map(params![start_iso, end_iso], |r| {
                Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, f64>(2)?))
            })?;
            for ar in agg_rows {
                let (cid, cur, sum_amt) = ar?;
                *spent_by_cat.entry(cid).or_insert(0.0) += Self::to_irt(sum_amt, &cur, &rates);
            }
        }

        let mut out = Vec::with_capacity(rows.len());
        for (id, category_id, category_name, category_icon, category_color, jmonth, limit_amount, currency) in rows {
            let spent_irt = round_money(spent_by_cat.get(&category_id).copied().unwrap_or(0.0), "IRT");
            let remaining = (limit_amount - spent_irt).max(0.0);
            let pct = if limit_amount > 0.0 {
                (spent_irt / limit_amount) * 100.0
            } else {
                0.0
            };
            let status = if pct >= 100.0 {
                "exceeded"
            } else if pct >= 80.0 {
                "warning"
            } else {
                "ok"
            };
            out.push(Budget {
                id,
                category_id,
                category_name,
                category_icon,
                category_color,
                jalali_month: jmonth,
                limit_amount,
                currency,
                spent_amount: spent_irt,
                remaining_amount: remaining,
                percent_used: (pct * 10.0).round() / 10.0,
                status: status.to_string(),
            });
        }
        Ok(out)
    }

    pub fn set_budget(&self, input: SetBudgetInput, actor: &ActorContext) -> CoreResult<Budget> {
        if !input.limit_amount.is_finite() || input.limit_amount <= 0.0 {
            return Err(CoreError::Validation("سقف بودجه باید مثبت باشد".into()));
        }
        let jm = input.jalali_month.unwrap_or_else(current_jalali_month);
        let id = format!("bdg_{}", &Uuid::new_v4().simple().to_string()[..10]);
        let currency = normalize_currency(&input.currency);
        {
            let conn = self.lock_conn()?;
            conn.execute(
                "INSERT INTO budgets (id, category_id, jalali_month, limit_amount, currency)
                 VALUES (?1, ?2, ?3, ?4, ?5)
                 ON CONFLICT(category_id, jalali_month) DO UPDATE SET limit_amount = excluded.limit_amount",
                params![id, input.category_id, jm, round_money(input.limit_amount, &currency), currency],
            )?;
            Self::write_audit(&conn, actor, "budget.set", "budget", Some(&input.category_id), &format!("تنظیم بودجه ماه {} به مبلغ {}", jm, input.limit_amount as i64), None)?;
        }
        let list = self.list_budgets(Some(&jm))?;
        let bdg = list
            .into_iter()
            .find(|b| b.category_id == input.category_id)
            .ok_or_else(|| CoreError::NotFound("دسته‌بندی بودجه یافت نشد".into()))?;
        self.emit("budget.updated", format!("بودجه «{}» تنظیم شد", bdg.category_name), &actor.actor_name, json!(bdg));
        Ok(bdg)
    }

    pub fn list_goals(&self) -> CoreResult<Vec<SavingsGoal>> {
        let conn = self.lock_conn()?;
        let mut stmt = conn.prepare(
            "SELECT id, title, target_amount, current_amount, currency, target_date, color, icon, notes, created_at FROM savings_goals ORDER BY created_at DESC",
        )?;
        let rows = stmt.query_map([], |r| {
            let target: f64 = r.get(2)?;
            let current: f64 = r.get(3)?;
            let tdate: Option<String> = r.get(5)?;
            let pct = if target > 0.0 { ((current / target) * 100.0).min(100.0) } else { 0.0 };
            Ok(SavingsGoal {
                id: r.get(0)?,
                title: r.get(1)?,
                target_amount: target,
                current_amount: current,
                currency: r.get(4)?,
                jalali_target_date: tdate.as_deref().map(iso_to_jalali_str),
                target_date: tdate,
                color: r.get(6)?,
                icon: r.get(7)?,
                notes: r.get(8)?,
                percent_complete: (pct * 10.0).round() / 10.0,
                created_at: r.get(9)?,
            })
        })?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    }

    pub fn create_goal(&self, input: CreateGoalInput, actor: &ActorContext) -> CoreResult<SavingsGoal> {
        if input.title.trim().is_empty() || input.target_amount <= 0.0 {
            return Err(CoreError::Validation("عنوان و مبلغ هدف معتبر نیست".into()));
        }
        let id = format!("goal_{}", &Uuid::new_v4().simple().to_string()[..10]);
        let currency = normalize_currency(&input.currency);
        let tdate = input.target_date.as_deref().map(|d| Self::resolve_date(Some(d)));
        let now = Utc::now().to_rfc3339();
        {
            let conn = self.lock_conn()?;
            conn.execute(
                "INSERT INTO savings_goals (id, title, target_amount, current_amount, currency, target_date, color, icon, notes, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
                params![id, input.title.trim(), input.target_amount, input.current_amount, currency, tdate, input.color, input.icon, input.notes, now],
            )?;
            Self::write_audit(&conn, actor, "goal.created", "goal", Some(&id), &format!("ایجاد هدف مالی «{}»", input.title.trim()), None)?;
        }
        let g = self.list_goals()?.into_iter().find(|x| x.id == id).ok_or_else(|| CoreError::NotFound(id))?;
        self.emit("goal.created", format!("هدف «{}» اضافه شد", g.title), &actor.actor_name, json!(g));
        Ok(g)
    }

    pub fn contribute_goal(&self, id: &str, amount: f64, actor: &ActorContext) -> CoreResult<SavingsGoal> {
        if !amount.is_finite() || amount <= 0.0 {
            return Err(CoreError::Validation("مبلغ واریز به هدف باید مثبت باشد".into()));
        }
        {
            let conn = self.lock_conn()?;
            let updated = conn.execute(
                "UPDATE savings_goals SET current_amount = current_amount + ?1 WHERE id = ?2",
                params![amount, id],
            )?;
            if updated == 0 {
                return Err(CoreError::NotFound("هدف مالی یافت نشد".into()));
            }
            Self::write_audit(&conn, actor, "goal.contributed", "goal", Some(id), &format!("افزایش پس‌انداز هدف به مبلغ {}", amount as i64), None)?;
        }
        let g = self.list_goals()?.into_iter().find(|x| x.id == id).ok_or_else(|| CoreError::NotFound(id.into()))?;
        self.emit("goal.updated", format!("پس‌انداز هدف «{}» بروزرسانی شد", g.title), &actor.actor_name, json!(g));
        Ok(g)
    }

    pub fn list_debts(&self) -> CoreResult<Vec<Debt>> {
        let conn = self.lock_conn()?;
        let mut stmt = conn.prepare(
            "SELECT id, kind, person_name, title, total_amount, paid_amount, currency, due_date, status, notes, created_at FROM debts ORDER BY CASE status WHEN 'open' THEN 1 WHEN 'partial' THEN 2 ELSE 3 END, created_at DESC",
        )?;
        let rows = stmt.query_map([], |r| {
            let total: f64 = r.get(4)?;
            let paid: f64 = r.get(5)?;
            let ddate: Option<String> = r.get(7)?;
            Ok(Debt {
                id: r.get(0)?,
                kind: r.get(1)?,
                person_name: r.get(2)?,
                title: r.get(3)?,
                total_amount: total,
                paid_amount: paid,
                remaining_amount: (total - paid).max(0.0),
                currency: r.get(6)?,
                jalali_due_date: ddate.as_deref().map(iso_to_jalali_str),
                due_date: ddate,
                status: r.get(8)?,
                notes: r.get(9)?,
                created_at: r.get(10)?,
            })
        })?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    }

    pub fn create_debt(&self, input: CreateDebtInput, actor: &ActorContext) -> CoreResult<Debt> {
        if input.kind != "receivable" && input.kind != "payable" {
            return Err(CoreError::Validation("نوع باید receivable (طلب) یا payable (بدهی) باشد".into()));
        }
        if input.total_amount <= 0.0 || input.person_name.trim().is_empty() {
            return Err(CoreError::Validation("نام شخص و مبلغ معتبر نیست".into()));
        }
        let id = format!("debt_{}", &Uuid::new_v4().simple().to_string()[..10]);
        let currency = normalize_currency(&input.currency);
        let ddate = input.due_date.as_deref().map(|d| Self::resolve_date(Some(d)));
        let now = Utc::now().to_rfc3339();
        {
            let conn = self.lock_conn()?;
            conn.execute(
                "INSERT INTO debts (id, kind, person_name, title, total_amount, paid_amount, currency, due_date, status, notes, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, 0, ?6, ?7, 'open', ?8, ?9)",
                params![id, input.kind, input.person_name.trim(), input.title.trim(), round_money(input.total_amount, &currency), currency, ddate, input.notes, now],
            )?;
            let kfa = if input.kind == "receivable" { "طلب" } else { "بدهی" };
            Self::write_audit(&conn, actor, "debt.created", "debt", Some(&id), &format!("ثبت {} جدید: {} ({})", kfa, input.person_name, input.title), None)?;
        }
        let d = self.list_debts()?.into_iter().find(|x| x.id == id).ok_or_else(|| CoreError::NotFound(id))?;
        self.emit("debt.created", format!("ثبت تعهد مالی: {}", d.title), &actor.actor_name, json!(d));
        Ok(d)
    }

    pub(crate) fn convert_to_account_currency(&self, amount: f64, from_currency: &str, account_id: &str) -> CoreResult<f64> {
        let acc = self.get_account(account_id)?;
        let src = normalize_currency(from_currency);
        if acc.currency == src {
            return Ok(round_money(amount, &acc.currency));
        }
        let conn = self.lock_conn()?;
        let rates = Self::rates_map(&conn)?;
        let irt = Self::to_irt(amount, &src, &rates);
        let acc_rate = rates.get(&acc.currency).copied().unwrap_or(1.0).max(0.0001);
        Ok(round_money(irt / acc_rate, &acc.currency))
    }

    pub fn record_debt_payment(&self, input: DebtPaymentInput, actor: &ActorContext) -> CoreResult<Value> {
        let debt = self
            .list_debts()?
            .into_iter()
            .find(|d| d.id == input.debt_id)
            .ok_or_else(|| CoreError::NotFound("بدهی/طلب یافت نشد".into()))?;
        let pay = input.amount.min(debt.remaining_amount);
        if pay <= 0.0 {
            return Err(CoreError::Validation("مبلغ پرداخت نامعتبر است یا قبلاً تسویه شده".into()));
        }

        let tx_amount = self.convert_to_account_currency(pay, &debt.currency, &input.account_id)?;
        let tx_kind = if debt.kind == "receivable" { "income" } else { "expense" };
        let tx_title = if debt.kind == "receivable" {
            format!("دریافت طلب از {} — {}", debt.person_name, debt.title)
        } else {
            format!("پرداخت بدهی به {} — {}", debt.person_name, debt.title)
        };

        let tx = self.create_transaction(
            CreateTransactionInput {
                kind: tx_kind.into(),
                amount: tx_amount,
                account_id: input.account_id,
                category_id: Some(if tx_kind == "income" { "cat_inc_other".into() } else { "cat_exp_other".into() }),
                project_id: None,
                client_id: None,
                invoice_id: None,
                debt_id: Some(debt.id.clone()),
                cost_center_id: None,
                title: tx_title,
                notes: input.notes,
                tags: vec!["تسویه".into()],
                occurred_at: input.occurred_at,
                idempotency_key: None,
            },
            actor,
        )?;

        let new_paid = round_money(debt.paid_amount + pay, &debt.currency);
        let new_status = if new_paid >= debt.total_amount - 0.01 { "settled" } else { "partial" };
        {
            let conn = self.lock_conn()?;
            conn.execute("UPDATE debts SET paid_amount = ?1, status = ?2 WHERE id = ?3", params![new_paid, new_status, debt.id])?;
        }
        let updated = self.list_debts()?.into_iter().find(|d| d.id == debt.id).ok_or_else(|| CoreError::NotFound(debt.id))?;
        self.emit("debt.paid", format!("تسویه {} ثبت شد", updated.person_name), &actor.actor_name, json!({"debt": updated, "transaction": tx}));
        Ok(json!({"debt": updated, "transaction": tx}))
    }

    pub fn list_recurring(&self) -> CoreResult<Vec<RecurringBill>> {
        let conn = self.lock_conn()?;
        let mut stmt = conn.prepare(
            "SELECT r.id, r.title, r.kind, r.amount, r.currency, r.account_id, a.name, r.category_id, c.name, r.frequency, r.day_of_month, r.next_due_date, r.is_active, r.notes, r.created_at
             FROM recurring_bills r
             LEFT JOIN accounts a ON a.id = r.account_id
             LEFT JOIN categories c ON c.id = r.category_id
             ORDER BY r.is_active DESC, r.next_due_date ASC",
        )?;
        let rows = stmt.query_map([], |r| {
            let next_due: String = r.get(11)?;
            Ok(RecurringBill {
                id: r.get(0)?,
                title: r.get(1)?,
                kind: r.get(2)?,
                amount: r.get(3)?,
                currency: r.get(4)?,
                account_id: r.get(5)?,
                account_name: r.get(6)?,
                category_id: r.get(7)?,
                category_name: r.get(8)?,
                frequency: r.get(9)?,
                day_of_month: r.get(10)?,
                jalali_next_due_date: iso_to_jalali_str(&next_due),
                next_due_date: next_due,
                is_active: r.get::<_, i32>(12)? != 0,
                notes: r.get(13)?,
                created_at: r.get(14)?,
            })
        })?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    }

    pub fn create_recurring(&self, input: CreateRecurringInput, actor: &ActorContext) -> CoreResult<RecurringBill> {
        if input.title.trim().is_empty() || input.amount <= 0.0 {
            return Err(CoreError::Validation("عنوان و مبلغ پرداخت دوره‌ای نامعتبر است".into()));
        }
        let id = format!("rec_{}", &Uuid::new_v4().simple().to_string()[..10]);
        let currency = normalize_currency(&input.currency);
        let next_due = Self::resolve_date(input.next_due_date.as_deref());
        let now = Utc::now().to_rfc3339();
        {
            let conn = self.lock_conn()?;
            conn.execute(
                "INSERT INTO recurring_bills (id, title, kind, amount, currency, account_id, category_id, frequency, day_of_month, next_due_date, is_active, notes, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, 1, ?11, ?12)",
                params![id, input.title.trim(), input.kind, round_money(input.amount, &currency), currency, input.account_id, input.category_id, input.frequency, input.day_of_month.clamp(1, 30), next_due, input.notes, now],
            )?;
            Self::write_audit(&conn, actor, "recurring.created", "recurring", Some(&id), &format!("ایجاد اشتراک/هزینه دوره‌ای «{}»", input.title.trim()), None)?;
        }
        let rec = self.list_recurring()?.into_iter().find(|r| r.id == id).ok_or_else(|| CoreError::NotFound(id))?;
        Ok(rec)
    }

    pub fn pay_recurring(&self, id: &str, account_id_override: Option<String>, actor: &ActorContext) -> CoreResult<Value> {
        let rec = self
            .list_recurring()?
            .into_iter()
            .find(|r| r.id == id)
            .ok_or_else(|| CoreError::NotFound("پرداخت دوره‌ای یافت نشد".into()))?;
        let acc_id = account_id_override
            .or(rec.account_id.clone())
            .or_else(|| self.list_accounts(false).ok().and_then(|a| a.into_iter().next().map(|x| x.id)))
            .ok_or_else(|| CoreError::Validation("حسابی برای ثبت پرداخت مشخص نشده است".into()))?;

        let tx_amount = self.convert_to_account_currency(rec.amount, &rec.currency, &acc_id)?;
        let tx = self.create_transaction(
            CreateTransactionInput {
                kind: rec.kind.clone(),
                amount: tx_amount,
                account_id: acc_id,
                category_id: rec.category_id.clone(),
                project_id: None,
                client_id: None,
                invoice_id: None,
                debt_id: None,
                cost_center_id: None,
                title: rec.title.clone(),
                notes: Some("ثبت شده از فهرست پرداخت‌های دوره‌ای".into()),
                tags: vec!["دوره‌ای".into()],
                occurred_at: None,
                idempotency_key: None,
            },
            actor,
        )?;

        let cur_due = NaiveDate::parse_from_str(&rec.next_due_date, "%Y-%m-%d").unwrap_or_else(|_| chrono::Local::now().date_naive());
        let next = match rec.frequency.as_str() {
            "weekly" => cur_due + Duration::days(7),
            "yearly" => cur_due.with_year(cur_due.year() + 1).unwrap_or(cur_due + Duration::days(365)),
            _ => cur_due + Duration::days(30),
        };
        {
            let conn = self.lock_conn()?;
            conn.execute("UPDATE recurring_bills SET next_due_date = ?1 WHERE id = ?2", params![next.format("%Y-%m-%d").to_string(), id])?;
        }
        Ok(json!({ "transaction": tx, "next_due_date": next.format("%Y-%m-%d").to_string() }))
    }

    // =========================================================================
    // IRANIAN SAYAD CHEQUES (PAYABLE & RECEIVABLE)
    // =========================================================================

    pub fn list_cheques(&self, status: Option<&str>) -> CoreResult<Vec<Cheque>> {
        let conn = self.lock_conn()?;
        let today = chrono::Local::now().date_naive();
        let sql = if status.is_some() {
            "SELECT c.id, c.kind, c.sayad_id, c.bank_name, c.party_name, c.amount, c.currency, c.due_date, c.status, c.account_id, a.name, c.notes, c.cleared_tx_id, c.created_at
             FROM cheques c LEFT JOIN accounts a ON a.id = c.account_id
             WHERE c.status = ?1
             ORDER BY CASE c.status WHEN 'pending' THEN 1 WHEN 'bounced' THEN 2 ELSE 3 END, c.due_date ASC"
        } else {
            "SELECT c.id, c.kind, c.sayad_id, c.bank_name, c.party_name, c.amount, c.currency, c.due_date, c.status, c.account_id, a.name, c.notes, c.cleared_tx_id, c.created_at
             FROM cheques c LEFT JOIN accounts a ON a.id = c.account_id
             ORDER BY CASE c.status WHEN 'pending' THEN 1 WHEN 'bounced' THEN 2 ELSE 3 END, c.due_date ASC"
        };
        let mut stmt = conn.prepare(sql)?;
        let map_row = |r: &rusqlite::Row<'_>| -> rusqlite::Result<Cheque> {
            let due: String = r.get(7)?;
            let due_nd = NaiveDate::parse_from_str(&due, "%Y-%m-%d").unwrap_or(today);
            Ok(Cheque {
                id: r.get(0)?,
                kind: r.get(1)?,
                sayad_id: r.get(2)?,
                bank_name: r.get(3)?,
                party_name: r.get(4)?,
                amount: r.get(5)?,
                currency: r.get(6)?,
                jalali_due_date: iso_to_jalali_str(&due),
                due_date: due,
                days_until_due: (due_nd - today).num_days(),
                status: r.get(8)?,
                account_id: r.get(9)?,
                account_name: r.get(10)?,
                notes: r.get(11)?,
                cleared_tx_id: r.get(12)?,
                created_at: r.get(13)?,
            })
        };
        let rows = if let Some(st) = status {
            stmt.query_map(params![st], map_row)?.collect::<Result<Vec<_>, _>>()?
        } else {
            stmt.query_map([], map_row)?.collect::<Result<Vec<_>, _>>()?
        };
        Ok(rows)
    }

    pub fn create_cheque(&self, input: CreateChequeInput, actor: &ActorContext) -> CoreResult<Cheque> {
        if input.party_name.trim().is_empty() || input.amount <= 0.0 {
            return Err(CoreError::Validation("نام طرف حساب و مبلغ چک الزامی است".into()));
        }
        let id = format!("chq_{}", &Uuid::new_v4().simple().to_string()[..10]);
        let kind = if input.kind == "receivable" { "receivable" } else { "payable" };
        let currency = normalize_currency(&input.currency);
        let due_date = Self::resolve_date(Some(&input.due_date));
        let now = Utc::now().to_rfc3339();
        {
            let conn = self.lock_conn()?;
            conn.execute(
                "INSERT INTO cheques (id, kind, sayad_id, bank_name, party_name, amount, currency, due_date, status, account_id, notes, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, 'pending', ?9, ?10, ?11)",
                params![
                    id,
                    kind,
                    input.sayad_id.filter(|s| !s.trim().is_empty()),
                    input.bank_name.trim(),
                    input.party_name.trim(),
                    round_money(input.amount, &currency),
                    currency,
                    due_date,
                    input.account_id,
                    input.notes,
                    now
                ],
            )?;
            let kfa = if kind == "receivable" { "دریافتی" } else { "پرداختی" };
            Self::write_audit(
                &conn,
                actor,
                "cheque.created",
                "cheque",
                Some(&id),
                &format!("ثبت چک صیادی {} — {}", kfa, input.party_name.trim()),
                None,
            )?;
        }
        let chq = self
            .list_cheques(None)?
            .into_iter()
            .find(|c| c.id == id)
            .ok_or_else(|| CoreError::NotFound(id))?;
        self.emit("cheque.created", format!("چک جدید برای {} ثبت شد", chq.party_name), &actor.actor_name, json!(chq));
        Ok(chq)
    }

    pub fn clear_cheque(&self, id: &str, input: ClearChequeInput, actor: &ActorContext) -> CoreResult<Value> {
        let chq = self
            .list_cheques(None)?
            .into_iter()
            .find(|c| c.id == id)
            .ok_or_else(|| CoreError::NotFound("چک یافت نشد".into()))?;
        if chq.status == "cleared" {
            return Err(CoreError::Conflict("این چک قبلاً پاس شده است".into()));
        }
        let acc_id = input
            .account_id
            .or(chq.account_id.clone())
            .or_else(|| self.list_accounts(false).ok().and_then(|a| a.into_iter().next().map(|x| x.id)))
            .ok_or_else(|| CoreError::Validation("حساب بانکی برای پاس کردن چک مشخص نشده است".into()))?;

        let tx_amount = self.convert_to_account_currency(chq.amount, &chq.currency, &acc_id)?;
        let tx_kind = if chq.kind == "receivable" { "income" } else { "expense" };
        let tx_title = if chq.kind == "receivable" {
            format!("پاس شدن چک دریافتی از {}", chq.party_name)
        } else {
            format!("پاس شدن چک پرداختی به {}", chq.party_name)
        };
        let cat = if tx_kind == "income" { "cat_inc_other" } else { "cat_exp_installment" };
        let tx = self.create_transaction(
            CreateTransactionInput {
                kind: tx_kind.into(),
                amount: tx_amount,
                account_id: acc_id,
                category_id: Some(cat.into()),
                project_id: None,
                client_id: None,
                invoice_id: None,
                debt_id: None,
                cost_center_id: None,
                title: tx_title,
                notes: input.notes.or_else(|| chq.sayad_id.as_ref().map(|s| format!("شناسه صیاد: {}", s))),
                tags: vec!["چک صیادی".into()],
                occurred_at: input.occurred_at,
                idempotency_key: None,
            },
            actor,
        )?;
        {
            let conn = self.lock_conn()?;
            conn.execute(
                "UPDATE cheques SET status = 'cleared', cleared_tx_id = ?1 WHERE id = ?2",
                params![tx.id, id],
            )?;
            Self::write_audit(&conn, actor, "cheque.cleared", "cheque", Some(id), &format!("پاس شدن چک {}", chq.party_name), None)?;
        }
        let updated = self
            .list_cheques(None)?
            .into_iter()
            .find(|c| c.id == id)
            .ok_or_else(|| CoreError::NotFound(id.into()))?;
        self.emit("cheque.cleared", format!("چک {} پاس شد", updated.party_name), &actor.actor_name, json!({ "cheque": updated, "transaction": tx }));
        Ok(json!({ "cheque": updated, "transaction": tx }))
    }

    pub fn update_cheque_status(&self, id: &str, status: &str, actor: &ActorContext) -> CoreResult<Cheque> {
        let valid = match status {
            "pending" | "cleared" | "bounced" | "canceled" => status,
            _ => return Err(CoreError::Validation("وضعیت چک نامعتبر است".into())),
        };
        {
            let conn = self.lock_conn()?;
            conn.execute("UPDATE cheques SET status = ?1 WHERE id = ?2", params![valid, id])?;
            Self::write_audit(&conn, actor, "cheque.updated", "cheque", Some(id), &format!("تغییر وضعیت چک به {}", valid), None)?;
        }
        self.list_cheques(None)?
            .into_iter()
            .find(|c| c.id == id)
            .ok_or_else(|| CoreError::NotFound("چک یافت نشد".into()))
    }

    pub fn delete_cheque(&self, id: &str, actor: &ActorContext) -> CoreResult<()> {
        let conn = self.lock_conn()?;
        conn.execute("DELETE FROM cheques WHERE id = ?1", params![id])?;
        Self::write_audit(&conn, actor, "cheque.deleted", "cheque", Some(id), "حذف چک از فهرست", None)?;
        Ok(())
    }

    // =========================================================================
    // PERSONAL TOOLS: SPLIT EXPENSE (DONG), 50/30/20 BUDGET WIZARD & MOM COMPARE
    // =========================================================================

    pub fn record_split_expense(&self, input: SplitExpenseInput, actor: &ActorContext) -> CoreResult<Value> {
        if input.title.trim().is_empty() || input.total_amount <= 0.0 {
            return Err(CoreError::Validation("عنوان و مبلغ کل خرج مشترک الزامی است".into()));
        }
        // Record full paid expense from user's bank card so balance matches reality,
        // AND create receivable debt entries for each friend's share!
        let tx = self.create_transaction(
            CreateTransactionInput {
                kind: "expense".into(),
                amount: input.total_amount,
                account_id: input.account_id,
                category_id: input.category_id.or_else(|| Some("cat_exp_fun".into())),
                project_id: None,
                client_id: None,
                invoice_id: None,
                debt_id: None,
                cost_center_id: None,
                title: format!("{} (دُنگ من: {} تومان)", input.title.trim(), input.my_share as i64),
                notes: input.notes.clone(),
                tags: vec!["دُنگ".into(), "خرج مشترک".into()],
                occurred_at: input.occurred_at.clone(),
                idempotency_key: None,
            },
            actor,
        )?;

        let mut created_debts = Vec::new();
        for p in input.participants {
            if p.name.trim().is_empty() || p.share_amount <= 0.0 {
                continue;
            }
            let d = self.create_debt(
                CreateDebtInput {
                    kind: "receivable".into(),
                    person_name: p.name.trim().to_string(),
                    title: format!("سهم دُنگ: {}", input.title.trim()),
                    total_amount: p.share_amount,
                    currency: "IRT".into(),
                    due_date: None,
                    notes: input.notes.clone(),
                },
                actor,
            )?;
            created_debts.push(d);
        }

        Ok(json!({
            "transaction": tx,
            "receivables_created": created_debts.len(),
            "debts": created_debts
        }))
    }

    pub fn apply_50_30_20_budgets(&self, monthly_income_irt: f64, actor: &ActorContext) -> CoreResult<Vec<Budget>> {
        if monthly_income_irt <= 0.0 {
            return Err(CoreError::Validation("درآمد ماهانه باید بزرگ‌تر از صفر باشد".into()));
        }
        // 50% Needs (housing 26%, food 16%, transport 5%, health 3%) + 30% Wants (shopping 14%, fun 11%, internet/subs 5%)
        // Remaining 20% automatically reserved for savings!
        let allocations = [
            ("cat_exp_housing", 0.26),
            ("cat_exp_food", 0.16),
            ("cat_exp_transport", 0.05),
            ("cat_exp_health", 0.03),
            ("cat_exp_shopping", 0.14),
            ("cat_exp_fun", 0.11),
            ("cat_exp_tools", 0.05),
        ];
        let cur_jm = current_jalali_month();
        let mut results = Vec::new();
        for (cat_id, ratio) in allocations {
            let lim = ((monthly_income_irt * ratio) / 100_000.0).round() * 100_000.0;
            if lim > 0.0 {
                let b = self.set_budget(
                    SetBudgetInput {
                        category_id: cat_id.into(),
                        jalali_month: Some(cur_jm.clone()),
                        limit_amount: lim,
                        currency: "IRT".into(),
                    },
                    actor,
                )?;
                results.push(b);
            }
        }
        // Also set monthly_spending_goal_irt to 80% of income (preserving 20% savings!)
        let mut s = self.get_settings()?;
        s.monthly_spending_goal_irt = round_money(monthly_income_irt * 0.80, "IRT");
        let _ = self.save_settings(s);
        Ok(results)
    }

    pub fn get_month_comparison(&self) -> CoreResult<Vec<MonthCategoryComparison>> {
        let months = prev_jalali_months(2);
        if months.len() < 2 {
            return Ok(vec![]);
        }
        let (py, pm) = months[0];
        let (cy, cm) = months[1];
        let (p_start, p_end) = jalali_month_bounds(py, pm);
        let (c_start, c_end) = jalali_month_bounds(cy, cm);

        let conn = self.lock_conn()?;
        let rates = Self::rates_map(&conn)?;
        let mut map: HashMap<String, (String, String, f64, f64)> = HashMap::new();

        let mut stmt = conn.prepare(
            "SELECT t.occurred_at, t.amount, t.currency, COALESCE(t.category_id, 'other'), COALESCE(c.name, 'سایر'), COALESCE(c.color, '#64748B')
             FROM transactions t LEFT JOIN categories c ON c.id = t.category_id
             WHERE t.kind = 'expense' AND t.occurred_at >= ?1 AND t.occurred_at <= ?2",
        )?;
        let rows = stmt.query_map(params![p_start, c_end], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, f64>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, String>(4)?,
                r.get::<_, String>(5)?,
            ))
        })?;
        for row in rows {
            let (dt, amt, cur, cid, cname, ccolor) = row?;
            let irt = Self::to_irt(amt, &cur, &rates);
            let entry = map.entry(cid).or_insert((cname, ccolor, 0.0, 0.0));
            if dt >= c_start && dt <= c_end {
                entry.2 += irt;
            } else if dt >= p_start && dt <= p_end {
                entry.3 += irt;
            }
        }

        let mut list: Vec<MonthCategoryComparison> = map
            .into_iter()
            .map(|(cid, (name, color, cur_v, prev_v))| {
                let delta = cur_v - prev_v;
                let pct = if prev_v > 0.0 {
                    ((delta / prev_v) * 1000.0).round() / 10.0
                } else if cur_v > 0.0 {
                    100.0
                } else {
                    0.0
                };
                MonthCategoryComparison {
                    category_id: cid,
                    category_name: name,
                    category_color: color,
                    current_month_irt: round_money(cur_v, "IRT"),
                    previous_month_irt: round_money(prev_v, "IRT"),
                    delta_irt: round_money(delta, "IRT"),
                    delta_percent: pct,
                }
            })
            .collect();
        list.sort_by(|a, b| b.current_month_irt.partial_cmp(&a.current_month_irt).unwrap_or(std::cmp::Ordering::Equal));
        Ok(list)
    }

    // =========================================================================
    // FREELANCE PROJECT MILESTONES & PROFITABILITY ANALYTICS
    // =========================================================================

    pub fn list_milestones(&self, project_id: Option<&str>) -> CoreResult<Vec<ProjectMilestone>> {
        let conn = self.lock_conn()?;
        let sql = if project_id.is_some() {
            "SELECT m.id, m.project_id, p.title, m.title, m.amount, m.currency, m.due_date, m.status, m.sort_order, m.invoice_id, m.tx_id, m.notes, m.created_at
             FROM project_milestones m JOIN projects p ON p.id = m.project_id
             WHERE m.project_id = ?1
             ORDER BY m.sort_order ASC, m.created_at ASC"
        } else {
            "SELECT m.id, m.project_id, p.title, m.title, m.amount, m.currency, m.due_date, m.status, m.sort_order, m.invoice_id, m.tx_id, m.notes, m.created_at
             FROM project_milestones m JOIN projects p ON p.id = m.project_id
             ORDER BY m.project_id ASC, m.sort_order ASC, m.created_at ASC"
        };
        let mut stmt = conn.prepare(sql)?;
        let map_row = |r: &rusqlite::Row<'_>| -> rusqlite::Result<ProjectMilestone> {
            let due: Option<String> = r.get(6)?;
            Ok(ProjectMilestone {
                id: r.get(0)?,
                project_id: r.get(1)?,
                project_title: r.get(2)?,
                title: r.get(3)?,
                amount: r.get(4)?,
                currency: r.get(5)?,
                jalali_due_date: due.as_deref().map(iso_to_jalali_str),
                due_date: due,
                status: r.get(7)?,
                sort_order: r.get(8)?,
                invoice_id: r.get(9)?,
                tx_id: r.get(10)?,
                notes: r.get(11)?,
                created_at: r.get(12)?,
            })
        };
        let rows = if let Some(pid) = project_id {
            stmt.query_map(params![pid], map_row)?.collect::<Result<Vec<_>, _>>()?
        } else {
            stmt.query_map([], map_row)?.collect::<Result<Vec<_>, _>>()?
        };
        Ok(rows)
    }

    pub fn create_milestone(&self, input: CreateMilestoneInput, actor: &ActorContext) -> CoreResult<ProjectMilestone> {
        if input.title.trim().is_empty() || input.amount < 0.0 {
            return Err(CoreError::Validation("عنوان مایلستون الزامی است".into()));
        }
        let proj = self
            .list_projects(None)?
            .into_iter()
            .find(|p| p.id == input.project_id)
            .ok_or_else(|| CoreError::NotFound("پروژه یافت نشد".into()))?;
        let id = format!("ms_{}", &Uuid::new_v4().simple().to_string()[..10]);
        let currency = normalize_currency(input.currency.as_deref().unwrap_or(&proj.currency));
        let due_date = input.due_date.as_deref().map(|d| Self::resolve_date(Some(d)));
        let now = Utc::now().to_rfc3339();
        {
            let conn = self.lock_conn()?;
            conn.execute(
                "INSERT INTO project_milestones (id, project_id, title, amount, currency, due_date, status, sort_order, notes, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, 'pending', ?7, ?8, ?9)",
                params![id, input.project_id, input.title.trim(), round_money(input.amount, &currency), currency, due_date, input.sort_order, input.notes, now],
            )?;
            Self::write_audit(&conn, actor, "milestone.created", "milestone", Some(&id), &format!("ایجاد فاز «{}» برای پروژه {}", input.title.trim(), proj.title), None)?;
        }
        self.list_milestones(Some(&input.project_id))?
            .into_iter()
            .find(|m| m.id == id)
            .ok_or_else(|| CoreError::NotFound(id))
    }

    pub fn update_milestone(&self, id: &str, input: UpdateMilestoneInput, actor: &ActorContext) -> CoreResult<ProjectMilestone> {
        let existing = self
            .list_milestones(None)?
            .into_iter()
            .find(|m| m.id == id)
            .ok_or_else(|| CoreError::NotFound("مایلستون یافت نشد".into()))?;
        let title = input.title.unwrap_or(existing.title);
        let amount = round_money(input.amount.unwrap_or(existing.amount).max(0.0), &existing.currency);
        let due_date = input.due_date.as_deref().map(|d| Self::resolve_date(Some(d))).or(existing.due_date);
        let status = input.status.unwrap_or(existing.status);
        let notes = input.notes.or(existing.notes);
        {
            let conn = self.lock_conn()?;
            conn.execute(
                "UPDATE project_milestones SET title=?1, amount=?2, due_date=?3, status=?4, notes=?5 WHERE id=?6",
                params![title.trim(), amount, due_date, status, notes, id],
            )?;
            Self::write_audit(&conn, actor, "milestone.updated", "milestone", Some(id), &format!("بروزرسانی فاز «{}»", title.trim()), None)?;
        }
        self.list_milestones(None)?
            .into_iter()
            .find(|m| m.id == id)
            .ok_or_else(|| CoreError::NotFound(id.into()))
    }

    pub fn pay_milestone(&self, id: &str, input: PayMilestoneInput, actor: &ActorContext) -> CoreResult<Value> {
        let ms = self
            .list_milestones(None)?
            .into_iter()
            .find(|m| m.id == id)
            .ok_or_else(|| CoreError::NotFound("مایلستون یافت نشد".into()))?;
        if ms.status == "paid" {
            return Err(CoreError::Conflict("وجه این مایلستون قبلاً دریافت شده است".into()));
        }
        let proj = self
            .list_projects(None)?
            .into_iter()
            .find(|p| p.id == ms.project_id)
            .ok_or_else(|| CoreError::NotFound("پروژه یافت نشد".into()))?;

        let tx_amount = self.convert_to_account_currency(ms.amount, &ms.currency, &input.account_id)?;
        let tx = self.create_transaction(
            CreateTransactionInput {
                kind: "income".into(),
                amount: tx_amount,
                account_id: input.account_id,
                category_id: Some("cat_inc_freelance".into()),
                project_id: Some(proj.id.clone()),
                client_id: Some(proj.client_id.clone()),
                invoice_id: ms.invoice_id.clone(),
                debt_id: None,
                cost_center_id: None,
                title: format!("دریافت {} — {}", ms.title, proj.title),
                notes: input.notes,
                tags: vec!["مایلستون".into(), "فریلنسری".into()],
                occurred_at: input.occurred_at,
                idempotency_key: None,
            },
            actor,
        )?;
        {
            let conn = self.lock_conn()?;
            conn.execute(
                "UPDATE project_milestones SET status = 'paid', tx_id = ?1 WHERE id = ?2",
                params![tx.id, id],
            )?;
            // Auto-update project progress based on completed/paid milestones!
            let (total_ms, paid_ms): (i64, i64) = conn.query_row(
                "SELECT COUNT(*), SUM(CASE WHEN status = 'paid' THEN 1 ELSE 0 END) FROM project_milestones WHERE project_id = ?1",
                params![proj.id],
                |r| Ok((r.get(0)?, r.get::<_, Option<i64>>(1)?.unwrap_or(0))),
            )?;
            if total_ms > 0 {
                let pct = ((paid_ms as f64 / total_ms as f64) * 100.0).round() as i32;
                conn.execute("UPDATE projects SET progress = ?1 WHERE id = ?2", params![pct.clamp(0, 100), proj.id])?;
            }
            Self::write_audit(&conn, actor, "milestone.paid", "milestone", Some(id), &format!("تسویه فاز «{}»", ms.title), None)?;
        }
        let updated = self
            .list_milestones(Some(&proj.id))?
            .into_iter()
            .find(|m| m.id == id)
            .ok_or_else(|| CoreError::NotFound(id.into()))?;
        self.emit("milestone.paid", format!("فاز «{}» تسویه شد", updated.title), &actor.actor_name, json!({ "milestone": updated, "transaction": tx }));
        Ok(json!({ "milestone": updated, "transaction": tx }))
    }

    pub fn delete_milestone(&self, id: &str, actor: &ActorContext) -> CoreResult<()> {
        let conn = self.lock_conn()?;
        conn.execute("DELETE FROM project_milestones WHERE id = ?1", params![id])?;
        Self::write_audit(&conn, actor, "milestone.deleted", "milestone", Some(id), "حذف مایلستون", None)?;
        Ok(())
    }

    pub fn convert_milestone_to_invoice(&self, milestone_id: &str, actor: &ActorContext) -> CoreResult<Invoice> {
        let ms = self
            .list_milestones(None)?
            .into_iter()
            .find(|m| m.id == milestone_id)
            .ok_or_else(|| CoreError::NotFound("مایلستون یافت نشد".into()))?;
        let proj = self
            .list_projects(None)?
            .into_iter()
            .find(|p| p.id == ms.project_id)
            .ok_or_else(|| CoreError::NotFound("پروژه یافت نشد".into()))?;
        let inv = self.create_invoice(
            CreateInvoiceInput {
                client_id: proj.client_id,
                project_id: Some(proj.id),
                title: format!("{} — {}", ms.title, proj.title),
                currency: ms.currency,
                items: vec![InvoiceItem {
                    description: ms.title.clone(),
                    quantity: 1.0,
                    unit_price: ms.amount,
                    total: ms.amount,
                }],
                discount: 0.0,
                tax_percent: 0.0,
                status: "sent".into(),
                issue_date: None,
                due_date: ms.due_date,
                notes: ms.notes,
                payment_info: None,
            },
            actor,
        )?;
        {
            let conn = self.lock_conn()?;
            conn.execute(
                "UPDATE project_milestones SET invoice_id = ?1 WHERE id = ?2",
                params![inv.id, milestone_id],
            )?;
        }
        Ok(inv)
    }

    // =========================================================================
    // COMPLETE SAFE DELETE CRUD (BUDGETS, GOALS, DEBTS, RECURRING, CATEGORIES, PROJECTS, INVOICES)
    // =========================================================================

    pub fn delete_budget(&self, id: &str, actor: &ActorContext) -> CoreResult<()> {
        let conn = self.lock_conn()?;
        conn.execute("DELETE FROM budgets WHERE id = ?1", params![id])?;
        Self::write_audit(&conn, actor, "budget.deleted", "budget", Some(id), "حذف بودجه ماهانه", None)?;
        Ok(())
    }

    pub fn delete_goal(&self, id: &str, actor: &ActorContext) -> CoreResult<()> {
        let conn = self.lock_conn()?;
        conn.execute("DELETE FROM savings_goals WHERE id = ?1", params![id])?;
        Self::write_audit(&conn, actor, "goal.deleted", "goal", Some(id), "حذف هدف پس‌انداز", None)?;
        Ok(())
    }

    pub fn delete_debt(&self, id: &str, actor: &ActorContext) -> CoreResult<()> {
        let conn = self.lock_conn()?;
        conn.execute("UPDATE transactions SET debt_id = NULL WHERE debt_id = ?1", params![id])?;
        conn.execute("DELETE FROM debts WHERE id = ?1", params![id])?;
        Self::write_audit(&conn, actor, "debt.deleted", "debt", Some(id), "حذف بدهی/طلب", None)?;
        Ok(())
    }

    pub fn delete_recurring(&self, id: &str, actor: &ActorContext) -> CoreResult<()> {
        let conn = self.lock_conn()?;
        conn.execute("DELETE FROM recurring_bills WHERE id = ?1", params![id])?;
        Self::write_audit(&conn, actor, "recurring.deleted", "recurring", Some(id), "حذف هزینه دوره‌ای/قسط", None)?;
        Ok(())
    }

    pub fn delete_category(&self, id: &str, actor: &ActorContext) -> CoreResult<()> {
        let conn = self.lock_conn()?;
        let is_sys: Option<i32> = conn
            .query_row("SELECT is_system FROM categories WHERE id = ?1", params![id], |r| r.get(0))
            .optional()?;
        match is_sys {
            None => return Err(CoreError::NotFound("دسته‌بندی یافت نشد".into())),
            Some(1) => return Err(CoreError::Validation("دسته‌بندی‌های پیش‌فرض سیستم قابل حذف نیستند".into())),
            _ => {}
        }
        conn.execute("UPDATE transactions SET category_id = NULL WHERE category_id = ?1", params![id])?;
        conn.execute("DELETE FROM categories WHERE id = ?1", params![id])?;
        Self::write_audit(&conn, actor, "category.deleted", "category", Some(id), "حذف دسته‌بندی دلخواه", None)?;
        Ok(())
    }

    pub fn delete_project(&self, id: &str, actor: &ActorContext) -> CoreResult<()> {
        let conn = self.lock_conn()?;
        conn.execute("UPDATE transactions SET project_id = NULL WHERE project_id = ?1", params![id])?;
        conn.execute("UPDATE invoices SET project_id = NULL WHERE project_id = ?1", params![id])?;
        conn.execute("DELETE FROM project_milestones WHERE project_id = ?1", params![id])?;
        conn.execute("DELETE FROM projects WHERE id = ?1", params![id])?;
        Self::write_audit(&conn, actor, "project.deleted", "project", Some(id), "حذف پروژه فریلنسری", None)?;
        Ok(())
    }

    pub fn delete_invoice(&self, id: &str, actor: &ActorContext) -> CoreResult<()> {
        let conn = self.lock_conn()?;
        let paid: Option<f64> = conn
            .query_row("SELECT paid_amount FROM invoices WHERE id = ?1", params![id], |r| r.get(0))
            .optional()?;
        match paid {
            None => return Err(CoreError::NotFound("صورتحساب یافت نشد".into())),
            Some(p) if p > 0.0 => {
                return Err(CoreError::Validation("صورتحساب‌هایی که پرداخت ثبت‌شده دارند قابل حذف نیستند".into()));
            }
            _ => {}
        }
        conn.execute("UPDATE project_milestones SET invoice_id = NULL WHERE invoice_id = ?1", params![id])?;
        conn.execute("DELETE FROM invoices WHERE id = ?1", params![id])?;
        Self::write_audit(&conn, actor, "invoice.deleted", "invoice", Some(id), "حذف صورتحساب پرداخت‌نشده", None)?;
        Ok(())
    }

    pub fn get_project_profitability(&self) -> CoreResult<Vec<ProjectProfitability>> {
        let projects = self.list_projects(None)?;
        let conn = self.lock_conn()?;
        let rates = Self::rates_map(&conn)?;

        let mut exp_by_proj: HashMap<String, f64> = HashMap::new();
        let mut stmt = conn.prepare(
            "SELECT project_id, amount, currency FROM transactions WHERE kind = 'expense' AND project_id IS NOT NULL",
        )?;
        let rows = stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, f64>(1)?, r.get::<_, String>(2)?)))?;
        for r in rows {
            let (pid, amt, cur) = r?;
            *exp_by_proj.entry(pid).or_insert(0.0) += Self::to_irt(amt, &cur, &rates);
        }

        let mut out: Vec<ProjectProfitability> = projects
            .into_iter()
            .map(|p| {
                let received_irt = Self::to_irt(p.received_amount, &p.currency, &rates);
                let direct_expenses_irt = exp_by_proj.get(&p.id).copied().unwrap_or(0.0);
                let net_profit_irt = received_irt - direct_expenses_irt;
                let profit_margin_percent = if received_irt > 0.0 {
                    ((net_profit_irt / received_irt) * 1000.0).round() / 10.0
                } else {
                    0.0
                };
                let effective_hourly_irt = if p.logged_hours > 0.0 {
                    (net_profit_irt / p.logged_hours).round()
                } else {
                    0.0
                };
                ProjectProfitability {
                    project_id: p.id,
                    project_title: p.title,
                    client_name: p.client_name,
                    status: p.status,
                    contract_irt: round_money(p.contract_amount_irt, "IRT"),
                    received_irt: round_money(received_irt, "IRT"),
                    direct_expenses_irt: round_money(direct_expenses_irt, "IRT"),
                    net_profit_irt: round_money(net_profit_irt, "IRT"),
                    profit_margin_percent,
                    logged_hours: p.logged_hours,
                    effective_hourly_irt,
                }
            })
            .collect();
        out.sort_by(|a, b| b.net_profit_irt.partial_cmp(&a.net_profit_irt).unwrap_or(std::cmp::Ordering::Equal));
        Ok(out)
    }

    // =========================================================================
    // ANALYTICS & OVERVIEW
    // =========================================================================

    pub fn get_overview(&self) -> CoreResult<FinancialOverview> {
        let accounts = self.list_accounts(false)?;
        let conn = self.lock_conn()?;
        let rates = Self::rates_map(&conn)?;
        let usd_rate = rates.get("USD").copied().unwrap_or(82_500.0);

        let mut total_net_worth_irt = 0.0;
        let mut liquid_irt = 0.0;
        let mut fx_crypto_irt = 0.0;
        for a in &accounts {
            total_net_worth_irt += a.balance_irt;
            if a.currency == "IRT" || a.currency == "IRR" {
                liquid_irt += a.balance_irt;
            } else {
                fx_crypto_irt += a.balance_irt;
            }
        }

        let today_j = today_jalali();
        let cur_jm = today_j.year_month();
        let (start_cur, end_cur) = jalali_month_bounds(today_j.year, today_j.month);

        // Current month income/expense + breakdown
        let mut stmt = conn.prepare(
            "SELECT t.kind, t.amount, t.currency, t.category_id, COALESCE(c.name, 'سایر'), COALESCE(c.icon, 'tag'), COALESCE(c.color, '#64748B')
             FROM transactions t LEFT JOIN categories c ON c.id = t.category_id
             WHERE t.occurred_at >= ?1 AND t.occurred_at <= ?2 AND t.kind IN ('income', 'expense')",
        )?;
        let mut monthly_income_irt = 0.0;
        let mut monthly_expense_irt = 0.0;
        let mut cat_map: HashMap<String, (String, String, String, f64, i64)> = HashMap::new();

        let rows = stmt.query_map(params![start_cur, end_cur], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, f64>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, Option<String>>(3)?,
                r.get::<_, String>(4)?,
                r.get::<_, String>(5)?,
                r.get::<_, String>(6)?,
            ))
        })?;

        for row in rows {
            let (kind, amt, cur, cid, cname, cicon, ccolor) = row?;
            let irt = Self::to_irt(amt, &cur, &rates);
            if kind == "income" {
                monthly_income_irt += irt;
            } else {
                monthly_expense_irt += irt;
                let key = cid.unwrap_or_else(|| "other".into());
                let entry = cat_map.entry(key).or_insert((cname, cicon, ccolor, 0.0, 0));
                entry.3 += irt;
                entry.4 += 1;
            }
        }

        let mut expense_breakdown: Vec<CategoryBreakdownItem> = cat_map
            .into_iter()
            .map(|(cid, (name, icon, color, total, cnt))| CategoryBreakdownItem {
                category_id: cid,
                category_name: name,
                category_icon: icon,
                category_color: color,
                total_irt: round_money(total, "IRT"),
                percent: if monthly_expense_irt > 0.0 {
                    ((total / monthly_expense_irt) * 1000.0).round() / 10.0
                } else {
                    0.0
                },
                tx_count: cnt,
            })
            .collect();
        expense_breakdown.sort_by(|a, b| b.total_irt.partial_cmp(&a.total_irt).unwrap_or(std::cmp::Ordering::Equal));

        // 6-month Jalali cashflow trend — single batched SQL range scan!
        let months = prev_jalali_months(6);
        let bounds: Vec<(String, String, String, String)> = months
            .iter()
            .map(|(jy, jm)| {
                let (s, e) = jalali_month_bounds(*jy, *jm);
                (format!("{:04}/{:02}", jy, jm), jalali_month_name(*jm).to_string(), s, e)
            })
            .collect();
        let mut inc_buckets = vec![0.0_f64; bounds.len()];
        let mut exp_buckets = vec![0.0_f64; bounds.len()];

        if let (Some(first), Some(last)) = (bounds.first(), bounds.last()) {
            let mut m_stmt = conn.prepare(
                "SELECT occurred_at, kind, amount, currency
                 FROM transactions
                 WHERE occurred_at >= ?1 AND occurred_at <= ?2 AND kind IN ('income', 'expense')",
            )?;
            let m_rows = m_stmt.query_map(params![first.2, last.3], |r| {
                Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, f64>(2)?, r.get::<_, String>(3)?))
            })?;
            for mr in m_rows {
                let (dt, k, a, c) = mr?;
                let irt = Self::to_irt(a, &c, &rates);
                for (idx, (_, _, s, e)) in bounds.iter().enumerate() {
                    if dt >= *s && dt <= *e {
                        if k == "income" {
                            inc_buckets[idx] += irt;
                        } else {
                            exp_buckets[idx] += irt;
                        }
                        break;
                    }
                }
            }
        }

        let mut monthly_trend = Vec::with_capacity(bounds.len());
        let mut expense_sum_3m = 0.0;
        let mut expense_months = 0.0;
        for (idx, (jm_str, m_name, _, _)) in bounds.into_iter().enumerate() {
            let inc = inc_buckets[idx];
            let exp = exp_buckets[idx];
            if idx >= months.len().saturating_sub(3) && exp > 0.0 {
                expense_sum_3m += exp;
                expense_months += 1.0;
            }
            monthly_trend.push(MonthlyPoint {
                jalali_month: jm_str,
                month_name: m_name,
                income_irt: round_money(inc, "IRT"),
                expense_irt: round_money(exp, "IRT"),
                net_irt: round_money(inc - exp, "IRT"),
            });
        }

        let active_projects_count: i64 = conn.query_row(
            "SELECT COUNT(*) FROM projects WHERE status IN ('active', 'review')",
            [],
            |r| r.get(0),
        )?;

        let mut inv_stmt = conn.prepare("SELECT total, paid_amount, currency, status, due_date FROM invoices WHERE status != 'paid'")?;
        let today_str = today_iso();
        let mut freelance_outstanding_irt = 0.0;
        let mut overdue_invoices_count = 0;
        for row in inv_stmt.query_map([], |r| Ok((r.get::<_, f64>(0)?, r.get::<_, f64>(1)?, r.get::<_, String>(2)?, r.get::<_, String>(3)?, r.get::<_, String>(4)?)))? {
            let (tot, paid, cur, st, due) = row?;
            freelance_outstanding_irt += Self::to_irt((tot - paid).max(0.0), &cur, &rates);
            if st == "overdue" || (st != "draft" && due < today_str) {
                overdue_invoices_count += 1;
            }
        }

        let mut debt_stmt = conn.prepare("SELECT kind, total_amount - paid_amount, currency FROM debts WHERE status != 'settled'")?;
        let mut total_receivables_irt = 0.0;
        let mut total_payables_irt = 0.0;
        for row in debt_stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, f64>(1)?, r.get::<_, String>(2)?)))? {
            let (k, rem, cur) = row?;
            let irt = Self::to_irt(rem.max(0.0), &cur, &rates);
            if k == "receivable" {
                total_receivables_irt += irt;
            } else {
                total_payables_irt += irt;
            }
        }

        let pending_proposals_count: i64 = conn.query_row(
            "SELECT COUNT(*) FROM agent_proposals WHERE status = 'pending'",
            [],
            |r| r.get(0),
        )?;

        let monthly_net_irt = monthly_income_irt - monthly_expense_irt;
        let savings_rate_percent = if monthly_income_irt > 0.0 {
            (((monthly_net_irt / monthly_income_irt) * 1000.0).round() / 10.0).clamp(-100.0, 100.0)
        } else {
            0.0
        };
        let avg_burn = if expense_months > 0.0 {
            expense_sum_3m / expense_months
        } else {
            monthly_expense_irt
        };
        let runway_months = if avg_burn > 0.0 {
            ((total_net_worth_irt / avg_burn) * 10.0).round() / 10.0
        } else {
            0.0
        };

        Ok(FinancialOverview {
            current_jalali_date: today_j.format_slash(),
            current_jalali_month: cur_jm,
            current_month_name: today_j.month_name().to_string(),
            total_net_worth_irt: round_money(total_net_worth_irt, "IRT"),
            total_net_worth_usd: round_money(total_net_worth_irt / usd_rate.max(1.0), "USD"),
            usd_rate_irt: usd_rate,
            liquid_irt: round_money(liquid_irt, "IRT"),
            fx_crypto_irt: round_money(fx_crypto_irt, "IRT"),
            monthly_income_irt: round_money(monthly_income_irt, "IRT"),
            monthly_expense_irt: round_money(monthly_expense_irt, "IRT"),
            monthly_net_irt: round_money(monthly_net_irt, "IRT"),
            savings_rate_percent,
            active_projects_count,
            freelance_outstanding_irt: round_money(freelance_outstanding_irt, "IRT"),
            overdue_invoices_count,
            total_receivables_irt: round_money(total_receivables_irt, "IRT"),
            total_payables_irt: round_money(total_payables_irt, "IRT"),
            pending_proposals_count,
            runway_months,
            monthly_trend,
            expense_breakdown,
        })
    }

    pub fn parse_persian(&self, text: &str) -> CoreResult<ParsedPersianTx> {
        let accounts = self.list_accounts(false)?;
        let categories = self.list_categories(None)?;
        let mut parsed = parse_persian_transaction(text, &accounts, &categories);

        // Apply adaptive 4-tier classifier (AutoRule -> Fuzzy Merchant -> Naive Bayes History -> Keyword)
        if parsed.kind != "transfer" {
            let probe = format!("{} {}", text, parsed.title);
            if let Ok(cls) = self.classify_transaction_smart(&probe, &parsed.kind, parsed.amount) {
                if let Some(cid) = cls.best_category_id {
                    parsed.matched_category_id = Some(cid);
                    parsed.matched_category_name = cls.best_category_name;
                    parsed.confidence = parsed.confidence.max(cls.confidence);
                }
            }
        }

        if let Ok(rules) = self.list_auto_rules() {
            let probe = format!("{} {}", text, parsed.title);
            if let Some(rule) = Self::match_auto_rule(&probe, &rules) {
                if let Some(ref tk) = rule.target_kind {
                    parsed.kind = tk.clone();
                }
                if let Some(ref cid) = rule.category_id {
                    parsed.matched_category_id = Some(cid.clone());
                    parsed.matched_category_name = rule.category_name.clone();
                }
                if let Some(ref aid) = rule.account_id {
                    parsed.matched_account_id = Some(aid.clone());
                    parsed.account_hint = rule.account_name.clone();
                }
                if let Some(ref ct) = rule.clean_title {
                    parsed.title = ct.clone();
                }
                parsed.confidence = parsed.confidence.max(0.98);
            }
        }
        Ok(parsed)
    }

    pub fn parse_bank_sms_bulk(&self, raw_text: &str) -> CoreResult<Vec<crate::sms_parser::ParsedSmsItem>> {
        let accounts = self.list_accounts(false)?;
        let categories = self.list_categories(None)?;
        let mut items = crate::sms_parser::parse_iranian_bank_sms_bulk(raw_text, &accounts, &categories);
        let rules = self.list_auto_rules().unwrap_or_default();

        for item in &mut items {
            if item.kind == "transfer" {
                continue;
            }
            let probe = format!("{} {}", item.raw_block, item.title);
            if let Some(rule) = Self::match_auto_rule(&probe, &rules) {
                if let Some(ref tk) = rule.target_kind {
                    item.kind = tk.clone();
                }
                if let Some(ref cid) = rule.category_id {
                    item.matched_category_id = Some(cid.clone());
                    item.matched_category_name = rule.category_name.clone();
                }
                if let Some(ref aid) = rule.account_id {
                    item.matched_account_id = Some(aid.clone());
                    item.matched_account_name = rule.account_name.clone();
                }
                if let Some(ref ct) = rule.clean_title {
                    item.title = ct.clone();
                }
                item.confidence = 0.99;
                let _ = self.increment_auto_rule_hit(&rule.id);
                continue;
            }

            // Use Fuzzy Merchant + Naive Bayes historical classifier when regex parser isn't >= 0.88 confident
            if item.confidence < 0.88 {
                if let Ok(cls) = self.classify_transaction_smart(&probe, &item.kind, Some(item.amount_irt)) {
                    if cls.confidence >= 0.65 {
                        if let Some(cid) = cls.best_category_id {
                            item.matched_category_id = Some(cid);
                            item.matched_category_name = cls.best_category_name;
                            item.confidence = item.confidence.max(cls.confidence);
                        }
                    }
                }
            }
        }
        Ok(items)
    }

    pub fn import_transactions_batch(
        &self,
        items: Vec<CreateTransactionInput>,
        actor: &ActorContext,
        reason: Option<String>,
    ) -> CoreResult<Value> {
        let mut executed = 0usize;
        let mut proposed = 0usize;
        let mut failed = 0usize;
        let mut results = Vec::with_capacity(items.len());

        for item in items {
            let payload = serde_json::to_value(&item)?;
            match self.execute_or_propose(actor, "record_transaction", payload, reason.clone()) {
                Ok(ActionOutcome::Executed { result, summary_fa }) => {
                    executed += 1;
                    results.push(json!({ "status": "executed", "summary_fa": summary_fa, "result": result }));
                }
                Ok(ActionOutcome::Proposed { proposal, message_fa }) => {
                    proposed += 1;
                    results.push(json!({ "status": "proposed", "message_fa": message_fa, "proposal_id": proposal.id }));
                }
                Err(e) => {
                    failed += 1;
                    results.push(json!({ "status": "error", "error": e.to_string(), "title": item.title }));
                }
            }
        }

        Ok(json!({
            "total": executed + proposed + failed,
            "executed": executed,
            "proposed": proposed,
            "failed": failed,
            "items": results
        }))
    }

    pub fn get_insights(&self) -> CoreResult<crate::insights::FinancialInsights> {
        crate::insights::compute_insights(self)
    }

    pub fn simulate_forecast(&self, req: crate::insights::ForecastRequest) -> CoreResult<crate::insights::CashflowForecast> {
        crate::insights::simulate_forecast(self, req)
    }

    pub fn get_freelance_analytics(&self) -> CoreResult<FreelanceAnalytics> {
        let projects = self.list_projects(None)?;
        let mut clients = self.list_clients()?;
        let rates = {
            let conn = self.lock_conn()?;
            Self::rates_map(&conn)?
        };

        let active_projects = projects.iter().filter(|p| p.status == "active" || p.status == "review").count();
        let completed_projects = projects.iter().filter(|p| p.status == "completed").count();
        let total_contract_value_irt: f64 = projects.iter().map(|p| p.contract_amount_irt).sum();
        let total_collected_irt: f64 = projects.iter().map(|p| Self::to_irt(p.received_amount, &p.currency, &rates)).sum();
        let total_outstanding_irt: f64 = projects.iter().map(|p| Self::to_irt(p.remaining_amount, &p.currency, &rates)).sum();
        let total_logged_hours: f64 = projects.iter().map(|p| p.logged_hours).sum();
        let collection_rate_percent = if total_contract_value_irt > 0.0 {
            ((total_collected_irt / total_contract_value_irt) * 1000.0).round() / 10.0
        } else {
            0.0
        };
        let effective_hourly_rate_irt = if total_logged_hours > 0.0 {
            (total_collected_irt / total_logged_hours).round()
        } else {
            0.0
        };
        clients.sort_by(|a, b| b.total_paid_irt.partial_cmp(&a.total_paid_irt).unwrap_or(std::cmp::Ordering::Equal));

        Ok(FreelanceAnalytics {
            total_projects: projects.len(),
            active_projects,
            completed_projects,
            total_contract_value_irt: round_money(total_contract_value_irt, "IRT"),
            total_collected_irt: round_money(total_collected_irt, "IRT"),
            total_outstanding_irt: round_money(total_outstanding_irt, "IRT"),
            collection_rate_percent,
            total_logged_hours: (total_logged_hours * 10.0).round() / 10.0,
            effective_hourly_rate_irt,
            top_clients: clients.into_iter().take(5).collect(),
        })
    }

    // =========================================================================
    // PERSISTENT AI COPILOT CONVERSATION THREADS
    // =========================================================================

    pub fn list_ai_threads(&self) -> CoreResult<Vec<AiThread>> {
        let conn = self.lock_conn()?;
        let mut stmt = conn.prepare(
            "SELECT t.id, t.title, t.provider_id, COUNT(m.id), t.created_at, t.updated_at
             FROM ai_threads t LEFT JOIN ai_messages m ON m.thread_id = t.id
             GROUP BY t.id
             ORDER BY t.updated_at DESC LIMIT 50",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok(AiThread {
                id: r.get(0)?,
                title: r.get(1)?,
                provider_id: r.get(2)?,
                message_count: r.get(3)?,
                created_at: r.get(4)?,
                updated_at: r.get(5)?,
            })
        })?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    }

    pub fn create_ai_thread(&self, title: &str, provider_id: Option<String>) -> CoreResult<AiThread> {
        let id = format!("thr_{}", &Uuid::new_v4().simple().to_string()[..10]);
        let now = Utc::now().to_rfc3339();
        let clean_title = if title.trim().is_empty() {
            "گفتگوی مالی جدید".to_string()
        } else {
            title.trim().chars().take(60).collect()
        };
        let conn = self.lock_conn()?;
        conn.execute(
            "INSERT INTO ai_threads (id, title, provider_id, created_at, updated_at) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![id, clean_title, provider_id, now, now],
        )?;
        Ok(AiThread {
            id,
            title: clean_title,
            provider_id,
            message_count: 0,
            created_at: now.clone(),
            updated_at: now,
        })
    }

    pub fn get_ai_thread_messages(&self, thread_id: &str) -> CoreResult<Vec<StoredAiMessage>> {
        let conn = self.lock_conn()?;
        let mut stmt = conn.prepare(
            "SELECT id, thread_id, role, content, model, provider_name, used_fallback, tool_traces_json, created_at
             FROM ai_messages WHERE thread_id = ?1 ORDER BY created_at ASC",
        )?;
        let rows = stmt.query_map(params![thread_id], |r| {
            let traces_str: Option<String> = r.get(7)?;
            Ok(StoredAiMessage {
                id: r.get(0)?,
                thread_id: r.get(1)?,
                role: r.get(2)?,
                content: r.get(3)?,
                model: r.get(4)?,
                provider_name: r.get(5)?,
                used_fallback: r.get::<_, i32>(6)? != 0,
                tool_traces: traces_str.and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default(),
                created_at: r.get(8)?,
            })
        })?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    }

    pub fn append_ai_message(
        &self,
        thread_id: &str,
        role: &str,
        content: &str,
        model: Option<&str>,
        provider_name: Option<&str>,
        used_fallback: bool,
        tool_traces: &[Value],
    ) -> CoreResult<StoredAiMessage> {
        let id = format!("msg_{}", &Uuid::new_v4().simple().to_string()[..12]);
        let now = Utc::now().to_rfc3339();
        let traces_json = serde_json::to_string(tool_traces)?;
        let conn = self.lock_conn()?;
        conn.execute(
            "INSERT INTO ai_messages (id, thread_id, role, content, model, provider_name, used_fallback, tool_traces_json, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            params![id, thread_id, role, content, model, provider_name, used_fallback as i32, traces_json, now],
        )?;
        conn.execute("UPDATE ai_threads SET updated_at = ?1 WHERE id = ?2", params![now, thread_id])?;
        Ok(StoredAiMessage {
            id,
            thread_id: thread_id.to_string(),
            role: role.to_string(),
            content: content.to_string(),
            model: model.map(String::from),
            provider_name: provider_name.map(String::from),
            used_fallback,
            tool_traces: tool_traces.to_vec(),
            created_at: now,
        })
    }

    pub fn delete_ai_thread(&self, thread_id: &str) -> CoreResult<()> {
        let conn = self.lock_conn()?;
        conn.execute("DELETE FROM ai_threads WHERE id = ?1", params![thread_id])?;
        Ok(())
    }

    // =========================================================================
    // SMART IMPORT & TRIAGE STUDIO (STAGING BATCHES, DEDUP, BULK EDIT, COMMIT)
    // =========================================================================

    pub fn list_import_batches(&self) -> CoreResult<Vec<ImportBatch>> {
        let conn = self.lock_conn()?;
        let mut stmt = conn.prepare(
            "SELECT b.id, b.name, b.source_type, b.status, b.created_at, b.updated_at,
                    COUNT(i.id),
                    SUM(CASE WHEN i.status = 'staged' THEN 1 ELSE 0 END),
                    SUM(CASE WHEN i.status = 'committed' THEN 1 ELSE 0 END),
                    SUM(CASE WHEN i.is_duplicate = 1 AND i.status = 'staged' THEN 1 ELSE 0 END),
                    COALESCE(SUM(CASE WHEN i.status = 'staged' AND i.is_selected = 1 AND i.kind = 'income' THEN i.amount ELSE 0 END), 0),
                    COALESCE(SUM(CASE WHEN i.status = 'staged' AND i.is_selected = 1 AND i.kind = 'expense' THEN i.amount ELSE 0 END), 0)
             FROM import_batches b
             LEFT JOIN import_items i ON i.batch_id = b.id
             GROUP BY b.id
             ORDER BY b.updated_at DESC LIMIT 40",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok(ImportBatch {
                id: r.get(0)?,
                name: r.get(1)?,
                source_type: r.get(2)?,
                status: r.get(3)?,
                created_at: r.get(4)?,
                updated_at: r.get(5)?,
                total_items: r.get(6)?,
                staged_items: r.get::<_, Option<i64>>(7)?.unwrap_or(0),
                committed_items: r.get::<_, Option<i64>>(8)?.unwrap_or(0),
                duplicate_items: r.get::<_, Option<i64>>(9)?.unwrap_or(0),
                selected_income_irt: r.get(10)?,
                selected_expense_irt: r.get(11)?,
            })
        })?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    }

    pub fn create_import_batch(&self, name: &str, source_type: &str) -> CoreResult<ImportBatch> {
        let id = format!("imp_{}", &Uuid::new_v4().simple().to_string()[..10]);
        let now = Utc::now().to_rfc3339();
        let clean_name = if name.trim().is_empty() {
            format!("بسته ورود اسناد — {}", today_jalali().format_slash())
        } else {
            name.trim().to_string()
        };
        let conn = self.lock_conn()?;
        conn.execute(
            "INSERT INTO import_batches (id, name, source_type, status, created_at, updated_at) VALUES (?1, ?2, ?3, 'staging', ?4, ?5)",
            params![id, clean_name, source_type, now, now],
        )?;
        Ok(ImportBatch {
            id,
            name: clean_name,
            source_type: source_type.to_string(),
            status: "staging".into(),
            total_items: 0,
            staged_items: 0,
            committed_items: 0,
            duplicate_items: 0,
            selected_income_irt: 0.0,
            selected_expense_irt: 0.0,
            created_at: now.clone(),
            updated_at: now,
        })
    }

    pub fn delete_import_batch(&self, batch_id: &str) -> CoreResult<()> {
        let conn = self.lock_conn()?;
        conn.execute("DELETE FROM import_batches WHERE id = ?1", params![batch_id])?;
        Ok(())
    }

    pub fn add_import_items(&self, batch_id: &str, items: Vec<NewImportItemInput>) -> CoreResult<Vec<ImportItem>> {
        let accounts = self.list_accounts(false)?;
        let default_acc = accounts
            .iter()
            .find(|a| a.is_default)
            .or_else(|| accounts.first())
            .map(|a| a.id.clone());

        let now = Utc::now().to_rfc3339();
        let mut created_ids = Vec::with_capacity(items.len());

        {
            let mut conn = self.lock_conn()?;
            // Load existing recent transactions + staged items in this batch for instant duplicate detection!
            let mut existing_sigs: Vec<(String, f64, String, String)> = Vec::new();
            {
                let mut t_stmt = conn.prepare("SELECT kind, amount, occurred_at, title FROM transactions ORDER BY occurred_at DESC LIMIT 800")?;
                let rows = t_stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?;
                for r in rows {
                    existing_sigs.push(r?);
                }
            }
            let mut batch_sigs: Vec<(String, f64, String, String)> = Vec::new();
            {
                let mut b_stmt = conn.prepare("SELECT kind, amount, occurred_at, title FROM import_items WHERE batch_id = ?1")?;
                let rows = b_stmt.query_map(params![batch_id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?;
                for r in rows {
                    batch_sigs.push(r?);
                }
            }

            let tx = conn.transaction()?;
            for item in items {
                let currency = normalize_currency(&item.currency);
                let amt = round_money(item.amount.max(0.0), &currency);
                let occurred_at = Self::resolve_date(item.occurred_at.as_deref());
                let kind = match item.kind.as_str() {
                    "income" | "expense" | "transfer" => item.kind.clone(),
                    _ => "expense".to_string(),
                };
                let acc_id = item
                    .account_id
                    .filter(|id| accounts.iter().any(|a| a.id == *id))
                    .or_else(|| default_acc.clone());

                // Duplicate detection: check existing ledger AND current batch (same kind, amount, date within ±1 day)
                let mut is_dup = false;
                let mut dup_reason: Option<String> = None;

                if amt > 0.0 {
                    if let Some((_, _, _, matched_title)) = existing_sigs.iter().find(|(ek, ea, ed, _)| {
                        ek == &kind && (*ea - amt).abs() < 1.0 && Self::dates_within_days_helper(ed, &occurred_at, 1)
                    }) {
                        is_dup = true;
                        dup_reason = Some(format!("مشابه تراکنش ثبت‌شده «{}» در دفتر", matched_title));
                    } else if let Some((_, _, _, matched_title)) = batch_sigs.iter().find(|(bk, ba, bd, _)| {
                        bk == &kind && (*ba - amt).abs() < 1.0 && Self::dates_within_days_helper(bd, &occurred_at, 1)
                    }) {
                        is_dup = true;
                        dup_reason = Some(format!("تکراری با ردیف «{}» در همین بسته", matched_title));
                    }
                }

                let id = format!("ipi_{}", &Uuid::new_v4().simple().to_string()[..12]);
                let title = if item.title.trim().is_empty() {
                    "تراکنش استخراج‌شده".to_string()
                } else {
                    item.title.trim().to_string()
                };

                tx.execute(
                    "INSERT INTO import_items (id, batch_id, kind, amount, currency, original_unit, account_id, to_account_id, category_id, project_id, title, notes, occurred_at, source_file, source_preview, raw_excerpt, confidence, is_duplicate, duplicate_reason, is_selected, status, created_at)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20, 'staged', ?21)",
                    params![
                        id,
                        batch_id,
                        kind,
                        amt,
                        currency,
                        item.original_unit,
                        acc_id,
                        item.to_account_id,
                        item.category_id,
                        item.project_id,
                        title,
                        item.notes,
                        occurred_at,
                        item.source_file,
                        item.source_preview,
                        item.raw_excerpt,
                        item.confidence,
                        is_dup as i32,
                        dup_reason,
                        (!is_dup) as i32,
                        now
                    ],
                )?;

                batch_sigs.push((kind, amt, occurred_at, title));
                created_ids.push(id);
            }

            tx.execute("UPDATE import_batches SET updated_at = ?1 WHERE id = ?2", params![now, batch_id])?;
            tx.commit()?;
        }

        let all = self.list_import_items(batch_id)?;
        Ok(all.into_iter().filter(|i| created_ids.contains(&i.id)).collect())
    }

    pub fn list_import_items(&self, batch_id: &str) -> CoreResult<Vec<ImportItem>> {
        let conn = self.lock_conn()?;
        let mut stmt = conn.prepare(
            "SELECT id, batch_id, kind, amount, currency, original_unit, account_id, to_account_id, category_id, project_id, title, notes, occurred_at, source_file, source_preview, raw_excerpt, confidence, is_duplicate, duplicate_reason, is_selected, status, committed_tx_id, created_at
             FROM import_items WHERE batch_id = ?1 ORDER BY CASE status WHEN 'staged' THEN 1 ELSE 2 END, occurred_at DESC, created_at ASC",
        )?;
        let rows = stmt.query_map(params![batch_id], |r| {
            let occ: String = r.get(12)?;
            Ok(ImportItem {
                id: r.get(0)?,
                batch_id: r.get(1)?,
                kind: r.get(2)?,
                amount: r.get(3)?,
                currency: r.get(4)?,
                original_unit: r.get(5)?,
                account_id: r.get(6)?,
                to_account_id: r.get(7)?,
                category_id: r.get(8)?,
                project_id: r.get(9)?,
                title: r.get(10)?,
                notes: r.get(11)?,
                jalali_date: iso_to_jalali_str(&occ),
                occurred_at: occ,
                source_file: r.get(13)?,
                source_preview: r.get(14)?,
                raw_excerpt: r.get(15)?,
                confidence: r.get(16)?,
                is_duplicate: r.get::<_, i32>(17)? != 0,
                duplicate_reason: r.get(18)?,
                is_selected: r.get::<_, i32>(19)? != 0,
                status: r.get(20)?,
                committed_tx_id: r.get(21)?,
                created_at: r.get(22)?,
            })
        })?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    }

    pub fn update_import_item(&self, item_id: &str, input: UpdateImportItemInput) -> CoreResult<ImportItem> {
        let conn = self.lock_conn()?;
        let cur: (String, String, f64, String, Option<String>, Option<String>, Option<String>, Option<String>, String, Option<String>, String, i32) = conn
            .query_row(
                "SELECT batch_id, kind, amount, currency, account_id, to_account_id, category_id, project_id, title, notes, occurred_at, is_selected FROM import_items WHERE id = ?1",
                params![item_id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?, r.get(7)?, r.get(8)?, r.get(9)?, r.get(10)?, r.get(11)?)),
            )
            .optional()?
            .ok_or_else(|| CoreError::NotFound("ردیف ورود یافت نشد".into()))?;

        let batch_id = cur.0;
        let kind = input.kind.unwrap_or(cur.1);
        let currency = input.currency.map(|c| normalize_currency(&c)).unwrap_or(cur.3);
        let amount = round_money(input.amount.unwrap_or(cur.2).max(0.0), &currency);
        let account_id = input.account_id.or(cur.4);
        let to_account_id = input.to_account_id.or(cur.5);
        let category_id = input.category_id.or(cur.6);
        let project_id = input.project_id.or(cur.7);
        let title = input.title.unwrap_or(cur.8);
        let notes = input.notes.or(cur.9);
        let occurred_at = input.occurred_at.as_deref().map(|d| Self::resolve_date(Some(d))).unwrap_or(cur.10);
        let is_selected = input.is_selected.map(|b| b as i32).unwrap_or(cur.11);

        conn.execute(
            "UPDATE import_items SET kind=?1, amount=?2, currency=?3, account_id=?4, to_account_id=?5, category_id=?6, project_id=?7, title=?8, notes=?9, occurred_at=?10, is_selected=?11 WHERE id=?12",
            params![kind, amount, currency, account_id, to_account_id, category_id, project_id, title.trim(), notes, occurred_at, is_selected, item_id],
        )?;
        conn.execute("UPDATE import_batches SET updated_at=?1 WHERE id=?2", params![Utc::now().to_rfc3339(), batch_id])?;
        drop(conn);

        self.list_import_items(&batch_id)?
            .into_iter()
            .find(|i| i.id == item_id)
            .ok_or_else(|| CoreError::NotFound(item_id.into()))
    }

    pub fn bulk_edit_import_items(&self, batch_id: &str, input: BulkEditImportItemsInput) -> CoreResult<usize> {
        if input.item_ids.is_empty() {
            return Ok(0);
        }
        let mut conn = self.lock_conn()?;
        let tx = conn.transaction()?;
        let mut count = 0usize;

        for id in &input.item_ids {
            if let Some(ref k) = input.kind {
                tx.execute("UPDATE import_items SET kind = ?1 WHERE id = ?2 AND batch_id = ?3 AND status = 'staged'", params![k, id, batch_id])?;
            }
            if let Some(ref aid) = input.account_id {
                tx.execute("UPDATE import_items SET account_id = ?1 WHERE id = ?2 AND batch_id = ?3 AND status = 'staged'", params![aid, id, batch_id])?;
            }
            if let Some(ref cid) = input.category_id {
                tx.execute("UPDATE import_items SET category_id = ?1 WHERE id = ?2 AND batch_id = ?3 AND status = 'staged'", params![cid, id, batch_id])?;
            }
            if let Some(ref pid) = input.project_id {
                let pval = if pid.is_empty() { None } else { Some(pid.as_str()) };
                tx.execute("UPDATE import_items SET project_id = ?1 WHERE id = ?2 AND batch_id = ?3 AND status = 'staged'", params![pval, id, batch_id])?;
            }
            if let Some(sel) = input.is_selected {
                tx.execute("UPDATE import_items SET is_selected = ?1 WHERE id = ?2 AND batch_id = ?3 AND status = 'staged'", params![sel as i32, id, batch_id])?;
            }
            if input.divide_amount_by_10 == Some(true) {
                tx.execute("UPDATE import_items SET amount = ROUND(amount / 10.0), original_unit = 'IRT' WHERE id = ?1 AND batch_id = ?2 AND status = 'staged'", params![id, batch_id])?;
            }
            if input.multiply_amount_by_10 == Some(true) {
                tx.execute("UPDATE import_items SET amount = ROUND(amount * 10.0) WHERE id = ?1 AND batch_id = ?2 AND status = 'staged'", params![id, batch_id])?;
            }
            count += 1;
        }
        tx.execute("UPDATE import_batches SET updated_at = ?1 WHERE id = ?2", params![Utc::now().to_rfc3339(), batch_id])?;
        tx.commit()?;
        Ok(count)
    }

    pub fn delete_import_item(&self, item_id: &str) -> CoreResult<()> {
        let conn = self.lock_conn()?;
        conn.execute("DELETE FROM import_items WHERE id = ?1", params![item_id])?;
        Ok(())
    }

    pub fn parse_file_into_batch(
        &self,
        batch_id: &str,
        filename: &str,
        bytes: &[u8],
    ) -> CoreResult<Value> {
        let accounts = self.list_accounts(false)?;
        let categories = self.list_categories(None)?;
        let mut parsed = crate::file_importer::parse_uploaded_file(filename, bytes, &accounts, &categories);
        let rules = self.list_auto_rules().unwrap_or_default();

        for item in &mut parsed.items {
            if item.kind == "transfer" {
                continue;
            }
            let probe = format!(
                "{} {} {}",
                item.title,
                item.notes.as_deref().unwrap_or(""),
                item.raw_excerpt.as_deref().unwrap_or("")
            );
            if let Some(rule) = Self::match_auto_rule(&probe, &rules) {
                if let Some(ref tk) = rule.target_kind {
                    item.kind = tk.clone();
                }
                if let Some(ref cid) = rule.category_id {
                    item.category_id = Some(cid.clone());
                }
                if let Some(ref aid) = rule.account_id {
                    item.account_id = Some(aid.clone());
                }
                if let Some(ref ct) = rule.clean_title {
                    item.title = ct.clone();
                }
                item.confidence = 0.99;
                let _ = self.increment_auto_rule_hit(&rule.id);
                continue;
            }
            if let Ok(cls) = self.classify_transaction_smart(&probe, &item.kind, Some(item.amount)) {
                if cls.confidence >= 0.72 {
                    if let Some(cid) = cls.best_category_id {
                        item.category_id = Some(cid);
                        item.confidence = item.confidence.max(cls.confidence);
                    }
                }
            }
        }
        let added = self.add_import_items(batch_id, parsed.items)?;
        Ok(json!({
            "filename": parsed.filename,
            "detected_format": parsed.detected_format,
            "added_count": added.len(),
            "items": added,
            "extracted_images": parsed.extracted_images,
            "warnings": parsed.warnings
        }))
    }

    pub fn commit_import_batch(
        &self,
        batch_id: &str,
        item_ids: Option<Vec<String>>,
        actor: &ActorContext,
    ) -> CoreResult<Value> {
        let all_items = self.list_import_items(batch_id)?;
        let accounts = self.list_accounts(false)?;
        let fallback_acc = accounts
            .iter()
            .find(|a| a.is_default)
            .or_else(|| accounts.first())
            .map(|a| a.id.clone());

        let targets: Vec<ImportItem> = all_items
            .into_iter()
            .filter(|i| {
                i.status == "staged"
                    && i.amount > 0.0
                    && match &item_ids {
                        Some(ids) => ids.contains(&i.id),
                        None => i.is_selected,
                    }
            })
            .collect();

        let mut committed = 0usize;
        let mut proposed = 0usize;
        let mut failed = 0usize;
        let mut errors = Vec::new();

        for item in targets {
            let Some(acc_id) = item.account_id.clone().or_else(|| fallback_acc.clone()) else {
                failed += 1;
                errors.push(format!("حساب برای «{}» مشخص نیست", item.title));
                continue;
            };

            let outcome = if item.kind == "transfer" {
                if let Some(to_id) = item.to_account_id.clone().filter(|t| t != &acc_id) {
                    self.execute_or_propose(
                        actor,
                        "transfer_funds",
                        json!({
                            "from_account_id": acc_id,
                            "to_account_id": to_id,
                            "amount": item.amount,
                            "title": item.title,
                            "notes": item.notes,
                            "occurred_at": item.occurred_at,
                            "idempotency_key": format!("imp_{}", item.id)
                        }),
                        Some(format!("ثبت از استودیو ورود اسناد ({})", batch_id)),
                    )
                } else {
                    failed += 1;
                    errors.push(format!("حساب مقصد برای انتقال «{}» مشخص نشده", item.title));
                    continue;
                }
            } else {
                self.execute_or_propose(
                    actor,
                    "record_transaction",
                    json!({
                        "kind": item.kind,
                        "amount": item.amount,
                        "account_id": acc_id,
                        "category_id": item.category_id,
                        "project_id": item.project_id,
                        "title": item.title,
                        "notes": item.notes,
                        "tags": ["ورود هوشمند"],
                        "occurred_at": item.occurred_at,
                        "idempotency_key": format!("imp_{}", item.id)
                    }),
                    Some(format!("ثبت از استودیو ورود اسناد ({})", batch_id)),
                )
            };

            match outcome {
                Ok(ActionOutcome::Executed { result, .. }) => {
                    committed += 1;
                    let tx_id = result.get("id").and_then(|v| v.as_str()).map(String::from);
                    if let Ok(conn) = self.lock_conn() {
                        let _ = conn.execute(
                            "UPDATE import_items SET status = 'committed', committed_tx_id = ?1 WHERE id = ?2",
                            params![tx_id, item.id],
                        );
                    }
                }
                Ok(ActionOutcome::Proposed { .. }) => {
                    proposed += 1;
                }
                Err(e) => {
                    failed += 1;
                    errors.push(format!("«{}»: {}", item.title, e));
                }
            }
        }

        // Update batch status
        {
            let conn = self.lock_conn()?;
            let remaining: i64 = conn.query_row(
                "SELECT COUNT(*) FROM import_items WHERE batch_id = ?1 AND status = 'staged'",
                params![batch_id],
                |r| r.get(0),
            )?;
            let new_status = if remaining == 0 { "committed" } else { "partial" };
            conn.execute(
                "UPDATE import_batches SET status = ?1, updated_at = ?2 WHERE id = ?3",
                params![new_status, Utc::now().to_rfc3339(), batch_id],
            )?;
        }

        self.emit(
            "import.committed",
            format!("{} تراکنش از استودیو ورود اسناد در دفتر ثبت شد", committed),
            &actor.actor_name,
            json!({ "batch_id": batch_id, "committed": committed, "proposed": proposed }),
        );

        Ok(json!({
            "batch_id": batch_id,
            "committed": committed,
            "proposed": proposed,
            "failed": failed,
            "errors": errors
        }))
    }

    /// Personal Edition everyday summary: Safe-to-Spend Daily Allowance + Jalali Monthly Spending Heatmap Calendar!
    pub fn get_personal_summary(&self) -> CoreResult<PersonalSummary> {
        let today_j = today_jalali();
        let days_in_month = jalali_month_length(today_j.year, today_j.month);
        let current_day = today_j.day.clamp(1, days_in_month);
        let days_remaining = (days_in_month - current_day + 1).max(1);
        let (start_iso, end_iso) = jalali_month_bounds(today_j.year, today_j.month);
        let today_str = today_iso();

        let settings = self.get_settings()?;
        let budgets = self.list_budgets(None)?;
        let recurring = self.list_recurring()?;
        let goals = self.list_goals()?;
        let pending_cheques = self.list_cheques(Some("pending"))?;

        let conn = self.lock_conn()?;
        let rates = Self::rates_map(&conn)?;

        // Fetch all income & expense transactions in current Jalali month in one indexed scan
        let mut by_iso: HashMap<String, (f64, f64, i64)> = HashMap::new();
        let mut monthly_income_irt = 0.0;
        let mut monthly_spent_irt = 0.0;

        {
            let mut stmt = conn.prepare(
                "SELECT occurred_at, kind, amount, currency
                 FROM transactions
                 WHERE occurred_at >= ?1 AND occurred_at <= ?2 AND kind IN ('income', 'expense')",
            )?;
            let rows = stmt.query_map(params![start_iso, end_iso], |r| {
                Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, f64>(2)?, r.get::<_, String>(3)?))
            })?;
            for r in rows {
                let (dt, kind, amt, cur) = r?;
                let irt = Self::to_irt(amt, &cur, &rates);
                let entry = by_iso.entry(dt).or_insert((0.0, 0.0, 0));
                if kind == "income" {
                    entry.0 += irt;
                    monthly_income_irt += irt;
                } else {
                    entry.1 += irt;
                    monthly_spent_irt += irt;
                }
                entry.2 += 1;
            }
        }

        // Build daily calendar 1..=days_in_month with intensity heatmap levels 0..=4
        let max_day_exp = by_iso
            .values()
            .map(|v| v.1)
            .fold(0.0_f64, f64::max)
            .max(1.0);

        let mut daily_calendar = Vec::with_capacity(days_in_month as usize);
        for d in 1..=days_in_month {
            let (gy, gm, gd) = jalali_to_gregorian(today_j.year, today_j.month, d);
            let iso = format!("{:04}-{:02}-{:02}", gy, gm, gd);
            let jstr = format!("{:04}/{:02}/{:02}", today_j.year, today_j.month, d);
            let (inc, exp, cnt) = by_iso.get(&iso).copied().unwrap_or((0.0, 0.0, 0));
            let intensity = if exp <= 0.0 {
                0
            } else {
                let ratio = exp / max_day_exp;
                if ratio >= 0.75 {
                    4
                } else if ratio >= 0.45 {
                    3
                } else if ratio >= 0.2 {
                    2
                } else {
                    1
                }
            };
            daily_calendar.push(DailyCalendarPoint {
                day: d,
                jalali_date: jstr,
                iso_date: iso,
                income_irt: round_money(inc, "IRT"),
                expense_irt: round_money(exp, "IRT"),
                tx_count: cnt,
                intensity,
            });
        }

        let (today_income_irt, today_spent_irt, _) = by_iso.get(&today_str).copied().unwrap_or((0.0, 0.0, 0));

        // Upcoming recurring expenses AND pending payable Sayad cheques due before end of this Jalali month!
        let active_bills: Vec<RecurringBill> = recurring.into_iter().filter(|b| b.is_active).collect();
        let upcoming_recurring_irt: f64 = active_bills
            .iter()
            .filter(|b| b.kind == "expense" && b.next_due_date >= today_str && b.next_due_date <= end_iso)
            .map(|b| Self::to_irt(b.amount, &b.currency, &rates))
            .sum();
        let upcoming_cheques_irt: f64 = pending_cheques
            .iter()
            .filter(|c| c.kind == "payable" && c.due_date <= end_iso)
            .map(|c| Self::to_irt(c.amount, &c.currency, &rates))
            .sum();
        let upcoming_bills_irt = upcoming_recurring_irt + upcoming_cheques_irt;

        // Monthly spending cap: explicit user goal > sum of category budgets (if reasonable) > 80% of monthly income
        let budget_sum: f64 = budgets.iter().map(|b| b.limit_amount).sum();
        let monthly_budget_cap_irt = if settings.monthly_spending_goal_irt > 0.0 {
            settings.monthly_spending_goal_irt
        } else if monthly_income_irt > 0.0 {
            // Reserve 20% for savings by default so Safe-to-Spend encourages healthy saving!
            round_money((monthly_income_irt * 0.80).max(budget_sum), "IRT")
        } else if budget_sum > 0.0 {
            round_money(budget_sum, "IRT")
        } else {
            round_money(monthly_spent_irt * 1.2, "IRT")
        };

        let safe_to_spend_total_irt = (monthly_budget_cap_irt - monthly_spent_irt - upcoming_bills_irt).max(0.0);
        let safe_to_spend_today_irt = round_money(safe_to_spend_total_irt / (days_remaining as f64), "IRT");
        let cap_ratio = if monthly_budget_cap_irt > 0.0 {
            (monthly_spent_irt + upcoming_bills_irt) / monthly_budget_cap_irt
        } else {
            0.0
        };
        let safe_to_spend_status = if safe_to_spend_today_irt <= 0.0 || cap_ratio >= 0.95 {
            "tight"
        } else if cap_ratio >= 0.78 {
            "caution"
        } else {
            "comfortable"
        }
        .to_string();

        Ok(PersonalSummary {
            jalali_year: today_j.year,
            jalali_month: today_j.month,
            month_name: today_j.month_name().to_string(),
            days_in_month,
            current_day,
            days_remaining,
            today_spent_irt: round_money(today_spent_irt, "IRT"),
            today_income_irt: round_money(today_income_irt, "IRT"),
            monthly_budget_cap_irt,
            monthly_spent_irt: round_money(monthly_spent_irt, "IRT"),
            upcoming_bills_irt: round_money(upcoming_bills_irt, "IRT"),
            upcoming_cheques_irt: round_money(upcoming_cheques_irt, "IRT"),
            safe_to_spend_total_irt: round_money(safe_to_spend_total_irt, "IRT"),
            safe_to_spend_today_irt,
            safe_to_spend_status,
            daily_calendar,
            upcoming_bills: active_bills.into_iter().take(5).collect(),
            goals: goals.into_iter().take(4).collect(),
        })
    }

    /// Single-shot blazing-fast bootstrap payload (scoped cleanly to AppEdition!)
    pub fn get_bootstrap(&self) -> CoreResult<Value> {
        let edition = self.edition;
        let overview = self.get_overview()?;
        let insights = self.get_insights()?;
        let personal_summary = if edition == AppEdition::Personal {
            Some(self.get_personal_summary()?)
        } else {
            None
        };
        let month_comparison = if edition == AppEdition::Personal {
            self.get_month_comparison()?
        } else {
            vec![]
        };
        let accounts = self.list_accounts(false)?;
        let categories = self.list_categories(None)?;
        let clients = if edition == AppEdition::Freelance {
            self.list_clients()?
        } else {
            vec![]
        };
        let projects = if edition == AppEdition::Freelance {
            self.list_projects(None)?
        } else {
            vec![]
        };
        let cheques = self.list_cheques(None)?;
        let rates = self.list_exchange_rates()?;
        let proposals = self.list_proposals(None)?;
        let mut ai_providers = self.list_ai_providers()?;
        for p in &mut ai_providers {
            if let Some(ref k) = p.api_key {
                if k.len() > 8 {
                    p.api_key = Some(format!("{}••••{}", &k[..4], &k[k.len() - 4..]));
                } else if !k.is_empty() {
                    p.api_key = Some("••••••".into());
                }
            }
        }
        let settings = self.get_settings()?;
        let business_summary = if edition == AppEdition::Business {
            Some(self.get_business_summary()?)
        } else {
            None
        };
        let products = if edition == AppEdition::Business {
            self.list_products(None, false)?
        } else {
            vec![]
        };
        let parties = if edition == AppEdition::Business || edition == AppEdition::Corporate {
            self.list_parties(None)?
        } else {
            vec![]
        };
        let corporate_summary = if edition == AppEdition::Corporate {
            Some(self.get_corporate_summary()?)
        } else {
            None
        };
        let cost_centers = if edition == AppEdition::Corporate {
            self.list_cost_centers()?
        } else {
            vec![]
        };
        let ledger_integrity = self.get_ledger_integrity().ok();
        Ok(json!({
            "edition_info": edition.info(),
            "overview": overview,
            "insights": insights,
            "personal_summary": personal_summary,
            "business_summary": business_summary,
            "corporate_summary": corporate_summary,
            "cost_centers": cost_centers,
            "ledger_integrity": ledger_integrity,
            "month_comparison": month_comparison,
            "accounts": accounts,
            "categories": categories,
            "clients": clients,
            "projects": projects,
            "products": products,
            "parties": parties,
            "cheques": cheques,
            "rates": rates,
            "proposals": proposals,
            "ai_providers": ai_providers,
            "settings": settings,
            "staged_import_count": self.list_import_batches()?.iter().map(|b| b.staged_items).sum::<i64>(),
        }))
    }

    fn dates_within_days_helper(a: &str, b: &str, max_days: i64) -> bool {
        let da = NaiveDate::parse_from_str(a.get(0..10).unwrap_or(a), "%Y-%m-%d").ok();
        let db = NaiveDate::parse_from_str(b.get(0..10).unwrap_or(b), "%Y-%m-%d").ok();
        match (da, db) {
            (Some(x), Some(y)) => (x - y).num_days().abs() <= max_days,
            _ => a == b,
        }
    }

    // =========================================================================
    // AGENT KEYS, SECURITY POLICY & HUMAN-IN-THE-LOOP APPROVAL QUEUE
    // =========================================================================

    fn hash_key(raw: &str) -> String {
        let mut h = Sha256::new();
        h.update(raw.as_bytes());
        hex::encode(h.finalize())
    }

    pub fn create_agent_key(&self, input: CreateAgentKeyInput, actor: &ActorContext) -> CoreResult<AgentKey> {
        if input.name.trim().is_empty() {
            return Err(CoreError::Validation("نام کلید ایجنت نمی‌تواند خالی باشد".into()));
        }
        let mut rand_bytes = [0u8; 24];
        rand::thread_rng().fill(&mut rand_bytes);
        let raw_key = format!("nh_live_{}", hex::encode(rand_bytes));
        let key_prefix = raw_key[..16].to_string();
        let key_hash = Self::hash_key(&raw_key);
        let id = format!("agk_{}", &Uuid::new_v4().simple().to_string()[..10]);
        let now = Utc::now().to_rfc3339();

        {
            let conn = self.lock_conn()?;
            conn.execute(
                "INSERT INTO agent_keys (id, name, key_hash, key_prefix, policy, auto_limit_irt, is_active, request_count, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, 1, 0, ?7)",
                params![id, input.name.trim(), key_hash, key_prefix, input.policy.as_str(), input.auto_limit_irt, now],
            )?;
            Self::write_audit(&conn, actor, "agent_key.created", "agent_key", Some(&id), &format!("ساخت کلید دسترسی برای ایجنت «{}» ({})", input.name.trim(), input.policy.as_str()), None)?;
        }

        Ok(AgentKey {
            id,
            name: input.name.trim().to_string(),
            key_prefix,
            raw_key: Some(raw_key),
            policy: input.policy,
            auto_limit_irt: input.auto_limit_irt,
            is_active: true,
            last_used_at: None,
            request_count: 0,
            created_at: now,
        })
    }

    pub fn list_agent_keys(&self) -> CoreResult<Vec<AgentKey>> {
        let conn = self.lock_conn()?;
        let mut stmt = conn.prepare(
            "SELECT id, name, key_prefix, policy, auto_limit_irt, is_active, last_used_at, request_count, created_at FROM agent_keys ORDER BY created_at DESC",
        )?;
        let rows = stmt.query_map([], |r| {
            let pol_str: String = r.get(3)?;
            Ok(AgentKey {
                id: r.get(0)?,
                name: r.get(1)?,
                key_prefix: r.get(2)?,
                raw_key: None,
                policy: AgentPolicy::from_str_safe(&pol_str),
                auto_limit_irt: r.get(4)?,
                is_active: r.get::<_, i32>(5)? != 0,
                last_used_at: r.get(6)?,
                request_count: r.get(7)?,
                created_at: r.get(8)?,
            })
        })?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    }

    pub fn authenticate_agent_key(&self, raw_key: &str, source: &str) -> CoreResult<Option<ActorContext>> {
        let key_hash = Self::hash_key(raw_key.trim());
        let conn = self.lock_conn()?;
        let row: Option<(String, String, String, f64, i32)> = conn
            .query_row(
                "SELECT id, name, policy, auto_limit_irt, is_active FROM agent_keys WHERE key_hash = ?1",
                params![key_hash],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
            )
            .optional()?;

        if let Some((id, name, pol, limit, active)) = row {
            if active == 0 {
                return Err(CoreError::Forbidden("این کلید ایجنت غیرفعال (Revoke) شده است".into()));
            }
            let _ = conn.execute(
                "UPDATE agent_keys SET last_used_at = ?1, request_count = request_count + 1 WHERE id = ?2",
                params![Utc::now().to_rfc3339(), id],
            );
            return Ok(Some(ActorContext {
                is_human: false,
                actor_name: name,
                source: source.to_string(),
                agent_key_id: Some(id),
                policy: AgentPolicy::from_str_safe(&pol),
                auto_limit_irt: limit,
            }));
        }
        Ok(None)
    }

    pub fn update_agent_key_policy(&self, id: &str, policy: AgentPolicy, auto_limit_irt: Option<f64>, is_active: Option<bool>, actor: &ActorContext) -> CoreResult<()> {
        let conn = self.lock_conn()?;
        if let Some(lim) = auto_limit_irt {
            conn.execute("UPDATE agent_keys SET policy = ?1, auto_limit_irt = ?2 WHERE id = ?3", params![policy.as_str(), lim, id])?;
        } else {
            conn.execute("UPDATE agent_keys SET policy = ?1 WHERE id = ?2", params![policy.as_str(), id])?;
        }
        if let Some(act) = is_active {
            conn.execute("UPDATE agent_keys SET is_active = ?1 WHERE id = ?2", params![act as i32, id])?;
        }
        Self::write_audit(&conn, actor, "agent_key.updated", "agent_key", Some(id), &format!("تغییر سیاست امنیتی ایجنت به {}", policy.as_str()), None)?;
        Ok(())
    }

    pub fn delete_agent_key(&self, id: &str, actor: &ActorContext) -> CoreResult<()> {
        let conn = self.lock_conn()?;
        conn.execute("DELETE FROM agent_keys WHERE id = ?1", params![id])?;
        Self::write_audit(&conn, actor, "agent_key.deleted", "agent_key", Some(id), "حذف کلید دسترسی ایجنت", None)?;
        Ok(())
    }

    /// Unified Agent-Safe Action Executor:
    /// Respects ActorContext policy (Human -> Execute, ReadOnly -> Reject, ProposeOnly -> Queue, AutoUnderLimit -> Threshold Check, FullAccess -> Execute).
    pub fn execute_or_propose(
        &self,
        actor: &ActorContext,
        action_type: &str,
        payload: Value,
        reason: Option<String>,
    ) -> CoreResult<ActionOutcome> {
        let (summary_fa, estimated_irt) = self.describe_action(action_type, &payload)?;

        if !actor.is_human {
            match actor.policy {
                AgentPolicy::ReadOnly => {
                    return Err(CoreError::Forbidden(
                        "این ایجنت فقط دسترسی خواندن (Read-Only) دارد و مجاز به ایجاد تغییر نیست".into(),
                    ));
                }
                AgentPolicy::ProposeOnly => {
                    let prop = self.create_proposal(actor, action_type, &summary_fa, reason, payload, estimated_irt)?;
                    return Ok(ActionOutcome::Proposed {
                        proposal: prop,
                        message_fa: format!("پیشنهاد در صف تایید انسان ثبت شد: {}", summary_fa),
                    });
                }
                AgentPolicy::AutoUnderLimit => {
                    if estimated_irt > actor.auto_limit_irt {
                        let prop = self.create_proposal(actor, action_type, &summary_fa, reason, payload, estimated_irt)?;
                        return Ok(ActionOutcome::Proposed {
                            proposal: prop,
                            message_fa: format!(
                                "مبلغ ({} تومان) بیش از سقف خودکار ایجنت است؛ در صف تایید انسان قرار گرفت",
                                estimated_irt as i64
                            ),
                        });
                    }
                }
                AgentPolicy::FullAccess => {}
            }
        }

        let result = self.dispatch_action(action_type, payload, actor)?;
        Ok(ActionOutcome::Executed { result, summary_fa })
    }

    fn describe_action(&self, action_type: &str, payload: &Value) -> CoreResult<(String, f64)> {
        let conn = self.lock_conn()?;
        let rates = Self::rates_map(&conn)?;
        drop(conn);

        match action_type {
            "record_transaction" => {
                let inp: CreateTransactionInput = serde_json::from_value(payload.clone())?;
                let acc = self.get_account(&inp.account_id)?;
                let irt = Self::to_irt(inp.amount, &acc.currency, &rates);
                let kind_fa = if inp.kind == "income" { "درآمد" } else { "هزینه" };
                Ok((
                    format!("ثبت {} {} {} بابت «{}» در حساب {}", kind_fa, inp.amount, acc.currency, inp.title, acc.name),
                    irt,
                ))
            }
            "transfer_funds" => {
                let inp: TransferInput = serde_json::from_value(payload.clone())?;
                let from_acc = self.get_account(&inp.from_account_id)?;
                let to_acc = self.get_account(&inp.to_account_id)?;
                let irt = Self::to_irt(inp.amount, &from_acc.currency, &rates);
                Ok((
                    format!("انتقال {} {} از {} به {}", inp.amount, from_acc.currency, from_acc.name, to_acc.name),
                    irt,
                ))
            }
            "create_account" => {
                let inp: CreateAccountInput = serde_json::from_value(payload.clone())?;
                let irt = Self::to_irt(inp.initial_balance, &inp.currency, &rates);
                Ok((format!("ایجاد حساب جدید «{}» ({})", inp.name, inp.currency), irt))
            }
            "create_client" => {
                let inp: CreateClientInput = serde_json::from_value(payload.clone())?;
                Ok((format!("افزودن کارفرمای جدید «{}»", inp.name), 0.0))
            }
            "create_project" => {
                let inp: CreateProjectInput = serde_json::from_value(payload.clone())?;
                let irt = Self::to_irt(inp.contract_amount, &inp.currency, &rates);
                Ok((format!("ایجاد پروژه فریلنسری «{}» به مبلغ {} {}", inp.title, inp.contract_amount, inp.currency), irt))
            }
            "create_invoice" => {
                let inp: CreateInvoiceInput = serde_json::from_value(payload.clone())?;
                let tot: f64 = inp.items.iter().map(|i| i.quantity * i.unit_price).sum();
                let irt = Self::to_irt(tot, &inp.currency, &rates);
                Ok((format!("صدور صورتحساب «{}» به مبلغ {} {}", inp.title, tot, inp.currency), irt))
            }
            "mark_invoice_paid" => {
                let inp: PayInvoiceInput = serde_json::from_value(payload.clone())?;
                let inv = self
                    .list_invoices(None)?
                    .into_iter()
                    .find(|i| i.id == inp.invoice_id)
                    .ok_or_else(|| CoreError::NotFound("صورتحساب یافت نشد".into()))?;
                let amt = inp.amount.unwrap_or(inv.remaining_amount);
                let irt = Self::to_irt(amt, &inv.currency, &rates);
                Ok((format!("ثبت تسویه صورتحساب {} به مبلغ {} {}", inv.invoice_number, amt, inv.currency), irt))
            }
            "set_budget" => {
                let inp: SetBudgetInput = serde_json::from_value(payload.clone())?;
                Ok((format!("تنظیم سقف بودجه ماهانه به مبلغ {} تومان", inp.limit_amount as i64), 0.0))
            }
            "create_debt" => {
                let inp: CreateDebtInput = serde_json::from_value(payload.clone())?;
                let irt = Self::to_irt(inp.total_amount, &inp.currency, &rates);
                let kfa = if inp.kind == "receivable" { "طلب" } else { "بدهی" };
                Ok((format!("ثبت {} جدید برای {} ({})", kfa, inp.person_name, inp.title), irt))
            }
            "record_debt_payment" => {
                let inp: DebtPaymentInput = serde_json::from_value(payload.clone())?;
                Ok((format!("ثبت پرداخت بدهی/طلب به مبلغ {}", inp.amount as i64), inp.amount))
            }
            "update_transaction" => {
                let id = payload
                    .get("transaction_id")
                    .and_then(|v| v.as_str())
                    .ok_or_else(|| CoreError::Validation("transaction_id الزامی است".into()))?;
                let existing = self.get_transaction(id)?;
                let est = payload.get("amount").and_then(|v| v.as_f64()).unwrap_or(existing.amount_irt);
                Ok((format!("ویرایش تراکنش «{}»", existing.title), est))
            }
            "create_cheque" => {
                let inp: CreateChequeInput = serde_json::from_value(payload.clone())?;
                let irt = Self::to_irt(inp.amount, &inp.currency, &rates);
                let kfa = if inp.kind == "receivable" { "دریافتی" } else { "پرداختی" };
                Ok((format!("ثبت چک صیادی {} به نام {}", kfa, inp.party_name), irt))
            }
            "clear_cheque" => {
                let id = payload
                    .get("cheque_id")
                    .and_then(|v| v.as_str())
                    .ok_or_else(|| CoreError::Validation("cheque_id الزامی است".into()))?;
                let chq = self.list_cheques(None)?.into_iter().find(|c| c.id == id).ok_or_else(|| CoreError::NotFound("چک یافت نشد".into()))?;
                let irt = Self::to_irt(chq.amount, &chq.currency, &rates);
                Ok((format!("پاس کردن چک {} به مبلغ {} {}", chq.party_name, chq.amount, chq.currency), irt))
            }
            "create_milestone" => {
                let inp: CreateMilestoneInput = serde_json::from_value(payload.clone())?;
                Ok((format!("افزودن مایلستون «{}»", inp.title), inp.amount))
            }
            "pay_milestone" => {
                let id = payload
                    .get("milestone_id")
                    .and_then(|v| v.as_str())
                    .ok_or_else(|| CoreError::Validation("milestone_id الزامی است".into()))?;
                let ms = self.list_milestones(None)?.into_iter().find(|m| m.id == id).ok_or_else(|| CoreError::NotFound("مایلستون یافت نشد".into()))?;
                let irt = Self::to_irt(ms.amount, &ms.currency, &rates);
                Ok((format!("ثبت دریافت وجه فاز «{}»", ms.title), irt))
            }
            other => Err(CoreError::Validation(format!("نوع عملیات '{}' پشتیبانی نمی‌شود", other))),
        }
    }

    fn dispatch_action(&self, action_type: &str, payload: Value, actor: &ActorContext) -> CoreResult<Value> {
        match action_type {
            "record_transaction" => {
                let inp: CreateTransactionInput = serde_json::from_value(payload)?;
                Ok(json!(self.create_transaction(inp, actor)?))
            }
            "transfer_funds" => {
                let inp: TransferInput = serde_json::from_value(payload)?;
                Ok(json!(self.transfer_funds(inp, actor)?))
            }
            "create_account" => {
                let inp: CreateAccountInput = serde_json::from_value(payload)?;
                Ok(json!(self.create_account(inp, actor)?))
            }
            "create_client" => {
                let inp: CreateClientInput = serde_json::from_value(payload)?;
                Ok(json!(self.create_client(inp, actor)?))
            }
            "create_project" => {
                let inp: CreateProjectInput = serde_json::from_value(payload)?;
                Ok(json!(self.create_project(inp, actor)?))
            }
            "create_invoice" => {
                let inp: CreateInvoiceInput = serde_json::from_value(payload)?;
                Ok(json!(self.create_invoice(inp, actor)?))
            }
            "mark_invoice_paid" => {
                let inp: PayInvoiceInput = serde_json::from_value(payload)?;
                self.pay_invoice(inp, actor)
            }
            "set_budget" => {
                let inp: SetBudgetInput = serde_json::from_value(payload)?;
                Ok(json!(self.set_budget(inp, actor)?))
            }
            "create_debt" => {
                let inp: CreateDebtInput = serde_json::from_value(payload)?;
                Ok(json!(self.create_debt(inp, actor)?))
            }
            "record_debt_payment" => {
                let inp: DebtPaymentInput = serde_json::from_value(payload)?;
                self.record_debt_payment(inp, actor)
            }
            "update_transaction" => {
                let id = payload
                    .get("transaction_id")
                    .and_then(|v| v.as_str())
                    .ok_or_else(|| CoreError::Validation("transaction_id الزامی است".into()))?
                    .to_string();
                let inp: UpdateTransactionInput = serde_json::from_value(payload)?;
                Ok(json!(self.update_transaction(&id, inp, actor)?))
            }
            "create_cheque" => {
                let inp: CreateChequeInput = serde_json::from_value(payload)?;
                Ok(json!(self.create_cheque(inp, actor)?))
            }
            "clear_cheque" => {
                let id = payload
                    .get("cheque_id")
                    .and_then(|v| v.as_str())
                    .ok_or_else(|| CoreError::Validation("cheque_id الزامی است".into()))?
                    .to_string();
                let inp: ClearChequeInput = serde_json::from_value(payload)?;
                self.clear_cheque(&id, inp, actor)
            }
            "create_milestone" => {
                let inp: CreateMilestoneInput = serde_json::from_value(payload)?;
                Ok(json!(self.create_milestone(inp, actor)?))
            }
            "pay_milestone" => {
                let id = payload
                    .get("milestone_id")
                    .and_then(|v| v.as_str())
                    .ok_or_else(|| CoreError::Validation("milestone_id الزامی است".into()))?
                    .to_string();
                let inp: PayMilestoneInput = serde_json::from_value(payload)?;
                self.pay_milestone(&id, inp, actor)
            }
            "create_manual_journal" => {
                let inp: CreateJournalEntryInput = serde_json::from_value(payload)?;
                Ok(json!(self.create_manual_journal_entry(inp, actor)?))
            }
            "reconcile_account" => {
                let inp: ReconcileAccountInput = serde_json::from_value(payload)?;
                Ok(json!(self.reconcile_account(inp, actor)?))
            }
            "create_product" => {
                let inp: CreateProductInput = serde_json::from_value(payload)?;
                Ok(json!(self.create_product(inp, actor)?))
            }
            "adjust_stock" => {
                let inp: AdjustStockInput = serde_json::from_value(payload)?;
                Ok(json!(self.adjust_stock(inp, actor)?))
            }
            "create_party" => {
                let inp: CreatePartyInput = serde_json::from_value(payload)?;
                Ok(json!(self.create_party(inp, actor)?))
            }
            "create_business_invoice" => {
                let inp: CreateBusinessInvoiceInput = serde_json::from_value(payload)?;
                Ok(json!(self.create_business_invoice(inp, actor)?))
            }
            "create_cost_center" => {
                let inp: CreateCostCenterInput = serde_json::from_value(payload)?;
                Ok(json!(self.create_cost_center(inp, actor)?))
            }
            "create_employee" => {
                let inp: CreateEmployeeInput = serde_json::from_value(payload)?;
                Ok(json!(self.create_employee(inp, actor)?))
            }
            "run_monthly_payroll" => {
                let inp: RunPayrollInput = serde_json::from_value(payload)?;
                Ok(json!(self.run_monthly_payroll(inp, actor)?))
            }
            "create_fixed_asset" => {
                let inp: CreateFixedAssetInput = serde_json::from_value(payload)?;
                Ok(json!(self.create_fixed_asset(inp, actor)?))
            }
            "create_petty_cash_voucher" => {
                let inp: CreatePettyCashVoucherInput = serde_json::from_value(payload)?;
                Ok(json!(self.create_petty_cash_voucher(inp, actor)?))
            }
            other => Err(CoreError::Validation(format!("عملیات ناشناخته: {}", other))),
        }
    }

    fn create_proposal(
        &self,
        actor: &ActorContext,
        action_type: &str,
        summary_fa: &str,
        reason: Option<String>,
        payload: Value,
        estimated_amount_irt: f64,
    ) -> CoreResult<AgentProposal> {
        let id = format!("prop_{}", &Uuid::new_v4().simple().to_string()[..10]);
        let now = Utc::now().to_rfc3339();
        let payload_json = payload.to_string();

        {
            let conn = self.lock_conn()?;
            conn.execute(
                "INSERT INTO agent_proposals (id, agent_key_id, agent_name, source, action_type, summary_fa, reason, payload_json, estimated_amount_irt, status, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, 'pending', ?10)",
                params![id, actor.agent_key_id, actor.actor_name, actor.source, action_type, summary_fa, reason, payload_json, estimated_amount_irt, now],
            )?;
            Self::write_audit(&conn, actor, "proposal.created", "proposal", Some(&id), &format!("پیشنهاد جدید ایجنت: {}", summary_fa), Some(payload.clone()))?;
        }

        let prop = AgentProposal {
            id,
            agent_key_id: actor.agent_key_id.clone(),
            agent_name: actor.actor_name.clone(),
            source: actor.source.clone(),
            action_type: action_type.to_string(),
            summary_fa: summary_fa.to_string(),
            reason,
            payload,
            estimated_amount_irt,
            status: "pending".to_string(),
            executed_result: None,
            reviewed_at: None,
            created_at: now,
        };
        self.emit("proposal.created", format!("پیشنهاد جدید از {}: {}", prop.agent_name, prop.summary_fa), &actor.actor_name, json!(prop));
        Ok(prop)
    }

    pub fn list_proposals(&self, status: Option<&str>) -> CoreResult<Vec<AgentProposal>> {
        let conn = self.lock_conn()?;
        let sql = if status.is_some() {
            "SELECT id, agent_key_id, agent_name, source, action_type, summary_fa, reason, payload_json, estimated_amount_irt, status, executed_result_json, reviewed_at, created_at
             FROM agent_proposals WHERE status = ?1 ORDER BY created_at DESC LIMIT 100"
        } else {
            "SELECT id, agent_key_id, agent_name, source, action_type, summary_fa, reason, payload_json, estimated_amount_irt, status, executed_result_json, reviewed_at, created_at
             FROM agent_proposals ORDER BY CASE status WHEN 'pending' THEN 1 ELSE 2 END, created_at DESC LIMIT 100"
        };
        let mut stmt = conn.prepare(sql)?;
        let map_row = |r: &rusqlite::Row<'_>| -> rusqlite::Result<AgentProposal> {
            let p_str: String = r.get(7)?;
            let res_str: Option<String> = r.get(10)?;
            Ok(AgentProposal {
                id: r.get(0)?,
                agent_key_id: r.get(1)?,
                agent_name: r.get(2)?,
                source: r.get(3)?,
                action_type: r.get(4)?,
                summary_fa: r.get(5)?,
                reason: r.get(6)?,
                payload: serde_json::from_str(&p_str).unwrap_or(Value::Null),
                estimated_amount_irt: r.get(8)?,
                status: r.get(9)?,
                executed_result: res_str.and_then(|s| serde_json::from_str(&s).ok()),
                reviewed_at: r.get(11)?,
                created_at: r.get(12)?,
            })
        };
        let rows = if let Some(st) = status {
            stmt.query_map(params![st], map_row)?.collect::<Result<Vec<_>, _>>()?
        } else {
            stmt.query_map([], map_row)?.collect::<Result<Vec<_>, _>>()?
        };
        Ok(rows)
    }

    pub fn approve_proposal(&self, id: &str, override_payload: Option<Value>, reviewer: &ActorContext) -> CoreResult<AgentProposal> {
        let prop = self
            .list_proposals(None)?
            .into_iter()
            .find(|p| p.id == id)
            .ok_or_else(|| CoreError::NotFound("پیشنهاد یافت نشد".into()))?;

        if prop.status != "pending" {
            return Err(CoreError::Conflict("این پیشنهاد قبلاً بررسی شده است".into()));
        }

        let exec_actor = ActorContext {
            is_human: true,
            actor_name: format!("{} (تایید شده توسط {})", prop.agent_name, reviewer.actor_name),
            source: prop.source.clone(),
            agent_key_id: prop.agent_key_id.clone(),
            policy: AgentPolicy::FullAccess,
            auto_limit_irt: f64::MAX,
        };

        let payload = override_payload.unwrap_or(prop.payload.clone());
        let exec_result = self.dispatch_action(&prop.action_type, payload.clone(), &exec_actor)?;
        let now = Utc::now().to_rfc3339();

        {
            let conn = self.lock_conn()?;
            conn.execute(
                "UPDATE agent_proposals SET status = 'approved', payload_json = ?1, executed_result_json = ?2, reviewed_at = ?3 WHERE id = ?4",
                params![payload.to_string(), exec_result.to_string(), now, id],
            )?;
            Self::write_audit(&conn, reviewer, "proposal.approved", "proposal", Some(id), &format!("تایید و اجرای پیشنهاد ایجنت: {}", prop.summary_fa), None)?;
        }

        let updated = self
            .list_proposals(None)?
            .into_iter()
            .find(|p| p.id == id)
            .ok_or_else(|| CoreError::NotFound(id.into()))?;
        self.emit("proposal.approved", format!("پیشنهاد «{}» تایید و اجرا شد", updated.agent_name), &reviewer.actor_name, json!(updated));
        Ok(updated)
    }

    pub fn reject_proposal(&self, id: &str, reviewer: &ActorContext) -> CoreResult<AgentProposal> {
        let prop = self
            .list_proposals(None)?
            .into_iter()
            .find(|p| p.id == id)
            .ok_or_else(|| CoreError::NotFound("پیشنهاد یافت نشد".into()))?;
        if prop.status != "pending" {
            return Err(CoreError::Conflict("این پیشنهاد قبلاً بررسی شده است".into()));
        }
        let now = Utc::now().to_rfc3339();
        {
            let conn = self.lock_conn()?;
            conn.execute(
                "UPDATE agent_proposals SET status = 'rejected', reviewed_at = ?1 WHERE id = ?2",
                params![now, id],
            )?;
            Self::write_audit(&conn, reviewer, "proposal.rejected", "proposal", Some(id), &format!("رد پیشنهاد ایجنت: {}", prop.summary_fa), None)?;
        }
        let updated = self
            .list_proposals(None)?
            .into_iter()
            .find(|p| p.id == id)
            .ok_or_else(|| CoreError::NotFound(id.into()))?;
        self.emit("proposal.rejected", format!("پیشنهاد «{}» رد شد", updated.agent_name), &reviewer.actor_name, json!(updated));
        Ok(updated)
    }

    // =========================================================================
    // WEBHOOKS, AUDIT LOGS, AI PROVIDERS, SETTINGS, EXPORT
    // =========================================================================

    pub fn list_webhooks(&self) -> CoreResult<Vec<WebhookConfig>> {
        let conn = self.lock_conn()?;
        let mut stmt = conn.prepare("SELECT id, name, url, events_json, secret, is_active, last_status, created_at FROM webhooks ORDER BY created_at DESC")?;
        let rows = stmt.query_map([], |r| {
            let ev_str: String = r.get(3)?;
            Ok(WebhookConfig {
                id: r.get(0)?,
                name: r.get(1)?,
                url: r.get(2)?,
                events: serde_json::from_str(&ev_str).unwrap_or_default(),
                secret: r.get(4)?,
                is_active: r.get::<_, i32>(5)? != 0,
                last_status: r.get(6)?,
                created_at: r.get(7)?,
            })
        })?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    }

    pub fn create_webhook(&self, input: CreateWebhookInput, actor: &ActorContext) -> CoreResult<WebhookConfig> {
        if input.name.trim().is_empty() || !input.url.starts_with("http") {
            return Err(CoreError::Validation("نام و آدرس URL معتبر برای وب‌هوک الزامی است".into()));
        }
        let id = format!("wh_{}", &Uuid::new_v4().simple().to_string()[..10]);
        let events = if input.events.is_empty() {
            vec!["transaction.created".into(), "invoice.paid".into(), "proposal.created".into()]
        } else {
            input.events
        };
        let now = Utc::now().to_rfc3339();
        {
            let conn = self.lock_conn()?;
            conn.execute(
                "INSERT INTO webhooks (id, name, url, events_json, secret, is_active, created_at) VALUES (?1, ?2, ?3, ?4, ?5, 1, ?6)",
                params![id, input.name.trim(), input.url.trim(), serde_json::to_string(&events)?, input.secret, now],
            )?;
            Self::write_audit(&conn, actor, "webhook.created", "webhook", Some(&id), &format!("ثبت وب‌هوک «{}»", input.name.trim()), None)?;
        }
        Ok(WebhookConfig {
            id,
            name: input.name.trim().to_string(),
            url: input.url.trim().to_string(),
            events,
            secret: input.secret,
            is_active: true,
            last_status: None,
            created_at: now,
        })
    }

    pub fn delete_webhook(&self, id: &str, actor: &ActorContext) -> CoreResult<()> {
        let conn = self.lock_conn()?;
        conn.execute("DELETE FROM webhooks WHERE id = ?1", params![id])?;
        Self::write_audit(&conn, actor, "webhook.deleted", "webhook", Some(id), "حذف وب‌هوک", None)?;
        Ok(())
    }

    pub fn list_audit_logs(&self, limit: usize) -> CoreResult<Vec<AuditLogEntry>> {
        let conn = self.lock_conn()?;
        let mut stmt = conn.prepare(
            "SELECT id, actor_type, actor_name, action, entity_type, entity_id, summary, details_json, created_at FROM audit_logs ORDER BY created_at DESC LIMIT ?1",
        )?;
        let rows = stmt.query_map(params![limit.min(500) as i64], |r| {
            let det: Option<String> = r.get(7)?;
            Ok(AuditLogEntry {
                id: r.get(0)?,
                actor_type: r.get(1)?,
                actor_name: r.get(2)?,
                action: r.get(3)?,
                entity_type: r.get(4)?,
                entity_id: r.get(5)?,
                summary: r.get(6)?,
                details: det.and_then(|s| serde_json::from_str(&s).ok()),
                created_at: r.get(8)?,
            })
        })?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    }

    pub fn list_ai_providers(&self) -> CoreResult<Vec<AiProviderConfig>> {
        let conn = self.lock_conn()?;
        let mut stmt = conn.prepare(
            "SELECT id, name, provider_type, base_url, api_key, model, is_default, temperature, max_tokens, created_at FROM ai_providers ORDER BY is_default DESC, created_at ASC",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok(AiProviderConfig {
                id: r.get(0)?,
                name: r.get(1)?,
                provider_type: r.get(2)?,
                base_url: r.get(3)?,
                api_key: r.get(4)?,
                model: r.get(5)?,
                is_default: r.get::<_, i32>(6)? != 0,
                temperature: r.get(7)?,
                max_tokens: r.get::<_, i64>(8)? as u32,
                created_at: r.get(9)?,
            })
        })?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    }

    pub fn save_ai_provider(&self, input: SaveAiProviderInput) -> CoreResult<AiProviderConfig> {
        let id = input
            .id
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| format!("ai_{}", &Uuid::new_v4().simple().to_string()[..10]));
        let now = Utc::now().to_rfc3339();
        {
            let conn = self.lock_conn()?;
            if input.is_default {
                conn.execute("UPDATE ai_providers SET is_default = 0", [])?;
            }
            conn.execute(
                "INSERT INTO ai_providers (id, name, provider_type, base_url, api_key, model, is_default, temperature, max_tokens, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)
                 ON CONFLICT(id) DO UPDATE SET
                    name = excluded.name,
                    provider_type = excluded.provider_type,
                    base_url = excluded.base_url,
                    api_key = COALESCE(excluded.api_key, ai_providers.api_key),
                    model = excluded.model,
                    is_default = excluded.is_default,
                    temperature = excluded.temperature,
                    max_tokens = excluded.max_tokens",
                params![
                    id,
                    input.name.trim(),
                    input.provider_type,
                    input.base_url.trim().trim_end_matches('/'),
                    input.api_key.filter(|k| !k.trim().is_empty()),
                    input.model.trim(),
                    input.is_default as i32,
                    input.temperature,
                    input.max_tokens as i64,
                    now
                ],
            )?;
        }
        self.list_ai_providers()?
            .into_iter()
            .find(|p| p.id == id)
            .ok_or_else(|| CoreError::NotFound(id))
    }

    pub fn delete_ai_provider(&self, id: &str) -> CoreResult<()> {
        let conn = self.lock_conn()?;
        conn.execute("DELETE FROM ai_providers WHERE id = ?1", params![id])?;
        Ok(())
    }

    pub fn get_default_ai_provider(&self) -> CoreResult<Option<AiProviderConfig>> {
        let providers = self.list_ai_providers()?;
        Ok(providers.iter().find(|p| p.is_default).cloned().or_else(|| providers.into_iter().next()))
    }

    pub fn get_settings(&self) -> CoreResult<AppSettings> {
        let conn = self.lock_conn()?;
        let json_str: Option<String> = conn
            .query_row("SELECT value_json FROM app_settings WHERE key = 'settings'", [], |r| r.get(0))
            .optional()?;
        Ok(json_str
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default())
    }

    pub fn save_settings(&self, settings: AppSettings) -> CoreResult<AppSettings> {
        let conn = self.lock_conn()?;
        let s = serde_json::to_string(&settings)?;
        conn.execute(
            "INSERT INTO app_settings (key, value_json) VALUES ('settings', ?1) ON CONFLICT(key) DO UPDATE SET value_json = excluded.value_json",
            params![s],
        )?;
        Ok(settings)
    }

    pub fn export_transactions_csv(&self) -> CoreResult<String> {
        let txs = self.list_transactions(TransactionFilter {
            limit: Some(1000),
            ..Default::default()
        })?;
        let mut csv = String::from("\u{FEFF}تاریخ شمسی,تاریخ میلادی,نوع,عنوان,مبلغ,ارز,معادل تومان,حساب,دسته‌بندی,پروژه,کارفرما,منبع ثبت,ثبت‌کننده,یادداشت\n");
        for t in txs {
            let kind_fa = match t.kind.as_str() {
                "income" => "درآمد",
                "expense" => "هزینه",
                "transfer" => "انتقال",
                other => other,
            };
            let esc = |s: &str| format!("\"{}\"", s.replace('"', "\"\""));
            csv.push_str(&format!(
                "{},{},{},{},{},{},{},{},{},{},{},{},{},{}\n",
                esc(&t.jalali_date),
                esc(&t.occurred_at),
                esc(kind_fa),
                esc(&t.title),
                t.amount,
                esc(&t.currency),
                t.amount_irt,
                esc(t.account_name.as_deref().unwrap_or("")),
                esc(t.category_name.as_deref().unwrap_or("")),
                esc(t.project_title.as_deref().unwrap_or("")),
                esc(t.client_name.as_deref().unwrap_or("")),
                esc(&t.source),
                esc(&t.actor_name),
                esc(t.notes.as_deref().unwrap_or("")),
            ));
        }
        Ok(csv)
    }

    pub fn export_snapshot_json(&self) -> CoreResult<Value> {
        Ok(json!({
            "exported_at": Utc::now().to_rfc3339(),
            "app": self.edition.app_name_en(),
            "edition": self.edition.as_str(),
            "version": env!("CARGO_PKG_VERSION"),
            "settings": self.get_settings()?,
            "exchange_rates": self.list_exchange_rates()?,
            "accounts": self.list_accounts(true)?,
            "categories": self.list_categories(None)?,
            "clients": self.list_clients()?,
            "projects": self.list_projects(None)?,
            "project_milestones": self.list_milestones(None)?,
            "invoices": self.list_invoices(None)?,
            "transactions": self.list_transactions(TransactionFilter { limit: Some(100_000), ..Default::default() })?,
            "budgets": self.list_budgets(None)?,
            "goals": self.list_goals()?,
            "debts": self.list_debts()?,
            "recurring_bills": self.list_recurring()?,
            "cheques": self.list_cheques(None)?,
            "products": self.list_products(None, false)?,
            "parties": self.list_parties(None)?,
            "business_invoices": self.list_business_invoices(None, 100_000)?,
            "stock_movements": self.list_stock_movements(None, 100_000)?,
            "journal_entries": self.list_journal_entries(100_000)?,
            "reconciliations": self.list_reconciliations(None)?,
            "cost_centers": self.list_cost_centers()?,
            "employees": self.list_employees(true)?,
            "payroll_runs": self.list_payroll_runs()?,
            "fixed_assets": self.list_fixed_assets()?,
            "petty_cash_funds": self.list_petty_cash_funds()?,
            "petty_cash_vouchers": self.list_petty_cash_vouchers(None)?,
            "shareholders": self.list_shareholders()?,
            "fiscal_closings": self.list_fiscal_closings()?,
            "revenue_contracts": self.list_revenue_contracts()?,
        }))
    }

    /// Atomically restores a full JSON backup exported by ANY Nero Hesab edition!
    pub fn restore_snapshot_json(&self, snapshot: Value, actor: &ActorContext) -> CoreResult<Value> {
        let accounts: Vec<Account> = snapshot
            .get("accounts")
            .and_then(|v| serde_json::from_value(v.clone()).ok())
            .ok_or_else(|| CoreError::Validation("فایل پشتیبان نامعتبر است (بخش accounts یافت نشد)".into()))?;
        let categories: Vec<Category> = snapshot.get("categories").and_then(|v| serde_json::from_value(v.clone()).ok()).unwrap_or_default();
        let rates: Vec<ExchangeRate> = snapshot.get("exchange_rates").and_then(|v| serde_json::from_value(v.clone()).ok()).unwrap_or_default();
        let clients: Vec<Client> = snapshot.get("clients").and_then(|v| serde_json::from_value(v.clone()).ok()).unwrap_or_default();
        let projects: Vec<Project> = snapshot.get("projects").and_then(|v| serde_json::from_value(v.clone()).ok()).unwrap_or_default();
        let milestones: Vec<ProjectMilestone> = snapshot.get("project_milestones").and_then(|v| serde_json::from_value(v.clone()).ok()).unwrap_or_default();
        let invoices: Vec<Invoice> = snapshot.get("invoices").and_then(|v| serde_json::from_value(v.clone()).ok()).unwrap_or_default();
        let debts: Vec<Debt> = snapshot.get("debts").and_then(|v| serde_json::from_value(v.clone()).ok()).unwrap_or_default();
        let transactions: Vec<Transaction> = snapshot.get("transactions").and_then(|v| serde_json::from_value(v.clone()).ok()).unwrap_or_default();
        let budgets: Vec<Budget> = snapshot.get("budgets").and_then(|v| serde_json::from_value(v.clone()).ok()).unwrap_or_default();
        let goals: Vec<SavingsGoal> = snapshot.get("goals").and_then(|v| serde_json::from_value(v.clone()).ok()).unwrap_or_default();
        let recurring: Vec<RecurringBill> = snapshot.get("recurring_bills").and_then(|v| serde_json::from_value(v.clone()).ok()).unwrap_or_default();
        let cheques: Vec<Cheque> = snapshot.get("cheques").and_then(|v| serde_json::from_value(v.clone()).ok()).unwrap_or_default();
        let products: Vec<Product> = snapshot.get("products").and_then(|v| serde_json::from_value(v.clone()).ok()).unwrap_or_default();
        let parties: Vec<Party> = snapshot.get("parties").and_then(|v| serde_json::from_value(v.clone()).ok()).unwrap_or_default();
        let biz_invoices: Vec<BusinessInvoice> = snapshot.get("business_invoices").and_then(|v| serde_json::from_value(v.clone()).ok()).unwrap_or_default();
        let stock_movements: Vec<StockMovement> = snapshot.get("stock_movements").and_then(|v| serde_json::from_value(v.clone()).ok()).unwrap_or_default();
        let journal_entries: Vec<JournalEntry> = snapshot.get("journal_entries").and_then(|v| serde_json::from_value(v.clone()).ok()).unwrap_or_default();
        let reconciliations: Vec<AccountReconciliation> = snapshot.get("reconciliations").and_then(|v| serde_json::from_value(v.clone()).ok()).unwrap_or_default();
        let cost_centers: Vec<CostCenter> = snapshot.get("cost_centers").and_then(|v| serde_json::from_value(v.clone()).ok()).unwrap_or_default();
        let employees: Vec<Employee> = snapshot.get("employees").and_then(|v| serde_json::from_value(v.clone()).ok()).unwrap_or_default();
        let payroll_runs: Vec<PayrollRun> = snapshot.get("payroll_runs").and_then(|v| serde_json::from_value(v.clone()).ok()).unwrap_or_default();
        let fixed_assets: Vec<FixedAsset> = snapshot.get("fixed_assets").and_then(|v| serde_json::from_value(v.clone()).ok()).unwrap_or_default();
        let petty_funds: Vec<PettyCashFund> = snapshot.get("petty_cash_funds").and_then(|v| serde_json::from_value(v.clone()).ok()).unwrap_or_default();
        let petty_vouchers: Vec<PettyCashVoucher> = snapshot.get("petty_cash_vouchers").and_then(|v| serde_json::from_value(v.clone()).ok()).unwrap_or_default();
        let shareholders: Vec<Shareholder> = snapshot.get("shareholders").and_then(|v| serde_json::from_value(v.clone()).ok()).unwrap_or_default();
        let fiscal_closings: Vec<FiscalClosing> = snapshot.get("fiscal_closings").and_then(|v| serde_json::from_value(v.clone()).ok()).unwrap_or_default();
        let revenue_contracts: Vec<RevenueContract> = snapshot.get("revenue_contracts").and_then(|v| serde_json::from_value(v.clone()).ok()).unwrap_or_default();

        let mut restored_counts = json!({
            "accounts": accounts.len(),
            "transactions": transactions.len(),
            "cheques": cheques.len(),
            "projects": projects.len(),
            "milestones": milestones.len(),
            "goals": goals.len(),
            "products": products.len(),
            "parties": parties.len(),
            "business_invoices": biz_invoices.len(),
            "journal_entries": journal_entries.len(),
            "cost_centers": cost_centers.len(),
            "employees": employees.len(),
            "payroll_runs": payroll_runs.len(),
            "fixed_assets": fixed_assets.len(),
            "petty_cash_funds": petty_funds.len(),
        });

        {
            let mut conn = self.lock_conn()?;
            conn.execute_batch("PRAGMA foreign_keys = OFF;")?;
            let tx_res = (|| -> CoreResult<()> {
                let tx = conn.transaction()?;
                tx.execute_batch(
                    "
                    DELETE FROM contract_obligations;
                    DELETE FROM revenue_contracts;
                    DELETE FROM fiscal_closings;
                    DELETE FROM shareholders;
                    DELETE FROM petty_cash_vouchers;
                    DELETE FROM petty_cash_funds;
                    DELETE FROM fixed_assets;
                    DELETE FROM payroll_items;
                    DELETE FROM payroll_runs;
                    DELETE FROM employees;
                    DELETE FROM cost_centers;
                    DELETE FROM journal_lines;
                    DELETE FROM journal_entries;
                    DELETE FROM reconciliations;
                    DELETE FROM stock_movements;
                    DELETE FROM business_invoices;
                    DELETE FROM products;
                    DELETE FROM parties;
                    DELETE FROM transactions;
                    DELETE FROM project_milestones;
                    DELETE FROM cheques;
                    DELETE FROM invoices;
                    DELETE FROM projects;
                    DELETE FROM clients;
                    DELETE FROM budgets;
                    DELETE FROM savings_goals;
                    DELETE FROM debts;
                    DELETE FROM recurring_bills;
                    DELETE FROM accounts;
                    DELETE FROM categories;
                    ",
                )?;
                crate::accounting::seed_gl_accounts(&tx)?;

                for r in &rates {
                    tx.execute(
                        "INSERT OR REPLACE INTO exchange_rates (currency, rate_to_irt, updated_at, source) VALUES (?1, ?2, ?3, ?4)",
                        params![r.currency, r.rate_to_irt, r.updated_at, r.source],
                    )?;
                }
                for c in &categories {
                    tx.execute(
                        "INSERT OR REPLACE INTO categories (id, name, kind, icon, color, is_system, sort_order) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                        params![c.id, c.name, c.kind, c.icon, c.color, c.is_system as i32, c.sort_order],
                    )?;
                }
                for a in &accounts {
                    tx.execute(
                        "INSERT OR REPLACE INTO accounts (id, name, account_type, currency, balance, bank_name, card_number, sheba, color, icon, is_default, is_archived, created_at)
                         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
                        params![a.id, a.name, a.account_type, a.currency, a.balance, a.bank_name, a.card_number, a.sheba, a.color, a.icon, a.is_default as i32, a.is_archived as i32, a.created_at],
                    )?;
                }
                for cc in &cost_centers {
                    tx.execute(
                        "INSERT OR REPLACE INTO cost_centers (id, code, name, manager_name, monthly_budget_irt, color, is_active, notes, created_at)
                         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                        params![cc.id, cc.code, cc.name, cc.manager_name, cc.monthly_budget_irt, cc.color, cc.is_active as i32, cc.notes, cc.created_at],
                    )?;
                }
                for cl in &clients {
                    tx.execute(
                        "INSERT OR REPLACE INTO clients (id, name, company, email, phone, telegram, notes, created_at)
                         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                        params![cl.id, cl.name, cl.company, cl.email, cl.phone, cl.telegram, cl.notes, cl.created_at],
                    )?;
                }
                for p in &projects {
                    tx.execute(
                        "INSERT OR REPLACE INTO projects (id, client_id, title, description, pricing_type, contract_amount, currency, hourly_rate, logged_hours, status, progress, start_date, due_date, tags_json, created_at)
                         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15)",
                        params![p.id, p.client_id, p.title, p.description, p.pricing_type, p.contract_amount, p.currency, p.hourly_rate, p.logged_hours, p.status, p.progress, p.start_date, p.due_date, serde_json::to_string(&p.tags)?, p.created_at],
                    )?;
                }
                for inv in &invoices {
                    tx.execute(
                        "INSERT OR REPLACE INTO invoices (id, invoice_number, client_id, project_id, title, currency, items_json, subtotal, discount, tax_percent, tax_amount, total, paid_amount, status, issue_date, due_date, notes, payment_info, created_at)
                         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19)",
                        params![inv.id, inv.invoice_number, inv.client_id, inv.project_id, inv.title, inv.currency, serde_json::to_string(&inv.items)?, inv.subtotal, inv.discount, inv.tax_percent, inv.tax_amount, inv.total, inv.paid_amount, inv.status, inv.issue_date, inv.due_date, inv.notes, inv.payment_info, inv.created_at],
                    )?;
                }
                for m in &milestones {
                    tx.execute(
                        "INSERT OR REPLACE INTO project_milestones (id, project_id, title, amount, currency, due_date, status, sort_order, invoice_id, tx_id, notes, created_at)
                         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
                        params![m.id, m.project_id, m.title, m.amount, m.currency, m.due_date, m.status, m.sort_order, m.invoice_id, m.tx_id, m.notes, m.created_at],
                    )?;
                }
                for d in &debts {
                    tx.execute(
                        "INSERT OR REPLACE INTO debts (id, kind, person_name, title, total_amount, paid_amount, currency, due_date, status, notes, created_at)
                         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
                        params![d.id, d.kind, d.person_name, d.title, d.total_amount, d.paid_amount, d.currency, d.due_date, d.status, d.notes, d.created_at],
                    )?;
                }
                for t in &transactions {
                    tx.execute(
                        "INSERT OR REPLACE INTO transactions (id, kind, amount, currency, account_id, to_account_id, to_amount, exchange_rate, category_id, project_id, client_id, invoice_id, debt_id, cost_center_id, title, notes, tags_json, occurred_at, source, actor_name, idempotency_key, is_reconciled, created_at)
                         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20, ?21, ?22, ?23)",
                        params![t.id, t.kind, t.amount, t.currency, t.account_id, t.to_account_id, t.to_amount, t.exchange_rate, t.category_id, t.project_id, t.client_id, t.invoice_id, t.debt_id, t.cost_center_id, t.title, t.notes, serde_json::to_string(&t.tags)?, t.occurred_at, t.source, t.actor_name, t.idempotency_key, t.is_reconciled as i32, t.created_at],
                    )?;
                }
                for b in &budgets {
                    tx.execute(
                        "INSERT OR REPLACE INTO budgets (id, category_id, jalali_month, limit_amount, currency) VALUES (?1, ?2, ?3, ?4, ?5)",
                        params![b.id, b.category_id, b.jalali_month, b.limit_amount, b.currency],
                    )?;
                }
                for g in &goals {
                    tx.execute(
                        "INSERT OR REPLACE INTO savings_goals (id, title, target_amount, current_amount, currency, target_date, color, icon, notes, created_at)
                         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
                        params![g.id, g.title, g.target_amount, g.current_amount, g.currency, g.target_date, g.color, g.icon, g.notes, g.created_at],
                    )?;
                }
                for r in &recurring {
                    tx.execute(
                        "INSERT OR REPLACE INTO recurring_bills (id, title, kind, amount, currency, account_id, category_id, frequency, day_of_month, next_due_date, is_active, notes, created_at)
                         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
                        params![r.id, r.title, r.kind, r.amount, r.currency, r.account_id, r.category_id, r.frequency, r.day_of_month, r.next_due_date, r.is_active as i32, r.notes, r.created_at],
                    )?;
                }
                for c in &cheques {
                    tx.execute(
                        "INSERT OR REPLACE INTO cheques (id, kind, sayad_id, bank_name, party_name, amount, currency, due_date, status, account_id, notes, cleared_tx_id, created_at)
                         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
                        params![c.id, c.kind, c.sayad_id, c.bank_name, c.party_name, c.amount, c.currency, c.due_date, c.status, c.account_id, c.notes, c.cleared_tx_id, c.created_at],
                    )?;
                }
                for p in &products {
                    tx.execute(
                        "INSERT OR REPLACE INTO products (id, sku, barcode, name, category, unit, buy_price, avg_cost, sell_price, stock_qty, min_stock_alert, vat_exempt, is_service, is_active, notes, created_at, updated_at)
                         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17)",
                        params![p.id, p.sku, p.barcode, p.name, p.category, p.unit, p.buy_price, p.avg_cost, p.sell_price, p.stock_qty, p.min_stock_alert, p.vat_exempt as i32, p.is_service as i32, p.is_active as i32, p.notes, p.created_at, p.updated_at],
                    )?;
                }
                for pt in &parties {
                    tx.execute(
                        "INSERT OR REPLACE INTO parties (id, kind, name, company, phone, national_id, economic_code, address, credit_limit_irt, balance_irt, notes, created_at)
                         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
                        params![pt.id, pt.kind, pt.name, pt.company, pt.phone, pt.national_id, pt.economic_code, pt.address, pt.credit_limit_irt, pt.balance_irt, pt.notes, pt.created_at],
                    )?;
                }
                for bi in &biz_invoices {
                    tx.execute(
                        "INSERT OR REPLACE INTO business_invoices (id, invoice_number, kind, party_id, party_name, items_json, subtotal, discount, vat_percent, vat_amount, total, paid_amount, cogs_total, gross_profit, payment_method, account_id, status, issue_date, due_date, notes, created_at)
                         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20, ?21)",
                        params![bi.id, bi.invoice_number, bi.kind, bi.party_id, bi.party_name, serde_json::to_string(&bi.items)?, bi.subtotal, bi.discount, bi.vat_percent, bi.vat_amount, bi.total, bi.paid_amount, bi.cogs_total, bi.gross_profit, bi.payment_method, bi.account_id, bi.status, bi.issue_date, bi.due_date, bi.notes, bi.created_at],
                    )?;
                }
                for sm in &stock_movements {
                    tx.execute(
                        "INSERT OR REPLACE INTO stock_movements (id, product_id, kind, qty_delta, unit_cost, balance_after, ref_type, ref_id, notes, occurred_at, created_at)
                         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
                        params![sm.id, sm.product_id, sm.kind, sm.qty_delta, sm.unit_cost, sm.balance_after, sm.ref_type, sm.ref_id, sm.notes, sm.occurred_at, sm.created_at],
                    )?;
                }
                for je in &journal_entries {
                    tx.execute(
                        "INSERT OR REPLACE INTO journal_entries (id, entry_number, entry_date, description, source_type, source_id, total_debit_irt, total_credit_irt, actor_name, created_at)
                         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
                        params![je.id, je.entry_number, je.entry_date, je.description, je.source_type, je.source_id, je.total_debit_irt, je.total_credit_irt, je.actor_name, je.created_at],
                    )?;
                    for jl in &je.lines {
                        tx.execute(
                            "INSERT OR REPLACE INTO journal_lines (id, entry_id, gl_code, account_id, party_id, cost_center_id, description, debit_irt, credit_irt)
                             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                            params![jl.id, je.id, jl.gl_code, jl.account_id, jl.party_id, jl.cost_center_id, jl.description, jl.debit_irt, jl.credit_irt],
                        )?;
                    }
                }
                for rc in &reconciliations {
                    tx.execute(
                        "INSERT OR REPLACE INTO reconciliations (id, account_id, statement_date, statement_balance, book_balance, difference, reconciled_tx_count, notes, created_at)
                         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                        params![rc.id, rc.account_id, rc.statement_date, rc.statement_balance, rc.book_balance, rc.difference, rc.reconciled_tx_count, rc.notes, rc.created_at],
                    )?;
                }
                for e in &employees {
                    tx.execute(
                        "INSERT OR REPLACE INTO employees (id, employee_code, full_name, national_id, role_title, department, cost_center_id, base_salary_irt, housing_allowance_irt, food_allowance_irt, children_count, other_allowance_irt, insurance_employee_pct, insurance_employer_pct, tax_exempt_monthly_irt, bank_sheba, hire_date, is_active, notes, created_at)
                         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20)",
                        params![e.id, e.employee_code, e.full_name, e.national_id, e.role_title, e.department, e.cost_center_id, e.base_salary_irt, e.housing_allowance_irt, e.food_allowance_irt, e.children_count, e.other_allowance_irt, e.insurance_employee_pct, e.insurance_employer_pct, e.tax_exempt_monthly_irt, e.bank_sheba, e.hire_date, e.is_active as i32, e.notes, e.created_at],
                    )?;
                }
                for pr in &payroll_runs {
                    tx.execute(
                        "INSERT OR REPLACE INTO payroll_runs (id, jalali_month, run_date, employee_count, total_gross_irt, total_employee_insurance_irt, total_employer_insurance_irt, total_tax_irt, total_deductions_irt, total_net_irt, total_company_cost_irt, status, account_id, journal_entry_id, notes, created_at)
                         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16)",
                        params![pr.id, pr.jalali_month, pr.run_date, pr.employee_count, pr.total_gross_irt, pr.total_employee_insurance_irt, pr.total_employer_insurance_irt, pr.total_tax_irt, pr.total_deductions_irt, pr.total_net_irt, pr.total_company_cost_irt, pr.status, pr.account_id, pr.journal_entry_id, pr.notes, pr.created_at],
                    )?;
                    for pi in &pr.items {
                        tx.execute(
                            "INSERT OR REPLACE INTO payroll_items (id, run_id, employee_id, employee_name, employee_code, role_title, department, cost_center_id, base_salary_irt, allowances_irt, overtime_bonus_irt, gross_salary_irt, employee_insurance_irt, employer_insurance_irt, income_tax_irt, other_deductions_irt, net_salary_irt)
                             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17)",
                            params![pi.id, pr.id, pi.employee_id, pi.employee_name, pi.employee_code, pi.role_title, pi.department, pi.cost_center_id, pi.base_salary_irt, pi.allowances_irt, pi.overtime_bonus_irt, pi.gross_salary_irt, pi.employee_insurance_irt, pi.employer_insurance_irt, pi.income_tax_irt, pi.other_deductions_irt, pi.net_salary_irt],
                        )?;
                    }
                }
                for fa in &fixed_assets {
                    tx.execute(
                        "INSERT OR REPLACE INTO fixed_assets (id, asset_code, name, category, cost_center_id, purchase_date, purchase_cost_irt, salvage_value_irt, useful_life_months, depreciation_method, accumulated_depreciation_irt, last_depreciated_month, status, notes, created_at)
                         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15)",
                        params![fa.id, fa.asset_code, fa.name, fa.category, fa.cost_center_id, fa.purchase_date, fa.purchase_cost_irt, fa.salvage_value_irt, fa.useful_life_months, fa.depreciation_method, fa.accumulated_depreciation_irt, fa.last_depreciated_month, fa.status, fa.notes, fa.created_at],
                    )?;
                }
                for pf in &petty_funds {
                    tx.execute(
                        "INSERT OR REPLACE INTO petty_cash_funds (id, name, custodian_name, cost_center_id, imprest_limit_irt, current_balance_irt, is_active, notes, created_at)
                         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                        params![pf.id, pf.name, pf.custodian_name, pf.cost_center_id, pf.imprest_limit_irt, pf.current_balance_irt, pf.is_active as i32, pf.notes, pf.created_at],
                    )?;
                }
                for pv in &petty_vouchers {
                    tx.execute(
                        "INSERT OR REPLACE INTO petty_cash_vouchers (id, fund_id, voucher_number, title, amount_irt, gl_code, cost_center_id, voucher_date, status, receipt_ref, notes, journal_entry_id, reviewed_by, reviewed_at, created_at)
                         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15)",
                        params![pv.id, pv.fund_id, pv.voucher_number, pv.title, pv.amount_irt, pv.gl_code, pv.cost_center_id, pv.voucher_date, pv.status, pv.receipt_ref, pv.notes, pv.journal_entry_id, pv.reviewed_by, pv.reviewed_at, pv.created_at],
                    )?;
                }
                for sh in &shareholders {
                    tx.execute(
                        "INSERT OR REPLACE INTO shareholders (id, full_name, national_id, share_percent, contributed_capital_irt, role_title, phone, notes, created_at)
                         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                        params![sh.id, sh.full_name, sh.national_id, sh.share_percent, sh.contributed_capital_irt, sh.role_title, sh.phone, sh.notes, sh.created_at],
                    )?;
                }
                for fc in &fiscal_closings {
                    tx.execute(
                        "INSERT OR REPLACE INTO fiscal_closings (id, fiscal_year_label, closing_date, total_revenue_irt, total_cogs_irt, total_expenses_irt, net_profit_irt, legal_reserve_irt, tax_provision_irt, journal_entry_id, notes, closed_by, created_at)
                         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
                        params![fc.id, fc.fiscal_year_label, fc.closing_date, fc.total_revenue_irt, fc.total_cogs_irt, fc.total_expenses_irt, fc.net_profit_irt, fc.legal_reserve_irt, fc.tax_provision_irt, fc.journal_entry_id, fc.notes, fc.closed_by, fc.created_at],
                    )?;
                }
                for rc in &revenue_contracts {
                    tx.execute(
                        "INSERT OR REPLACE INTO revenue_contracts (id, contract_number, party_id, customer_name, title, total_price_irt, advance_received_irt, recognized_revenue_irt, start_date, end_date, status, notes, created_at)
                         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
                        params![rc.id, rc.contract_number, rc.party_id, rc.customer_name, rc.title, rc.total_price_irt, rc.advance_received_irt, rc.recognized_revenue_irt, rc.start_date, rc.end_date, rc.status, rc.notes, rc.created_at],
                    )?;
                    for ob in &rc.obligations {
                        tx.execute(
                            "INSERT OR REPLACE INTO contract_obligations (id, contract_id, title, allocated_price_irt, satisfaction_method, progress_percent, recognized_irt, status, satisfied_date, journal_entry_id, sort_order, created_at)
                             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
                            params![ob.id, rc.id, ob.title, ob.allocated_price_irt, ob.satisfaction_method, ob.progress_percent, ob.recognized_irt, ob.status, ob.satisfied_date, ob.journal_entry_id, ob.sort_order, ob.created_at],
                        )?;
                    }
                }
                if let Some(s_val) = snapshot.get("settings") {
                    if let Ok(mut s) = serde_json::from_value::<AppSettings>(s_val.clone()) {
                        s.workspace_mode = self.edition.as_str().to_string();
                        s.api_port = self.edition.default_port();
                        tx.execute(
                            "INSERT INTO app_settings (key, value_json) VALUES ('settings', ?1) ON CONFLICT(key) DO UPDATE SET value_json = excluded.value_json",
                            params![serde_json::to_string(&s)?],
                        )?;
                    }
                }
                seed_defaults_if_empty(&tx)?;
                Self::write_audit(&tx, actor, "workspace.restored", "system", None, "بازیابی کامل فایل پشتیبان JSON با موفقیت انجام شد", Some(restored_counts.clone()))?;
                tx.commit()?;
                Ok(())
            })();
            let _ = conn.execute_batch("PRAGMA foreign_keys = ON;");
            tx_res?;
        }

        if let Some(obj) = restored_counts.as_object_mut() {
            obj.insert("ok".into(), json!(true));
        }
        self.emit("workspace.reset", "پشتیبان JSON با موفقیت بازیابی شد", &actor.actor_name, restored_counts.clone());
        Ok(restored_counts)
    }

    pub fn reset_workspace(&self, load_demo: bool, actor: &ActorContext) -> CoreResult<()> {
        let preset = if load_demo { "freelance_demo" } else { "empty" };
        self.reset_workspace_preset(preset, None, actor)
    }

    pub fn reset_workspace_preset(&self, preset: &str, mode_override: Option<&str>, actor: &ActorContext) -> CoreResult<()> {
        let current_settings = self.get_settings().unwrap_or_default();
        {
            let conn = self.lock_conn()?;
            conn.execute_batch(
                "
                DELETE FROM contract_obligations;
                DELETE FROM revenue_contracts;
                DELETE FROM fiscal_closings;
                DELETE FROM shareholders;
                DELETE FROM petty_cash_vouchers;
                DELETE FROM petty_cash_funds;
                DELETE FROM fixed_assets;
                DELETE FROM payroll_items;
                DELETE FROM payroll_runs;
                DELETE FROM employees;
                DELETE FROM cost_centers;
                DELETE FROM journal_lines;
                DELETE FROM journal_entries;
                DELETE FROM reconciliations;
                DELETE FROM stock_movements;
                DELETE FROM business_invoices;
                DELETE FROM products;
                DELETE FROM parties;
                DELETE FROM transactions;
                DELETE FROM project_milestones;
                DELETE FROM cheques;
                DELETE FROM invoices;
                DELETE FROM projects;
                DELETE FROM clients;
                DELETE FROM budgets;
                DELETE FROM savings_goals;
                DELETE FROM debts;
                DELETE FROM recurring_bills;
                DELETE FROM agent_proposals;
                DELETE FROM import_items;
                DELETE FROM import_batches;
                DELETE FROM accounts;
                DELETE FROM audit_logs;
                ",
            )?;
            seed_defaults_if_empty(&conn)?;
            match preset {
                "personal_demo" => {
                    seed_personal_demo_data(&conn)?;
                    let mut s = current_settings.clone();
                    s.workspace_mode = mode_override.unwrap_or("personal").to_string();
                    s.show_developer_hub = false;
                    s.onboarding_completed = true;
                    s.fiscal_lock_date = None;
                    conn.execute(
                        "INSERT INTO app_settings (key, value_json) VALUES ('settings', ?1) ON CONFLICT(key) DO UPDATE SET value_json = excluded.value_json",
                        params![serde_json::to_string(&s)?],
                    )?;
                }
                "freelance_demo" => {
                    seed_demo_data(&conn)?;
                    let mut s = current_settings.clone();
                    s.workspace_mode = mode_override.unwrap_or("freelance").to_string();
                    s.show_developer_hub = true;
                    s.onboarding_completed = true;
                    s.fiscal_lock_date = None;
                    conn.execute(
                        "INSERT INTO app_settings (key, value_json) VALUES ('settings', ?1) ON CONFLICT(key) DO UPDATE SET value_json = excluded.value_json",
                        params![serde_json::to_string(&s)?],
                    )?;
                }
                "business_demo" => {
                    seed_business_demo_data(&conn)?;
                }
                "corporate_demo" => {
                    seed_corporate_demo_data(&conn)?;
                }
                _ => {
                    let now = Utc::now().to_rfc3339();
                    conn.execute(
                        "INSERT INTO accounts (id, name, account_type, currency, balance, bank_name, color, icon, is_default, is_archived, created_at)
                         VALUES ('acc_main', 'حساب بانکی اصلی', 'bank_card', 'IRT', 0, 'حساب اصلی', 'sky', 'credit-card', 1, 0, ?1)",
                        params![now],
                    )?;
                    let mut s = current_settings.clone();
                    if let Some(m) = mode_override {
                        s.workspace_mode = m.to_string();
                        s.show_developer_hub = m != "personal";
                    }
                    s.fiscal_lock_date = None;
                    s.onboarding_completed = true;
                    conn.execute(
                        "INSERT INTO app_settings (key, value_json) VALUES ('settings', ?1) ON CONFLICT(key) DO UPDATE SET value_json = excluded.value_json",
                        params![serde_json::to_string(&s)?],
                    )?;
                    Self::write_audit(&conn, actor, "workspace.reset", "system", None, "بازنشانی محیط کار به دیتابیس تمیز و خالی", None)?;
                }
            }
        }
        let msg = match preset {
            "personal_demo" => "نسخه شخصی و روزمره با داده‌های نمونه آماده شد",
            "freelance_demo" => "نسخه فریلنسری با داده‌های نمونه آماده شد",
            "business_demo" => "نسخه فروشگاه و کسب‌وکار با انبار و صندوق POS نمونه آماده شد",
            "corporate_demo" => "سامانه جامع شرکتی با پرسنل، مراکز هزینه، اموال و تنخواه نمونه آماده شد",
            _ => "محیط کار جدید و تمیز آماده شد",
        };
        self.emit("workspace.reset", msg, &actor.actor_name, json!({"preset": preset}));
        Ok(())
    }

    // =========================================================================
    // DETERMINISTIC AUTO-CATEGORIZATION RULES (قوانین هوشمند آفلاین بدون AI)
    // =========================================================================

    fn norm_rule_text(s: &str) -> String {
        crate::jalali::normalize_digits(s)
            .trim()
            .to_lowercase()
            .replace('ي', "ی")
            .replace('ك', "ک")
            .replace('\u{200c}', " ")
    }

    pub fn list_auto_rules(&self) -> CoreResult<Vec<AutoRule>> {
        let conn = self.lock_conn()?;
        let mut stmt = conn.prepare(
            "SELECT r.id, r.pattern, r.match_kind, r.target_kind, r.category_id, c.name,
                    r.account_id, a.name, r.clean_title, r.hit_count, r.created_at
             FROM auto_rules r
             LEFT JOIN categories c ON c.id = r.category_id
             LEFT JOIN accounts a ON a.id = r.account_id
             ORDER BY r.hit_count DESC, LENGTH(r.pattern) DESC, r.created_at DESC",
        )?;
        let rows = stmt
            .query_map([], |r| {
                Ok(AutoRule {
                    id: r.get(0)?,
                    pattern: r.get(1)?,
                    match_kind: r.get(2)?,
                    target_kind: r.get(3)?,
                    category_id: r.get(4)?,
                    category_name: r.get(5)?,
                    account_id: r.get(6)?,
                    account_name: r.get(7)?,
                    clean_title: r.get(8)?,
                    hit_count: r.get(9)?,
                    created_at: r.get(10)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(rows)
    }

    pub fn upsert_auto_rule(&self, input: UpsertAutoRuleInput, actor: &ActorContext) -> CoreResult<AutoRule> {
        let pat = Self::norm_rule_text(&input.pattern);
        if pat.is_empty() {
            return Err(CoreError::Validation("عبارت الگو (pattern) نمی‌تواند خالی باشد".into()));
        }
        let mk = match input.match_kind.trim().to_ascii_lowercase().as_str() {
            "exact" => "exact",
            "starts_with" => "starts_with",
            _ => "contains",
        };
        let tk = input
            .target_kind
            .as_deref()
            .map(|s| s.trim().to_ascii_lowercase())
            .filter(|s| matches!(s.as_str(), "income" | "expense" | "transfer"));
        let clean_title = input
            .clean_title
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());
        let id = format!("rule_{}", &Uuid::new_v4().simple().to_string()[..10]);
        let now = Utc::now().to_rfc3339();
        {
            let conn = self.lock_conn()?;
            conn.execute(
                "INSERT INTO auto_rules (id, pattern, match_kind, target_kind, category_id, account_id, clean_title, hit_count, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 0, ?8)
                 ON CONFLICT(pattern) DO UPDATE SET
                    match_kind = excluded.match_kind,
                    target_kind = COALESCE(excluded.target_kind, auto_rules.target_kind),
                    category_id = COALESCE(excluded.category_id, auto_rules.category_id),
                    account_id = COALESCE(excluded.account_id, auto_rules.account_id),
                    clean_title = COALESCE(excluded.clean_title, auto_rules.clean_title)",
                params![id, pat, mk, tk, input.category_id, input.account_id, clean_title, now],
            )?;
            Self::write_audit(
                &conn,
                actor,
                "rule.upserted",
                "auto_rule",
                Some(&id),
                &format!("ثبت قانون دسته‌بندی خودکار برای الگوی «{}»", pat),
                None,
            )?;
        }
        let rule = self
            .list_auto_rules()?
            .into_iter()
            .find(|r| r.pattern == pat)
            .ok_or_else(|| CoreError::NotFound(pat))?;
        self.emit("rule.upserted", format!("قانون «{}» ذخیره شد", rule.pattern), &actor.actor_name, json!(rule));
        Ok(rule)
    }

    pub fn delete_auto_rule(&self, id: &str, actor: &ActorContext) -> CoreResult<()> {
        let conn = self.lock_conn()?;
        let affected = conn.execute("DELETE FROM auto_rules WHERE id = ?1", params![id])?;
        if affected == 0 {
            return Err(CoreError::NotFound(id.into()));
        }
        Self::write_audit(&conn, actor, "rule.deleted", "auto_rule", Some(id), "حذف قانون دسته‌بندی خودکار", None)?;
        drop(conn);
        self.emit("rule.deleted", "قانون خودکار حذف شد", &actor.actor_name, json!({ "id": id }));
        Ok(())
    }

    fn increment_auto_rule_hit(&self, id: &str) -> CoreResult<()> {
        let conn = self.lock_conn()?;
        conn.execute("UPDATE auto_rules SET hit_count = hit_count + 1 WHERE id = ?1", params![id])?;
        Ok(())
    }

    pub fn match_auto_rule<'a>(text: &str, rules: &'a [AutoRule]) -> Option<&'a AutoRule> {
        let norm = Self::norm_rule_text(text);
        if norm.is_empty() {
            return None;
        }
        rules
            .iter()
            .filter(|r| {
                let p = Self::norm_rule_text(&r.pattern);
                if p.is_empty() {
                    return false;
                }
                match r.match_kind.as_str() {
                    "exact" => norm == p,
                    "starts_with" => norm.starts_with(&p),
                    _ => norm.contains(&p),
                }
            })
            .max_by_key(|r| r.pattern.chars().count())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_accounting_invariants_and_agent_policy() {
        let engine = LedgerEngine::open_in_memory(false).unwrap();
        let human = ActorContext::human();

        let acc1 = engine
            .create_account(
                CreateAccountInput {
                    name: "کارت بلو".into(),
                    account_type: "bank_card".into(),
                    currency: "IRT".into(),
                    initial_balance: 10_000_000.0,
                    bank_name: Some("بلوبانک".into()),
                    card_number: None,
                    sheba: None,
                    color: "sky".into(),
                    icon: "credit-card".into(),
                    is_default: true,
                },
                &human,
            )
            .unwrap();

        let acc2 = engine
            .create_account(
                CreateAccountInput {
                    name: "کیف‌پول تتر".into(),
                    account_type: "crypto".into(),
                    currency: "USDT".into(),
                    initial_balance: 100.0,
                    bank_name: None,
                    card_number: None,
                    sheba: None,
                    color: "violet".into(),
                    icon: "coins".into(),
                    is_default: false,
                },
                &human,
            )
            .unwrap();

        // Expense reduces balance
        let tx = engine
            .create_transaction(
                CreateTransactionInput {
                    kind: "expense".into(),
                    amount: 500_000.0,
                    account_id: acc1.id.clone(),
                    category_id: Some("cat_exp_food".into()),
                    project_id: None,
                    client_id: None,
                    invoice_id: None,
                    debt_id: None,
                    cost_center_id: None,
                    title: "ناهار".into(),
                    notes: None,
                    tags: vec![],
                    occurred_at: None,
                    idempotency_key: Some("idem-1".into()),
                },
                &human,
            )
            .unwrap();
        assert_eq!(engine.get_account(&acc1.id).unwrap().balance, 9_500_000.0);

        // Idempotency returns same tx without double-debiting
        let tx_dup = engine
            .create_transaction(
                CreateTransactionInput {
                    kind: "expense".into(),
                    amount: 500_000.0,
                    account_id: acc1.id.clone(),
                    category_id: Some("cat_exp_food".into()),
                    project_id: None,
                    client_id: None,
                    invoice_id: None,
                    debt_id: None,
                    cost_center_id: None,
                    title: "ناهار".into(),
                    notes: None,
                    tags: vec![],
                    occurred_at: None,
                    idempotency_key: Some("idem-1".into()),
                },
                &human,
            )
            .unwrap();
        assert_eq!(tx.id, tx_dup.id);
        assert_eq!(engine.get_account(&acc1.id).unwrap().balance, 9_500_000.0);

        // Cross-currency transfer: 10 USDT -> IRT
        engine
            .transfer_funds(
                TransferInput {
                    from_account_id: acc2.id.clone(),
                    to_account_id: acc1.id.clone(),
                    amount: 10.0,
                    to_amount: Some(830_000.0),
                    title: Some("تبدیل تتر".into()),
                    notes: None,
                    occurred_at: None,
                    idempotency_key: None,
                },
                &human,
            )
            .unwrap();
        assert_eq!(engine.get_account(&acc2.id).unwrap().balance, 90.0);
        assert_eq!(engine.get_account(&acc1.id).unwrap().balance, 10_330_000.0);

        // Agent key with AutoUnderLimit(1_000_000)
        let key = engine
            .create_agent_key(
                CreateAgentKeyInput {
                    name: "Test Bot".into(),
                    policy: AgentPolicy::AutoUnderLimit,
                    auto_limit_irt: 1_000_000.0,
                },
                &human,
            )
            .unwrap();
        let raw = key.raw_key.unwrap();
        let agent_actor = engine.authenticate_agent_key(&raw, "mcp_agent").unwrap().unwrap();

        // Small expense -> auto-executed
        let small = engine
            .execute_or_propose(
                &agent_actor,
                "record_transaction",
                json!({
                    "kind": "expense",
                    "amount": 200_000.0,
                    "account_id": acc1.id,
                    "title": "قهوه"
                }),
                Some("تست خودکار".into()),
            )
            .unwrap();
        assert!(matches!(small, ActionOutcome::Executed { .. }));
        assert_eq!(engine.get_account(&acc1.id).unwrap().balance, 10_130_000.0);

        // Large expense -> goes to proposal queue!
        let large = engine
            .execute_or_propose(
                &agent_actor,
                "record_transaction",
                json!({
                    "kind": "expense",
                    "amount": 3_000_000.0,
                    "account_id": acc1.id,
                    "title": "خرید مانیتور"
                }),
                Some("بیش از سقف خودکار".into()),
            )
            .unwrap();
        let prop_id = match large {
            ActionOutcome::Proposed { proposal, .. } => proposal.id,
            _ => panic!("Expected proposal"),
        };
        // Balance unchanged until human approves
        assert_eq!(engine.get_account(&acc1.id).unwrap().balance, 10_130_000.0);

        // Human approves proposal -> balance updates!
        engine.approve_proposal(&prop_id, None, &human).unwrap();
        assert_eq!(engine.get_account(&acc1.id).unwrap().balance, 7_130_000.0);
    }

    #[test]
    fn test_demo_seed_overview() {
        let engine = LedgerEngine::open_in_memory(true).unwrap();
        let ov = engine.get_overview().unwrap();
        assert!(ov.total_net_worth_irt > 100_000_000.0);
        assert!(ov.active_projects_count >= 2);
        assert!(ov.pending_proposals_count >= 2);
        assert_eq!(ov.monthly_trend.len(), 6);

        // Insights & Forecast
        let ins = engine.get_insights().unwrap();
        assert!(ins.health_score >= 20 && ins.health_score <= 100);
        assert!(!ins.alerts.is_empty());

        let fc = engine
            .simulate_forecast(crate::insights::ForecastRequest {
                months: 6,
                extra_monthly_income_irt: 5_000_000.0,
                expense_reduction_percent: 10.0,
                include_open_invoices: true,
            })
            .unwrap();
        assert_eq!(fc.points.len(), 6);
        assert!(fc.ending_net_worth_irt > fc.base_net_worth_irt);

        // Transaction update atomic balance invariant
        let human = ActorContext::human();
        let before_blu = engine.get_account("acc_blu").unwrap().balance;
        let tx = engine
            .create_transaction(
                CreateTransactionInput {
                    kind: "expense".into(),
                    amount: 200_000.0,
                    account_id: "acc_blu".into(),
                    category_id: Some("cat_exp_food".into()),
                    project_id: None,
                    client_id: None,
                    invoice_id: None,
                    debt_id: None,
                    cost_center_id: None,
                    title: "کافه تست".into(),
                    notes: None,
                    tags: vec![],
                    occurred_at: None,
                    idempotency_key: None,
                },
                &human,
            )
            .unwrap();
        assert_eq!(engine.get_account("acc_blu").unwrap().balance, before_blu - 200_000.0);

        engine
            .update_transaction(
                &tx.id,
                UpdateTransactionInput {
                    amount: Some(350_000.0),
                    account_id: None,
                    category_id: None,
                    project_id: None,
                    client_id: None,
                    cost_center_id: None,
                    title: Some("کافه و شیرینی".into()),
                    notes: None,
                    tags: None,
                    occurred_at: None,
                },
                &human,
            )
            .unwrap();
        assert_eq!(engine.get_account("acc_blu").unwrap().balance, before_blu - 350_000.0);

        // Persistent AI Threads
        let thr = engine.create_ai_thread("تست تحلیل", None).unwrap();
        engine.append_ai_message(&thr.id, "user", "سلام", None, None, false, &[]).unwrap();
        assert_eq!(engine.get_ai_thread_messages(&thr.id).unwrap().len(), 1);
    }

    #[test]
    fn test_personal_edition_summary_and_presets() {
        let engine = LedgerEngine::open_in_memory(false).unwrap();
        let human = ActorContext::human();

        // Reset to Personal Edition demo preset
        engine.reset_workspace_preset("personal_demo", None, &human).unwrap();
        let settings = engine.get_settings().unwrap();
        assert_eq!(settings.workspace_mode, "personal");
        assert!(!settings.show_developer_hub);
        assert!(settings.onboarding_completed);

        // Zero freelance projects in personal preset, everyday accounts & goals present
        assert_eq!(engine.list_projects(None).unwrap().len(), 0);
        assert!(engine.list_accounts(false).unwrap().len() >= 4);
        assert!(engine.list_goals().unwrap().len() >= 3);

        // Personal daily summary (Safe-to-Spend + Jalali Heatmap Calendar)
        let ps = engine.get_personal_summary().unwrap();
        assert!(ps.days_in_month >= 29 && ps.days_in_month <= 31);
        assert_eq!(ps.daily_calendar.len(), ps.days_in_month as usize);
        assert!(ps.days_remaining >= 1);
        assert!(ps.monthly_budget_cap_irt > 0.0);
        assert!(ps.safe_to_spend_today_irt >= 0.0);
        assert!(matches!(ps.safe_to_spend_status.as_str(), "comfortable" | "caution" | "tight"));
        assert!(!ps.upcoming_bills.is_empty());

        // Switching to clean empty personal workspace preserves mode & starts fresh
        engine.reset_workspace_preset("empty", Some("personal"), &human).unwrap();
        assert_eq!(engine.get_settings().unwrap().workspace_mode, "personal");
        assert_eq!(engine.list_transactions(TransactionFilter::default()).unwrap().len(), 0);
        assert_eq!(engine.list_accounts(false).unwrap().len(), 1);
    }

    #[test]
    fn test_cheques_dong_budgets_and_freelance_milestones() {
        let human = ActorContext::human();

        // 1. Personal App: Cheques, Split Expense (Dong), 50/30/20 Budgets & Month Comparison
        let personal = LedgerEngine::open_in_memory_for_edition(true, AppEdition::Personal).unwrap();
        assert_eq!(personal.edition(), AppEdition::Personal);
        let p_cheques = personal.list_cheques(Some("pending")).unwrap();
        assert!(p_cheques.len() >= 2);
        let chq = personal
            .create_cheque(
                CreateChequeInput {
                    kind: "payable".into(),
                    sayad_id: Some("1122334455667788".into()),
                    bank_name: "بانک ملی".into(),
                    party_name: "فروشگاه موبایل".into(),
                    amount: 2_000_000.0,
                    currency: "IRT".into(),
                    due_date: today_iso(),
                    account_id: Some("acc_blu".into()),
                    notes: None,
                },
                &human,
            )
            .unwrap();
        let bal_before = personal.get_account("acc_blu").unwrap().balance;
        personal.clear_cheque(&chq.id, ClearChequeInput { account_id: None, occurred_at: None, notes: None }, &human).unwrap();
        assert_eq!(personal.get_account("acc_blu").unwrap().balance, bal_before - 2_000_000.0);

        let dong = personal
            .record_split_expense(
                SplitExpenseInput {
                    title: "شام شمال".into(),
                    total_amount: 1_500_000.0,
                    my_share: 500_000.0,
                    account_id: "acc_blu".into(),
                    category_id: Some("cat_exp_fun".into()),
                    occurred_at: None,
                    notes: None,
                    participants: vec![
                        SplitParticipantInput { name: "علی".into(), share_amount: 500_000.0 },
                        SplitParticipantInput { name: "مهدی".into(), share_amount: 500_000.0 },
                    ],
                },
                &human,
            )
            .unwrap();
        assert_eq!(dong["receivables_created"], 2);

        let b_list = personal.apply_50_30_20_budgets(40_000_000.0, &human).unwrap();
        assert!(b_list.len() >= 6);
        assert!(!personal.get_month_comparison().unwrap().is_empty());

        // 2. Freelance App: Project Milestones & Profitability Analytics
        let freelance = LedgerEngine::open_in_memory_for_edition(true, AppEdition::Freelance).unwrap();
        assert_eq!(freelance.edition(), AppEdition::Freelance);
        let ms_list = freelance.list_milestones(Some("prj_arta_web")).unwrap();
        assert!(ms_list.len() >= 3);
        let unpaid = ms_list.iter().find(|m| m.status != "paid").unwrap();
        let mellat_before = freelance.get_account("acc_mellat").unwrap().balance;
        freelance
            .pay_milestone(&unpaid.id, PayMilestoneInput { account_id: "acc_mellat".into(), occurred_at: None, notes: None }, &human)
            .unwrap();
        assert_eq!(freelance.get_account("acc_mellat").unwrap().balance, mellat_before + unpaid.amount);
        let prof = freelance.get_project_profitability().unwrap();
        assert!(!prof.is_empty());
    }

    #[test]
    fn test_v11_currency_conversion_backup_restore_and_crud() {
        let human = ActorContext::human();

        // 1. Cross-currency recurring payment: 35 USDT bill paid from IRT card converts via USDT rate!
        let f = LedgerEngine::open_in_memory_for_edition(true, AppEdition::Freelance).unwrap();
        let blu_before = f.get_account("acc_blu").unwrap().balance;
        f.pay_recurring("rec_ai", Some("acc_blu".into()), &human).unwrap();
        let blu_after = f.get_account("acc_blu").unwrap().balance;
        // 35 USDT * 82,800 = 2,898,000 IRT (NOT 35 IRT!)
        assert!((blu_before - blu_after - 2_898_000.0).abs() < 10.0);

        // 2. Milestone -> Invoice 1-click conversion & safe Delete CRUD
        let ms = f.list_milestones(Some("prj_arta_web")).unwrap();
        let inv = f.convert_milestone_to_invoice(&ms[0].id, &human).unwrap();
        assert_eq!(inv.total, ms[0].amount);
        f.delete_invoice(&inv.id, &human).unwrap();

        // Custom category delete works; system category delete is blocked
        let custom_cat = f
            .create_category(
                CreateCategoryInput {
                    name: "تست دلخواه".into(),
                    kind: "expense".into(),
                    icon: "tag".into(),
                    color: "#ec4899".into(),
                },
                &human,
            )
            .unwrap();
        f.delete_category(&custom_cat.id, &human).unwrap();
        assert!(f.delete_category("cat_exp_food", &human).is_err());

        // 3. Personal Safe-to-Spend reserves pending payable Sayad cheques + JSON Backup & Restore round-trip
        let p = LedgerEngine::open_in_memory_for_edition(true, AppEdition::Personal).unwrap();
        let ps = p.get_personal_summary().unwrap();
        assert!(ps.upcoming_cheques_irt >= 0.0);
        let snap = p.export_snapshot_json().unwrap();
        let orig_acc_cnt = p.list_accounts(true).unwrap().len();
        let orig_tx_cnt = p.list_transactions(TransactionFilter { limit: Some(1000), ..Default::default() }).unwrap().len();
        let orig_chq_cnt = p.list_cheques(None).unwrap().len();

        // Wipe workspace cleanly then restore backup
        p.reset_workspace_preset("empty", Some("personal"), &human).unwrap();
        assert_eq!(p.list_transactions(TransactionFilter::default()).unwrap().len(), 0);

        let restored = p.restore_snapshot_json(snap, &human).unwrap();
        assert_eq!(restored["ok"], true);
        assert_eq!(p.list_accounts(true).unwrap().len(), orig_acc_cnt);
        assert_eq!(p.list_transactions(TransactionFilter { limit: Some(1000), ..Default::default() }).unwrap().len(), orig_tx_cnt);
        assert_eq!(p.list_cheques(None).unwrap().len(), orig_chq_cnt);
    }

    #[test]
    fn test_v20_double_entry_statements_reconcile_and_lock() {
        let human = ActorContext::human();
        let eng = LedgerEngine::open_in_memory_for_edition(true, AppEdition::Freelance).unwrap();

        // 1. Trial Balance is 100% balanced across all auto-posted & synced journals
        let tb = eng.get_trial_balance().unwrap();
        assert!(tb.entry_count > 0);
        assert!(tb.is_balanced);
        assert!(tb.difference_irt < 1.0);

        // 2. Manual unbalanced journal entry MUST be rejected!
        let bad = eng.create_manual_journal_entry(
            CreateJournalEntryInput {
                entry_date: None,
                description: "سند ناتراز تست".into(),
                lines: vec![
                    CreateJournalLineInput { gl_code: "1010".into(), account_id: None, party_id: None, cost_center_id: None, description: "بدهکار".into(), debit_irt: 1_000_000.0, credit_irt: 0.0 },
                    CreateJournalLineInput { gl_code: "4100".into(), account_id: None, party_id: None, cost_center_id: None, description: "بستانکار".into(), debit_irt: 0.0, credit_irt: 900_000.0 },
                ],
            },
            &human,
        );
        assert!(bad.is_err());

        // 3. Balanced manual journal entry succeeds and keeps Trial Balance balanced
        let good = eng.create_manual_journal_entry(
            CreateJournalEntryInput {
                entry_date: None,
                description: "افزایش سرمایه دستی".into(),
                lines: vec![
                    CreateJournalLineInput { gl_code: "1010".into(), account_id: None, party_id: None, cost_center_id: None, description: "واریز سرمایه".into(), debit_irt: 5_000_000.0, credit_irt: 0.0 },
                    CreateJournalLineInput { gl_code: "3100".into(), account_id: None, party_id: None, cost_center_id: None, description: "سرمایه".into(), debit_irt: 0.0, credit_irt: 5_000_000.0 },
                ],
            },
            &human,
        ).unwrap();
        assert!(good.is_balanced);
        assert!(eng.get_trial_balance().unwrap().is_balanced);

        // 4. Bank reconciliation with auto-adjustment matches bank statement down to 0 difference
        let blu = eng.get_account("acc_blu").unwrap();
        let target_stmt = blu.balance - 125_000.0;
        let rec = eng.reconcile_account(
            ReconcileAccountInput {
                account_id: "acc_blu".into(),
                statement_balance: target_stmt,
                statement_date: None,
                tx_ids: vec![],
                post_adjustment: true,
                notes: Some("کارمزد بانکی تطبیق‌شده".into()),
            },
            &human,
        ).unwrap();
        assert_eq!(rec.difference, 0.0);
        assert_eq!(eng.get_account("acc_blu").unwrap().balance, target_stmt);

        // 5. Fiscal period lock blocks backdated transactions!
        eng.set_fiscal_lock_date(Some("2026-01-01".into()), &human).unwrap();
        let locked_err = eng.create_transaction(
            CreateTransactionInput {
                kind: "expense".into(),
                amount: 100_000.0,
                account_id: "acc_blu".into(),
                category_id: Some("cat_exp_food".into()),
                project_id: None,
                client_id: None,
                invoice_id: None,
                debt_id: None,
                cost_center_id: None,
                title: "تست دوره قفل".into(),
                notes: None,
                tags: vec![],
                occurred_at: Some("2025-12-20".into()),
                idempotency_key: None,
            },
            &human,
        );
        assert!(locked_err.is_err());

        // 6. Balance Sheet & Integrity Audit pass cleanly
        let bs = eng.get_balance_sheet().unwrap();
        assert!(bs.equation_balanced);
        let integrity = eng.get_ledger_integrity().unwrap();
        assert!(integrity.overall_ok);
        assert_eq!(integrity.unbalanced_entries, 0);
    }

    #[test]
    fn test_v20_nero_business_pos_inventory_wac_and_pnl() {
        let human = ActorContext::human();
        let biz = LedgerEngine::open_in_memory_for_edition(true, AppEdition::Business).unwrap();
        assert_eq!(biz.edition(), AppEdition::Business);

        // 1. Seeded shop has products, low-stock items, parties, invoices, and balanced books
        let bs0 = biz.get_business_summary().unwrap();
        assert!(bs0.total_products_count >= 10);
        assert!(bs0.low_stock_count >= 2);
        assert!(bs0.today_sales_irt > 0.0);

        // 2. Purchase invoice updates stock AND recalculates Weighted Average Cost!
        // Create fresh item: 10 units @ 1,000,000 IRT
        let prod = biz.create_product(
            CreateProductInput {
                sku: Some("TEST-SKU-1".into()),
                barcode: Some("999000111".into()),
                name: "میکروفون حرفه‌ای".into(),
                category: "صوتی".into(),
                unit: "عدد".into(),
                buy_price: 1_000_000.0,
                sell_price: 2_000_000.0,
                stock_qty: 10.0,
                min_stock_alert: 3.0,
                vat_exempt: false,
                is_service: false,
                notes: None,
            },
            &human,
        ).unwrap();
        // Buy 10 more @ 1,400,000 IRT -> Weighted Average Cost MUST become 1,200,000 IRT!
        biz.create_business_invoice(
            CreateBusinessInvoiceInput {
                kind: "purchase".into(),
                party_id: Some("pty_s1".into()),
                party_name: None,
                items: vec![BusinessInvoiceItem {
                    product_id: Some(prod.id.clone()),
                    sku: None,
                    name: prod.name.clone(),
                    unit: "عدد".into(),
                    quantity: 10.0,
                    unit_price: 1_400_000.0,
                    cost_price: 0.0,
                    discount: 0.0,
                    vat_exempt: false,
                    line_total: 0.0,
                    line_cogs: 0.0,
                }],
                discount: 0.0,
                vat_percent: Some(10.0),
                paid_amount: Some(5_000_000.0),
                payment_method: "transfer".into(),
                account_id: Some("acc_saman_biz".into()),
                issue_date: None,
                due_date: None,
                notes: None,
            },
            &human,
        ).unwrap();
        let prod_after_buy = biz.list_products(Some("999000111"), false).unwrap().pop().unwrap();
        assert_eq!(prod_after_buy.stock_qty, 20.0);
        assert_eq!(prod_after_buy.avg_cost, 1_200_000.0);

        // 3. POS Sale of 2 units @ 2,000,000 + 10% VAT -> Subtotal 4M, VAT 400k, Total 4.4M, COGS 2.4M, Gross Profit 1.6M!
        let pos_before = biz.get_account("acc_pos").unwrap().balance;
        let sale = biz.create_business_invoice(
            CreateBusinessInvoiceInput {
                kind: "sale".into(),
                party_id: Some("pty_c2".into()),
                party_name: None,
                items: vec![BusinessInvoiceItem {
                    product_id: Some(prod.id.clone()),
                    sku: None,
                    name: prod.name.clone(),
                    unit: "عدد".into(),
                    quantity: 2.0,
                    unit_price: 2_000_000.0,
                    cost_price: 0.0,
                    discount: 0.0,
                    vat_exempt: false,
                    line_total: 0.0,
                    line_cogs: 0.0,
                }],
                discount: 0.0,
                vat_percent: Some(10.0),
                paid_amount: None, // POS full payment
                payment_method: "pos_card".into(),
                account_id: Some("acc_pos".into()),
                issue_date: None,
                due_date: None,
                notes: None,
            },
            &human,
        ).unwrap();
        assert_eq!(sale.subtotal, 4_000_000.0);
        assert_eq!(sale.vat_amount, 400_000.0);
        assert_eq!(sale.total, 4_400_000.0);
        assert_eq!(sale.cogs_total, 2_400_000.0);
        assert_eq!(sale.gross_profit, 1_600_000.0);
        assert_eq!(biz.get_account("acc_pos").unwrap().balance, pos_before + 4_400_000.0);
        let prod_after_sale = biz.list_products(Some("999000111"), false).unwrap().pop().unwrap();
        assert_eq!(prod_after_sale.stock_qty, 18.0);

        // 4. Double-Entry Trial Balance & Integrity Audit stay 100% balanced after POS + Purchase + WAC!
        let tb = biz.get_trial_balance().unwrap();
        assert!(tb.is_balanced);
        assert_eq!(tb.difference_irt, 0.0);
        let integrity = biz.get_ledger_integrity().unwrap();
        assert!(integrity.overall_ok);
        let pnl = biz.get_income_statement(None, None).unwrap();
        assert!(pnl.net_revenue_irt > 0.0);
        assert!(pnl.cogs_irt > 0.0);
    }

    #[test]
    fn test_v30_nero_corporate_payroll_assets_petty_cash_and_closing() {
        let human = ActorContext::human();
        let corp = LedgerEngine::open_in_memory_for_edition(true, AppEdition::Corporate).unwrap();
        assert_eq!(corp.edition(), AppEdition::Corporate);

        // 1. Seeded Iranian Corporate data sanity
        let summary0 = corp.get_corporate_summary().unwrap();
        assert_eq!(summary0.active_employees_count, 5);
        assert_eq!(summary0.cost_centers_count, 4);
        assert!(summary0.fixed_assets_book_value_irt > 1_000_000_000.0);
        assert!(summary0.petty_cash_total_irt > 30_000_000.0);
        assert_eq!(summary0.pending_petty_vouchers_count, 2);
        assert!(summary0.total_shareholders_capital_irt >= 3_000_000_000.0);

        // 2. Run Iranian Monthly Payroll (posted -> pay) & verify balanced Double-Entry Journal + P&L inclusion!
        let pnl_before = corp.get_income_statement(None, None).unwrap();
        let run = corp.run_monthly_payroll(
            RunPayrollInput {
                jalali_month: None,
                run_date: None,
                account_id: None,
                pay_immediately: false,
                adjustments: vec![],
                notes: Some("لیست حقوق ماه جاری".into()),
            },
            &human,
        ).unwrap();
        assert_eq!(run.employee_count, 5);
        assert_eq!(run.status, "posted");
        assert!(run.total_gross_irt > 180_000_000.0);
        assert!(run.total_employee_insurance_irt > 0.0);
        assert!(run.total_employer_insurance_irt > 0.0);
        assert!(run.total_tax_irt > 0.0);
        assert!(run.total_net_irt < run.total_gross_irt);

        // Accrual P&L MUST now include the payroll expenses (GL 6300 + 6310)!
        let pnl_after_pay = corp.get_income_statement(None, None).unwrap();
        assert!(pnl_after_pay.operating_expenses_irt >= pnl_before.operating_expenses_irt + run.total_company_cost_irt - 10.0);

        // Pay the posted payroll from corporate bank account
        let bank_before = corp.get_account("acc_corp_mellat").unwrap().balance;
        let paid_run = corp.pay_payroll_run(
            &run.id,
            PayPayrollInput { account_id: "acc_corp_mellat".into(), occurred_at: None, notes: None },
            &human,
        ).unwrap();
        assert_eq!(paid_run.status, "paid");
        assert_eq!(corp.get_account("acc_corp_mellat").unwrap().balance, bank_before - run.total_net_irt);

        // 3. Run Monthly Fixed Asset Depreciation & confirm idempotency (second run in same month processes 0)
        let depr1 = corp.run_monthly_depreciation(None, &human).unwrap();
        assert_eq!(depr1.assets_processed, 4);
        assert!(depr1.total_depreciation_irt > 20_000_000.0);
        let depr2 = corp.run_monthly_depreciation(None, &human).unwrap();
        assert_eq!(depr2.assets_processed, 0);

        // 4. Approve pending Petty Cash voucher & replenish fund
        let pcf_before = corp.list_petty_cash_funds().unwrap().into_iter().find(|f| f.id == "pcf_admin").unwrap().current_balance_irt;
        let approved_v = corp.review_petty_cash_voucher("pcv_1", true, &human).unwrap();
        assert_eq!(approved_v.status, "approved");
        assert!(approved_v.journal_entry_id.is_some());
        let pcf_after = corp.list_petty_cash_funds().unwrap().into_iter().find(|f| f.id == "pcf_admin").unwrap().current_balance_irt;
        assert_eq!(pcf_after, pcf_before - 3_200_000.0);

        corp.replenish_petty_cash(
            "pcf_admin",
            ReplenishPettyCashInput {
                source_account_id: "acc_corp_saman".into(),
                amount_irt: 5_000_000.0,
                occurred_at: None,
                notes: Some("شارژ ماهانه تنخواه".into()),
            },
            &human,
        ).unwrap();
        let pcf_repl = corp.list_petty_cash_funds().unwrap().into_iter().find(|f| f.id == "pcf_admin").unwrap().current_balance_irt;
        assert_eq!(pcf_repl, pcf_after + 5_000_000.0);

        // 5. Quarterly Tax/VAT Report, CSV Export & Cash Flow Statement
        let qtax = corp.get_quarterly_tax_report(None, None).unwrap();
        assert!(qtax.total_sales_vat_irt > 0.0);
        assert!(qtax.payroll_tax_withheld_irt > 0.0);
        let qcsv = corp.export_quarterly_tax_csv(None, None).unwrap();
        assert!(qcsv.contains("پرداخت الکترونیک سپهر"));
        let cf = corp.get_cash_flow_statement(None, None).unwrap();
        assert!(cf.ending_cash_and_banks_irt > 0.0);

        // 6. Trial Balance, Balance Sheet & Ledger Integrity Audit stay 100% balanced!
        let tb = corp.get_trial_balance().unwrap();
        assert!(tb.is_balanced);
        assert!(tb.difference_irt < 1.0);
        let bs = corp.get_balance_sheet().unwrap();
        assert!(bs.equation_balanced);
        assert!(bs.fixed_assets_net_irt > 0.0);
        assert!(bs.petty_cash_irt > 0.0);
        let integrity = corp.get_ledger_integrity().unwrap();
        assert!(integrity.overall_ok);

        // 7. Full JSON Backup -> Wipe -> Restore roundtrip preserves Corporate data + Journals!
        let snap = corp.export_snapshot_json().unwrap();
        let orig_journals = corp.list_journal_entries(500).unwrap().len();
        corp.reset_workspace_preset("empty", Some("corporate"), &human).unwrap();
        assert_eq!(corp.list_employees(true).unwrap().len(), 0);
        let restored = corp.restore_snapshot_json(snap, &human).unwrap();
        assert_eq!(restored["ok"], true);
        assert_eq!(corp.list_employees(true).unwrap().len(), 5);
        assert_eq!(corp.list_payroll_runs().unwrap().len(), 1);
        assert_eq!(corp.list_fixed_assets().unwrap().len(), 4);
        assert_eq!(corp.list_journal_entries(500).unwrap().len(), orig_journals);

        // 8. Close Fiscal Year posts closing entry to 3200 & activates fiscal lock!
        let closing = corp.close_fiscal_year(
            CloseFiscalYearInput {
                fiscal_year_label: "سال مالی ۱۴۰۵".into(),
                closing_date: None,
                from_date: None,
                lock_period: true,
                allocate_legal_reserve: true,
                notes: Some("بستن حساب‌های موقت پایان دوره".into()),
            },
            &human,
        ).unwrap();
        assert!(closing.journal_entry_id.is_some());
        assert!(corp.get_settings().unwrap().fiscal_lock_date.is_some());
        assert!(corp.get_trial_balance().unwrap().is_balanced);
    }

    #[test]
    fn test_v31_iranian_accounting_standards_43_and_period_end() {
        let human = ActorContext::human();
        // 1. Corporate Edition — Full 44 Official Iranian National Accounting Standards (audit.org.ir)!
        let corp = LedgerEngine::open_in_memory_for_edition(true, AppEdition::Corporate).unwrap();
        let rep0 = corp.get_iranian_standards_compliance().unwrap();
        assert_eq!(rep0.total_official_standards, 44);
        assert_eq!(rep0.standards.len(), 44);
        assert_eq!(rep0.superseded_count, 9); // #3,#6,#7,#9,#14,#19,#21,#23,#29 officially superseded/merged!
        assert!(rep0.standards.iter().find(|s| s.number == 7).unwrap().title_fa.contains("تحقیق و توسعه"));
        assert!(rep0.standards.iter().find(|s| s.number == 13).unwrap().title_fa.contains("تأمین مالی"));
        assert!(rep0.standards.iter().find(|s| s.number == 38).unwrap().title_fa.contains("ترکیب‌های تجاری"));
        assert!(rep0.standards.iter().find(|s| s.number == 39).unwrap().title_fa.contains("تلفیقی"));
        assert!(rep0.standards.iter().find(|s| s.number == 44).unwrap().title_fa.contains("اجاره"));

        // 1b. Standard 44 (IFRS 16 — Leases, effective 1405): Present Value ROU Asset (1550) & Lease Liability (2320)
        let lease = corp.recognize_lease_rou_asset(
            RecognizeLeaseInput {
                title: "اجاره ۲ساله دفتر مرکزی ونک".into(),
                monthly_rent_irt: 60_000_000.0,
                term_months: 24,
                annual_discount_rate_pct: 24.0,
                start_date: None,
                cost_center_id: Some("cc_admin".into()),
            },
            &human,
        ).unwrap();
        assert!(lease.present_value_irt > 1_000_000_000.0 && lease.present_value_irt < 1_440_000_000.0);
        assert!(corp.get_trial_balance().unwrap().is_balanced);

        // 2. Standard 43 (IFRS 15) — Contract Advance (GL 2160) -> Satisfy Performance Obligation -> Revenue (GL 4100)
        let contract = corp.create_revenue_contract(
            CreateRevenueContractInput {
                contract_number: Some("CNT-STD43-TEST".into()),
                party_id: None,
                customer_name: "شرکت فولاد ایران".into(),
                title: "توسعه سامانه یکپارچه مالی".into(),
                start_date: None,
                end_date: None,
                initial_advance_irt: 100_000_000.0,
                account_id: Some("acc_corp_saman".into()),
                obligations: vec![
                    CreateContractObligationInput {
                        title: "تحویل نسخه ۱".into(),
                        allocated_price_irt: 100_000_000.0,
                        satisfaction_method: "point_in_time".into(),
                    },
                    CreateContractObligationInput {
                        title: "پشتیبانی".into(),
                        allocated_price_irt: 50_000_000.0,
                        satisfaction_method: "over_time".into(),
                    },
                ],
                notes: None,
            },
            &human,
        ).unwrap();
        assert!((contract.deferred_liability_irt - 100_000_000.0).abs() < 1.0);
        let bs_adv = corp.get_balance_sheet().unwrap();
        assert!(bs_adv.contract_liabilities_irt >= 100_000_000.0);
        assert!(bs_adv.current_assets_irt > 0.0 && bs_adv.non_current_assets_irt > 0.0);

        let updated_c = corp.satisfy_contract_obligation(
            &contract.obligations[0].id,
            SatisfyObligationInput {
                progress_percent: 100.0,
                satisfied_date: None,
                cost_center_id: None,
                notes: None,
            },
            &human,
        ).unwrap();
        assert!((updated_c.recognized_revenue_irt - 100_000_000.0).abs() < 1.0);
        assert!(updated_c.deferred_liability_irt < 1.0);

        // 3. Standard 33 — Employee Severance Reserve Accrual (Dr 6320 / Cr 2310)
        let sev = corp.post_severance_accrual(None, &human).unwrap();
        assert!(sev.target_reserve_irt > 0.0);
        assert!(sev.adjustment_posted_irt > 0.0);
        assert!(sev.journal_entry_id.is_some());
        let bs_sev = corp.get_balance_sheet().unwrap();
        assert!(bs_sev.non_current_liabilities_irt >= sev.target_reserve_irt - 1.0);

        // 4. Standard 16 — FX Revaluation (adjust USDT rate then run revaluation -> Dr 1110 / Cr 4310)
        corp.upsert_exchange_rate("USDT", 95_000.0, "manual", &human).unwrap();
        let fx = corp.run_fx_revaluation(None, &human).unwrap();
        assert!(fx.accounts_revalued >= 1);
        assert!(fx.journal_entry_id.is_some());

        // 5. Standard 35 — Corporate Income Tax Provision (25% Art. 105)
        let tax = corp.post_corporate_tax_provision(None, None, Some(25.0), &human).unwrap();
        if tax.taxable_profit_irt > 0.0 {
            assert!(tax.target_provision_irt > 0.0);
        }

        // 6. Standard 30 (EPS) & Commercial Code Art. 140 (5% Legal Reserve -> GL 3150 on Fiscal Close)
        let pnl = corp.get_income_statement(Some("2000-01-01"), None).unwrap();
        assert!(pnl.eps_irt.is_some());
        let closing = corp.close_fiscal_year(
            CloseFiscalYearInput {
                fiscal_year_label: "سال مالی ۱۴۰۵ — استاندارد".into(),
                closing_date: None,
                from_date: None,
                lock_period: true,
                allocate_legal_reserve: true,
                notes: None,
            },
            &human,
        ).unwrap();
        if closing.net_profit_irt > 0.0 {
            assert!(closing.legal_reserve_irt > 0.0);
        }
        assert!(corp.get_trial_balance().unwrap().is_balanced);
        assert!(corp.get_balance_sheet().unwrap().equation_balanced);

        // 7. Business Edition — Standard 8 LCNRV Write-Down + Clean Scoped Standards (no corporate bloat!)
        let biz = LedgerEngine::open_in_memory_for_edition(true, AppEdition::Business).unwrap();
        let biz_rep = biz.get_iranian_standards_compliance().unwrap();
        assert!(biz_rep.standards.len() <= 12, "Business should only show focused commercial standards!");
        // Create a product where sell_price (NRV) < buy_price (Cost) to test Standard 8 LCNRV
        let prod = biz.create_product(
            CreateProductInput {
                sku: Some("LCNRV-01".into()),
                barcode: None,
                name: "کالای آزمون کاهش ارزش".into(),
                category: "دیجیتال".into(),
                unit: "عدد".into(),
                buy_price: 5_000_000.0,
                sell_price: 4_200_000.0,
                stock_qty: 10.0,
                min_stock_alert: 2.0,
                vat_exempt: false,
                is_service: false,
                notes: None,
            },
            &human,
        ).unwrap();
        assert_eq!(prod.sku, "LCNRV-01");
        let lcnrv = biz.post_inventory_lcnrv_adjustment(None, &human).unwrap();
        assert!((lcnrv.target_reserve_irt - 8_000_000.0).abs() < 1.0);
        assert!(lcnrv.journal_entry_id.is_some());
        assert!(biz.get_trial_balance().unwrap().is_balanced);
        assert!(biz.get_balance_sheet().unwrap().inventory_nrv_reserve_irt >= 7_999_999.0);
    }

    #[test]
    fn test_auto_rules_override_sms_and_nlp_deterministically() {
        let human = ActorContext::human();
        let eng = LedgerEngine::open_in_memory_for_edition(true, AppEdition::Personal).unwrap();
        let acc = eng.list_accounts(false).unwrap().into_iter().next().unwrap();
        let cat = eng
            .list_categories(Some("expense"))
            .unwrap()
            .into_iter()
            .last()
            .unwrap();

        let rule = eng
            .upsert_auto_rule(
                UpsertAutoRuleInput {
                    pattern: "باشگاه انقلاب".into(),
                    match_kind: "contains".into(),
                    target_kind: Some("expense".into()),
                    category_id: Some(cat.id.clone()),
                    account_id: Some(acc.id.clone()),
                    clean_title: Some("شهریه باشگاه انقلاب".into()),
                },
                &human,
            )
            .unwrap();
        assert_eq!(rule.pattern, "باشگاه انقلاب");

        let parsed_nlp = eng.parse_persian("۸۵۰ هزار تومان باشگاه انقلاب").unwrap();
        assert_eq!(parsed_nlp.matched_category_id.as_deref(), Some(cat.id.as_str()));
        assert_eq!(parsed_nlp.title, "شهریه باشگاه انقلاب");

        let parsed_sms = eng
            .parse_bank_sms_bulk("بلوبانک\nخرید 850,000 تومان از باشگاه انقلاب\n1405/09/26")
            .unwrap();
        assert_eq!(parsed_sms.len(), 1);
        assert_eq!(parsed_sms[0].matched_category_id.as_deref(), Some(cat.id.as_str()));
        assert_eq!(parsed_sms[0].title, "شهریه باشگاه انقلاب");
        assert!(eng.list_auto_rules().unwrap()[0].hit_count >= 1);

        eng.delete_auto_rule(&rule.id, &human).unwrap();
        assert!(eng.list_auto_rules().unwrap().is_empty());
    }
}
