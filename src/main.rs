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
            // Modo Claro limpio por defecto (estilo POS profesional)
            Theme::change(ThemeMode::Light, None, cx);
            ui::tokens::ThemeMotion::init(cx, false);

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

            gpui_kit::open_window(options, cx, |window, cx| {
                cx.new(|cx| AppShell::new(window, cx))
            })
            .detach_and_log_err(cx);
        });
}
