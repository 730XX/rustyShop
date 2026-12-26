mod cash_repo;
mod categories_repo;
mod customers_repo;
mod kardex_repo;
mod products_repo;
mod reports_repo;
mod sales_repo;
#[cfg(test)]
mod tests;

use crate::infra::paths;
use chrono::Local;
use rusqlite::{Connection, Result, params};
use std::fs;
use std::path::PathBuf;

pub struct Database {
    pub(super) conn: Connection,
}

impl Database {
    pub fn open_default() -> Result<Self> {
        let db_path = paths::db_path();
        let conn = Connection::open(&db_path)?;
        conn.execute_batch(
            "PRAGMA journal_mode = WAL;
             PRAGMA foreign_keys = ON;
             PRAGMA busy_timeout = 5000;",
        )?;
        let db = Self { conn };
        db.init_schema()?;
        db.seed_if_empty()?;
        db.backup_daily_if_needed();
        Ok(db)
    }

    #[cfg(test)]
    pub fn open_in_memory() -> Result<Self> {
        let conn = Connection::open_in_memory()?;
        conn.execute_batch(
            "PRAGMA foreign_keys = ON;
             PRAGMA busy_timeout = 5000;",
        )?;
        let db = Self { conn };
        db.init_schema()?;
        Ok(db)
    }

    /// Crea un respaldo consistente (WAL-safe) de la BD en `backups/rustshop_YYYY-MM-DD.db`
    /// una vez al día y conserva los últimos 14 respaldos.
    fn backup_daily_if_needed(&self) {
        let dir = paths::backups_dir();
        if fs::create_dir_all(&dir).is_err() {
            return;
        }
        let today = Local::now().format("%Y-%m-%d").to_string();
        let target = dir.join(format!("rustshop_{today}.db"));
        if target.exists() {
            return;
        }
        let target_str = target.to_string_lossy().replace('\'', "''");
        let _ = self
            .conn
            .execute(&format!("VACUUM INTO '{target_str}'"), []);
        Self::prune_old_backups(&dir, 14);
    }

    /// Respaldo manual inmediato bajo demanda (desde Ajustes).
    pub fn backup_now(&self) -> std::result::Result<PathBuf, String> {
        let dir = paths::backups_dir();
        fs::create_dir_all(&dir).map_err(|e| format!("No se pudo crear carpeta backups: {e}"))?;
        let stamp = Local::now().format("%Y-%m-%d_%H-%M-%S").to_string();
        let target = dir.join(format!("rustshop_manual_{stamp}.db"));
        let target_str = target.to_string_lossy().replace('\'', "''");
        self.conn
            .execute(&format!("VACUUM INTO '{target_str}'"), [])
            .map_err(|e| format!("Error creando respaldo SQLite: {e}"))?;
        Self::prune_old_backups(&dir, 20);
        Ok(target)
    }

    fn prune_old_backups(dir: &PathBuf, keep: usize) {
        let Ok(entries) = fs::read_dir(dir) else {
            return;
        };
        let mut files: Vec<PathBuf> = entries
            .filter_map(|e| e.ok().map(|x| x.path()))
            .filter(|p| p.extension().is_some_and(|ext| ext == "db"))
            .collect();
        files.sort();
        if files.len() > keep {
            for old in &files[..files.len() - keep] {
                let _ = fs::remove_file(old);
            }
        }
    }

    /// Exporta todas las ventas a un archivo CSV compatible con Excel (UTF-8 con BOM).
    pub fn export_sales_csv(&self) -> std::result::Result<PathBuf, String> {
        let dir = paths::exports_dir();
        fs::create_dir_all(&dir).map_err(|e| format!("No se pudo crear carpeta exports: {e}"))?;
        let stamp = Local::now().format("%Y-%m-%d_%H-%M-%S").to_string();
        let path = dir.join(format!("ventas_{stamp}.csv"));

        let mut stmt = self
            .conn
            .prepare(
                "SELECT id, created_at, receipt_type, status, customer_name, customer_dni,
                        payment_method, total, discount, credit_amount, total_cost, items_count
                 FROM sales
                 ORDER BY id DESC",
            )
            .map_err(|e| format!("Error consultando ventas: {e}"))?;

        let mut csv = String::from("\u{FEFF}ID,Fecha,Comprobante,Estado,Cliente,DNI,MetodoPago,Total,Descuento,Fiado,Costo,Items\n");
        let rows = stmt
            .query_map([], |r| {
                Ok((
                    r.get::<_, i64>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, String>(3)?,
                    r.get::<_, String>(4)?,
                    r.get::<_, String>(5)?,
                    r.get::<_, String>(6)?,
                    r.get::<_, f64>(7)?,
                    r.get::<_, f64>(8)?,
                    r.get::<_, f64>(9)?,
                    r.get::<_, f64>(10)?,
                    r.get::<_, i32>(11)?,
                ))
            })
            .map_err(|e| format!("Error leyendo ventas: {e}"))?;

        for row in rows.flatten() {
            csv.push_str(&format!(
                "{},{},{},{},{},{},{},{:.2},{:.2},{:.2},{:.2},{}\n",
                row.0,
                csv_escape(&row.1),
                csv_escape(&row.2),
                csv_escape(&row.3),
                csv_escape(&row.4),
                csv_escape(&row.5),
                csv_escape(&row.6),
                row.7,
                row.8,
                row.9,
                row.10,
                row.11
            ));
        }

        fs::write(&path, csv).map_err(|e| format!("Error escribiendo CSV: {e}"))?;
        Ok(path)
    }

    /// Exporta el inventario activo a un archivo CSV compatible con Excel (UTF-8 con BOM).
    pub fn export_inventory_csv(&self) -> std::result::Result<PathBuf, String> {
        let dir = paths::exports_dir();
        fs::create_dir_all(&dir).map_err(|e| format!("No se pudo crear carpeta exports: {e}"))?;
        let stamp = Local::now().format("%Y-%m-%d_%H-%M-%S").to_string();
        let path = dir.join(format!("inventario_{stamp}.csv"));

        let mut stmt = self
            .conn
            .prepare(
                "SELECT id, barcode, name, category, cost_price, unit_price, stock_units, min_stock
                 FROM products
                 WHERE active = 1
                 ORDER BY category ASC, name ASC",
            )
            .map_err(|e| format!("Error consultando inventario: {e}"))?;

        let mut csv = String::from("\u{FEFF}ID,CodigoBarras,Producto,Categoria,Costo,PrecioUnitario,Stock,StockMinimo\n");
        let rows = stmt
            .query_map([], |r| {
                Ok((
                    r.get::<_, i64>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, String>(3)?,
                    r.get::<_, f64>(4)?,
                    r.get::<_, f64>(5)?,
                    r.get::<_, i32>(6)?,
                    r.get::<_, i32>(7)?,
                ))
            })
            .map_err(|e| format!("Error leyendo inventario: {e}"))?;

        for row in rows.flatten() {
            csv.push_str(&format!(
                "{},{},{},{},{:.2},{:.2},{},{}\n",
                row.0,
                csv_escape(&row.1),
                csv_escape(&row.2),
                csv_escape(&row.3),
                row.4,
                row.5,
                row.6,
                row.7
            ));
        }

        fs::write(&path, csv).map_err(|e| format!("Error escribiendo CSV: {e}"))?;
        Ok(path)
    }

    fn init_schema(&self) -> Result<()> {
        self.conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS products (
                id              INTEGER PRIMARY KEY AUTOINCREMENT,
                barcode         TEXT NOT NULL DEFAULT '',
                name            TEXT NOT NULL,
                category        TEXT NOT NULL DEFAULT 'Otros',
                image_path      TEXT NOT NULL DEFAULT '',
                cost_price      REAL NOT NULL DEFAULT 0.0,
                unit_price      REAL NOT NULL DEFAULT 0.0,
                pack_price      REAL NOT NULL DEFAULT 0.0,
                units_per_pack  INTEGER NOT NULL DEFAULT 1,
                pack_label      TEXT NOT NULL DEFAULT 'Paquete',
                stock_units     INTEGER NOT NULL DEFAULT 0,
                min_stock       INTEGER NOT NULL DEFAULT 5,
                active          INTEGER NOT NULL DEFAULT 1
            );

            CREATE INDEX IF NOT EXISTS idx_products_barcode ON products(barcode);
            CREATE INDEX IF NOT EXISTS idx_products_category ON products(category);

            CREATE TABLE IF NOT EXISTS sales (
                id              INTEGER PRIMARY KEY AUTOINCREMENT,
                created_at      TEXT NOT NULL,
                payment_method  TEXT NOT NULL,
                total           REAL NOT NULL,
                total_cost      REAL NOT NULL,
                cash_received   REAL NOT NULL,
                change_amount   REAL NOT NULL,
                items_count     INTEGER NOT NULL
            );

            CREATE TABLE IF NOT EXISTS sale_items (
                id              INTEGER PRIMARY KEY AUTOINCREMENT,
                sale_id         INTEGER NOT NULL REFERENCES sales(id) ON DELETE CASCADE,
                product_id      INTEGER,
                product_name    TEXT NOT NULL,
                mode_label      TEXT NOT NULL,
                quantity        INTEGER NOT NULL,
                units_deducted  INTEGER NOT NULL,
                unit_price      REAL NOT NULL,
                subtotal        REAL NOT NULL,
                cost_subtotal   REAL NOT NULL
            );

            CREATE TABLE IF NOT EXISTS cash_sessions (
                id              INTEGER PRIMARY KEY AUTOINCREMENT,
                opened_at       TEXT NOT NULL,
                closed_at       TEXT,
                opening_amount  REAL NOT NULL DEFAULT 0.0,
                closing_amount  REAL,
                notes           TEXT NOT NULL DEFAULT ''
            );

            CREATE TABLE IF NOT EXISTS cash_movements (
                id              INTEGER PRIMARY KEY AUTOINCREMENT,
                session_id      INTEGER NOT NULL REFERENCES cash_sessions(id) ON DELETE CASCADE,
                created_at      TEXT NOT NULL,
                kind            TEXT NOT NULL,
                amount          REAL NOT NULL,
                description     TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS app_settings (
                key             TEXT PRIMARY KEY,
                value           TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS credit_entries (
                id              INTEGER PRIMARY KEY AUTOINCREMENT,
                created_at      TEXT NOT NULL,
                customer        TEXT NOT NULL,
                note            TEXT NOT NULL DEFAULT '',
                amount          REAL NOT NULL,
                paid            INTEGER NOT NULL DEFAULT 0,
                paid_at         TEXT
            );

            CREATE TABLE IF NOT EXISTS product_presentations (
                id              INTEGER PRIMARY KEY AUTOINCREMENT,
                product_id      INTEGER NOT NULL REFERENCES products(id) ON DELETE CASCADE,
                label           TEXT NOT NULL,
                units_per_pack  INTEGER NOT NULL DEFAULT 1,
                price           REAL NOT NULL DEFAULT 0.0,
                sort_order      INTEGER NOT NULL DEFAULT 0
            );

            CREATE INDEX IF NOT EXISTS idx_presentations_product ON product_presentations(product_id);

            CREATE TABLE IF NOT EXISTS customers (
                id              INTEGER PRIMARY KEY AUTOINCREMENT,
                first_name      TEXT NOT NULL,
                last_name       TEXT NOT NULL DEFAULT '',
                dni             TEXT NOT NULL DEFAULT '',
                birth_date      TEXT NOT NULL DEFAULT '',
                phone           TEXT NOT NULL DEFAULT '',
                created_at      TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS sale_payments (
                id              INTEGER PRIMARY KEY AUTOINCREMENT,
                sale_id         INTEGER NOT NULL REFERENCES sales(id) ON DELETE CASCADE,
                method          TEXT NOT NULL,
                amount          REAL NOT NULL
            );

            CREATE TABLE IF NOT EXISTS credit_payments (
                id              INTEGER PRIMARY KEY AUTOINCREMENT,
                credit_id       INTEGER NOT NULL REFERENCES credit_entries(id) ON DELETE CASCADE,
                cash_session_id INTEGER REFERENCES cash_sessions(id),
                created_at      TEXT NOT NULL,
                amount          REAL NOT NULL
            );

            CREATE INDEX IF NOT EXISTS idx_sale_payments_sale ON sale_payments(sale_id);
            CREATE INDEX IF NOT EXISTS idx_credit_payments_credit ON credit_payments(credit_id);
            CREATE INDEX IF NOT EXISTS idx_credit_payments_session ON credit_payments(cash_session_id);
            CREATE INDEX IF NOT EXISTS idx_customers_dni ON customers(dni);
            CREATE INDEX IF NOT EXISTS idx_customers_name ON customers(first_name, last_name);
            CREATE INDEX IF NOT EXISTS idx_credit_entries_paid ON credit_entries(paid);

            CREATE TABLE IF NOT EXISTS categories (
                id              INTEGER PRIMARY KEY AUTOINCREMENT,
                name            TEXT NOT NULL UNIQUE,
                sort_order      INTEGER NOT NULL DEFAULT 0
            );

            CREATE TABLE IF NOT EXISTS stock_movements (
                id              INTEGER PRIMARY KEY AUTOINCREMENT,
                product_id      INTEGER REFERENCES products(id) ON DELETE SET NULL,
                product_name    TEXT NOT NULL,
                kind            TEXT NOT NULL,
                qty_delta       INTEGER NOT NULL,
                unit_cost       REAL NOT NULL DEFAULT 0.0,
                total_cost      REAL NOT NULL DEFAULT 0.0,
                supplier        TEXT NOT NULL DEFAULT '',
                note            TEXT NOT NULL DEFAULT '',
                created_at      TEXT NOT NULL
            );

            CREATE INDEX IF NOT EXISTS idx_stock_movements_created ON stock_movements(created_at);
            CREATE INDEX IF NOT EXISTS idx_stock_movements_product ON stock_movements(product_id);",
        )?;

        // Migraciones seguras para bases de datos existentes (no borran datos previos)
        let migrations = [
            "ALTER TABLE products ADD COLUMN image_path TEXT NOT NULL DEFAULT ''",
            "ALTER TABLE sales ADD COLUMN cash_session_id INTEGER REFERENCES cash_sessions(id)",
            "ALTER TABLE sales ADD COLUMN discount REAL NOT NULL DEFAULT 0.0",
            "ALTER TABLE sales ADD COLUMN status TEXT NOT NULL DEFAULT 'Completada'",
            "ALTER TABLE sale_items ADD COLUMN category_snapshot TEXT NOT NULL DEFAULT 'Otros'",
            "ALTER TABLE cash_sessions ADD COLUMN user_name TEXT NOT NULL DEFAULT 'Cajero Principal'",
            "ALTER TABLE cash_sessions ADD COLUMN shift_name TEXT NOT NULL DEFAULT 'Turno Mañana'",
            "ALTER TABLE cash_sessions ADD COLUMN expected_cash REAL NOT NULL DEFAULT 0.0",
            "ALTER TABLE cash_sessions ADD COLUMN difference REAL NOT NULL DEFAULT 0.0",
            "ALTER TABLE cash_sessions ADD COLUMN total_sales REAL NOT NULL DEFAULT 0.0",
            "ALTER TABLE cash_sessions ADD COLUMN cash_sales REAL NOT NULL DEFAULT 0.0",
            "ALTER TABLE cash_sessions ADD COLUMN yape_sales REAL NOT NULL DEFAULT 0.0",
            "ALTER TABLE cash_sessions ADD COLUMN card_sales REAL NOT NULL DEFAULT 0.0",
            "ALTER TABLE cash_sessions ADD COLUMN credits_collected REAL NOT NULL DEFAULT 0.0",
            "ALTER TABLE cash_sessions ADD COLUMN total_profit REAL NOT NULL DEFAULT 0.0",
            "ALTER TABLE cash_sessions ADD COLUMN sales_count INTEGER NOT NULL DEFAULT 0",
            "ALTER TABLE credit_entries ADD COLUMN created_session_id INTEGER REFERENCES cash_sessions(id)",
            "ALTER TABLE credit_entries ADD COLUMN paid_session_id INTEGER REFERENCES cash_sessions(id)",
            "ALTER TABLE credit_entries ADD COLUMN customer_id INTEGER REFERENCES customers(id)",
            "ALTER TABLE credit_entries ADD COLUMN sale_id INTEGER REFERENCES sales(id)",
            "ALTER TABLE sales ADD COLUMN customer_id INTEGER REFERENCES customers(id)",
            "ALTER TABLE sales ADD COLUMN customer_name TEXT NOT NULL DEFAULT 'CLIENTE GENÉRICO'",
            "ALTER TABLE sales ADD COLUMN customer_dni TEXT NOT NULL DEFAULT ''",
            "ALTER TABLE sales ADD COLUMN customer_phone TEXT NOT NULL DEFAULT ''",
            "ALTER TABLE sales ADD COLUMN credit_amount REAL NOT NULL DEFAULT 0.0",
            "ALTER TABLE sales ADD COLUMN receipt_type TEXT NOT NULL DEFAULT 'Boleta de Venta'",
            "ALTER TABLE sales ADD COLUMN voided_at TEXT",
            "ALTER TABLE credit_entries ADD COLUMN paid_amount REAL NOT NULL DEFAULT 0.0",
            "ALTER TABLE stock_movements ADD COLUMN stock_before INTEGER NOT NULL DEFAULT 0",
            "ALTER TABLE stock_movements ADD COLUMN stock_after INTEGER NOT NULL DEFAULT 0",
        ];
        for sql in migrations {
            let _ = self.conn.execute(sql, []);
        }
        let _ = self.conn.execute(
            "UPDATE credit_entries SET paid_amount = amount WHERE paid = 1 AND paid_amount = 0.0",
            [],
        );
        let _ = self.conn.execute(
            "CREATE INDEX IF NOT EXISTS idx_credit_entries_customer ON credit_entries(customer_id)",
            [],
        );
        let _ = self.conn.execute(
            "CREATE INDEX IF NOT EXISTS idx_sales_session ON sales(cash_session_id)",
            [],
        );

        // Migración automática única: pasar paquetes legacy (`pack_price > 0`) a `product_presentations`
        let pres_count: i64 = self
            .conn
            .query_row("SELECT COUNT(*) FROM product_presentations", [], |r| r.get(0))
            .unwrap_or(0);
        if pres_count == 0 {
            let _ = self.conn.execute(
                "INSERT INTO product_presentations (product_id, label, units_per_pack, price, sort_order)
                 SELECT id,
                        CASE WHEN TRIM(pack_label) = '' THEN 'Paquete' ELSE pack_label END,
                        units_per_pack,
                        pack_price,
                        0
                 FROM products
                 WHERE active = 1 AND pack_price > 0.0 AND units_per_pack > 1",
                [],
            );
        }

        // Sembrar categorías base si la tabla está vacía y sincronizar categorías existentes en productos
        let cat_count: i64 = self
            .conn
            .query_row("SELECT COUNT(*) FROM categories", [], |r| r.get(0))
            .unwrap_or(0);
        if cat_count == 0 {
            for (i, &cat) in crate::domain::product::PRODUCT_CATEGORIES.iter().enumerate() {
                let _ = self.conn.execute(
                    "INSERT OR IGNORE INTO categories (name, sort_order) VALUES (?1, ?2)",
                    params![cat, i as i32],
                );
            }
        }
        let _ = self.conn.execute(
            "INSERT OR IGNORE INTO categories (name, sort_order)
             SELECT DISTINCT TRIM(category), 99
             FROM products
             WHERE active = 1 AND TRIM(category) != ''",
            [],
        );

        Ok(())
    }

    pub fn get_setting(&self, key: &str) -> Option<String> {
        self.conn
            .query_row(
                "SELECT value FROM app_settings WHERE key = ?1",
                params![key],
                |row| row.get(0),
            )
            .ok()
    }

    pub fn set_setting(&self, key: &str, value: &str) -> Result<()> {
        self.conn.execute(
            "INSERT INTO app_settings (key, value) VALUES (?1, ?2)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![key, value],
        )?;
        // Sembrar categorías base si la tabla está vacía y sincronizar categorías existentes en productos
        let cat_count: i64 = self
            .conn
            .query_row("SELECT COUNT(*) FROM categories", [], |r| r.get(0))
            .unwrap_or(0);
        if cat_count == 0 {
            for (i, &cat) in crate::domain::product::PRODUCT_CATEGORIES.iter().enumerate() {
                let _ = self.conn.execute(
                    "INSERT OR IGNORE INTO categories (name, sort_order) VALUES (?1, ?2)",
                    params![cat, i as i32],
                );
            }
        }
        let _ = self.conn.execute(
            "INSERT OR IGNORE INTO categories (name, sort_order)
             SELECT DISTINCT TRIM(category), 99
             FROM products
             WHERE active = 1 AND TRIM(category) != ''",
            [],
        );

        Ok(())
    }

    fn seed_if_empty(&self) -> Result<()> {
        let count: i64 = self
            .conn
            .query_row("SELECT COUNT(*) FROM products", [], |row| row.get(0))?;
        if count > 0 {
            return Ok(());
        }

        let seed_products = [
            ("7750885001234", "Sublime Clásico 30g", "Dulces", "assets/products/chocolate.jpg", 1.10, 1.50, 32.00, 24, "Caja", 48, 10),
            ("7750885004563", "Galleta Oreo Original 36g", "Dulces", "assets/products/chocolate.jpg", 1.00, 1.50, 16.00, 12, "Paquete", 36, 8),
            ("", "Chupetín Globo Pop", "Dulces", "assets/products/dulces.jpg", 0.30, 0.50, 10.00, 24, "Bolsa", 60, 15),
            ("", "Caramelos de Limón", "Dulces", "assets/products/dulces.jpg", 0.08, 0.20, 12.00, 100, "Bolsa", 150, 30),
            ("7750182001014", "Inca Kola 500ml", "Gaseosas", "assets/products/gaseosa_amarilla.jpg", 2.20, 3.00, 32.00, 12, "Paquete", 24, 6),
            ("7750182001021", "Coca-Cola 500ml", "Gaseosas", "assets/products/gaseosa_cola.jpg", 2.20, 3.00, 32.00, 12, "Paquete", 18, 6),
            ("7750182003056", "Agua San Luis 625ml", "Gaseosas", "assets/products/agua.jpg", 1.20, 2.00, 20.00, 12, "Paquete", 20, 6),
            ("7750182004121", "Cifrut Citrus 500ml", "Gaseosas", "assets/products/gaseosa_amarilla.jpg", 1.30, 2.00, 18.00, 12, "Paquete", 15, 5),
            ("", "Vaso Tecnopor 7oz", "Tecnopor", "assets/products/tecnopor.jpg", 0.08, 0.20, 3.50, 25, "Paquete", 125, 25),
            ("", "Plato Tecnopor #7", "Tecnopor", "assets/products/tecnopor.jpg", 0.14, 0.30, 11.00, 50, "Paquete", 100, 25),
            ("", "Taper Tecnopor C1 (con tapa)", "Tecnopor", "assets/products/tecnopor.jpg", 0.28, 0.50, 10.50, 25, "Paquete", 40, 15),
            ("", "Plancha Tecnopor 1/2 pulg.", "Tecnopor", "assets/products/tecnopor.jpg", 2.50, 4.00, 0.0, 1, "Unidad", 8, 3),
            ("7751234000111", "Silicona Líquida 100ml", "Manualidades", "assets/products/manualidades.jpg", 2.80, 4.50, 48.00, 12, "Docena", 14, 4),
            ("", "Cartulina Escolar (Colores)", "Manualidades", "assets/products/manualidades.jpg", 0.45, 0.80, 8.00, 12, "Docena", 35, 10),
            ("", "Papel Crepé (Pliego)", "Manualidades", "assets/products/manualidades.jpg", 0.40, 0.80, 7.50, 12, "Docena", 22, 8),
            ("7751234000222", "Goma en Barra 21g", "Manualidades", "assets/products/manualidades.jpg", 1.80, 3.00, 30.00, 12, "Caja", 10, 4),
            ("7751234000333", "Cinta Masking Tape 1\"", "Manualidades", "assets/products/manualidades.jpg", 2.20, 3.50, 0.0, 1, "Unidad", 5, 5),
            ("7750885009999", "Papas Lay's Clásicas 36g", "Snacks", "assets/products/snacks.jpg", 1.40, 2.00, 20.00, 12, "Tira", 12, 4),
            ("", "Cuaderno A4 Rayado 100h", "Útiles", "assets/products/utiles.jpg", 3.50, 5.50, 58.00, 12, "Docena", 4, 5),
        ];

        let tx = self.conn.unchecked_transaction()?;
        {
            let mut stmt = tx.prepare(
                "INSERT INTO products (
                    barcode, name, category, image_path, cost_price, unit_price, pack_price,
                    units_per_pack, pack_label, stock_units, min_stock
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
            )?;
            for p in seed_products {
                stmt.execute(params![
                    p.0, p.1, p.2, p.3, p.4, p.5, p.6, p.7, p.8, p.9, p.10
                ])?;
            }
        }
        tx.commit()?;
        // Sembrar categorías base si la tabla está vacía y sincronizar categorías existentes en productos
        let cat_count: i64 = self
            .conn
            .query_row("SELECT COUNT(*) FROM categories", [], |r| r.get(0))
            .unwrap_or(0);
        if cat_count == 0 {
            for (i, &cat) in crate::domain::product::PRODUCT_CATEGORIES.iter().enumerate() {
                let _ = self.conn.execute(
                    "INSERT OR IGNORE INTO categories (name, sort_order) VALUES (?1, ?2)",
                    params![cat, i as i32],
                );
            }
        }
        let _ = self.conn.execute(
            "INSERT OR IGNORE INTO categories (name, sort_order)
             SELECT DISTINCT TRIM(category), 99
             FROM products
             WHERE active = 1 AND TRIM(category) != ''",
            [],
        );

        Ok(())
    }
}

fn csv_escape(s: &str) -> String {
    if s.contains(',') || s.contains('"') || s.contains('\n') {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}
