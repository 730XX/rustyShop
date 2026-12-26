use crate::domain::money::format_soles;
use crate::domain::product::{Product, category_image_path};
use crate::infra::config::UiConfig;
use crate::ui::tokens::{
    DANGER_COLOR, FONT_HEADING, Palette, ThemeMotion, WARNING_COLOR,
};
use crate::ui::{AppIcon, TourHighlight, TourTarget};
use gpui_kit::assets::IconName;
use gpui_kit::component::{StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::{FluentBuilder as _, IntoElement};
use gpui_kit::*;
use std::rc::Rc;
use std::time::Duration;

type ClickHandler = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App) + 'static>;

/// Altura de tarjetas con foto activada (compartida por Categoría y Producto).
pub const PHOTO_TILE_HEIGHT: f32 = 216.0;
/// Altura compacta cuando "Mostrar fotos" está desactivado (estilo POS clásico).
pub const COMPACT_TILE_HEIGHT: f32 = 112.0;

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
        "Manualidades" => IconName::Palette,
        "Snacks" => IconName::Cookie,
        "Útiles" => IconName::BookOpen,
        _ => IconName::Tag,
    }
}

/// Tarjeta de categoría:
/// - Con fotos: imagen centrada + nombre + badge de productos.
/// - Sin fotos: tarjeta compacta con nombre centrado, `N prod.` abajo-derecha y borde inferior de acento.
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
        let p = Palette::at_zone(cx, grid_radial_dist(self.idx));
        let sc = ThemeMotion::current_scale(cx);
        let show_photos = UiConfig::get(cx).disp_show_photos;
        let tour_glow = self.idx == 0 && TourHighlight::is(cx, TourTarget::FirstCategory);

        if !show_photos {
            let mut card = v_flex()
                .id(("cat-tile", self.idx))
                .relative()
                .w_full()
                .h(px(COMPACT_TILE_HEIGHT * sc))
                .flex_shrink_0()
                .cursor_pointer()
                .rounded_xl()
                .overflow_hidden()
                .bg(p.surface)
                .border_1()
                .border_color(p.border)
                .border_b_4()
                .border_color(p.primary)
                .shadow_sm()
                .hover(move |s| s.bg(p.surface_hover).shadow_md())
                .px_3()
                .pt_3()
                .pb_2()
                .justify_between()
                .child(
                    div()
                        .flex_1()
                        .w_full()
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_center()
                        .font_family(FONT_HEADING)
                        .text_sm()
                        .font_bold()
                        .text_color(p.text)
                        .child(self.name),
                )
                .child(
                    h_flex().w_full().justify_end().child(
                        div()
                            .text_xs()
                            .font_medium()
                            .text_color(p.text_muted)
                            .child(format!("{} prod.", self.count)),
                    ),
                )
                .when(tour_glow, |this| {
                    let primary = p.primary;
                    this.child(
                        div()
                            .absolute()
                            .inset_0()
                            .rounded_xl()
                            .border_2()
                            .with_animation(
                                "tour-glow-cat-compact",
                                Animation::new(Duration::from_millis(950)).repeat(),
                                move |el, delta| {
                                    let wave = (delta * std::f32::consts::TAU).sin() * 0.5 + 0.5;
                                    el.bg(primary.opacity(0.08 + 0.14 * wave))
                                        .border_color(primary.opacity(0.55 + 0.45 * wave))
                                },
                            ),
                    )
                });

            if let Some(h) = self.on_select {
                card = card.on_click(move |ev, w, cx| h(ev, w, cx));
            }
            return card;
        }

        let icon = category_icon(&self.name);
        let img_box = if let Some(path) = category_image_path(&self.name) {
            div()
                .size(px(64.0 * sc))
                .flex_shrink_0()
                .rounded_lg()
                .overflow_hidden()
                .bg(rgb(0xffffff))
                .border_1()
                .border_color(p.border)
                .flex()
                .items_center()
                .justify_center()
                .child(img(path).size(px(58.0 * sc)).object_fit(ObjectFit::Contain))
        } else {
            div()
                .size(px(64.0 * sc))
                .flex_shrink_0()
                .rounded_lg()
                .bg(p.surface_inset)
                .flex()
                .items_center()
                .justify_center()
                .child(AppIcon::new(icon).size(px(22.0 * sc)).color(p.text_muted))
        };

        let mut card = v_flex()
            .id(("cat-tile", self.idx))
            .relative()
            .w_full()
            .h(px(PHOTO_TILE_HEIGHT * sc))
            .flex_shrink_0()
            .cursor_pointer()
            .p_3p5()
            .rounded_xl()
            .bg(p.surface)
            .border_1()
            .border_color(if tour_glow { p.primary } else { p.border })
            .shadow_sm()
            .hover(move |s| {
                s.bg(p.primary_soft)
                    .border_color(p.primary)
                    .shadow_md()
            })
            .items_center()
            .justify_center()
            .gap_2p5()
            .child(img_box)
            .child(
                div()
                    .font_family(FONT_HEADING)
                    .text_sm()
                    .font_semibold()
                    .text_color(p.text)
                    .text_center()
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
            )
            .when(tour_glow, |this| {
                let primary = p.primary;
                this.child(
                    div()
                        .absolute()
                        .inset_0()
                        .rounded_xl()
                        .border_2()
                        .with_animation(
                            "tour-glow-cat-photo",
                            Animation::new(Duration::from_millis(950)).repeat(),
                            move |el, delta| {
                                let wave = (delta * std::f32::consts::TAU).sin() * 0.5 + 0.5;
                                el.bg(primary.opacity(0.08 + 0.14 * wave))
                                    .border_color(primary.opacity(0.55 + 0.45 * wave))
                            },
                        ),
                )
            });

        if let Some(h) = self.on_select {
            card = card.on_click(move |ev, w, cx| h(ev, w, cx));
        }
        card
    }
}

/// Tarjeta de producto (clic en CUALQUIER parte de la card agrega al carrito):
/// - Sin fotos: tarjeta compacta (nombre centrado arriba + franja inferior azul con el precio).
/// - Con fotos: stock, miniatura, nombre y franja inferior con precio.
#[derive(IntoElement)]
pub struct ProductTileCard {
    idx: usize,
    product: Product,
    on_add_unit: Option<ClickHandler>,
    on_open_presentations: Option<ClickHandler>,
}

impl ProductTileCard {
    pub fn new(idx: usize, product: Product) -> Self {
        Self {
            idx,
            product,
            on_add_unit: None,
            on_open_presentations: None,
        }
    }

    pub fn on_add_unit(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_add_unit = Some(Rc::new(handler));
        self
    }

    pub fn on_open_presentations(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_open_presentations = Some(Rc::new(handler));
        self
    }
}

impl RenderOnce for ProductTileCard {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = Palette::at_zone(cx, grid_radial_dist(self.idx));
        let sc = ThemeMotion::current_scale(cx);
        let show_photos = UiConfig::get(cx).disp_show_photos;
        let tour_glow = self.idx == 0 && TourHighlight::is(cx, TourTarget::FirstProduct);
        let product = self.product;
        let pres_count = product.presentations.len();

        // Botón compacto "+" arriba-izquierda cuando el producto tiene múltiples presentaciones
        let pres_btn = (pres_count > 0).then(|| {
            let mut b = h_flex()
                .id(("prod-pres-btn", self.idx))
                .cursor_pointer()
                .px_1p5()
                .h(px(22.0 * sc))
                .rounded_md()
                .bg(p.primary_soft)
                .border_1()
                .border_color(p.primary_border)
                .hover(move |s| s.bg(p.primary).border_color(p.primary))
                .items_center()
                .justify_center()
                .gap_0p5()
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .child(AppIcon::new(IconName::Plus).size(px(11.0 * sc)).color(p.primary))
                .child(
                    div()
                        .text_xs()
                        .font_bold()
                        .text_color(p.primary)
                        .child(format!("{pres_count}")),
                );
            if let Some(h) = self.on_open_presentations.clone() {
                b = b.on_click(move |ev, w, cx| {
                    cx.stop_propagation();
                    h(ev, w, cx);
                });
            }
            b
        });

        // ─── Modo SIN FOTOS: tarjeta compacta (nombre + franja inferior con precio) ───
        if !show_photos {
            let mut card = v_flex()
                .id(("prod-tile", self.idx))
                .relative()
                .w_full()
                .h(px(COMPACT_TILE_HEIGHT * sc))
                .flex_shrink_0()
                .cursor_pointer()
                .rounded_xl()
                .overflow_hidden()
                .bg(p.surface)
                .border_1()
                .border_color(p.border)
                .shadow_sm()
                .hover(move |s| s.border_color(p.primary).shadow_md())
                .active(move |s| s.bg(p.primary_soft))
                .child(
                    div()
                        .flex_1()
                        .w_full()
                        .px_2p5()
                        .py_2()
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_center()
                        .overflow_hidden()
                        .text_xs()
                        .font_semibold()
                        .text_color(p.text)
                        .child(product.name),
                )
                .child(
                    h_flex()
                        .w_full()
                        .h(px(36.0 * sc))
                        .rounded_b_xl()
                        .bg(p.primary)
                        .items_center()
                        .justify_center()
                        .font_family(FONT_HEADING)
                        .text_sm()
                        .font_bold()
                        .text_color(rgb(0xffffff))
                        .child(format_soles(product.unit_price)),
                )
                .children(pres_btn.map(|b| div().absolute().top(px(6.0)).left(px(6.0)).child(b)))
                .when(tour_glow, |this| {
                    let primary = p.primary;
                    this.child(
                        div()
                            .absolute()
                            .inset_0()
                            .rounded_xl()
                            .border_2()
                            .with_animation(
                                "tour-glow-prod-compact",
                                Animation::new(Duration::from_millis(950)).repeat(),
                                move |el, delta| {
                                    let wave = (delta * std::f32::consts::TAU).sin() * 0.5 + 0.5;
                                    el.bg(primary.opacity(0.08 + 0.14 * wave))
                                        .border_color(primary.opacity(0.55 + 0.45 * wave))
                                },
                            ),
                    )
                });

            if let Some(h) = self.on_add_unit {
                card = card.on_click(move |ev, w, cx| h(ev, w, cx));
            }
            return card;
        }

        // ─── Modo CON FOTOS: clic en toda la card agrega al carrito ──────────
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
                .size(px(64.0 * sc))
                .flex_shrink_0()
                .rounded_lg()
                .overflow_hidden()
                .bg(rgb(0xffffff))
                .border_1()
                .border_color(p.border)
                .flex()
                .items_center()
                .justify_center()
                .child(img(path).size(px(58.0 * sc)).object_fit(ObjectFit::Contain))
        } else {
            div()
                .size(px(64.0 * sc))
                .flex_shrink_0()
                .rounded_lg()
                .bg(p.surface_inset)
                .flex()
                .items_center()
                .justify_center()
                .child(AppIcon::new(icon).size(px(22.0 * sc)).color(p.text_muted))
        };

        let mut card = v_flex()
            .id(("prod-tile", self.idx))
            .relative()
            .w_full()
            .h(px(PHOTO_TILE_HEIGHT * sc))
            .flex_shrink_0()
            .cursor_pointer()
            .rounded_xl()
            .overflow_hidden()
            .bg(p.surface)
            .border_1()
            .border_color(if tour_glow { p.primary } else { p.primary_border })
            .shadow_sm()
            .hover(move |s| s.border_color(p.primary).shadow_md())
            .active(move |s| s.bg(p.primary_soft))
            .justify_between()
            .child(
                v_flex()
                    .flex_1()
                    .w_full()
                    .px_3()
                    .pt_2p5()
                    .pb_2()
                    .items_center()
                    .justify_between()
                    .child(
                        h_flex()
                            .w_full()
                            .items_center()
                            .justify_between()
                            .child(div().children(pres_btn))
                            .child(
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
                            .h(px(30.0 * sc))
                            .overflow_hidden()
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_center()
                            .text_xs()
                            .font_semibold()
                            .text_color(p.text)
                            .child(product.name),
                    ),
            )
            .child(
                h_flex()
                    .w_full()
                    .h(px(36.0 * sc))
                    .rounded_b_xl()
                    .bg(p.primary)
                    .items_center()
                    .justify_center()
                    .font_family(FONT_HEADING)
                    .text_sm()
                    .font_bold()
                    .text_color(rgb(0xffffff))
                    .child(format_soles(product.unit_price)),
            )
            .when(tour_glow, |this| {
                let primary = p.primary;
                this.child(
                    div()
                        .absolute()
                        .inset_0()
                        .rounded_xl()
                        .border_2()
                        .with_animation(
                            "tour-glow-prod-photo",
                            Animation::new(Duration::from_millis(950)).repeat(),
                            move |el, delta| {
                                let wave = (delta * std::f32::consts::TAU).sin() * 0.5 + 0.5;
                                el.bg(primary.opacity(0.08 + 0.14 * wave))
                                    .border_color(primary.opacity(0.55 + 0.45 * wave))
                            },
                        ),
                )
            });

        if let Some(h) = self.on_add_unit {
            card = card.on_click(move |ev, w, cx| h(ev, w, cx));
        }
        card
    }
}
