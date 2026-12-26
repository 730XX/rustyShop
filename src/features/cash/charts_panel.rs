use super::CashView;
use crate::domain::money::format_soles;
use crate::ui::tokens::{FONT_HEADING, Palette};
use crate::ui::{AppIcon, Badge, EmptyState};
use gpui_kit::assets::IconName;
use gpui_kit::component::chart::{BarChart, PieChart};
use gpui_kit::component::{StyledExt as _, h_flex, v_flex};
use gpui_kit::*;

const PIE_PALETTE: &[u32] = &[
    0x2B7FFF, // Azul Real
    0x10B981, // Esmeralda
    0xF59E0B, // Ámbar
    0x8B5CF6, // Violeta
    0xEC4899, // Rosa
    0x06B6D4, // Turquesa
    0xF97316, // Naranja
];

fn category_color(idx: usize) -> Hsla {
    rgb(PIE_PALETTE[idx % PIE_PALETTE.len()]).into()
}

fn short_name(s: &str) -> SharedString {
    let chars: Vec<char> = s.chars().collect();
    if chars.len() <= 14 {
        s.to_string().into()
    } else {
        let cut: String = chars[..13].iter().collect();
        format!("{cut}…").into()
    }
}

/// Sección de gráficas interactivas en GPU:
/// - Izquierda: Gráfico de barras (Top productos más vendidos)
/// - Derecha: Gráfico pastel / donut (Ventas por categoría) + leyenda
pub fn render_charts_section(view: &CashView, cx: &mut Context<CashView>) -> impl IntoElement {
    let p = Palette::at_zone(cx, 0.35);

    // ─── 1. Gráfico de Barras: Top Productos ─────────────────────────────────
    let bar_card = v_flex()
        .flex_1()
        .min_w_0()
        .h(px(320.0))
        .p_4()
        .rounded_2xl()
        .bg(p.surface)
        .border_1()
        .border_color(p.border)
        .shadow_sm()
        .gap_3()
        .child(
            h_flex()
                .w_full()
                .items_center()
                .justify_between()
                .child(
                    h_flex()
                        .items_center()
                        .gap_2()
                        .child(
                            AppIcon::new(IconName::ChartColumn)
                                .size(px(16.0))
                                .color(p.primary),
                        )
                        .child(
                            div()
                                .font_family(FONT_HEADING)
                                .text_sm()
                                .font_bold()
                                .text_color(p.text)
                                .child("Top Productos más vendidos"),
                        ),
                )
                .child(Badge::new("En Soles (S/)").info()),
        )
        .child(if view.top_products.is_empty() {
            div()
                .flex_1()
                .child(
                    EmptyState::new("Sin datos de ventas")
                        .icon(IconName::ChartColumn)
                        .subtitle("Registra ventas en el POS para ver el ranking de productos."),
                )
                .into_any_element()
        } else {
            let data = view.top_products.clone();
            let bar_color = p.primary;
            let text_color = p.text;
            div()
                .flex_1()
                .w_full()
                .min_h_0()
                .child(
                    BarChart::new(data)
                        .id("cash-top-products-bar")
                        .band(|d| short_name(&d.name))
                        .value(|d| d.total)
                        .fill(move |_, _, _, _| bar_color)
                        .label(|d| format_soles(d.total))
                        .label_color(move |_| text_color)
                        .tooltip_title(|d| d.name.clone().into())
                        .tooltip_value(|d, _| {
                            format!("{} · {} und.", format_soles(d.total), d.units).into()
                        })
                        .value_tick_format(|v| format!("S/ {:.0}", v))
                        .grid(true)
                        .interactive(true)
                        .appear(true),
                )
                .into_any_element()
        });

    // ─── 2. Gráfico Pastel / Donut: Ventas por Categoría ─────────────────────
    let cat_total: f64 = view.category_sales.iter().map(|c| c.total).sum();

    let pie_card = v_flex()
        .w(relative(0.43))
        .min_w(px(340.0))
        .h(px(320.0))
        .p_4()
        .rounded_2xl()
        .bg(p.surface)
        .border_1()
        .border_color(p.border)
        .shadow_sm()
        .gap_3()
        .child(
            h_flex()
                .w_full()
                .items_center()
                .justify_between()
                .child(
                    h_flex()
                        .items_center()
                        .gap_2()
                        .child(
                            AppIcon::new(IconName::ChartPie)
                                .size(px(16.0))
                                .color(p.primary),
                        )
                        .child(
                            div()
                                .font_family(FONT_HEADING)
                                .text_sm()
                                .font_bold()
                                .text_color(p.text)
                                .child("Ventas por Categoría"),
                        ),
                )
                .child(Badge::new(format!("{} cat.", view.category_sales.len())).neutral()),
        )
        .child(if view.category_sales.is_empty() {
            div()
                .flex_1()
                .child(
                    EmptyState::new("Sin ventas por categoría")
                        .icon(IconName::ChartPie)
                        .subtitle("Las categorías vendidas aparecerán aquí."),
                )
                .into_any_element()
        } else {
            let indexed: Vec<(usize, String, f64, i32)> = view
                .category_sales
                .iter()
                .enumerate()
                .map(|(i, c)| (i, c.category.clone(), c.total, c.units))
                .collect();

            let mut legend = v_flex().flex_1().min_w_0().gap_2().justify_center();
            for (idx, cat, total, _) in indexed.iter().take(6) {
                let pct = if cat_total > 0.0 {
                    (*total / cat_total) * 100.0
                } else {
                    0.0
                };
                legend = legend.child(
                    h_flex()
                        .w_full()
                        .items_center()
                        .justify_between()
                        .gap_2()
                        .text_xs()
                        .child(
                            h_flex()
                                .items_center()
                                .gap_2()
                                .min_w_0()
                                .child(
                                    div()
                                        .size(px(10.0))
                                        .flex_shrink_0()
                                        .rounded_full()
                                        .bg(category_color(*idx)),
                                )
                                .child(
                                    div()
                                        .font_medium()
                                        .text_color(p.text)
                                        .child(cat.clone()),
                                ),
                        )
                        .child(
                            h_flex()
                                .items_center()
                                .gap_1p5()
                                .flex_shrink_0()
                                .child(
                                    div()
                                        .font_bold()
                                        .text_color(p.text)
                                        .child(format_soles(*total)),
                                )
                                .child(
                                    div()
                                        .text_color(p.text_muted)
                                        .child(format!("{:.0}%", pct)),
                                ),
                        ),
                );
            }

            h_flex()
                .flex_1()
                .min_h_0()
                .w_full()
                .items_center()
                .gap_4()
                .child(
                    div()
                        .size(px(210.0))
                        .flex_shrink_0()
                        .child(
                            PieChart::new(indexed)
                                .id("cash-category-pie")
                                .value(|d| d.2 as f32)
                                .color(|d| category_color(d.0))
                                .inner_radius_ratio(0.54)
                                .outer_radius(92.0)
                                .pad_angle(0.035)
                                .tooltip_name(|d| d.1.clone().into())
                                .tooltip_value(|d, _, pct| {
                                    format!(
                                        "{} ({:.0}% · {} und.)",
                                        format_soles(d.2),
                                        pct * 100.0,
                                        d.3
                                    )
                                    .into()
                                })
                                .interactive(true)
                                .appear(true),
                        ),
                )
                .child(legend)
                .into_any_element()
        });

    h_flex()
        .w_full()
        .gap_3()
        .child(bar_card)
        .child(pie_card)
}
