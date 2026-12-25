use super::CashView;
use crate::domain::money::format_soles;
use crate::infra::ticket::print_ticket_windows;
use crate::ui::tokens::{Palette, SUCCESS_COLOR};
use crate::ui::{Badge, Card, EmptyState, SectionHeader};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{ActiveTheme as _, Sizable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::*;

pub fn render_sales_history(view: &CashView, cx: &mut Context<CashView>) -> impl IntoElement {
    let p = Palette::from_theme(cx.theme());

    let body = if view.recent_sales.is_empty() {
        EmptyState::new("Sin ventas registradas")
            .icon(IconName::Receipt)
            .subtitle("Las ventas del Punto de Venta aparecerán aquí con su ganancia y ticket.")
            .into_any_element()
    } else {
        let mut rows = v_flex().w_full().gap_1p5();
        for (idx, sale) in view.recent_sales.iter().enumerate() {
            let sale_c = sale.clone();
            rows = rows.child(
                h_flex()
                    .id(("sale-hist-row", idx))
                    .w_full()
                    .px_3()
                    .py_2p5()
                    .rounded_lg()
                    .bg(p.surface_inset)
                    .border_1()
                    .border_color(p.border)
                    .hover(move |s| s.bg(p.surface_hover).border_color(p.border_hover))
                    .items_center()
                    .justify_between()
                    .text_sm()
                    .child(
                        v_flex()
                            .gap_0p5()
                            .child(
                                h_flex()
                                    .items_center()
                                    .gap_2()
                                    .child(
                                        div()
                                            .font_semibold()
                                            .text_color(p.text)
                                            .child(format!("Ticket #{:06}", sale.id)),
                                    )
                                    .child(Badge::new(sale.payment_method.as_str()).info()),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(p.text_muted)
                                    .child(format!(
                                        "{} · {} ítem(s)",
                                        sale.created_at, sale.items_count
                                    )),
                            ),
                    )
                    .child(
                        h_flex()
                            .items_center()
                            .gap_3()
                            .child(
                                v_flex()
                                    .items_end()
                                    .child(
                                        div()
                                            .font_bold()
                                            .text_color(p.text)
                                            .child(format_soles(sale.total)),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(rgb(SUCCESS_COLOR))
                                            .child(format!(
                                                "Ganancia {}",
                                                format_soles(sale.profit())
                                            )),
                                    ),
                            )
                            .child(
                                Button::new(("view-tkt", idx))
                                    .xsmall()
                                    .secondary()
                                    .label("Ticket")
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.open_ticket(sale_c.clone(), cx);
                                    })),
                            ),
                    ),
            );
        }

        div()
            .id("sales-hist-scroll")
            .flex_1()
            .min_h_0()
            .w_full()
            .overflow_y_scroll()
            .child(rows)
            .into_any_element()
    };

    v_flex()
        .flex_1()
        .min_w_0()
        .h_full()
        .p_4()
        .rounded_xl()
        .bg(p.surface)
        .border_1()
        .border_color(p.border)
        .shadow_sm()
        .gap_3()
        .child(SectionHeader::new("Historial de Ventas Recientes").icon(IconName::Receipt))
        .child(body)
        .children(view.preview_ticket.as_ref().map(|(sale, items, txt)| {
            let sale_c = sale.clone();
            let items_c = items.clone();
            Card::new()
                .inset()
                .padding(px(12.0))
                .gap(px(8.0))
                .child(
                    SectionHeader::new(format!("Vista previa Ticket #{:06}", sale.id))
                        .icon(IconName::Printer)
                        .trailing(
                            h_flex()
                                .gap_1p5()
                                .child(
                                    Button::new("print-preview-tkt")
                                        .xsmall()
                                        .primary()
                                        .label("Imprimir")
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            match print_ticket_windows(&sale_c, &items_c) {
                                                Ok(path) => this.store.update(cx, |s, cx| {
                                                    s.toast_ok(
                                                        format!(
                                                            "Ticket enviado a impresora ({})",
                                                            path.display()
                                                        ),
                                                        cx,
                                                    )
                                                }),
                                                Err(e) => {
                                                    this.store
                                                        .update(cx, |s, cx| s.toast_err(e, cx))
                                                }
                                            }
                                        })),
                                )
                                .child(
                                    Button::new("close-preview-tkt")
                                        .xsmall()
                                        .ghost()
                                        .label("Ocultar")
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.preview_ticket = None;
                                            cx.notify();
                                        })),
                                ),
                        ),
                )
                .child(
                    div()
                        .max_h(px(160.0))
                        .id("tkt-pre-scroll")
                        .overflow_y_scroll()
                        .text_xs()
                        .font_family("Consolas")
                        .child(txt.clone()),
                )
        }))
}
