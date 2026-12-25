use super::Database;
use crate::domain::product::Product;
use rusqlite::{OptionalExtension, Result, Row, params};

impl Database {
    pub fn list_products(&self, search: &str, category: &str) -> Result<Vec<Product>> {
        let mut sql = String::from(
            "SELECT id, barcode, name, category, image_path, cost_price, unit_price, pack_price,
                    units_per_pack, pack_label, stock_units, min_stock
             FROM products
             WHERE active = 1",
        );

        let search_trimmed = search.trim().to_lowercase();
        let filter_cat = category != "Todos" && !category.is_empty();

        if filter_cat {
            sql.push_str(" AND category = ?1");
        }
        sql.push_str(" ORDER BY name COLLATE NOCASE ASC");

        let mut stmt = self.conn.prepare(&sql)?;
        let rows = if filter_cat {
            stmt.query_map(params![category], map_product)?
        } else {
            stmt.query_map([], map_product)?
        };

        let mut products = Vec::new();
        for row in rows {
            let p = row?;
            if search_trimmed.is_empty()
                || p.name.to_lowercase().contains(&search_trimmed)
                || p.barcode.to_lowercase().contains(&search_trimmed)
                || p.category.to_lowercase().contains(&search_trimmed)
            {
                products.push(p);
            }
        }
        Ok(products)
    }

    pub fn find_by_barcode(&self, barcode: &str) -> Result<Option<Product>> {
        let code = barcode.trim();
        if code.is_empty() {
            return Ok(None);
        }
        self.conn
            .query_row(
                "SELECT id, barcode, name, category, image_path, cost_price, unit_price, pack_price,
                        units_per_pack, pack_label, stock_units, min_stock
                 FROM products
                 WHERE active = 1 AND barcode = ?1
                 LIMIT 1",
                params![code],
                map_product,
            )
            .optional()
    }

    pub fn upsert_product(&self, product: &Product) -> Result<i64> {
        if product.id > 0 {
            self.conn.execute(
                "UPDATE products
                 SET barcode = ?1, name = ?2, category = ?3, image_path = ?4, cost_price = ?5,
                     unit_price = ?6, pack_price = ?7, units_per_pack = ?8,
                     pack_label = ?9, stock_units = ?10, min_stock = ?11
                 WHERE id = ?12",
                params![
                    product.barcode.trim(),
                    product.name.trim(),
                    product.category.trim(),
                    product.image_path.trim(),
                    product.cost_price,
                    product.unit_price,
                    product.pack_price,
                    product.units_per_pack.max(1),
                    product.pack_label.trim(),
                    product.stock_units,
                    product.min_stock,
                    product.id,
                ],
            )?;
            Ok(product.id)
        } else {
            self.conn.execute(
                "INSERT INTO products (
                    barcode, name, category, image_path, cost_price, unit_price, pack_price,
                    units_per_pack, pack_label, stock_units, min_stock
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
                params![
                    product.barcode.trim(),
                    product.name.trim(),
                    product.category.trim(),
                    product.image_path.trim(),
                    product.cost_price,
                    product.unit_price,
                    product.pack_price,
                    product.units_per_pack.max(1),
                    product.pack_label.trim(),
                    product.stock_units,
                    product.min_stock,
                ],
            )?;
            Ok(self.conn.last_insert_rowid())
        }
    }

    pub fn delete_product(&self, id: i64) -> Result<()> {
        self.conn
            .execute("UPDATE products SET active = 0 WHERE id = ?1", params![id])?;
        Ok(())
    }

    pub fn adjust_stock(&self, id: i64, delta: i32) -> Result<()> {
        self.conn.execute(
            "UPDATE products SET stock_units = MAX(0, stock_units + ?1) WHERE id = ?2",
            params![delta, id],
        )?;
        Ok(())
    }

    pub fn low_stock_count(&self) -> Result<usize> {
        let count: i64 = self.conn.query_row(
            "SELECT COUNT(*) FROM products WHERE active = 1 AND stock_units <= min_stock",
            [],
            |r| r.get(0),
        )?;
        Ok(count as usize)
    }
}

fn map_product(row: &Row<'_>) -> Result<Product> {
    Ok(Product {
        id: row.get(0)?,
        barcode: row.get(1)?,
        name: row.get(2)?,
        category: row.get(3)?,
        image_path: row.get(4)?,
        cost_price: row.get(5)?,
        unit_price: row.get(6)?,
        pack_price: row.get(7)?,
        units_per_pack: row.get(8)?,
        pack_label: row.get(9)?,
        stock_units: row.get(10)?,
        min_stock: row.get(11)?,
    })
}
