use serde::{Deserialize, Serialize};
use std::path::PathBuf;

pub const PRODUCT_CATEGORIES: &[&str] = &[
    "Dulces",
    "Gaseosas",
    "Tecnopor",
    "Manualidades",
    "Snacks",
    "Útiles",
    "Otros",
];

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CategoryRecord {
    pub id: i64,
    pub name: String,
    pub product_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StockMovement {
    pub id: i64,
    pub product_id: Option<i64>,
    pub product_name: String,
    pub kind: String, // "Reposición" | "Venta" | "Anulación" | "Ajuste"
    pub qty_delta: i32,
    pub stock_before: i32,
    pub stock_after: i32,
    pub unit_cost: f64,
    pub total_cost: f64,
    pub supplier: String,
    pub note: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ProductPresentation {
    pub id: i64,
    pub label: String,
    pub units_per_pack: i32,
    pub price: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Product {
    pub id: i64,
    pub barcode: String,
    pub name: String,
    pub category: String,
    pub image_path: String,
    pub cost_price: f64,
    pub unit_price: f64,
    pub pack_price: f64,
    pub units_per_pack: i32,
    pub pack_label: String,
    pub stock_units: i32,
    pub min_stock: i32,
    #[serde(default)]
    pub presentations: Vec<ProductPresentation>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StockStatus {
    Ok,
    Low,
    Out,
}

impl Product {
    pub fn has_pack(&self) -> bool {
        !self.presentations.is_empty() || (self.pack_price > 0.0 && self.units_per_pack > 1)
    }

    #[allow(dead_code)]
    pub fn has_presentations(&self) -> bool {
        !self.presentations.is_empty()
    }

    pub fn stock_status(&self) -> StockStatus {
        if self.stock_units <= 0 {
            StockStatus::Out
        } else if self.stock_units <= self.min_stock {
            StockStatus::Low
        } else {
            StockStatus::Ok
        }
    }

    pub fn is_low_stock(&self) -> bool {
        self.stock_units <= self.min_stock
    }

    /// Resuelve la ruta física de la imagen del producto (propia o por categoría/nombre).
    pub fn resolved_image_path(&self) -> Option<PathBuf> {
        let candidate = if !self.image_path.trim().is_empty() {
            self.image_path.trim().to_string()
        } else {
            default_image_for_product(&self.name, &self.category).to_string()
        };
        resolve_asset_file(&candidate)
    }
}

/// Imagen representativa por categoría para las tarjetas de categoría del POS.
pub fn category_image_path(category: &str) -> Option<PathBuf> {
    let rel = match category {
        "Dulces" => "assets/products/dulces.jpg",
        "Gaseosas" => "assets/products/gaseosa_amarilla.jpg",
        "Tecnopor" => "assets/products/tecnopor.jpg",
        "Manualidades" => "assets/products/manualidades.jpg",
        "Snacks" => "assets/products/snacks.jpg",
        "Útiles" => "assets/products/utiles.jpg",
        _ => "assets/products/dulces.jpg",
    };
    resolve_asset_file(rel)
}

pub fn default_image_for_product(name: &str, category: &str) -> &'static str {
    let n = name.to_lowercase();
    if n.contains("inca") || n.contains("cifrut") {
        "assets/products/gaseosa_amarilla.jpg"
    } else if n.contains("coca") || n.contains("pepsi") || n.contains("kola negra") {
        "assets/products/gaseosa_cola.jpg"
    } else if n.contains("agua") || n.contains("san luis") || n.contains("cielo") {
        "assets/products/agua.jpg"
    } else if n.contains("sublime") || n.contains("oreo") || n.contains("chocolate") || n.contains("galleta") {
        "assets/products/chocolate.jpg"
    } else if n.contains("papa") || n.contains("lay") || n.contains("snack") || n.contains("chizito") {
        "assets/products/snacks.jpg"
    } else if n.contains("cuaderno") || n.contains("lápiz") || n.contains("lapiz") {
        "assets/products/utiles.jpg"
    } else {
        match category {
            "Dulces" => "assets/products/dulces.jpg",
            "Gaseosas" => "assets/products/gaseosa_amarilla.jpg",
            "Tecnopor" => "assets/products/tecnopor.jpg",
            "Manualidades" => "assets/products/manualidades.jpg",
            "Snacks" => "assets/products/snacks.jpg",
            "Útiles" => "assets/products/utiles.jpg",
            _ => "assets/products/dulces.jpg",
        }
    }
}

fn resolve_asset_file(rel_or_abs: &str) -> Option<PathBuf> {
    let p = PathBuf::from(rel_or_abs);
    if p.exists() {
        return Some(p);
    }
    if let Ok(exe) = std::env::current_exe()
        && let Some(dir) = exe.parent()
    {
        let beside_exe = dir.join(rel_or_abs);
        if beside_exe.exists() {
            return Some(beside_exe);
        }
    }
    None
}
