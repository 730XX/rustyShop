use crate::ui::icon::AppIcon;
use crate::ui::tokens::Palette;
use gpui_kit::assets::IconName;
use gpui_kit::component::{ActiveTheme as _, StyledExt as _, v_flex};
use gpui_kit::prelude::IntoElement;
use gpui_kit::*;

#[derive(IntoElement)]
pub struct EmptyState {
    icon: IconName,
    title: SharedString,
    subtitle: Option<SharedString>,
    footer: Option<AnyElement>,
}

impl EmptyState {
    pub fn new(title: impl Into<SharedString>) -> Self {
        Self {
            icon: IconName::Package,
            title: title.into(),
            subtitle: None,
            footer: None,
        }
    }

    pub fn icon(mut self, icon: IconName) -> Self {
        self.icon = icon;
        self
    }

    pub fn subtitle(mut self, subtitle: impl Into<SharedString>) -> Self {
        self.subtitle = Some(subtitle.into());
        self
    }

    pub fn footer(mut self, footer: impl IntoElement) -> Self {
        self.footer = Some(footer.into_any_element());
        self
    }
}

impl RenderOnce for EmptyState {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = Palette::from_theme(cx.theme());
        v_flex()
            .flex_1()
            .min_h_0()
            .w_full()
            .items_center()
            .justify_center()
            .gap_2()
            .p_6()
            .rounded_xl()
            .border_1()
            .border_color(p.border)
            .bg(p.surface_inset)
            .child(
                div()
                    .size(px(46.0))
                    .rounded_full()
                    .bg(p.surface)
                    .border_1()
                    .border_color(p.border)
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(AppIcon::new(self.icon).size(px(20.0)).color(p.text_muted)),
            )
            .child(
                div()
                    .text_sm()
                    .font_semibold()
                    .text_color(p.text)
                    .child(self.title),
            )
            .children(self.subtitle.map(|sub| {
                div()
                    .text_xs()
                    .text_color(p.text_muted)
                    .child(sub)
            }))
            .children(self.footer)
    }
}
