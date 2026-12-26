pub const CURRENCY: &str = "S/";

/// Redondea estrictamente a 2 decimales (centavos) para evitar deriva de punto flotante IEEE-754.
pub fn round_money(amount: f64) -> f64 {
    let r = (amount * 100.0).round() / 100.0;
    if r.abs() < 0.005 { 0.0 } else { r }
}

/// Formatea un monto en soles peruanos, evitando `-0.00`.
pub fn format_soles(amount: f64) -> String {
    format!("{CURRENCY} {:.2}", round_money(amount))
}

/// Parsea texto decimal (acepta coma o punto) a `f64 >= 0.0` redondeado a 2 decimales.
pub fn parse_money(raw: &str) -> f64 {
    let v = raw
        .trim()
        .replace(',', ".")
        .parse::<f64>()
        .unwrap_or(0.0)
        .max(0.0);
    round_money(v)
}

/// Parsea texto entero a `i32 >= 0` con valor por defecto.
pub fn parse_non_neg_i32(raw: &str, default: i32) -> i32 {
    raw.trim().parse::<i32>().unwrap_or(default).max(0)
}

