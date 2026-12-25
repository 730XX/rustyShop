use super::{PosRightMode, PosView};
use crate::domain::money::format_soles;
use crate::infra::ticket::print_ticket_windows;
use crate::ui::motion::{DURATION_FAST, lerp};
use crate::ui::tokens::{DANGER_COLOR, Palette, tint_bg};
use crate::ui::AppIcon;
use gpui_kit::assets::IconName;
use gpui_kit::component::input::Input;
use gpui_kit::component::{StyledExt as _, h_flex, v_flex};
use gpui_kit::*;

/// Panel izquierdo "Venta Rápida": buscador/escáner, tabla de pedido limpia,
/// subtotal con micro-feedback y botones inferiores con esquinas redondeadas exactas.
pub fn render_order_panel(view: &PosView, cx: &mut Context<PosView>) -> impl IntoElement {
    let p = Palette::at_zone(cx, 0.72);
    let total = view.cart_total();
    let total_items: i32 = view.cart.iter().map(|i| i.quantity).sum();
    let in_checkout = view.right_mode == PosRightMode::Checkout;

    let header = v_flex()
        .w_full()
        .gap_2p5()
        .p_3p5()
        .border_b_1()
        .border_color(p.border)
        .child(
            v_flex()
                .gap_0p5()
                .child(
                    div()
                        .text_base()
                        .font_bold()
                        .text_color(p.primary)
                        .child("Venta Rápida"),
                )
                .child(
                    h_flex()
                        .items_center()
                        .gap_1p5()
                        .child(
                            AppIcon::new(IconName::Store)
                                .size(px(12.0))
                                .color(p.text_muted),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(p.text_muted)
                                .child("Caja Principal · Soles (S/)"),
                        ),
                ),
        )
        .child(
            h_flex()
                .w_full()
                .gap_1p5()
                .items_center()
                .child(
                    div().flex_1().child(
                        Input::new(&view.search_input)
                            .cleanable(true)
                            .prefix(
                                AppIcon::new(IconName::ScanBarcode)
                                    .size(px(14.0))
                                    .color(p.text_muted),
                            ),
                    ),
                )
                .child(
                    div()
                        .id("pos-quick-add-btn")
                        .cursor_pointer()
                        .size(px(34.0))
                        .rounded_lg()
                        .bg(p.primary)
                        .hover(move |s| s.bg(p.primary_hover))
                        .active(move |s| s.bg(p.primary_active))
                        .flex()
                        .items_center()
                        .justify_center()
                        .on_click(cx.listener(|this, _, window, cx| {
                            let q = this.search_input.read(cx).value().to_string();
                            this.handle_barcode_or_quick_add(&q, window, cx);
                        }))
                        .child(
                            AppIcon::new(IconName::Plus)
                                .size(px(16.0))
                                .color(rgb(0xffffff)),
                        ),
                ),
        );

    let body = if view.cart.is_empty() {
        v_flex()
            .flex_1()
            .min_h_0()
            .w_full()
            .items_center()
            .justify_center()
            .p_6()
            .gap_2()
            .child(
                div()
                    .size(px(56.0))
                    .rounded_full()
                    .bg(p.surface_inset)
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(
                        AppIcon::new(IconName::ShoppingCart)
                            .size(px(26.0))
                            .color(p.text_muted),
                    ),
            )
            .child(
                div()
                    .text_sm()
                    .font_semibold()
                    .text_color(p.text)
                    .child("Agrega un producto"),
            )
            .child(
                div()
                    .text_xs()
                    .text_center()
                    .text_color(p.text_muted)
                    .child("Selecciona una categoría y productos del panel de la derecha"),
            )
            .children(view.last_sale.as_ref().map(|(sale, items)| {
                let sale_c = sale.clone();
                let items_c = items.clone();
                h_flex()
                    .mt_3()
                    .px_3()
                    .py_1p5()
                    .rounded_lg()
                    .bg(p.primary_soft)
                    .border_1()
                    .border_color(p.primary_border)
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .text_xs()
                            .font_medium()
                            .text_color(p.primary)
                            .child(format!("Ticket #{:06}", sale.id)),
                    )
                    .child(
                        div()
                            .id("reprint-last-order")
                            .cursor_pointer()
                            .px_2()
                            .py_0p5()
                            .rounded_md()
                            .bg(p.primary)
                            .hover(move |s| s.bg(p.primary_hover))
                            .text_xs()
                            .font_semibold()
                            .text_color(rgb(0xffffff))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                match print_ticket_windows(&sale_c, &items_c) {
                                    Ok(path) => this.store.update(cx, |s, cx| {
                                        s.toast_ok(
                                            format!(
                                                "Ticket enviado a impresora ({})",
                                                path.display()
                                            ),
                                            cx,
                                        )
                                    }),
                                    Err(e) => this.store.update(cx, |s, cx| s.toast_err(e, cx)),
                                }
                            }))
                            .child("Imprimir"),
                    )
            }))
            .into_any_element()
    } else {
        let table_head = h_flex()
            .w_full()
            .px_3p5()
            .py_2()
            .border_b_1()
            .border_color(p.border)
            .text_xs()
            .font_semibold()
            .text_color(p.text_muted)
            .child(div().w(px(40.0)).child("Cant."))
            .child(div().flex_1().child("Producto"))
            .child(div().w(px(74.0)).text_right().child("Precio"));

        let mut rows = v_flex().w_full();
        for (idx, item) in view.cart.iter().enumerate() {
            let mode_lbl = item.mode.label(&item.product.pack_label);
            let is_pack = item.mode == crate::domain::sale::SaleUnitMode::Pack;
            let anim_key = (item.product.id as usize) * 10 + (item.mode as usize);

            let row = h_flex()
                .id(("order-row", anim_key))
                .w_full()
                .px_3()
                .py_2()
                .border_b_1()
                .border_color(p.border)
                .hover(move |s| s.bg(p.surface_hover))
                .items_center()
                .gap_2()
                .child(
                    v_flex()
                        .w(px(32.0))
                        .items_center()
                        .gap_0p5()
                        .child(
                            div()
                                .id(("ord-inc", idx))
                                .cursor_pointer()
                                .size(px(20.0))
                                .rounded_md()
                                .bg(p.primary_soft)
                                .hover(move |s| s.bg(p.primary_border))
                                .flex()
                                .items_center()
                                .justify_center()
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.update_cart_qty(idx, 1, cx);
                                }))
                                .child(
                                    AppIcon::new(IconName::Plus)
                                        .size(px(11.0))
                                        .color(p.primary),
                                ),
                        )
                        .child(
                            div()
                                .text_xs()
                                .font_bold()
                                .text_color(p.text)
                                .child(item.quantity.to_string()),
                        )
                        .child(
                            div()
                                .id(("ord-dec", idx))
                                .cursor_pointer()
                                .size(px(20.0))
                                .rounded_md()
                                .bg(p.primary_soft)
                                .hover(move |s| s.bg(p.primary_border))
                                .flex()
                                .items_center()
                                .justify_center()
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.update_cart_qty(idx, -1, cx);
                                }))
                                .child(
                                    AppIcon::new(IconName::Minus)
                                        .size(px(11.0))
                                        .color(p.primary),
                                ),
                        ),
                )
                .child(
                    v_flex()
                        .flex_1()
                        .min_w_0()
                        .gap_0p5()
                        .child(
                            div()
                                .text_xs()
                                .font_semibold()
                                .text_color(p.text)
                                .child(item.product.name.clone()),
                        )
                        .child(
                            h_flex().items_center().gap_1p5().child(
                                div()
                                    .px_1p5()
                                    .py_0p5()
                                    .rounded_sm()
                                    .bg(if is_pack {
                                        p.primary_soft
                                    } else {
                                        p.surface_inset
                                    })
                                    .text_xs()
                                    .text_color(if is_pack { p.primary } else { p.text_muted })
                                    .child(if is_pack {
                                        format!("{mode_lbl} (x{})", item.product.units_per_pack)
                                    } else {
                                        format!("{} c/u", format_soles(item.price_each()))
                                    }),
                            ),
                        ),
                )
                .child(
                    v_flex()
                        .items_end()
                        .gap_1()
                        .child(
                            div()
                                .text_xs()
                                .font_bold()
                                .text_color(p.primary)
                                .child(format_soles(item.subtotal())),
                        )
                        .child(
                            div()
                                .id(("ord-del", idx))
                                .cursor_pointer()
                                .p_0p5()
                                .rounded_sm()
                                .hover(|s| s.bg(tint_bg(rgb(DANGER_COLOR), 0.12)))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    if idx < this.cart.len() {
                                        this.cart.remove(idx);
                                        if this.cart.is_empty() {
                                            this.switch_right_mode(
                                                PosRightMode::Catalog,
                                                -18.0,
                                                cx,
                                            );
                                        } else {
                                            cx.notify();
                                        }
                                    }
                                }))
                                .child(
                                    AppIcon::new(IconName::Trash)
                                        .size(px(12.0))
                                        .color(p.text_muted),
                                ),
                        ),
                )
                .with_animation(
                    ("order-row-anim", anim_key),
                    Animation::new(DURATION_FAST).with_easing(ease_out_quint()),
                    |el, delta| el.opacity(delta).ml(px(lerp(-8.0, 0.0, delta))),
                );

            rows = rows.child(row);
        }

        v_flex()
            .flex_1()
            .min_h_0()
            .w_full()
            .child(table_head)
            .child(
                div()
                    .id("order-rows-scroll")
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .overflow_y_scroll()
                    .child(rows),
            )
            .into_any_element()
    };

    let footer = v_flex()
        .w_full()
        .border_t_1()
        .border_color(p.border)
        .child(
            h_flex()
                .w_full()
                .px_3p5()
                .py_2p5()
                .bg(p.primary_soft)
                .items_center()
                .justify_between()
                .child(
                    div()
                        .text_xs()
                        .font_semibold()
                        .text_color(p.primary)
                        .child(format!("( {total_items} prod. ) Subtotal:")),
                )
                .child(
                    div()
                        .text_base()
                        .font_bold()
                        .text_color(p.primary)
                        .child(format_soles(total)),
                )
                .with_animation(
                    ("cart-subtotal-pulse", view.cart_pulse_seq),
                    Animation::new(DURATION_FAST).with_easing(ease_out_quint()),
                    |el, delta| el.opacity(lerp(0.65, 1.0, delta)),
                ),
        )
        .child(
            h_flex()
                .w_full()
                .h(px(48.0))
                .child(
                    h_flex()
                        .id("order-cancel-btn")
                        .flex_1()
                        .h_full()
                        .cursor_pointer()
                        .rounded_bl_xl()
                        .bg(p.surface)
                        .border_r_1()
                        .border_color(p.border)
                        .hover(|s| s.bg(tint_bg(rgb(DANGER_COLOR), 0.08)))
                        .items_center()
                        .justify_center()
                        .gap_1p5()
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.cart.clear();
                            this.pending_payments.clear();
                            this.cash_received_input
                                .update(cx, |s, cx| s.set_value("", window, cx));
                            this.switch_right_mode(PosRightMode::Catalog, -18.0, cx);
                        }))
                        .child(
                            AppIcon::new(IconName::CircleX)
                                .size(px(15.0))
                                .color(p.text_muted),
                        )
                        .child(
                            div()
                                .text_xs()
                                .font_semibold()
                                .text_color(p.text)
                                .child("Cancelar"),
                        ),
                )
                .child(
                    h_flex()
                        .id("order-proceed-btn")
                        .flex_1()
                        .h_full()
                        .cursor_pointer()
                        .rounded_br_xl()
                        .bg(p.primary)
                        .hover(move |s| s.bg(p.primary_hover))
                        .active(move |s| s.bg(p.primary_active))
                        .items_center()
                        .justify_center()
                        .gap_1p5()
                        .on_click(cx.listener(|this, _, window, cx| {
                            if this.cart.is_empty() {
                                this.store.update(cx, |s, cx| {
                                    s.toast_err("Agrega al menos un producto para cobrar.", cx)
                                });
                                return;
                            }
                            if this.right_mode == PosRightMode::Catalog {
                                this.switch_right_mode(PosRightMode::Checkout, 18.0, cx);
                            } else {
                                this.complete_sale(false, window, cx);
                            }
                        }))
                        .child(
                            AppIcon::new(if in_checkout {
                                IconName::Check
                            } else {
                                IconName::ArrowUpRight
                            })
                            .size(px(15.0))
                            .color(rgb(0xffffff)),
                        )
                        .child(
                            div()
                                .text_xs()
                                .font_bold()
                                .text_color(rgb(0xffffff))
                                .child(if in_checkout { "Finalizar" } else { "Cobrar" }),
                        ),
                ),
        );

    v_flex()
        .w(px(360.0))
        .h_full()
        .rounded_xl()
        .overflow_hidden()
        .bg(p.surface)
        .border_1()
        .border_color(p.border)
        .shadow_sm()
        .child(header)
        .child(body)
        .child(footer)
}
