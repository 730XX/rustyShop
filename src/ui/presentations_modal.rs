use crate::domain::money::format_soles;
use crate::domain::product::Product;
use crate::domain::sale::SaleUnitMode;
use crate::infra::config::UiConfig;
use crate::ui::icon::AppIcon;
use crate::ui::motion::{DURATION_FAST, DURATION_NORMAL, lerp};
use crate::ui::tokens::{FONT_HEADING, Palette};
use gpui_kit::assets::IconName;
use gpui_kit::component::{StyledExt as _, h_flex, v_flex};
use gpui_kit::*;
use std::rc::Rc;

pub struct PresentationsModalStateChanged;

/// Modal a pantalla completa (con `.occlude()`) para elegir entre Unidad
/// o cualquiera de las múltiples presentaciones configuradas de un producto.
pub struct PresentationsModal {
    product: Option<Product>,
    closing: bool,
    seq: usize,
    on_select: Option<Rc<dyn Fn(Product, SaleUnitMode, &mut App)>>,
}

impl EventEmitter<PresentationsModalStateChanged> for PresentationsModal {}

impl PresentationsModal {
    pub fn new() -> Self {
        Self {
            product: None,
            closing: false,
            seq: 0,
            on_select: None,
        }
    }

    pub fn is_active(&self) -> bool {
        self.product.is_some()
    }

    pub fn dismiss(&mut self, cx: &mut Context<Self>) {
        self.close_animated(cx);
    }

    pub fn show(
        &mut self,
        product: Product,
        on_select: impl Fn(Product, SaleUnitMode, &mut App) + 'static,
        cx: &mut Context<Self>,
    ) {
        self.product = Some(product);
        self.closing = false;
        self.seq += 1;
        self.on_select = Some(Rc::new(on_select));
        cx.emit(PresentationsModalStateChanged);
        cx.notify();
    }

    fn close_animated(&mut self, cx: &mut Context<Self>) {
        if self.product.is_none() || self.closing {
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
                    this.product = None;
                    this.closing = false;
                    this.on_select = None;
                    cx.emit(PresentationsModalStateChanged);
                    cx.notify();
                }
            });
        })
        .detach();
    }

    fn pick(&mut self, mode: SaleUnitMode, cx: &mut Context<Self>) {
        if self.closing {
            return;
        }
        if let (Some(prod), Some(cb)) = (self.product.clone(), self.on_select.clone()) {
            cb(prod, mode, cx);
        }
        self.close_animated(cx);
    }
}

impl Render for PresentationsModal {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(product) = self.product.clone() else {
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

        let mut options = v_flex().w_full().gap_2();

        // Opción base: 1 Unidad
        options = options.child(
            h_flex()
                .id("pres-opt-unit")
                .w_full()
                .px_4()
                .py_3()
                .rounded_xl()
                .cursor_pointer()
                .bg(p.surface_inset)
                .border_1()
                .border_color(p.border)
                .hover(move |s| s.bg(p.primary_soft).border_color(p.primary))
                .items_center()
                .justify_between()
                .on_click(cx.listener(|this, _, _, cx| {
                    cx.stop_propagation();
                    this.pick(SaleUnitMode::Unit, cx);
                }))
                .child(
                    v_flex()
                        .gap_0p5()
                        .child(
                            div()
                                .text_sm()
                                .font_bold()
                                .text_color(p.text)
                                .child("Por Unidad"),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(p.text_muted)
                                .child("Descuenta 1 und. del stock"),
                        ),
                )
                .child(
                    div()
                        .font_family(FONT_HEADING)
                        .text_base()
                        .font_bold()
                        .text_color(p.primary)
                        .child(format_soles(product.unit_price)),
                ),
        );

        // Presentaciones configuradas del producto
        for (idx, pres) in product.presentations.iter().enumerate() {
            let label = pres.label.clone();
            let units = pres.units_per_pack.max(1);
            let price = pres.price;
            let unit_equiv = price / (units as f64);

            options = options.child(
                h_flex()
                    .id(("pres-opt", idx))
                    .w_full()
                    .px_4()
                    .py_3()
                    .rounded_xl()
                    .cursor_pointer()
                    .bg(p.primary_soft)
                    .border_1()
                    .border_color(p.primary_border)
                    .hover(move |s| s.border_color(p.primary).bg(p.surface_hover))
                    .items_center()
                    .justify_between()
                    .on_click(cx.listener({
                        let lbl = label.clone();
                        move |this, _, _, cx| {
                            cx.stop_propagation();
                            this.pick(
                                SaleUnitMode::Presentation {
                                    label: lbl.clone(),
                                    units_per_pack: units,
                                    price,
                                },
                                cx,
                            );
                        }
                    }))
                    .child(
                        v_flex()
                            .gap_0p5()
                            .child(
                                h_flex()
                                    .items_center()
                                    .gap_2()
                                    .child(
                                        div()
                                            .text_sm()
                                            .font_bold()
                                            .text_color(p.text)
                                            .child(label),
                                    )
                                    .child(
                                        div()
                                            .px_2()
                                            .py_0p5()
                                            .rounded_full()
                                            .bg(p.surface)
                                            .border_1()
                                            .border_color(p.primary_border)
                                            .text_xs()
                                            .font_semibold()
                                            .text_color(p.primary)
                                            .child(format!("x{units} und.")),
                                    ),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(p.text_muted)
                                    .child(format!("Sale a {} c/u", format_soles(unit_equiv))),
                            ),
                    )
                    .child(
                        div()
                            .font_family(FONT_HEADING)
                            .text_base()
                            .font_bold()
                            .text_color(p.primary)
                            .child(format_soles(price)),
                    ),
            );
        }

        let card = v_flex()
            .id("presentations-modal-card")
            .w(px(440.0))
            .max_w_full()
            .max_h(px(560.0))
            .p_5()
            .rounded_2xl()
            .bg(p.surface)
            .border_1()
            .border_color(p.border)
            .shadow_lg()
            .gap_4()
            .occlude()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(|_, _, cx| cx.stop_propagation())
            .child(
                h_flex()
                    .w_full()
                    .items_center()
                    .justify_between()
                    .gap_3()
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w_0()
                            .child(
                                div()
                                    .text_xs()
                                    .font_bold()
                                    .text_color(p.primary)
                                    .child("ELEGIR PRESENTACIÓN"),
                            )
                            .child(
                                div()
                                    .font_family(FONT_HEADING)
                                    .text_base()
                                    .font_bold()
                                    .text_color(p.text)
                                    .child(product.name.clone()),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(p.text_muted)
                                    .child(format!("Stock disponible: {} und.", product.stock_units)),
                            ),
                    )
                    .child(
                        div()
                            .id("pres-modal-close")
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
                            .child(AppIcon::new(IconName::Close).size(px(14.0)).color(p.text)),
                    ),
            )
            .child(
                div()
                    .id("pres-options-scroll")
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .overflow_y_scroll()
                    .child(options),
            )
            .with_animation(
                ("pres-card-anim", phase_id),
                Animation::new(anim_dur).with_easing(ease_out_quint()),
                move |el, delta| {
                    let progress = if closing { 1.0 - delta } else { delta };
                    el.opacity(progress).mt(px(lerp(16.0, 0.0, progress)))
                },
            );

        div()
            .id("presentations-modal-backdrop")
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
                this.close_animated(cx);
            }))
            .child(card)
            .with_animation(
                ("pres-backdrop-anim", phase_id),
                Animation::new(anim_dur).with_easing(ease_out_quint()),
                move |el, delta| {
                    let alpha = if closing {
                        lerp(0.46, 0.0, delta)
                    } else {
                        lerp(0.0, 0.46, delta)
                    };
                    el.bg(hsla(0.0, 0.0, 0.0, alpha))
                },
            )
            .into_any_element()
    }
}
