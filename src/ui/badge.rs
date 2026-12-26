use crate::domain::product::{Product, StockStatus};
use crate::ui::tokens::{
    DANGER_COLOR, DANGER_DARK_FG, Palette, SUCCESS_COLOR, SUCCESS_DARK_FG, WARNING_COLOR,
    WARNING_DARK_FG, tint_bg,
};
use gpui_kit::component::{ActiveTheme as _, StyledExt as _};
use gpui_kit::prelude::IntoElement;
use gpui_kit::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BadgeTone {
    Neutral,
    Success,
    Warning,
    Danger,
    Info,
}

#[derive(IntoElement)]
pub struct Badge {
    label: SharedString,
    tone: BadgeTone,
}

impl Badge {
    pub fn new(label: impl Into<SharedString>) -> Self {
        Self {
            label: label.into(),
            tone: BadgeTone::Neutral,
        }
    }

    pub fn tone(mut self, tone: BadgeTone) -> Self {
        self.tone = tone;
        self
    }

    pub fn neutral(self) -> Self {
        self.tone(BadgeTone::Neutral)
    }

    pub fn success(self) -> Self {
        self.tone(BadgeTone::Success)
    }

    pub fn warning(self) -> Self {
        self.tone(BadgeTone::Warning)
    }

    pub fn danger(self) -> Self {
        self.tone(BadgeTone::Danger)
    }

    pub fn info(self) -> Self {
        self.tone(BadgeTone::Info)
    }
}

impl RenderOnce for Badge {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let is_dark = cx.theme().mode.is_dark();
        let p = Palette::from_app(cx);
        let (bg, fg, border) = match (self.tone, is_dark) {
            (BadgeTone::Neutral, _) => (p.surface_inset, p.text_muted, p.border),
            (BadgeTone::Success, false) => (
                tint_bg(rgb(SUCCESS_COLOR), 0.12),
                rgb(SUCCESS_COLOR).into(),
                tint_bg(rgb(SUCCESS_COLOR), 0.28),
            ),
            (BadgeTone::Success, true) => (
                tint_bg(rgb(SUCCESS_DARK_FG), 0.18),
                rgb(SUCCESS_DARK_FG).into(),
                tint_bg(rgb(SUCCESS_DARK_FG), 0.44),
            ),
            (BadgeTone::Warning, false) => (
                tint_bg(rgb(WARNING_COLOR), 0.12),
                rgb(WARNING_COLOR).into(),
                tint_bg(rgb(WARNING_COLOR), 0.30),
            ),
            (BadgeTone::Warning, true) => (
                tint_bg(rgb(WARNING_DARK_FG), 0.18),
                rgb(WARNING_DARK_FG).into(),
                tint_bg(rgb(WARNING_DARK_FG), 0.44),
            ),
            (BadgeTone::Danger, false) => (
                tint_bg(rgb(DANGER_COLOR), 0.12),
                rgb(DANGER_COLOR).into(),
                tint_bg(rgb(DANGER_COLOR), 0.30),
            ),
            (BadgeTone::Danger, true) => (
                tint_bg(rgb(DANGER_DARK_FG), 0.18),
                rgb(DANGER_DARK_FG).into(),
                tint_bg(rgb(DANGER_DARK_FG), 0.44),
            ),
            (BadgeTone::Info, false) => (p.primary_soft, p.primary, p.primary_border),
            (BadgeTone::Info, true) => (p.primary_soft, p.primary_hover, p.primary_border),
        };

        div()
            .px_2p5()
            .py_0p5()
            .rounded_full()
            .bg(bg)
            .border_1()
            .border_color(border)
            .text_xs()
            .font_semibold()
            .text_color(fg)
            .child(self.label)
    }
}

#[allow(dead_code)]
#[derive(IntoElement)]
pub struct StockBadge {
    status: StockStatus,
    units: i32,
}

#[allow(dead_code)]
impl StockBadge {
    pub fn from_product(product: &Product) -> Self {
        Self {
            status: product.stock_status(),
            units: product.stock_units,
        }
    }
}

impl RenderOnce for StockBadge {
    fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
        match self.status {
            StockStatus::Out => Badge::new("Agotado").danger(),
            StockStatus::Low => Badge::new(format!("Bajo: {}", self.units)).warning(),
            StockStatus::Ok => Badge::new(format!("Stock: {}", self.units)).success(),
        }
    }
}
