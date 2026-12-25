use super::Database;
use crate::domain::cash::{CashMovement, CashSession, DailySummary};
use crate::domain::sale::PaymentMethod;
use chrono::Local;
use rusqlite::{OptionalExtension, Result, params};

impl Database {
    pub fn get_open_cash_session(&self) -> Result<Option<CashSession>> {
        self.conn
            .query_row(
                "SELECT id, opened_at, closed_at, opening_amount, closing_amount, notes
                 FROM cash_sessions
                 WHERE closed_at IS NULL
                 ORDER BY id DESC
                 LIMIT 1",
                [],
                |row| {
                    Ok(CashSession {
                        id: row.get(0)?,
                        opened_at: row.get(1)?,
                        closed_at: row.get(2)?,
                        opening_amount: row.get(3)?,
                        closing_amount: row.get(4)?,
                        notes: row.get(5)?,
                    })
                },
            )
            .optional()
    }

    pub fn open_cash_session(&self, opening_amount: f64) -> Result<CashSession> {
        let now = Local::now().format("%Y-%m-%d %H:%M:%S").to_string();
        self.conn.execute(
            "INSERT INTO cash_sessions (opened_at, opening_amount, notes)
             VALUES (?1, ?2, '')",
            params![now, opening_amount],
        )?;
        let id = self.conn.last_insert_rowid();
        Ok(CashSession {
            id,
            opened_at: now,
            closed_at: None,
            opening_amount,
            closing_amount: None,
            notes: String::new(),
        })
    }

    pub fn close_cash_session(&self, id: i64, closing_amount: f64, notes: &str) -> Result<()> {
        let now = Local::now().format("%Y-%m-%d %H:%M:%S").to_string();
        self.conn.execute(
            "UPDATE cash_sessions
             SET closed_at = ?1, closing_amount = ?2, notes = ?3
             WHERE id = ?4",
            params![now, closing_amount, notes.trim(), id],
        )?;
        Ok(())
    }

    pub fn add_cash_movement(
        &self,
        session_id: i64,
        kind: &str,
        amount: f64,
        description: &str,
    ) -> Result<()> {
        let now = Local::now().format("%Y-%m-%d %H:%M:%S").to_string();
        self.conn.execute(
            "INSERT INTO cash_movements (session_id, created_at, kind, amount, description)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![session_id, now, kind, amount, description.trim()],
        )?;
        Ok(())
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
                amount: row.get(3)?,
                description: row.get(4)?,
            })
        })?;
        rows.collect()
    }

    pub fn get_daily_summary(&self) -> Result<DailySummary> {
        let today = Local::now().format("%Y-%m-%d").to_string();
        let like_pattern = format!("{today}%");

        let mut summary = DailySummary::default();

        let mut stmt = self.conn.prepare(
            "SELECT payment_method, total, total_cost
             FROM sales
             WHERE created_at LIKE ?1",
        )?;
        let rows = stmt.query_map(params![like_pattern], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, f64>(1)?,
                row.get::<_, f64>(2)?,
            ))
        })?;

        for row in rows {
            let (method_str, total, cost) = row?;
            summary.sales_count += 1;
            summary.total_sales += total;
            summary.total_cost += cost;
            match PaymentMethod::from_str(&method_str) {
                PaymentMethod::Efectivo => summary.cash_sales += total,
                PaymentMethod::YapePlin => summary.yape_sales += total,
                PaymentMethod::Tarjeta => summary.card_sales += total,
            }
        }
        summary.net_profit = summary.total_sales - summary.total_cost;

        if let Some(session) = self.get_open_cash_session()? {
            summary.opening_amount = session.opening_amount;
            let movements = self.list_cash_movements(session.id)?;
            for m in movements {
                if m.kind == "Ingreso" {
                    summary.manual_in += m.amount;
                } else {
                    summary.manual_out += m.amount;
                }
            }
        }

        summary.expected_cash =
            summary.opening_amount + summary.cash_sales + summary.manual_in - summary.manual_out;

        Ok(summary)
    }
}

