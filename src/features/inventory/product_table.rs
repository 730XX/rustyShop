use super::InventoryView;
use crate::domain::money::format_soles;
use crate::domain::product::StockStatus;
use crate::infra::config::UiConfig;
use crate::ui::tokens::{DANGER_COLOR, Palette, SUCCESS_COLOR, WARNING_COLOR, tint_bg};
use crate::ui::{AppIcon, Badge, ConfirmData, EmptyState};
use gpui_kit::assets::IconName;
use gpui_kit::component::{StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

pub fn render_table(view: &InventoryView, cx: &mut Context<InventoryView>) -> impl IntoElement {
    let p = Palette::at_zone(cx, 0.25);
    let cfg = UiConfig::get(cx);
    let rules = view.store.read(cx).rules.clone();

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
        .child(div().w(relative(0.30)).pr_2().child("PRODUCTO / CÓDIGO"))
        .child(div().w(relative(0.14)).px_2().text_center().child("CATEGORÍA"))
        .child(div().w(relative(0.10)).px_2().text_center().child("COSTO"))
        .child(div().w(relative(0.12)).px_2().text_center().child("P. UNIDAD"))
        .child(div().w(relative(0.12)).px_2().text_center().child("P. PAQUETE"))
        .child(div().w(relative(0.13)).px_2().text_center().child("STOCK (UND.)"))
        .child(div().w(relative(0.09)).pl_2().text_right().child("ACCIONES"));

    if view.products.is_empty() {
        return v_flex()
            .flex_1()
            .min_h_0()
            .w_full()
            .child(header)
            .child(
                div().flex_1().p_4().child(
                    EmptyState::new("No hay productos")
                        .icon(IconName::Package)
                        .subtitle("Crea un producto nuevo o limpia el filtro de búsqueda."),
                ),
            )
            .into_any_element();
    }

    let mut rows = v_flex().w_full();
    for (idx, prod) in view.products.iter().enumerate() {
        let pid = prod.id;
        let p_edit = prod.clone();
        let pack_step = prod.units_per_pack.max(1);
        let p_name = prod.name.clone();
        let margin = (prod.unit_price - prod.cost_price).max(0.0);

        let stock_color: Hsla = if !rules.low_stock_alert {
            p.text
        } else {
            match prod.stock_status() {
                StockStatus::Out => rgb(DANGER_COLOR).into(),
                StockStatus::Low => rgb(WARNING_COLOR).into(),
                StockStatus::Ok => rgb(SUCCESS_COLOR).into(),
            }
        };

        let pack_desc = if prod.has_pack() {
            format!("{} (x{})", format_soles(prod.pack_price), prod.units_per_pack)
        } else {
            "—".to_string()
        };

        let thumb = cfg.disp_show_photos.then(|| {
            if let Some(path) = prod.resolved_image_path() {
                div()
                    .size(px(if cfg.disp_compact_tables { 30.0 } else { 40.0 }))
                    .flex_shrink_0()
                    .rounded_lg()
                    .overflow_hidden()
                    .bg(rgb(0xffffff))
                    .border_1()
                    .border_color(p.border)
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(
                        img(path)
                            .size(px(if cfg.disp_compact_tables { 26.0 } else { 36.0 }))
                            .object_fit(ObjectFit::Contain),
                    )
            } else {
                div()
                    .size(px(if cfg.disp_compact_tables { 30.0 } else { 40.0 }))
                    .flex_shrink_0()
                    .rounded_lg()
                    .bg(p.surface_inset)
                    .border_1()
                    .border_color(p.border)
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(AppIcon::new(IconName::Package).size(px(16.0)).color(p.text_muted))
            }
        });

        let row = h_flex()
            .id(("inv-row", idx))
            .w_full()
            .px_4()
            .py(px(if cfg.disp_compact_tables { 5.0 } else { 10.0 }))
            .border_b_1()
            .border_color(p.border)
            .hover(move |s| s.bg(p.surface_hover))
            .items_center()
            .text_sm()
            .child(
                h_flex()
                    .w(relative(0.30))
                    .min_w_0()
                    .pr_2()
                    .items_center()
                    .gap_3()
                    .children(thumb)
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
                                    h_flex()
                                        .items_center()
                                        .gap_1()
                                        .text_xs()
                                        .text_color(p.text_muted)
                                        .child(
                                            AppIcon::new(IconName::Barcode)
                                                .size(px(11.0))
                                                .color(p.text_muted),
                                        )
                                        .child(prod.barcode.clone()),
                                )
                            }),
                    ),
            )
            .child(
                h_flex()
                    .w(relative(0.14))
                    .px_2()
                    .items_center()
                    .justify_center()
                    .child(Badge::new(prod.category.clone()).info()),
            )
            .child(
                div()
                    .w(relative(0.10))
                    .px_2()
                    .text_center()
                    .text_xs()
                    .font_medium()
                    .text_color(p.text_muted)
                    .child(format_soles(prod.cost_price)),
            )
            .child(
                v_flex()
                    .w(relative(0.12))
                    .px_2()
                    .items_center()
                    .child(
                        div()
                            .font_semibold()
                            .text_color(p.text)
                            .child(format_soles(prod.unit_price)),
                    )
                    .children(rules.show_profit.then(|| {
                        div()
                            .text_xs()
                            .text_color(rgb(SUCCESS_COLOR))
                            .child(format!("+{}", format_soles(margin)))
                    })),
            )
            .child(
                div()
                    .w(relative(0.12))
                    .px_2()
                    .text_center()
                    .text_xs()
                    .text_color(p.text_muted)
                    .child(pack_desc),
            )
            .child(
                h_flex()
                    .w(relative(0.13))
                    .px_2()
                    .items_center()
                    .justify_center()
                    .gap_1p5()
                    .child(
                        div()
                            .id(("stk-dec", idx))
                            .cursor_pointer()
                            .px_2()
                            .py_1()
                            .rounded_md()
                            .bg(p.surface_inset)
                            .border_1()
                            .border_color(p.border)
                            .hover(move |s| s.bg(p.primary_soft).border_color(p.primary_border))
                            .text_xs()
                            .font_semibold()
                            .text_color(p.text)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                let _ = this.store.read(cx).db().adjust_stock(pid, -1);
                                this.store.update(cx, |s, cx| s.notify_data_changed(cx));
                            }))
                            .child("-1"),
                    )
                    .child(
                        div()
                            .min_w(px(34.0))
                            .text_center()
                            .font_bold()
                            .text_color(stock_color)
                            .child(prod.stock_units.to_string()),
                    )
                    .child(
                        div()
                            .id(("stk-inc", idx))
                            .cursor_pointer()
                            .px_2()
                            .py_1()
                            .rounded_md()
                            .bg(p.primary_soft)
                            .border_1()
                            .border_color(p.primary_border)
                            .hover(move |s| s.border_color(p.primary))
                            .text_xs()
                            .font_semibold()
                            .text_color(p.primary)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                let _ = this.store.read(cx).db().adjust_stock(pid, pack_step);
                                this.store.update(cx, |s, cx| s.notify_data_changed(cx));
                            }))
                            .child(if pack_step > 1 {
                                format!("+{pack_step}")
                            } else {
                                "+1".to_string()
                            }),
                    ),
            )
            .child(
                h_flex()
                    .w(relative(0.09))
                    .pl_2()
                    .justify_end()
                    .gap_1p5()
                    .child(
                        div()
                            .id(("inv-edit", idx))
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
                                this.start_edit(&p_edit, window, cx);
                            }))
                            .child(AppIcon::new(IconName::Pencil).size(px(14.0)).color(p.primary)),
                    )
                    .child(
                        div()
                            .id(("inv-del", idx))
                            .cursor_pointer()
                            .size(px(30.0))
                            .rounded_lg()
                            .bg(tint_bg(rgb(DANGER_COLOR), 0.10))
                            .border_1()
                            .border_color(tint_bg(rgb(DANGER_COLOR), 0.28))
                            .hover(|s| s.bg(tint_bg(rgb(DANGER_COLOR), 0.22)))
                            .flex()
                            .items_center()
                            .justify_center()
                            .on_click(cx.listener(move |this, _, _, cx| {
                                let store = this.store.clone();
                                let name = p_name.clone();
                                let editing_match = this.editing_id == Some(pid);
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
                                                if editing_match {
                                                    inv_entity.update(cx, |v, cx| {
                                                        v.editing_id = None;
                                                        cx.notify();
                                                    });
                                                }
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
                                    .size(px(14.0))
                                    .color(rgb(DANGER_COLOR)),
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
