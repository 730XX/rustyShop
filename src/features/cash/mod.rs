mod register_panel;
mod sales_history;

use crate::domain::cash::{CashMovement, CashSession};
use crate::domain::money::{format_soles, parse_money};
use crate::domain::sale::{SaleItemRecord, SaleRecord};
use crate::infra::ticket::format_ticket_text;
use crate::state::store::{AppStore, StoreEvent};
use crate::ui::tokens::{INFO_COLOR, PURPLE_COLOR, SUCCESS_COLOR, WARNING_COLOR};
use crate::ui::{AppIcon, KpiCard};
use gpui_kit::assets::IconName;
use gpui_kit::component::input::InputState;
use gpui_kit::component::{ActiveTheme as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::*;

pub struct CashView {
    pub store: Entity<AppStore>,
    pub recent_sales: Vec<SaleRecord>,
    pub open_session: Option<CashSession>,
    pub movements: Vec<CashMovement>,
    pub preview_ticket: Option<(SaleRecord, Vec<SaleItemRecord>, String)>,
    pub open_cash_input: Entity<InputState>,
    pub close_cash_input: Entity<InputState>,
    pub close_notes_input: Entity<InputState>,
    pub move_amount_input: Entity<InputState>,
    pub move_desc_input: Entity<InputState>,
    pub move_kind: String,
    _subscriptions: Vec<Subscription>,
}

impl CashView {
    pub fn new(store: Entity<AppStore>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let open_cash_input =
            cx.new(|cx| InputState::new(window, cx).placeholder("Fondo inicial S/ (ej. 50.00)"));
        let close_cash_input =
            cx.new(|cx| InputState::new(window, cx).placeholder("Efectivo contado S/"));
        let close_notes_input =
            cx.new(|cx| InputState::new(window, cx).placeholder("Notas del cierre (opcional)"));
        let move_amount_input =
            cx.new(|cx| InputState::new(window, cx).placeholder("Monto S/"));
        let move_desc_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder("Motivo (ej. Pago distribuidor gaseosas)")
        });

        let sub_store = cx.subscribe(&store, |this, _, event: &StoreEvent, cx| {
            if matches!(event, StoreEvent::DataChanged) {
                this.reload(cx);
                cx.notify();
            }
        });

        let mut view = Self {
            store,
            recent_sales: Vec::new(),
            open_session: None,
            movements: Vec::new(),
            preview_ticket: None,
            open_cash_input,
            close_cash_input,
            close_notes_input,
            move_amount_input,
            move_desc_input,
            move_kind: "Egreso".to_string(),
            _subscriptions: vec![sub_store],
        };
        view.reload(cx);
        view
    }

    pub fn reload(&mut self, cx: &App) {
        let db = self.store.read(cx).db();
        self.recent_sales = db.list_recent_sales(40).unwrap_or_default();
        self.open_session = db.get_open_cash_session().ok().flatten();
        if let Some(ref s) = self.open_session {
            self.movements = db.list_cash_movements(s.id).unwrap_or_default();
        } else {
            self.movements.clear();
        }
    }

    pub fn open_register(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let amount = parse_money(&self.open_cash_input.read(cx).value());
        let res = self.store.read(cx).db().open_cash_session(amount);
        match res {
            Ok(_) => {
                self.open_cash_input
                    .update(cx, |s, cx| s.set_value("", window, cx));
                self.store.update(cx, |s, cx| {
                    s.notify_data_changed(cx);
                    s.toast_ok(
                        format!("Caja abierta con fondo inicial de {}.", format_soles(amount)),
                        cx,
                    );
                });
            }
            Err(e) => self
                .store
                .update(cx, |s, cx| s.toast_err(format!("Error abriendo caja: {e}"), cx)),
        }
    }

    pub fn add_movement(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(session) = self.open_session.as_ref() else {
            self.store
                .update(cx, |s, cx| s.toast_err("Abre una caja primero.", cx));
            return;
        };
        let amount = parse_money(&self.move_amount_input.read(cx).value());
        let desc = self.move_desc_input.read(cx).value().trim().to_string();
        if amount <= 0.0 || desc.is_empty() {
            self.store.update(cx, |s, cx| {
                s.toast_err("Ingresa un monto válido (> 0) y un motivo.", cx)
            });
            return;
        }

        let res = self
            .store
            .read(cx)
            .db()
            .add_cash_movement(session.id, &self.move_kind, amount, &desc);
        match res {
            Ok(_) => {
                self.move_amount_input
                    .update(cx, |s, cx| s.set_value("", window, cx));
                self.move_desc_input
                    .update(cx, |s, cx| s.set_value("", window, cx));
                let kind = self.move_kind.clone();
                self.store.update(cx, |s, cx| {
                    s.notify_data_changed(cx);
                    s.toast_ok(format!("{kind} registrado: {}", format_soles(amount)), cx);
                });
            }
            Err(e) => self.store.update(cx, |s, cx| {
                s.toast_err(format!("Error registrando movimiento: {e}"), cx)
            }),
        }
    }

    pub fn close_register(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(session) = self.open_session.as_ref() else {
            return;
        };
        let expected = self.store.read(cx).daily_summary.expected_cash;
        let raw = self.close_cash_input.read(cx).value().trim().to_string();
        let counted = if raw.is_empty() {
            expected
        } else {
            parse_money(&raw)
        };
        let notes = self.close_notes_input.read(cx).value().trim().to_string();
        let diff = counted - expected;

        let res = self
            .store
            .read(cx)
            .db()
            .close_cash_session(session.id, counted, &notes);
        match res {
            Ok(_) => {
                self.close_cash_input
                    .update(cx, |s, cx| s.set_value("", window, cx));
                self.close_notes_input
                    .update(cx, |s, cx| s.set_value("", window, cx));
                let diff_txt = if diff.abs() < 0.01 {
                    "Cuadre exacto".to_string()
                } else if diff > 0.0 {
                    format!("Sobrante {}", format_soles(diff))
                } else {
                    format!("Faltante {}", format_soles(diff.abs()))
                };
                self.store.update(cx, |s, cx| {
                    s.notify_data_changed(cx);
                    s.toast_ok(
                        format!("Caja cerrada con {} ({diff_txt}).", format_soles(counted)),
                        cx,
                    );
                });
            }
            Err(e) => self
                .store
                .update(cx, |s, cx| s.toast_err(format!("Error cerrando caja: {e}"), cx)),
        }
    }

    pub fn open_ticket(&mut self, sale: SaleRecord, cx: &mut Context<Self>) {
        let items = self.store.read(cx).db().get_sale_items(sale.id);
        if let Ok(items) = items {
            let txt = format_ticket_text(&sale, &items);
            self.preview_ticket = Some((sale, items, txt));
            cx.notify();
        }
    }
}

impl Render for CashView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme().clone();
        let s = self.store.read(cx).daily_summary.clone();

        let kpis = h_flex()
            .w_full()
            .gap_3()
            .child(KpiCard::new(
                "VENTAS DE HOY",
                format_soles(s.total_sales),
                format!("{} venta(s) registrada(s)", s.sales_count),
                rgb(INFO_COLOR),
                IconName::Receipt,
            ))
            .child(KpiCard::new(
                "GANANCIA NETA",
                format_soles(s.net_profit),
                format!("Costo mercadería: {}", format_soles(s.total_cost)),
                rgb(SUCCESS_COLOR),
                IconName::TrendingUp,
            ))
            .child(KpiCard::new(
                "EFECTIVO EN CAJA",
                format_soles(s.expected_cash),
                format!("Fondo inicial: {}", format_soles(s.opening_amount)),
                rgb(WARNING_COLOR),
                IconName::Banknote,
            ))
            .child(KpiCard::new(
                "MOVIMIENTOS",
                format!(
                    "+{} / -{}",
                    format_soles(s.manual_in),
                    format_soles(s.manual_out)
                ),
                "Ingresos y egresos del turno",
                rgb(PURPLE_COLOR),
                IconName::Coins,
            ));

        let method_pill = |icon: IconName, label: &'static str, val: f64| {
            h_flex()
                .items_center()
                .gap_1p5()
                .child(
                    AppIcon::new(icon)
                        .size(px(14.0))
                        .color(theme.muted_foreground),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(theme.muted_foreground)
                        .child(label),
                )
                .child(
                    div()
                        .text_sm()
                        .font_semibold()
                        .text_color(theme.foreground)
                        .child(format_soles(val)),
                )
        };

        let breakdown = h_flex()
            .w_full()
            .px_4()
            .py_2p5()
            .rounded_xl()
            .bg(theme.secondary)
            .border_1()
            .border_color(theme.border)
            .items_center()
            .gap_6()
            .child(
                div()
                    .text_xs()
                    .font_semibold()
                    .text_color(theme.muted_foreground)
                    .child("DESGLOSE DEL DÍA"),
            )
            .child(method_pill(IconName::Banknote, "Efectivo:", s.cash_sales))
            .child(method_pill(
                IconName::Smartphone,
                "Yape / Plin:",
                s.yape_sales,
            ))
            .child(method_pill(IconName::CreditCard, "Tarjeta:", s.card_sales));

        v_flex()
            .size_full()
            .min_h_0()
            .p_4()
            .gap_4()
            .child(kpis)
            .child(breakdown)
            .child(
                h_flex()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .gap_4()
                    .child(register_panel::render_register_panel(self, cx))
                    .child(sales_history::render_sales_history(self, cx)),
            )
    }
}
