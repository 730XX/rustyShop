use crate::ui::icon::AppIcon;
use crate::ui::motion::{DURATION_FAST, DURATION_NORMAL, lerp};
use crate::ui::tokens::{DANGER_COLOR, FONT_HEADING, Palette, tint_bg};
use gpui_kit::assets::IconName;
use gpui_kit::component::{StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::IntoElement;
use gpui_kit::*;
use std::rc::Rc;

#[derive(Debug, Clone)]
pub struct ConfirmData {
    pub title: String,
    pub message: String,
    pub confirm_label: String,
    pub cancel_label: String,
    pub is_danger: bool,
}

impl ConfirmData {
    pub fn danger(
        title: impl Into<String>,
        message: impl Into<String>,
        confirm_label: impl Into<String>,
    ) -> Self {
        Self {
            title: title.into(),
            message: message.into(),
            confirm_label: confirm_label.into(),
            cancel_label: "Cancelar".into(),
            is_danger: true,
        }
    }
}

/// Modal de confirmación reutilizable a pantalla completa con bloqueo total del fondo
/// (`.occlude()`) y animación fluida de entrada y salida.
#[derive(IntoElement)]
pub struct ConfirmDialog {
    seq: usize,
    data: ConfirmData,
    closing: bool,
    on_confirm: Option<Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>>,
    on_cancel: Option<Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>>,
}

impl ConfirmDialog {
    pub fn new(seq: usize, data: ConfirmData, closing: bool) -> Self {
        Self {
            seq,
            data,
            closing,
            on_confirm: None,
            on_cancel: None,
        }
    }

    pub fn on_confirm(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_confirm = Some(Rc::new(handler));
        self
    }

    pub fn on_cancel(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_cancel = Some(Rc::new(handler));
        self
    }
}

impl RenderOnce for ConfirmDialog {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = Palette::at_zone(cx, 0.5);
        let accent = if self.data.is_danger {
            rgb(DANGER_COLOR)
        } else {
            rgb(0x2B7FFF)
        };
        let closing = self.closing;
        let phase_id = self.seq * 2 + usize::from(closing);
        let anim_dur = if closing {
            DURATION_FAST
        } else {
            DURATION_NORMAL
        };

        let mut cancel_btn = h_flex()
            .id("confirm-dialog-cancel")
            .flex_1()
            .cursor_pointer()
            .h(px(38.0))
            .rounded_xl()
            .bg(p.surface_inset)
            .border_1()
            .border_color(p.border)
            .hover(move |s| s.bg(p.surface_hover))
            .items_center()
            .justify_center()
            .text_sm()
            .font_semibold()
            .text_color(p.text)
            .child(self.data.cancel_label);

        if let Some(h) = self.on_cancel.clone() {
            cancel_btn = cancel_btn.on_click(move |ev, w, cx| {
                cx.stop_propagation();
                h(ev, w, cx);
            });
        }

        let mut confirm_btn = h_flex()
            .id("confirm-dialog-confirm")
            .flex_1()
            .cursor_pointer()
            .h(px(38.0))
            .rounded_xl()
            .bg(accent)
            .hover(|s| s.opacity(0.9))
            .items_center()
            .justify_center()
            .text_sm()
            .font_bold()
            .text_color(rgb(0xffffff))
            .child(self.data.confirm_label);

        if let Some(h) = self.on_confirm.clone() {
            confirm_btn = confirm_btn.on_click(move |ev, w, cx| {
                cx.stop_propagation();
                h(ev, w, cx);
            });
        }

        let modal_card = v_flex()
            .id("confirm-dialog-card")
            .w(px(420.0))
            .max_w_full()
            .p_6()
            .rounded_2xl()
            .bg(p.surface)
            .border_1()
            .border_color(p.border)
            .shadow_lg()
            .items_center()
            .gap_3()
            .occlude()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(|_, _, cx| cx.stop_propagation())
            .child(
                div()
                    .size(px(58.0))
                    .rounded_full()
                    .bg(tint_bg(accent, 0.14))
                    .border_2()
                    .border_color(tint_bg(accent, 0.35))
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(AppIcon::new(IconName::Trash).size(px(26.0)).color(accent)),
            )
            .child(
                div()
                    .font_family(FONT_HEADING)
                    .text_base()
                    .font_bold()
                    .text_center()
                    .text_color(p.text)
                    .child(self.data.title),
            )
            .child(
                div()
                    .text_sm()
                    .text_center()
                    .text_color(p.text_muted)
                    .child(self.data.message),
            )
            .child(
                h_flex()
                    .w_full()
                    .pt_2()
                    .gap_2p5()
                    .child(cancel_btn)
                    .child(confirm_btn),
            )
            .with_animation(
                ("confirm-card-anim", phase_id),
                Animation::new(anim_dur).with_easing(ease_out_quint()),
                move |el, delta| {
                    let progress = if closing { 1.0 - delta } else { delta };
                    let y_offset = lerp(16.0, 0.0, progress);
                    el.opacity(progress).mt(px(y_offset))
                },
            );

        let mut overlay = div()
            .id("confirm-dialog-backdrop")
            .absolute()
            .inset_0()
            .occlude()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_mouse_down(MouseButton::Right, |_, _, cx| cx.stop_propagation())
            .on_scroll(|_, _, cx| cx.stop_propagation())
            .flex()
            .items_center()
            .justify_center()
            .p_4()
            .child(modal_card);

        if let Some(h) = self.on_cancel {
            overlay = overlay.on_click(move |ev, w, cx| h(ev, w, cx));
        }

        overlay.with_animation(
            ("confirm-backdrop-anim", phase_id),
            Animation::new(anim_dur).with_easing(ease_out_quint()),
            move |el, delta| {
                let alpha = if closing {
                    lerp(0.45, 0.0, delta)
                } else {
                    lerp(0.0, 0.45, delta)
                };
                el.bg(hsla(0.0, 0.0, 0.0, alpha))
            },
        )
    }
}
