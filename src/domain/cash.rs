#[allow(dead_code)]
#[derive(Debug, Clone)]
pub struct CashSession {
    pub id: i64,
    pub opened_at: String,
    pub closed_at: Option<String>,
    pub user_name: String,
    pub shift_name: String,
    pub opening_amount: f64,
    pub expected_cash: f64,
    pub closing_amount: Option<f64>,
    pub difference: f64,
    pub total_sales: f64,
    pub cash_sales: f64,
    pub yape_sales: f64,
    pub card_sales: f64,
    pub credits_collected: f64,
    pub total_profit: f64,
    pub sales_count: i32,
    pub notes: String,
}

#[allow(dead_code)]
#[derive(Debug, Clone)]
pub struct CashMovement {
    pub id: i64,
    pub created_at: String,
    pub kind: String, // "Ingreso" | "Egreso"
    pub amount: f64,
    pub description: String,
}

/// Métricas del turno de caja activo (aisladas estrictamente por `cash_session_id`),
/// o totales del día cuando se consulta para el header global.
#[derive(Debug, Clone, Default)]
pub struct DailySummary {
    pub sales_count: i32,
    pub total_sales: f64,
    pub total_cost: f64,
    pub net_profit: f64,
    pub cash_sales: f64,
    pub yape_sales: f64,
    pub card_sales: f64,
    pub credits_collected: f64,
    pub manual_in: f64,
    pub manual_out: f64,
    pub opening_amount: f64,
    pub expected_cash: f64,
}

use crate::domain::money::round_money;

#[derive(Debug, Clone)]
pub struct CreditEntry {
    pub id: i64,
    pub created_at: String,
    pub customer: String,
    pub customer_id: Option<i64>,
    pub sale_id: Option<i64>,
    pub note: String,
    pub amount: f64,
    pub paid_amount: f64,
}

impl CreditEntry {
    pub fn remaining(&self) -> f64 {
        round_money((self.amount - self.paid_amount).max(0.0))
    }
}

#[derive(Debug, Clone)]
pub struct ProductSalesStat {
    pub name: String,
    pub total: f64,
    pub units: i32,
}

#[derive(Debug, Clone)]
pub struct CategorySalesStat {
    pub category: String,
    pub total: f64,
    pub units: i32,
}

#[derive(Debug, Clone, Default)]
pub struct DateRangeReport {
    pub sales_count: i32,
    pub total_sales: f64,
    pub total_cost: f64,
    pub net_profit: f64,
    pub avg_ticket: f64,
    pub cash_sales: f64,
    pub yape_sales: f64,
    pub card_sales: f64,
    pub credit_generated: f64,
    pub restock_cost: f64,
    pub top_products: Vec<ProductSalesStat>,
    pub category_sales: Vec<CategorySalesStat>,
    pub slow_products: Vec<(String, i32)>, // (name, stock_units) sin ventas en el periodo
}
