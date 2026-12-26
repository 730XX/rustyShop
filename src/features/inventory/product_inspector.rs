use super::InventoryView;
use crate::domain::money::format_soles;
use crate::domain::product::StockStatus;
use crate::ui::tokens::{
    DANGER_COLOR, FONT_HEADING, Palette, SUCCESS_COLOR, WARNING_COLOR, tint_bg,
};
use crate::ui::{AppIcon, Badge, ConfirmData, EmptyState};
use gpui_kit::assets::IconName;
use gpui_kit::component::{StyledExt as _, h_flex, v_flex};
use gpui_kit::*;

/// Panel derecho interactivo ("Inspector de Producto") del rediseño Master-Detail de Stock.
/// Muestra foto, salud de stock, desglose financiero, presentaciones, 3 acciones claras
/// (+ Reponer Stock, Editar, Eliminar) y los últimos movimientos del Kardex.
pub fn render_inspector(view: &InventoryView, cx: &mut Context<InventoryView>) -> AnyElement {
    let p = Palette::at_zone(cx, 0.28);
    let ok_green = rgb(SUCCESS_COLOR);
    let warn_amber = rgb(WARNING_COLOR);
    let danger_red = rgb(DANGER_COLOR);
    let show_profit = view.store.read(cx).rules.show_profit;

    let Some(prod) = view
        .selected_product_id
        .and_then(|id| view.products.iter().find(|x| x.id == id))
        .cloned()
    else {
        return v_flex()
            .size_full()
            .items_center()
            .justify_center()
            .p_5()
            .child(
                EmptyState::new("Selecciona un producto")
                    .icon(IconName::Package)
                    .subtitle("Haz clic en cualquier fila para ver sus detalles, reponer stock o editarlo."),
            )
            .into_any_element();
    };

    let pid = prod.id;
    let p_name = prod.name.clone();
    let p_restock = prod.clone();
    let p_edit = prod.clone();

    let (stock_color, stock_label): (Hsla, &'static str) = match prod.stock_status() {
        StockStatus::Out => (danger_red.into(), "Agotado"),
        StockStatus::Low => (warn_amber.into(), "Stock bajo"),
        StockStatus::Ok => (ok_green.into(), "Stock saludable"),
    };
    let max_ref = (prod.min_stock.max(5) * 4) as f32;
    let fill_pct = (prod.stock_units.max(0) as f32 / max_ref).clamp(0.0, 1.0);

    let margin_soles = (prod.unit_price - prod.cost_price).max(0.0);
    let margin_pct = if prod.cost_price > 0.005 {
        ((margin_soles / prod.cost_price) * 100.0).round() as i32
    } else {
        0
    };

    // Chips de presentaciones (Unidad + configuradas)
    let mut pres_chips = h_flex().w_full().gap_1p5().flex_wrap();
    pres_chips = pres_chips.child(
        div()
            .px_2p5()
            .py_1()
            .rounded_lg()
            .bg(p.surface_inset)
            .border_1()
            .border_color(p.border)
            .text_xs()
            .font_semibold()
            .text_color(p.text)
            .child(format!("Unidad · {}", format_soles(prod.unit_price))),
    );
    for pres in &prod.presentations {
        pres_chips = pres_chips.child(
            div()
                .px_2p5()
                .py_1()
                .rounded_lg()
                .bg(p.primary_soft)
                .border_1()
                .border_color(p.primary_border)
                .text_xs()
                .font_semibold()
                .text_color(p.primary)
                .child(format!(
                    "{} (x{}) · {}",
                    pres.label,
                    pres.units_per_pack,
                    format_soles(pres.price)
                )),
        );
    }

    // Mini-timeline de últimos movimientos del Kardex de este producto
    let mut movs_box = v_flex().w_full().gap_1p5();
    if view.selected_movements.is_empty() {
        movs_box = movs_box.child(
            div()
                .p_3()
                .rounded_xl()
                .bg(p.surface_inset)
                .text_xs()
                .text_color(p.text_muted)
                .child("Sin movimientos recientes en el Kardex."),
        );
    } else {
        for m in view.selected_movements.iter().take(4) {
            let is_in = m.qty_delta > 0;
            let delta_col: Hsla = if is_in { ok_green.into() } else { p.primary };
            movs_box = movs_box.child(
                h_flex()
                    .w_full()
                    .px_3()
                    .py_2()
                    .rounded_lg()
                    .bg(p.surface_inset)
                    .border_1()
                    .border_color(p.border)
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w_0()
                            .child(
                                div()
                                    .text_xs()
                                    .font_semibold()
                                    .text_color(p.text)
                                    .child(if m.note.is_empty() {
                                        m.kind.clone()
                                    } else {
                                        format!("{} · {}", m.kind, m.note)
                                    }),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(p.text_muted)
                                    .child(m.created_at.clone()),
                            ),
                    )
                    .child(
                        v_flex()
                            .items_end()
                            .child(
                                div()
                                    .text_xs()
                                    .font_bold()
                                    .text_color(delta_col)
                                    .child(if is_in {
                                        format!("+{}", m.qty_delta)
                                    } else {
                                        format!("{}", m.qty_delta)
                                    }),
                            )
                            .children((m.stock_after > 0 || m.stock_before > 0).then(|| {
                                div()
                                    .text_xs()
                                    .text_color(p.text_muted)
                                    .child(format!("{} → {}", m.stock_before, m.stock_after))
                            })),
                    ),
            );
        }
    }

    let thumb = if let Some(path) = prod.resolved_image_path() {
        div()
            .size(px(56.0))
            .flex_shrink_0()
            .rounded_xl()
            .bg(rgb(0xffffff))
            .border_1()
            .border_color(p.border)
            .overflow_hidden()
            .flex()
            .items_center()
            .justify_center()
            .p_1()
            .child(img(path).size_full().object_fit(ObjectFit::Contain))
            .into_any_element()
    } else {
        div()
            .size(px(56.0))
            .flex_shrink_0()
            .rounded_xl()
            .bg(p.primary_soft)
            .border_1()
            .border_color(p.primary_border)
            .flex()
            .items_center()
            .justify_center()
            .child(AppIcon::new(IconName::Package).size(px(24.0)).color(p.primary))
            .into_any_element()
    };

    div()
        .id("inv-inspector-scroll")
        .size_full()
        .min_h_0()
        .overflow_y_scroll()
        .pr_1()
        .child(
            v_flex()
                .w_full()
                .gap_3p5()
                // Cabecera del producto
                .child(
                    h_flex()
                        .w_full()
                        .items_center()
                        .gap_3()
                        .pb_3()
                        .border_b_1()
                        .border_color(p.border)
                        .child(thumb)
                        .child(
                            v_flex()
                                .flex_1()
                                .min_w_0()
                                .gap_1()
                                .child(
                                    div()
                                        .font_family(FONT_HEADING)
                                        .text_base()
                                        .font_bold()
                                        .text_color(p.text)
                                        .child(prod.name.clone()),
                                )
                                .child(
                                    h_flex()
                                        .items_center()
                                        .gap_1p5()
                                        .flex_wrap()
                                        .child(Badge::new(prod.category.clone()).info())
                                        .children((!prod.barcode.is_empty()).then(|| {
                                            div()
                                                .text_xs()
                                                .text_color(p.text_muted)
                                                .child(prod.barcode.clone())
                                        })),
                                ),
                        ),
                )
                // Medidor visual de stock
                .child(
                    v_flex()
                        .w_full()
                        .p_3()
                        .rounded_xl()
                        .bg(p.surface_inset)
                        .border_1()
                        .border_color(p.border)
                        .gap_2()
                        .child(
                            h_flex()
                                .w_full()
                                .items_baseline()
                                .justify_between()
                                .child(
                                    div()
                                        .text_xs()
                                        .font_semibold()
                                        .text_color(stock_color)
                                        .child(stock_label),
                                )
                                .child(
                                    h_flex()
                                        .items_baseline()
                                        .gap_1()
                                        .child(
                                            div()
                                                .font_family(FONT_HEADING)
                                                .text_xl()
                                                .font_bold()
                                                .text_color(stock_color)
                                                .child(format!("{} und.", prod.stock_units)),
                                        )
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(p.text_muted)
                                                .child(format!("/ mín. {}", prod.min_stock)),
                                        ),
                                ),
                        )
                        .child(
                            div()
                                .w_full()
                                .h(px(8.0))
                                .rounded_full()
                                .bg(p.surface)
                                .overflow_hidden()
                                .child(
                                    div()
                                        .h_full()
                                        .w(relative(fill_pct))
                                        .rounded_full()
                                        .bg(stock_color),
                                ),
                        ),
                )
                // Desglose financiero
                .child(
                    h_flex()
                        .w_full()
                        .gap_2()
                        .child(fin_box("Costo", format_soles(prod.cost_price), p.text_muted, p))
                        .child(fin_box("Venta", format_soles(prod.unit_price), p.primary, p))
                        .children(show_profit.then(|| {
                            fin_box("Margen", format!("+{margin_pct}%"), ok_green.into(), p)
                        })),
                )
                // Presentaciones
                .child(
                    v_flex()
                        .w_full()
                        .gap_1p5()
                        .child(
                            div()
                                .text_xs()
                                .font_bold()
                                .text_color(p.text_muted)
                                .child("PRESENTACIONES"),
                        )
                        .child(pres_chips),
                )
                // 3 Acciones claras y prominentes
                .child(
                    v_flex()
                        .w_full()
                        .gap_2()
                        .child(
                            h_flex()
                                .id("insp-restock-btn")
                                .cursor_pointer()
                                .w_full()
                                .h(px(40.0))
                                .rounded_xl()
                                .bg(ok_green)
                                .items_center()
                                .justify_center()
                                .gap_1p5()
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    this.open_restock(p_restock.clone(), window, cx);
                                }))
                                .child(
                                    AppIcon::new(IconName::Plus)
                                        .size(px(15.0))
                                        .color(rgb(0xffffff)),
                                )
                                .child(
                                    div()
                                        .font_family(FONT_HEADING)
                                        .text_xs()
                                        .font_bold()
                                        .text_color(rgb(0xffffff))
                                        .child("Reponer Stock / Compra"),
                                ),
                        )
                        .child(
                            h_flex()
                                .w_full()
                                .gap_2()
                                .child(
                                    h_flex()
                                        .id("insp-edit-btn")
                                        .flex_1()
                                        .cursor_pointer()
                                        .h(px(36.0))
                                        .rounded_xl()
                                        .bg(p.primary_soft)
                                        .border_1()
                                        .border_color(p.primary_border)
                                        .hover(move |s| s.border_color(p.primary))
                                        .items_center()
                                        .justify_center()
                                        .gap_1p5()
                                        .on_click(cx.listener(move |this, _, window, cx| {
                                            this.start_edit(&p_edit, window, cx);
                                        }))
                                        .child(
                                            AppIcon::new(IconName::Pencil)
                                                .size(px(13.0))
                                                .color(p.primary),
                                        )
                                        .child(
                                            div()
                                                .text_xs()
                                                .font_bold()
                                                .text_color(p.primary)
                                                .child("Editar"),
                                        ),
                                )
                                .child(
                                    h_flex()
                                        .id("insp-del-btn")
                                        .flex_1()
                                        .cursor_pointer()
                                        .h(px(36.0))
                                        .rounded_xl()
                                        .bg(tint_bg(danger_red, 0.10))
                                        .border_1()
                                        .border_color(tint_bg(danger_red, 0.32))
                                        .hover(move |s| s.bg(tint_bg(danger_red, 0.20)))
                                        .items_center()
                                        .justify_center()
                                        .gap_1p5()
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            let store = this.store.clone();
                                            let name = p_name.clone();
                                            let inv_entity = cx.entity().clone();
                                            this.store.update(cx, |s, cx| {
                                                s.confirm(
                                                    ConfirmData::danger(
                                                        "¿Eliminar producto?",
                                                        format!(
                                                            "¿Seguro que deseas eliminar '{name}' del inventario? Esta acción no se puede deshacer."
                                                        ),
                                                        "Sí, eliminar",
                                                    ),
                                                    move |cx| {
                                                        if store.read(cx).db().delete_product(pid).is_ok() {
                                                            inv_entity.update(cx, |v, cx| {
                                                                if v.selected_product_id == Some(pid) {
                                                                    v.selected_product_id = None;
                                                                }
                                                                v.editing_id = None;
                                                                cx.notify();
                                                            });
                                                            store.update(cx, |s, cx| {
                                                                s.notify_data_changed(cx);
                                                                s.toast_ok(
                                                                    format!("Producto '{name}' eliminado."),
                                                                    cx,
                                                                );
                                                            });
                                                        }
                                                    },
                                                    cx,
                                                );
                                            });
                                        }))
                                        .child(
                                            AppIcon::new(IconName::Trash)
                                                .size(px(13.0))
                                                .color(danger_red),
                                        )
                                        .child(
                                            div()
                                                .text_xs()
                                                .font_bold()
                                                .text_color(danger_red)
                                                .child("Eliminar"),
                                        ),
                                ),
                        ),
                )
                // Mini-timeline de últimos movimientos
                .child(
                    v_flex()
                        .w_full()
                        .pt_1()
                        .gap_1p5()
                        .child(
                            div()
                                .text_xs()
                                .font_bold()
                                .text_color(p.text_muted)
                                .child("ÚLTIMOS MOVIMIENTOS"),
                        )
                        .child(movs_box),
                ),
        )
        .into_any_element()
}

fn fin_box(label: &'static str, value: String, color: Hsla, p: Palette) -> impl IntoElement {
    v_flex()
        .flex_1()
        .p_2p5()
        .rounded_xl()
        .bg(p.surface_inset)
        .border_1()
        .border_color(p.border)
        .items_center()
        .gap_0p5()
        .child(div().text_xs().text_color(p.text_muted).child(label))
        .child(
            div()
                .font_family(FONT_HEADING)
                .text_sm()
                .font_bold()
                .text_color(color)
                .child(value),
        )
}
