use crate::engine::LedgerEngine;
use crate::error::CoreResult;
use crate::jalali::today_jalali;
use chrono::Utc;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SkuOptimizationRow {
    pub product_id: String,
    pub sku: String,
    pub name: String,
    pub category: String,
    pub stock_qty: f64,
    pub avg_cost: f64,
    pub sell_price: f64,
    pub stock_value_irt: f64,
    pub revenue_60d_irt: f64,
    pub units_sold_60d: f64,
    pub daily_velocity: f64,
    pub days_of_stock_left: Option<f64>,
    pub abc_class: String, // A, B, C
    pub reorder_point_qty: f64,
    pub eoq_qty: f64,
    pub suggested_order_qty: f64,
    pub status: String, // reorder_now, watch, healthy, dead_stock
    pub status_fa: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InventoryOptimizationReport {
    pub analyzed_at_jalali: String,
    pub total_skus: usize,
    pub class_a_count: usize,
    pub class_b_count: usize,
    pub class_c_count: usize,
    pub reorder_urgent_count: usize,
    pub dead_stock_count: usize,
    pub dead_stock_capital_irt: f64,
    pub total_suggested_restock_cost_irt: f64,
    pub items: Vec<SkuOptimizationRow>,
}

impl LedgerEngine {
    /// Quantitative Inventory Optimization Engine for Nero Business:
    /// - 60-day Sales Velocity & Daily Demand Variability (σ_d)
    /// - 95% Service-Level Safety Stock (`1.645 * σ_d * √L`) + Dynamic Reorder Point (ROP)
    /// - Economic Order Quantity (`EOQ = √(2 * D_annual * S / H)`)
    /// - Pareto ABC Revenue Classification (`<=80%` Class A, `<=95%` Class B, else Class C)
    /// - Dead-Stock Capital Detector (zero 60d velocity with tied-up inventory capital)
    pub fn get_inventory_optimization(
        &self,
        lead_time_days: Option<f64>,
        ordering_cost_irt: Option<f64>,
        holding_cost_pct: Option<f64>,
    ) -> CoreResult<InventoryOptimizationReport> {
        let lead = lead_time_days.unwrap_or(7.0).clamp(1.0, 90.0);
        let order_cost = ordering_cost_irt.unwrap_or(500_000.0).max(50_000.0);
        let hold_pct = holding_cost_pct.unwrap_or(24.0).clamp(1.0, 100.0) / 100.0;

        let products = self.list_products(None, false)?;
        let physical: Vec<_> = products.into_iter().filter(|p| !p.is_service).collect();

        let cutoff = (Utc::now() - chrono::Duration::days(60))
            .format("%Y-%m-%d")
            .to_string();

        // Map product_id -> Vec<(occurred_at, qty_sold)> from stock_movements + uncovered sale invoices
        let mut sales_by_prod: HashMap<String, Vec<(String, f64)>> = HashMap::new();
        {
            let conn = self.lock_conn()?;
            let mut covered_invoices: std::collections::HashSet<String> = std::collections::HashSet::new();
            let mut stmt = conn.prepare(
                "SELECT product_id, occurred_at, ABS(qty_delta), ref_id
                 FROM stock_movements
                 WHERE kind IN ('out_sale', 'sale') AND occurred_at >= ?1 AND qty_delta < 0",
            )?;
            let rows = stmt.query_map([&cutoff], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, f64>(2)?,
                    r.get::<_, Option<String>>(3)?,
                ))
            })?;
            for r in rows {
                let (pid, dt, q, ref_id) = r?;
                if let Some(rid) = ref_id {
                    covered_invoices.insert(rid);
                }
                sales_by_prod.entry(pid).or_default().push((dt, q));
            }

            let mut inv_stmt = conn.prepare(
                "SELECT id, issue_date, items_json
                 FROM business_invoices
                 WHERE kind = 'sale' AND issue_date >= ?1",
            )?;
            let inv_rows = inv_stmt.query_map([&cutoff], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                ))
            })?;
            for r in inv_rows {
                let (inv_id, issue_dt, items_json) = r?;
                if covered_invoices.contains(&inv_id) {
                    continue;
                }
                if let Ok(items) = serde_json::from_str::<Vec<crate::models::BusinessInvoiceItem>>(&items_json) {
                    for it in items {
                        if let Some(pid) = it.product_id {
                            if it.quantity > 0.0 {
                                sales_by_prod.entry(pid).or_default().push((issue_dt.clone(), it.quantity));
                            }
                        }
                    }
                }
            }
        }

        let mut total_rev_60d = 0.0_f64;
        struct RawRow {
            prod: crate::models::Product,
            units_60d: f64,
            rev_60d: f64,
            daily_vel: f64,
            rop: f64,
            eoq: f64,
            days_left: Option<f64>,
        }

        let mut raw_rows = Vec::with_capacity(physical.len());
        for p in physical {
            let events = sales_by_prod.get(&p.id);
            let mut units_60d = 0.0_f64;
            let mut per_day: HashMap<&str, f64> = HashMap::new();
            if let Some(ev) = events {
                for (dt, q) in ev {
                    units_60d += *q;
                    *per_day.entry(dt.as_str()).or_default() += *q;
                }
            }
            let daily_vel = units_60d / 60.0;
            let rev_60d = (units_60d * p.sell_price).round();
            total_rev_60d += rev_60d;

            // Compute daily variance across 60 days (active days + zeros for inactive days)
            let var_d = if units_60d > 0.0 {
                let active_sq: f64 = per_day
                    .values()
                    .map(|q| {
                        let d = *q - daily_vel;
                        d * d
                    })
                    .sum();
                let zero_days = 60usize.saturating_sub(per_day.len()) as f64;
                (active_sq + zero_days * daily_vel * daily_vel) / 60.0
            } else {
                0.0
            };
            let sigma_d = var_d.sqrt();
            let safety_stock = 1.645 * sigma_d * lead.sqrt(); // 95% service level Z = 1.645
            let rop = if daily_vel > 0.0 {
                (daily_vel * lead + safety_stock).ceil().max(p.min_stock_alert)
            } else {
                p.min_stock_alert
            };

            let d_annual = daily_vel * 365.0;
            let unit_cost = if p.avg_cost > 0.0 { p.avg_cost } else { p.buy_price };
            let h_unit = (unit_cost * hold_pct).max(1_000.0);
            let eoq = if d_annual > 0.0 {
                ((2.0 * d_annual * order_cost) / h_unit).sqrt().ceil()
            } else {
                0.0
            };
            let days_left = if daily_vel > 1e-6 {
                Some(((p.stock_qty / daily_vel) * 10.0).round() / 10.0)
            } else {
                None
            };

            raw_rows.push(RawRow {
                prod: p,
                units_60d,
                rev_60d,
                daily_vel,
                rop,
                eoq,
                days_left,
            });
        }

        // Pareto sort by 60d revenue descending for ABC classification
        raw_rows.sort_by(|a, b| {
            b.rev_60d
                .partial_cmp(&a.rev_60d)
                .unwrap_or(std::cmp::Ordering::Equal)
        });

        let mut cum_rev = 0.0_f64;
        let mut class_a = 0usize;
        let mut class_b = 0usize;
        let mut class_c = 0usize;
        let mut urgent_cnt = 0usize;
        let mut dead_cnt = 0usize;
        let mut dead_cap = 0.0_f64;
        let mut restock_cost = 0.0_f64;
        let mut items = Vec::with_capacity(raw_rows.len());

        for r in raw_rows {
            let abc = if total_rev_60d <= 0.0 || r.rev_60d <= 0.0 {
                "C".to_string()
            } else {
                let prev_share = cum_rev / total_rev_60d;
                cum_rev += r.rev_60d;
                if prev_share < 0.80 {
                    "A".to_string()
                } else if prev_share < 0.95 {
                    "B".to_string()
                } else {
                    "C".to_string()
                }
            };
            match abc.as_str() {
                "A" => class_a += 1,
                "B" => class_b += 1,
                _ => class_c += 1,
            }

            let unit_cost = if r.prod.avg_cost > 0.0 {
                r.prod.avg_cost
            } else {
                r.prod.buy_price
            };

            let (status, status_fa, suggested) = if r.units_60d <= 0.0 && r.prod.stock_qty > 0.0 {
                dead_cnt += 1;
                dead_cap += r.prod.stock_value_cost;
                ("dead_stock", "راکد (بدون فروش ۶۰ روزه)", 0.0)
            } else if r.daily_vel > 0.0 && r.prod.stock_qty <= r.rop {
                urgent_cnt += 1;
                let qty = r.eoq.max((r.rop - r.prod.stock_qty).ceil()).max(1.0);
                restock_cost += qty * unit_cost;
                ("reorder_now", "سفارش فوری (زیر ROP)", qty)
            } else if r.days_left.map(|d| d <= lead * 2.0).unwrap_or(false) {
                let qty = r.eoq.max(1.0);
                ("watch", "نزدیک نقطه سفارش", qty)
            } else {
                ("healthy", "موجودی بهینه", 0.0)
            };

            items.push(SkuOptimizationRow {
                product_id: r.prod.id,
                sku: r.prod.sku,
                name: r.prod.name,
                category: r.prod.category,
                stock_qty: r.prod.stock_qty,
                avg_cost: r.prod.avg_cost,
                sell_price: r.prod.sell_price,
                stock_value_irt: r.prod.stock_value_cost,
                revenue_60d_irt: r.rev_60d,
                units_sold_60d: r.units_60d,
                daily_velocity: (r.daily_vel * 100.0).round() / 100.0,
                days_of_stock_left: r.days_left,
                abc_class: abc,
                reorder_point_qty: r.rop,
                eoq_qty: r.eoq,
                suggested_order_qty: suggested,
                status: status.to_string(),
                status_fa: status_fa.to_string(),
            });
        }

        Ok(InventoryOptimizationReport {
            analyzed_at_jalali: today_jalali().format_slash(),
            total_skus: items.len(),
            class_a_count: class_a,
            class_b_count: class_b,
            class_c_count: class_c,
            reorder_urgent_count: urgent_cnt,
            dead_stock_count: dead_cnt,
            dead_stock_capital_irt: dead_cap.round(),
            total_suggested_restock_cost_irt: restock_cost.round(),
            items,
        })
    }
}

#[cfg(test)]
mod tests {
    use crate::edition::AppEdition;
    use crate::engine::LedgerEngine;
    use crate::models::{ActorContext, BusinessInvoiceItem, CreateAccountInput, CreateBusinessInvoiceInput, CreateProductInput};

    #[test]
    fn test_abc_eoq_rop_and_dead_stock_optimization() {
        let human = ActorContext::human();
        let biz = LedgerEngine::open_in_memory_for_edition(false, AppEdition::Business).unwrap();
        let pos_acc = biz
            .create_account(
                CreateAccountInput {
                    name: "صندوق POS".into(),
                    account_type: "bank_card".into(),
                    currency: "IRT".into(),
                    initial_balance: 0.0,
                    bank_name: None,
                    card_number: None,
                    sheba: None,
                    color: "indigo".into(),
                    icon: "credit-card".into(),
                    is_default: true,
                },
                &human,
            )
            .unwrap();

        // High-velocity item down to 1 unit after selling 19 -> must hit Class A / reorder_now + positive EOQ!
        let fast = biz
            .create_product(
                CreateProductInput {
                    sku: Some("OPT-FAST".into()),
                    barcode: None,
                    name: "اسپیکر بلوتوث پرفروش".into(),
                    category: "صوتی".into(),
                    unit: "عدد".into(),
                    buy_price: 2_000_000.0,
                    sell_price: 3_500_000.0,
                    stock_qty: 20.0,
                    min_stock_alert: 3.0,
                    vat_exempt: false,
                    is_service: false,
                    notes: None,
                },
                &human,
            )
            .unwrap();

        biz.create_business_invoice(
            CreateBusinessInvoiceInput {
                kind: "sale".into(),
                party_id: None,
                party_name: Some("مشتری تست".into()),
                items: vec![BusinessInvoiceItem {
                    product_id: Some(fast.id.clone()),
                    sku: None,
                    name: fast.name.clone(),
                    unit: "عدد".into(),
                    quantity: 19.0,
                    unit_price: 3_500_000.0,
                    cost_price: 0.0,
                    discount: 0.0,
                    vat_exempt: false,
                    line_total: 0.0,
                    line_cogs: 0.0,
                }],
                discount: 0.0,
                vat_percent: None,
                paid_amount: None,
                payment_method: "pos_card".into(),
                account_id: Some(pos_acc.id),
                issue_date: None,
                due_date: None,
                notes: None,
            },
            &human,
        )
        .unwrap();

        // Dead stock item with zero sales
        let dead = biz
            .create_product(
                CreateProductInput {
                    sku: Some("OPT-DEAD".into()),
                    barcode: None,
                    name: "کابل قدیمی راکد".into(),
                    category: "جانبی".into(),
                    unit: "عدد".into(),
                    buy_price: 150_000.0,
                    sell_price: 250_000.0,
                    stock_qty: 12.0,
                    min_stock_alert: 2.0,
                    vat_exempt: false,
                    is_service: false,
                    notes: None,
                },
                &human,
            )
            .unwrap();

        let report = biz.get_inventory_optimization(Some(7.0), None, None).unwrap();
        assert!(report.total_skus >= 2);
        let fast_row = report.items.iter().find(|r| r.product_id == fast.id).unwrap();
        assert_eq!(fast_row.abc_class, "A");
        assert_eq!(fast_row.status, "reorder_now");
        assert!(fast_row.eoq_qty > 0.0);
        assert!(fast_row.suggested_order_qty > 0.0);

        let dead_row = report.items.iter().find(|r| r.product_id == dead.id).unwrap();
        assert_eq!(dead_row.status, "dead_stock");
        assert!(report.dead_stock_capital_irt >= 1_800_000.0);
    }
}
