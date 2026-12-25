use crate::domain::money::format_soles;
use crate::domain::product::{Product, category_image_path};
use crate::ui::tokens::{DANGER_COLOR, Palette, WARNING_COLOR};
use crate::ui::AppIcon;
use gpui_kit::assets::IconName;
use gpui_kit::component::{ActiveTheme as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::IntoElement;
use gpui_kit::*;
use std::rc::Rc;

type ClickHandler = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App) + 'static>;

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

/// Tarjeta limpia de categoría con imagen real de estudio y borde azul inferior.
#[derive(IntoElement)]
pub struct CategoryTileCard {
    idx: usize,
    name: SharedString,
    count: usize,
    on_select: Option<ClickHandler>,
}

impl CategoryTileCard {
    pub fn new(idx: usize, name: impl Into<SharedString>, count: usize) -> Self {
        Self {
            idx,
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
        let p = Palette::from_theme(cx.theme());
        let icon = category_icon(&self.name);
        let img_box = if let Some(path) = category_image_path(&self.name) {
            div()
                .size(px(82.0))
                .rounded_lg()
                .overflow_hidden()
                .bg(rgb(0xffffff))
                .border_1()
                .border_color(p.border)
                .flex()
                .items_center()
                .justify_center()
                .child(img(path).size(px(76.0)).object_fit(ObjectFit::Contain))
        } else {
            div()
                .size(px(82.0))
                .rounded_lg()
                .bg(p.surface_inset)
                .flex()
                .items_center()
                .justify_center()
                .child(AppIcon::new(icon).size(px(28.0)).color(p.text_muted))
        };

        let mut card = v_flex()
            .id(("cat-tile", self.idx))
            .flex_1()
            .min_w_0()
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
            .gap_2p5()
            .child(img_box)
            .child(
                v_flex()
                    .items_center()
                    .gap_0p5()
                    .child(
                        div()
                            .text_sm()
                            .font_semibold()
                            .text_color(p.text)
                            .child(self.name),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(p.text_muted)
                            .child(format!("{} prod.", self.count)),
                    ),
            );

        if let Some(h) = self.on_select {
            card = card.on_click(move |ev, w, cx| h(ev, w, cx));
        }

        card
    }
}

/// Tarjeta limpia de producto en grilla con foto real, precio centrado y botón pill AGREGAR.
#[derive(IntoElement)]
pub struct ProductTileCard {
    idx: usize,
    product: Product,
    on_add_unit: Option<ClickHandler>,
    on_add_pack: Option<ClickHandler>,
}

impl ProductTileCard {
    pub fn new(idx: usize, product: Product) -> Self {
        Self {
            idx,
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
        let p = Palette::from_theme(cx.theme());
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
                .size(px(86.0))
                .rounded_lg()
                .overflow_hidden()
                .bg(rgb(0xffffff))
                .border_1()
                .border_color(p.border)
                .flex()
                .items_center()
                .justify_center()
                .child(img(path).size(px(80.0)).object_fit(ObjectFit::Contain))
        } else {
            div()
                .size(px(86.0))
                .rounded_lg()
                .bg(p.surface_inset)
                .flex()
                .items_center()
                .justify_center()
                .child(AppIcon::new(icon).size(px(26.0)).color(p.text_muted))
        };

        let mut add_btn = h_flex()
            .id(("add-unit", self.idx))
            .w_full()
            .h(px(30.0))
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

        let pack_btn = if product.has_pack() {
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
            Some(b)
        } else {
            None
        };

        v_flex()
            .id(("prod-tile", self.idx))
            .flex_1()
            .min_w_0()
            .p_3()
            .rounded_xl()
            .bg(p.surface)
            .border_1()
            .border_color(p.primary_border)
            .shadow_sm()
            .hover(move |s| s.border_color(p.primary).shadow_md())
            .items_center()
            .justify_between()
            .gap_2()
            .child(
                v_flex()
                    .w_full()
                    .items_center()
                    .gap_2()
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
                    .gap_1p5()
                    .child(add_btn)
                    .children(pack_btn),
            )
    }
}
