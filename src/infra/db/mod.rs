mod cash_repo;
mod products_repo;
mod sales_repo;

use rusqlite::{Connection, Result, params};
use std::path::PathBuf;

pub struct Database {
    pub(super) conn: Connection,
}

impl Database {
    pub fn open_default() -> Result<Self> {
        let db_path = default_db_path();
        let conn = Connection::open(db_path)?;
        conn.execute_batch(
            "PRAGMA journal_mode = WAL;
             PRAGMA foreign_keys = ON;",
        )?;
        let db = Self { conn };
        db.init_schema()?;
        db.seed_if_empty()?;
        Ok(db)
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
            );",
        )?;

        // Migración segura para bases de datos existentes sin la columna image_path
        let _ = self.conn.execute(
            "ALTER TABLE products ADD COLUMN image_path TEXT NOT NULL DEFAULT ''",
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
        Ok(())
    }
}

fn default_db_path() -> PathBuf {
    if let Ok(exe) = std::env::current_exe()
        && let Some(dir) = exe.parent()
    {
        let is_target_dir = dir
            .to_string_lossy()
            .to_lowercase()
            .contains("target\\debug");
        if !is_target_dir {
            return dir.join("rustshop.db");
        }
    }
    PathBuf::from("rustshop.db")
}
