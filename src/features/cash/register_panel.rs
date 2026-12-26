use super::CashView;
use crate::domain::money::format_soles;
use crate::ui::tokens::{DANGER_COLOR, FONT_HEADING, Palette, SUCCESS_COLOR};
use crate::ui::{AppIcon, Badge, TourHighlight, TourTarget};
use chrono::Local;
use gpui_kit::assets::IconName;
use gpui_kit::component::input::Input;
use gpui_kit::component::{StyledExt as _, h_flex, v_flex};
use gpui_kit::*;
use std::time::Duration;

fn detect_shift_label(timestamp: Option<&str>) -> &'static str {
    let hour = timestamp
        .and_then(|ts| ts.split_once(' ').map(|(_, h)| h))
        .and_then(|h| h.get(0..2))
        .and_then(|hh| hh.parse::<u32>().ok())
        .unwrap_or_else(|| Local::now().format("%H").to_string().parse().unwrap_or(12));
    match hour {
        5..=12 => "Turno Mañana",
        13..=18 => "Turno Tarde",
        _ => "Turno Noche",
    }
}

/// Vista dedicada cuando la caja está CERRADA:
/// - Arriba a la derecha: botón grande `Aperturar tu Caja` (abre el Pinpad 0.00).
/// - Al centro: resumen amplio y limpio del último cierre de caja (sin KPIs ni gráficas).
pub fn render_closed_cash_screen(view: &CashView, cx: &mut Context<CashView>) -> impl IntoElement {
    let p = Palette::at_zone(cx, 0.30);
    let ok_green = rgb(SUCCESS_COLOR);
    let danger_red = rgb(DANGER_COLOR);

    let stat_tile = |icon: IconName, label: &'static str, value: String, accent: Option<Hsla>| {
        v_flex()
            .flex_1()
            .min_w(px(180.0))
            .p_4()
            .rounded_xl()
            .bg(p.surface_inset)
            .border_1()
            .border_color(p.border)
            .gap_1p5()
            .child(
                h_flex()
                    .items_center()
                    .gap_1p5()
                    .child(AppIcon::new(icon).size(px(15.0)).color(p.primary))
                    .child(
                        div()
                            .text_xs()
                            .font_semibold()
                            .text_color(p.text_muted)
                            .child(label),
                    ),
            )
            .child(
                div()
                    .font_family(FONT_HEADING)
                    .text_lg()
                    .font_bold()
                    .text_color(accent.unwrap_or(p.text))
                    .child(value),
            )
    };

    // Cabecera superior con el botón grande "Aperturar tu Caja" arriba a la derecha
    let top_header = h_flex()
        .w_full()
        .items_center()
        .justify_between()
        .gap_4()
        .child(
            h_flex()
                .items_center()
                .gap_3()
                .child(
                    div()
                        .size(px(48.0))
                        .rounded_2xl()
                        .bg(p.surface)
                        .border_1()
                        .border_color(p.border)
                        .shadow_sm()
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(AppIcon::new(IconName::Wallet).size(px(24.0)).color(p.text_muted)),
                )
                .child(
                    v_flex()
                        .gap_0p5()
                        .child(
                            h_flex()
                                .items_center()
                                .gap_2()
                                .child(
                                    div()
                                        .font_family(FONT_HEADING)
                                        .text_2xl()
                                        .font_bold()
                                        .text_color(p.text)
                                        .child("Caja Cerrada"),
                                )
                                .child(Badge::new("SIN TURNO ACTIVO").neutral()),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(p.text_muted)
                                .child("Abre un nuevo turno para habilitar el control de caja y las estadísticas en vivo."),
                        ),
                ),
        )
        .child({
            let tour_glow = TourHighlight::is(cx, TourTarget::OpenCashButton);
            h_flex()
                .id("cash-btn-open-modal")
                .relative()
                .cursor_pointer()
                .h(px(48.0))
                .px_6()
                .rounded_2xl()
                .bg(p.primary)
                .hover(move |s| s.bg(p.primary_hover))
                .active(move |s| s.bg(p.primary_active))
                .shadow_md()
                .items_center()
                .justify_center()
                .gap_2()
                .on_click(cx.listener(|this, _, _, cx| {
                    this.show_open_cash_pinpad(cx);
                }))
                .child(AppIcon::new(IconName::Plus).size(px(18.0)).color(rgb(0xffffff)))
                .child(
                    div()
                        .font_family(FONT_HEADING)
                        .text_sm()
                        .font_bold()
                        .text_color(rgb(0xffffff))
                        .child("Aperturar tu Caja"),
                )
                .children(tour_glow.then(|| {
                    div()
                        .absolute()
                        .inset_0()
                        .rounded_2xl()
                        .border_2()
                        .border_color(rgb(0xffffff))
                        .bg(hsla(0.0, 0.0, 1.0, 0.28))
                        .with_animation(
                            "tour-glow-open-cash",
                            Animation::new(Duration::from_millis(950)).repeat(),
                            |el, d| {
                                let wave = (d * std::f32::consts::PI).sin();
                                el.opacity(0.15 + 0.85 * wave)
                            },
                        )
                }))
        });

    let last_close_card = if let Some(last) = view.closed_sessions.first() {
        let closed_at = last.closed_at.as_deref().unwrap_or("—").to_string();
        let closing_amt = last.closing_amount.unwrap_or(0.0);
        let diff = last.difference;
        let shift = if last.shift_name.is_empty() {
            detect_shift_label(Some(&last.opened_at)).to_string()
        } else {
            last.shift_name.clone()
        };
        let user_label = if last.user_name.is_empty() {
            "Cajero Principal".to_string()
        } else {
            last.user_name.clone()
        };

        v_flex()
            .w_full()
            .p_6()
            .rounded_2xl()
            .bg(p.surface)
            .border_1()
            .border_color(p.border)
            .shadow_sm()
            .gap_5()
            .child(
                h_flex()
                    .w_full()
                    .pb_4()
                    .border_b_1()
                    .border_color(p.border)
                    .items_center()
                    .justify_between()
                    .child(
                        v_flex()
                            .gap_1()
                            .child(
                                div()
                                    .text_xs()
                                    .font_bold()
                                    .text_color(p.primary)
                                    .child("RESUMEN DEL ÚLTIMO CIERRE"),
                            )
                            .child(
                                h_flex()
                                    .items_center()
                                    .gap_2p5()
                                    .child(
                                        div()
                                            .font_family(FONT_HEADING)
                                            .text_2xl()
                                            .font_bold()
                                            .text_color(p.text)
                                            .child(format!("Caja #{:02}", last.id)),
                                    )
                                    .child(Badge::new(shift).info()),
                            ),
                    )
                    .child(
                        v_flex()
                            .px_5()
                            .py_3()
                            .rounded_2xl()
                            .bg(p.primary_soft)
                            .border_1()
                            .border_color(p.primary_border)
                            .items_end()
                            .child(
                                div()
                                    .text_xs()
                                    .font_bold()
                                    .text_color(p.primary)
                                    .child("MONTO DE CIERRE"),
                            )
                            .child(
                                div()
                                    .font_family(FONT_HEADING)
                                    .text_3xl()
                                    .font_bold()
                                    .text_color(p.text)
                                    .child(format_soles(closing_amt)),
                            ),
                    ),
            )
            // Fila 1 de datos grandes
            .child(
                h_flex()
                    .w_full()
                    .gap_3()
                    .flex_wrap()
                    .child(stat_tile(
                        IconName::Calendar,
                        "Fecha de cierre",
                        closed_at,
                        None,
                    ))
                    .child(stat_tile(
                        IconName::Clock,
                        "Fecha de apertura",
                        last.opened_at.clone(),
                        None,
                    ))
                    .child(stat_tile(
                        IconName::User,
                        "Usuario responsable",
                        user_label,
                        None,
                    )),
            )
            // Fila 2 de montos y ventas del turno cerrado (snapshot guardado en BD)
            .child(
                h_flex()
                    .w_full()
                    .gap_3()
                    .flex_wrap()
                    .child(stat_tile(
                        IconName::Banknote,
                        "Fondo inicial",
                        format_soles(last.opening_amount),
                        None,
                    ))
                    .child(stat_tile(
                        IconName::Receipt,
                        "Ventas del turno",
                        format!(
                            "{} ({} vtas.)",
                            format_soles(last.total_sales),
                            last.sales_count
                        ),
                        Some(p.primary),
                    ))
                    .child(stat_tile(
                        IconName::TrendingUp,
                        "Cuadre (diferencia)",
                        format!("{}{}", if diff >= 0.0 { "+" } else { "" }, format_soles(diff)),
                        Some(if diff >= 0.0 {
                            ok_green.into()
                        } else {
                            danger_red.into()
                        }),
                    )),
            )
            .children((!last.notes.trim().is_empty()).then(|| {
                h_flex()
                    .w_full()
                    .px_4()
                    .py_3()
                    .rounded_xl()
                    .bg(p.surface_inset)
                    .border_1()
                    .border_color(p.border)
                    .items_center()
                    .gap_2()
                    .text_xs()
                    .child(div().font_bold().text_color(p.text).child("Notas:"))
                    .child(div().text_color(p.text_muted).child(last.notes.clone()))
            }))
            .into_any_element()
    } else {
        v_flex()
            .w_full()
            .py_12()
            .px_6()
            .rounded_2xl()
            .bg(p.surface)
            .border_1()
            .border_color(p.border)
            .shadow_sm()
            .items_center()
            .gap_3()
            .child(
                div()
                    .size(px(64.0))
                    .rounded_2xl()
                    .bg(p.primary_soft)
                    .border_1()
                    .border_color(p.primary_border)
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(AppIcon::new(IconName::Wallet).size(px(30.0)).color(p.primary)),
            )
            .child(
                div()
                    .font_family(FONT_HEADING)
                    .text_xl()
                    .font_bold()
                    .text_color(p.text)
                    .child("Aún no hay cierres de caja registrados"),
            )
            .child(
                div()
                    .text_sm()
                    .text_color(p.text_muted)
                    .child("Presiona «Aperturar tu Caja» arriba a la derecha para iniciar tu primer turno."),
            )
            .into_any_element()
    };

    div()
        .id("cash-closed-screen")
        .size_full()
        .min_h_0()
        .bg(p.canvas)
        .overflow_y_scroll()
        .p_6()
        .child(
            v_flex()
                .w_full()
                .max_w(px(1080.0))
                .mx_auto()
                .gap_5()
                .child(top_header)
                .child(last_close_card),
        )
}

/// Panel Hero principal cuando la caja está ABIERTA:
/// muestra en grande CAJA #N, TOTAL EN CAJA, apertura, fecha, usuario, turno y cierre.
pub fn render_open_register_hero(view: &CashView, cx: &mut Context<CashView>) -> impl IntoElement {
    let p = Palette::at_zone(cx, 0.20);
    let summary = &view.session_summary;
    let danger_red = rgb(DANGER_COLOR);

    let Some(session) = view.open_session.as_ref() else {
        return div().into_any_element();
    };
    let shift = if session.shift_name.is_empty() {
        detect_shift_label(Some(&session.opened_at)).to_string()
    } else {
        session.shift_name.clone()
    };
    let user_label = if session.user_name.is_empty() {
        "Cajero Principal".to_string()
    } else {
        session.user_name.clone()
    };

    let meta_chip = |icon: IconName, label: &'static str, value: String| {
        h_flex()
            .px_3()
            .py_2()
            .rounded_xl()
            .bg(p.surface_inset)
            .border_1()
            .border_color(p.border)
            .items_center()
            .gap_2()
            .child(AppIcon::new(icon).size(px(15.0)).color(p.primary))
            .child(
                v_flex()
                    .child(div().text_xs().text_color(p.text_muted).child(label))
                    .child(
                        div()
                            .text_xs()
                            .font_bold()
                            .text_color(p.text)
                            .child(value),
                    ),
            )
    };

    let left_col = v_flex()
        .flex_1()
        .min_w_0()
        .p_5()
        .rounded_2xl()
        .bg(p.surface)
        .border_1()
        .border_color(p.border)
        .shadow_sm()
        .justify_between()
        .gap_4()
        .child(
            v_flex()
                .gap_3()
                .child(
                    h_flex()
                        .items_center()
                        .gap_2p5()
                        .child(
                            div()
                                .size(px(44.0))
                                .rounded_xl()
                                .bg(p.primary_soft)
                                .border_1()
                                .border_color(p.primary_border)
                                .flex()
                                .items_center()
                                .justify_center()
                                .child(
                                    AppIcon::new(IconName::Wallet)
                                        .size(px(22.0))
                                        .color(p.primary),
                                ),
                        )
                        .child(
                            v_flex()
                                .child(
                                    h_flex()
                                        .items_center()
                                        .gap_2()
                                        .child(
                                            div()
                                                .font_family(FONT_HEADING)
                                                .text_2xl()
                                                .font_bold()
                                                .text_color(p.text)
                                                .child(format!("CAJA #{:02}", session.id)),
                                        )
                                        .child(Badge::new("ABIERTA").success()),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(p.text_muted)
                                        .child("Caja registradora principal en operación"),
                                ),
                        ),
                )
                .child(
                    h_flex()
                        .gap_2()
                        .flex_wrap()
                        .child(meta_chip(
                            IconName::Banknote,
                            "Apertura",
                            format_soles(session.opening_amount),
                        ))
                        .child(meta_chip(
                            IconName::Calendar,
                            "Fecha y hora",
                            session.opened_at.clone(),
                        ))
                        .child(meta_chip(IconName::User, "Usuario", user_label))
                        .child(meta_chip(IconName::Clock, "Turno", shift)),
                ),
        )
        .child(
            h_flex()
                .w_full()
                .pt_3()
                .border_t_1()
                .border_color(p.border)
                .items_center()
                .gap_2p5()
                .child(
                    div()
                        .text_xs()
                        .font_semibold()
                        .text_color(p.text_muted)
                        .child("Datos de cierre:"),
                )
                .child(div().w(px(190.0)).child(Input::new(&view.close_cash_input)))
                .child(div().flex_1().child(Input::new(&view.close_notes_input))),
        );

    // Columna derecha independiente:
    // 1. Arriba: Botón grande FULL ROJO sólido "Cerrar Caja" con texto e ícono blancos
    // 2. Abajo: Card destacada "TOTAL EN CAJA"
    let right_col = v_flex()
        .w(px(300.0))
        .flex_shrink_0()
        .gap_3()
        .child(
            h_flex()
                .id("cash-btn-close")
                .w_full()
                .h(px(52.0))
                .cursor_pointer()
                .rounded_2xl()
                .bg(danger_red)
                .hover(|s| s.bg(rgb(0xb91c1c)))
                .active(|s| s.bg(rgb(0x991b1b)))
                .shadow_md()
                .items_center()
                .justify_center()
                .gap_2()
                .on_click(cx.listener(|this, _, window, cx| {
                    this.confirm_close_register(window, cx);
                }))
                .child(
                    AppIcon::new(IconName::CircleX)
                        .size(px(18.0))
                        .color(rgb(0xffffff)),
                )
                .child(
                    div()
                        .font_family(FONT_HEADING)
                        .text_base()
                        .font_bold()
                        .text_color(rgb(0xffffff))
                        .child("Cerrar Caja"),
                ),
        )
        .child(
            v_flex()
                .flex_1()
                .w_full()
                .px_5()
                .py_4()
                .rounded_2xl()
                .bg(p.primary_soft)
                .border_1()
                .border_color(p.primary_border)
                .shadow_sm()
                .justify_center()
                .items_end()
                .gap_0p5()
                .child(
                    div()
                        .text_xs()
                        .font_bold()
                        .text_color(p.primary)
                        .child("TOTAL EN CAJA"),
                )
                .child(
                    div()
                        .font_family(FONT_HEADING)
                        .text_3xl()
                        .font_bold()
                        .text_color(p.text)
                        .child(format_soles(summary.expected_cash)),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(p.text_muted)
                        .child(if summary.credits_collected > 0.0 {
                            format!(
                                "Apertura {} + Efec. {} + Fiados {}",
                                format_soles(session.opening_amount),
                                format_soles(summary.cash_sales),
                                format_soles(summary.credits_collected)
                            )
                        } else {
                            format!(
                                "Apertura {} + Efec. {}",
                                format_soles(session.opening_amount),
                                format_soles(summary.cash_sales)
                            )
                        }),
                ),
        );

    h_flex()
        .w_full()
        .gap_3()
        .items_stretch()
        .child(left_col)
        .child(right_col)
        .into_any_element()
}
