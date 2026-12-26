use crate::ui::icon::AppIcon;
use crate::ui::motion::{DURATION_FAST, DURATION_NORMAL, lerp};
use crate::ui::tokens::{
    DANGER_COLOR, FONT_HEADING, INFO_COLOR, Palette, SUCCESS_COLOR, WARNING_COLOR, tint_bg,
};
use gpui_kit::assets::IconName;
use gpui_kit::component::{StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::IntoElement;
use gpui_kit::*;
use std::rc::Rc;

#[allow(dead_code)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AlertKind {
    Success,
    Warning,
    Error,
    Info,
}

#[derive(Debug, Clone)]
pub struct AlertData {
    pub kind: AlertKind,
    pub title: String,
    pub message: String,
}

impl AlertData {
    pub fn error(title: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            kind: AlertKind::Error,
            title: title.into(),
            message: message.into(),
        }
    }

    pub fn warning(title: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            kind: AlertKind::Warning,
            title: title.into(),
            message: message.into(),
        }
    }

    #[allow(dead_code)]
    pub fn success(title: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            kind: AlertKind::Success,
            title: title.into(),
            message: message.into(),
        }
    }
}

type CloseHandler = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App) + 'static>;

/// Modal reutilizable de Alerta (Error / Warning / Success / Info) con animación
/// fluida de entrada y salida en GPU + backdrop semitransparente.
#[derive(IntoElement)]
pub struct AlertDialog {
    seq: usize,
    data: AlertData,
    closing: bool,
    on_close: Option<CloseHandler>,
}

impl AlertDialog {
    pub fn new(seq: usize, data: AlertData, closing: bool) -> Self {
        Self {
            seq,
            data,
            closing,
            on_close: None,
        }
    }

    pub fn on_close(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_close = Some(Rc::new(handler));
        self
    }
}

impl RenderOnce for AlertDialog {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = Palette::from_app(cx);
        let (accent, icon) = match self.data.kind {
            AlertKind::Success => (rgb(SUCCESS_COLOR), IconName::CircleCheck),
            AlertKind::Warning => (rgb(WARNING_COLOR), IconName::TriangleAlert),
            AlertKind::Error => (rgb(DANGER_COLOR), IconName::CircleX),
            AlertKind::Info => (rgb(INFO_COLOR), IconName::Info),
        };

        let closing = self.closing;
        let anim_dur = if closing {
            DURATION_FAST
        } else {
            DURATION_NORMAL
        };
        let phase_id = self.seq * 2 + usize::from(closing);

        let on_close_bg = self.on_close.clone();
        let on_close_btn = self.on_close;

        let mut ok_btn = h_flex()
            .id("alert-dialog-ok")
            .cursor_pointer()
            .min_w(px(128.0))
            .h(px(38.0))
            .px_6()
            .rounded_lg()
            .bg(p.primary)
            .hover(move |s| s.bg(p.primary_hover))
            .active(move |s| s.bg(p.primary_active))
            .items_center()
            .justify_center()
            .child(
                div()
                    .text_xs()
                    .font_bold()
                    .text_color(rgb(0xffffff))
                    .child("OK"),
            );
        if let Some(h) = on_close_btn {
            ok_btn = ok_btn.on_click(move |ev, w, cx| h(ev, w, cx));
        }

        let modal_card = v_flex()
            .id("alert-dialog-card")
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
            // Evita que clic dentro de la tarjeta cierre el modal por propagación al backdrop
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
                    .child(AppIcon::new(icon).size(px(30.0)).color(accent)),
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
            .child(div().pt_2().child(ok_btn))
            .with_animation(
                ("alert-card-anim", phase_id),
                Animation::new(anim_dur).with_easing(ease_out_quint()),
                move |el, delta| {
                    let progress = if closing { 1.0 - delta } else { delta };
                    let y_offset = lerp(16.0, 0.0, progress);
                    el.opacity(progress).mt(px(y_offset))
                },
            );

        let mut overlay = div()
            .id("alert-dialog-backdrop")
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

        if let Some(h) = on_close_bg {
            overlay = overlay.on_click(move |ev, w, cx| h(ev, w, cx));
        }

        overlay.with_animation(
            ("alert-backdrop-anim", phase_id),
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
