use super::InventoryView;
use crate::domain::money::format_soles;
use crate::domain::product::StockStatus;
use crate::ui::tokens::{DANGER_COLOR, Palette, SUCCESS_COLOR, WARNING_COLOR};
use crate::ui::{Badge, EmptyState};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{Sizable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

pub fn render_table(view: &InventoryView, cx: &mut Context<InventoryView>) -> impl IntoElement {
    let p = Palette::at_zone(cx, 0.25);

    let header = h_flex()
        .w_full()
        .px_3p5()
        .py_2()
        .rounded_xl()
        .bg(p.surface)
        .border_1()
        .border_color(p.border)
        .text_xs()
        .font_semibold()
        .text_color(p.text_muted)
        .child(div().flex_1().child("PRODUCTO / CÓDIGO"))
        .child(div().w(px(110.0)).child("CATEGORÍA"))
        .child(div().w(px(80.0)).child("COSTO"))
        .child(div().w(px(90.0)).child("P. UNIDAD"))
        .child(div().w(px(130.0)).child("P. PAQUETE"))
        .child(div().w(px(145.0)).child("STOCK (UND.)"))
        .child(div().w(px(115.0)).text_right().child("ACCIONES"));

    if view.products.is_empty() {
        return v_flex()
            .flex_1()
            .min_h_0()
            .w_full()
            .gap_2()
            .child(header)
            .child(
                EmptyState::new("No hay productos")
                    .icon(IconName::Package)
                    .subtitle("Crea un producto nuevo o limpia el filtro de búsqueda."),
            )
            .into_any_element();
    }

    let mut rows = v_flex().w_full().gap_1p5();
    for (idx, prod) in view.products.iter().enumerate() {
        let pid = prod.id;
        let p_edit = prod.clone();
        let pack_step = prod.units_per_pack.max(1);
        let p_name = prod.name.clone();
        let margin = (prod.unit_price - prod.cost_price).max(0.0);

        let stock_color = match prod.stock_status() {
            StockStatus::Out => rgb(DANGER_COLOR),
            StockStatus::Low => rgb(WARNING_COLOR),
            StockStatus::Ok => rgb(SUCCESS_COLOR),
        };

        let pack_desc = if prod.has_pack() {
            format!("{} (x{})", format_soles(prod.pack_price), prod.units_per_pack)
        } else {
            "—".to_string()
        };

        let row_p = Palette::at_zone(cx, (0.20 + (idx as f32) * 0.06).min(0.85));
        let row = h_flex()
            .id(("inv-row", idx))
            .w_full()
            .px_3p5()
            .py_2p5()
            .rounded_xl()
            .bg(row_p.surface)
            .border_1()
            .border_color(row_p.border)
            .hover(move |s| s.bg(row_p.surface_hover).border_color(row_p.primary_border))
            .items_center()
            .text_sm()
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .child(
                        div()
                            .font_semibold()
                            .text_color(p.text)
                            .child(prod.name.clone()),
                    )
                    .when(!prod.barcode.is_empty(), |el| {
                        el.child(
                            div()
                                .text_xs()
                                .text_color(p.text_muted)
                                .child(prod.barcode.clone()),
                        )
                    }),
            )
            .child(
                div()
                    .w(px(110.0))
                    .child(Badge::new(prod.category.clone()).info()),
            )
            .child(
                div()
                    .w(px(80.0))
                    .text_xs()
                    .text_color(p.text_muted)
                    .child(format_soles(prod.cost_price)),
            )
            .child(
                v_flex()
                    .w(px(90.0))
                    .child(
                        div()
                            .font_semibold()
                            .text_color(p.text)
                            .child(format_soles(prod.unit_price)),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(rgb(SUCCESS_COLOR))
                            .child(format!("+{}", format_soles(margin))),
                    ),
            )
            .child(
                div()
                    .w(px(130.0))
                    .text_xs()
                    .text_color(p.text_muted)
                    .child(pack_desc),
            )
            .child(
                h_flex()
                    .w(px(145.0))
                    .items_center()
                    .gap_1()
                    .child(
                        Button::new(("stk-dec", idx))
                            .xsmall()
                            .secondary()
                            .label("-1")
                            .on_click(cx.listener(move |this, _, _, cx| {
                                let _ = this.store.read(cx).db().adjust_stock(pid, -1);
                                this.store.update(cx, |s, cx| s.notify_data_changed(cx));
                            })),
                    )
                    .child(
                        div()
                            .min_w(px(36.0))
                            .text_center()
                            .font_bold()
                            .text_color(stock_color)
                            .child(prod.stock_units.to_string()),
                    )
                    .child(
                        Button::new(("stk-inc", idx))
                            .xsmall()
                            .secondary()
                            .label(if pack_step > 1 {
                                format!("+{pack_step}")
                            } else {
                                "+1".to_string()
                            })
                            .on_click(cx.listener(move |this, _, _, cx| {
                                let _ = this.store.read(cx).db().adjust_stock(pid, pack_step);
                                this.store.update(cx, |s, cx| s.notify_data_changed(cx));
                            })),
                    ),
            )
            .child(
                h_flex()
                    .w(px(115.0))
                    .justify_end()
                    .gap_1()
                    .child(
                        Button::new(("inv-edit", idx))
                            .xsmall()
                            .secondary()
                            .label("Editar")
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.start_edit(&p_edit, window, cx);
                            })),
                    )
                    .child(
                        Button::new(("inv-del", idx))
                            .xsmall()
                            .danger()
                            .label("×")
                            .on_click(cx.listener(move |this, _, _, cx| {
                                if this.store.read(cx).db().delete_product(pid).is_ok() {
                                    this.store.update(cx, |s, cx| {
                                        s.notify_data_changed(cx);
                                        s.toast_ok(format!("Producto '{p_name}' eliminado."), cx);
                                    });
                                }
                            })),
                    ),
            );

        rows = rows.child(row);
    }

    v_flex()
        .flex_1()
        .min_h_0()
        .w_full()
        .gap_2()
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
