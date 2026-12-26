use super::{PosRightMode, PosView};
use crate::domain::money::format_soles;
use crate::infra::ticket::print_ticket_windows;
use crate::ui::motion::{DURATION_FAST, lerp};
use crate::ui::tokens::{DANGER_COLOR, Palette, SUCCESS_COLOR, ThemeMotion, tint_bg};
use crate::ui::{AppIcon, TourHighlight, TourTarget};
use gpui_kit::assets::IconName;
use gpui_kit::component::input::Input;
use gpui_kit::component::{StyledExt as _, h_flex, v_flex};
use gpui_kit::*;
use std::time::Duration;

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
        .children(if let Some(cust) = view.selected_customer.as_ref() {
            let cust_edit = cust.clone();
            let mut sub_parts = Vec::new();
            if !cust.dni.trim().is_empty() {
                sub_parts.push(format!("DNI: {}", cust.dni));
            }
            if !cust.phone.trim().is_empty() {
                sub_parts.push(cust.phone.clone());
            }
            let sub = sub_parts.join(" · ");

            Some(
                h_flex()
                    .w_full()
                    .min_h(px(36.0))
                    .px_2p5()
                    .py_1p5()
                    .rounded_lg()
                    .bg(p.primary_soft)
                    .border_1()
                    .border_color(p.primary_border)
                    .items_center()
                    .justify_between()
                    .gap_1p5()
                    .child(
                        h_flex()
                            .flex_1()
                            .min_w_0()
                            .items_center()
                            .gap_2()
                            .child(
                                AppIcon::new(IconName::User)
                                    .size(px(14.0))
                                    .color(p.primary),
                            )
                            .child(
                                v_flex()
                                    .flex_1()
                                    .min_w_0()
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_bold()
                                            .text_color(p.primary)
                                            .child(cust.full_name()),
                                    )
                                    .children((!sub.is_empty()).then(|| {
                                        div()
                                            .text_xs()
                                            .text_color(p.text_muted)
                                            .child(sub)
                                    })),
                            ),
                    )
                    .children((!in_checkout).then(|| {
                        h_flex()
                            .items_center()
                            .gap_1()
                            .child(
                                div()
                                    .id("pos-edit-selected-customer")
                                    .cursor_pointer()
                                    .size(px(26.0))
                                    .rounded_md()
                                    .bg(p.surface)
                                    .border_1()
                                    .border_color(p.primary_border)
                                    .hover(move |s| s.border_color(p.primary).bg(p.surface_hover))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        this.open_edit_customer_modal(cust_edit.clone(), window, cx);
                                    }))
                                    .child(
                                        AppIcon::new(IconName::SquarePen)
                                            .size(px(13.0))
                                            .color(p.primary),
                                    ),
                            )
                            .child(
                                div()
                                    .id("pos-clear-customer")
                                    .cursor_pointer()
                                    .size(px(26.0))
                                    .rounded_md()
                                    .bg(p.surface)
                                    .border_1()
                                    .border_color(p.border)
                                    .hover(|s| {
                                        s.bg(tint_bg(rgb(DANGER_COLOR), 0.12))
                                            .border_color(rgb(DANGER_COLOR))
                                    })
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.clear_customer(cx);
                                    }))
                                    .child(
                                        AppIcon::new(IconName::Close)
                                            .size(px(13.0))
                                            .color(rgb(DANGER_COLOR)),
                                    ),
                            )
                    }))
                    .into_any_element(),
            )
        } else if !in_checkout {
            Some(
                h_flex()
                    .w_full()
                    .gap_1p5()
                    .items_center()
                    .child(
                        div().flex_1().child(
                            Input::new(&view.customer_search_input)
                                .cleanable(true)
                                .prefix(
                                    AppIcon::new(IconName::Search)
                                        .size(px(14.0))
                                        .color(p.primary),
                                ),
                        ),
                    )
                    .child(
                        div()
                            .id("pos-new-customer-btn")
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
                                this.open_new_customer_modal(window, cx);
                            }))
                            .child(
                                AppIcon::new(IconName::Plus)
                                    .size(px(16.0))
                                    .color(rgb(0xffffff)),
                            ),
                    )
                    .into_any_element(),
            )
        } else {
            None
        });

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
            let mode_lbl = item.mode.label();
            let is_pack = item.mode.is_presentation();
            let units_per_item = item.mode.units_per_item();
            let anim_key = (item.product.id as usize) * 100 + idx;

            // Diferenciación visual:
            // - En catálogo (pedido temporal editable): fondo sutil tintado (`p.primary_soft`) + controles +/- y basura.
            // - En cobro (pedido bloqueado): fondo base limpio (`p.surface`), sin +/- ni basura.
            let qty_col = if in_checkout {
                h_flex()
                    .w(px(32.0))
                    .items_center()
                    .justify_center()
                    .child(
                        div()
                            .px_1p5()
                            .py_0p5()
                            .rounded_md()
                            .bg(p.surface_inset)
                            .text_xs()
                            .font_bold()
                            .text_color(p.text)
                            .child(format!("{}x", item.quantity)),
                    )
                    .into_any_element()
            } else {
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
                            .bg(p.surface)
                            .border_1()
                            .border_color(p.primary_border)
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
                            .bg(p.surface)
                            .border_1()
                            .border_color(p.primary_border)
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
                    )
                    .into_any_element()
            };

            let row = h_flex()
                .id(("order-row", anim_key))
                .w_full()
                .px_3()
                .py_2()
                .bg(if in_checkout { p.surface } else { p.primary_soft })
                .border_b_1()
                .border_color(if in_checkout { p.border } else { p.primary_border })
                .hover(move |s| {
                    if in_checkout {
                        s
                    } else {
                        s.bg(p.surface_hover)
                    }
                })
                .items_center()
                .gap_2()
                .child(qty_col)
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
                                        format!("{mode_lbl} (x{units_per_item})")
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
                        .children((!in_checkout).then(|| {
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
                                )
                        })),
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
                .child({
                    let tour_glow = !in_checkout && TourHighlight::is(cx, TourTarget::CobrarButton);
                    h_flex()
                        .id("order-proceed-btn")
                        .relative()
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
                        )
                        .children(tour_glow.then(|| {
                            div()
                                .absolute()
                                .inset_0()
                                .rounded_br_xl()
                                .border_2()
                                .border_color(rgb(0xffffff))
                                .bg(hsla(0.0, 0.0, 1.0, 0.28))
                                .with_animation(
                                    "tour-glow-cobrar",
                                    Animation::new(Duration::from_millis(950)).repeat(),
                                    |el, d| {
                                        let wave = (d * std::f32::consts::PI).sin();
                                        el.opacity(0.15 + 0.85 * wave)
                                    },
                                )
                        }))
                }),
        );

    // Pop-up desplegable anclado directamente debajo del buscador de clientes
    // Solo se abre cuando el usuario ha escrito un texto de búsqueda
    let search_query = view.customer_search_input.read(cx).value().trim().to_string();
    let show_dropdown = view.customer_dropdown_open
        && !in_checkout
        && view.selected_customer.is_none()
        && !search_query.is_empty();
    let sc = ThemeMotion::current_scale(cx);

    let customer_dropdown = show_dropdown.then(|| {
        let q_for_new = search_query.clone();
        let ok_green = rgb(SUCCESS_COLOR);

        let mut list = v_flex().w_full();
        if view.customer_results.is_empty() {
            list = list.child(
                v_flex()
                    .w_full()
                    .px_3()
                    .py_4()
                    .gap_1()
                    .items_center()
                    .child(
                        div()
                            .text_xs()
                            .font_semibold()
                            .text_color(p.text)
                            .child("No se encontraron coincidencias"),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(p.text_muted)
                            .child(format!("Ningún cliente coincide con \"{search_query}\".")),
                    ),
            );
        } else {
            for cust in &view.customer_results {
                let c_select = cust.clone();
                let c_btn_select = cust.clone();
                let c_edit = cust.clone();
                let mut meta = Vec::new();
                if !cust.dni.trim().is_empty() {
                    meta.push(format!("DNI: {}", cust.dni));
                }
                if !cust.phone.trim().is_empty() {
                    meta.push(cust.phone.clone());
                }
                let meta_str = meta.join(" · ");

                list = list.child(
                    h_flex()
                        .id(("cust-dd-row", cust.id as usize))
                        .cursor_pointer()
                        .w_full()
                        .px_3()
                        .py_2()
                        .border_b_1()
                        .border_color(p.border)
                        .hover(move |s| s.bg(p.surface_hover))
                        .items_center()
                        .justify_between()
                        .gap_2()
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.select_customer(c_select.clone(), window, cx);
                        }))
                        .child(
                            h_flex()
                                .flex_1()
                                .min_w_0()
                                .items_center()
                                .gap_2()
                                .child(
                                    AppIcon::new(IconName::User)
                                        .size(px(14.0))
                                        .color(p.text_muted),
                                )
                                .child(
                                    v_flex()
                                        .flex_1()
                                        .min_w_0()
                                        .child(
                                            div()
                                                .text_xs()
                                                .font_medium()
                                                .text_color(p.text)
                                                .child(cust.full_name()),
                                        )
                                        .children((!meta_str.is_empty()).then(|| {
                                            div()
                                                .text_xs()
                                                .text_color(p.text_muted)
                                                .child(meta_str)
                                        })),
                                ),
                        )
                        .child(
                            h_flex()
                                .items_center()
                                .gap_1p5()
                                // Botón Editar (lápiz azul)
                                .child(
                                    div()
                                        .id(("cust-dd-edit", cust.id as usize))
                                        .cursor_pointer()
                                        .size(px(28.0))
                                        .rounded_md()
                                        .bg(p.surface)
                                        .border_1()
                                        .border_color(p.primary)
                                        .hover(move |s| s.bg(p.primary_soft))
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .on_mouse_down(MouseButton::Left, |_, _, cx| {
                                            cx.stop_propagation();
                                        })
                                        .on_click(cx.listener(move |this, _, window, cx| {
                                            cx.stop_propagation();
                                            this.open_edit_customer_modal(
                                                c_edit.clone(),
                                                window,
                                                cx,
                                            );
                                        }))
                                        .child(
                                            AppIcon::new(IconName::SquarePen)
                                                .size(px(13.0))
                                                .color(p.primary),
                                        ),
                                )
                                // Botón Seleccionar (check verde)
                                .child(
                                    div()
                                        .id(("cust-dd-pick", cust.id as usize))
                                        .cursor_pointer()
                                        .size(px(28.0))
                                        .rounded_md()
                                        .bg(p.surface)
                                        .border_1()
                                        .border_color(ok_green)
                                        .hover(move |s| s.bg(tint_bg(ok_green, 0.14)))
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .on_mouse_down(MouseButton::Left, |_, _, cx| {
                                            cx.stop_propagation();
                                        })
                                        .on_click(cx.listener(move |this, _, window, cx| {
                                            cx.stop_propagation();
                                            this.select_customer(c_btn_select.clone(), window, cx);
                                        }))
                                        .child(
                                            AppIcon::new(IconName::Check)
                                                .size(px(13.0))
                                                .color(ok_green),
                                        ),
                                ),
                        ),
                );
            }
        }

        v_flex()
            .id("customer-search-dropdown")
            .absolute()
            .top(px(108.0 * sc))
            .left(px(14.0))
            .right(px(14.0))
            .max_h(px(320.0))
            .rounded_xl()
            .overflow_hidden()
            .bg(p.surface)
            .border_1()
            .border_color(p.border)
            .shadow_lg()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            // Acción rápida superior: Registrar "<texto>" como nuevo cliente
            .child(
                h_flex()
                    .id("cust-dd-register-inline")
                    .cursor_pointer()
                    .w_full()
                    .px_3()
                    .py_2p5()
                    .bg(p.primary_soft)
                    .hover(move |s| s.bg(p.primary_border))
                    .border_b_1()
                    .border_color(p.border)
                    .items_center()
                    .justify_center()
                    .gap_2()
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.open_new_customer_modal_prefilled(q_for_new.clone(), window, cx);
                    }))
                    .child(AppIcon::new(IconName::Plus).size(px(14.0)).color(p.primary))
                    .child(
                        div()
                            .text_xs()
                            .font_semibold()
                            .text_color(p.primary)
                            .child(format!("Registrar \"{search_query}\" como nuevo cliente")),
                    ),
            )
            .child(
                div()
                    .id("cust-dd-scroll")
                    .w_full()
                    .max_h(px(268.0))
                    .overflow_y_scroll()
                    .child(list),
            )
            .with_animation(
                ("cust-dd-anim", 1usize),
                Animation::new(DURATION_FAST).with_easing(ease_out_quint()),
                |el, delta| el.opacity(delta).mt(px(lerp(-6.0, 0.0, delta))),
            )
    });

    v_flex()
        .relative()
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
        .children(customer_dropdown)
}
