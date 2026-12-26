use super::{PosRightMode, PosView};
use crate::domain::money::format_soles;
use crate::domain::sale::PaymentMethod;
use crate::infra::config::UiConfig;
use crate::infra::ticket::{print_ticket_windows, save_ticket_file};
use crate::ui::motion::{DURATION_SMOOTH, lerp};
use crate::ui::tokens::{
    DANGER_COLOR, FONT_HEADING, Palette, SUCCESS_COLOR, WARNING_COLOR, tint_bg,
};
use crate::ui::AppIcon;
use gpui_kit::assets::IconName;
use gpui_kit::component::{StyledExt as _, h_flex, v_flex};
use gpui_kit::*;

/// Pantalla completa dedicada de "Venta Exitosa" en diseño comercial de 2 columnas:
/// - Izquierda: Lottie check + Resumen de pago + pills TOTAL (azul) y VUELTO (verde).
/// - Derecha: Detalle del pedido, N° de recibo, Fecha/Hora, lista scrollable y acciones.
pub fn render_sale_success_view(view: &PosView, cx: &mut Context<PosView>) -> impl IntoElement {
    let p = Palette::at_zone(cx, 0.45);
    let ok_green = rgb(SUCCESS_COLOR);
    let danger_red = rgb(DANGER_COLOR);
    let show_lottie = UiConfig::get(cx).anim_lottie_sale;
    let show_profit = view.store.read(cx).rules.show_profit;

    let Some((sale, items)) = view.last_sale.as_ref() else {
        return div().size_full().into_any_element();
    };

    let sale_print = sale.clone();
    let items_print = items.clone();
    let sale_save = sale.clone();
    let items_save = items.clone();

    let (fecha_str, hora_str) = sale
        .created_at
        .split_once(' ')
        .unwrap_or((sale.created_at.as_str(), "--:--:--"));

    let method_label = match sale.payment_method {
        PaymentMethod::Efectivo => "Efectivo (S/):",
        PaymentMethod::YapePlin => "Yape / Plin (S/):",
        PaymentMethod::Tarjeta => "Tarjeta (S/):",
    };
    let total_units: i32 = items.iter().map(|i| i.quantity).sum();

    // ─── COLUMNA IZQUIERDA: Resumen + Pills TOTAL / VUELTO ───────────────────
    let left_card = v_flex()
        .w(px(330.0))
        .h_full()
        .min_h_0()
        .rounded_2xl()
        .overflow_hidden()
        .bg(p.surface)
        .border_1()
        .border_color(p.border)
        .shadow_md()
        .justify_between()
        .child(
            v_flex()
                .w_full()
                .px_5()
                .pt_3()
                .pb_4()
                .gap_3()
                // Cabecera con animación Lottie (o ícono estático si se desactivó) + título azul
                .child(
                    v_flex()
                        .w_full()
                        .items_center()
                        .gap_2()
                        .child(if show_lottie {
                            div()
                                .my(px(-22.0))
                                .child(view.success_lottie.clone())
                                .into_any_element()
                        } else {
                            div()
                                .mt_2()
                                .size(px(64.0))
                                .rounded_full()
                                .bg(tint_bg(ok_green, 0.14))
                                .border_2()
                                .border_color(tint_bg(ok_green, 0.35))
                                .flex()
                                .items_center()
                                .justify_center()
                                .child(
                                    AppIcon::new(IconName::CircleCheck)
                                        .size(px(34.0))
                                        .color(ok_green),
                                )
                                .into_any_element()
                        })
                        .child(
                            div()
                                .font_family(FONT_HEADING)
                                .text_xl()
                                .font_bold()
                                .text_color(p.primary)
                                .child("¡Venta exitosa!"),
                        ),
                )
                // Método(s) de pago (soporta pagos mixtos)
                .child({
                    let mut pay_box = v_flex()
                        .w_full()
                        .pt_2()
                        .gap_1p5()
                        .child(
                            div()
                                .text_sm()
                                .font_bold()
                                .text_color(p.text)
                                .child("Resumen"),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(p.text_muted)
                                .child(if sale.payments.len() > 1 {
                                    "Métodos de pago (Mixto):"
                                } else {
                                    "Método de pago:"
                                }),
                        );
                    if sale.payments.len() > 1 {
                        for sp in &sale.payments {
                            pay_box = pay_box.child(
                                h_flex()
                                    .w_full()
                                    .pl_2()
                                    .justify_between()
                                    .items_center()
                                    .text_xs()
                                    .child(
                                        div()
                                            .font_semibold()
                                            .text_color(p.primary)
                                            .child(format!("{} (S/):", sp.method.as_str())),
                                    )
                                    .child(
                                        div()
                                            .font_semibold()
                                            .text_color(p.text)
                                            .child(format_soles(sp.amount)),
                                    ),
                            );
                        }
                    } else {
                        pay_box = pay_box.child(
                            h_flex()
                                .w_full()
                                .pl_2()
                                .justify_between()
                                .items_center()
                                .text_xs()
                                .child(
                                    div()
                                        .font_semibold()
                                        .text_color(p.primary)
                                        .child(method_label),
                                )
                                .child(
                                    div()
                                        .font_semibold()
                                        .text_color(p.text)
                                        .child(format_soles(sale.cash_received)),
                                ),
                        );
                    }
                    pay_box
                }),
        )
        // Parte inferior: desglose + pills TOTAL y VUELTO + barra inferior
        .child(
            v_flex()
                .w_full()
                .child(
                    v_flex()
                        .w_full()
                        .px_5()
                        .py_4()
                        .border_t_1()
                        .border_color(p.border)
                        .gap_2()
                        .child(summary_row("Subtotal", format_soles(sale.total), p.text_muted, p.text))
                        .child(summary_row("Descuento", "S/ 0.00".into(), p.text_muted, danger_red.into()))
                        .children(show_profit.then(|| {
                            summary_row(
                                "Ganancia est.",
                                format!("+{}", format_soles(sale.profit())),
                                p.text_muted,
                                ok_green.into(),
                            )
                        }))
                        // Pill TOTAL (Royal Blue)
                        .child(
                            h_flex()
                                .w_full()
                                .mt_2()
                                .px_4()
                                .py_2p5()
                                .rounded_full()
                                .bg(p.primary)
                                .items_center()
                                .justify_between()
                                .font_family(FONT_HEADING)
                                .text_sm()
                                .font_bold()
                                .text_color(rgb(0xffffff))
                                .child("TOTAL")
                                .child(format_soles(sale.total)),
                        )
                        // Pill VUELTO (Verde)
                        .child(
                            h_flex()
                                .w_full()
                                .px_4()
                                .py_2p5()
                                .rounded_full()
                                .bg(ok_green)
                                .items_center()
                                .justify_between()
                                .font_family(FONT_HEADING)
                                .text_sm()
                                .font_bold()
                                .text_color(rgb(0xffffff))
                                .child("VUELTO")
                                .child(format_soles(sale.change_amount)),
                        )
                        // Pill FIADO (Ámbar, solo si quedó saldo fiado)
                        .children((sale.credit_amount > 0.005).then(|| {
                            h_flex()
                                .w_full()
                                .px_4()
                                .py_2p5()
                                .rounded_full()
                                .bg(rgb(WARNING_COLOR))
                                .items_center()
                                .justify_between()
                                .font_family(FONT_HEADING)
                                .text_sm()
                                .font_bold()
                                .text_color(rgb(0xffffff))
                                .child("FIADO")
                                .child(format_soles(sale.credit_amount))
                        })),
                )
                // Barra inferior de acciones rápidas de comprobante
                .child(
                    h_flex()
                        .w_full()
                        .border_t_1()
                        .border_color(p.border)
                        .child(
                            v_flex()
                                .id("success-save-txt")
                                .flex_1()
                                .py_3()
                                .bg(tint_bg(ok_green, 0.08))
                                .hover(|s| s.bg(tint_bg(ok_green, 0.16)))
                                .cursor_pointer()
                                .items_center()
                                .gap_1()
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    match save_ticket_file(&sale_save, &items_save) {
                                        Ok(path) => {
                                            this.store.update(cx, |s, cx| {
                                                s.toast_ok(
                                                    format!("Ticket guardado en {}", path.display()),
                                                    cx,
                                                )
                                            });
                                        }
                                        Err(e) => {
                                            this.store.update(cx, |s, cx| {
                                                s.toast_err(format!("No se pudo guardar: {e}"), cx)
                                            });
                                        }
                                    }
                                }))
                                .child(AppIcon::new(IconName::File).size(px(16.0)).color(ok_green))
                                .child(
                                    div()
                                        .text_xs()
                                        .font_semibold()
                                        .text_color(ok_green)
                                        .child("Guardar TXT"),
                                ),
                        )
                        .child(
                            v_flex()
                                .id("success-quick-print")
                                .flex_1()
                                .py_3()
                                .border_l_1()
                                .border_color(p.border)
                                .bg(p.primary_soft)
                                .hover(move |s| s.bg(tint_bg(rgb(0x2B7FFF), 0.18)))
                                .cursor_pointer()
                                .items_center()
                                .gap_1()
                                .on_click(cx.listener({
                                    let sp = sale_print.clone();
                                    let ip = items_print.clone();
                                    move |this, _, _, cx| match print_ticket_windows(&sp, &ip) {
                                        Ok(_) => this.store.update(cx, |s, cx| {
                                            s.toast_ok("Comprobante enviado a la impresora.", cx)
                                        }),
                                        Err(e) => this.store.update(cx, |s, cx| {
                                            s.toast_err(format!("Error al imprimir: {e}"), cx)
                                        }),
                                    }
                                }))
                                .child(AppIcon::new(IconName::Printer).size(px(16.0)).color(p.primary))
                                .child(
                                    div()
                                        .text_xs()
                                        .font_semibold()
                                        .text_color(p.primary)
                                        .child("Imprimir"),
                                ),
                        ),
                ),
        );

    // ─── COLUMNA DERECHA: Detalle del pedido ─────────────────────────────────
    let mut items_list = v_flex().w_full();
    for (idx, it) in items.iter().enumerate() {
        items_list = items_list.child(
            h_flex()
                .id(("success-item", idx))
                .w_full()
                .px_4()
                .py_2p5()
                .border_b_1()
                .border_color(p.border)
                .items_center()
                .justify_between()
                .text_sm()
                .child(
                    h_flex()
                        .items_center()
                        .gap_3()
                        .child(
                            div()
                                .min_w(px(26.0))
                                .font_bold()
                                .text_color(p.text)
                                .child(format!("{}", it.quantity)),
                        )
                        .child(
                            v_flex()
                                .child(
                                    div()
                                        .font_medium()
                                        .text_color(p.text)
                                        .child(it.product_name.clone()),
                                )
                                .child(
                                    div()
                                        .text_xs()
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
                        .font_semibold()
                        .text_color(p.text)
                        .child(format_soles(it.subtotal)),
                ),
        );
    }

    let meta_item = |icon: IconName, label: &'static str, value: String| {
        h_flex()
            .flex_1()
            .items_center()
            .gap_2()
            .text_xs()
            .child(AppIcon::new(icon).size(px(14.0)).color(p.text_muted))
            .child(
                div()
                    .font_bold()
                    .text_color(p.text)
                    .child(label),
            )
            .child(div().text_color(p.text_muted).child(value))
    };

    let right_panel = v_flex()
        .flex_1()
        .min_w_0()
        .h_full()
        .min_h_0()
        .rounded_2xl()
        .bg(p.surface)
        .border_1()
        .border_color(p.border)
        .shadow_sm()
        .p_6()
        .gap_4()
        // Cabecera: Detalle del pedido + Badge marca
        .child(
            h_flex()
                .w_full()
                .pb_3()
                .border_b_1()
                .border_color(p.border)
                .items_center()
                .justify_between()
                .child(
                    div()
                        .font_family(FONT_HEADING)
                        .text_xl()
                        .font_bold()
                        .text_color(p.text)
                        .child("Detalle del pedido"),
                )
                .child(
                    h_flex()
                        .px_3()
                        .py_1p5()
                        .rounded_xl()
                        .bg(p.primary)
                        .items_center()
                        .gap_1p5()
                        .child(AppIcon::new(IconName::Store).size(px(15.0)).color(rgb(0xffffff)))
                        .child(
                            div()
                                .text_xs()
                                .font_bold()
                                .text_color(rgb(0xffffff))
                                .child("RUSTSHOP.POS"),
                        ),
                ),
        )
        // Metadatos cliente / comprobante
        .child(
            v_flex()
                .w_full()
                .gap_2()
                .child(
                    h_flex()
                        .w_full()
                        .gap_4()
                        .child(meta_item(
                            IconName::User,
                            "Cliente:",
                            if !sale.customer_dni.trim().is_empty() {
                                format!("{} (DNI {})", sale.customer_name, sale.customer_dni)
                            } else {
                                sale.customer_name.clone()
                            },
                        ))
                        .child(meta_item(
                            IconName::Receipt,
                            "Comprobante:",
                            sale.receipt_type.as_str().into(),
                        )),
                )
                .child(
                    h_flex()
                        .w_full()
                        .gap_4()
                        .child(meta_item(
                            IconName::Wallet,
                            "Caja:",
                            "Caja Principal (S/)".into(),
                        ))
                        .child(meta_item(
                            IconName::Package,
                            "Unidades:",
                            format!("{total_units} ítem(s)"),
                        )),
                ),
        )
        // Banner tintado azul: N° DE RECIBO + Fecha/Hora
        .child(
            h_flex()
                .w_full()
                .px_4()
                .py_3()
                .rounded_xl()
                .bg(p.primary_soft)
                .border_1()
                .border_color(p.primary_border)
                .items_center()
                .justify_between()
                .child(
                    v_flex()
                        .gap_0p5()
                        .child(
                            div()
                                .text_xs()
                                .font_bold()
                                .text_color(p.text)
                                .child("N° DE RECIBO:"),
                        )
                        .child(
                            div()
                                .text_sm()
                                .font_bold()
                                .text_color(p.primary)
                                .child(format!("0001-{:08}", sale.id)),
                        ),
                )
                .child(
                    v_flex()
                        .items_end()
                        .gap_0p5()
                        .text_xs()
                        .child(
                            div()
                                .text_color(p.text)
                                .child(format!("Fecha: {fecha_str}")),
                        )
                        .child(
                            div()
                                .text_color(p.text_muted)
                                .child(format!("Hora: {hora_str}")),
                        ),
                ),
        )
        // Lista de productos scrollable
        .child(
            v_flex()
                .flex_1()
                .min_h_0()
                .w_full()
                .gap_2()
                .child(
                    div()
                        .text_sm()
                        .font_bold()
                        .text_color(p.text)
                        .child("Lista de productos"),
                )
                .child(
                    div()
                        .id("success-items-scroll")
                        .flex_1()
                        .min_h_0()
                        .w_full()
                        .rounded_xl()
                        .border_1()
                        .border_color(p.border)
                        .bg(p.surface_inset)
                        .overflow_y_scroll()
                        .child(items_list),
                ),
        )
        // Footer de acciones principales centrado (Reimprimir + Nueva venta)
        .child(
            h_flex()
                .w_full()
                .pt_2()
                .items_center()
                .justify_center()
                .gap_3()
                .child(
                    h_flex()
                        .id("success-btn-reprint")
                        .cursor_pointer()
                        .h(px(42.0))
                        .px_5()
                        .rounded_xl()
                        .bg(p.surface)
                        .border_1()
                        .border_color(p.primary)
                        .hover(move |s| s.bg(p.primary_soft))
                        .items_center()
                        .justify_center()
                        .gap_2()
                        .text_sm()
                        .font_semibold()
                        .text_color(p.primary)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            match print_ticket_windows(&sale_print, &items_print) {
                                Ok(_) => this.store.update(cx, |s, cx| {
                                    s.toast_ok("Ticket enviado a la impresora.", cx)
                                }),
                                Err(e) => this.store.update(cx, |s, cx| {
                                    s.toast_err(format!("Error al imprimir: {e}"), cx)
                                }),
                            }
                        }))
                        .child(AppIcon::new(IconName::Printer).size(px(15.0)).color(p.primary))
                        .child("Reimprimir comprobante"),
                )
                .child(
                    h_flex()
                        .id("success-btn-new-sale")
                        .cursor_pointer()
                        .h(px(42.0))
                        .px_6()
                        .rounded_xl()
                        .bg(p.primary)
                        .hover(move |s| s.bg(p.primary_hover))
                        .items_center()
                        .justify_center()
                        .gap_2()
                        .text_sm()
                        .font_bold()
                        .text_color(rgb(0xffffff))
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.switch_right_mode(PosRightMode::Catalog, -18.0, cx);
                            this.customer_search_input
                                .update(cx, |s, cx| s.set_value("", window, cx));
                            this.cash_received_input
                                .update(cx, |s, cx| s.set_value("", window, cx));
                            this.reload_products(cx);
                            cx.notify();
                        }))
                        .child("¡Realizar una nueva venta!"),
                ),
        );

    h_flex()
        .size_full()
        .min_h_0()
        .p_4()
        .gap_4()
        .bg(p.canvas)
        .child(left_card)
        .child(right_panel)
        .with_animation(
            ("sale-success-enter", sale.id as usize),
            Animation::new(DURATION_SMOOTH).with_easing(ease_out_quint()),
            |el, delta| el.opacity(delta).mt(px(lerp(12.0, 0.0, delta))),
        )
        .into_any_element()
}

fn summary_row(
    label: &'static str,
    value: String,
    label_color: Hsla,
    value_color: Hsla,
) -> impl IntoElement {
    h_flex()
        .w_full()
        .justify_between()
        .items_center()
        .text_xs()
        .child(div().text_color(label_color).child(label))
        .child(div().font_semibold().text_color(value_color).child(value))
}
