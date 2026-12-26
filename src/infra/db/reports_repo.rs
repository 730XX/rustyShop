use super::Database;
use crate::domain::cash::{CategorySalesStat, DateRangeReport, ProductSalesStat};
use crate::domain::money::round_money;
use crate::domain::sale::PaymentMethod;
use rusqlite::{Result, params};

impl Database {
    /// Genera un reporte agregado de ventas, ganancias, métodos de pago, compras/reposiciones,
    /// top productos, categorías y productos sin rotación desde `since_date` (`YYYY-MM-DD`) o todo el historial.
    pub fn get_date_range_report(&self, since_date: Option<&str>) -> Result<DateRangeReport> {
        let since = since_date.unwrap_or("");
        let mut rep = DateRangeReport::default();

        let mut stmt = self.conn.prepare(
            "SELECT id, payment_method, total, total_cost, credit_amount, change_amount
             FROM sales
             WHERE status = 'Completada'
               AND (?1 = '' OR substr(created_at, 1, 10) >= ?1)",
        )?;
        let sales_rows: Vec<(i64, String, f64, f64, f64, f64)> = stmt
            .query_map(params![since], |r| {
                Ok((
                    r.get(0)?,
                    r.get(1)?,
                    r.get(2)?,
                    r.get(3)?,
                    r.get(4)?,
                    r.get(5)?,
                ))
            })?
            .collect::<Result<Vec<_>>>()?;

        let mut pay_stmt = self
            .conn
            .prepare("SELECT method, amount FROM sale_payments WHERE sale_id = ?1")?;

        for (sale_id, method_str, total, cost, credit_amt, change_amt) in sales_rows {
            rep.sales_count += 1;
            rep.total_sales = round_money(rep.total_sales + total);
            rep.total_cost = round_money(rep.total_cost + cost);
            rep.credit_generated = round_money(rep.credit_generated + credit_amt);

            let sp_rows: Vec<(String, f64)> = pay_stmt
                .query_map(params![sale_id], |r| Ok((r.get(0)?, r.get(1)?)))?
                .collect::<Result<Vec<_>>>()?;

            if sp_rows.is_empty() {
                let paid_now = round_money((total - credit_amt).max(0.0));
                match PaymentMethod::from_str(&method_str) {
                    PaymentMethod::Efectivo => rep.cash_sales = round_money(rep.cash_sales + paid_now),
                    PaymentMethod::YapePlin => rep.yape_sales = round_money(rep.yape_sales + paid_now),
                    PaymentMethod::Tarjeta => rep.card_sales = round_money(rep.card_sales + paid_now),
                }
            } else {
                for (m_str, amt) in sp_rows {
                    match PaymentMethod::from_str(&m_str) {
                        PaymentMethod::Efectivo => rep.cash_sales = round_money(rep.cash_sales + amt),
                        PaymentMethod::YapePlin => rep.yape_sales = round_money(rep.yape_sales + amt),
                        PaymentMethod::Tarjeta => rep.card_sales = round_money(rep.card_sales + amt),
                    }
                }
                if change_amt > 0.004 {
                    rep.cash_sales = round_money((rep.cash_sales - change_amt).max(0.0));
                }
            }
        }

        rep.net_profit = round_money(rep.total_sales - rep.total_cost);
        rep.avg_ticket = if rep.sales_count > 0 {
            round_money(rep.total_sales / rep.sales_count as f64)
        } else {
            0.0
        };

        // Total invertido en reposiciones de stock en el rango
        rep.restock_cost = round_money(
            self.conn
                .query_row(
                    "SELECT COALESCE(SUM(total_cost), 0.0)
                     FROM stock_movements
                     WHERE kind = 'Reposición'
                       AND (?1 = '' OR substr(created_at, 1, 10) >= ?1)",
                    params![since],
                    |r| r.get(0),
                )
                .unwrap_or(0.0),
        );

        // Top 8 productos más vendidos
        let mut top_stmt = self.conn.prepare(
            "SELECT si.product_name,
                    COALESCE(SUM(si.subtotal), 0.0) AS total_s,
                    COALESCE(SUM(si.units_deducted), 0) AS total_u
             FROM sale_items si
             INNER JOIN sales s ON s.id = si.sale_id
             WHERE s.status = 'Completada'
               AND (?1 = '' OR substr(s.created_at, 1, 10) >= ?1)
             GROUP BY si.product_name
             ORDER BY total_s DESC
             LIMIT 8",
        )?;
        rep.top_products = top_stmt
            .query_map(params![since], |r| {
                Ok(ProductSalesStat {
                    name: r.get(0)?,
                    total: round_money(r.get(1)?),
                    units: r.get(2)?,
                })
            })?
            .collect::<Result<Vec<_>>>()?;

        // Ventas por categoría
        let mut cat_stmt = self.conn.prepare(
            "SELECT COALESCE(NULLIF(si.category_snapshot, ''), p.category, 'Otros') AS cat,
                    COALESCE(SUM(si.subtotal), 0.0) AS total_s,
                    COALESCE(SUM(si.units_deducted), 0) AS total_u
             FROM sale_items si
             INNER JOIN sales s ON s.id = si.sale_id
             LEFT JOIN products p ON p.id = si.product_id
             WHERE s.status = 'Completada'
               AND (?1 = '' OR substr(s.created_at, 1, 10) >= ?1)
             GROUP BY cat
             ORDER BY total_s DESC",
        )?;
        rep.category_sales = cat_stmt
            .query_map(params![since], |r| {
                Ok(CategorySalesStat {
                    category: r.get(0)?,
                    total: round_money(r.get(1)?),
                    units: r.get(2)?,
                })
            })?
            .collect::<Result<Vec<_>>>()?;

        // Productos activos con stock > 0 que NO tuvieron ventas en el periodo (estancados)
        let mut slow_stmt = self.conn.prepare(
            "SELECT p.name, p.stock_units
             FROM products p
             WHERE p.active = 1 AND p.stock_units > 0
               AND p.id NOT IN (
                   SELECT DISTINCT si.product_id
                   FROM sale_items si
                   INNER JOIN sales s ON s.id = si.sale_id
                   WHERE s.status = 'Completada'
                     AND si.product_id IS NOT NULL
                     AND (?1 = '' OR substr(s.created_at, 1, 10) >= ?1)
               )
             ORDER BY p.stock_units DESC
             LIMIT 8",
        )?;
        rep.slow_products = slow_stmt
            .query_map(params![since], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<Result<Vec<_>>>()?;

        Ok(rep)
    }
}
