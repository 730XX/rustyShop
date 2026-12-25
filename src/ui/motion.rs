use std::time::Duration;

/// Tokens de movimiento centralizados para mantener un ritmo uniforme en toda la app.
pub const DURATION_FAST: Duration = Duration::from_millis(160);
pub const DURATION_NORMAL: Duration = Duration::from_millis(220);
pub const DURATION_SMOOTH: Duration = Duration::from_millis(280);

/// Interpolación lineal entre `from` y `to` según `t` en `[0.0, 1.0]`.
#[inline]
pub fn lerp(from: f32, to: f32, t: f32) -> f32 {
    from + (to - from) * t
}
