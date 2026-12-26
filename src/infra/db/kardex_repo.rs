use super::Database;
use crate::domain::money::round_money;
use crate::domain::product::StockMovement;
use chrono::Local;
use rusqlite::{Result, params};

impl Database {
    /// Reposición rápida de stock (Kardex + Compra a proveedor):
    /// - Suma `qty_added` al stock del producto guardando `stock_before` y `stock_after`.
    /// - Si `total_cost > 0`, recalcula `unit_cost` y actualiza `cost_price` del producto.
    /// - Registra un movimiento `'Reposición'` en `stock_movements`.
    /// - Si `cash_session_id` es `Some(sid)` y `total_cost > 0`, registra un `'Egreso'` en `cash_movements`.
    pub fn restock_product(
        &self,
        product_id: i64,
        qty_added: i32,
        total_cost: f64,
        supplier: &str,
        note: &str,
        cash_session_id: Option<i64>,
    ) -> Result<()> {
        if qty_added <= 0 {
            return Ok(());
        }
        let now = Local::now().format("%Y-%m-%d %H:%M:%S").to_string();
        let clean_total = round_money(total_cost.max(0.0));
        let unit_cost = if clean_total > 0.004 {
            round_money(clean_total / qty_added as f64)
        } else {
            0.0
        };
        let clean_supplier = supplier.trim();
        let clean_note = note.trim();

        let tx = self.conn.unchecked_transaction()?;
        let (prod_name, stock_before): (String, i32) = tx.query_row(
            "SELECT name, stock_units FROM products WHERE id = ?1",
            params![product_id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;
        let stock_after = stock_before + qty_added;

        if unit_cost > 0.004 {
            tx.execute(
                "UPDATE products SET stock_units = ?1, cost_price = ?2 WHERE id = ?3",
                params![stock_after, unit_cost, product_id],
            )?;
        } else {
            tx.execute(
                "UPDATE products SET stock_units = ?1 WHERE id = ?2",
                params![stock_after, product_id],
            )?;
        }

        tx.execute(
            "INSERT INTO stock_movements (
                product_id, product_name, kind, qty_delta, stock_before, stock_after,
                unit_cost, total_cost, supplier, note, created_at
             ) VALUES (?1, ?2, 'Reposición', ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
            params![
                product_id,
                prod_name,
                qty_added,
                stock_before,
                stock_after,
                unit_cost,
                clean_total,
                clean_supplier,
                clean_note,
                now
            ],
        )?;

        if let Some(sid) = cash_session_id
            && clean_total > 0.004
        {
            let desc = if clean_supplier.is_empty() {
                format!("Reposición: {prod_name} (+{qty_added} und.)")
            } else {
                format!("Compra ({clean_supplier}): {prod_name} (+{qty_added} und.)")
            };
            tx.execute(
                "INSERT INTO cash_movements (session_id, created_at, kind, amount, description)
                 VALUES (?1, ?2, 'Egreso', ?3, ?4)",
                params![sid, now, clean_total, desc],
            )?;
        }

        tx.commit()?;
        Ok(())
    }

    #[allow(dead_code)]
    pub fn list_stock_movements(&self, limit: i32) -> Result<Vec<StockMovement>> {
        self.list_stock_movements_filtered("", "Todos", None, limit)
    }

    pub fn list_stock_movements_filtered(
        &self,
        search: &str,
        kind: &str,
        since_date: Option<&str>,
        limit: i32,
    ) -> Result<Vec<StockMovement>> {
        let q = search.trim().to_lowercase();
        let pattern = format!("%{q}%");
        let kind_filter = if kind == "Todos" { "" } else { kind };
        let since = since_date.unwrap_or("");

        let mut stmt = self.conn.prepare(
            "SELECT id, product_id, product_name, kind, qty_delta, stock_before, stock_after,
                    unit_cost, total_cost, supplier, note, created_at
             FROM stock_movements
             WHERE (?1 = '' OR LOWER(product_name) LIKE ?2 OR LOWER(supplier) LIKE ?2 OR LOWER(note) LIKE ?2)
               AND (?3 = '' OR kind = ?3)
               AND (?4 = '' OR substr(created_at, 1, 10) >= ?4)
             ORDER BY id DESC
             LIMIT ?5",
        )?;
        let rows = stmt.query_map(
            params![q, pattern, kind_filter, since, limit],
            map_stock_movement,
        )?;
        rows.collect()
    }

    pub fn list_stock_movements_for_product(
        &self,
        product_id: i64,
        limit: i32,
    ) -> Result<Vec<StockMovement>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, product_id, product_name, kind, qty_delta, stock_before, stock_after,
                    unit_cost, total_cost, supplier, note, created_at
             FROM stock_movements
             WHERE product_id = ?1
             ORDER BY id DESC
             LIMIT ?2",
        )?;
        let rows = stmt.query_map(params![product_id, limit], map_stock_movement)?;
        rows.collect()
    }
}

fn map_stock_movement(r: &rusqlite::Row<'_>) -> Result<StockMovement> {
    Ok(StockMovement {
        id: r.get(0)?,
        product_id: r.get(1)?,
        product_name: r.get(2)?,
        kind: r.get(3)?,
        qty_delta: r.get(4)?,
        stock_before: r.get(5)?,
        stock_after: r.get(6)?,
        unit_cost: round_money(r.get(7)?),
        total_cost: round_money(r.get(8)?),
        supplier: r.get(9)?,
        note: r.get(10)?,
        created_at: r.get(11)?,
    })
}
