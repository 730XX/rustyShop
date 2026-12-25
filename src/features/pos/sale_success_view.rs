use super::{PosRightMode, PosView};
use crate::domain::money::format_soles;
use crate::domain::sale::PaymentMethod;
use crate::infra::ticket::print_ticket_windows;
use crate::ui::motion::{DURATION_SMOOTH, lerp};
use crate::ui::tokens::{Palette, SUCCESS_COLOR, tint_bg};
use crate::ui::{AppIcon, Badge};
use gpui_kit::assets::IconName;
use gpui_kit::component::{StyledExt as _, h_flex, v_flex};
use gpui_kit::*;

/// Pantalla completa dedicada de "Venta Exitosa" con desglose de pago,
/// descuento, productos comprados y acciones rápidas (Imprimir / Nueva Venta).
pub fn render_sale_success_view(view: &PosView, cx: &mut Context<PosView>) -> impl IntoElement {
    let p = Palette::at_zone(cx, 0.40);
    let ok_green = rgb(SUCCESS_COLOR);

    let Some((sale, items)) = view.last_sale.as_ref() else {
        return div().size_full().into_any_element();
    };

    let sale_c = sale.clone();
    let items_c = items.clone();
    let payment_icon = match sale.payment_method {
        PaymentMethod::Efectivo => IconName::Banknote,
        PaymentMethod::YapePlin => IconName::Smartphone,
        PaymentMethod::Tarjeta => IconName::CreditCard,
    };

    let summary_tile = |label: &'static str, value: String, highlight: Option<Rgba>| {
        v_flex()
            .flex_1()
            .p_3()
            .rounded_xl()
            .bg(p.surface_inset)
            .border_1()
            .border_color(p.border)
            .gap_1()
            .child(
                div()
                    .text_xs()
                    .font_semibold()
                    .text_color(p.text_muted)
                    .child(label),
            )
            .child(
                div()
                    .text_base()
                    .font_bold()
                    .text_color(highlight.map(Into::into).unwrap_or(p.text))
                    .child(value),
            )
    };

    let mut items_list = v_flex().w_full();
    for (idx, it) in items.iter().enumerate() {
        items_list = items_list.child(
            h_flex()
                .id(("success-item", idx))
                .w_full()
                .px_3p5()
                .py_2()
                .border_b_1()
                .border_color(p.border)
                .items_center()
                .justify_between()
                .text_xs()
                .child(
                    h_flex()
                        .items_center()
                        .gap_2p5()
                        .child(
                            div()
                                .min_w(px(28.0))
                                .px_1p5()
                                .py_0p5()
                                .rounded_md()
                                .bg(p.primary_soft)
                                .text_center()
                                .font_bold()
                                .text_color(p.primary)
                                .child(format!("{}x", it.quantity)),
                        )
                        .child(
                            v_flex()
                                .child(
                                    div()
                                        .font_semibold()
                                        .text_color(p.text)
                                        .child(it.product_name.clone()),
                                )
                                .child(
                                    div()
                                        .text_color(p.text_muted)
                                        .child(format!(
                                            "{} · {} c/u",
                                            it.mode_label,
                                            format_soles(it.unit_price)
                                        )),
                                ),
                        ),
                )
                .child(
                    div()
                        .font_bold()
                        .text_color(p.text)
                        .child(format_soles(it.subtotal)),
                ),
        );
    }

    let card = v_flex()
        .w(px(680.0))
        .max_w_full()
        .max_h_full()
        .rounded_2xl()
        .overflow_hidden()
        .bg(p.surface)
        .border_1()
        .border_color(p.border)
        .shadow_md()
        // Celebratory top header
        .child(
            v_flex()
                .w_full()
                .py_6()
                .px_6()
                .bg(tint_bg(ok_green, 0.06))
                .border_b_1()
                .border_color(p.border)
                .items_center()
                .gap_2()
                .child(
                    div()
                        .size(px(64.0))
                        .rounded_full()
                        .bg(tint_bg(ok_green, 0.14))
                        .border_2()
                        .border_color(tint_bg(ok_green, 0.35))
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(AppIcon::new(IconName::CircleCheck).size(px(34.0)).color(ok_green))
                        .with_animation(
                            ("success-badge", sale.id as usize),
                            Animation::new(DURATION_SMOOTH).with_easing(ease_out_quint()),
                            |el, delta| el.opacity(delta).mt(px(lerp(12.0, 0.0, delta))),
                        ),
                )
                .child(
                    div()
                        .text_xl()
                        .font_bold()
                        .text_color(p.text)
                        .child("¡Venta realizada con éxito!"),
                )
                .child(
                    h_flex()
                        .items_center()
                        .gap_2()
                        .child(Badge::new(format!("Ticket #{:06}", sale.id)).info())
                        .child(
                            div()
                                .text_xs()
                                .text_color(p.text_muted)
                                .child(sale.created_at.clone()),
                        )
                        .child(
                            h_flex()
                                .px_2()
                                .py_0p5()
                                .rounded_full()
                                .bg(p.surface)
                                .border_1()
                                .border_color(p.border)
                                .items_center()
                                .gap_1()
                                .child(
                                    AppIcon::new(payment_icon)
                                        .size(px(12.0))
                                        .color(p.primary),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .font_medium()
                                        .text_color(p.text)
                                        .child(sale.payment_method.as_str()),
                                ),
                        ),
                ),
        )
        // Body: Payment summary + Items list + Totals
        .child(
            v_flex()
                .flex_1()
                .min_h_0()
                .w_full()
                .p_5()
                .gap_4()
                .child(
                    h_flex()
                        .w_full()
                        .gap_3()
                        .child(summary_tile(
                            "MEDIO DE PAGO",
                            sale.payment_method.as_str().to_string(),
                            None,
                        ))
                        .child(summary_tile(
                            "MONTO RECIBIDO",
                            format_soles(sale.cash_received),
                            None,
                        ))
                        .child(summary_tile(
                            "VUELTO ENTREGADO",
                            format_soles(sale.change_amount),
                            Some(ok_green),
                        )),
                )
                .child(
                    v_flex()
                        .flex_1()
                        .min_h_0()
                        .w_full()
                        .rounded_xl()
                        .overflow_hidden()
                        .border_1()
                        .border_color(p.border)
                        .child(
                            h_flex()
                                .w_full()
                                .px_3p5()
                                .py_2()
                                .bg(p.surface_inset)
                                .border_b_1()
                                .border_color(p.border)
                                .justify_between()
                                .text_xs()
                                .font_semibold()
                                .text_color(p.text_muted)
                                .child(format!("PRODUCTOS COMPRADOS ({})", sale.items_count))
                                .child("SUBTOTAL"),
                        )
                        .child(
                            div()
                                .id("success-items-scroll")
                                .flex_1()
                                .min_h_0()
                                .max_h(px(210.0))
                                .overflow_y_scroll()
                                .child(items_list),
                        ),
                )
                .child(
                    v_flex()
                        .w_full()
                        .p_3p5()
                        .rounded_xl()
                        .bg(p.surface_inset)
                        .border_1()
                        .border_color(p.border)
                        .gap_1p5()
                        .child(
                            h_flex()
                                .w_full()
                                .justify_between()
                                .text_xs()
                                .text_color(p.text_muted)
                                .child("Subtotal")
                                .child(format_soles(sale.total)),
                        )
                        .child(
                            h_flex()
                                .w_full()
                                .justify_between()
                                .text_xs()
                                .text_color(p.text_muted)
                                .child("Descuento aplicado")
                                .child("S/ 0.00"),
                        )
                        .child(
                            h_flex()
                                .w_full()
                                .pt_1p5()
                                .border_t_1()
                                .border_color(p.border)
                                .items_baseline()
                                .justify_between()
                                .child(
                                    div()
                                        .text_sm()
                                        .font_bold()
                                        .text_color(p.text)
                                        .child("TOTAL PAGADO"),
                                )
                                .child(
                                    div()
                                        .text_2xl()
                                        .font_bold()
                                        .text_color(p.primary)
                                        .child(format_soles(sale.total)),
                                ),
                        ),
                ),
        )
        // Footer actions
        .child(
            h_flex()
                .w_full()
                .px_5()
                .py_4()
                .border_t_1()
                .border_color(p.border)
                .items_center()
                .justify_between()
                .gap_3()
                .child(
                    h_flex()
                        .id("success-print-btn")
                        .cursor_pointer()
                        .px_4()
                        .h(px(42.0))
                        .rounded_xl()
                        .bg(p.primary_soft)
                        .border_1()
                        .border_color(p.primary_border)
                        .hover(move |s| s.border_color(p.primary))
                        .items_center()
                        .gap_2()
                        .on_click(cx.listener(move |this, _, _, cx| {
                            match print_ticket_windows(&sale_c, &items_c) {
                                Ok(path) => this.store.update(cx, |s, cx| {
                                    s.toast_ok(
                                        format!("Ticket enviado a impresora ({})", path.display()),
                                        cx,
                                    )
                                }),
                                Err(e) => this.store.update(cx, |s, cx| s.toast_err(e, cx)),
                            }
                        }))
                        .child(AppIcon::new(IconName::Printer).size(px(16.0)).color(p.primary))
                        .child(
                            div()
                                .text_xs()
                                .font_semibold()
                                .text_color(p.primary)
                                .child("Imprimir Ticket"),
                        ),
                )
                .child(
                    h_flex()
                        .id("success-new-sale-btn")
                        .flex_1()
                        .cursor_pointer()
                        .h(px(42.0))
                        .rounded_xl()
                        .bg(p.primary)
                        .hover(move |s| s.bg(p.primary_hover))
                        .active(move |s| s.bg(p.primary_active))
                        .items_center()
                        .justify_center()
                        .gap_2()
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.switch_right_mode(PosRightMode::Catalog, -18.0, cx);
                        }))
                        .child(AppIcon::new(IconName::Plus).size(px(16.0)).color(rgb(0xffffff)))
                        .child(
                            div()
                                .text_sm()
                                .font_bold()
                                .text_color(rgb(0xffffff))
                                .child("Nueva Venta"),
                        ),
                ),
        );

    div()
        .size_full()
        .flex()
        .items_center()
        .justify_center()
        .p_5()
        .child(card)
        .with_animation(
            ("sale-success-screen", sale.id as usize),
            Animation::new(DURATION_SMOOTH).with_easing(ease_out_quint()),
            |el, delta| el.opacity(delta).mt(px(lerp(14.0, 0.0, delta))),
        )
        .into_any_element()
}
