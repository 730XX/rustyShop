use super::InventoryView;
use crate::domain::product::PRODUCT_CATEGORIES;
use crate::ui::{FormField, SectionHeader};
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{ActiveTheme as _, Sizable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::*;

pub fn render_editor(view: &InventoryView, cx: &mut Context<InventoryView>) -> impl IntoElement {
    let theme = cx.theme().clone();
    let is_new = view.editing_id == Some(0);

    let mut cat_pills = h_flex().w_full().gap_1().flex_wrap();
    for (i, &cat) in PRODUCT_CATEGORIES.iter().enumerate() {
        let active = view.form.category == cat;
        let cat_s = cat.to_string();
        let b = Button::new(("form-cat", i)).xsmall().label(cat);
        let b = if active { b.primary() } else { b.secondary() };
        cat_pills = cat_pills.child(b.on_click(cx.listener(move |this, _, _, cx| {
            this.form.category = cat_s.clone();
            cx.notify();
        })));
    }

    div()
        .id("inv-editor-scroll")
        .flex_1()
        .min_h_0()
        .w_full()
        .overflow_y_scroll()
        .child(
            v_flex()
                .w_full()
                .gap_2p5()
                .child(
                    SectionHeader::new(if is_new {
                        "Nuevo Producto"
                    } else {
                        "Editar Producto"
                    })
                    .trailing(
                        Button::new("close-editor")
                            .xsmall()
                            .ghost()
                            .label("Cerrar")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.editing_id = None;
                                cx.notify();
                            })),
                    ),
                )
                .child(FormField::new(
                    "Código de barras (opcional)",
                    &view.form.barcode,
                ))
                .child(FormField::new("Nombre del producto *", &view.form.name))
                .child(FormField::new(
                    "Ruta de imagen (.png / .jpg, opcional)",
                    &view.form.image_path,
                ))
                .child(
                    v_flex()
                        .w_full()
                        .gap_1()
                        .child(
                            div()
                                .text_xs()
                                .font_semibold()
                                .text_color(theme.muted_foreground)
                                .child("Categoría"),
                        )
                        .child(cat_pills),
                )
                .child(
                    h_flex()
                        .w_full()
                        .gap_2()
                        .child(div().flex_1().child(FormField::new("Costo unit. (S/)", &view.form.cost)))
                        .child(div().flex_1().child(FormField::new("Precio unidad (S/)", &view.form.unit_price))),
                )
                .child(
                    h_flex()
                        .w_full()
                        .gap_2()
                        .child(div().flex_1().child(FormField::new("Precio paquete (S/)", &view.form.pack_price)))
                        .child(div().flex_1().child(FormField::new("Unidades x paquete", &view.form.units_per_pack))),
                )
                .child(FormField::new(
                    "Nombre del paquete (Paquete / Docena / Caja)",
                    &view.form.pack_label,
                ))
                .child(
                    h_flex()
                        .w_full()
                        .gap_2()
                        .child(div().flex_1().child(FormField::new("Stock actual (und.)", &view.form.stock)))
                        .child(div().flex_1().child(FormField::new("Stock mínimo alerta", &view.form.min_stock))),
                )
                .child(
                    h_flex()
                        .w_full()
                        .pt_2()
                        .gap_2()
                        .child(
                            div().flex_1().child(
                                Button::new("save-product")
                                    .w_full()
                                    .primary()
                                    .label("Guardar Producto")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.save_product(cx);
                                    })),
                            ),
                        )
                        .child(
                            Button::new("cancel-product")
                                .secondary()
                                .label("Cancelar")
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.editing_id = None;
                                    cx.notify();
                                })),
                        ),
                ),
        )
}

