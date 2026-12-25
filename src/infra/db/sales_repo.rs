use super::Database;
use crate::domain::sale::{CartItem, PaymentMethod, SaleItemRecord, SaleRecord};
use chrono::Local;
use rusqlite::{Result, params};

impl Database {
    pub fn record_sale(
        &self,
        items: &[CartItem],
        payment_method: PaymentMethod,
        cash_received: f64,
    ) -> Result<(SaleRecord, Vec<SaleItemRecord>)> {
        let now = Local::now().format("%Y-%m-%d %H:%M:%S").to_string();
        let total: f64 = items.iter().map(|i| i.subtotal()).sum();
        let total_cost: f64 = items.iter().map(|i| i.cost_subtotal()).sum();
        let items_count: i32 = items.iter().map(|i| i.quantity).sum();
        let received = match payment_method {
            PaymentMethod::Efectivo => cash_received.max(total),
            _ => total,
        };
        let change_amount = (received - total).max(0.0);

        let tx = self.conn.unchecked_transaction()?;
        tx.execute(
            "INSERT INTO sales (
                created_at, payment_method, total, total_cost,
                cash_received, change_amount, items_count
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                now,
                payment_method.as_str(),
                total,
                total_cost,
                received,
                change_amount,
                items_count
            ],
        )?;
        let sale_id = tx.last_insert_rowid();

        let mut recorded_items = Vec::with_capacity(items.len());
        for item in items {
            let mode_label = item.mode.label(&item.product.pack_label);
            let units_deducted = item.units_deducted();
            let unit_price = item.price_each();
            let subtotal = item.subtotal();
            let cost_subtotal = item.cost_subtotal();

            tx.execute(
                "INSERT INTO sale_items (
                    sale_id, product_id, product_name, mode_label, quantity,
                    units_deducted, unit_price, subtotal, cost_subtotal
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                params![
                    sale_id,
                    item.product.id,
                    item.product.name,
                    mode_label,
                    item.quantity,
                    units_deducted,
                    unit_price,
                    subtotal,
                    cost_subtotal
                ],
            )?;

            tx.execute(
                "UPDATE products SET stock_units = MAX(0, stock_units - ?1) WHERE id = ?2",
                params![units_deducted, item.product.id],
            )?;

            recorded_items.push(SaleItemRecord {
                product_name: item.product.name.clone(),
                mode_label,
                quantity: item.quantity,
                units_deducted,
                unit_price,
                subtotal,
                cost_subtotal,
            });
        }

        tx.commit()?;

        let sale = SaleRecord {
            id: sale_id,
            created_at: now,
            payment_method,
            total,
            total_cost,
            cash_received: received,
            change_amount,
            items_count,
        };
        Ok((sale, recorded_items))
    }

    pub fn list_recent_sales(&self, limit: i32) -> Result<Vec<SaleRecord>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, created_at, payment_method, total, total_cost,
                    cash_received, change_amount, items_count
             FROM sales
             ORDER BY id DESC
             LIMIT ?1",
        )?;
        let rows = stmt.query_map(params![limit], |row| {
            let method_str: String = row.get(2)?;
            Ok(SaleRecord {
                id: row.get(0)?,
                created_at: row.get(1)?,
                payment_method: PaymentMethod::from_str(&method_str),
                total: row.get(3)?,
                total_cost: row.get(4)?,
                cash_received: row.get(5)?,
                change_amount: row.get(6)?,
                items_count: row.get(7)?,
            })
        })?;
        rows.collect()
    }

    pub fn get_sale_items(&self, sale_id: i64) -> Result<Vec<SaleItemRecord>> {
        let mut stmt = self.conn.prepare(
            "SELECT product_name, mode_label, quantity, units_deducted,
                    unit_price, subtotal, cost_subtotal
             FROM sale_items
             WHERE sale_id = ?1
             ORDER BY id ASC",
        )?;
        let rows = stmt.query_map(params![sale_id], |row| {
            Ok(SaleItemRecord {
                product_name: row.get(0)?,
                mode_label: row.get(1)?,
                quantity: row.get(2)?,
                units_deducted: row.get(3)?,
                unit_price: row.get(4)?,
                subtotal: row.get(5)?,
                cost_subtotal: row.get(6)?,
            })
        })?;
        rows.collect()
    }
}

