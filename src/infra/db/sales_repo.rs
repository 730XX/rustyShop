use super::Database;
use crate::domain::cash::{CategorySalesStat, ProductSalesStat};
use crate::domain::customer::Customer;
use crate::domain::money::round_money;
use crate::domain::sale::{
    CartItem, PaymentMethod, ReceiptType, SaleItemRecord, SalePayment, SaleRecord,
};
use chrono::Local;
use rusqlite::{Result, params};

impl Database {
    #[allow(clippy::too_many_arguments)]
    pub fn record_sale(
        &self,
        cash_session_id: i64,
        items: &[CartItem],
        payments: &[(PaymentMethod, f64)],
        receipt_type: ReceiptType,
        discount: f64,
        credit_amount: f64,
        customer: Option<&Customer>,
    ) -> Result<(SaleRecord, Vec<SaleItemRecord>)> {
        let now = Local::now().format("%Y-%m-%d %H:%M:%S").to_string();
        let raw_total: f64 = round_money(items.iter().map(|i| i.subtotal()).sum());
        let discount_clamped = round_money(discount.clamp(0.0, raw_total));
        let total = round_money((raw_total - discount_clamped).max(0.0));
        let total_cost: f64 = round_money(items.iter().map(|i| i.cost_subtotal()).sum());
        let items_count: i32 = items.iter().map(|i| i.quantity).sum();
        let credit_clamped = round_money(credit_amount.clamp(0.0, total));
        let amount_due_now = round_money((total - credit_clamped).max(0.0));

        // Normaliza los pagos recibidos (soporta pagos mixtos reales: Efectivo + Yape + Tarjeta)
        let mut normalized_payments: Vec<SalePayment> = payments
            .iter()
            .filter(|(_, amt)| *amt > 0.004)
            .map(|(m, amt)| SalePayment {
                method: *m,
                amount: round_money(*amt),
            })
            .collect();

        if normalized_payments.is_empty() && amount_due_now > 0.004 {
            normalized_payments.push(SalePayment {
                method: PaymentMethod::Efectivo,
                amount: amount_due_now,
            });
        }

        let received = round_money(normalized_payments.iter().map(|p| p.amount).sum());
        let change_amount = round_money((received - amount_due_now).max(0.0));
        let primary_method = normalized_payments
            .last()
            .map(|p| p.method)
            .unwrap_or(PaymentMethod::Efectivo);

        let customer_id = customer.map(|c| c.id);
        let customer_name = customer
            .map(|c| c.full_name())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "CLIENTE GENÉRICO".to_string());
        let customer_dni = customer.map(|c| c.dni.clone()).unwrap_or_default();
        let customer_phone = customer.map(|c| c.phone.clone()).unwrap_or_default();

        let tx = self.conn.unchecked_transaction()?;
        tx.execute(
            "INSERT INTO sales (
                cash_session_id, created_at, payment_method, receipt_type, total, total_cost,
                cash_received, change_amount, items_count, discount, status,
                customer_id, customer_name, customer_dni, customer_phone, credit_amount
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, 'Completada', ?11, ?12, ?13, ?14, ?15)",
            params![
                cash_session_id,
                now,
                primary_method.as_str(),
                receipt_type.as_str(),
                total,
                total_cost,
                received,
                change_amount,
                items_count,
                discount_clamped,
                customer_id,
                customer_name,
                customer_dni,
                customer_phone,
                credit_clamped
            ],
        )?;
        let sale_id = tx.last_insert_rowid();

        for sp in &normalized_payments {
            tx.execute(
                "INSERT INTO sale_payments (sale_id, method, amount) VALUES (?1, ?2, ?3)",
                params![sale_id, sp.method.as_str(), sp.amount],
            )?;
        }

        let mut recorded_items = Vec::with_capacity(items.len());
        let mut summary_parts = Vec::with_capacity(items.len());
        for item in items {
            let mode_label = item.mode.label();
            let units_deducted = item.units_deducted();
            let unit_price = round_money(item.price_each());
            let subtotal = item.subtotal();
            let cost_subtotal = item.cost_subtotal();

            summary_parts.push(if item.mode.is_presentation() {
                format!("{}x {} ({})", item.quantity, item.product.name, mode_label)
            } else {
                format!("{}x {}", item.quantity, item.product.name)
            });

            tx.execute(
                "INSERT INTO sale_items (
                    sale_id, product_id, product_name, category_snapshot, mode_label, quantity,
                    units_deducted, unit_price, subtotal, cost_subtotal
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
                params![
                    sale_id,
                    item.product.id,
                    item.product.name,
                    item.product.category,
                    mode_label,
                    item.quantity,
                    units_deducted,
                    unit_price,
                    subtotal,
                    cost_subtotal
                ],
            )?;

            let stock_before: i32 = tx
                .query_row(
                    "SELECT stock_units FROM products WHERE id = ?1",
                    params![item.product.id],
                    |r| r.get(0),
                )
                .unwrap_or(0);
            let stock_after = (stock_before - units_deducted).max(0);

            tx.execute(
                "UPDATE products SET stock_units = ?1 WHERE id = ?2",
                params![stock_after, item.product.id],
            )?;

            tx.execute(
                "INSERT INTO stock_movements (
                    product_id, product_name, kind, qty_delta, stock_before, stock_after,
                    unit_cost, total_cost, supplier, note, created_at
                 ) VALUES (?1, ?2, 'Venta', ?3, ?4, ?5, ?6, ?7, '', ?8, ?9)",
                params![
                    item.product.id,
                    item.product.name,
                    -units_deducted,
                    stock_before,
                    stock_after,
                    round_money(item.product.cost_price),
                    cost_subtotal,
                    format!("Ticket #{:06}", sale_id),
                    now
                ],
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

        // Si quedó saldo pendiente, crea automáticamente el registro de fiado ligado al cliente y la venta
        if credit_clamped > 0.005 {
            let note = format!("Ticket #{:06} · {}", sale_id, summary_parts.join(", "));
            tx.execute(
                "INSERT INTO credit_entries (
                    created_at, customer, note, amount, paid_amount, paid,
                    created_session_id, customer_id, sale_id
                 ) VALUES (?1, ?2, ?3, ?4, 0.0, 0, ?5, ?6, ?7)",
                params![
                    now,
                    customer_name,
                    note,
                    credit_clamped,
                    cash_session_id,
                    customer_id,
                    sale_id
                ],
            )?;
        }

        tx.commit()?;

        let sale = SaleRecord {
            id: sale_id,
            created_at: now,
            payment_method: primary_method,
            receipt_type,
            discount: discount_clamped,
            status: "Completada".to_string(),
            total,
            total_cost,
            cash_received: received,
            change_amount,
            items_count,
            customer_name,
            customer_dni,
            customer_phone,
            credit_amount: credit_clamped,
            payments: normalized_payments,
        };
        Ok((sale, recorded_items))
    }

    /// Anula atómicamente una venta: marca `status = 'Anulada'`, devuelve el stock
    /// de todos sus ítems y elimina cualquier fiado impago generado por esa venta.
    pub fn void_sale(&self, sale_id: i64) -> Result<bool> {
        let now = Local::now().format("%Y-%m-%d %H:%M:%S").to_string();
        let tx = self.conn.unchecked_transaction()?;

        let current_status: String = tx.query_row(
            "SELECT status FROM sales WHERE id = ?1",
            params![sale_id],
            |r| r.get(0),
        )?;
        if current_status == "Anulada" {
            return Ok(false);
        }

        // 1. Devolver stock a cada producto vendido y registrar en Kardex
        let items: Vec<(Option<i64>, String, i32)> = {
            let mut stmt = tx.prepare(
                "SELECT product_id, product_name, units_deducted FROM sale_items WHERE sale_id = ?1",
            )?;
            let rows = stmt.query_map(params![sale_id], |r| {
                Ok((r.get(0)?, r.get(1)?, r.get(2)?))
            })?;
            rows.collect::<Result<Vec<_>>>()?
        };
        for (prod_id, prod_name, units) in items {
            let mut stock_before = 0;
            let mut stock_after = units;
            if let Some(pid) = prod_id {
                stock_before = tx
                    .query_row(
                        "SELECT stock_units FROM products WHERE id = ?1",
                        params![pid],
                        |r| r.get(0),
                    )
                    .unwrap_or(0);
                stock_after = stock_before + units;
                tx.execute(
                    "UPDATE products SET stock_units = ?1 WHERE id = ?2",
                    params![stock_after, pid],
                )?;
            }
            tx.execute(
                "INSERT INTO stock_movements (
                    product_id, product_name, kind, qty_delta, stock_before, stock_after,
                    unit_cost, total_cost, supplier, note, created_at
                 ) VALUES (?1, ?2, 'Anulación', ?3, ?4, ?5, 0.0, 0.0, '', ?6, ?7)",
                params![
                    prod_id,
                    prod_name,
                    units,
                    stock_before,
                    stock_after,
                    format!("Anulación Ticket #{:06}", sale_id),
                    now
                ],
            )?;
        }

        // 2. Eliminar fiado pendiente sin abonos ligado a esta venta
        tx.execute(
            "DELETE FROM credit_entries WHERE sale_id = ?1 AND paid = 0 AND paid_amount <= 0.005",
            params![sale_id],
        )?;

        // 3. Marcar venta como anulada
        tx.execute(
            "UPDATE sales SET status = 'Anulada', voided_at = ?1 WHERE id = ?2",
            params![now, sale_id],
        )?;

        tx.commit()?;
        Ok(true)
    }

    fn load_sale_payments(&self, sale_id: i64) -> Result<Vec<SalePayment>> {
        let mut stmt = self.conn.prepare(
            "SELECT method, amount FROM sale_payments WHERE sale_id = ?1 ORDER BY id ASC",
        )?;
        let rows = stmt.query_map(params![sale_id], |r| {
            let m: String = r.get(0)?;
            Ok(SalePayment {
                method: PaymentMethod::from_str(&m),
                amount: round_money(r.get(1)?),
            })
        })?;
        rows.collect()
    }

    /// Ventas pertenecientes únicamente al turno de caja activo (`cash_session_id`).
    pub fn list_sales_for_session(&self, session_id: i64, limit: i32) -> Result<Vec<SaleRecord>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, created_at, payment_method, receipt_type, discount, status,
                    total, total_cost, cash_received, change_amount, items_count,
                    customer_name, customer_dni, customer_phone, credit_amount
             FROM sales
             WHERE cash_session_id = ?1
             ORDER BY id DESC
             LIMIT ?2",
        )?;
        let mut sales: Vec<SaleRecord> = stmt
            .query_map(params![session_id, limit], map_sale_row)?
            .collect::<Result<Vec<_>>>()?;
        for s in &mut sales {
            s.payments = self.load_sale_payments(s.id).unwrap_or_default();
        }
        Ok(sales)
    }

    /// Historial de ventas asociadas a un cliente específico.
    pub fn list_sales_for_customer(&self, customer_id: i64, limit: i32) -> Result<Vec<SaleRecord>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, created_at, payment_method, receipt_type, discount, status,
                    total, total_cost, cash_received, change_amount, items_count,
                    customer_name, customer_dni, customer_phone, credit_amount
             FROM sales
             WHERE customer_id = ?1
             ORDER BY id DESC
             LIMIT ?2",
        )?;
        let mut sales: Vec<SaleRecord> = stmt
            .query_map(params![customer_id, limit], map_sale_row)?
            .collect::<Result<Vec<_>>>()?;
        for s in &mut sales {
            s.payments = self.load_sale_payments(s.id).unwrap_or_default();
        }
        Ok(sales)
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

    /// Top productos más vendidos exclusivamente en el turno de caja activo.
    pub fn top_products_for_session(
        &self,
        session_id: i64,
        limit: i32,
    ) -> Result<Vec<ProductSalesStat>> {
        let mut stmt = self.conn.prepare(
            "SELECT si.product_name,
                    COALESCE(SUM(si.subtotal), 0.0) AS total_s,
                    COALESCE(SUM(si.units_deducted), 0) AS total_u
             FROM sale_items si
             INNER JOIN sales s ON s.id = si.sale_id
             WHERE s.cash_session_id = ?1 AND s.status = 'Completada'
             GROUP BY si.product_name
             ORDER BY total_s DESC
             LIMIT ?2",
        )?;
        let rows = stmt.query_map(params![session_id, limit], |row| {
            Ok(ProductSalesStat {
                name: row.get(0)?,
                total: round_money(row.get(1)?),
                units: row.get(2)?,
            })
        })?;
        rows.collect()
    }

    /// Ventas por categoría exclusivamente en el turno de caja activo.
    pub fn sales_by_category_for_session(&self, session_id: i64) -> Result<Vec<CategorySalesStat>> {
        let mut stmt = self.conn.prepare(
            "SELECT COALESCE(NULLIF(si.category_snapshot, ''), p.category, 'Otros') AS cat,
                    COALESCE(SUM(si.subtotal), 0.0) AS total_s,
                    COALESCE(SUM(si.units_deducted), 0) AS total_u
             FROM sale_items si
             INNER JOIN sales s ON s.id = si.sale_id
             LEFT JOIN products p ON p.id = si.product_id
             WHERE s.cash_session_id = ?1 AND s.status = 'Completada'
             GROUP BY cat
             ORDER BY total_s DESC",
        )?;
        let rows = stmt.query_map(params![session_id], |row| {
            Ok(CategorySalesStat {
                category: row.get(0)?,
                total: round_money(row.get(1)?),
                units: row.get(2)?,
            })
        })?;
        rows.collect()
    }
}

fn map_sale_row(row: &rusqlite::Row<'_>) -> Result<SaleRecord> {
    let method_str: String = row.get(2)?;
    let receipt_str: String = row.get(3)?;
    Ok(SaleRecord {
        id: row.get(0)?,
        created_at: row.get(1)?,
        payment_method: PaymentMethod::from_str(&method_str),
        receipt_type: ReceiptType::from_str(&receipt_str),
        discount: round_money(row.get(4)?),
        status: row.get(5)?,
        total: round_money(row.get(6)?),
        total_cost: round_money(row.get(7)?),
        cash_received: round_money(row.get(8)?),
        change_amount: round_money(row.get(9)?),
        items_count: row.get(10)?,
        customer_name: row.get(11)?,
        customer_dni: row.get(12)?,
        customer_phone: row.get(13)?,
        credit_amount: round_money(row.get(14)?),
        payments: Vec::new(),
    })
}
