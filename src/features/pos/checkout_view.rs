use super::{PosRightMode, PosView};
use crate::domain::money::format_soles;
use crate::domain::sale::{PaymentMethod, ReceiptType};
use crate::ui::motion::{DURATION_FAST, lerp};
use crate::ui::tokens::{DANGER_COLOR, Palette, SUCCESS_COLOR, WARNING_COLOR, tint_bg};
use crate::ui::AppIcon;
use gpui_kit::assets::IconName;
use gpui_kit::component::input::Input;
use gpui_kit::component::{StyledExt as _, h_flex, v_flex};
use gpui_kit::*;
use std::time::Duration;

/// Pantalla derecha de Cobro segmentada:
/// - Denominaciones (Exacto, 0.50 .. 200.00) con animación escalonada (tipo escalera)
/// - Lista de "Métodos de pago seleccionados" temporales con opción de eliminar
/// - Barra de FALTA PAGAR / VUELTO y botones de finalizar
pub fn render_checkout_view(view: &PosView, cx: &mut Context<PosView>) -> impl IntoElement {
    let p = Palette::at_zone(cx, 0.30);
    let total = view.cart_total();
    let paid = view.total_paid_entered(cx);
    let missing = if paid > 0.0 && paid < total {
        total - paid
    } else if paid <= 0.0 {
        total
    } else {
        0.0
    };
    let change = if paid > total { paid - total } else { 0.0 };

    let receipt_tabs = h_flex()
        .w_full()
        .h(px(48.0))
        .border_b_1()
        .border_color(p.border)
        .child(receipt_tab(
            "chk-rec-boleta",
            "Boleta de Venta",
            view.receipt_type == ReceiptType::Boleta,
            ReceiptType::Boleta,
            p,
            cx,
        ))
        .child(receipt_tab(
            "chk-rec-nota",
            "Nota de Venta",
            view.receipt_type == ReceiptType::NotaVenta,
            ReceiptType::NotaVenta,
            p,
            cx,
        ));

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

    // Sin 0.10 ni 0.20, con animación de entrada escalonada (uno detrás de otro)
    let remaining_for_exact = (total - view.pending_payments.iter().map(|x| x.amount).sum::<f64>()).max(0.0);
    let denominations: &[(&str, f64, bool)] = &[
        ("Exacto", if remaining_for_exact > 0.0 { remaining_for_exact } else { total }, true),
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
    let mode_seq = view.right_mode_seq;
    for (i, &(lbl, val, is_exact)) in denominations.iter().enumerate() {
        let start_t = (i as f32) * 0.045;
        let span_t = 0.42_f32;
        let anim_id = mode_seq * 100 + i;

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
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.add_pending_payment(this.payment_method, val, cx);
                }))
                .child(lbl)
                .with_animation(
                    ("denom-stagger", anim_id),
                    Animation::new(Duration::from_millis(560)),
                    move |el, delta| {
                        let local = ((delta - start_t) / span_t).clamp(0.0, 1.0);
                        let eased = 1.0 - (1.0 - local).powi(4);
                        el.opacity(eased).mt(px(lerp(12.0, 0.0, eased)))
                    },
                ),
        );

        // Justo al costado de "Exacto": botón con ícono de teclado/pinpad clásico
        if is_exact {
            denom_row = denom_row.child(
                h_flex()
                    .id("denom-pinpad-btn")
                    .cursor_pointer()
                    .px_2p5()
                    .py_2()
                    .rounded_lg()
                    .bg(p.primary_soft)
                    .border_1()
                    .border_color(p.primary_border)
                    .hover(move |s| s.border_color(p.primary).bg(p.surface_hover))
                    .items_center()
                    .justify_center()
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.open_payment_pinpad(cx);
                    }))
                    .child(AppIcon::new(IconName::Keyboard).size(px(15.0)).color(p.primary))
                    .with_animation(
                        ("denom-pinpad-stagger", mode_seq * 100 + 99),
                        Animation::new(Duration::from_millis(560)),
                        move |el, delta| {
                            let local = ((delta - 0.025) / span_t).clamp(0.0, 1.0);
                            let eased = 1.0 - (1.0 - local).powi(4);
                            el.opacity(eased).mt(px(lerp(12.0, 0.0, eased)))
                        },
                    ),
            );
        }
    }

    // Lista de "Métodos de pago seleccionados" temporales
    let mut payments_list = v_flex().w_full();
    for entry in &view.pending_payments {
        let entry_id = entry.id;
        let icon = match entry.method {
            PaymentMethod::Efectivo => IconName::Coins,
            PaymentMethod::YapePlin => IconName::Smartphone,
            PaymentMethod::Tarjeta => IconName::CreditCard,
        };
        payments_list = payments_list.child(
            h_flex()
                .id(("pending-pay-row", entry_id))
                .w_full()
                .px_3()
                .py_2p5()
                .border_b_1()
                .border_color(p.border)
                .hover(move |s| s.bg(p.surface_hover))
                .items_center()
                .justify_between()
                .child(
                    h_flex()
                        .items_center()
                        .gap_3()
                        .child(AppIcon::new(icon).size(px(18.0)).color(p.text))
                        .child(
                            v_flex()
                                .child(
                                    div()
                                        .text_xs()
                                        .font_bold()
                                        .text_color(p.text)
                                        .child(format_soles(entry.amount)),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(p.text_muted)
                                        .child(entry.method.as_str()),
                                ),
                        ),
                )
                .child(
                    div()
                        .id(("del-pay-entry", entry_id))
                        .cursor_pointer()
                        .p_1p5()
                        .rounded_md()
                        .hover(|s| s.bg(tint_bg(rgb(DANGER_COLOR), 0.12)))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.remove_pending_payment(entry_id, cx);
                        }))
                        .child(
                            AppIcon::new(IconName::Trash)
                                .size(px(15.0))
                                .color(rgb(DANGER_COLOR)),
                        ),
                )
                .with_animation(
                    ("pending-pay-anim", entry_id),
                    Animation::new(DURATION_FAST).with_easing(ease_out_quint()),
                    |el, delta| el.opacity(delta).mt(px(lerp(8.0, 0.0, delta))),
                ),
        );
    }

    let selected_payments_section = v_flex()
        .flex_1()
        .min_h_0()
        .w_full()
        .gap_1p5()
        .child(
            div()
                .text_xs()
                .font_semibold()
                .text_color(p.text_muted)
                .child("Métodos de pago seleccionados"),
        )
        .child(if view.pending_payments.is_empty() {
            h_flex()
                .w_full()
                .p_4()
                .rounded_xl()
                .border_1()
                .border_color(p.border)
                .bg(p.surface_inset)
                .items_center()
                .justify_center()
                .child(
                    div()
                        .text_xs()
                        .text_color(p.text_muted)
                        .child("Haz clic en un billete/moneda o agrega un monto para registrar el pago."),
                )
                .into_any_element()
        } else {
            div()
                .id("pending-payments-scroll")
                .flex_1()
                .min_h_0()
                .w_full()
                .overflow_y_scroll()
                .rounded_xl()
                .border_1()
                .border_color(p.border)
                .bg(p.surface)
                .child(payments_list)
                .into_any_element()
        });

    let payment_body = v_flex()
        .flex_1()
        .min_h_0()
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
        .child(
            v_flex()
                .w_full()
                .p_3p5()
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
                                .w(px(210.0))
                                .child(Input::new(&view.cash_received_input).cleanable(true)),
                        )
                        .child(
                            h_flex()
                                .id("add-manual-payment")
                                .cursor_pointer()
                                .px_3()
                                .h(px(32.0))
                                .rounded_lg()
                                .bg(p.primary)
                                .hover(move |s| s.bg(p.primary_hover))
                                .items_center()
                                .gap_1()
                                .on_click(cx.listener(|this, _, window, cx| {
                                    let amt = this.parsed_cash_received(cx);
                                    if amt > 0.0 {
                                        this.add_pending_payment(this.payment_method, amt, cx);
                                        this.cash_received_input
                                            .update(cx, |s, cx| s.set_value("", window, cx));
                                    }
                                }))
                                .child(
                                    AppIcon::new(IconName::Plus)
                                        .size(px(13.0))
                                        .color(rgb(0xffffff)),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .font_semibold()
                                        .text_color(rgb(0xffffff))
                                        .child("Agregar monto"),
                                ),
                        ),
                ),
        )
        .child(selected_payments_section);

    let bottom_bar = v_flex()
        .w_full()
        .px_5()
        .pb_4()
        .pt_2()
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
                        )
                        .children((missing > 0.005).then(|| {
                            if let Some(cust) = view.selected_customer.as_ref() {
                                div()
                                    .px_2()
                                    .py_0p5()
                                    .rounded_full()
                                    .bg(tint_bg(rgb(WARNING_COLOR), 0.14))
                                    .text_xs()
                                    .font_semibold()
                                    .text_color(rgb(WARNING_COLOR))
                                    .child(format!("Se fiará a {}", cust.full_name()))
                                    .into_any_element()
                            } else {
                                div()
                                    .text_xs()
                                    .text_color(p.text_muted)
                                    .child("(Sin cliente: no se puede fiar)")
                                    .into_any_element()
                            }
                        })),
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
                            this.switch_right_mode(PosRightMode::Catalog, -18.0, cx);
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
        .min_h_0()
        .overflow_hidden()
        .child(receipt_tabs)
        .child(total_header)
        .child(payment_body)
        .child(bottom_bar)
}

fn receipt_tab(
    id: &'static str,
    label: &'static str,
    active: bool,
    kind: ReceiptType,
    p: Palette,
    cx: &mut Context<PosView>,
) -> impl IntoElement {
    v_flex()
        .id(id)
        .cursor_pointer()
        .flex_1()
        .h_full()
        .items_center()
        .justify_between()
        .pt_3()
        .hover(move |s| if active { s } else { s.bg(p.surface_hover) })
        .on_click(cx.listener(move |this, _, _, cx| {
            this.receipt_type = kind;
            cx.notify();
        }))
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
