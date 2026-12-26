use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Customer {
    pub id: i64,
    pub first_name: String,
    pub last_name: String,
    pub dni: String,
    pub birth_date: String,
    pub phone: String,
    pub created_at: String,
}

impl Customer {
    pub fn full_name(&self) -> String {
        let f = self.first_name.trim();
        let l = self.last_name.trim();
        if l.is_empty() {
            f.to_string()
        } else {
            format!("{f} {l}")
        }
    }
}

#[derive(Debug, Clone)]
pub struct CustomerSummary {
    pub customer: Customer,
    pub pending_debt: f64,
    pub sales_count: i32,
    pub total_spent: f64,
}
