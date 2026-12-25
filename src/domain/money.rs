pub const CURRENCY: &str = "S/";

/// Formatea un monto en soles peruanos, evitando `-0.00`.
pub fn format_soles(amount: f64) -> String {
    let normalized = if amount.abs() < 0.005 { 0.0 } else { amount };
    format!("{CURRENCY} {:.2}", normalized)
}

/// Parsea texto decimal (acepta coma o punto) a `f64 >= 0.0`.
pub fn parse_money(raw: &str) -> f64 {
    raw.trim()
        .replace(',', ".")
        .parse::<f64>()
        .unwrap_or(0.0)
        .max(0.0)
}

/// Parsea texto entero a `i32 >= 0` con valor por defecto.
pub fn parse_non_neg_i32(raw: &str, default: i32) -> i32 {
    raw.trim().parse::<i32>().unwrap_or(default).max(0)
}

