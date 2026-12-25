#[allow(dead_code)]
#[derive(Debug, Clone)]
pub struct CashSession {
    pub id: i64,
    pub opened_at: String,
    pub closed_at: Option<String>,
    pub opening_amount: f64,
    pub closing_amount: Option<f64>,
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

#[derive(Debug, Clone, Default)]
pub struct DailySummary {
    pub sales_count: i32,
    pub total_sales: f64,
    pub total_cost: f64,
    pub net_profit: f64,
    pub cash_sales: f64,
    pub yape_sales: f64,
    pub card_sales: f64,
    pub manual_in: f64,
    pub manual_out: f64,
    pub opening_amount: f64,
    pub expected_cash: f64,
}

