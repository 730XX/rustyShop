use super::{PosRightMode, PosView};
use crate::domain::money::format_soles;
use crate::domain::sale::PaymentMethod;
use crate::ui::tokens::{DANGER_COLOR, Palette, SUCCESS_COLOR};
use crate::ui::AppIcon;
use gpui_kit::assets::IconName;
use gpui_kit::component::input::Input;
use gpui_kit::component::{ActiveTheme as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::*;

/// Pantalla derecha de Cobro segmentada (monedas/billetes peruanos 0.10..200.00,
/// Efectivo / Yape-Plin / Tarjeta, Falta Pagar / Vuelto y Finalizar Pago).
pub fn render_checkout_view(view: &PosView, cx: &mut Context<PosView>) -> impl IntoElement {
    let p = Palette::from_theme(cx.theme());
    let total = view.cart_total();
    let cash_recv = view.parsed_cash_received(cx);
    let missing = if view.payment_method == PaymentMethod::Efectivo && cash_recv > 0.0 && cash_recv < total {
        total - cash_recv
    } else {
        0.0
    };
    let change = if view.payment_method == PaymentMethod::Efectivo && cash_recv > total {
        cash_recv - total
    } else {
        0.0
    };

    let receipt_tabs = h_flex()
        .w_full()
        .h(px(48.0))
        .border_b_1()
        .border_color(p.border)
        .child(receipt_tab("Boleta de Venta", true, p))
        .child(receipt_tab("Nota de Venta", false, p));

    let total_header = h_flex()
        .w_full()
        .px_5()
        .py_3()
        .items_center()
        .justify_between()
        .child(
            v_flex()
                .gap_0p5()
                .child(
                    div()
                        .text_xs()
                        .font_semibold()
                        .text_color(p.text_muted)
                        .child("Moneda de facturación"),
                )
                .child(
                    div()
                        .px_3()
                        .py_1()
                        .rounded_lg()
                        .bg(p.surface_inset)
                        .border_1()
                        .border_color(p.border)
                        .text_xs()
                        .font_semibold()
                        .text_color(p.text)
                        .child("S/ Soles (PEN)"),
                ),
        )
        .child(
            h_flex()
                .items_baseline()
                .gap_2()
                .child(
                    div()
                        .text_xs()
                        .font_bold()
                        .text_color(p.primary)
                        .child("TOTAL A PAGAR:"),
                )
                .child(
                    div()
                        .text_3xl()
                        .font_bold()
                        .text_color(p.primary)
                        .child(format_soles(total)),
                ),
        );

    let mut method_tabs = h_flex().gap_1p5();
    for (i, &method) in PaymentMethod::ALL.iter().enumerate() {
        let active = view.payment_method == method;
        let icon = match method {
            PaymentMethod::Efectivo => IconName::Banknote,
            PaymentMethod::YapePlin => IconName::Smartphone,
            PaymentMethod::Tarjeta => IconName::CreditCard,
        };
        method_tabs = method_tabs.child(
            h_flex()
                .id(("chk-method", i))
                .cursor_pointer()
                .px_3p5()
                .py_2()
                .rounded_t_lg()
                .bg(if active { p.primary_soft } else { p.surface })
                .border_1()
                .border_color(if active { p.primary_border } else { p.border })
                .hover(move |s| s.bg(p.primary_soft))
                .items_center()
                .gap_1p5()
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.payment_method = method;
                    cx.notify();
                }))
                .child(
                    AppIcon::new(icon)
                        .size(px(14.0))
                        .color(if active { p.primary } else { p.text_muted }),
                )
                .child(
                    div()
                        .text_xs()
                        .font_semibold()
                        .text_color(if active { p.primary } else { p.text_muted })
                        .child(method.as_str()),
                ),
        );
    }

    let denominations: &[(&str, f64, bool)] = &[
        ("Exacto", total, true),
        ("0.10", 0.10, false),
        ("0.20", 0.20, false),
        ("0.50", 0.50, false),
        ("1.00", 1.00, false),
        ("2.00", 2.00, false),
        ("5.00", 5.00, false),
        ("10.00", 10.00, false),
        ("20.00", 20.00, false),
        ("50.00", 50.00, false),
        ("100.00", 100.00, false),
        ("200.00", 200.00, false),
    ];

    let mut denom_row = h_flex().w_full().gap_2().flex_wrap();
    for (i, &(lbl, val, is_exact)) in denominations.iter().enumerate() {
        denom_row = denom_row.child(
            div()
                .id(("denom", i))
                .cursor_pointer()
                .px_3()
                .py_2()
                .rounded_lg()
                .bg(p.surface)
                .border_1()
                .border_color(if is_exact { p.primary } else { p.border })
                .hover(move |s| s.bg(p.primary_soft).border_color(p.primary))
                .text_xs()
                .font_semibold()
                .text_color(if is_exact { p.primary } else { p.text })
                .on_click(cx.listener(move |this, _, window, cx| {
                    let next = if is_exact {
                        val.max(0.0)
                    } else {
                        this.parsed_cash_received(cx) + val
                    };
                    let formatted = format!("{:.2}", next);
                    this.cash_received_input
                        .update(cx, |s, cx| s.set_value(formatted, window, cx));
                    cx.notify();
                }))
                .child(lbl),
        );
    }

    let payment_body = v_flex()
        .flex_1()
        .w_full()
        .px_5()
        .gap_3()
        .child(
            h_flex()
                .w_full()
                .items_end()
                .justify_between()
                .child(
                    div()
                        .text_xs()
                        .font_semibold()
                        .text_color(p.text_muted)
                        .child("Método de pago:"),
                )
                .child(method_tabs),
        )
        .child(if view.payment_method == PaymentMethod::Efectivo {
            v_flex()
                .w_full()
                .p_4()
                .rounded_xl()
                .bg(p.primary_soft)
                .border_1()
                .border_color(p.primary_border)
                .gap_3()
                .child(denom_row)
                .child(
                    h_flex()
                        .w_full()
                        .gap_2()
                        .items_center()
                        .child(
                            div()
                                .w(px(220.0))
                                .child(Input::new(&view.cash_received_input).cleanable(true)),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(p.text_muted)
                                .child("Haz clic en billetes/monedas para sumar o escribe el monto recibido."),
                        ),
                )
                .into_any_element()
        } else {
            h_flex()
                .w_full()
                .p_4()
                .rounded_xl()
                .bg(p.primary_soft)
                .border_1()
                .border_color(p.primary_border)
                .items_center()
                .gap_3()
                .child(
                    AppIcon::new(IconName::CircleCheck)
                        .size(px(20.0))
                        .color(p.primary),
                )
                .child(
                    div()
                        .text_sm()
                        .font_medium()
                        .text_color(p.text)
                        .child(format!(
                            "Pago exacto de {} mediante {}.",
                            format_soles(total),
                            view.payment_method.as_str()
                        )),
                )
                .into_any_element()
        });

    let bottom_bar = v_flex()
        .w_full()
        .px_5()
        .pb_4()
        .gap_3()
        .child(
            h_flex()
                .w_full()
                .p_3()
                .rounded_xl()
                .bg(p.surface_inset)
                .border_1()
                .border_color(p.border)
                .items_center()
                .justify_between()
                .child(
                    h_flex()
                        .items_center()
                        .gap_2()
                        .child(
                            div()
                                .text_xs()
                                .font_semibold()
                                .text_color(p.text_muted)
                                .child("FALTA PAGAR:"),
                        )
                        .child(
                            div()
                                .text_sm()
                                .font_bold()
                                .text_color(if missing > 0.0 {
                                    rgb(DANGER_COLOR).into()
                                } else {
                                    p.text_muted
                                })
                                .child(format_soles(missing)),
                        ),
                )
                .child(
                    h_flex()
                        .items_center()
                        .gap_2()
                        .child(
                            div()
                                .text_xs()
                                .font_semibold()
                                .text_color(p.text_muted)
                                .child("VUELTO:"),
                        )
                        .child(
                            div()
                                .text_base()
                                .font_bold()
                                .text_color(rgb(SUCCESS_COLOR))
                                .child(format_soles(change)),
                        ),
                ),
        )
        .child(
            h_flex()
                .w_full()
                .items_center()
                .justify_between()
                .child(
                    h_flex()
                        .id("chk-back-btn")
                        .cursor_pointer()
                        .px_4()
                        .h(px(42.0))
                        .rounded_lg()
                        .bg(p.surface)
                        .border_1()
                        .border_color(p.border)
                        .hover(move |s| s.bg(p.surface_hover).border_color(p.border_hover))
                        .items_center()
                        .gap_1p5()
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.right_mode = PosRightMode::Catalog;
                            cx.notify();
                        }))
                        .child(
                            AppIcon::new(IconName::ArrowDownLeft)
                                .size(px(14.0))
                                .color(p.text_muted),
                        )
                        .child(
                            div()
                                .text_xs()
                                .font_semibold()
                                .text_color(p.text)
                                .child("Volver al catálogo"),
                        ),
                )
                .child(
                    h_flex()
                        .gap_2()
                        .child(
                            h_flex()
                                .id("chk-finish-print")
                                .cursor_pointer()
                                .px_4()
                                .h(px(42.0))
                                .rounded_lg()
                                .bg(p.primary_soft)
                                .border_1()
                                .border_color(p.primary_border)
                                .hover(move |s| s.border_color(p.primary))
                                .items_center()
                                .gap_1p5()
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.complete_sale(true, window, cx);
                                }))
                                .child(
                                    AppIcon::new(IconName::Printer)
                                        .size(px(15.0))
                                        .color(p.primary),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .font_semibold()
                                        .text_color(p.primary)
                                        .child("Cobrar + Ticket"),
                                ),
                        )
                        .child(
                            h_flex()
                                .id("chk-finish-pay")
                                .cursor_pointer()
                                .px_5()
                                .h(px(42.0))
                                .rounded_lg()
                                .bg(p.primary)
                                .hover(move |s| s.bg(p.primary_hover))
                                .active(move |s| s.bg(p.primary_active))
                                .items_center()
                                .gap_2()
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.complete_sale(false, window, cx);
                                }))
                                .child(
                                    div()
                                        .text_xs()
                                        .font_bold()
                                        .text_color(rgb(0xffffff))
                                        .child(format!(
                                            "FINALIZAR PAGO POR: {}",
                                            format_soles(total)
                                        )),
                                )
                                .child(
                                    AppIcon::new(IconName::Check)
                                        .size(px(15.0))
                                        .color(rgb(0xffffff)),
                                ),
                        ),
                ),
        );

    v_flex()
        .size_full()
        .child(receipt_tabs)
        .child(total_header)
        .child(payment_body)
        .child(bottom_bar)
}

fn receipt_tab(label: &'static str, active: bool, p: Palette) -> impl IntoElement {
    v_flex()
        .flex_1()
        .h_full()
        .items_center()
        .justify_between()
        .pt_3()
        .child(
            div()
                .text_xs()
                .font_semibold()
                .text_color(if active { p.primary } else { p.text_muted })
                .child(label),
        )
        .child(div().w_full().h(px(2.0)).bg(if active {
            p.primary
        } else {
            gpui_kit::transparent_black()
        }))
}

