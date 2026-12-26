use super::Database;
use crate::domain::cash::{CashMovement, CashSession, CreditEntry, DailySummary};
use crate::domain::money::round_money;
use crate::domain::sale::PaymentMethod;
use chrono::{Local, Timelike};
use rusqlite::{Result, params};

fn current_shift_name() -> &'static str {
    match Local::now().hour() {
        5..=12 => "Turno Mañana",
        13..=18 => "Turno Tarde",
        _ => "Turno Noche",
    }
}

fn map_cash_session(row: &rusqlite::Row<'_>) -> Result<CashSession> {
    Ok(CashSession {
        id: row.get(0)?,
        opened_at: row.get(1)?,
        closed_at: row.get(2)?,
        user_name: row.get(3)?,
        shift_name: row.get(4)?,
        opening_amount: round_money(row.get(5)?),
        expected_cash: round_money(row.get(6)?),
        closing_amount: row.get::<_, Option<f64>>(7)?.map(round_money),
        difference: round_money(row.get(8)?),
        total_sales: round_money(row.get(9)?),
        cash_sales: round_money(row.get(10)?),
        yape_sales: round_money(row.get(11)?),
        card_sales: round_money(row.get(12)?),
        credits_collected: round_money(row.get(13)?),
        total_profit: round_money(row.get(14)?),
        sales_count: row.get(15)?,
        notes: row.get(16)?,
    })
}

const SESSION_SELECT: &str = "SELECT
    id, opened_at, closed_at, user_name, shift_name,
    opening_amount, expected_cash, closing_amount, difference,
    total_sales, cash_sales, yape_sales, card_sales,
    credits_collected, total_profit, sales_count, notes
 FROM cash_sessions";

impl Database {
    pub fn get_open_cash_session(&self) -> Result<Option<CashSession>> {
        let sql = format!("{SESSION_SELECT} WHERE closed_at IS NULL ORDER BY id DESC LIMIT 1");
        let mut stmt = self.conn.prepare(&sql)?;
        let mut rows = stmt.query_map([], map_cash_session)?;
        match rows.next() {
            Some(row) => Ok(Some(row?)),
            None => Ok(None),
        }
    }

    pub fn open_cash_session(&self, opening_amount: f64, user_name: &str) -> Result<i64> {
        let now = Local::now().format("%Y-%m-%d %H:%M:%S").to_string();
        let shift = current_shift_name();
        let clean_user = if user_name.trim().is_empty() {
            "Cajero Principal"
        } else {
            user_name.trim()
        };
        let amt = round_money(opening_amount.max(0.0));
        self.conn.execute(
            "INSERT INTO cash_sessions (
                opened_at, user_name, shift_name, opening_amount, expected_cash, notes
             ) VALUES (?1, ?2, ?3, ?4, ?4, '')",
            params![now, clean_user, shift, amt],
        )?;
        Ok(self.conn.last_insert_rowid())
    }

    pub fn close_cash_session(
        &self,
        session_id: i64,
        closing_amount: f64,
        notes: &str,
    ) -> Result<()> {
        let now = Local::now().format("%Y-%m-%d %H:%M:%S").to_string();
        let snap = self.get_session_summary(session_id)?;
        let closing = round_money(closing_amount.max(0.0));
        let diff = round_money(closing - snap.expected_cash);
        self.conn.execute(
            "UPDATE cash_sessions
             SET closed_at = ?1,
                 expected_cash = ?2,
                 closing_amount = ?3,
                 difference = ?4,
                 total_sales = ?5,
                 cash_sales = ?6,
                 yape_sales = ?7,
                 card_sales = ?8,
                 credits_collected = ?9,
                 total_profit = ?10,
                 sales_count = ?11,
                 notes = ?12
             WHERE id = ?13",
            params![
                now,
                snap.expected_cash,
                closing,
                diff,
                snap.total_sales,
                snap.cash_sales,
                snap.yape_sales,
                snap.card_sales,
                snap.credits_collected,
                snap.net_profit,
                snap.sales_count,
                notes,
                session_id
            ],
        )?;
        Ok(())
    }

    pub fn add_cash_movement(
        &self,
        session_id: i64,
        kind: &str,
        amount: f64,
        description: &str,
    ) -> Result<i64> {
        let now = Local::now().format("%Y-%m-%d %H:%M:%S").to_string();
        let amt = round_money(amount.max(0.0));
        self.conn.execute(
            "INSERT INTO cash_movements (session_id, created_at, kind, amount, description)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![session_id, now, kind, amt, description.trim()],
        )?;
        Ok(self.conn.last_insert_rowid())
    }

    pub fn list_closed_sessions(&self, limit: i32) -> Result<Vec<CashSession>> {
        let sql = format!(
            "{SESSION_SELECT} WHERE closed_at IS NOT NULL ORDER BY id DESC LIMIT ?1"
        );
        let mut stmt = self.conn.prepare(&sql)?;
        let rows = stmt.query_map(params![limit], map_cash_session)?;
        rows.collect()
    }

    pub fn list_cash_movements(&self, session_id: i64) -> Result<Vec<CashMovement>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, created_at, kind, amount, description
             FROM cash_movements
             WHERE session_id = ?1
             ORDER BY id DESC",
        )?;
        let rows = stmt.query_map(params![session_id], |row| {
            Ok(CashMovement {
                id: row.get(0)?,
                created_at: row.get(1)?,
                kind: row.get(2)?,
                amount: round_money(row.get(3)?),
                description: row.get(4)?,
            })
        })?;
        rows.collect()
    }

    /// Métricas aisladas estrictamente para un turno de caja (`cash_session_id`),
    /// con desglose real de pagos mixtos (`sale_payments`) y abonos de fiados (`credit_payments`).
    pub fn get_session_summary(&self, session_id: i64) -> Result<DailySummary> {
        let mut summary = DailySummary::default();

        summary.opening_amount = round_money(
            self.conn
                .query_row(
                    "SELECT opening_amount FROM cash_sessions WHERE id = ?1",
                    params![session_id],
                    |row| row.get(0),
                )
                .unwrap_or(0.0),
        );

        let mut stmt = self.conn.prepare(
            "SELECT id, payment_method, total, total_cost, credit_amount, change_amount
             FROM sales
             WHERE cash_session_id = ?1 AND status = 'Completada'",
        )?;
        let sales_rows: Vec<(i64, String, f64, f64, f64, f64)> = stmt
            .query_map(params![session_id], |row| {
                Ok((
                    row.get(0)?,
                    row.get(1)?,
                    row.get(2)?,
                    row.get(3)?,
                    row.get(4)?,
                    row.get(5)?,
                ))
            })?
            .collect::<Result<Vec<_>>>()?;

        let mut pay_stmt = self
            .conn
            .prepare("SELECT method, amount FROM sale_payments WHERE sale_id = ?1")?;

        for (sale_id, method_str, total, cost, credit_amt, change_amt) in sales_rows {
            summary.sales_count += 1;
            summary.total_sales = round_money(summary.total_sales + total);
            summary.total_cost = round_money(summary.total_cost + cost);

            let sp_rows: Vec<(String, f64)> = pay_stmt
                .query_map(params![sale_id], |r| Ok((r.get(0)?, r.get(1)?)))?
                .collect::<Result<Vec<_>>>()?;

            if sp_rows.is_empty() {
                // Compatibilidad con ventas antiguas previas a la tabla `sale_payments`
                let paid_now = round_money((total - credit_amt).max(0.0));
                match PaymentMethod::from_str(&method_str) {
                    PaymentMethod::Efectivo => {
                        summary.cash_sales = round_money(summary.cash_sales + paid_now)
                    }
                    PaymentMethod::YapePlin => {
                        summary.yape_sales = round_money(summary.yape_sales + paid_now)
                    }
                    PaymentMethod::Tarjeta => {
                        summary.card_sales = round_money(summary.card_sales + paid_now)
                    }
                }
            } else {
                for (m_str, amt) in sp_rows {
                    match PaymentMethod::from_str(&m_str) {
                        PaymentMethod::Efectivo => {
                            summary.cash_sales = round_money(summary.cash_sales + amt)
                        }
                        PaymentMethod::YapePlin => {
                            summary.yape_sales = round_money(summary.yape_sales + amt)
                        }
                        PaymentMethod::Tarjeta => {
                            summary.card_sales = round_money(summary.card_sales + amt)
                        }
                    }
                }
                // El vuelto siempre sale del efectivo en gaveta
                if change_amt > 0.004 {
                    summary.cash_sales = round_money((summary.cash_sales - change_amt).max(0.0));
                }
            }
        }
        summary.net_profit = round_money(summary.total_sales - summary.total_cost);

        // Abonos de fiados (parciales o totales) cobrados en efectivo durante ESTE turno
        let from_credit_payments: f64 = self
            .conn
            .query_row(
                "SELECT COALESCE(SUM(amount), 0.0)
                 FROM credit_payments
                 WHERE cash_session_id = ?1",
                params![session_id],
                |row| row.get(0),
            )
            .unwrap_or(0.0);

        // Compatibilidad con fiados cobrados antes de existir `credit_payments`
        let from_legacy_credits: f64 = self
            .conn
            .query_row(
                "SELECT COALESCE(SUM(amount), 0.0)
                 FROM credit_entries
                 WHERE paid = 1 AND paid_session_id = ?1
                   AND id NOT IN (SELECT credit_id FROM credit_payments)",
                params![session_id],
                |row| row.get(0),
            )
            .unwrap_or(0.0);

        summary.credits_collected = round_money(from_credit_payments + from_legacy_credits);

        for m in self.list_cash_movements(session_id)? {
            if m.kind == "Ingreso" {
                summary.manual_in = round_money(summary.manual_in + m.amount);
            } else {
                summary.manual_out = round_money(summary.manual_out + m.amount);
            }
        }

        summary.expected_cash = round_money(
            summary.opening_amount
                + summary.cash_sales
                + summary.credits_collected
                + summary.manual_in
                - summary.manual_out,
        );

        Ok(summary)
    }

    pub fn add_credit(
        &self,
        customer: &str,
        note: &str,
        amount: f64,
        created_session_id: Option<i64>,
    ) -> Result<i64> {
        let now = Local::now().format("%Y-%m-%d %H:%M:%S").to_string();
        let amt = round_money(amount.max(0.0));
        self.conn.execute(
            "INSERT INTO credit_entries (created_at, customer, note, amount, paid_amount, paid, created_session_id)
             VALUES (?1, ?2, ?3, ?4, 0.0, 0, ?5)",
            params![now, customer.trim(), note.trim(), amt, created_session_id],
        )?;
        Ok(self.conn.last_insert_rowid())
    }

    /// Registra un abono (parcial o total) a un fiado y lo asocia al turno de caja abierto.
    /// Devuelve el saldo restante del fiado.
    pub fn pay_credit(
        &self,
        credit_id: i64,
        pay_amount: f64,
        paid_session_id: i64,
    ) -> Result<f64> {
        let now = Local::now().format("%Y-%m-%d %H:%M:%S").to_string();
        let tx = self.conn.unchecked_transaction()?;

        let (total_amt, prev_paid): (f64, f64) = tx.query_row(
            "SELECT amount, paid_amount FROM credit_entries WHERE id = ?1",
            params![credit_id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;
        let remaining_before = round_money((total_amt - prev_paid).max(0.0));
        let applied = round_money(pay_amount.clamp(0.0, remaining_before));
        if applied <= 0.004 {
            return Ok(remaining_before);
        }

        tx.execute(
            "INSERT INTO credit_payments (credit_id, cash_session_id, created_at, amount)
             VALUES (?1, ?2, ?3, ?4)",
            params![credit_id, paid_session_id, now, applied],
        )?;

        let new_paid = round_money(prev_paid + applied);
        let remaining_after = round_money((total_amt - new_paid).max(0.0));
        let fully_paid = remaining_after <= 0.005;

        if fully_paid {
            tx.execute(
                "UPDATE credit_entries
                 SET paid_amount = amount, paid = 1, paid_at = ?1, paid_session_id = ?2
                 WHERE id = ?3",
                params![now, paid_session_id, credit_id],
            )?;
        } else {
            tx.execute(
                "UPDATE credit_entries SET paid_amount = ?1 WHERE id = ?2",
                params![new_paid, credit_id],
            )?;
        }

        tx.commit()?;
        Ok(remaining_after)
    }

    /// Cobra el saldo total pendiente de un fiado en una sola operación.
    pub fn mark_credit_paid(&self, id: i64, paid_session_id: i64) -> Result<()> {
        let (amount, paid_amount): (f64, f64) = self.conn.query_row(
            "SELECT amount, paid_amount FROM credit_entries WHERE id = ?1",
            params![id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;
        let remaining = round_money((amount - paid_amount).max(0.0));
        self.pay_credit(id, remaining, paid_session_id)?;
        Ok(())
    }

    pub fn list_pending_credits(&self) -> Result<Vec<CreditEntry>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, created_at, customer, customer_id, sale_id, note, amount, paid_amount
             FROM credit_entries
             WHERE paid = 0
             ORDER BY id DESC",
        )?;
        let rows = stmt.query_map([], map_credit_entry)?;
        rows.collect()
    }

    pub fn list_pending_credits_for_customer(&self, customer_id: i64) -> Result<Vec<CreditEntry>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, created_at, customer, customer_id, sale_id, note, amount, paid_amount
             FROM credit_entries
             WHERE paid = 0 AND customer_id = ?1
             ORDER BY id DESC",
        )?;
        let rows = stmt.query_map(params![customer_id], map_credit_entry)?;
        rows.collect()
    }
}

fn map_credit_entry(row: &rusqlite::Row<'_>) -> Result<CreditEntry> {
    Ok(CreditEntry {
        id: row.get(0)?,
        created_at: row.get(1)?,
        customer: row.get(2)?,
        customer_id: row.get(3)?,
        sale_id: row.get(4)?,
        note: row.get(5)?,
        amount: round_money(row.get(6)?),
        paid_amount: round_money(row.get(7)?),
    })
}
