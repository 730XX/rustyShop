use super::InventoryView;
use crate::domain::money::{format_soles, parse_money};
use crate::domain::product::default_image_for_product;
use crate::ui::tokens::{DANGER_COLOR, Palette, SUCCESS_COLOR, tint_bg};
use crate::ui::{AppIcon, FormField, SectionHeader};
use gpui_kit::assets::IconName;
use gpui_kit::component::input::Input;
use gpui_kit::component::{StyledExt as _, h_flex, v_flex};
use gpui_kit::*;
use std::path::PathBuf;

pub fn render_editor(view: &InventoryView, cx: &mut Context<InventoryView>) -> impl IntoElement {
    let p = Palette::at_zone(cx, 0.20);
    let is_new = view.editing_id == Some(0);

    let typed_img = view.form.image_path.read(cx).value().trim().to_string();
    let has_custom_img = !typed_img.is_empty();
    let typed_name = view.form.name.read(cx).value().trim().to_string();
    let preview_candidate = if has_custom_img {
        typed_img
    } else {
        default_image_for_product(&typed_name, &view.form.category).to_string()
    };
    let preview_path = {
        let pb = PathBuf::from(&preview_candidate);
        pb.exists().then_some(pb)
    };

    let cost_val = parse_money(&view.form.cost.read(cx).value());
    let unit_val = parse_money(&view.form.unit_price.read(cx).value());
    let margin = (unit_val - cost_val).max(0.0);

    let mut cat_pills = h_flex().w_full().gap_1p5().flex_wrap();
    for (i, cat_rec) in view.categories.iter().enumerate() {
        let cat = cat_rec.name.as_str();
        let active = view.form.category == cat;
        let cat_s = cat.to_string();
        cat_pills = cat_pills.child(
            div()
                .id(("form-cat", i))
                .cursor_pointer()
                .px_2p5()
                .py_1()
                .rounded_full()
                .bg(if active { p.primary } else { p.surface_inset })
                .border_1()
                .border_color(if active { p.primary } else { p.border })
                .text_xs()
                .font_semibold()
                .text_color(if active { rgb(0xffffff).into() } else { p.text_muted })
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.form.category = cat_s.clone();
                    cx.notify();
                }))
                .child(cat_rec.name.clone()),
        );
    }

    let img_preview = h_flex()
        .w_full()
        .p_3()
        .rounded_xl()
        .bg(p.surface_inset)
        .border_1()
        .border_color(p.border)
        .items_center()
        .gap_3()
        .child(if let Some(path) = preview_path {
            div()
                .size(px(64.0))
                .flex_shrink_0()
                .rounded_lg()
                .overflow_hidden()
                .bg(rgb(0xffffff))
                .border_1()
                .border_color(p.border)
                .flex()
                .items_center()
                .justify_center()
                .child(img(path).size(px(58.0)).object_fit(ObjectFit::Contain))
        } else {
            div()
                .size(px(64.0))
                .flex_shrink_0()
                .rounded_lg()
                .bg(p.surface)
                .border_1()
                .border_color(p.border)
                .flex()
                .items_center()
                .justify_center()
                .child(AppIcon::new(IconName::Package).size(px(24.0)).color(p.text_muted))
        })
        .child(
            v_flex()
                .flex_1()
                .gap_1p5()
                .child(
                    div()
                        .text_xs()
                        .font_semibold()
                        .text_color(p.text)
                        .child("Foto del producto"),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(p.text_muted)
                        .child(if has_custom_img {
                            "Imagen personalizada cargada"
                        } else {
                            "Imagen automática por categoría"
                        }),
                )
                .child(
                    h_flex()
                        .gap_1p5()
                        .child(
                            h_flex()
                                .id("pick-image-btn")
                                .flex_1()
                                .cursor_pointer()
                                .px_3()
                                .py_1p5()
                                .rounded_lg()
                                .bg(p.primary_soft)
                                .border_1()
                                .border_color(p.primary_border)
                                .hover(move |s| s.border_color(p.primary))
                                .items_center()
                                .justify_center()
                                .gap_1p5()
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.pick_product_image(window, cx);
                                }))
                                .child(AppIcon::new(IconName::Search).size(px(13.0)).color(p.primary))
                                .child(
                                    div()
                                        .text_xs()
                                        .font_semibold()
                                        .text_color(p.primary)
                                        .child("Elegir imagen..."),
                                ),
                        )
                        .children(has_custom_img.then(|| {
                            div()
                                .id("clear-image-btn")
                                .cursor_pointer()
                                .px_2()
                                .py_1p5()
                                .rounded_lg()
                                .bg(p.surface)
                                .border_1()
                                .border_color(p.border)
                                .hover(move |s| s.bg(p.surface_hover))
                                .text_xs()
                                .text_color(p.text_muted)
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.form
                                        .image_path
                                        .update(cx, |s, cx| s.set_value("", window, cx));
                                    cx.notify();
                                }))
                                .child("Quitar")
                        })),
                ),
        );

    div()
        .id("inv-editor-scroll")
        .flex_1()
        .min_h_0()
        .w_full()
        .overflow_y_scroll()
        .pr_1()
        .child(
            v_flex()
                .w_full()
                .gap_3()
                .child(
                    SectionHeader::new(if is_new {
                        "Nuevo Producto"
                    } else {
                        "Editar Producto"
                    })
                    .icon(IconName::Pencil)
                    .trailing(
                        div()
                            .id("close-editor")
                            .cursor_pointer()
                            .p_1()
                            .rounded_md()
                            .hover(move |s| s.bg(p.surface_inset))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.close_editor_animated(cx);
                            }))
                            .child(AppIcon::new(IconName::X).size(px(15.0)).color(p.text_muted)),
                    ),
                )
                .child(img_preview)
                .child(FormField::new(
                    "Código de barras (opcional)",
                    &view.form.barcode,
                ))
                .child(FormField::new("Nombre del producto *", &view.form.name))
                .child(
                    v_flex()
                        .w_full()
                        .gap_1p5()
                        .child(
                            div()
                                .text_xs()
                                .font_semibold()
                                .text_color(p.text_muted)
                                .child("Categoría"),
                        )
                        .child(cat_pills),
                )
                .child(
                    h_flex()
                        .w_full()
                        .gap_2()
                        .child(div().flex_1().child(FormField::new("Costo unit. (S/)", &view.form.cost)))
                        .child(
                            div()
                                .flex_1()
                                .child(FormField::new("Precio unidad (S/)", &view.form.unit_price)),
                        ),
                )
                .child(
                    h_flex()
                        .w_full()
                        .px_3()
                        .py_1p5()
                        .rounded_lg()
                        .bg(tint_bg(rgb(SUCCESS_COLOR), 0.10))
                        .border_1()
                        .border_color(tint_bg(rgb(SUCCESS_COLOR), 0.25))
                        .justify_between()
                        .text_xs()
                        .child(
                            div()
                                .text_color(p.text_muted)
                                .child("Ganancia estimada por unidad:"),
                        )
                        .child(
                            div()
                                .font_bold()
                                .text_color(rgb(SUCCESS_COLOR))
                                .child(format!("+{}", format_soles(margin))),
                        ),
                )
                // Bloque dinámico de Múltiples Presentaciones / Paquetes
                .child({
                    let mut pres_list = v_flex().w_full().gap_1p5();
                    for (idx, pres) in view.form.presentations.iter().enumerate() {
                        pres_list = pres_list.child(
                            h_flex()
                                .id(("form-pres-row", idx))
                                .w_full()
                                .px_2p5()
                                .py_1p5()
                                .rounded_lg()
                                .bg(p.surface_inset)
                                .border_1()
                                .border_color(p.border)
                                .items_center()
                                .justify_between()
                                .text_xs()
                                .child(
                                    h_flex()
                                        .items_center()
                                        .gap_1p5()
                                        .child(
                                            div()
                                                .font_semibold()
                                                .text_color(p.text)
                                                .child(pres.label.clone()),
                                        )
                                        .child(
                                            div()
                                                .text_color(p.text_muted)
                                                .child(format!("(x{} und.)", pres.units_per_pack)),
                                        ),
                                )
                                .child(
                                    h_flex()
                                        .items_center()
                                        .gap_2()
                                        .child(
                                            div()
                                                .font_bold()
                                                .text_color(p.primary)
                                                .child(format_soles(pres.price)),
                                        )
                                        .child(
                                            div()
                                                .id(("form-pres-del", idx))
                                                .cursor_pointer()
                                                .p_0p5()
                                                .rounded_md()
                                                .hover(|s| s.bg(tint_bg(rgb(DANGER_COLOR), 0.14)))
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    this.remove_presentation_from_form(idx, cx);
                                                }))
                                                .child(
                                                    AppIcon::new(IconName::Trash)
                                                        .size(px(12.0))
                                                        .color(rgb(DANGER_COLOR)),
                                                ),
                                        ),
                                ),
                        );
                    }

                    v_flex()
                        .w_full()
                        .p_3()
                        .rounded_xl()
                        .bg(p.surface_inset)
                        .border_1()
                        .border_color(p.border)
                        .gap_2()
                        .child(
                            div()
                                .text_xs()
                                .font_bold()
                                .text_color(p.text)
                                .child(format!(
                                    "Presentaciones / Combos ({})",
                                    view.form.presentations.len()
                                )),
                        )
                        .child(pres_list)
                        .child(
                            h_flex()
                                .w_full()
                                .gap_1p5()
                                .child(div().flex_1().child(Input::new(&view.form.pack_label)))
                                .child(div().w(px(62.0)).child(Input::new(&view.form.units_per_pack)))
                                .child(div().w(px(74.0)).child(Input::new(&view.form.pack_price)))
                                .child(
                                    div()
                                        .id("form-add-pres-btn")
                                        .cursor_pointer()
                                        .size(px(32.0))
                                        .flex_shrink_0()
                                        .rounded_lg()
                                        .bg(p.primary)
                                        .hover(move |s| s.bg(p.primary_hover))
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .on_click(cx.listener(|this, _, window, cx| {
                                            this.add_presentation_to_form(window, cx);
                                        }))
                                        .child(
                                            AppIcon::new(IconName::Plus)
                                                .size(px(14.0))
                                                .color(rgb(0xffffff)),
                                        ),
                                ),
                        )
                })
                .child(
                    h_flex()
                        .w_full()
                        .gap_2()
                        .child(
                            div()
                                .flex_1()
                                .child(FormField::new("Stock actual (und.)", &view.form.stock)),
                        )
                        .child(
                            div()
                                .flex_1()
                                .child(FormField::new("Stock mínimo alerta", &view.form.min_stock)),
                        ),
                )
                .child(
                    h_flex()
                        .w_full()
                        .pt_2()
                        .gap_2()
                        .child(
                            h_flex()
                                .id("save-product")
                                .flex_1()
                                .h(px(38.0))
                                .cursor_pointer()
                                .rounded_xl()
                                .bg(p.primary)
                                .hover(move |s| s.bg(p.primary_hover))
                                .active(move |s| s.bg(p.primary_active))
                                .items_center()
                                .justify_center()
                                .gap_1p5()
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.save_product(cx);
                                }))
                                .child(
                                    AppIcon::new(IconName::Check)
                                        .size(px(15.0))
                                        .color(rgb(0xffffff)),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .font_bold()
                                        .text_color(rgb(0xffffff))
                                        .child("Guardar Producto"),
                                ),
                        )
                        .child(
                            h_flex()
                                .id("cancel-product")
                                .h(px(38.0))
                                .px_4()
                                .cursor_pointer()
                                .rounded_xl()
                                .bg(p.surface_inset)
                                .border_1()
                                .border_color(p.border)
                                .hover(move |s| s.bg(p.surface_hover))
                                .items_center()
                                .justify_center()
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.close_editor_animated(cx);
                                }))
                                .child(
                                    div()
                                        .text_xs()
                                        .font_semibold()
                                        .text_color(p.text)
                                        .child("Cancelar"),
                                ),
                        ),
                ),
        )
}
