mod domain;
mod features;
mod infra;
mod state;
mod ui;

use features::shell::AppShell;
use gpui_kit::component::{Theme, ThemeMode};
use gpui_kit::*;

fn main() {
    gpui_kit::application()
        .with_assets(gpui_kit::assets::AllAssets)
        .run(|cx| {
            gpui_kit::init(cx);
            // Cargar fuentes embebidas (Inter + Plus Jakarta Sans)
            ui::tokens::load_app_fonts(cx);
            // Cargar preferencias de estación desde `config.json` antes de abrir la ventana
            let cfg = infra::config::UiConfig::load();
            let accent = ui::tokens::parse_hex_color(&cfg.accent_hex)
                .unwrap_or(ui::tokens::DEFAULT_ACCENT_HEX);
            let mode = if cfg.is_dark {
                ThemeMode::Dark
            } else {
                ThemeMode::Light
            };
            let initial_scale = cfg.ui_scale;
            cx.set_global(cfg);
            Theme::change(mode, None, cx);
            ui::tokens::ThemeMotion::init(cx, mode.is_dark(), accent);
            ui::tokens::apply_theme_tokens(cx, mode.is_dark());

            let bounds = Bounds::centered(None, size(px(1400.0), px(860.0)), cx);
            let options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                titlebar: Some(TitlebarOptions {
                    title: Some("RustShop — Punto de Venta (S/)".into()),
                    ..Default::default()
                }),
                window_min_size: Some(size(px(1080.0), px(700.0))),
                ..Default::default()
            };

            gpui_kit::open_window(options, cx, move |window, cx| {
                ui::tokens::ThemeMotion::set_scale(window, cx, initial_scale);
                cx.new(|cx| AppShell::new(window, cx))
            })
            .detach_and_log_err(cx);
        });
}
