use crate::ui::icon::AppIcon;
use crate::ui::tokens::{FONT_HEADING, Palette, tint_bg};
use gpui_kit::assets::IconName;
use gpui_kit::component::{StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::IntoElement;
use gpui_kit::*;

/// Contenedor reutilizable con jerarquía de elevación real (surface vs inset).
#[allow(dead_code)]
#[derive(IntoElement)]
pub struct Card {
    children: Vec<AnyElement>,
    inset: bool,
    padding: Pixels,
    gap: Pixels,
    full_width: bool,
}

#[allow(dead_code)]
impl Card {
    pub fn new() -> Self {
        Self {
            children: Vec::new(),
            inset: false,
            padding: px(14.0),
            gap: px(10.0),
            full_width: true,
        }
    }

    pub fn inset(mut self) -> Self {
        self.inset = true;
        self
    }

    pub fn padding(mut self, p: Pixels) -> Self {
        self.padding = p;
        self
    }

    pub fn gap(mut self, g: Pixels) -> Self {
        self.gap = g;
        self
    }
}

impl ParentElement for Card {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for Card {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = Palette::at_zone(cx, 0.45);
        let bg = if self.inset { p.surface_inset } else { p.surface };

        let mut container = v_flex()
            .p(self.padding)
            .gap(self.gap)
            .rounded_xl()
            .bg(bg)
            .border_1()
            .border_color(p.border)
            .shadow_sm();

        if self.full_width {
            container = container.w_full();
        }

        container.children(self.children)
    }
}

/// Tarjeta KPI moderna con ícono Lucide, elevación y hover interactivo.
#[derive(IntoElement)]
pub struct KpiCard {
    id: SharedString,
    title: SharedString,
    value: SharedString,
    subtitle: SharedString,
    accent: Rgba,
    icon: IconName,
}

impl KpiCard {
    pub fn new(
        title: impl Into<SharedString>,
        value: impl Into<SharedString>,
        subtitle: impl Into<SharedString>,
        accent: Rgba,
        icon: IconName,
    ) -> Self {
        let t: SharedString = title.into();
        Self {
            id: t.clone(),
            title: t,
            value: value.into(),
            subtitle: subtitle.into(),
            accent,
            icon,
        }
    }
}

impl RenderOnce for KpiCard {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = Palette::at_zone(cx, 0.25);
        let accent = self.accent;
        v_flex()
            .id(ElementId::Name(self.id))
            .flex_1()
            .p_4()
            .rounded_xl()
            .bg(p.surface)
            .border_1()
            .border_color(p.border)
            .shadow_sm()
            .hover(move |s| s.bg(p.surface_hover).border_color(tint_bg(accent, 0.55)))
            .gap_2()
            .child(
                h_flex()
                    .w_full()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_xs()
                            .font_semibold()
                            .text_color(p.text_muted)
                            .child(self.title),
                    )
                    .child(
                        div()
                            .size(px(32.0))
                            .rounded_lg()
                            .bg(tint_bg(accent, 0.16))
                            .border_1()
                            .border_color(tint_bg(accent, 0.30))
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(AppIcon::new(self.icon).size(px(16.0)).color(accent)),
                    ),
            )
            .child(
                div()
                    .font_family(FONT_HEADING)
                    .text_2xl()
                    .font_bold()
                    .text_color(p.text)
                    .child(self.value),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(p.text_muted)
                    .child(self.subtitle),
            )
    }
}
