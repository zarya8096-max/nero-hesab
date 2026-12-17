use crate::accounting::post_journal_entry_conn;
use crate::engine::LedgerEngine;
use crate::error::{CoreError, CoreResult};
use crate::jalali::{iso_to_jalali_str, jalali_month_bounds, today_iso, today_jalali};
use crate::models::*;
use chrono::Utc;
use rusqlite::params;
use serde_json::{json, Value};
use std::collections::HashMap;
use uuid::Uuid;

impl LedgerEngine {
    // =========================================================================
    // PRODUCTS & INVENTORY (انبارداری، کالاها، بارکد، میانگین موزون و کاردکس)
    // =========================================================================

    pub fn list_products(&self, query: Option<&str>, low_stock_only: bool) -> CoreResult<Vec<Product>> {
        let conn = self.lock_conn()?;
        let mut stmt = conn.prepare(
            "SELECT id, sku, barcode, name, category, unit, buy_price, avg_cost, sell_price, stock_qty, min_stock_alert, vat_exempt, is_service, is_active, notes, created_at, updated_at
             FROM products WHERE is_active = 1 ORDER BY name ASC",
        )?;
        let q = query.map(|s| s.trim().to_lowercase()).filter(|s| !s.is_empty());
        let rows = stmt
            .query_map([], |r| {
                let buy_price: f64 = r.get(6)?;
                let avg_cost: f64 = r.get(7)?;
                let sell_price: f64 = r.get(8)?;
                let stock_qty: f64 = r.get(9)?;
                let min_stock: f64 = r.get(10)?;
                let is_service = r.get::<_, i32>(12)? != 0;
                let cost_ref = if avg_cost > 0.0 { avg_cost } else { buy_price };
                let profit_per_unit = round_money(sell_price - cost_ref, "IRT");
                let margin_percent = if sell_price > 0.0 {
                    ((profit_per_unit / sell_price) * 1000.0).round() / 10.0
                } else {
                    0.0
                };
                Ok(Product {
                    id: r.get(0)?,
                    sku: r.get(1)?,
                    barcode: r.get(2)?,
                    name: r.get(3)?,
                    category: r.get(4)?,
                    unit: r.get(5)?,
                    buy_price,
                    avg_cost,
                    sell_price,
                    profit_per_unit,
                    margin_percent,
                    stock_qty,
                    min_stock_alert: min_stock,
                    is_low_stock: !is_service && stock_qty <= min_stock,
                    stock_value_cost: if is_service { 0.0 } else { round_money(stock_qty.max(0.0) * cost_ref, "IRT") },
                    vat_exempt: r.get::<_, i32>(11)? != 0,
                    is_service,
                    is_active: r.get::<_, i32>(13)? != 0,
                    notes: r.get(14)?,
                    created_at: r.get(15)?,
                    updated_at: r.get(16)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;

        Ok(rows
            .into_iter()
            .filter(|p| {
                if low_stock_only && !p.is_low_stock {
                    return false;
                }
                if let Some(ref qq) = q {
                    return p.name.to_lowercase().contains(qq)
                        || p.sku.to_lowercase().contains(qq)
                        || p.barcode.as_deref().unwrap_or("").to_lowercase().contains(qq)
                        || p.category.to_lowercase().contains(qq);
                }
                true
            })
            .collect())
    }

    pub fn create_product(&self, input: CreateProductInput, actor: &ActorContext) -> CoreResult<Product> {
        if input.name.trim().is_empty() || input.sell_price < 0.0 {
            return Err(CoreError::Validation("نام کالا و قیمت فروش معتبر الزامی است".into()));
        }
        let id = format!("prd_{}", &Uuid::new_v4().simple().to_string()[..10]);
        let sku = input
            .sku
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| format!("SKU-{}", &id[4..10].to_uppercase()));
        let buy_price = round_money(input.buy_price.max(0.0), "IRT");
        let sell_price = round_money(input.sell_price.max(0.0), "IRT");
        let stock_qty = if input.is_service { 0.0 } else { input.stock_qty.max(0.0) };
        let now = Utc::now().to_rfc3339();
        let today = today_iso();

        {
            let mut conn = self.lock_conn()?;
            let tx = conn.transaction()?;
            tx.execute(
                "INSERT INTO products (id, sku, barcode, name, category, unit, buy_price, avg_cost, sell_price, stock_qty, min_stock_alert, vat_exempt, is_service, is_active, notes, created_at, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, 1, ?14, ?15, ?16)",
                params![
                    id,
                    sku.trim(),
                    input.barcode.filter(|s| !s.trim().is_empty()),
                    input.name.trim(),
                    input.category.trim(),
                    input.unit.trim(),
                    buy_price,
                    buy_price,
                    sell_price,
                    stock_qty,
                    input.min_stock_alert.max(0.0),
                    input.vat_exempt as i32,
                    input.is_service as i32,
                    input.notes,
                    now,
                    now
                ],
            )?;

            if !input.is_service && stock_qty > 0.0 {
                let mid = format!("smv_{}", &Uuid::new_v4().simple().to_string()[..10]);
                tx.execute(
                    "INSERT INTO stock_movements (id, product_id, kind, qty_delta, unit_cost, balance_after, ref_type, ref_id, notes, occurred_at, created_at)
                     VALUES (?1, ?2, 'opening', ?3, ?4, ?5, 'product', ?2, 'موجودی اول دوره', ?6, ?7)",
                    params![mid, id, stock_qty, buy_price, stock_qty, today, now],
                )?;
                let opening_val = round_money(stock_qty * buy_price, "IRT");
                if opening_val > 0.0 {
                    let _ = post_journal_entry_conn(
                        &tx,
                        &today,
                        &format!("موجودی اول دوره کالا: {}", input.name.trim()),
                        "opening",
                        Some(&id),
                        &actor.actor_name,
                        vec![
                            CreateJournalLineInput {
                                gl_code: "1300".into(),
                                account_id: None,
                                party_id: None,
                                cost_center_id: None,
                                description: format!("موجودی اول دوره {}", input.name.trim()),
                                debit_irt: opening_val,
                                credit_irt: 0.0,
                            },
                            CreateJournalLineInput {
                                gl_code: "3100".into(),
                                account_id: None,
                                party_id: None,
                                cost_center_id: None,
                                description: "سرمایه اول دوره انبار".into(),
                                debit_irt: 0.0,
                                credit_irt: opening_val,
                            },
                        ],
                    );
                }
            }

            Self::write_audit_pub(
                &tx,
                actor,
                "product.created",
                "product",
                Some(&id),
                &format!("تعریف کالا/خدمت «{}» ({})", input.name.trim(), sku.trim()),
                None,
            )?;
            tx.commit()?;
        }

        let created = self
            .list_products(None, false)?
            .into_iter()
            .find(|p| p.id == id)
            .ok_or_else(|| CoreError::NotFound(id))?;
        self.emit("product.created", format!("کالا «{}» ثبت شد", created.name), &actor.actor_name, json!(created));
        Ok(created)
    }

    pub fn update_product(&self, id: &str, input: UpdateProductInput, actor: &ActorContext) -> CoreResult<Product> {
        let existing = self
            .list_products(None, false)?
            .into_iter()
            .find(|p| p.id == id)
            .ok_or_else(|| CoreError::NotFound("کالا یافت نشد".into()))?;
        let now = Utc::now().to_rfc3339();
        let sku = input.sku.unwrap_or(existing.sku);
        let barcode = input.barcode.or(existing.barcode);
        let name = input.name.unwrap_or(existing.name);
        let category = input.category.unwrap_or(existing.category);
        let unit = input.unit.unwrap_or(existing.unit);
        let buy_price = round_money(input.buy_price.unwrap_or(existing.buy_price).max(0.0), "IRT");
        let avg_cost = if existing.avg_cost <= 0.0 { buy_price } else { existing.avg_cost };
        let sell_price = round_money(input.sell_price.unwrap_or(existing.sell_price).max(0.0), "IRT");
        let min_stock = input.min_stock_alert.unwrap_or(existing.min_stock_alert).max(0.0);
        let vat_exempt = input.vat_exempt.unwrap_or(existing.vat_exempt);
        let is_service = input.is_service.unwrap_or(existing.is_service);
        let is_active = input.is_active.unwrap_or(existing.is_active);
        let notes = input.notes.or(existing.notes);

        {
            let conn = self.lock_conn()?;
            conn.execute(
                "UPDATE products SET sku=?1, barcode=?2, name=?3, category=?4, unit=?5, buy_price=?6, avg_cost=?7, sell_price=?8, min_stock_alert=?9, vat_exempt=?10, is_service=?11, is_active=?12, notes=?13, updated_at=?14 WHERE id=?15",
                params![
                    sku.trim(),
                    barcode,
                    name.trim(),
                    category.trim(),
                    unit.trim(),
                    buy_price,
                    avg_cost,
                    sell_price,
                    min_stock,
                    vat_exempt as i32,
                    is_service as i32,
                    is_active as i32,
                    notes,
                    now,
                    id
                ],
            )?;
            Self::write_audit_pub(&conn, actor, "product.updated", "product", Some(id), &format!("ویرایش کالا «{}»", name.trim()), None)?;
        }

        let updated = self
            .list_products(None, false)?
            .into_iter()
            .find(|p| p.id == id)
            .ok_or_else(|| CoreError::NotFound(id.into()))?;
        self.emit("product.updated", format!("کالا «{}» ویرایش شد", updated.name), &actor.actor_name, json!(updated));
        Ok(updated)
    }

    pub fn delete_product(&self, id: &str, actor: &ActorContext) -> CoreResult<()> {
        {
            let conn = self.lock_conn()?;
            conn.execute("UPDATE products SET is_active = 0 WHERE id = ?1", params![id])?;
            Self::write_audit_pub(&conn, actor, "product.deleted", "product", Some(id), "آرشیو / حذف کالا از انبار", None)?;
        }
        self.emit("product.deleted", "کالا از انبار آرشیو شد", &actor.actor_name, json!({ "id": id }));
        Ok(())
    }

    pub fn adjust_stock(&self, input: AdjustStockInput, actor: &ActorContext) -> CoreResult<StockMovement> {
        if input.qty_delta.abs() < 0.0001 {
            return Err(CoreError::Validation("مقدار تغییر موجودی نمی‌تواند صفر باشد".into()));
        }
        let occ = Self::resolve_date_pub(input.occurred_at.as_deref());
        self.ensure_period_unlocked(&occ)?;
        let prod = self
            .list_products(None, false)?
            .into_iter()
            .find(|p| p.id == input.product_id)
            .ok_or_else(|| CoreError::NotFound("کالا یافت نشد".into()))?;
        if prod.is_service {
            return Err(CoreError::Validation("خدمات نیاز به موجودی انبار ندارند".into()));
        }

        let new_qty = (prod.stock_qty + input.qty_delta).max(0.0);
        let unit_cost = round_money(input.unit_cost.unwrap_or(if prod.avg_cost > 0.0 { prod.avg_cost } else { prod.buy_price }), "IRT");
        // Weighted average cost update on positive stock-in
        let new_avg_cost = if input.qty_delta > 0.0 && new_qty > 0.0 {
            round_money(((prod.stock_qty.max(0.0) * prod.avg_cost) + (input.qty_delta * unit_cost)) / new_qty, "IRT")
        } else {
            prod.avg_cost
        };
        let mid = format!("smv_{}", &Uuid::new_v4().simple().to_string()[..10]);
        let now = Utc::now().to_rfc3339();

        {
            let mut conn = self.lock_conn()?;
            let tx = conn.transaction()?;
            tx.execute(
                "UPDATE products SET stock_qty = ?1, avg_cost = ?2, updated_at = ?3 WHERE id = ?4",
                params![new_qty, new_avg_cost, now, prod.id],
            )?;
            tx.execute(
                "INSERT INTO stock_movements (id, product_id, kind, qty_delta, unit_cost, balance_after, ref_type, ref_id, notes, occurred_at, created_at)
                 VALUES (?1, ?2, 'adjustment', ?3, ?4, ?5, 'adjustment', ?1, ?6, ?7, ?8)",
                params![mid, prod.id, input.qty_delta, unit_cost, new_qty, input.notes, occ, now],
            )?;
            let val = round_money(input.qty_delta.abs() * unit_cost, "IRT");
            if val > 0.0 {
                let (dr, cr, desc) = if input.qty_delta > 0.0 {
                    ("1300", "3100", format!("افزایش تعدیل انبارگردانی: {}", prod.name))
                } else {
                    ("6100", "1300", format!("کسر ضایعات / تعدیل انبار: {}", prod.name))
                };
                let _ = post_journal_entry_conn(
                    &tx,
                    &occ,
                    &desc,
                    "adjustment",
                    Some(&mid),
                    &actor.actor_name,
                    vec![
                        CreateJournalLineInput { gl_code: dr.into(), account_id: None, party_id: None, cost_center_id: None, description: desc.clone(), debit_irt: val, credit_irt: 0.0 },
                        CreateJournalLineInput { gl_code: cr.into(), account_id: None, party_id: None, cost_center_id: None, description: desc.clone(), debit_irt: 0.0, credit_irt: val },
                    ],
                );
            }
            Self::write_audit_pub(&tx, actor, "stock.adjusted", "product", Some(&prod.id), &format!("تعدیل موجودی «{}» ({:+.1})", prod.name, input.qty_delta), None)?;
            tx.commit()?;
        }

        let mv = StockMovement {
            id: mid,
            product_id: prod.id,
            product_name: prod.name.clone(),
            kind: "adjustment".into(),
            qty_delta: input.qty_delta,
            unit_cost,
            balance_after: new_qty,
            ref_type: Some("adjustment".into()),
            ref_id: None,
            notes: input.notes,
            jalali_date: iso_to_jalali_str(&occ),
            occurred_at: occ,
            created_at: now,
        };
        self.emit("stock.adjusted", format!("تعدیل موجودی «{}» ثبت شد", prod.name), &actor.actor_name, json!(mv));
        Ok(mv)
    }

    pub fn list_stock_movements(&self, product_id: Option<&str>, limit: i64) -> CoreResult<Vec<StockMovement>> {
        let conn = self.lock_conn()?;
        let lim = limit.clamp(1, 100_000);
        let sql = if product_id.is_some() {
            "SELECT m.id, m.product_id, p.name, m.kind, m.qty_delta, m.unit_cost, m.balance_after, m.ref_type, m.ref_id, m.notes, m.occurred_at, m.created_at
             FROM stock_movements m JOIN products p ON p.id = m.product_id
             WHERE m.product_id = ?1 ORDER BY m.occurred_at DESC, m.created_at DESC LIMIT ?2"
        } else {
            "SELECT m.id, m.product_id, p.name, m.kind, m.qty_delta, m.unit_cost, m.balance_after, m.ref_type, m.ref_id, m.notes, m.occurred_at, m.created_at
             FROM stock_movements m JOIN products p ON p.id = m.product_id
             ORDER BY m.occurred_at DESC, m.created_at DESC LIMIT ?1"
        };
        let mut stmt = conn.prepare(sql)?;
        let map_row = |r: &rusqlite::Row<'_>| -> rusqlite::Result<StockMovement> {
            let occ: String = r.get(10)?;
            Ok(StockMovement {
                id: r.get(0)?,
                product_id: r.get(1)?,
                product_name: r.get(2)?,
                kind: r.get(3)?,
                qty_delta: r.get(4)?,
                unit_cost: r.get(5)?,
                balance_after: r.get(6)?,
                ref_type: r.get(7)?,
                ref_id: r.get(8)?,
                notes: r.get(9)?,
                jalali_date: iso_to_jalali_str(&occ),
                occurred_at: occ,
                created_at: r.get(11)?,
            })
        };
        let rows = if let Some(pid) = product_id {
            stmt.query_map(params![pid, lim], map_row)?.collect::<Result<Vec<_>, _>>()?
        } else {
            stmt.query_map(params![lim], map_row)?.collect::<Result<Vec<_>, _>>()?
        };
        Ok(rows)
    }

    // =========================================================================
    // BUSINESS PARTIES (مشتریان و تأمین‌کنندگان — دفتر اشخاص)
    // =========================================================================

    pub fn list_parties(&self, kind: Option<&str>) -> CoreResult<Vec<Party>> {
        let conn = self.lock_conn()?;
        let mut stmt = conn.prepare(
            "SELECT id, kind, name, company, phone, national_id, economic_code, address, credit_limit_irt, balance_irt, notes, created_at
             FROM parties ORDER BY ABS(balance_irt) DESC, name ASC",
        )?;
        let rows = stmt
            .query_map([], |r| {
                Ok(Party {
                    id: r.get(0)?,
                    kind: r.get(1)?,
                    name: r.get(2)?,
                    company: r.get(3)?,
                    phone: r.get(4)?,
                    national_id: r.get(5)?,
                    economic_code: r.get(6)?,
                    address: r.get(7)?,
                    credit_limit_irt: r.get(8)?,
                    balance_irt: r.get(9)?,
                    notes: r.get(10)?,
                    created_at: r.get(11)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(match kind {
            Some("customer") => rows.into_iter().filter(|p| p.kind == "customer" || p.kind == "both").collect(),
            Some("supplier") => rows.into_iter().filter(|p| p.kind == "supplier" || p.kind == "both").collect(),
            _ => rows,
        })
    }

    pub fn create_party(&self, input: CreatePartyInput, actor: &ActorContext) -> CoreResult<Party> {
        if input.name.trim().is_empty() {
            return Err(CoreError::Validation("نام طرف حساب الزامی است".into()));
        }
        let id = format!("pty_{}", &Uuid::new_v4().simple().to_string()[..10]);
        let kind = match input.kind.as_str() {
            "supplier" | "both" => input.kind.clone(),
            _ => "customer".to_string(),
        };
        let bal = round_money(input.opening_balance_irt, "IRT");
        let now = Utc::now().to_rfc3339();
        {
            let conn = self.lock_conn()?;
            conn.execute(
                "INSERT INTO parties (id, kind, name, company, phone, national_id, economic_code, address, credit_limit_irt, balance_irt, notes, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
                params![
                    id,
                    kind,
                    input.name.trim(),
                    input.company,
                    input.phone,
                    input.national_id,
                    input.economic_code,
                    input.address,
                    round_money(input.credit_limit_irt.max(0.0), "IRT"),
                    bal,
                    input.notes,
                    now
                ],
            )?;
            Self::write_audit_pub(&conn, actor, "party.created", "party", Some(&id), &format!("ثبت طرف حساب «{}»", input.name.trim()), None)?;
        }
        let created = self
            .list_parties(None)?
            .into_iter()
            .find(|p| p.id == id)
            .ok_or_else(|| CoreError::NotFound(id))?;
        self.emit("party.created", format!("طرف حساب «{}» ثبت شد", created.name), &actor.actor_name, json!(created));
        Ok(created)
    }

    pub fn delete_party(&self, id: &str, actor: &ActorContext) -> CoreResult<()> {
        {
            let conn = self.lock_conn()?;
            conn.execute("UPDATE business_invoices SET party_id = NULL WHERE party_id = ?1", params![id])?;
            conn.execute("DELETE FROM parties WHERE id = ?1", params![id])?;
            Self::write_audit_pub(&conn, actor, "party.deleted", "party", Some(id), "حذف طرف حساب", None)?;
        }
        self.emit("party.deleted", "طرف حساب حذف شد", &actor.actor_name, json!({ "id": id }));
        Ok(())
    }

    pub fn settle_party_balance(
        &self,
        party_id: &str,
        input: SettlePartyInput,
        actor: &ActorContext,
    ) -> CoreResult<Value> {
        let amt = round_money(input.amount_irt, "IRT");
        if amt <= 0.0 {
            return Err(CoreError::Validation("مبلغ تسویه باید بزرگ‌تر از صفر باشد".into()));
        }
        let occ = Self::resolve_date_pub(input.occurred_at.as_deref());
        self.ensure_period_unlocked(&occ)?;
        let party = self
            .list_parties(None)?
            .into_iter()
            .find(|p| p.id == party_id)
            .ok_or_else(|| CoreError::NotFound("طرف حساب یافت نشد".into()))?;
        let is_receive = input.direction != "pay";

        let tx_amount = self.convert_to_account_currency(amt, "IRT", &input.account_id)?;
        let tx = self.create_transaction(
            CreateTransactionInput {
                kind: if is_receive { "income".into() } else { "expense".into() },
                amount: tx_amount,
                account_id: input.account_id.clone(),
                category_id: Some(if is_receive { "cat_inc_other".into() } else { "cat_exp_other".into() }),
                project_id: None,
                client_id: None,
                invoice_id: None,
                debt_id: None,
                cost_center_id: None,
                title: if is_receive {
                    format!("دریافت وجه از مشتری: {}", party.name)
                } else {
                    format!("پرداخت وجه به تأمین‌کننده: {}", party.name)
                },
                notes: Some(format!(
                    "{} __biz_inv__",
                    input.notes.as_deref().unwrap_or("تسویه حساب طرف حساب")
                )),
                tags: vec!["تسویه اشخاص".into()],
                occurred_at: Some(occ.clone()),
                idempotency_key: None,
            },
            actor,
        )?;

        let new_bal = if is_receive {
            round_money(party.balance_irt - amt, "IRT")
        } else {
            round_money(party.balance_irt + amt, "IRT")
        };

        {
            let mut conn = self.lock_conn()?;
            let dbtx = conn.transaction()?;
            dbtx.execute("UPDATE parties SET balance_irt = ?1 WHERE id = ?2", params![new_bal, party.id])?;
            let (dr, cr, desc) = if is_receive {
                ("1010", "1200", format!("وصول طلب از {}", party.name))
            } else {
                ("2100", "1010", format!("پرداخت بدهی به {}", party.name))
            };
            let _ = post_journal_entry_conn(
                &dbtx,
                &occ,
                &desc,
                "party_settlement",
                Some(&party.id),
                &actor.actor_name,
                vec![
                    CreateJournalLineInput { gl_code: dr.into(), account_id: if is_receive { Some(input.account_id.clone()) } else { None }, party_id: Some(party.id.clone()), cost_center_id: None, description: desc.clone(), debit_irt: amt, credit_irt: 0.0 },
                    CreateJournalLineInput { gl_code: cr.into(), account_id: if !is_receive { Some(input.account_id.clone()) } else { None }, party_id: Some(party.id.clone()), cost_center_id: None, description: desc.clone(), debit_irt: 0.0, credit_irt: amt },
                ],
            );
            dbtx.commit()?;
        }

        let updated = self.list_parties(None)?.into_iter().find(|p| p.id == party.id).ok_or_else(|| CoreError::NotFound(party.id))?;
        self.emit("party.settled", format!("تسویه حساب {} انجام شد", updated.name), &actor.actor_name, json!({ "party": updated, "transaction": tx }));
        Ok(json!({ "party": updated, "transaction": tx }))
    }

    // =========================================================================
    // COMMERCIAL SALES / POS / PURCHASE / RETURN INVOICES (ATOMIC ERP ENGINE!)
    // =========================================================================

    pub fn list_business_invoices(&self, kind: Option<&str>, limit: i64) -> CoreResult<Vec<BusinessInvoice>> {
        let conn = self.lock_conn()?;
        let lim = limit.clamp(1, 100_000);
        let sql = if kind.is_some() {
            "SELECT i.id, i.invoice_number, i.kind, i.party_id, i.party_name, i.items_json, i.subtotal, i.discount, i.vat_percent, i.vat_amount, i.total, i.paid_amount, i.cogs_total, i.gross_profit, i.payment_method, i.account_id, a.name, i.status, i.issue_date, i.due_date, i.notes, i.created_at
             FROM business_invoices i LEFT JOIN accounts a ON a.id = i.account_id
             WHERE i.kind = ?1 ORDER BY i.issue_date DESC, i.created_at DESC LIMIT ?2"
        } else {
            "SELECT i.id, i.invoice_number, i.kind, i.party_id, i.party_name, i.items_json, i.subtotal, i.discount, i.vat_percent, i.vat_amount, i.total, i.paid_amount, i.cogs_total, i.gross_profit, i.payment_method, i.account_id, a.name, i.status, i.issue_date, i.due_date, i.notes, i.created_at
             FROM business_invoices i LEFT JOIN accounts a ON a.id = i.account_id
             ORDER BY i.issue_date DESC, i.created_at DESC LIMIT ?1"
        };
        let mut stmt = conn.prepare(sql)?;
        let map_row = |r: &rusqlite::Row<'_>| -> rusqlite::Result<BusinessInvoice> {
            let items_str: String = r.get(5)?;
            let total: f64 = r.get(10)?;
            let paid: f64 = r.get(11)?;
            let issue: String = r.get(18)?;
            let due: Option<String> = r.get(19)?;
            Ok(BusinessInvoice {
                id: r.get(0)?,
                invoice_number: r.get(1)?,
                kind: r.get(2)?,
                party_id: r.get(3)?,
                party_name: r.get(4)?,
                items: serde_json::from_str(&items_str).unwrap_or_default(),
                subtotal: r.get(6)?,
                discount: r.get(7)?,
                vat_percent: r.get(8)?,
                vat_amount: r.get(9)?,
                total,
                paid_amount: paid,
                remaining_amount: round_money((total - paid).max(0.0), "IRT"),
                cogs_total: r.get(12)?,
                gross_profit: r.get(13)?,
                payment_method: r.get(14)?,
                account_id: r.get(15)?,
                account_name: r.get(16)?,
                status: r.get(17)?,
                jalali_issue_date: iso_to_jalali_str(&issue),
                issue_date: issue,
                jalali_due_date: due.as_deref().map(iso_to_jalali_str),
                due_date: due,
                notes: r.get(20)?,
                created_at: r.get(21)?,
            })
        };
        let rows = if let Some(k) = kind {
            stmt.query_map(params![k, lim], map_row)?.collect::<Result<Vec<_>, _>>()?
        } else {
            stmt.query_map(params![lim], map_row)?.collect::<Result<Vec<_>, _>>()?
        };
        Ok(rows)
    }

    /// Atomically creates a POS/Sales, Purchase, or Return invoice:
    /// updates inventory & Weighted Average Cost, writes stock card, updates bank account, updates party ledger,
    /// AND posts a 100% balanced double-entry accounting journal entry!
    pub fn create_business_invoice(
        &self,
        input: CreateBusinessInvoiceInput,
        actor: &ActorContext,
    ) -> CoreResult<BusinessInvoice> {
        if input.items.is_empty() {
            return Err(CoreError::Validation("فاکتور باید حداقل یک ردیف کالا یا خدمت داشته باشد".into()));
        }
        let kind = match input.kind.as_str() {
            "sale" | "purchase" | "sale_return" | "purchase_return" => input.kind.clone(),
            _ => "sale".to_string(),
        };
        let issue_date = Self::resolve_date_pub(input.issue_date.as_deref());
        self.ensure_period_unlocked(&issue_date)?;
        let due_date = input.due_date.as_deref().map(|d| Self::resolve_date_pub(Some(d)));

        let settings = self.get_settings()?;
        let vat_percent = input.vat_percent.unwrap_or(settings.default_vat_percent).clamp(0.0, 30.0);
        let accounts = self.list_accounts(false)?;
        let account_id = input
            .account_id
            .filter(|id| accounts.iter().any(|a| a.id == *id))
            .or_else(|| accounts.iter().find(|a| a.is_default).or_else(|| accounts.first()).map(|a| a.id.clone()));

        let products_map: HashMap<String, Product> = self
            .list_products(None, false)?
            .into_iter()
            .map(|p| (p.id.clone(), p))
            .collect();

        let party_opt = if let Some(ref pid) = input.party_id {
            self.list_parties(None)?.into_iter().find(|p| p.id == *pid)
        } else {
            None
        };
        let party_name = party_opt
            .as_ref()
            .map(|p| p.name.clone())
            .or_else(|| input.party_name.clone().filter(|s| !s.trim().is_empty()))
            .unwrap_or_else(|| if kind == "purchase" { "تأمین‌کننده نقدی".into() } else { "مشتری رهگذر (نقدی)".into() });

        let mut subtotal = 0.0;
        let mut taxable_base = 0.0;
        let mut cogs_total = 0.0;
        let mut final_items = Vec::with_capacity(input.items.len());

        for mut it in input.items {
            if it.quantity <= 0.0 {
                return Err(CoreError::Validation(format!("تعداد کالای «{}» باید مثبت باشد", it.name)));
            }
            let prod = it.product_id.as_deref().and_then(|pid| products_map.get(pid));
            if let Some(p) = prod {
                if it.name.trim().is_empty() {
                    it.name = p.name.clone();
                }
                if it.sku.is_none() {
                    it.sku = Some(p.sku.clone());
                }
                if it.unit.trim().is_empty() {
                    it.unit = p.unit.clone();
                }
                it.vat_exempt = it.vat_exempt || p.vat_exempt;
                // Snapshot exact Weighted Average Cost at time of sale for true COGS!
                if kind == "sale" || kind == "sale_return" {
                    it.cost_price = if p.avg_cost > 0.0 { p.avg_cost } else { p.buy_price };
                } else {
                    it.cost_price = it.unit_price;
                }
            }
            let gross_line = round_money(it.quantity * it.unit_price, "IRT");
            let line_disc = round_money(it.discount.clamp(0.0, gross_line), "IRT");
            it.line_total = round_money(gross_line - line_disc, "IRT");
            it.line_cogs = if prod.map(|p| p.is_service).unwrap_or(false) {
                0.0
            } else {
                round_money(it.quantity * it.cost_price, "IRT")
            };
            subtotal += it.line_total;
            if !it.vat_exempt {
                taxable_base += it.line_total;
            }
            cogs_total += it.line_cogs;
            final_items.push(it);
        }

        subtotal = round_money(subtotal, "IRT");
        let discount = round_money(input.discount.clamp(0.0, subtotal), "IRT");
        let discount_ratio = if subtotal > 0.0 { (subtotal - discount) / subtotal } else { 1.0 };
        let vat_amount = round_money(taxable_base * discount_ratio * (vat_percent / 100.0), "IRT");
        let total = round_money((subtotal - discount) + vat_amount, "IRT");
        let paid_amount = match input.paid_amount {
            Some(p) => round_money(p.clamp(0.0, total), "IRT"),
            None => {
                if input.payment_method == "credit" { 0.0 } else { total }
            }
        };
        let remaining = round_money((total - paid_amount).max(0.0), "IRT");
        let status = if paid_amount >= total - 0.5 {
            "paid"
        } else if paid_amount > 0.0 {
            "partial"
        } else {
            "unpaid"
        };
        let net_sales = round_money(subtotal - discount, "IRT");
        let gross_profit = if kind == "sale" {
            round_money(net_sales - cogs_total, "IRT")
        } else if kind == "sale_return" {
            round_money(-(net_sales - cogs_total), "IRT")
        } else {
            0.0
        };

        let id = format!("binv_{}", &Uuid::new_v4().simple().to_string()[..10]);
        let j_year = today_jalali().year;
        let prefix = match kind.as_str() {
            "purchase" => "P",
            "sale_return" => "SR",
            "purchase_return" => "PR",
            _ => "S",
        };
        let now = Utc::now().to_rfc3339();
        let items_json = serde_json::to_string(&final_items)?;

        let invoice_number = {
            let mut conn = self.lock_conn()?;
            let seq: i64 = conn.query_row(
                "SELECT COUNT(*) + 1 FROM business_invoices WHERE kind = ?1",
                params![kind],
                |r| r.get(0),
            )?;
            let inv_num = format!("{}-{}-{:04}", prefix, j_year, seq);
            let tx = conn.transaction()?;

            tx.execute(
                "INSERT INTO business_invoices (id, invoice_number, kind, party_id, party_name, items_json, subtotal, discount, vat_percent, vat_amount, total, paid_amount, cogs_total, gross_profit, payment_method, account_id, status, issue_date, due_date, notes, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20, ?21)",
                params![
                    id, inv_num, kind, input.party_id, party_name, items_json, subtotal, discount, vat_percent, vat_amount,
                    total, paid_amount, round_money(cogs_total, "IRT"), gross_profit, input.payment_method, account_id, status,
                    issue_date, due_date, input.notes, now
                ],
            )?;

            // 1. Atomic Stock Update + Weighted Average Cost + Stock Card (کاردکس انبار)
            for it in &final_items {
                if let Some(ref pid) = it.product_id {
                    if let Some(p) = products_map.get(pid) {
                        if !p.is_service {
                            let (delta, mv_kind) = match kind.as_str() {
                                "sale" => (-it.quantity, "out_sale"),
                                "purchase" => (it.quantity, "in_purchase"),
                                "sale_return" => (it.quantity, "return_in"),
                                "purchase_return" => (-it.quantity, "return_out"),
                                _ => (-it.quantity, "out_sale"),
                            };
                            let (cur_qty, cur_avg): (f64, f64) = tx.query_row(
                                "SELECT stock_qty, avg_cost FROM products WHERE id = ?1",
                                params![pid],
                                |r| Ok((r.get(0)?, r.get(1)?)),
                            )?;
                            let next_qty = (cur_qty + delta).max(0.0);
                            let next_avg = if kind == "purchase" && next_qty > 0.0 {
                                round_money(((cur_qty.max(0.0) * cur_avg) + (it.quantity * it.unit_price)) / next_qty, "IRT")
                            } else {
                                cur_avg
                            };
                            let next_buy = if kind == "purchase" { it.unit_price } else { p.buy_price };
                            tx.execute(
                                "UPDATE products SET stock_qty = ?1, avg_cost = ?2, buy_price = ?3, updated_at = ?4 WHERE id = ?5",
                                params![next_qty, next_avg, next_buy, now, pid],
                            )?;
                            let mid = format!("smv_{}", &Uuid::new_v4().simple().to_string()[..10]);
                            tx.execute(
                                "INSERT INTO stock_movements (id, product_id, kind, qty_delta, unit_cost, balance_after, ref_type, ref_id, notes, occurred_at, created_at)
                                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, 'business_invoice', ?7, ?8, ?9, ?10)",
                                params![mid, pid, mv_kind, delta, it.cost_price, next_qty, id, format!("فاکتور {}", inv_num), issue_date, now],
                            )?;
                        }
                    }
                }
            }

            // 2. Update Party Receivable / Payable Balance for unpaid (نسیه) portion!
            if let Some(ref party_id) = input.party_id {
                let bal_delta = match kind.as_str() {
                    "sale" => remaining,            // customer owes us
                    "purchase" => -remaining,       // we owe supplier
                    "sale_return" => -remaining,    // reduces customer debt / credits customer
                    "purchase_return" => remaining, // reduces our debt to supplier
                    _ => 0.0,
                };
                if bal_delta.abs() > 0.01 {
                    tx.execute(
                        "UPDATE parties SET balance_irt = balance_irt + ?1 WHERE id = ?2",
                        params![bal_delta, party_id],
                    )?;
                }
            }

            // 3. Record Cash/POS/Bank Ledger Transaction if paid_amount > 0!
            if paid_amount > 0.0 {
                if let Some(ref acc_id) = account_id {
                    let (acc_cur, acc_bal): (String, f64) = tx.query_row(
                        "SELECT currency, balance FROM accounts WHERE id = ?1",
                        params![acc_id],
                        |r| Ok((r.get(0)?, r.get(1)?)),
                    )?;
                    let rates = Self::rates_map_pub(&tx)?;
                    let acc_rate = rates.get(&acc_cur).copied().unwrap_or(1.0).max(0.0001);
                    let tx_amt = round_money(paid_amount / acc_rate, &acc_cur);
                    let is_inflow = kind == "sale" || kind == "purchase_return";
                    let new_bal = if is_inflow {
                        round_money(acc_bal + tx_amt, &acc_cur)
                    } else {
                        round_money(acc_bal - tx_amt, &acc_cur)
                    };
                    tx.execute("UPDATE accounts SET balance = ?1 WHERE id = ?2", params![new_bal, acc_id])?;
                    let tid = format!("tx_{}", &Uuid::new_v4().simple().to_string()[..12]);
                    let tx_title = match kind.as_str() {
                        "purchase" => format!("پرداخت فاکتور خرید {} ({})", inv_num, party_name),
                        "sale_return" => format!("استرداد برگشت از فروش {} ({})", inv_num, party_name),
                        "purchase_return" => format!("استرداد برگشت از خرید {} ({})", inv_num, party_name),
                        _ => format!("فروش {} — {}", inv_num, party_name),
                    };
                    tx.execute(
                        "INSERT INTO transactions (id, kind, amount, currency, account_id, category_id, title, notes, tags_json, occurred_at, source, actor_name, created_at)
                         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
                        params![
                            tid,
                            if is_inflow { "income" } else { "expense" },
                            tx_amt,
                            acc_cur,
                            acc_id,
                            if is_inflow { "cat_inc_other" } else { "cat_exp_other" },
                            tx_title,
                            format!("__biz_inv__:{}", inv_num),
                            serde_json::to_string(&vec![kind.as_str(), "فروشگاه"])?,
                            issue_date,
                            actor.source,
                            actor.actor_name,
                            now
                        ],
                    )?;
                }
            }

            // 4. POST 100% BALANCED DOUBLE-ENTRY ACCOUNTING JOURNAL ENTRY!
            let mut jlines = Vec::new();
            match kind.as_str() {
                "sale" => {
                    if paid_amount > 0.0 {
                        jlines.push(CreateJournalLineInput { gl_code: "1010".into(), account_id: account_id.clone(), party_id: input.party_id.clone(), cost_center_id: None, description: format!("دریافت نقد/کارتخوان {}", inv_num), debit_irt: paid_amount, credit_irt: 0.0 });
                    }
                    if remaining > 0.0 {
                        jlines.push(CreateJournalLineInput { gl_code: "1200".into(), account_id: None, party_id: input.party_id.clone(), cost_center_id: None, description: format!("حساب دریافتنی (نسیه) {}", party_name), debit_irt: remaining, credit_irt: 0.0 });
                    }
                    if discount > 0.0 {
                        jlines.push(CreateJournalLineInput { gl_code: "4200".into(), account_id: None, party_id: None, cost_center_id: None, description: format!("تخفیف فاکتور {}", inv_num), debit_irt: discount, credit_irt: 0.0 });
                    }
                    jlines.push(CreateJournalLineInput { gl_code: "4100".into(), account_id: None, party_id: input.party_id.clone(), cost_center_id: None, description: format!("فروش کالا و خدمات {}", inv_num), debit_irt: 0.0, credit_irt: subtotal });
                    if vat_amount > 0.0 {
                        jlines.push(CreateJournalLineInput { gl_code: "2200".into(), account_id: None, party_id: None, cost_center_id: None, description: format!("ارزش افزوده فروش {}", inv_num), debit_irt: 0.0, credit_irt: vat_amount });
                    }
                    if cogs_total > 0.0 {
                        let cogs_r = round_money(cogs_total, "IRT");
                        jlines.push(CreateJournalLineInput { gl_code: "5100".into(), account_id: None, party_id: None, cost_center_id: None, description: format!("بهای تمام‌شده فروش {}", inv_num), debit_irt: cogs_r, credit_irt: 0.0 });
                        jlines.push(CreateJournalLineInput { gl_code: "1300".into(), account_id: None, party_id: None, cost_center_id: None, description: format!("خروج کالا از انبار {}", inv_num), debit_irt: 0.0, credit_irt: cogs_r });
                    }
                }
                "purchase" => {
                    let net_inv = round_money(subtotal - discount, "IRT");
                    jlines.push(CreateJournalLineInput { gl_code: "1300".into(), account_id: None, party_id: input.party_id.clone(), cost_center_id: None, description: format!("ورود خرید کالا به انبار {}", inv_num), debit_irt: net_inv, credit_irt: 0.0 });
                    if vat_amount > 0.0 {
                        jlines.push(CreateJournalLineInput { gl_code: "2200".into(), account_id: None, party_id: None, cost_center_id: None, description: format!("اعتبار ارزش افزوده خرید {}", inv_num), debit_irt: vat_amount, credit_irt: 0.0 });
                    }
                    if paid_amount > 0.0 {
                        jlines.push(CreateJournalLineInput { gl_code: "1010".into(), account_id: account_id.clone(), party_id: input.party_id.clone(), cost_center_id: None, description: format!("پرداخت خرید {}", inv_num), debit_irt: 0.0, credit_irt: paid_amount });
                    }
                    if remaining > 0.0 {
                        jlines.push(CreateJournalLineInput { gl_code: "2100".into(), account_id: None, party_id: input.party_id.clone(), cost_center_id: None, description: format!("بدهی به تأمین‌کننده {}", party_name), debit_irt: 0.0, credit_irt: remaining });
                    }
                }
                "sale_return" => {
                    let net_ret = round_money(subtotal - discount, "IRT");
                    jlines.push(CreateJournalLineInput { gl_code: "4200".into(), account_id: None, party_id: input.party_id.clone(), cost_center_id: None, description: format!("برگشت از فروش {}", inv_num), debit_irt: net_ret, credit_irt: 0.0 });
                    if vat_amount > 0.0 {
                        jlines.push(CreateJournalLineInput { gl_code: "2200".into(), account_id: None, party_id: None, cost_center_id: None, description: format!("تعدیل ارزش افزوده برگشت {}", inv_num), debit_irt: vat_amount, credit_irt: 0.0 });
                    }
                    if paid_amount > 0.0 {
                        jlines.push(CreateJournalLineInput { gl_code: "1010".into(), account_id: account_id.clone(), party_id: input.party_id.clone(), cost_center_id: None, description: format!("استرداد وجه {}", inv_num), debit_irt: 0.0, credit_irt: paid_amount });
                    }
                    if remaining > 0.0 {
                        jlines.push(CreateJournalLineInput { gl_code: "1200".into(), account_id: None, party_id: input.party_id.clone(), cost_center_id: None, description: format!("کاهش بدهی مشتری {}", party_name), debit_irt: 0.0, credit_irt: remaining });
                    }
                    if cogs_total > 0.0 {
                        let cogs_r = round_money(cogs_total, "IRT");
                        jlines.push(CreateJournalLineInput { gl_code: "1300".into(), account_id: None, party_id: None, cost_center_id: None, description: format!("بازگشت کالا به انبار {}", inv_num), debit_irt: cogs_r, credit_irt: 0.0 });
                        jlines.push(CreateJournalLineInput { gl_code: "5100".into(), account_id: None, party_id: None, cost_center_id: None, description: format!("برگشت بهای تمام‌شده {}", inv_num), debit_irt: 0.0, credit_irt: cogs_r });
                    }
                }
                _ => {}
            }

            if jlines.len() >= 2 {
                post_journal_entry_conn(
                    &tx,
                    &issue_date,
                    &format!("سند فاکتور {} — {}", inv_num, party_name),
                    &kind,
                    Some(&id),
                    &actor.actor_name,
                    jlines,
                )?;
            }

            Self::write_audit_pub(
                &tx,
                actor,
                "business_invoice.created",
                "business_invoice",
                Some(&id),
                &format!("صدور فاکتور {} ({}) به مبلغ {} تومان", inv_num, party_name, total as i64),
                Some(json!({ "total": total, "cogs": cogs_total, "gross_profit": gross_profit })),
            )?;
            tx.commit()?;
            inv_num
        };

        let created = self
            .list_business_invoices(None, 200)?
            .into_iter()
            .find(|i| i.id == id)
            .ok_or_else(|| CoreError::NotFound(id))?;
        self.emit(
            "business_invoice.created",
            format!("فاکتور {} ثبت شد ({})", invoice_number, party_name),
            &actor.actor_name,
            json!(created),
        );
        Ok(created)
    }

    pub fn pay_business_invoice(
        &self,
        invoice_id: &str,
        input: PayBusinessInvoiceInput,
        actor: &ActorContext,
    ) -> CoreResult<BusinessInvoice> {
        let inv = self
            .list_business_invoices(None, 500)?
            .into_iter()
            .find(|i| i.id == invoice_id)
            .ok_or_else(|| CoreError::NotFound("فاکتور تجاری یافت نشد".into()))?;
        let pay = round_money(input.amount.min(inv.remaining_amount), "IRT");
        if pay <= 0.0 {
            return Err(CoreError::Validation("این فاکتور قبلاً تسویه شده یا مبلغ نامعتبر است".into()));
        }
        let occ = Self::resolve_date_pub(input.occurred_at.as_deref());
        self.ensure_period_unlocked(&occ)?;
        let is_inflow = inv.kind == "sale" || inv.kind == "purchase_return";

        let tx_amount = self.convert_to_account_currency(pay, "IRT", &input.account_id)?;
        let _ = self.create_transaction(
            CreateTransactionInput {
                kind: if is_inflow { "income".into() } else { "expense".into() },
                amount: tx_amount,
                account_id: input.account_id.clone(),
                category_id: Some(if is_inflow { "cat_inc_other".into() } else { "cat_exp_other".into() }),
                project_id: None,
                client_id: None,
                invoice_id: None,
                debt_id: None,
                cost_center_id: None,
                title: format!("تسویه مانده فاکتور {} ({})", inv.invoice_number, inv.party_name),
                notes: Some(format!("{} __biz_inv__:{}", input.notes.as_deref().unwrap_or(""), inv.invoice_number)),
                tags: vec!["تسویه فاکتور".into()],
                occurred_at: Some(occ.clone()),
                idempotency_key: None,
            },
            actor,
        )?;

        let new_paid = round_money(inv.paid_amount + pay, "IRT");
        let new_status = if new_paid >= inv.total - 0.5 { "paid" } else { "partial" };

        {
            let mut conn = self.lock_conn()?;
            let tx = conn.transaction()?;
            tx.execute(
                "UPDATE business_invoices SET paid_amount = ?1, status = ?2 WHERE id = ?3",
                params![new_paid, new_status, inv.id],
            )?;
            if let Some(ref pid) = inv.party_id {
                let delta = if is_inflow { -pay } else { pay };
                tx.execute("UPDATE parties SET balance_irt = balance_irt + ?1 WHERE id = ?2", params![delta, pid])?;
            }
            let (dr, cr) = if is_inflow { ("1010", "1200") } else { ("2100", "1010") };
            let desc = format!("تسویه فاکتور {} — {}", inv.invoice_number, inv.party_name);
            let _ = post_journal_entry_conn(
                &tx,
                &occ,
                &desc,
                "invoice_payment",
                Some(&inv.id),
                &actor.actor_name,
                vec![
                    CreateJournalLineInput { gl_code: dr.into(), account_id: if is_inflow { Some(input.account_id.clone()) } else { None }, party_id: inv.party_id.clone(), cost_center_id: None, description: desc.clone(), debit_irt: pay, credit_irt: 0.0 },
                    CreateJournalLineInput { gl_code: cr.into(), account_id: if !is_inflow { Some(input.account_id.clone()) } else { None }, party_id: inv.party_id.clone(), cost_center_id: None, description: desc.clone(), debit_irt: 0.0, credit_irt: pay },
                ],
            );
            tx.commit()?;
        }

        let updated = self
            .list_business_invoices(None, 500)?
            .into_iter()
            .find(|i| i.id == inv.id)
            .ok_or_else(|| CoreError::NotFound(inv.id))?;
        self.emit("business_invoice.paid", format!("فاکتور {} تسویه شد", updated.invoice_number), &actor.actor_name, json!(updated));
        Ok(updated)
    }

    pub fn get_business_summary(&self) -> CoreResult<BusinessSummary> {
        let j = today_jalali();
        let today = today_iso();
        let (m_start, m_end) = jalali_month_bounds(j.year, j.month);

        let all_products = self.list_products(None, false)?;
        let low_stock_products: Vec<Product> = all_products.iter().filter(|p| p.is_low_stock).cloned().collect();
        let total_inventory_cost: f64 = all_products.iter().map(|p| p.stock_value_cost).sum();
        let total_inventory_retail: f64 = all_products
            .iter()
            .filter(|p| !p.is_service && p.stock_qty > 0.0)
            .map(|p| round_money(p.stock_qty * p.sell_price, "IRT"))
            .sum();

        let recent_invoices = self.list_business_invoices(None, 20)?;
        let all_month_invoices: Vec<BusinessInvoice> = self
            .list_business_invoices(None, 500)?
            .into_iter()
            .filter(|i| i.issue_date >= m_start && i.issue_date <= m_end)
            .collect();

        let mut today_sales = 0.0;
        let mut today_profit = 0.0;
        let mut today_cnt = 0i64;
        let mut monthly_sales = 0.0;
        let mut monthly_purchases = 0.0;
        let mut monthly_cogs = 0.0;
        let mut monthly_vat = 0.0;
        let mut prod_stats: HashMap<String, (String, f64, f64, f64)> = HashMap::new();

        for inv in &all_month_invoices {
            match inv.kind.as_str() {
                "sale" => {
                    let net = inv.subtotal - inv.discount;
                    monthly_sales += net;
                    monthly_cogs += inv.cogs_total;
                    monthly_vat += inv.vat_amount;
                    if inv.issue_date == today {
                        today_sales += net;
                        today_profit += inv.gross_profit;
                        today_cnt += 1;
                    }
                    for it in &inv.items {
                        let key = it.product_id.clone().unwrap_or_else(|| it.name.clone());
                        let e = prod_stats.entry(key).or_insert((it.name.clone(), 0.0, 0.0, 0.0));
                        e.1 += it.quantity;
                        e.2 += it.line_total;
                        e.3 += it.line_total - it.line_cogs;
                    }
                }
                "sale_return" => {
                    let net = inv.subtotal - inv.discount;
                    monthly_sales -= net;
                    monthly_cogs -= inv.cogs_total;
                    monthly_vat -= inv.vat_amount;
                }
                "purchase" => {
                    monthly_purchases += inv.total;
                }
                _ => {}
            }
        }

        let mut top_products: Vec<TopProductStat> = prod_stats
            .into_iter()
            .map(|(pid, (name, qty, rev, prof))| TopProductStat {
                product_id: pid,
                name,
                qty_sold: (qty * 100.0).round() / 100.0,
                revenue_irt: round_money(rev, "IRT"),
                profit_irt: round_money(prof, "IRT"),
            })
            .collect();
        top_products.sort_by(|a, b| b.revenue_irt.partial_cmp(&a.revenue_irt).unwrap_or(std::cmp::Ordering::Equal));
        top_products.truncate(6);

        let pnl = self.get_income_statement(Some(&m_start), Some(&m_end))?;
        let parties = self.list_parties(None)?;
        let total_customer_receivables: f64 = parties.iter().filter(|p| p.balance_irt > 0.0).map(|p| p.balance_irt).sum();
        let total_supplier_payables: f64 = parties.iter().filter(|p| p.balance_irt < 0.0).map(|p| -p.balance_irt).sum();

        let cheques = self.list_cheques(Some("pending"))?;
        let conn = self.lock_conn()?;
        let rates = Self::rates_map_pub(&conn)?;
        let chq_pay: f64 = cheques.iter().filter(|c| c.kind == "payable").map(|c| Self::to_irt_pub(c.amount, &c.currency, &rates)).sum();
        let chq_rec: f64 = cheques.iter().filter(|c| c.kind == "receivable").map(|c| Self::to_irt_pub(c.amount, &c.currency, &rates)).sum();

        let gross_profit = round_money(monthly_sales - monthly_cogs, "IRT");
        let gross_margin = if monthly_sales > 0.0 {
            ((gross_profit / monthly_sales) * 1000.0).round() / 10.0
        } else {
            0.0
        };
        let net_profit = round_money(gross_profit - pnl.operating_expenses_irt, "IRT");

        Ok(BusinessSummary {
            jalali_today: j.format_slash(),
            month_name: j.month_name().to_string(),
            today_sales_irt: round_money(today_sales, "IRT"),
            today_profit_irt: round_money(today_profit, "IRT"),
            today_invoice_count: today_cnt,
            monthly_sales_irt: round_money(monthly_sales, "IRT"),
            monthly_purchases_irt: round_money(monthly_purchases, "IRT"),
            monthly_cogs_irt: round_money(monthly_cogs, "IRT"),
            monthly_gross_profit_irt: gross_profit,
            monthly_gross_margin_percent: gross_margin,
            monthly_operating_expenses_irt: pnl.operating_expenses_irt,
            monthly_net_profit_irt: net_profit,
            monthly_vat_collected_irt: round_money(monthly_vat.max(0.0), "IRT"),
            total_inventory_cost_irt: round_money(total_inventory_cost, "IRT"),
            total_inventory_retail_irt: round_money(total_inventory_retail, "IRT"),
            total_products_count: all_products.len() as i64,
            low_stock_count: low_stock_products.len() as i64,
            total_customer_receivables_irt: round_money(total_customer_receivables, "IRT"),
            total_supplier_payables_irt: round_money(total_supplier_payables, "IRT"),
            pending_cheques_payable_irt: round_money(chq_pay, "IRT"),
            pending_cheques_receivable_irt: round_money(chq_rec, "IRT"),
            low_stock_products: low_stock_products.into_iter().take(6).collect(),
            top_products,
            recent_invoices: recent_invoices.into_iter().take(8).collect(),
        })
    }
}
