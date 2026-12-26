use crate::infra::config::UiConfig;
use crate::ui::icon::AppIcon;
use crate::ui::motion::{DURATION_NORMAL, DURATION_SMOOTH, lerp};
use crate::ui::tokens::{FONT_HEADING, Palette, SUCCESS_COLOR, tint_bg};
use gpui_kit::assets::IconName;
use gpui_kit::component::{StyledExt as _, h_flex, v_flex};
use gpui_kit::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TourEvent {
    StepChanged(usize),
    Finished,
}

/// Identifica qué componente real de la interfaz debe brillar/pulsar nativamente durante el Tour.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TourTarget {
    OpenCashButton,
    FirstCategory,
    FirstProduct,
    CobrarButton,
    PaymentOptions,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct TourHighlight(pub Option<TourTarget>);

impl Global for TourHighlight {}

impl TourHighlight {
    pub fn is(cx: &App, target: TourTarget) -> bool {
        cx.try_global::<Self>()
            .and_then(|h| h.0)
            .is_some_and(|t| t == target)
    }

    pub fn set(cx: &mut App, target: Option<TourTarget>) {
        cx.set_global(Self(target));
    }
}

#[derive(Clone, Copy)]
struct TourRect {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
}

struct TourStepDef {
    title: &'static str,
    body: &'static str,
    action_prompt: Option<&'static str>,
    icon: IconName,
}

const TOUR_STEPS: &[TourStepDef] = &[
    TourStepDef {
        title: "¡Bienvenido a RustShop!",
        body: "Desde este menú lateral navegas por toda tu tienda: Venta, Stock, Caja, Clientes, Reportes y Ajustes. Puedes arrastrar su borde derecho para ajustarlo a tu gusto.",
        action_prompt: None,
        icon: IconName::Store,
    },
    TourStepDef {
        title: "Apertura y control de Caja",
        body: "Antes de vender, abre tu turno ingresando tu sencillo con el Pinpad. Aquí también verás tus productos y categorías más vendidos, ingresos/egresos y el botón rojo para cerrar caja al final del turno.",
        action_prompt: Some("Acción requerida: haz clic en '+ Aperturar tu Caja'"),
        icon: IconName::Wallet,
    },
    TourStepDef {
        title: "Elige una categoría",
        body: "Tus productos están agrupados por categorías para atender rápido. Haz clic en la categoría que está brillando (o cualquier otra) para entrar y ver sus productos.",
        action_prompt: Some("Acción requerida: haz clic en una categoría"),
        icon: IconName::ShoppingCart,
    },
    TourStepDef {
        title: "Agrega un producto al pedido",
        body: "Haz clic en el producto que está brillando para sumar 1 unidad al carrito. Si un producto tiene docenas, bolsas o combos, toca el botón '+N' en su esquina superior.",
        action_prompt: Some("Acción requerida: haz clic en un producto"),
        icon: IconName::Package,
    },
    TourStepDef {
        title: "Tu pedido, Cliente y botón Cobrar",
        body: "Aquí ves el detalle del pedido. Puedes buscar un cliente arriba (o crearlo con '+'). Ahora dale clic al botón 'Cobrar' que está brillando abajo para pasar a las opciones de pago.",
        action_prompt: Some("Acción requerida: haz clic en el botón 'Cobrar'"),
        icon: IconName::User,
    },
    TourStepDef {
        title: "Medios de Pago y Fiado Automático",
        body: "Elige Efectivo, Yape/Plin o Tarjeta, combina pagos mixtos o usa el teclado Pinpad. Si tienes un cliente seleccionado y finalizas sin elegir ningún medio de pago (o pagando menos), el saldo pendiente se registra automáticamente como Fiado.",
        action_prompt: None,
        icon: IconName::CreditCard,
    },
    TourStepDef {
        title: "Stock Master-Detail y Kardex",
        body: "Haz clic en cualquier producto para abrir su Inspector a la derecha: repón mercadería, edita precios o revisa sus últimos movimientos. Usa '▾ Resumen' para ver las métricas.",
        action_prompt: None,
        icon: IconName::Box,
    },
    TourStepDef {
        title: "Clientes, Reportes y Respaldos",
        body: "En Clientes llevas tus fiados y abonos parciales, en Reportes ves tus ganancias por semana o mes, y en Ajustes configuras el tema, tu PIN de dueño y copias de seguridad.",
        action_prompt: None,
        icon: IconName::TrendingUp,
    },
];

/// Overlay de Tour Guiado interactivo con Spotlight real en GPU:
/// - Los 4 cuadrantes oscuros y el Tooltip bloquean clics fuera del foco.
/// - El área iluminada queda 100% clicable y los propios componentes brillan vía `TourHighlight`.
/// - Los pasos interactivos bloquean el botón "Siguiente" hasta que el usuario realiza la acción.
pub struct OnboardingTourOverlay {
    active: bool,
    step: usize,
    prev_step: usize,
    seq: usize,
    pub step_done_hint: Option<String>,
}

impl EventEmitter<TourEvent> for OnboardingTourOverlay {}

impl OnboardingTourOverlay {
    pub fn new() -> Self {
        Self {
            active: false,
            step: 0,
            prev_step: 0,
            seq: 0,
            step_done_hint: None,
        }
    }

    pub fn is_active(&self) -> bool {
        self.active
    }

    pub fn current_step(&self) -> usize {
        self.step
    }

    /// Devuelve `true` si el paso actual exige que el usuario complete la acción real
    /// antes de poder avanzar con "Siguiente".
    pub fn requires_action(&self) -> bool {
        match self.step {
            1 => self.step_done_hint.is_none(), // Solo obligatorio si la caja está cerrada
            2 | 3 | 4 => true,
            _ => false,
        }
    }

    fn sync_highlight(&self, cx: &mut Context<Self>) {
        let target = if !self.active || self.step_done_hint.is_some() {
            None
        } else {
            match self.step {
                1 => Some(TourTarget::OpenCashButton),
                2 => Some(TourTarget::FirstCategory),
                3 => Some(TourTarget::FirstProduct),
                4 => Some(TourTarget::CobrarButton),
                5 => Some(TourTarget::PaymentOptions),
                _ => None,
            }
        };
        TourHighlight::set(cx, target);
    }

    pub fn set_step_done_hint(&mut self, hint: Option<String>, cx: &mut Context<Self>) {
        if self.step_done_hint != hint {
            self.step_done_hint = hint;
            self.sync_highlight(cx);
            cx.notify();
        }
    }

    pub fn start(&mut self, cx: &mut Context<Self>) {
        self.active = true;
        self.prev_step = 0;
        self.step = 0;
        self.seq += 1;
        self.step_done_hint = None;
        self.sync_highlight(cx);
        cx.emit(TourEvent::StepChanged(0));
        cx.notify();
    }

    /// Avance manual del usuario (botón Siguiente o flecha derecha): bloqueado en pasos interactivos.
    pub fn next_if_allowed(&mut self, cx: &mut Context<Self>) {
        if !self.active || self.requires_action() {
            return;
        }
        self.advance_from_action(cx);
    }

    /// Avance automático disparado cuando el usuario completa la acción real del paso.
    pub fn advance_from_action(&mut self, cx: &mut Context<Self>) {
        if !self.active {
            return;
        }
        if self.step + 1 >= TOUR_STEPS.len() {
            self.finish(cx);
        } else {
            self.prev_step = self.step;
            self.step += 1;
            self.seq += 1;
            self.step_done_hint = None;
            self.sync_highlight(cx);
            cx.emit(TourEvent::StepChanged(self.step));
            cx.notify();
        }
    }

    pub fn prev(&mut self, cx: &mut Context<Self>) {
        if !self.active || self.step == 0 {
            return;
        }
        self.prev_step = self.step;
        self.step -= 1;
        self.seq += 1;
        self.step_done_hint = None;
        self.sync_highlight(cx);
        cx.emit(TourEvent::StepChanged(self.step));
        cx.notify();
    }

    pub fn jump_to(&mut self, idx: usize, cx: &mut Context<Self>) {
        if !self.active || idx >= TOUR_STEPS.len() || idx == self.step {
            return;
        }
        if idx > self.step && self.requires_action() {
            return;
        }
        self.prev_step = self.step;
        self.step = idx;
        self.seq += 1;
        self.step_done_hint = None;
        self.sync_highlight(cx);
        cx.emit(TourEvent::StepChanged(self.step));
        cx.notify();
    }

    pub fn finish(&mut self, cx: &mut Context<Self>) {
        if !self.active {
            return;
        }
        self.active = false;
        self.step_done_hint = None;
        TourHighlight::set(cx, None);
        UiConfig::update_and_save(cx, |cfg| cfg.tour_completed = true);
        cx.emit(TourEvent::Finished);
        cx.notify();
    }

    fn rect_for_step(step: usize, vp_w: f32, vp_h: f32, rail_w: f32) -> TourRect {
        let header_h = 52.0;
        let content_x = rail_w + 12.0;
        let content_w = (vp_w - rail_w - 24.0).max(300.0);
        let content_h = (vp_h - header_h - 24.0).max(260.0);

        match step {
            0 => TourRect {
                x: 4.0,
                y: header_h + 4.0,
                w: rail_w - 4.0,
                h: (vp_h - header_h - 8.0).max(200.0),
            },
            1 => TourRect {
                x: content_x,
                y: header_h + 12.0,
                w: content_w,
                h: (content_h * 0.46).clamp(180.0, 290.0),
            },
            2 | 3 => TourRect {
                x: rail_w + 382.0,
                y: header_h + 12.0,
                w: (vp_w - rail_w - 396.0).max(260.0),
                h: content_h,
            },
            4 => TourRect {
                x: content_x,
                y: header_h + 12.0,
                w: 362.0,
                h: content_h,
            },
            5 => TourRect {
                x: rail_w + 382.0,
                y: header_h + 12.0,
                w: (vp_w - rail_w - 396.0).max(260.0),
                h: content_h,
            },
            6 => TourRect {
                x: content_x,
                y: header_h + 12.0,
                w: content_w,
                h: (content_h * 0.58).clamp(240.0, 420.0),
            },
            _ => TourRect {
                x: content_x,
                y: header_h + 12.0,
                w: content_w,
                h: (content_h * 0.42).clamp(180.0, 260.0),
            },
        }
    }
}

impl Render for OnboardingTourOverlay {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if !self.active {
            return div().into_any_element();
        }

        let p = Palette::at_zone(cx, 0.5);
        let ok_green = rgb(SUCCESS_COLOR);
        let vp = window.viewport_size();
        let vp_w = f32::from(vp.width).max(800.0);
        let vp_h = f32::from(vp.height).max(600.0);
        let rail_w = UiConfig::get(cx).sidebar_width.clamp(72.0, 220.0);

        let from_r = Self::rect_for_step(self.prev_step, vp_w, vp_h, rail_w);
        let to_r = Self::rect_for_step(self.step, vp_w, vp_h, rail_w);
        let def = &TOUR_STEPS[self.step];
        let total = TOUR_STEPS.len();
        let curr_step = self.step;
        let is_last = curr_step + 1 >= total;
        let locked = self.requires_action();
        let anim_dur = UiConfig::anim_dur(cx, DURATION_SMOOTH);
        let card_dur = UiConfig::anim_dur(cx, DURATION_NORMAL);
        let seq = self.seq;

        let dim = hsla(0.0, 0.0, 0.0, 0.62);

        let card_w = 430.0_f32;
        let card_h = 225.0_f32;
        let (card_x, card_y) = if to_r.x + to_r.w + 20.0 + card_w <= vp_w - 16.0 {
            (
                to_r.x + to_r.w + 20.0,
                (to_r.y + 18.0).clamp(68.0, (vp_h - card_h - 20.0).max(68.0)),
            )
        } else if to_r.x - 20.0 - card_w >= 16.0 {
            (
                to_r.x - 20.0 - card_w,
                (to_r.y + 18.0).clamp(68.0, (vp_h - card_h - 20.0).max(68.0)),
            )
        } else if to_r.y + to_r.h + 18.0 + card_h <= vp_h - 16.0 {
            (
                (to_r.x + (to_r.w - card_w) * 0.5).clamp(16.0, (vp_w - card_w - 16.0).max(16.0)),
                to_r.y + to_r.h + 18.0,
            )
        } else {
            ((vp_w - card_w) * 0.5, (vp_h - card_h - 28.0).max(68.0))
        };

        let mut dots = h_flex().items_center().gap_1();
        for idx in 0..total {
            let active = idx == curr_step;
            let dot_blocked = idx > curr_step && locked;
            dots = dots.child(
                div()
                    .id(("tour-dot", idx))
                    .cursor(if dot_blocked {
                        CursorStyle::OperationNotAllowed
                    } else {
                        CursorStyle::PointingHand
                    })
                    .h(px(7.0))
                    .w(px(if active { 18.0 } else { 7.0 }))
                    .rounded_full()
                    .bg(if active { p.primary } else { p.border })
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.jump_to(idx, cx);
                    })),
            );
        }

        let interactive_status = if let Some(done_msg) = self.step_done_hint.clone() {
            Some(
                h_flex()
                    .items_center()
                    .gap_1p5()
                    .px_2p5()
                    .py_1()
                    .rounded_full()
                    .bg(tint_bg(ok_green, 0.14))
                    .child(AppIcon::new(IconName::CircleCheck).size(px(13.0)).color(ok_green))
                    .child(
                        div()
                            .text_xs()
                            .font_semibold()
                            .text_color(ok_green)
                            .child(done_msg),
                    )
                    .into_any_element(),
            )
        } else {
            def.action_prompt.map(|prompt| {
                h_flex()
                    .items_center()
                    .gap_1p5()
                    .child(div().size(px(7.0)).rounded_full().bg(p.primary))
                    .child(
                        div()
                            .text_xs()
                            .font_semibold()
                            .text_color(p.primary)
                            .child(prompt),
                    )
                    .into_any_element()
            })
        };

        let tooltip = v_flex()
            .id("tour-tooltip-card")
            .absolute()
            .left(px(card_x))
            .top(px(card_y))
            .w(px(card_w))
            .p_5()
            .rounded_2xl()
            .bg(p.surface)
            .border_1()
            .border_color(p.primary)
            .shadow_lg()
            .gap_3()
            .occlude()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_scroll(|_, _, cx| cx.stop_propagation())
            .child(
                h_flex()
                    .w_full()
                    .items_center()
                    .justify_between()
                    .child(
                        h_flex()
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .size(px(30.0))
                                    .rounded_lg()
                                    .bg(p.primary_soft)
                                    .border_1()
                                    .border_color(p.primary_border)
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .child(AppIcon::new(def.icon).size(px(15.0)).color(p.primary)),
                            )
                            .child(
                                div()
                                    .px_2()
                                    .py_0p5()
                                    .rounded_full()
                                    .bg(p.primary_soft)
                                    .text_xs()
                                    .font_bold()
                                    .text_color(p.primary)
                                    .child(format!("Paso {} de {total}", curr_step + 1)),
                            ),
                    )
                    .child(
                        div()
                            .id("tour-skip-btn")
                            .cursor_pointer()
                            .px_2()
                            .py_1()
                            .rounded_md()
                            .hover(move |s| s.bg(p.surface_hover))
                            .text_xs()
                            .font_semibold()
                            .text_color(p.text_muted)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.finish(cx);
                            }))
                            .child("Saltar tour"),
                    ),
            )
            .child(
                v_flex()
                    .gap_1p5()
                    .child(
                        div()
                            .font_family(FONT_HEADING)
                            .text_base()
                            .font_bold()
                            .text_color(p.text)
                            .child(def.title),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(p.text_muted)
                            .child(def.body),
                    ),
            )
            .children(interactive_status)
            .child(
                h_flex()
                    .w_full()
                    .pt_1()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .child(dots)
                    .child(
                        h_flex()
                            .items_center()
                            .gap_2()
                            .flex_shrink_0()
                            .children((curr_step > 0).then(|| {
                                h_flex()
                                    .id("tour-prev-btn")
                                    .cursor_pointer()
                                    .px_3()
                                    .h(px(34.0))
                                    .rounded_xl()
                                    .bg(p.surface_inset)
                                    .border_1()
                                    .border_color(p.border)
                                    .hover(move |s| s.bg(p.surface_hover))
                                    .items_center()
                                    .text_xs()
                                    .font_semibold()
                                    .whitespace_nowrap()
                                    .text_color(p.text)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.prev(cx);
                                    }))
                                    .child("Anterior")
                            }))
                            .child(
                                h_flex()
                                    .id("tour-next-btn")
                                    .cursor(if locked {
                                        CursorStyle::OperationNotAllowed
                                    } else {
                                        CursorStyle::PointingHand
                                    })
                                    .px_4()
                                    .h(px(34.0))
                                    .rounded_xl()
                                    .bg(if locked { p.surface_inset } else { p.primary })
                                    .border_1()
                                    .border_color(if locked { p.border } else { p.primary })
                                    .opacity(if locked { 0.55 } else { 1.0 })
                                    .hover(move |s| {
                                        if locked {
                                            s
                                        } else {
                                            s.bg(p.primary_hover)
                                        }
                                    })
                                    .items_center()
                                    .gap_1p5()
                                    .font_family(FONT_HEADING)
                                    .text_xs()
                                    .font_bold()
                                    .whitespace_nowrap()
                                    .text_color(if locked {
                                        p.text_muted
                                    } else {
                                        rgb(0xffffff).into()
                                    })
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.next_if_allowed(cx);
                                    }))
                                    .child(if is_last { "¡Empezar!" } else { "Siguiente" }),
                            ),
                    ),
            )
            .with_animation(
                ("tour-card-anim", seq),
                Animation::new(card_dur).with_easing(ease_out_quint()),
                |el, delta| el.opacity(delta).mt(px(lerp(10.0, 0.0, delta))),
            );

        let top_mask = div()
            .id("tour-mask-top")
            .absolute()
            .top_0()
            .left_0()
            .right_0()
            .bg(dim)
            .occlude()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_scroll(|_, _, cx| cx.stop_propagation())
            .with_animation(
                ("tour-m-top", seq),
                Animation::new(anim_dur).with_easing(ease_out_quint()),
                move |el, d| el.h(px(lerp(from_r.y, to_r.y, d).max(0.0))),
            );

        let bottom_mask = div()
            .id("tour-mask-bot")
            .absolute()
            .left_0()
            .right_0()
            .bottom_0()
            .bg(dim)
            .occlude()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_scroll(|_, _, cx| cx.stop_propagation())
            .with_animation(
                ("tour-m-bot", seq),
                Animation::new(anim_dur).with_easing(ease_out_quint()),
                move |el, d| {
                    let y2 = lerp(from_r.y + from_r.h, to_r.y + to_r.h, d);
                    el.top(px(y2.clamp(0.0, vp_h)))
                },
            );

        let left_mask = div()
            .id("tour-mask-left")
            .absolute()
            .left_0()
            .bg(dim)
            .occlude()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_scroll(|_, _, cx| cx.stop_propagation())
            .with_animation(
                ("tour-m-left", seq),
                Animation::new(anim_dur).with_easing(ease_out_quint()),
                move |el, d| {
                    let y = lerp(from_r.y, to_r.y, d);
                    let h = lerp(from_r.h, to_r.h, d);
                    let x = lerp(from_r.x, to_r.x, d);
                    el.top(px(y.max(0.0)))
                        .h(px(h.max(0.0)))
                        .w(px(x.max(0.0)))
                },
            );

        let right_mask = div()
            .id("tour-mask-right")
            .absolute()
            .right_0()
            .bg(dim)
            .occlude()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_scroll(|_, _, cx| cx.stop_propagation())
            .with_animation(
                ("tour-m-right", seq),
                Animation::new(anim_dur).with_easing(ease_out_quint()),
                move |el, d| {
                    let y = lerp(from_r.y, to_r.y, d);
                    let h = lerp(from_r.h, to_r.h, d);
                    let x2 = lerp(from_r.x + from_r.w, to_r.x + to_r.w, d);
                    el.top(px(y.max(0.0)))
                        .h(px(h.max(0.0)))
                        .left(px(x2.clamp(0.0, vp_w)))
                },
            );

        let spotlight_ring = div()
            .absolute()
            .rounded_2xl()
            .border_2()
            .border_color(p.primary)
            .with_animation(
                ("tour-ring", seq),
                Animation::new(anim_dur).with_easing(ease_out_quint()),
                move |el, d| {
                    let x = lerp(from_r.x, to_r.x, d);
                    let y = lerp(from_r.y, to_r.y, d);
                    let w = lerp(from_r.w, to_r.w, d);
                    let h = lerp(from_r.h, to_r.h, d);
                    el.left(px(x)).top(px(y)).w(px(w)).h(px(h))
                },
            );

        div()
            .absolute()
            .inset_0()
            .child(top_mask)
            .child(bottom_mask)
            .child(left_mask)
            .child(right_mask)
            .child(spotlight_ring)
            .child(tooltip)
            .into_any_element()
    }
}
