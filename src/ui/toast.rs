use crate::state::store::ToastMessage;
use crate::ui::icon::AppIcon;
use crate::ui::tokens::{DANGER_COLOR, Palette, SUCCESS_COLOR, tint_bg};
use gpui_kit::assets::IconName;
use gpui_kit::component::{ActiveTheme as _, StyledExt as _, h_flex};
use gpui_kit::prelude::IntoElement;
use gpui_kit::*;
use std::time::Duration;

/// Banner de notificación limpio con animación GPU de entrada suave.
#[derive(IntoElement)]
pub struct ToastBanner {
    id_seq: usize,
    toast: ToastMessage,
    action: Option<AnyElement>,
}

impl ToastBanner {
    pub fn new(id_seq: usize, toast: ToastMessage) -> Self {
        Self {
            id_seq,
            toast,
            action: None,
        }
    }

    pub fn action(mut self, el: impl IntoElement) -> Self {
        self.action = Some(el.into_any_element());
        self
    }
}

impl RenderOnce for ToastBanner {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = Palette::from_theme(cx.theme());
        let (accent, icon) = if self.toast.is_error {
            (rgb(DANGER_COLOR), IconName::CircleAlert)
        } else {
            (rgb(SUCCESS_COLOR), IconName::CircleCheck)
        };

        h_flex()
            .w_full()
            .px_4()
            .py_2()
            .items_center()
            .justify_between()
            .bg(tint_bg(accent, 0.10))
            .border_b_1()
            .border_color(tint_bg(accent, 0.30))
            .child(
                h_flex()
                    .items_center()
                    .gap_2()
                    .child(AppIcon::new(icon).size(px(16.0)).color(accent))
                    .child(
                        div()
                            .text_sm()
                            .font_medium()
                            .text_color(p.text)
                            .child(self.toast.text),
                    ),
            )
            .children(self.action)
            .with_animation(
                ("toast-enter", self.id_seq),
                Animation::new(Duration::from_millis(200)).with_easing(ease_out_quint()),
                |el, delta| el.opacity(delta).mt(px((1.0 - delta) * -4.0)),
            )
    }
}
