use super::InventoryView;
use crate::domain::money::format_soles;
use crate::ui::tokens::{DANGER_COLOR, FONT_HEADING, Palette, SUCCESS_COLOR, WARNING_COLOR, tint_bg};
use crate::ui::{AppIcon, Badge, ConfirmData, EmptyState, FormField, KpiCard, SearchBar, SectionHeader};
use gpui_kit::assets::IconName;
use gpui_kit::component::input::Input;
use gpui_kit::component::{StyledExt as _, h_flex, v_flex};
use gpui_kit::*;

/// Panel CRUD de Categorías dinámicas dentro del módulo de Stock.
pub fn render_categories_panel(
    view: &InventoryView,
    cx: &mut Context<InventoryView>,
) -> AnyElement {
    let p = Palette::at_zone(cx, 0.45);
    let danger = rgb(DANGER_COLOR);
    let editing = view.editing_cat_id.is_some();

    let add_bar = h_flex()
        .w_full()
        .p_4()
        .border_b_1()
        .border_color(p.border)
        .bg(p.surface_inset)
        .items_center()
        .gap_2()
        .child(div().flex_1().child(Input::new(&view.cat_name_input)))
        .child(
            h_flex()
                .id("cat-save-btn")
                .cursor_pointer()
                .h(px(36.0))
                .px_4()
                .rounded_xl()
                .bg(p.primary)
                .hover(move |s| s.bg(p.primary_hover))
                .items_center()
                .gap_1p5()
                .on_click(cx.listener(|this, _, window, cx| {
                    this.save_category(window, cx);
                }))
                .child(
                    AppIcon::new(if editing { IconName::Check } else { IconName::Plus })
                        .size(px(14.0))
                        .color(rgb(0xffffff)),
                )
                .child(
                    div()
                        .text_xs()
                        .font_bold()
                        .text_color(rgb(0xffffff))
                        .child(if editing {
                            "Guardar nombre"
                        } else {
                            "Crear categoría"
                        }),
                ),
        )
        .children(editing.then(|| {
            div()
                .id("cat-cancel-edit")
                .cursor_pointer()
                .h(px(36.0))
                .px_3()
                .rounded_xl()
                .bg(p.surface)
                .border_1()
                .border_color(p.border)
                .flex()
                .items_center()
                .text_xs()
                .font_semibold()
                .text_color(p.text_muted)
                .on_click(cx.listener(|this, _, window, cx| {
                    this.editing_cat_id = None;
                    this.cat_name_input
                        .update(cx, |s, cx| s.set_value("", window, cx));
                    cx.notify();
                }))
                .child("Cancelar")
        }));

    let mut list = v_flex().w_full().p_4().gap_2();
    for (idx, cat) in view.categories.iter().enumerate() {
        let cid = cat.id;
        let cname = cat.name.clone();
        let cname_del = cat.name.clone();
        let is_otros = cat.name.eq_ignore_ascii_case("Otros");

        list = list.child(
            h_flex()
                .id(("cat-crud-row", idx))
                .w_full()
                .px_4()
                .py_3()
                .rounded_xl()
                .bg(p.surface_inset)
                .border_1()
                .border_color(if view.editing_cat_id == Some(cid) {
                    p.primary
                } else {
                    p.border
                })
                .items_center()
                .justify_between()
                .child(
                    h_flex()
                        .items_center()
                        .gap_2p5()
                        .child(AppIcon::new(IconName::Tag).size(px(15.0)).color(p.primary))
                        .child(
                            div()
                                .text_sm()
                                .font_bold()
                                .text_color(p.text)
                                .child(cat.name.clone()),
                        )
                        .child(
                            Badge::new(format!("{} prod.", cat.product_count)).neutral(),
                        ),
                )
                .child(
                    h_flex()
                        .items_center()
                        .gap_1p5()
                        .child(
                            div()
                                .id(("cat-edit-btn", idx))
                                .cursor_pointer()
                                .size(px(30.0))
                                .rounded_lg()
                                .bg(p.primary_soft)
                                .border_1()
                                .border_color(p.primary_border)
                                .hover(move |s| s.border_color(p.primary))
                                .flex()
                                .items_center()
                                .justify_center()
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    this.editing_cat_id = Some(cid);
                                    this.cat_name_input
                                        .update(cx, |s, cx| s.set_value(cname.clone(), window, cx));
                                    cx.notify();
                                }))
                                .child(AppIcon::new(IconName::Pencil).size(px(13.0)).color(p.primary)),
                        )
                        .children((!is_otros).then(|| {
                            div()
                                .id(("cat-del-btn", idx))
                                .cursor_pointer()
                                .size(px(30.0))
                                .rounded_lg()
                                .bg(tint_bg(danger, 0.10))
                                .border_1()
                                .border_color(tint_bg(danger, 0.28))
                                .hover(move |s| s.bg(tint_bg(danger, 0.22)))
                                .flex()
                                .items_center()
                                .justify_center()
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    let store = this.store.clone();
                                    let name_c = cname_del.clone();
                                    this.store.update(cx, |s, cx| {
                                        s.confirm(
                                            ConfirmData::danger(
                                                "¿Eliminar categoría?",
                                                format!(
                                                    "Los productos de '{name_c}' pasarán automáticamente a la categoría 'Otros'."
                                                ),
                                                "Sí, eliminar",
                                            ),
                                            move |cx| {
                                                let res = store.read(cx).db().delete_category(cid);
                                                match res {
                                                    Ok(_) => store.update(cx, |s, cx| {
                                                        s.notify_data_changed(cx);
                                                        s.toast_ok(
                                                            format!("Categoría '{name_c}' eliminada."),
                                                            cx,
                                                        );
                                                    }),
                                                    Err(e) => store.update(cx, |s, cx| {
                                                        s.toast_err(format!("Error: {e}"), cx);
                                                    }),
                                                }
                                            },
                                            cx,
                                        );
                                    });
                                }))
                                .child(AppIcon::new(IconName::Trash).size(px(13.0)).color(danger))
                        })),
                ),
        );
    }

    v_flex()
        .flex_1()
        .min_h_0()
        .w_full()
        .child(add_bar)
        .child(
            div()
                .id("inv-cats-scroll")
                .flex_1()
                .min_h_0()
                .w_full()
                .overflow_y_scroll()
                .child(list),
        )
        .into_any_element()
}

/// Panel Kardex contable profesional:
/// - 4 KPIs del periodo (Entradas/Reposición, Salidas/Ventas, Anulaciones, Total Movimientos)
/// - Barra de filtros (buscador, pills de tipo y rango de fechas)
/// - Tabla estructurada con `Stock Resultante (antes → después)` y Costo Total.
pub fn render_kardex_panel(view: &InventoryView, cx: &mut Context<InventoryView>) -> AnyElement {
    let p = Palette::at_zone(cx, 0.45);
    let ok_green = rgb(SUCCESS_COLOR);
    let warn_amber = rgb(WARNING_COLOR);

    let mut total_in_units = 0i32;
    let mut total_in_cost = 0.0f64;
    let mut total_out_units = 0i32;
    let mut total_void_units = 0i32;
    for m in &view.stock_movements {
        match m.kind.as_str() {
            "Reposición" => {
                total_in_units += m.qty_delta;
                total_in_cost += m.total_cost;
            }
            "Venta" => total_out_units += m.qty_delta.abs(),
            "Anulación" => total_void_units += m.qty_delta,
            _ => {}
        }
    }

    let kpi_strip = h_flex()
        .w_full()
        .px_4()
        .pt_3()
        .gap_3()
        .child(KpiCard::new(
            "Entradas (Reposición)",
            format!("+{total_in_units} und."),
            format!("Invertido: {}", format_soles(total_in_cost)),
            ok_green,
            IconName::Plus,
        ))
        .child(KpiCard::new(
            "Salidas (Ventas)",
            format!("-{total_out_units} und."),
            "Descontado en POS",
            p.primary.into(),
            IconName::ShoppingCart,
        ))
        .child(KpiCard::new(
            "Anulaciones / Ajustes",
            format!("+{total_void_units} und."),
            "Stock devuelto",
            warn_amber,
            IconName::TriangleAlert,
        ))
        .child(KpiCard::new(
            "Movimientos",
            view.stock_movements.len().to_string(),
            "Registros en filtro actual",
            p.primary.into(),
            IconName::Package,
        ));

    // Filtros: Buscador + Tipo + Fecha
    let kind_options = ["Todos", "Reposición", "Venta", "Anulación"];
    let mut kind_pills = h_flex().gap_1();
    for (i, &k) in kind_options.iter().enumerate() {
        let active = view.kardex_kind_filter == k;
        let ks = k.to_string();
        kind_pills = kind_pills.child(
            div()
                .id(("kdx-kind", i))
                .cursor_pointer()
                .px_2p5()
                .py_1()
                .rounded_lg()
                .bg(if active { p.primary } else { p.surface_inset })
                .border_1()
                .border_color(if active { p.primary } else { p.border })
                .text_xs()
                .font_semibold()
                .text_color(if active { rgb(0xffffff).into() } else { p.text_muted })
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.kardex_kind_filter = ks.clone();
                    this.reload(cx);
                    cx.notify();
                }))
                .child(k),
        );
    }

    let date_options: &[(&str, Option<i64>)] = &[
        ("Hoy", Some(0)),
        ("7 días", Some(6)),
        ("30 días", Some(29)),
        ("Todo", None),
    ];
    let mut date_pills = h_flex().gap_1();
    for (i, &(lbl, days)) in date_options.iter().enumerate() {
        let active = view.kardex_days_filter == days;
        date_pills = date_pills.child(
            div()
                .id(("kdx-date", i))
                .cursor_pointer()
                .px_2p5()
                .py_1()
                .rounded_lg()
                .bg(if active { p.primary_soft } else { p.surface_inset })
                .border_1()
                .border_color(if active { p.primary } else { p.border })
                .text_xs()
                .font_semibold()
                .text_color(if active { p.primary } else { p.text_muted })
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.kardex_days_filter = days;
                    this.reload(cx);
                    cx.notify();
                }))
                .child(lbl),
        );
    }

    let filter_bar = h_flex()
        .w_full()
        .px_4()
        .py_3()
        .border_b_1()
        .border_color(p.border)
        .items_center()
        .justify_between()
        .flex_wrap()
        .gap_2()
        .child(div().w(px(260.0)).child(SearchBar::new(&view.kardex_search_input)))
        .child(h_flex().gap_3().flex_wrap().child(kind_pills).child(date_pills));

    let table_body = if view.stock_movements.is_empty() {
        div()
            .flex_1()
            .p_6()
            .child(
                EmptyState::new("Sin movimientos en este filtro")
                    .icon(IconName::Package)
                    .subtitle("Cada reposición, venta o anulación aparecerá aquí con su stock antes y después."),
            )
            .into_any_element()
    } else {
        let header = h_flex()
            .w_full()
            .px_4()
            .py_2p5()
            .bg(p.surface_inset)
            .border_b_1()
            .border_color(p.border)
            .text_xs()
            .font_semibold()
            .text_color(p.text_muted)
            .child(div().w(relative(0.16)).child("FECHA / HORA"))
            .child(div().w(relative(0.13)).child("TIPO"))
            .child(div().w(relative(0.32)).child("PRODUCTO & REFERENCIA"))
            .child(div().w(relative(0.12)).text_right().child("MOVIMIENTO"))
            .child(div().w(relative(0.15)).text_center().child("STOCK RESULT."))
            .child(div().w(relative(0.12)).text_right().child("COSTO"));

        let mut rows = v_flex().w_full();
        for (idx, m) in view.stock_movements.iter().enumerate() {
            let is_in = m.qty_delta > 0;
            let badge = match m.kind.as_str() {
                "Reposición" => Badge::new("Reposición").success(),
                "Anulación" => Badge::new("Anulación").warning(),
                _ => Badge::new("Venta").info(),
            };
            let mut ref_parts = Vec::new();
            if !m.supplier.is_empty() {
                ref_parts.push(format!("Prov. {}", m.supplier));
            }
            if !m.note.is_empty() {
                ref_parts.push(m.note.clone());
            }

            rows = rows.child(
                h_flex()
                    .id(("kardex-row", idx))
                    .w_full()
                    .px_4()
                    .py_2p5()
                    .border_b_1()
                    .border_color(p.border)
                    .hover(move |s| s.bg(p.surface_hover))
                    .items_center()
                    .child(
                        div()
                            .w(relative(0.16))
                            .text_xs()
                            .text_color(p.text_muted)
                            .child(m.created_at.clone()),
                    )
                    .child(div().w(relative(0.13)).child(badge))
                    .child(
                        v_flex()
                            .w(relative(0.32))
                            .min_w_0()
                            .pr_2()
                            .child(
                                div()
                                    .text_xs()
                                    .font_bold()
                                    .text_color(p.text)
                                    .child(m.product_name.clone()),
                            )
                            .children((!ref_parts.is_empty()).then(|| {
                                div()
                                    .text_xs()
                                    .text_color(p.text_muted)
                                    .child(ref_parts.join(" · "))
                            })),
                    )
                    .child(
                        div()
                            .w(relative(0.12))
                            .text_right()
                            .text_xs()
                            .font_bold()
                            .text_color(if is_in { ok_green.into() } else { p.primary })
                            .child(if is_in {
                                format!("+{} und.", m.qty_delta)
                            } else {
                                format!("{} und.", m.qty_delta)
                            }),
                    )
                    .child(
                        h_flex()
                            .w(relative(0.15))
                            .justify_center()
                            .child(
                                div()
                                    .px_2()
                                    .py_0p5()
                                    .rounded_md()
                                    .bg(p.surface_inset)
                                    .border_1()
                                    .border_color(p.border)
                                    .text_xs()
                                    .font_semibold()
                                    .text_color(p.text)
                                    .child(if m.stock_before == 0 && m.stock_after == 0 {
                                        "—".to_string()
                                    } else {
                                        format!("{} → {}", m.stock_before, m.stock_after)
                                    }),
                            ),
                    )
                    .child(
                        div()
                            .w(relative(0.12))
                            .text_right()
                            .text_xs()
                            .font_semibold()
                            .text_color(if m.total_cost > 0.005 {
                                p.text
                            } else {
                                p.text_muted
                            })
                            .child(if m.total_cost > 0.005 {
                                format_soles(m.total_cost)
                            } else {
                                "—".to_string()
                            }),
                    ),
            );
        }

        v_flex()
            .flex_1()
            .min_h_0()
            .w_full()
            .child(header)
            .child(
                div()
                    .id("inv-kardex-scroll")
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .overflow_y_scroll()
                    .child(rows),
            )
            .into_any_element()
    };

    v_flex()
        .flex_1()
        .min_h_0()
        .w_full()
        .child(kpi_strip)
        .child(filter_bar)
        .child(table_body)
        .into_any_element()
}

/// Drawer lateral para Reposición rápida de Stock / Compra a Proveedor.
pub fn render_restock_drawer(
    view: &InventoryView,
    cx: &mut Context<InventoryView>,
) -> AnyElement {
    let p = Palette::at_zone(cx, 0.25);
    let ok_green = rgb(SUCCESS_COLOR);
    let Some(prod) = view.restock_product.as_ref() else {
        return div().into_any_element();
    };
    let charge_cash = view.restock_as_egreso;

    v_flex()
        .size_full()
        .gap_3()
        .child(
            h_flex()
                .w_full()
                .items_center()
                .justify_between()
                .child(SectionHeader::new("Reponer Stock").icon(IconName::Package))
                .child(
                    div()
                        .id("restock-close-btn")
                        .cursor_pointer()
                        .size(px(28.0))
                        .rounded_lg()
                        .bg(p.surface_inset)
                        .border_1()
                        .border_color(p.border)
                        .flex()
                        .items_center()
                        .justify_center()
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.restock_product = None;
                            cx.notify();
                        }))
                        .child(AppIcon::new(IconName::Close).size(px(13.0)).color(p.text)),
                ),
        )
        .child(
            v_flex()
                .w_full()
                .p_3()
                .rounded_xl()
                .bg(p.primary_soft)
                .border_1()
                .border_color(p.primary_border)
                .gap_0p5()
                .child(
                    div()
                        .font_family(FONT_HEADING)
                        .text_sm()
                        .font_bold()
                        .text_color(p.primary)
                        .child(prod.name.clone()),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(p.text_muted)
                        .child(format!(
                            "Stock actual: {} und. · Costo actual: {}",
                            prod.stock_units,
                            format_soles(prod.cost_price)
                        )),
                ),
        )
        .child(FormField::new(
            "Unidades que ingresan *",
            &view.restock_qty_input,
        ))
        .child(FormField::new(
            "Costo total de compra (S/) — opcional",
            &view.restock_cost_input,
        ))
        .child(FormField::new(
            "Proveedor (opcional)",
            &view.restock_supplier_input,
        ))
        .child(FormField::new(
            "Nota / Factura (opcional)",
            &view.restock_note_input,
        ))
        .child(
            h_flex()
                .id("restock-egreso-toggle")
                .cursor_pointer()
                .w_full()
                .p_3()
                .rounded_xl()
                .bg(p.surface_inset)
                .border_1()
                .border_color(if charge_cash { p.primary } else { p.border })
                .items_center()
                .justify_between()
                .gap_2()
                .on_click(cx.listener(|this, _, _, cx| {
                    this.restock_as_egreso = !this.restock_as_egreso;
                    cx.notify();
                }))
                .child(
                    v_flex()
                        .flex_1()
                        .child(
                            div()
                                .text_xs()
                                .font_semibold()
                                .text_color(p.text)
                                .child("Descontar de Caja Abierta"),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(p.text_muted)
                                .child("Registra el costo total como Egreso en el turno actual."),
                        ),
                )
                .child(
                    div()
                        .size(px(20.0))
                        .rounded_md()
                        .bg(if charge_cash { p.primary } else { p.surface })
                        .border_1()
                        .border_color(if charge_cash { p.primary } else { p.border })
                        .flex()
                        .items_center()
                        .justify_center()
                        .children(charge_cash.then(|| {
                            AppIcon::new(IconName::Check)
                                .size(px(12.0))
                                .color(rgb(0xffffff))
                        })),
                ),
        )
        .child(div().flex_1())
        .child(
            h_flex()
                .id("restock-confirm-btn")
                .cursor_pointer()
                .w_full()
                .h(px(42.0))
                .rounded_xl()
                .bg(ok_green)
                .items_center()
                .justify_center()
                .gap_2()
                .on_click(cx.listener(|this, _, window, cx| {
                    this.confirm_restock(window, cx);
                }))
                .child(
                    AppIcon::new(IconName::Check)
                        .size(px(15.0))
                        .color(rgb(0xffffff)),
                )
                .child(
                    div()
                        .font_family(FONT_HEADING)
                        .text_xs()
                        .font_bold()
                        .text_color(rgb(0xffffff))
                        .child("Confirmar Reposición"),
                ),
        )
        .into_any_element()
}
