use crate::infra::paths;
use gpui_kit::*;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::time::Duration;

fn default_true() -> bool {
    true
}
fn default_accent() -> String {
    "#2B7FFF".to_string()
}
fn default_scale() -> f32 {
    1.0
}
fn default_sidebar_width() -> f32 {
    84.0
}

/// Preferencias visuales y de estación de trabajo persistidas en `config.json`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UiConfig {
    #[serde(default)]
    pub is_dark: bool,
    #[serde(default = "default_accent")]
    pub accent_hex: String,
    #[serde(default = "default_scale")]
    pub ui_scale: f32,
    #[serde(default = "default_sidebar_width")]
    pub sidebar_width: f32,
    #[serde(default = "default_true")]
    pub anim_radial_theme: bool,
    #[serde(default = "default_true")]
    pub anim_lottie_cash: bool,
    #[serde(default = "default_true")]
    pub anim_lottie_sale: bool,
    #[serde(default = "default_true")]
    pub anim_micro_ui: bool,
    #[serde(default = "default_true")]
    pub disp_show_photos: bool,
    #[serde(default)]
    pub disp_compact_tables: bool,
    #[serde(default)]
    pub tour_completed: bool,
}

impl Default for UiConfig {
    fn default() -> Self {
        Self {
            is_dark: false,
            accent_hex: default_accent(),
            ui_scale: 1.0,
            sidebar_width: 84.0,
            anim_radial_theme: true,
            anim_lottie_cash: true,
            anim_lottie_sale: true,
            anim_micro_ui: true,
            disp_show_photos: true,
            disp_compact_tables: false,
            tour_completed: false,
        }
    }
}

impl Global for UiConfig {}

impl UiConfig {
    pub fn config_path() -> PathBuf {
        paths::config_path()
    }

    pub fn load() -> Self {
        let path = Self::config_path();
        std::fs::read_to_string(path)
            .ok()
            .and_then(|raw| serde_json::from_str(&raw).ok())
            .unwrap_or_default()
    }

    pub fn save(&self) {
        if let Ok(json) = serde_json::to_string_pretty(self) {
            let _ = std::fs::write(Self::config_path(), json);
        }
    }

    pub fn get(cx: &App) -> Self {
        cx.try_global::<Self>().cloned().unwrap_or_default()
    }

    pub fn update_and_save(cx: &mut App, f: impl FnOnce(&mut Self)) {
        let mut cfg = Self::get(cx);
        f(&mut cfg);
        cfg.save();
        cx.set_global(cfg);
    }

    /// Devuelve `base` si las micro-animaciones están activas, o 1ms si están apagadas.
    pub fn anim_dur(cx: &App, base: Duration) -> Duration {
        if Self::get(cx).anim_micro_ui {
            base
        } else {
            Duration::from_millis(1)
        }
    }
}

/// Reglas de negocio persistidas en SQLite (`app_settings` en `rustshop.db`).
#[derive(Debug, Clone)]
pub struct BusinessRules {
    pub show_profit: bool,
    pub allow_zero_stock: bool,
    pub low_stock_alert: bool,
    pub active_user_name: String,
    pub is_owner: bool,
    pub owner_pin: String,
}

impl Default for BusinessRules {
    fn default() -> Self {
        Self {
            show_profit: true,
            allow_zero_stock: false,
            low_stock_alert: true,
            active_user_name: "Dueño".to_string(),
            is_owner: true,
            owner_pin: String::new(),
        }
    }
}
