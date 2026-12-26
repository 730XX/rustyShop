use super::Database;
use crate::domain::customer::{Customer, CustomerSummary};
use crate::domain::money::round_money;
use chrono::Local;
use rusqlite::{Result, params};

impl Database {
    pub fn find_customer_by_dni(
        &self,
        dni: &str,
        exclude_id: Option<i64>,
    ) -> Result<Option<Customer>> {
        let clean = dni.trim();
        if clean.is_empty() {
            return Ok(None);
        }
        let mut stmt = self.conn.prepare(
            "SELECT id, first_name, last_name, dni, birth_date, phone, created_at
             FROM customers
             WHERE LOWER(TRIM(dni)) = LOWER(?1) AND (?2 IS NULL OR id != ?2)
             LIMIT 1",
        )?;
        let mut rows = stmt.query_map(params![clean, exclude_id], map_customer)?;
        match rows.next() {
            Some(r) => Ok(Some(r?)),
            None => Ok(None),
        }
    }

    pub fn create_customer(
        &self,
        first_name: &str,
        last_name: &str,
        dni: &str,
        birth_date: &str,
        phone: &str,
    ) -> Result<Customer> {
        let now = Local::now().format("%Y-%m-%d %H:%M:%S").to_string();
        self.conn.execute(
            "INSERT INTO customers (first_name, last_name, dni, birth_date, phone, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![
                first_name.trim(),
                last_name.trim(),
                dni.trim(),
                birth_date.trim(),
                phone.trim(),
                now
            ],
        )?;
        let id = self.conn.last_insert_rowid();
        Ok(Customer {
            id,
            first_name: first_name.trim().to_string(),
            last_name: last_name.trim().to_string(),
            dni: dni.trim().to_string(),
            birth_date: birth_date.trim().to_string(),
            phone: phone.trim().to_string(),
            created_at: now,
        })
    }

    pub fn update_customer(
        &self,
        id: i64,
        first_name: &str,
        last_name: &str,
        dni: &str,
        birth_date: &str,
        phone: &str,
    ) -> Result<Customer> {
        self.conn.execute(
            "UPDATE customers
             SET first_name = ?1, last_name = ?2, dni = ?3, birth_date = ?4, phone = ?5
             WHERE id = ?6",
            params![
                first_name.trim(),
                last_name.trim(),
                dni.trim(),
                birth_date.trim(),
                phone.trim(),
                id
            ],
        )?;
        let created_at: String = self
            .conn
            .query_row(
                "SELECT created_at FROM customers WHERE id = ?1",
                params![id],
                |row| row.get(0),
            )
            .unwrap_or_default();
        Ok(Customer {
            id,
            first_name: first_name.trim().to_string(),
            last_name: last_name.trim().to_string(),
            dni: dni.trim().to_string(),
            birth_date: birth_date.trim().to_string(),
            phone: phone.trim().to_string(),
            created_at,
        })
    }

    /// Búsqueda optimizada en SQL con `LIKE` y `LIMIT` (sin cargar toda la tabla en memoria).
    pub fn search_customers(&self, query: &str, limit: i32) -> Result<Vec<Customer>> {
        let q = query.trim().to_lowercase();
        if q.is_empty() {
            let mut stmt = self.conn.prepare(
                "SELECT id, first_name, last_name, dni, birth_date, phone, created_at
                 FROM customers
                 ORDER BY id DESC
                 LIMIT ?1",
            )?;
            let rows = stmt.query_map(params![limit], map_customer)?;
            return rows.collect();
        }
        let pattern = format!("%{q}%");
        let mut stmt = self.conn.prepare(
            "SELECT id, first_name, last_name, dni, birth_date, phone, created_at
             FROM customers
             WHERE LOWER(TRIM(first_name || ' ' || last_name)) LIKE ?1
                OR LOWER(dni) LIKE ?1
                OR LOWER(phone) LIKE ?1
             ORDER BY id DESC
             LIMIT ?2",
        )?;
        let rows = stmt.query_map(params![pattern, limit], map_customer)?;
        rows.collect()
    }

    /// Lista clientes con su deuda fiada pendiente y total comprado para el módulo de Clientes.
    pub fn list_customers_with_summary(&self, query: &str) -> Result<Vec<CustomerSummary>> {
        let q = query.trim().to_lowercase();
        let pattern = format!("%{q}%");
        let mut stmt = self.conn.prepare(
            "SELECT c.id, c.first_name, c.last_name, c.dni, c.birth_date, c.phone, c.created_at,
                    COALESCE((
                        SELECT SUM(MAX(0.0, ce.amount - ce.paid_amount))
                        FROM credit_entries ce
                        WHERE ce.paid = 0 AND ce.customer_id = c.id
                    ), 0.0) AS pending_debt,
                    COALESCE((
                        SELECT COUNT(*)
                        FROM sales s
                        WHERE s.customer_id = c.id AND s.status = 'Completada'
                    ), 0) AS sales_count,
                    COALESCE((
                        SELECT SUM(s.total)
                        FROM sales s
                        WHERE s.customer_id = c.id AND s.status = 'Completada'
                    ), 0.0) AS total_spent
             FROM customers c
             WHERE (?1 = '' OR LOWER(TRIM(c.first_name || ' ' || c.last_name)) LIKE ?2
                    OR LOWER(c.dni) LIKE ?2 OR LOWER(c.phone) LIKE ?2)
             ORDER BY pending_debt DESC, c.id DESC",
        )?;
        let rows = stmt.query_map(params![q, pattern], |row| {
            Ok(CustomerSummary {
                customer: map_customer(row)?,
                pending_debt: round_money(row.get(7)?),
                sales_count: row.get(8)?,
                total_spent: round_money(row.get(9)?),
            })
        })?;
        rows.collect()
    }
}

fn map_customer(row: &rusqlite::Row<'_>) -> Result<Customer> {
    Ok(Customer {
        id: row.get(0)?,
        first_name: row.get(1)?,
        last_name: row.get(2)?,
        dni: row.get(3)?,
        birth_date: row.get(4)?,
        phone: row.get(5)?,
        created_at: row.get(6)?,
    })
}
