use super::Database;
use crate::domain::product::{Product, ProductPresentation};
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
            let mut p = row?;
            if search_trimmed.is_empty()
                || p.name.to_lowercase().contains(&search_trimmed)
                || p.barcode.to_lowercase().contains(&search_trimmed)
                || p.category.to_lowercase().contains(&search_trimmed)
            {
                p.presentations = self.list_presentations(p.id).unwrap_or_default();
                products.push(p);
            }
        }
        Ok(products)
    }

    pub fn list_presentations(&self, product_id: i64) -> Result<Vec<ProductPresentation>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, label, units_per_pack, price
             FROM product_presentations
             WHERE product_id = ?1
             ORDER BY sort_order ASC, id ASC",
        )?;
        let rows = stmt.query_map(params![product_id], |r| {
            Ok(ProductPresentation {
                id: r.get(0)?,
                label: r.get(1)?,
                units_per_pack: r.get(2)?,
                price: r.get(3)?,
            })
        })?;
        rows.collect()
    }

    pub fn find_by_barcode(&self, barcode: &str) -> Result<Option<Product>> {
        let code = barcode.trim();
        if code.is_empty() {
            return Ok(None);
        }
        let mut opt = self
            .conn
            .query_row(
                "SELECT id, barcode, name, category, image_path, cost_price, unit_price, pack_price,
                        units_per_pack, pack_label, stock_units, min_stock
                 FROM products
                 WHERE active = 1 AND barcode = ?1
                 LIMIT 1",
                params![code],
                map_product,
            )
            .optional()?;
        if let Some(ref mut p) = opt {
            p.presentations = self.list_presentations(p.id).unwrap_or_default();
        }
        Ok(opt)
    }

    pub fn upsert_product(&self, product: &Product) -> Result<i64> {
        let first_pres = product.presentations.first();
        let legacy_pack_price = first_pres.map(|x| x.price).unwrap_or(product.pack_price);
        let legacy_units = first_pres
            .map(|x| x.units_per_pack.max(1))
            .unwrap_or(product.units_per_pack.max(1));
        let legacy_label = first_pres
            .map(|x| x.label.trim())
            .unwrap_or(product.pack_label.trim());

        let product_id = if product.id > 0 {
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
                    legacy_pack_price,
                    legacy_units,
                    legacy_label,
                    product.stock_units,
                    product.min_stock,
                    product.id,
                ],
            )?;
            product.id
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
                    legacy_pack_price,
                    legacy_units,
                    legacy_label,
                    product.stock_units,
                    product.min_stock,
                ],
            )?;
            self.conn.last_insert_rowid()
        };

        // Reemplaza la lista de presentaciones del producto
        self.conn.execute(
            "DELETE FROM product_presentations WHERE product_id = ?1",
            params![product_id],
        )?;
        for (order, pres) in product.presentations.iter().enumerate() {
            if !pres.label.trim().is_empty() && pres.price > 0.0 && pres.units_per_pack > 0 {
                self.conn.execute(
                    "INSERT INTO product_presentations (product_id, label, units_per_pack, price, sort_order)
                     VALUES (?1, ?2, ?3, ?4, ?5)",
                    params![
                        product_id,
                        pres.label.trim(),
                        pres.units_per_pack,
                        pres.price,
                        order as i32
                    ],
                )?;
            }
        }

        Ok(product_id)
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
        presentations: Vec::new(),
    })
}
