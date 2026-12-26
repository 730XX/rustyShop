use crate::domain::cash::DateRangeReport;
use crate::domain::money::format_soles;
use crate::state::store::{AppStore, StoreEvent};
use crate::ui::tokens::{
    DANGER_COLOR, FONT_HEADING, INFO_COLOR, PURPLE_COLOR, Palette, SUCCESS_COLOR, WARNING_COLOR,
    tint_bg,
};
use crate::ui::{Badge, EmptyState, KpiCard};
use chrono::{Duration, Local};
use gpui_kit::assets::IconName;
use gpui_kit::component::{StyledExt as _, h_flex, v_flex};
use gpui_kit::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReportRange {
    Today,
    Last7Days,
    Last30Days,
    AllTime,
}

impl ReportRange {
    const ALL: &[Self] = &[Self::Today, Self::Last7Days, Self::Last30Days, Self::AllTime];

    fn label(self) -> &'static str {
        match self {
            Self::Today => "Hoy",
            Self::Last7Days => "Últimos 7 días",
            Self::Last30Days => "Últimos 30 días",
            Self::AllTime => "Todo el historial",
        }
    }

    fn since_date(self) -> Option<String> {
        let today = Local::now().date_naive();
        match self {
            Self::Today => Some(today.format("%Y-%m-%d").to_string()),
            Self::Last7Days => Some((today - Duration::days(6)).format("%Y-%m-%d").to_string()),
            Self::Last30Days => Some((today - Duration::days(29)).format("%Y-%m-%d").to_string()),
            Self::AllTime => None,
        }
    }
}

/// Módulo de Reportes por rango de fechas (Hoy / Semanal / Mensual / Todo):
/// KPIs financieros, desglose por medio de pago, Top Productos, Ventas por Categoría y Productos sin rotación.
pub struct ReportsView {
    store: Entity<AppStore>,
    range: ReportRange,
    report: DateRangeReport,
    _subscriptions: Vec<Subscription>,
}

impl ReportsView {
    pub fn new(store: Entity<AppStore>, cx: &mut Context<Self>) -> Self {
        let sub_store = cx.subscribe(&store, |this, _, ev: &StoreEvent, cx| {
            if matches!(ev, StoreEvent::DataChanged) {
                this.reload(cx);
                cx.notify();
            }
        });
        let mut view = Self {
            store,
            range: ReportRange::Last7Days,
            report: DateRangeReport::default(),
            _subscriptions: vec![sub_store],
        };
        view.reload(cx);
        view
    }

    pub fn reload(&mut self, cx: &App) {
        let since = self.range.since_date();
        self.report = self
            .store
            .read(cx)
            .db()
            .get_date_range_report(since.as_deref())
            .unwrap_or_default();
    }
}

impl Render for ReportsView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = Palette::at_zone(cx, 0.45);
        let show_profit = self.store.read(cx).rules.show_profit;
        let ok_green = rgb(SUCCESS_COLOR);
        let warn_amber = rgb(WARNING_COLOR);
        let danger_red = rgb(DANGER_COLOR);
        let purple = rgb(PURPLE_COLOR);
        let info = rgb(INFO_COLOR);

        // Selector de periodo
        let mut range_pills = h_flex().gap_1p5();
        for (i, &rng) in ReportRange::ALL.iter().enumerate() {
            let active = self.range == rng;
            range_pills = range_pills.child(
                div()
                    .id(("rep-range", i))
                    .cursor_pointer()
                    .px_3p5()
                    .py_2()
                    .rounded_xl()
                    .bg(if active { p.primary } else { p.surface })
                    .border_1()
                    .border_color(if active { p.primary } else { p.border })
                    .hover(move |s| {
                        if active {
                            s.bg(p.primary_hover)
                        } else {
                            s.bg(p.primary_soft).border_color(p.primary_border)
                        }
                    })
                    .text_xs()
                    .font_bold()
                    .text_color(if active { rgb(0xffffff).into() } else { p.text_muted })
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.range = rng;
                        this.reload(cx);
                        cx.notify();
                    }))
                    .child(rng.label()),
            );
        }

        // Top productos (barras horizontales)
        let max_prod_total = self
            .report
            .top_products
            .first()
            .map(|x| x.total.max(0.01))
            .unwrap_or(1.0);
        let mut top_prods_box = v_flex().w_full().gap_2p5();
        if self.report.top_products.is_empty() {
            top_prods_box = top_prods_box.child(
                EmptyState::new("Sin ventas en este periodo")
                    .icon(IconName::Receipt)
                    .subtitle("Cuando registres ventas aparecerá el ranking de productos."),
            );
        } else {
            for (idx, tp) in self.report.top_products.iter().enumerate() {
                let pct = ((tp.total / max_prod_total) as f32).clamp(0.05, 1.0);
                top_prods_box = top_prods_box.child(
                    v_flex()
                        .w_full()
                        .gap_1()
                        .child(
                            h_flex()
                                .w_full()
                                .justify_between()
                                .text_xs()
                                .child(
                                    div()
                                        .font_semibold()
                                        .text_color(p.text)
                                        .child(format!("{}. {}", idx + 1, tp.name)),
                                )
                                .child(
                                    div()
                                        .font_bold()
                                        .text_color(p.primary)
                                        .child(format!(
                                            "{} ({} und.)",
                                            format_soles(tp.total),
                                            tp.units
                                        )),
                                ),
                        )
                        .child(
                            div()
                                .w_full()
                                .h(px(8.0))
                                .rounded_full()
                                .bg(p.surface_inset)
                                .overflow_hidden()
                                .child(div().h_full().w(relative(pct)).rounded_full().bg(p.primary)),
                        ),
                );
            }
        }

        // Ventas por categoría
        let cat_total_sum: f64 = self
            .report
            .category_sales
            .iter()
            .map(|c| c.total)
            .sum::<f64>()
            .max(0.01);
        let cat_palette = [p.primary, ok_green.into(), purple.into(), warn_amber.into(), info.into()];
        let mut cats_box = v_flex().w_full().gap_2();
        if self.report.category_sales.is_empty() {
            cats_box = cats_box.child(
                div()
                    .p_3()
                    .text_xs()
                    .text_color(p.text_muted)
                    .child("Sin datos por categoría en este rango."),
            );
        } else {
            for (idx, cs) in self.report.category_sales.iter().enumerate() {
                let share = ((cs.total / cat_total_sum) * 100.0).round() as i32;
                let bar_w = ((cs.total / cat_total_sum) as f32).clamp(0.05, 1.0);
                let col = cat_palette[idx % cat_palette.len()];
                cats_box = cats_box.child(
                    v_flex()
                        .w_full()
                        .gap_1()
                        .child(
                            h_flex()
                                .w_full()
                                .justify_between()
                                .text_xs()
                                .child(
                                    div()
                                        .font_semibold()
                                        .text_color(p.text)
                                        .child(format!("{} ({share}%)", cs.category)),
                                )
                                .child(
                                    div()
                                        .font_bold()
                                        .text_color(col)
                                        .child(format_soles(cs.total)),
                                ),
                        )
                        .child(
                            div()
                                .w_full()
                                .h(px(7.0))
                                .rounded_full()
                                .bg(p.surface_inset)
                                .overflow_hidden()
                                .child(div().h_full().w(relative(bar_w)).rounded_full().bg(col)),
                        ),
                );
            }
        }

        // Productos sin rotación (estancados)
        let mut slow_box = v_flex().w_full().gap_1p5();
        if self.report.slow_products.is_empty() {
            slow_box = slow_box.child(
                div()
                    .p_3()
                    .text_xs()
                    .font_semibold()
                    .text_color(ok_green)
                    .child("¡Excelente! Todos tus productos con stock tuvieron rotación."),
            );
        } else {
            for (name, stock) in &self.report.slow_products {
                slow_box = slow_box.child(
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
                        .child(div().text_xs().font_medium().text_color(p.text).child(name.clone()))
                        .child(Badge::new(format!("Stock: {stock}")).warning()),
                );
            }
        }

        div()
            .id("reports-scroll")
            .size_full()
            .min_h_0()
            .overflow_y_scroll()
            .p_5()
            .bg(p.canvas)
            .child(
                v_flex()
                    .w_full()
                    .gap_4()
                    // Cabecera + Selector de periodo
                    .child(
                        h_flex()
                            .w_full()
                            .items_center()
                            .justify_between()
                            .flex_wrap()
                            .gap_3()
                            .child(
                                v_flex()
                                    .child(
                                        div()
                                            .font_family(FONT_HEADING)
                                            .text_xl()
                                            .font_bold()
                                            .text_color(p.text)
                                            .child("Reportes y Rendimiento"),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(p.text_muted)
                                            .child(format!(
                                                "Análisis financiero acumulado · {}",
                                                self.range.label()
                                            )),
                                    ),
                            )
                            .child(range_pills),
                    )
                    // KPIs principales
                    .child(
                        h_flex()
                            .w_full()
                            .gap_3()
                            .child(KpiCard::new(
                                "Ventas Totales",
                                format_soles(self.report.total_sales),
                                format!("{} transacción(es)", self.report.sales_count),
                                p.primary.into(),
                                IconName::ShoppingCart,
                            ))
                            .children(show_profit.then(|| {
                                KpiCard::new(
                                    "Ganancia Neta",
                                    format_soles(self.report.net_profit),
                                    format!("Ticket prom. {}", format_soles(self.report.avg_ticket)),
                                    ok_green,
                                    IconName::TrendingUp,
                                )
                            }))
                            .child(KpiCard::new(
                                "Fiados Generados",
                                format_soles(self.report.credit_generated),
                                "Ventas a crédito en periodo",
                                warn_amber,
                                IconName::User,
                            ))
                            .child(KpiCard::new(
                                "Compras / Reposición",
                                format_soles(self.report.restock_cost),
                                "Invertido en mercadería",
                                danger_red,
                                IconName::Package,
                            )),
                    )
                    // Desglose por método de pago
                    .child(
                        h_flex()
                            .w_full()
                            .p_4()
                            .rounded_2xl()
                            .bg(p.surface)
                            .border_1()
                            .border_color(p.border)
                            .gap_4()
                            .child(pay_pill("Efectivo", self.report.cash_sales, ok_green, p))
                            .child(pay_pill("Yape / Plin", self.report.yape_sales, purple, p))
                            .child(pay_pill("Tarjeta", self.report.card_sales, info, p)),
                    )
                    // 2 Columnas: Top Productos vs Categorías + Sin Rotación
                    .child(
                        h_flex()
                            .w_full()
                            .gap_4()
                            .items_start()
                            .child(
                                v_flex()
                                    .flex_1()
                                    .min_w_0()
                                    .p_5()
                                    .rounded_2xl()
                                    .bg(p.surface)
                                    .border_1()
                                    .border_color(p.border)
                                    .gap_3()
                                    .child(
                                        div()
                                            .font_family(FONT_HEADING)
                                            .text_sm()
                                            .font_bold()
                                            .text_color(p.text)
                                            .child("Top Productos más vendidos"),
                                    )
                                    .child(top_prods_box),
                            )
                            .child(
                                v_flex()
                                    .flex_1()
                                    .min_w_0()
                                    .gap_4()
                                    .child(
                                        v_flex()
                                            .w_full()
                                            .p_5()
                                            .rounded_2xl()
                                            .bg(p.surface)
                                            .border_1()
                                            .border_color(p.border)
                                            .gap_3()
                                            .child(
                                                div()
                                                    .font_family(FONT_HEADING)
                                                    .text_sm()
                                                    .font_bold()
                                                    .text_color(p.text)
                                                    .child("Ventas por Categoría"),
                                            )
                                            .child(cats_box),
                                    )
                                    .child(
                                        v_flex()
                                            .w_full()
                                            .p_5()
                                            .rounded_2xl()
                                            .bg(p.surface)
                                            .border_1()
                                            .border_color(p.border)
                                            .gap_3()
                                            .child(
                                                div()
                                                    .font_family(FONT_HEADING)
                                                    .text_sm()
                                                    .font_bold()
                                                    .text_color(p.text)
                                                    .child("Productos sin ventas (baja rotación)"),
                                            )
                                            .child(slow_box),
                                    ),
                            ),
                    ),
            )
    }
}

fn pay_pill(label: &'static str, amount: f64, color: Rgba, p: Palette) -> impl IntoElement {
    h_flex()
        .flex_1()
        .px_4()
        .py_3()
        .rounded_xl()
        .bg(tint_bg(color, 0.10))
        .border_1()
        .border_color(tint_bg(color, 0.30))
        .items_center()
        .justify_between()
        .child(
            div()
                .text_xs()
                .font_semibold()
                .text_color(p.text)
                .child(label),
        )
        .child(
            div()
                .font_family(FONT_HEADING)
                .text_base()
                .font_bold()
                .text_color(color)
                .child(format_soles(amount)),
        )
}
