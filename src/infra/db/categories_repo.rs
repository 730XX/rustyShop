use super::Database;
use crate::domain::product::CategoryRecord;
use rusqlite::{Result, params};

impl Database {
    pub fn list_categories(&self) -> Result<Vec<CategoryRecord>> {
        let mut stmt = self.conn.prepare(
            "SELECT c.id, c.name,
                    (SELECT COUNT(*) FROM products p WHERE p.active = 1 AND p.category = c.name) AS cnt
             FROM categories c
             ORDER BY c.sort_order ASC, c.name COLLATE NOCASE ASC",
        )?;
        let rows = stmt.query_map([], |row| {
            Ok(CategoryRecord {
                id: row.get(0)?,
                name: row.get(1)?,
                product_count: row.get::<_, i64>(2)?.max(0) as usize,
            })
        })?;
        rows.collect()
    }

    pub fn list_category_names(&self) -> Result<Vec<String>> {
        Ok(self
            .list_categories()?
            .into_iter()
            .map(|c| c.name)
            .collect())
    }

    pub fn create_category(&self, name: &str) -> Result<i64> {
        let clean = name.trim();
        let next_order: i32 = self
            .conn
            .query_row(
                "SELECT COALESCE(MAX(sort_order), 0) + 1 FROM categories",
                [],
                |r| r.get(0),
            )
            .unwrap_or(10);
        self.conn.execute(
            "INSERT INTO categories (name, sort_order) VALUES (?1, ?2)",
            params![clean, next_order],
        )?;
        Ok(self.conn.last_insert_rowid())
    }

    /// Renombra una categoría y actualiza atómicamente todos los productos que la usaban.
    pub fn rename_category(&self, id: i64, new_name: &str) -> Result<()> {
        let clean = new_name.trim();
        let tx = self.conn.unchecked_transaction()?;
        let old_name: String = tx.query_row(
            "SELECT name FROM categories WHERE id = ?1",
            params![id],
            |r| r.get(0),
        )?;
        tx.execute(
            "UPDATE categories SET name = ?1 WHERE id = ?2",
            params![clean, id],
        )?;
        tx.execute(
            "UPDATE products SET category = ?1 WHERE category = ?2",
            params![clean, old_name],
        )?;
        tx.commit()?;
        Ok(())
    }

    /// Elimina una categoría y reasigna sus productos a 'Otros' de forma atómica.
    pub fn delete_category(&self, id: i64) -> Result<()> {
        let tx = self.conn.unchecked_transaction()?;
        let old_name: String = tx.query_row(
            "SELECT name FROM categories WHERE id = ?1",
            params![id],
            |r| r.get(0),
        )?;
        if old_name.eq_ignore_ascii_case("Otros") {
            return Err(rusqlite::Error::InvalidParameterName(
                "La categoría 'Otros' no se puede eliminar.".into(),
            ));
        }
        tx.execute(
            "INSERT OR IGNORE INTO categories (name, sort_order) VALUES ('Otros', 999)",
            [],
        )?;
        tx.execute(
            "UPDATE products SET category = 'Otros' WHERE category = ?1",
            params![old_name],
        )?;
        tx.execute("DELETE FROM categories WHERE id = ?1", params![id])?;
        tx.commit()?;
        Ok(())
    }
}
