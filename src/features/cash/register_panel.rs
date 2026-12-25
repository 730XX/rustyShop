use super::CashView;
use crate::domain::money::format_soles;
use crate::ui::tokens::{DANGER_COLOR, Palette, SUCCESS_COLOR};
use crate::ui::{Badge, Card, SectionHeader};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::Input;
use gpui_kit::component::{ActiveTheme as _, Sizable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

pub fn render_register_panel(view: &CashView, cx: &mut Context<CashView>) -> impl IntoElement {
    let p = Palette::from_theme(cx.theme());
    let expected = view.store.read(cx).daily_summary.expected_cash;

    let content = if let Some(ref session) = view.open_session {
        let is_in = view.move_kind == "Ingreso";
        let in_btn = Button::new("mv-in").xsmall().label("Ingreso");
        let in_btn = if is_in { in_btn.success() } else { in_btn.secondary() };
        let out_btn = Button::new("mv-out").xsmall().label("Egreso");
        let out_btn = if !is_in { out_btn.danger() } else { out_btn.secondary() };

        let mut moves_list = v_flex().w_full().gap_1();
        for m in view.movements.iter().take(8) {
            let color = if m.kind == "Ingreso" {
                rgb(SUCCESS_COLOR)
            } else {
                rgb(DANGER_COLOR)
            };
            let sign = if m.kind == "Ingreso" { "+" } else { "-" };
            moves_list = moves_list.child(
                h_flex()
                    .w_full()
                    .px_2p5()
                    .py_1p5()
                    .rounded_md()
                    .bg(p.surface_inset)
                    .justify_between()
                    .text_xs()
                    .child(div().child(format!("{} · {}", m.kind, m.description)))
                    .child(
                        div()
                            .font_semibold()
                            .text_color(color)
                            .child(format!("{sign}{}", format_soles(m.amount))),
                    ),
            );
        }

        v_flex()
            .w_full()
            .gap_3()
            .child(
                SectionHeader::new(format!("Caja Abierta (#{})", session.id))
                    .icon(IconName::Wallet)
                    .badge(Badge::new(format!("Desde {}", session.opened_at)).success()),
            )
            .child(
                Card::new()
                    .inset()
                    .padding(px(12.0))
                    .gap(px(8.0))
                    .child(
                        h_flex()
                            .gap_2()
                            .items_center()
                            .child(
                                div()
                                    .text_xs()
                                    .font_semibold()
                                    .text_color(p.text_muted)
                                    .child("Movimiento rápido:"),
                            )
                            .child(in_btn.on_click(cx.listener(|this, _, _, cx| {
                                this.move_kind = "Ingreso".to_string();
                                cx.notify();
                            })))
                            .child(out_btn.on_click(cx.listener(|this, _, _, cx| {
                                this.move_kind = "Egreso".to_string();
                                cx.notify();
                            }))),
                    )
                    .child(
                        h_flex()
                            .w_full()
                            .gap_2()
                            .child(div().w(px(110.0)).child(Input::new(&view.move_amount_input)))
                            .child(div().flex_1().child(Input::new(&view.move_desc_input)))
                            .child(
                                Button::new("add-mv")
                                    .small()
                                    .primary()
                                    .label("Registrar")
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.add_movement(window, cx);
                                    })),
                            ),
                    ),
            )
            .when(!view.movements.is_empty(), |el| el.child(moves_list))
            .child(
                Card::new()
                    .inset()
                    .padding(px(12.0))
                    .gap(px(8.0))
                    .child(
                        div()
                            .text_xs()
                            .font_semibold()
                            .text_color(p.text_muted)
                            .child(format!(
                                "Cierre de Caja (esperado en efectivo: {})",
                                format_soles(expected)
                            )),
                    )
                    .child(
                        h_flex()
                            .w_full()
                            .gap_2()
                            .child(div().w(px(150.0)).child(Input::new(&view.close_cash_input)))
                            .child(div().flex_1().child(Input::new(&view.close_notes_input))),
                    )
                    .child(
                        Button::new("btn-close-cash")
                            .danger()
                            .label("Cerrar Caja del Turno")
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.close_register(window, cx);
                            })),
                    ),
            )
            .into_any_element()
    } else {
        v_flex()
            .w_full()
            .gap_3()
            .child(
                SectionHeader::new("Apertura de Caja")
                    .icon(IconName::Wallet)
                    .badge(Badge::new("Cerrada").warning()),
            )
            .child(
                div()
                    .text_sm()
                    .text_color(p.text_muted)
                    .child("Ingresa el sencillo inicial para llevar el cuadre de efectivo del día."),
            )
            .child(Input::new(&view.open_cash_input))
            .child(
                Button::new("btn-open-cash")
                    .primary()
                    .label("Abrir Caja")
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.open_register(window, cx);
                    })),
            )
            .into_any_element()
    };

    div()
        .id("cash-register-scroll")
        .w(px(450.0))
        .h_full()
        .overflow_y_scroll()
        .p_4()
        .rounded_xl()
        .bg(p.surface)
        .border_1()
        .border_color(p.border)
        .shadow_sm()
        .child(content)
}
