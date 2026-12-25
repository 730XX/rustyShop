use crate::domain::product::Product;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SaleUnitMode {
    Unit,
    Pack,
}

impl SaleUnitMode {
    pub fn label(&self, pack_label: &str) -> String {
        match self {
            SaleUnitMode::Unit => "Unidad".to_string(),
            SaleUnitMode::Pack => {
                if pack_label.trim().is_empty() {
                    "Paquete".to_string()
                } else {
                    pack_label.to_string()
                }
            }
        }
    }
}

#[derive(Debug, Clone)]
pub struct CartItem {
    pub product: Product,
    pub mode: SaleUnitMode,
    pub quantity: i32,
}

impl CartItem {
    pub fn price_each(&self) -> f64 {
        match self.mode {
            SaleUnitMode::Unit => self.product.unit_price,
            SaleUnitMode::Pack => self.product.pack_price,
        }
    }

    pub fn subtotal(&self) -> f64 {
        self.price_each() * self.quantity as f64
    }

    pub fn units_deducted(&self) -> i32 {
        match self.mode {
            SaleUnitMode::Unit => self.quantity,
            SaleUnitMode::Pack => self.quantity * self.product.units_per_pack.max(1),
        }
    }

    pub fn cost_subtotal(&self) -> f64 {
        self.product.cost_price * self.units_deducted() as f64
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PaymentMethod {
    Efectivo,
    YapePlin,
    Tarjeta,
}

impl PaymentMethod {
    pub const ALL: &[Self] = &[Self::Efectivo, Self::YapePlin, Self::Tarjeta];

    pub fn as_str(&self) -> &'static str {
        match self {
            PaymentMethod::Efectivo => "Efectivo",
            PaymentMethod::YapePlin => "Yape / Plin",
            PaymentMethod::Tarjeta => "Tarjeta",
        }
    }

    pub fn from_str(s: &str) -> Self {
        match s {
            "Yape / Plin" | "YapePlin" => PaymentMethod::YapePlin,
            "Tarjeta" => PaymentMethod::Tarjeta,
            _ => PaymentMethod::Efectivo,
        }
    }
}

#[allow(dead_code)]
#[derive(Debug, Clone)]
pub struct SaleItemRecord {
    pub product_name: String,
    pub mode_label: String,
    pub quantity: i32,
    pub units_deducted: i32,
    pub unit_price: f64,
    pub subtotal: f64,
    pub cost_subtotal: f64,
}

#[derive(Debug, Clone)]
pub struct SaleRecord {
    pub id: i64,
    pub created_at: String,
    pub payment_method: PaymentMethod,
    pub total: f64,
    pub total_cost: f64,
    pub cash_received: f64,
    pub change_amount: f64,
    pub items_count: i32,
}

impl SaleRecord {
    pub fn profit(&self) -> f64 {
        self.total - self.total_cost
    }
}

