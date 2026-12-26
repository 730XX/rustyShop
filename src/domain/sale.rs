use crate::domain::money::round_money;
use crate::domain::product::Product;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum SaleUnitMode {
    Unit,
    Presentation {
        label: String,
        units_per_pack: i32,
        price: f64,
    },
}

impl SaleUnitMode {
    pub fn label(&self) -> String {
        match self {
            SaleUnitMode::Unit => "Unidad".to_string(),
            SaleUnitMode::Presentation { label, .. } => {
                if label.trim().is_empty() {
                    "Paquete".to_string()
                } else {
                    label.clone()
                }
            }
        }
    }

    pub fn units_per_item(&self) -> i32 {
        match self {
            SaleUnitMode::Unit => 1,
            SaleUnitMode::Presentation { units_per_pack, .. } => (*units_per_pack).max(1),
        }
    }

    pub fn is_presentation(&self) -> bool {
        matches!(self, SaleUnitMode::Presentation { .. })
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
        match &self.mode {
            SaleUnitMode::Unit => self.product.unit_price,
            SaleUnitMode::Presentation { price, .. } => *price,
        }
    }

    pub fn subtotal(&self) -> f64 {
        round_money(self.price_each() * self.quantity as f64)
    }

    pub fn units_deducted(&self) -> i32 {
        self.quantity * self.mode.units_per_item()
    }

    pub fn cost_subtotal(&self) -> f64 {
        round_money(self.product.cost_price * self.units_deducted() as f64)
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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ReceiptType {
    Boleta,
    NotaVenta,
}

impl ReceiptType {
    pub fn as_str(&self) -> &'static str {
        match self {
            ReceiptType::Boleta => "Boleta de Venta",
            ReceiptType::NotaVenta => "Nota de Venta",
        }
    }

    pub fn from_str(s: &str) -> Self {
        match s {
            "Nota de Venta" | "NotaVenta" => ReceiptType::NotaVenta,
            _ => ReceiptType::Boleta,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SalePayment {
    pub method: PaymentMethod,
    pub amount: f64,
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
    pub receipt_type: ReceiptType,
    pub discount: f64,
    pub status: String,
    pub total: f64,
    pub total_cost: f64,
    pub cash_received: f64,
    pub change_amount: f64,
    pub items_count: i32,
    pub customer_name: String,
    pub customer_dni: String,
    #[allow(dead_code)]
    pub customer_phone: String,
    pub credit_amount: f64,
    pub payments: Vec<SalePayment>,
}

impl SaleRecord {
    pub fn profit(&self) -> f64 {
        round_money(self.total - self.total_cost)
    }

    pub fn is_voided(&self) -> bool {
        self.status == "Anulada"
    }
}
