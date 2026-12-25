use crate::domain::money::format_soles;
use crate::domain::product::{Product, category_image_path};
use crate::ui::tokens::{DANGER_COLOR, Palette, WARNING_COLOR};
use crate::ui::AppIcon;
use gpui_kit::assets::IconName;
use gpui_kit::component::{StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::IntoElement;
use gpui_kit::*;
use std::rc::Rc;

type ClickHandler = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App) + 'static>;

/// Altura fija generosa para que el botón de paquete nunca toque el borde inferior.
pub const TILE_CARD_HEIGHT: f32 = 256.0;

/// Calcula la distancia radial normalizada (0.0..=1.0) desde el botón de tema (arriba derecha)
/// para una tarjeta en la grilla de 4 columnas.
pub fn grid_radial_dist(idx: usize) -> f32 {
    let row = idx / 4;
    let col = idx % 4;
    let dx = 0.08 + (3usize.saturating_sub(col) as f32) * 0.14;
    let dy = (row as f32 * 0.16).min(0.65);
    (dx * dx + dy * dy).sqrt().clamp(0.08, 0.82)
}

pub fn category_icon(category: &str) -> IconName {
    match category {
        "Dulces" => IconName::Sparkles,
        "Gaseosas" => IconName::ShoppingBag,
        "Tecnopor" => IconName::Box,
        "Manualidades" => IconName::Pencil,
        "Snacks" => IconName::Tag,
        "Útiles" => IconName::Layers,
        _ => IconName::Package,
    }
}

/// Tarjeta limpia de categoría con las MISMAS dimensiones que `ProductTileCard`.
#[derive(IntoElement)]
pub struct CategoryTileCard {
    idx: usize,
    width: f32,
    name: SharedString,
    count: usize,
    on_select: Option<ClickHandler>,
}

impl CategoryTileCard {
    pub fn new(idx: usize, width: f32, name: impl Into<SharedString>, count: usize) -> Self {
        Self {
            idx,
            width,
            name: name.into(),
            count,
            on_select: None,
        }
    }

    pub fn on_select(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_select = Some(Rc::new(handler));
        self
    }
}

impl RenderOnce for CategoryTileCard {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = Palette::at_zone(cx, grid_radial_dist(self.idx));
        let icon = category_icon(&self.name);
        let img_box = if let Some(path) = category_image_path(&self.name) {
            div()
                .size(px(80.0))
                .flex_shrink_0()
                .rounded_lg()
                .overflow_hidden()
                .bg(rgb(0xffffff))
                .border_1()
                .border_color(p.border)
                .flex()
                .items_center()
                .justify_center()
                .child(img(path).size(px(72.0)).object_fit(ObjectFit::Contain))
        } else {
            div()
                .size(px(80.0))
                .flex_shrink_0()
                .rounded_lg()
                .bg(p.surface_inset)
                .flex()
                .items_center()
                .justify_center()
                .child(AppIcon::new(icon).size(px(26.0)).color(p.text_muted))
        };

        let mut card = v_flex()
            .id(("cat-tile", self.idx))
            .w(px(self.width))
            .h(px(TILE_CARD_HEIGHT))
            .flex_shrink_0()
            .cursor_pointer()
            .p_3p5()
            .rounded_xl()
            .bg(p.surface)
            .border_1()
            .border_b_2()
            .border_color(p.primary_border)
            .shadow_sm()
            .hover(move |s| s.bg(p.primary_soft).border_color(p.primary).shadow_md())
            .items_center()
            .justify_center()
            .gap_3()
            .child(img_box)
            .child(
                v_flex()
                    .items_center()
                    .gap_1()
                    .child(
                        div()
                            .text_sm()
                            .font_semibold()
                            .text_color(p.text)
                            .child(self.name),
                    )
                    .child(
                        div()
                            .px_2p5()
                            .py_0p5()
                            .rounded_full()
                            .bg(p.primary_soft)
                            .text_xs()
                            .font_medium()
                            .text_color(p.primary)
                            .child(format!("{} prod.", self.count)),
                    ),
            );

        if let Some(h) = self.on_select {
            card = card.on_click(move |ev, w, cx| h(ev, w, cx));
        }

        card
    }
}

/// Tarjeta limpia de producto con altura fija (`TILE_CARD_HEIGHT`) y slot reservado
/// para paquete, garantizando alineación exacta aunque no tenga precio por paquete.
#[derive(IntoElement)]
pub struct ProductTileCard {
    idx: usize,
    width: f32,
    product: Product,
    on_add_unit: Option<ClickHandler>,
    on_add_pack: Option<ClickHandler>,
}

impl ProductTileCard {
    pub fn new(idx: usize, width: f32, product: Product) -> Self {
        Self {
            idx,
            width,
            product,
            on_add_unit: None,
            on_add_pack: None,
        }
    }

    pub fn on_add_unit(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_add_unit = Some(Rc::new(handler));
        self
    }

    pub fn on_add_pack(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_add_pack = Some(Rc::new(handler));
        self
    }
}

impl RenderOnce for ProductTileCard {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = Palette::at_zone(cx, grid_radial_dist(self.idx));
        let product = self.product;
        let icon = category_icon(&product.category);

        let stock_text_color: Hsla = if product.stock_units <= 0 {
            rgb(DANGER_COLOR).into()
        } else if product.is_low_stock() {
            rgb(WARNING_COLOR).into()
        } else {
            p.text_muted
        };

        let img_box = if let Some(path) = product.resolved_image_path() {
            div()
                .size(px(72.0))
                .flex_shrink_0()
                .rounded_lg()
                .overflow_hidden()
                .bg(rgb(0xffffff))
                .border_1()
                .border_color(p.border)
                .flex()
                .items_center()
                .justify_center()
                .child(img(path).size(px(66.0)).object_fit(ObjectFit::Contain))
        } else {
            div()
                .size(px(72.0))
                .flex_shrink_0()
                .rounded_lg()
                .bg(p.surface_inset)
                .flex()
                .items_center()
                .justify_center()
                .child(AppIcon::new(icon).size(px(24.0)).color(p.text_muted))
        };

        let mut add_btn = h_flex()
            .id(("add-unit", self.idx))
            .w_full()
            .h(px(28.0))
            .cursor_pointer()
            .rounded_full()
            .bg(p.primary)
            .hover(move |s| s.bg(p.primary_hover))
            .active(move |s| s.bg(p.primary_active))
            .items_center()
            .justify_center()
            .child(
                div()
                    .text_xs()
                    .font_bold()
                    .text_color(rgb(0xffffff))
                    .child("AGREGAR"),
            );
        if let Some(h) = self.on_add_unit {
            add_btn = add_btn.on_click(move |ev, w, cx| h(ev, w, cx));
        }

        // Slot de altura fija (24px) para paquete: evita que cards sin paquete cambien de altura
        let pack_slot = if product.has_pack() {
            let mut b = h_flex()
                .id(("add-pack", self.idx))
                .w_full()
                .h(px(24.0))
                .cursor_pointer()
                .rounded_full()
                .bg(p.primary_soft)
                .border_1()
                .border_color(p.primary_border)
                .hover(move |s| s.border_color(p.primary))
                .items_center()
                .justify_center()
                .child(
                    div()
                        .text_xs()
                        .font_medium()
                        .text_color(p.primary)
                        .child(format!(
                            "+ {} x{} · {}",
                            product.pack_label,
                            product.units_per_pack,
                            format_soles(product.pack_price)
                        )),
                );
            if let Some(h) = self.on_add_pack {
                b = b.on_click(move |ev, w, cx| h(ev, w, cx));
            }
            b.into_any_element()
        } else {
            h_flex()
                .w_full()
                .h(px(24.0))
                .items_center()
                .justify_center()
                .child(
                    div()
                        .text_xs()
                        .text_color(p.text_muted)
                        .child("Solo por unidad"),
                )
                .into_any_element()
        };

        v_flex()
            .id(("prod-tile", self.idx))
            .w(px(self.width))
            .h(px(TILE_CARD_HEIGHT))
            .flex_shrink_0()
            .p_3p5()
            .rounded_xl()
            .bg(p.surface)
            .border_1()
            .border_color(p.primary_border)
            .shadow_sm()
            .hover(move |s| s.border_color(p.primary).shadow_md())
            .items_center()
            .justify_between()
            .child(
                v_flex()
                    .w_full()
                    .items_center()
                    .gap_1p5()
                    .child(
                        h_flex().w_full().justify_end().child(
                            div()
                                .text_xs()
                                .font_medium()
                                .text_color(stock_text_color)
                                .child(format!("Stock: {}", product.stock_units)),
                        ),
                    )
                    .child(img_box)
                    .child(
                        div()
                            .w_full()
                            .h(px(30.0))
                            .overflow_hidden()
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_center()
                            .text_xs()
                            .font_semibold()
                            .text_color(p.text)
                            .child(product.name.clone()),
                    )
                    .child(
                        div()
                            .text_sm()
                            .font_bold()
                            .text_color(p.text)
                            .child(format_soles(product.unit_price)),
                    ),
            )
            .child(
                v_flex()
                    .w_full()
                    .gap_1()
                    .child(add_btn)
                    .child(pack_slot),
            )
    }
}
