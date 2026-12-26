use crate::domain::money::format_soles;
use crate::ui::icon::AppIcon;
use crate::ui::motion::{DURATION_FAST, DURATION_NORMAL, lerp};
use crate::ui::tokens::{FONT_HEADING, Palette};
use gpui_kit::assets::IconName;
use gpui_kit::component::{StyledExt as _, h_flex, v_flex};
use gpui_kit::*;
use std::rc::Rc;

const MAX_CENTS: u64 = 9_999_999; // S/ 99,999.99

/// Modo del Pinpad:
/// - `OpenCash`: modal completa de apertura de caja (título, chips rápidos, opción S/ 0.00).
/// - `AmountOnly`: pinpad numérico clásico minimalista (solo pantalla 0.00, teclas y Confirmar).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PinpadMode {
    OpenCash,
    AmountOnly,
}

/// Evento emitido solo al abrir o cerrar el modal del Pinpad.
pub struct OpenCashModalStateChanged;

/// Modal reutilizable a pantalla completa (con `.occlude()`) que presenta un
/// Pinpad numérico en formato `0.00`.
pub struct OpenCashPinpadModal {
    open: bool,
    closing: bool,
    seq: usize,
    cents: u64,
    mode: PinpadMode,
    focus_handle: FocusHandle,
    needs_focus: bool,
    on_confirm: Option<Rc<dyn Fn(f64, &mut App)>>,
}

impl EventEmitter<OpenCashModalStateChanged> for OpenCashPinpadModal {}

impl OpenCashPinpadModal {
    pub fn new(cx: &mut Context<Self>) -> Self {
        Self {
            open: false,
            closing: false,
            seq: 0,
            cents: 0,
            mode: PinpadMode::OpenCash,
            focus_handle: cx.focus_handle(),
            needs_focus: false,
            on_confirm: None,
        }
    }

    pub fn is_active(&self) -> bool {
        self.open
    }

    pub fn dismiss(&mut self, cx: &mut Context<Self>) {
        self.close_animated(cx);
    }

    pub fn handle_key_down(&mut self, ev: &KeyDownEvent, cx: &mut Context<Self>) -> bool {
        if !self.open || self.closing {
            return false;
        }
        let key = ev.keystroke.key.to_lowercase();
        let ch = ev.keystroke.key_char.as_deref().unwrap_or("");

        // 1. Números del teclado superior (0-9) Y del pad numérico (numpad0-9 / key_char "0"-"9")
        let digit_opt = if ch.len() == 1 {
            ch.chars().next().and_then(|c| c.to_digit(10)).map(|d| d as u64)
        } else {
            None
        }
        .or_else(|| match key.as_str() {
            "0" | "numpad0" => Some(0),
            "1" | "numpad1" => Some(1),
            "2" | "numpad2" => Some(2),
            "3" | "numpad3" => Some(3),
            "4" | "numpad4" => Some(4),
            "5" | "numpad5" => Some(5),
            "6" | "numpad6" => Some(6),
            "7" | "numpad7" => Some(7),
            "8" | "numpad8" => Some(8),
            "9" | "numpad9" => Some(9),
            _ => None,
        });

        if let Some(d) = digit_opt {
            self.push_digit(d, cx);
            return true;
        }

        match key.as_str() {
            "backspace" => {
                self.backspace(cx);
                true
            }
            "delete" | "c" => {
                self.clear(cx);
                true
            }
            "enter" | "return" | "numpadenter" => {
                let amt = self.cents as f64 / 100.0;
                self.confirm_with(amt, cx);
                true
            }
            "escape" => {
                self.close_animated(cx);
                true
            }
            _ => false,
        }
    }

    pub fn show(
        &mut self,
        on_confirm: impl Fn(f64, &mut App) + 'static,
        cx: &mut Context<Self>,
    ) {
        self.open = true;
        self.closing = false;
        self.seq += 1;
        self.cents = 0;
        self.mode = PinpadMode::OpenCash;
        self.needs_focus = true;
        self.on_confirm = Some(Rc::new(on_confirm));
        cx.emit(OpenCashModalStateChanged);
        cx.notify();
    }

    pub fn show_amount_only(
        &mut self,
        on_confirm: impl Fn(f64, &mut App) + 'static,
        cx: &mut Context<Self>,
    ) {
        self.open = true;
        self.closing = false;
        self.seq += 1;
        self.cents = 0;
        self.mode = PinpadMode::AmountOnly;
        self.needs_focus = true;
        self.on_confirm = Some(Rc::new(on_confirm));
        cx.emit(OpenCashModalStateChanged);
        cx.notify();
    }

    fn close_animated(&mut self, cx: &mut Context<Self>) {
        if !self.open || self.closing {
            return;
        }
        self.closing = true;
        let seq = self.seq;
        cx.notify();

        cx.spawn(async move |weak, cx| {
            cx.background_executor().timer(DURATION_FAST).await;
            let _ = weak.update(cx, |this, cx| {
                if this.seq == seq && this.closing {
                    this.open = false;
                    this.closing = false;
                    this.on_confirm = None;
                    cx.emit(OpenCashModalStateChanged);
                    cx.notify();
                }
            });
        })
        .detach();
    }

    fn push_digit(&mut self, digit: u64, cx: &mut Context<Self>) {
        let next = self.cents.saturating_mul(10).saturating_add(digit);
        if next <= MAX_CENTS {
            self.cents = next;
            cx.notify();
        }
    }

    fn push_double_zero(&mut self, cx: &mut Context<Self>) {
        let next = self.cents.saturating_mul(100);
        if next <= MAX_CENTS {
            self.cents = next;
            cx.notify();
        }
    }

    fn backspace(&mut self, cx: &mut Context<Self>) {
        self.cents /= 10;
        cx.notify();
    }

    fn clear(&mut self, cx: &mut Context<Self>) {
        self.cents = 0;
        cx.notify();
    }

    fn set_amount(&mut self, amount_soles: u64, cx: &mut Context<Self>) {
        self.cents = (amount_soles * 100).min(MAX_CENTS);
        cx.notify();
    }

    fn confirm_with(&mut self, amount: f64, cx: &mut Context<Self>) {
        if self.closing {
            return;
        }
        if let Some(cb) = self.on_confirm.clone() {
            cb(amount, cx);
        }
        self.close_animated(cx);
    }
}

impl Render for OpenCashPinpadModal {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if !self.open {
            return div().into_any_element();
        }
        if self.needs_focus {
            self.needs_focus = false;
            window.focus(&self.focus_handle, cx);
        }

        let p = Palette::at_zone(cx, 0.5);
        let closing = self.closing;
        let phase_id = self.seq * 2 + usize::from(closing);
        let anim_dur = if closing {
            DURATION_FAST
        } else {
            DURATION_NORMAL
        };
        let current_amount = (self.cents as f64) / 100.0;

        let digit_btn = |id: &'static str, label: &'static str, d: u64, cx: &mut Context<Self>| {
            h_flex()
                .id(id)
                .flex_1()
                .h(px(48.0))
                .cursor_pointer()
                .rounded_xl()
                .bg(p.surface_inset)
                .border_1()
                .border_color(p.border)
                .hover(move |s| s.bg(p.primary_soft).border_color(p.primary))
                .active(move |s| s.bg(p.surface_hover))
                .items_center()
                .justify_center()
                .font_family(FONT_HEADING)
                .text_lg()
                .font_bold()
                .text_color(p.text)
                .on_click(cx.listener(move |this, _, _, cx| {
                    cx.stop_propagation();
                    this.push_digit(d, cx);
                }))
                .child(label)
        };

        let mut quick_chips = h_flex().w_full().gap_2();
        for (i, amt) in [20u64, 50, 100, 200].iter().enumerate() {
            let v = *amt;
            let active = self.cents == v * 100;
            quick_chips = quick_chips.child(
                h_flex()
                    .id(("pinpad-quick", i))
                    .flex_1()
                    .h(px(32.0))
                    .cursor_pointer()
                    .rounded_lg()
                    .bg(if active { p.primary_soft } else { p.surface_inset })
                    .border_1()
                    .border_color(if active { p.primary } else { p.border })
                    .hover(move |s| s.bg(p.primary_soft).border_color(p.primary))
                    .items_center()
                    .justify_center()
                    .text_xs()
                    .font_semibold()
                    .text_color(if active { p.primary } else { p.text })
                    .on_click(cx.listener(move |this, _, _, cx| {
                        cx.stop_propagation();
                        this.set_amount(v, cx);
                    }))
                    .child(format!("S/ {v}")),
            );
        }

        let keypad = v_flex()
            .w_full()
            .gap_2()
            .child(
                h_flex()
                    .w_full()
                    .gap_2()
                    .child(digit_btn("pin-1", "1", 1, cx))
                    .child(digit_btn("pin-2", "2", 2, cx))
                    .child(digit_btn("pin-3", "3", 3, cx)),
            )
            .child(
                h_flex()
                    .w_full()
                    .gap_2()
                    .child(digit_btn("pin-4", "4", 4, cx))
                    .child(digit_btn("pin-5", "5", 5, cx))
                    .child(digit_btn("pin-6", "6", 6, cx)),
            )
            .child(
                h_flex()
                    .w_full()
                    .gap_2()
                    .child(digit_btn("pin-7", "7", 7, cx))
                    .child(digit_btn("pin-8", "8", 8, cx))
                    .child(digit_btn("pin-9", "9", 9, cx)),
            )
            .child(
                h_flex()
                    .w_full()
                    .gap_2()
                    .child(
                        h_flex()
                            .id("pin-00")
                            .flex_1()
                            .h(px(48.0))
                            .cursor_pointer()
                            .rounded_xl()
                            .bg(p.surface_inset)
                            .border_1()
                            .border_color(p.border)
                            .hover(move |s| s.bg(p.primary_soft).border_color(p.primary))
                            .items_center()
                            .justify_center()
                            .font_family(FONT_HEADING)
                            .text_base()
                            .font_bold()
                            .text_color(p.text_muted)
                            .on_click(cx.listener(|this, _, _, cx| {
                                cx.stop_propagation();
                                this.push_double_zero(cx);
                            }))
                            .child("00"),
                    )
                    .child(digit_btn("pin-0", "0", 0, cx))
                    .child(
                        h_flex()
                            .id("pin-back")
                            .flex_1()
                            .h(px(48.0))
                            .cursor_pointer()
                            .rounded_xl()
                            .bg(p.surface_inset)
                            .border_1()
                            .border_color(p.border)
                            .hover(move |s| s.bg(p.surface_hover).border_color(p.primary))
                            .items_center()
                            .justify_center()
                            .on_click(cx.listener(|this, _, _, cx| {
                                cx.stop_propagation();
                                this.backspace(cx);
                            }))
                            .child(
                                AppIcon::new(IconName::ArrowLeft)
                                    .size(px(18.0))
                                    .color(p.text),
                            ),
                    ),
            );

        let is_open_cash = self.mode == PinpadMode::OpenCash;

        let close_x_btn = div()
            .id("pinpad-close-x")
            .size(px(30.0))
            .rounded_lg()
            .bg(p.surface_inset)
            .border_1()
            .border_color(p.border)
            .hover(move |s| s.bg(p.surface_hover).border_color(p.primary))
            .flex()
            .items_center()
            .justify_center()
            .cursor_pointer()
            .on_click(cx.listener(|this, _, _, cx| {
                cx.stop_propagation();
                this.close_animated(cx);
            }))
            .child(AppIcon::new(IconName::Close).size(px(14.0)).color(p.text));

        let header_el = if is_open_cash {
            h_flex()
                .w_full()
                .items_center()
                .justify_between()
                .child(
                    h_flex()
                        .items_center()
                        .gap_2p5()
                        .child(
                            div()
                                .size(px(36.0))
                                .rounded_xl()
                                .bg(p.primary_soft)
                                .border_1()
                                .border_color(p.primary_border)
                                .flex()
                                .items_center()
                                .justify_center()
                                .child(
                                    AppIcon::new(IconName::Wallet)
                                        .size(px(18.0))
                                        .color(p.primary),
                                ),
                        )
                        .child(
                            v_flex()
                                .child(
                                    div()
                                        .font_family(FONT_HEADING)
                                        .text_base()
                                        .font_bold()
                                        .text_color(p.text)
                                        .child("Aperturar Caja"),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(p.text_muted)
                                        .child("Ingresa el monto inicial en efectivo (formato 0.00)"),
                                ),
                        ),
                )
                .child(close_x_btn)
                .into_any_element()
        } else {
            h_flex()
                .w_full()
                .items_center()
                .justify_end()
                .child(close_x_btn)
                .into_any_element()
        };

        let mut card = v_flex()
            .id("open-cash-pinpad-card")
            .relative()
            .w(px(if is_open_cash { 420.0 } else { 360.0 }))
            .max_w_full()
            .p_5()
            .rounded_2xl()
            .bg(p.surface)
            .border_1()
            .border_color(p.border)
            .shadow_lg()
            .gap_3p5()
            .occlude()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(|_, _, cx| cx.stop_propagation())
            .child(header_el)
            // Pantalla grande 0.00 + botón Limpiar
            .child(
                v_flex()
                    .w_full()
                    .px_4()
                    .py_3()
                    .rounded_xl()
                    .bg(p.surface_inset)
                    .border_1()
                    .border_color(p.border)
                    .gap_1()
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
                                    .child(if is_open_cash {
                                        "FONDO DE APERTURA"
                                    } else {
                                        "MONTO (S/)"
                                    }),
                            )
                            .child(
                                div()
                                    .id("pinpad-clear")
                                    .cursor_pointer()
                                    .text_xs()
                                    .font_semibold()
                                    .text_color(p.primary)
                                    .hover(|s| s.opacity(0.8))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        cx.stop_propagation();
                                        this.clear(cx);
                                    }))
                                    .child("Limpiar"),
                            ),
                    )
                    .child(
                        div()
                            .w_full()
                            .text_right()
                            .font_family(FONT_HEADING)
                            .text_3xl()
                            .font_bold()
                            .text_color(p.text)
                            .child(format_soles(current_amount)),
                    ),
            );

        if is_open_cash {
            card = card.child(quick_chips);
        }

        let confirm_label = if is_open_cash {
            format!("Confirmar Apertura ({})", format_soles(current_amount))
        } else {
            "Confirmar".to_string()
        };

        let mut actions = v_flex().w_full().gap_2().child(
            h_flex()
                .id("pinpad-confirm-open")
                .w_full()
                .h(px(44.0))
                .cursor_pointer()
                .rounded_xl()
                .bg(p.primary)
                .hover(move |s| s.bg(p.primary_hover))
                .active(move |s| s.bg(p.primary_active))
                .items_center()
                .justify_center()
                .gap_2()
                .on_click(cx.listener(move |this, _, _, cx| {
                    cx.stop_propagation();
                    this.confirm_with(current_amount, cx);
                }))
                .child(
                    AppIcon::new(IconName::Check)
                        .size(px(16.0))
                        .color(rgb(0xffffff)),
                )
                .child(
                    div()
                        .font_family(FONT_HEADING)
                        .text_sm()
                        .font_bold()
                        .text_color(rgb(0xffffff))
                        .child(confirm_label),
                ),
        );

        if is_open_cash {
            actions = actions.child(
                h_flex()
                    .id("pinpad-open-zero")
                    .w_full()
                    .h(px(38.0))
                    .cursor_pointer()
                    .rounded_xl()
                    .bg(p.surface_inset)
                    .border_1()
                    .border_color(p.border)
                    .hover(move |s| s.bg(p.surface_hover).border_color(p.primary))
                    .items_center()
                    .justify_center()
                    .text_xs()
                    .font_semibold()
                    .text_color(p.text)
                    .on_click(cx.listener(|this, _, _, cx| {
                        cx.stop_propagation();
                        this.confirm_with(0.0, cx);
                    }))
                    .child("Abrir caja con S/ 0.00"),
            );
        }

        let card = card
            .child(keypad)
            .child(actions)
            .with_animation(
                ("pinpad-card-anim", phase_id),
                Animation::new(anim_dur).with_easing(ease_out_quint()),
                move |el, delta| {
                    let progress = if closing { 1.0 - delta } else { delta };
                    el.opacity(progress).mt(px(lerp(16.0, 0.0, progress)))
                },
            );

        div()
            .id("open-cash-pinpad-backdrop")
            .track_focus(&self.focus_handle)
            .absolute()
            .inset_0()
            .occlude()
            .on_key_down(cx.listener(|this, ev: &KeyDownEvent, _, cx| {
                if this.handle_key_down(ev, cx) {
                    cx.stop_propagation();
                }
            }))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_mouse_down(MouseButton::Right, |_, _, cx| cx.stop_propagation())
            .on_scroll(|_, _, cx| cx.stop_propagation())
            .flex()
            .items_center()
            .justify_center()
            .p_4()
            .on_click(cx.listener(|this, _, _, cx| {
                this.close_animated(cx);
            }))
            .child(card)
            .with_animation(
                ("pinpad-backdrop-anim", phase_id),
                Animation::new(anim_dur).with_easing(ease_out_quint()),
                move |el, delta| {
                    let alpha = if closing {
                        lerp(0.48, 0.0, delta)
                    } else {
                        lerp(0.0, 0.48, delta)
                    };
                    el.bg(hsla(0.0, 0.0, 0.0, alpha))
                },
            )
            .into_any_element()
    }
}
