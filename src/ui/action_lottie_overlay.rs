use crate::infra::config::UiConfig;
use crate::ui::icon::AppIcon;
use crate::ui::lottie::LottiePlayer;
use crate::ui::motion::{DURATION_FAST, DURATION_NORMAL, lerp};
use crate::ui::tokens::{
    DANGER_COLOR, FONT_HEADING, Palette, SUCCESS_COLOR, WARNING_COLOR, tint_bg,
};
use gpui_kit::assets::IconName;
use gpui_kit::component::{StyledExt as _, h_flex, v_flex};
use gpui_kit::*;
use std::time::Duration;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActionLottieKind {
    Restock,
    CashMovement,
    CreditPaid,
    CashClose,
    SaleVoided,
}

#[derive(Debug, Clone)]
pub struct ActionLottiePayload {
    pub kind: ActionLottieKind,
    pub title: String,
    pub subtitle: String,
    pub badge: String,
    /// `Some(ms)` para cierre automático suave en acciones rápidas; `None` para cierre manual (Cierre de Caja).
    pub auto_dismiss_ms: Option<u64>,
}

pub struct ActionLottieStateChanged;

/// Overlay reutilizable con `.occlude()` para reproducir cualquiera de los 5 Lotties
/// vectoriales de acción (`restock-box`, `cash-movement`, `credit-paid`, `cash-close-lock`, `sale-voided`).
pub struct ActionLottieOverlay {
    restock: Entity<LottiePlayer>,
    cash_mov: Entity<LottiePlayer>,
    credit_paid: Entity<LottiePlayer>,
    cash_close: Entity<LottiePlayer>,
    sale_voided: Entity<LottiePlayer>,
    active: Option<ActionLottiePayload>,
    closing: bool,
    seq: usize,
}

impl EventEmitter<ActionLottieStateChanged> for ActionLottieOverlay {}

impl ActionLottieOverlay {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let mk = |json: &str, cx: &mut Context<Self>| {
            cx.new(|_| {
                LottiePlayer::from_json(json, px(196.0))
                    .expect("Lottie JSON válido")
                    .speed(1.15)
            })
        };
        Self {
            restock: mk(include_str!("../../assets/animations/restock-box.json"), cx),
            cash_mov: mk(include_str!("../../assets/animations/cash-movement.json"), cx),
            credit_paid: mk(include_str!("../../assets/animations/credit-paid.json"), cx),
            cash_close: mk(include_str!("../../assets/animations/cash-close-lock.json"), cx),
            sale_voided: mk(include_str!("../../assets/animations/sale-voided.json"), cx),
            active: None,
            closing: false,
            seq: 0,
        }
    }

    pub fn is_active(&self) -> bool {
        self.active.is_some()
    }

    pub fn trigger(&mut self, payload: ActionLottiePayload, cx: &mut Context<Self>) {
        if !UiConfig::get(cx).anim_lottie_cash {
            return;
        }
        let player = match payload.kind {
            ActionLottieKind::Restock => &self.restock,
            ActionLottieKind::CashMovement => &self.cash_mov,
            ActionLottieKind::CreditPaid => &self.credit_paid,
            ActionLottieKind::CashClose => &self.cash_close,
            ActionLottieKind::SaleVoided => &self.sale_voided,
        };
        player.update(cx, |l, cx| l.replay(cx));

        self.seq += 1;
        let seq = self.seq;
        let auto_ms = payload.auto_dismiss_ms;
        self.active = Some(payload);
        self.closing = false;
        cx.emit(ActionLottieStateChanged);
        cx.notify();

        if let Some(ms) = auto_ms {
            cx.spawn(async move |weak, cx| {
                cx.background_executor()
                    .timer(Duration::from_millis(ms))
                    .await;
                let _ = weak.update(cx, |this, cx| {
                    if this.seq == seq && !this.closing {
                        this.dismiss(cx);
                    }
                });
            })
            .detach();
        }
    }

    pub fn dismiss(&mut self, cx: &mut Context<Self>) {
        if self.active.is_none() || self.closing {
            return;
        }
        self.closing = true;
        let seq = self.seq;
        let dur = UiConfig::anim_dur(cx, DURATION_FAST);
        cx.notify();

        cx.spawn(async move |weak, cx| {
            cx.background_executor().timer(dur).await;
            let _ = weak.update(cx, |this, cx| {
                if this.seq == seq && this.closing {
                    this.active = None;
                    this.closing = false;
                    cx.emit(ActionLottieStateChanged);
                    cx.notify();
                }
            });
        })
        .detach();
    }
}

impl Render for ActionLottieOverlay {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(payload) = self.active.clone() else {
            return div().into_any_element();
        };

        let p = Palette::at_zone(cx, 0.5);
        let closing = self.closing;
        let phase_id = self.seq * 2 + usize::from(closing);
        let anim_dur = UiConfig::anim_dur(
            cx,
            if closing {
                DURATION_FAST
            } else {
                DURATION_NORMAL
            },
        );

        let (player, accent): (Entity<LottiePlayer>, Rgba) = match payload.kind {
            ActionLottieKind::Restock => (self.restock.clone(), rgb(SUCCESS_COLOR)),
            ActionLottieKind::CashMovement => (self.cash_mov.clone(), p.primary.into()),
            ActionLottieKind::CreditPaid => (self.credit_paid.clone(), rgb(SUCCESS_COLOR)),
            ActionLottieKind::CashClose => (self.cash_close.clone(), rgb(WARNING_COLOR)),
            ActionLottieKind::SaleVoided => (self.sale_voided.clone(), rgb(DANGER_COLOR)),
        };

        let is_manual = payload.auto_dismiss_ms.is_none();

        let card = v_flex()
            .id("action-lottie-card")
            .w(px(360.0))
            .p_5()
            .rounded_2xl()
            .bg(p.surface)
            .border_1()
            .border_color(p.border)
            .shadow_lg()
            .items_center()
            .gap_2p5()
            .occlude()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(
                h_flex()
                    .w_full()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .px_2p5()
                            .py_0p5()
                            .rounded_full()
                            .bg(tint_bg(accent, 0.14))
                            .border_1()
                            .border_color(tint_bg(accent, 0.35))
                            .text_xs()
                            .font_bold()
                            .text_color(accent)
                            .child(payload.badge),
                    )
                    .child(
                        div()
                            .id("action-lottie-close")
                            .cursor_pointer()
                            .size(px(28.0))
                            .rounded_lg()
                            .bg(p.surface_inset)
                            .border_1()
                            .border_color(p.border)
                            .hover(move |s| s.bg(p.surface_hover).border_color(p.primary))
                            .flex()
                            .items_center()
                            .justify_center()
                            .on_click(cx.listener(|this, _, _, cx| {
                                cx.stop_propagation();
                                this.dismiss(cx);
                            }))
                            .child(AppIcon::new(IconName::Close).size(px(13.0)).color(p.text)),
                    ),
            )
            .child(div().my(px(-14.0)).child(player))
            .child(
                div()
                    .font_family(FONT_HEADING)
                    .text_lg()
                    .font_bold()
                    .text_center()
                    .text_color(p.text)
                    .child(payload.title),
            )
            .child(
                div()
                    .text_xs()
                    .text_center()
                    .text_color(p.text_muted)
                    .child(payload.subtitle),
            )
            .children(is_manual.then(|| {
                h_flex()
                    .id("action-lottie-ok")
                    .cursor_pointer()
                    .mt_2()
                    .w_full()
                    .h(px(38.0))
                    .rounded_xl()
                    .bg(p.primary)
                    .hover(move |s| s.bg(p.primary_hover))
                    .items_center()
                    .justify_center()
                    .font_family(FONT_HEADING)
                    .text_xs()
                    .font_bold()
                    .text_color(rgb(0xffffff))
                    .on_click(cx.listener(|this, _, _, cx| {
                        cx.stop_propagation();
                        this.dismiss(cx);
                    }))
                    .child("Entendido")
            }))
            .with_animation(
                ("action-lottie-card-anim", phase_id),
                Animation::new(anim_dur).with_easing(ease_out_quint()),
                move |el, delta| {
                    let progress = if closing { 1.0 - delta } else { delta };
                    el.opacity(progress).mt(px(lerp(18.0, 0.0, progress)))
                },
            );

        div()
            .id("action-lottie-backdrop")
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
            .on_click(cx.listener(|this, _, _, cx| {
                this.dismiss(cx);
            }))
            .child(card)
            .with_animation(
                ("action-lottie-bg-anim", phase_id),
                Animation::new(anim_dur).with_easing(ease_out_quint()),
                move |el, delta| {
                    let alpha = if closing {
                        lerp(0.42, 0.0, delta)
                    } else {
                        lerp(0.0, 0.42, delta)
                    };
                    el.bg(hsla(0.0, 0.0, 0.0, alpha))
                },
            )
            .into_any_element()
    }
}
