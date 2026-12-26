use super::InventoryView;
use crate::domain::money::format_soles;
use crate::domain::product::StockStatus;
use crate::infra::config::UiConfig;
use crate::ui::tokens::{DANGER_COLOR, Palette, SUCCESS_COLOR, WARNING_COLOR};
use crate::ui::{AppIcon, Badge, EmptyState};
use gpui_kit::assets::IconName;
use gpui_kit::component::{StyledExt as _, h_flex, v_flex};
use gpui_kit::*;

/// Lista Master limpia e interactiva del rediseño de Stock:
/// - Cero botones saturando cada fila (al hacer clic se abre el Inspector a la derecha).
/// - Columnas limpias: Producto (foto + nombre + código), Categoría, Precio/Margen y Barra visual de Stock.
pub fn render_table(view: &InventoryView, cx: &mut Context<InventoryView>) -> impl IntoElement {
    let p = Palette::at_zone(cx, 0.48);
    let cfg = UiConfig::get(cx);
    let show_photos = cfg.disp_show_photos;
    let compact = cfg.disp_compact_tables;
    let rules = view.store.read(cx).rules.clone();
    let row_py = px(if compact { 8.0 } else { 11.0 });

    if view.products.is_empty() {
        return div()
            .flex_1()
            .p_6()
            .child(
                EmptyState::new("No hay productos")
                    .icon(IconName::Package)
                    .subtitle("Prueba con otro filtro o crea un producto nuevo con el botón superior."),
            )
            .into_any_element();
    }

    let header = h_flex()
        .w_full()
        .px_4()
        .py_2p5()
        .bg(p.surface_inset)
        .border_b_1()
        .border_color(p.border)
        .items_center()
        .text_xs()
        .font_semibold()
        .text_color(p.text_muted)
        .child(div().w(relative(0.44)).pr_2().child("PRODUCTO / CÓDIGO"))
        .child(div().w(relative(0.16)).px_2().text_center().child("CATEGORÍA"))
        .child(div().w(relative(0.18)).px_2().text_right().child("PRECIO"))
        .child(div().w(relative(0.22)).pl_3().text_right().child("SALUD DE STOCK"));

    let mut rows = v_flex().w_full().p_2().gap_1();
    for (idx, prod) in view.products.iter().enumerate() {
        let pid = prod.id;
        let selected = view.selected_product_id == Some(pid);

        let stock_color: Hsla = if !rules.low_stock_alert {
            p.text
        } else {
            match prod.stock_status() {
                StockStatus::Out => rgb(DANGER_COLOR).into(),
                StockStatus::Low => rgb(WARNING_COLOR).into(),
                StockStatus::Ok => rgb(SUCCESS_COLOR).into(),
            }
        };
        let max_ref = (prod.min_stock.max(5) * 4) as f32;
        let fill_pct = (prod.stock_units.max(0) as f32 / max_ref).clamp(0.04, 1.0);
        let unit_margin = (prod.unit_price - prod.cost_price).max(0.0);

        let thumb = show_photos.then(|| {
            if let Some(path) = prod.resolved_image_path() {
                div()
                    .size(px(36.0))
                    .flex_shrink_0()
                    .rounded_lg()
                    .bg(rgb(0xffffff))
                    .border_1()
                    .border_color(p.border)
                    .overflow_hidden()
                    .flex()
                    .items_center()
                    .justify_center()
                    .p_0p5()
                    .child(img(path).size_full().object_fit(ObjectFit::Contain))
                    .into_any_element()
            } else {
                div()
                    .size(px(36.0))
                    .flex_shrink_0()
                    .rounded_lg()
                    .bg(p.surface_inset)
                    .border_1()
                    .border_color(p.border)
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(
                        AppIcon::new(IconName::Package)
                            .size(px(16.0))
                            .color(p.text_muted),
                    )
                    .into_any_element()
            }
        });

        let row = h_flex()
            .id(("inv-master-row", idx))
            .cursor_pointer()
            .w_full()
            .px_3()
            .py(row_py)
            .rounded_xl()
            .bg(if selected { p.primary_soft } else { p.surface })
            .border_1()
            .border_color(if selected { p.primary } else { p.border })
            .hover(move |s| {
                if selected {
                    s
                } else {
                    s.bg(p.surface_hover).border_color(p.border_hover)
                }
            })
            .items_center()
            .on_click(cx.listener(move |this, _, _, cx| {
                this.select_product(pid, cx);
            }))
            // 1. Producto + Código
            .child(
                h_flex()
                    .w(relative(0.44))
                    .min_w_0()
                    .pr_2()
                    .items_center()
                    .gap_2p5()
                    .children(thumb)
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w_0()
                            .gap_0p5()
                            .child(
                                div()
                                    .text_sm()
                                    .font_bold()
                                    .text_color(if selected { p.primary } else { p.text })
                                    .child(prod.name.clone()),
                            )
                            .children((!prod.barcode.is_empty() || !prod.presentations.is_empty()).then(
                                || {
                                    let mut parts = Vec::new();
                                    if !prod.barcode.is_empty() {
                                        parts.push(prod.barcode.clone());
                                    }
                                    if !prod.presentations.is_empty() {
                                        parts.push(format!(
                                            "+{} pres.",
                                            prod.presentations.len()
                                        ));
                                    }
                                    div()
                                        .text_xs()
                                        .text_color(p.text_muted)
                                        .child(parts.join(" · "))
                                },
                            )),
                    ),
            )
            // 2. Categoría
            .child(
                h_flex()
                    .w(relative(0.16))
                    .px_2()
                    .justify_center()
                    .child(Badge::new(prod.category.clone()).info()),
            )
            // 3. Precio + Margen
            .child(
                v_flex()
                    .w(relative(0.18))
                    .px_2()
                    .items_end()
                    .child(
                        div()
                            .text_sm()
                            .font_bold()
                            .text_color(p.text)
                            .child(format_soles(prod.unit_price)),
                    )
                    .children(rules.show_profit.then(|| {
                        div()
                            .text_xs()
                            .text_color(rgb(SUCCESS_COLOR))
                            .child(format!("+{}", format_soles(unit_margin)))
                    })),
            )
            // 4. Barra visual de salud de stock + número
            .child(
                v_flex()
                    .w(relative(0.22))
                    .pl_3()
                    .gap_1()
                    .child(
                        h_flex()
                            .w_full()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .text_xs()
                                    .font_bold()
                                    .text_color(stock_color)
                                    .child(format!("{} und.", prod.stock_units)),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(p.text_muted)
                                    .child(format!("mín {}", prod.min_stock)),
                            ),
                    )
                    .child(
                        div()
                            .w_full()
                            .h(px(6.0))
                            .rounded_full()
                            .bg(p.surface_inset)
                            .overflow_hidden()
                            .child(
                                div()
                                    .h_full()
                                    .w(relative(fill_pct))
                                    .rounded_full()
                                    .bg(stock_color),
                            ),
                    ),
            );

        rows = rows.child(row);
    }

    v_flex()
        .flex_1()
        .min_h_0()
        .w_full()
        .child(header)
        .child(
            div()
                .id("inv-table-scroll")
                .flex_1()
                .min_h_0()
                .w_full()
                .overflow_y_scroll()
                .child(rows),
        )
        .into_any_element()
}
