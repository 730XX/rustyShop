use super::{CashHistoryTab, CashView};
use crate::domain::money::format_soles;
use crate::infra::config::UiConfig;
use crate::infra::ticket::print_ticket_windows;
use crate::ui::motion::{DURATION_NORMAL, lerp};
use crate::ui::tokens::{DANGER_COLOR, Palette, SUCCESS_COLOR, WARNING_COLOR, tint_bg};
use crate::ui::{AppIcon, Badge, EmptyState};
use gpui_kit::assets::IconName;
use gpui_kit::component::input::Input;
use gpui_kit::component::{StyledExt as _, h_flex, v_flex};
use gpui_kit::*;

/// Panel inferior con 3 tabs con indicador deslizante:
/// 1. `Fiados Pendientes` (registro y cobro rápido de fiados)
/// 2. `Ventas Recientes` (con vista previa e impresión de ticket)
/// 3. `Cierres de Caja` (historial de turnos cerrados)
pub fn render_bottom_tabs(view: &CashView, cx: &mut Context<CashView>) -> impl IntoElement {
    let p = Palette::at_zone(cx, 0.45);
    let compact = UiConfig::get(cx).disp_compact_tables;
    let show_profit = view.store.read(cx).rules.show_profit;
    let row_py = px(if compact { 6.0 } else { 10.0 });
    let ok_green = rgb(SUCCESS_COLOR);
    let warn_amber = rgb(WARNING_COLOR);
    let from_pct = view.prev_hist_tab.index() as f32 / 4.0;
    let to_pct = view.hist_tab.index() as f32 / 4.0;

    let tab_btn =
        |id: &'static str, label: String, tab: CashHistoryTab, cx: &mut Context<CashView>| {
            let active = view.hist_tab == tab;
            h_flex()
                .id(id)
                .flex_1()
                .h_full()
                .cursor_pointer()
                .items_center()
                .justify_center()
                .text_sm()
                .font_semibold()
                .text_color(if active { p.primary } else { p.text_muted })
                .hover(move |s| if active { s } else { s.text_color(p.text) })
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.switch_hist_tab(tab, cx);
                }))
                .child(label)
        };

    let tabs_bar = div()
        .relative()
        .w_full()
        .h(px(44.0))
        .border_b_1()
        .border_color(p.border)
        .child(
            h_flex()
                .size_full()
                .child(tab_btn(
                    "cash-tab-fiados",
                    format!("Fiados Pendientes ({})", view.pending_credits.len()),
                    CashHistoryTab::Fiados,
                    cx,
                ))
                .child(tab_btn(
                    "cash-tab-sales",
                    format!("Ventas ({})", view.recent_sales.len()),
                    CashHistoryTab::Sales,
                    cx,
                ))
                .child(tab_btn(
                    "cash-tab-movs",
                    format!("Ingresos / Egresos ({})", view.movements.len()),
                    CashHistoryTab::Movements,
                    cx,
                ))
                .child(tab_btn(
                    "cash-tab-closed",
                    format!("Cierres ({})", view.closed_sessions.len()),
                    CashHistoryTab::ClosedSessions,
                    cx,
                )),
        )
        .child(
            div()
                .absolute()
                .bottom_0()
                .h(px(2.5))
                .w(relative(0.25))
                .bg(p.primary)
                .rounded_t_full()
                .with_animation(
                    ("cash-hist-tab-bar", view.hist_tab_seq),
                    Animation::new(DURATION_NORMAL).with_easing(ease_out_quint()),
                    move |el, delta| el.left(relative(lerp(from_pct, to_pct, delta))),
                ),
        );

    let body = match view.hist_tab {
        CashHistoryTab::Fiados => {
            let add_bar = h_flex()
                .w_full()
                .p_3()
                .rounded_xl()
                .bg(p.surface_inset)
                .border_1()
                .border_color(p.border)
                .items_center()
                .gap_2()
                .child(div().w(px(200.0)).child(Input::new(&view.credit_customer_input)))
                .child(div().flex_1().child(Input::new(&view.credit_note_input)))
                .child(div().w(px(130.0)).child(Input::new(&view.credit_amount_input)))
                .child(
                    h_flex()
                        .id("cash-btn-add-credit")
                        .cursor_pointer()
                        .h(px(36.0))
                        .px_4()
                        .rounded_xl()
                        .bg(p.primary)
                        .hover(move |s| s.bg(p.primary_hover))
                        .items_center()
                        .justify_center()
                        .gap_1p5()
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.add_credit_entry(window, cx);
                        }))
                        .child(AppIcon::new(IconName::Plus).size(px(14.0)).color(rgb(0xffffff)))
                        .child(
                            div()
                                .text_xs()
                                .font_bold()
                                .text_color(rgb(0xffffff))
                                .child("Registrar Fiado"),
                        ),
                );

            let mut list = v_flex().w_full().gap_2();
            if view.pending_credits.is_empty() {
                list = list.child(
                    div().py_4().child(
                        EmptyState::new("Sin fiados pendientes")
                            .icon(IconName::CircleCheck)
                            .subtitle("¡Genial! Todos tus clientes están al día."),
                    ),
                );
            } else {
                for (idx, c) in view.pending_credits.iter().enumerate() {
                    let cid = c.id;
                    let cname = c.customer.clone();
                    let camt = c.remaining();
                    list = list.child(
                        h_flex()
                            .id(("credit-row", idx))
                            .w_full()
                            .px_4()
                            .py_3()
                            .rounded_xl()
                            .bg(p.surface_inset)
                            .border_1()
                            .border_color(p.border)
                            .hover(move |s| s.bg(p.surface_hover))
                            .items_center()
                            .justify_between()
                            .gap_3()
                            .child(
                                v_flex()
                                    .gap_0p5()
                                    .child(
                                        h_flex()
                                            .items_center()
                                            .gap_2()
                                            .child(
                                                div()
                                                    .text_sm()
                                                    .font_bold()
                                                    .text_color(p.text)
                                                    .child(c.customer.clone()),
                                            )
                                            .child(Badge::new("Pendiente").warning()),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(p.text_muted)
                                            .child(if c.note.is_empty() {
                                                c.created_at.clone()
                                            } else {
                                                format!("{} · {}", c.note, c.created_at)
                                            }),
                                    ),
                            )
                            .child(
                                h_flex()
                                    .items_center()
                                    .gap_3()
                                    .child(
                                        div()
                                            .text_base()
                                            .font_bold()
                                            .text_color(warn_amber)
                                            .child(format_soles(camt)),
                                    )
                                    .child(
                                        h_flex()
                                            .id(("pay-credit", idx))
                                            .cursor_pointer()
                                            .px_3()
                                            .py_1p5()
                                            .rounded_lg()
                                            .bg(tint_bg(ok_green, 0.14))
                                            .border_1()
                                            .border_color(tint_bg(ok_green, 0.38))
                                            .hover(|s| s.bg(tint_bg(ok_green, 0.24)))
                                            .items_center()
                                            .gap_1()
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.confirm_pay_credit(cid, cname.clone(), camt, cx);
                                            }))
                                            .child(
                                                AppIcon::new(IconName::Check)
                                                    .size(px(13.0))
                                                    .color(ok_green),
                                            )
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .font_bold()
                                                    .text_color(ok_green)
                                                    .child("Cobrar"),
                                            ),
                                    ),
                            ),
                    );
                }
            }

            v_flex()
                .w_full()
                .p_4()
                .gap_3()
                .child(add_bar)
                .child(list)
                .into_any_element()
        }
        CashHistoryTab::Sales => {
            if let Some((sale, items, text)) = view.preview_ticket.as_ref() {
                let s_clone = sale.clone();
                let i_clone = items.clone();
                v_flex()
                    .w_full()
                    .p_4()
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
                                        AppIcon::new(IconName::Receipt)
                                            .size(px(15.0))
                                            .color(p.primary),
                                    )
                                    .child(
                                        div()
                                            .text_sm()
                                            .font_bold()
                                            .text_color(p.text)
                                            .child(format!("Ticket #{:06}", sale.id)),
                                    ),
                            )
                            .child(
                                h_flex()
                                    .gap_2()
                                    .child(
                                        h_flex()
                                            .id("cash-print-ticket")
                                            .cursor_pointer()
                                            .px_3()
                                            .py_1p5()
                                            .rounded_lg()
                                            .bg(p.primary)
                                            .hover(move |s| s.bg(p.primary_hover))
                                            .items_center()
                                            .gap_1p5()
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                match print_ticket_windows(&s_clone, &i_clone) {
                                                    Ok(_) => this.store.update(cx, |s, cx| {
                                                        s.toast_ok(
                                                            "Ticket enviado a la impresora.",
                                                            cx,
                                                        )
                                                    }),
                                                    Err(e) => this.store.update(cx, |s, cx| {
                                                        s.toast_err(
                                                            format!("Error al imprimir: {e}"),
                                                            cx,
                                                        )
                                                    }),
                                                }
                                            }))
                                            .child(
                                                AppIcon::new(IconName::Printer)
                                                    .size(px(13.0))
                                                    .color(rgb(0xffffff)),
                                            )
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .font_bold()
                                                    .text_color(rgb(0xffffff))
                                                    .child("Imprimir"),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .id("cash-close-preview")
                                            .cursor_pointer()
                                            .px_3()
                                            .py_1p5()
                                            .rounded_lg()
                                            .bg(p.surface_inset)
                                            .border_1()
                                            .border_color(p.border)
                                            .text_xs()
                                            .font_semibold()
                                            .text_color(p.text)
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.preview_ticket = None;
                                                cx.notify();
                                            }))
                                            .child("Volver"),
                                    ),
                            ),
                    )
                    .child(
                        div()
                            .w_full()
                            .p_4()
                            .rounded_xl()
                            .bg(p.surface_inset)
                            .border_1()
                            .border_color(p.border)
                            .text_xs()
                            .text_color(p.text)
                            .child(text.clone()),
                    )
                    .into_any_element()
            } else if view.recent_sales.is_empty() {
                div()
                    .p_5()
                    .child(
                        EmptyState::new("Sin ventas registradas")
                            .icon(IconName::Receipt)
                            .subtitle("Las ventas completadas en el POS aparecerán aquí."),
                    )
                    .into_any_element()
            } else {
                let mut rows = v_flex().w_full().p_4().gap_2();
                for (idx, sale) in view.recent_sales.iter().take(15).enumerate() {
                    let s_click = sale.clone();
                    let voided = sale.is_voided();
                    let sale_id = sale.id;
                    let sale_total = sale.total;
                    let pay_lbl = if sale.payments.len() > 1 {
                        "Mixto"
                    } else {
                        sale.payment_method.as_str()
                    };
                    rows = rows.child(
                        h_flex()
                            .id(("cash-sale-row", idx))
                            .w_full()
                            .px_4()
                            .py(row_py)
                            .rounded_xl()
                            .bg(p.surface_inset)
                            .border_1()
                            .border_color(p.border)
                            .opacity(if voided { 0.6 } else { 1.0 })
                            .hover(move |s| s.bg(p.surface_hover))
                            .items_center()
                            .justify_between()
                            .child(
                                v_flex()
                                    .gap_0p5()
                                    .child(
                                        h_flex()
                                            .items_center()
                                            .gap_2()
                                            .child(
                                                div()
                                                    .text_sm()
                                                    .font_bold()
                                                    .text_color(p.text)
                                                    .child(format!("Ticket #{:06}", sale.id)),
                                            )
                                            .child(if voided {
                                                Badge::new("Anulada").danger()
                                            } else {
                                                Badge::new(pay_lbl).info()
                                            })
                                            .children((sale.credit_amount > 0.005 && !voided).then(
                                                || Badge::new("Fiado").warning(),
                                            )),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(p.text_muted)
                                            .child(format!(
                                                "{} · {} · {} ítem(s)",
                                                sale.created_at, sale.customer_name, sale.items_count
                                            )),
                                    ),
                            )
                            .child(
                                h_flex()
                                    .items_center()
                                    .gap_2()
                                    .child(
                                        v_flex()
                                            .items_end()
                                            .child(
                                                div()
                                                    .text_sm()
                                                    .font_bold()
                                                    .text_color(p.text)
                                                    .child(format_soles(sale.total)),
                                            )
                                            .children((show_profit && !voided).then(|| {
                                                div()
                                                    .text_xs()
                                                    .text_color(ok_green)
                                                    .child(format!(
                                                        "Ganancia {}",
                                                        format_soles(sale.profit())
                                                    ))
                                            })),
                                    )
                                    .child(
                                        h_flex()
                                            .id(("cash-ver-tkt", idx))
                                            .cursor_pointer()
                                            .px_2p5()
                                            .py_1p5()
                                            .rounded_lg()
                                            .bg(p.primary_soft)
                                            .border_1()
                                            .border_color(p.primary_border)
                                            .hover(move |s| s.border_color(p.primary))
                                            .items_center()
                                            .gap_1()
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.open_ticket_preview(s_click.clone(), cx);
                                            }))
                                            .child(
                                                AppIcon::new(IconName::Receipt)
                                                    .size(px(12.0))
                                                    .color(p.primary),
                                            )
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .font_semibold()
                                                    .text_color(p.primary)
                                                    .child("Ticket"),
                                            ),
                                    )
                                    .children((!voided).then(|| {
                                        let danger = rgb(DANGER_COLOR);
                                        h_flex()
                                            .id(("cash-void-sale", idx))
                                            .cursor_pointer()
                                            .px_2p5()
                                            .py_1p5()
                                            .rounded_lg()
                                            .bg(tint_bg(danger, 0.12))
                                            .border_1()
                                            .border_color(tint_bg(danger, 0.32))
                                            .hover(move |s| s.bg(tint_bg(danger, 0.22)))
                                            .items_center()
                                            .gap_1()
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.confirm_void_sale(sale_id, sale_total, cx);
                                            }))
                                            .child(
                                                AppIcon::new(IconName::CircleX)
                                                    .size(px(12.0))
                                                    .color(danger),
                                            )
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .font_semibold()
                                                    .text_color(danger)
                                                    .child("Anular"),
                                            )
                                    })),
                            ),
                    );
                }
                rows.into_any_element()
            }
        }
        CashHistoryTab::Movements => {
            let danger = rgb(DANGER_COLOR);
            let is_inc = view.mov_is_income;
            let add_bar = h_flex()
                .w_full()
                .p_3()
                .rounded_xl()
                .bg(p.surface_inset)
                .border_1()
                .border_color(p.border)
                .items_center()
                .gap_2()
                .child(
                    h_flex()
                        .rounded_lg()
                        .overflow_hidden()
                        .border_1()
                        .border_color(p.border)
                        .child(
                            div()
                                .id("mov-kind-out")
                                .cursor_pointer()
                                .px_3()
                                .py_1p5()
                                .bg(if !is_inc { danger.into() } else { p.surface })
                                .text_xs()
                                .font_bold()
                                .text_color(if !is_inc { rgb(0xffffff).into() } else { p.text_muted })
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.mov_is_income = false;
                                    cx.notify();
                                }))
                                .child("Egreso"),
                        )
                        .child(
                            div()
                                .id("mov-kind-in")
                                .cursor_pointer()
                                .px_3()
                                .py_1p5()
                                .bg(if is_inc { ok_green.into() } else { p.surface })
                                .text_xs()
                                .font_bold()
                                .text_color(if is_inc { rgb(0xffffff).into() } else { p.text_muted })
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.mov_is_income = true;
                                    cx.notify();
                                }))
                                .child("Ingreso"),
                        ),
                )
                .child(div().flex_1().child(Input::new(&view.mov_desc_input)))
                .child(div().w(px(130.0)).child(Input::new(&view.mov_amount_input)))
                .child(
                    h_flex()
                        .id("cash-btn-add-mov")
                        .cursor_pointer()
                        .h(px(36.0))
                        .px_4()
                        .rounded_xl()
                        .bg(if is_inc { ok_green } else { danger })
                        .items_center()
                        .justify_center()
                        .gap_1p5()
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.add_manual_movement(window, cx);
                        }))
                        .child(AppIcon::new(IconName::Plus).size(px(14.0)).color(rgb(0xffffff)))
                        .child(
                            div()
                                .text_xs()
                                .font_bold()
                                .text_color(rgb(0xffffff))
                                .child("Registrar"),
                        ),
                );

            let mut list = v_flex().w_full().gap_2();
            if view.movements.is_empty() {
                list = list.child(
                    div().py_4().child(
                        EmptyState::new("Sin movimientos manuales")
                            .icon(IconName::Wallet)
                            .subtitle("Registra retiros, pagos a proveedores o ingresos extra de efectivo."),
                    ),
                );
            } else {
                for (idx, m) in view.movements.iter().enumerate() {
                    let inc = m.kind == "Ingreso";
                    let tone_c = if inc { ok_green } else { danger };
                    list = list.child(
                        h_flex()
                            .id(("mov-row", idx))
                            .w_full()
                            .px_4()
                            .py(row_py)
                            .rounded_xl()
                            .bg(p.surface_inset)
                            .border_1()
                            .border_color(p.border)
                            .items_center()
                            .justify_between()
                            .child(
                                v_flex()
                                    .gap_0p5()
                                    .child(
                                        h_flex()
                                            .items_center()
                                            .gap_2()
                                            .child(if inc {
                                                Badge::new("Ingreso").success()
                                            } else {
                                                Badge::new("Egreso").danger()
                                            })
                                            .child(
                                                div()
                                                    .text_sm()
                                                    .font_semibold()
                                                    .text_color(p.text)
                                                    .child(m.description.clone()),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(p.text_muted)
                                            .child(m.created_at.clone()),
                                    ),
                            )
                            .child(
                                div()
                                    .text_sm()
                                    .font_bold()
                                    .text_color(tone_c)
                                    .child(format!(
                                        "{}{}",
                                        if inc { "+" } else { "-" },
                                        format_soles(m.amount)
                                    )),
                            ),
                    );
                }
            }

            v_flex()
                .w_full()
                .p_4()
                .gap_3()
                .child(add_bar)
                .child(list)
                .into_any_element()
        }
        CashHistoryTab::ClosedSessions => {
            if view.closed_sessions.is_empty() {
                div()
                    .p_5()
                    .child(
                        EmptyState::new("Sin cierres de caja")
                            .icon(IconName::Wallet)
                            .subtitle("Cuando cierres un turno de caja aparecerá el historial aquí."),
                    )
                    .into_any_element()
            } else {
                let mut rows = v_flex().w_full().p_4().gap_2();
                for (idx, sess) in view.closed_sessions.iter().enumerate() {
                    let closing = sess.closing_amount.unwrap_or(0.0);
                    let diff = closing - sess.opening_amount;
                    rows = rows.child(
                        h_flex()
                            .id(("cash-closed-row", idx))
                            .w_full()
                            .px_4()
                            .py_2p5()
                            .rounded_xl()
                            .bg(p.surface_inset)
                            .border_1()
                            .border_color(p.border)
                            .items_center()
                            .justify_between()
                            .child(
                                v_flex()
                                    .gap_0p5()
                                    .child(
                                        h_flex()
                                            .items_center()
                                            .gap_2()
                                            .child(
                                                div()
                                                    .text_sm()
                                                    .font_bold()
                                                    .text_color(p.text)
                                                    .child(format!("Caja #{:02}", sess.id)),
                                            )
                                            .child(Badge::new("Cerrada").neutral()),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(p.text_muted)
                                            .child(format!(
                                                "Apertura: {} · Cierre: {}",
                                                sess.opened_at,
                                                sess.closed_at.as_deref().unwrap_or("—")
                                            )),
                                    ),
                            )
                            .child(
                                v_flex()
                                    .items_end()
                                    .child(
                                        div()
                                            .text_sm()
                                            .font_bold()
                                            .text_color(p.text)
                                            .child(format!("Cierre: {}", format_soles(closing))),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(if diff >= 0.0 {
                                                ok_green
                                            } else {
                                                rgb(DANGER_COLOR)
                                            })
                                            .child(format!(
                                                "Inicial: {} ({}{})",
                                                format_soles(sess.opening_amount),
                                                if diff >= 0.0 { "+" } else { "" },
                                                format_soles(diff)
                                            )),
                                    ),
                            ),
                    );
                }
                rows.into_any_element()
            }
        }
    };

    v_flex()
        .w_full()
        .rounded_2xl()
        .overflow_hidden()
        .bg(p.surface)
        .border_1()
        .border_color(p.border)
        .shadow_sm()
        .child(tabs_bar)
        .child(body)
}
