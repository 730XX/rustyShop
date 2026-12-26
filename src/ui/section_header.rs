use crate::ui::Badge;
use crate::ui::icon::AppIcon;
use crate::ui::tokens::{FONT_HEADING, Palette};
use gpui_kit::assets::IconName;
use gpui_kit::component::{StyledExt as _, h_flex};
use gpui_kit::prelude::IntoElement;
use gpui_kit::*;

/// Encabezado de sección reutilizable: ícono opcional + título + badge + acción derecha.
#[derive(IntoElement)]
pub struct SectionHeader {
    title: SharedString,
    icon: Option<IconName>,
    badge: Option<Badge>,
    trailing: Option<AnyElement>,
}

impl SectionHeader {
    pub fn new(title: impl Into<SharedString>) -> Self {
        Self {
            title: title.into(),
            icon: None,
            badge: None,
            trailing: None,
        }
    }

    pub fn icon(mut self, icon: IconName) -> Self {
        self.icon = Some(icon);
        self
    }

    pub fn badge(mut self, badge: Badge) -> Self {
        self.badge = Some(badge);
        self
    }

    pub fn trailing(mut self, el: impl IntoElement) -> Self {
        self.trailing = Some(el.into_any_element());
        self
    }
}

impl RenderOnce for SectionHeader {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = Palette::at_zone(cx, 0.25);
        h_flex()
            .w_full()
            .items_center()
            .justify_between()
            .child(
                h_flex()
                    .items_center()
                    .gap_2()
                    .children(self.icon.map(|ic| {
                        AppIcon::new(ic)
                            .size(px(16.0))
                            .color(p.text_muted)
                    }))
                    .child(
                        div()
                            .font_family(FONT_HEADING)
                            .font_bold()
                            .text_base()
                            .text_color(p.text)
                            .child(self.title),
                    )
                    .children(self.badge),
            )
            .children(self.trailing)
    }
}
