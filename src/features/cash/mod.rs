mod charts_panel;
mod register_panel;
mod sales_history;

use crate::domain::cash::{
    CashMovement, CashSession, CategorySalesStat, CreditEntry, DailySummary, ProductSalesStat,
};
use crate::domain::money::{format_soles, parse_money};
use crate::domain::sale::{SaleItemRecord, SaleRecord};
use crate::infra::config::UiConfig;
use crate::infra::ticket::format_ticket_text;
use crate::state::store::{AppStore, StoreEvent};
use crate::ui::tokens::{INFO_COLOR, PURPLE_COLOR, Palette, SUCCESS_COLOR, WARNING_COLOR};
use crate::ui::{
    ActionLottieKind, ActionLottiePayload, AlertData, CashOpenAnimationOverlay, ConfirmData,
    KpiCard, OpenCashPinpadModal,
};
use gpui_kit::assets::IconName;
use gpui_kit::component::input::InputState;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CashHistoryTab {
    Fiados,
    Sales,
    Movements,
    ClosedSessions,
}

impl CashHistoryTab {
    pub fn index(self) -> usize {
        match self {
            CashHistoryTab::Fiados => 0,
            CashHistoryTab::Sales => 1,
            CashHistoryTab::Movements => 2,
            CashHistoryTab::ClosedSessions => 3,
        }
    }
}

pub struct CashView {
    pub store: Entity<AppStore>,
    pub recent_sales: Vec<SaleRecord>,
    pub movements: Vec<CashMovement>,
    pub closed_sessions: Vec<CashSession>,
    pub open_session: Option<CashSession>,
    pub session_summary: DailySummary,
    pub pending_credits: Vec<CreditEntry>,
    pub top_products: Vec<ProductSalesStat>,
    pub category_sales: Vec<CategorySalesStat>,
    pub preview_ticket: Option<(SaleRecord, Vec<SaleItemRecord>, String)>,
    pub prev_hist_tab: CashHistoryTab,
    pub hist_tab: CashHistoryTab,
    pub hist_tab_seq: usize,
    pub open_anim: Entity<CashOpenAnimationOverlay>,
    pub open_modal: Entity<OpenCashPinpadModal>,
    pub close_cash_input: Entity<InputState>,
    pub close_notes_input: Entity<InputState>,
    pub credit_customer_input: Entity<InputState>,
    pub credit_note_input: Entity<InputState>,
    pub credit_amount_input: Entity<InputState>,
    pub mov_is_income: bool,
    pub mov_desc_input: Entity<InputState>,
    pub mov_amount_input: Entity<InputState>,
    _subscriptions: Vec<Subscription>,
}

impl CashView {
    pub fn new(
        store: Entity<AppStore>,
        open_anim: Entity<CashOpenAnimationOverlay>,
        open_modal: Entity<OpenCashPinpadModal>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let close_cash_input =
            cx.new(|cx| InputState::new(window, cx).placeholder("Efectivo contado S/"));
        let close_notes_input =
            cx.new(|cx| InputState::new(window, cx).placeholder("Notas del cierre (opcional)"));
        let credit_customer_input =
            cx.new(|cx| InputState::new(window, cx).placeholder("Nombre del cliente..."));
        let credit_note_input =
            cx.new(|cx| InputState::new(window, cx).placeholder("Detalle (ej. 2 gaseosas + pan)"));
        let credit_amount_input =
            cx.new(|cx| InputState::new(window, cx).placeholder("Monto S/"));
        let mov_desc_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder("Concepto (ej. Pago proveedor gaseosas)")
        });
        let mov_amount_input =
            cx.new(|cx| InputState::new(window, cx).placeholder("Monto S/"));

        let sub_store = cx.subscribe(&store, |this, _, event: &StoreEvent, cx| {
            if matches!(event, StoreEvent::DataChanged) {
                this.reload(cx);
                cx.notify();
            }
        });

        let mut view = Self {
            store,
            recent_sales: Vec::new(),
            movements: Vec::new(),
            closed_sessions: Vec::new(),
            open_session: None,
            session_summary: DailySummary::default(),
            pending_credits: Vec::new(),
            top_products: Vec::new(),
            category_sales: Vec::new(),
            preview_ticket: None,
            prev_hist_tab: CashHistoryTab::Fiados,
            hist_tab: CashHistoryTab::Fiados,
            hist_tab_seq: 1,
            open_anim,
            open_modal,
            close_cash_input,
            close_notes_input,
            credit_customer_input,
            credit_note_input,
            credit_amount_input,
            mov_is_income: false,
            mov_desc_input,
            mov_amount_input,
            _subscriptions: vec![sub_store],
        };
        view.reload(cx);
        view
    }

    pub fn switch_hist_tab(&mut self, tab: CashHistoryTab, cx: &mut Context<Self>) {
        if self.hist_tab != tab {
            self.prev_hist_tab = self.hist_tab;
            self.hist_tab = tab;
            self.hist_tab_seq += 1;
            self.preview_ticket = None;
            cx.notify();
        }
    }

    pub fn reload(&mut self, cx: &App) {
        let db = self.store.read(cx).db();
        self.closed_sessions = db.list_closed_sessions(20).unwrap_or_default();
        self.open_session = db.get_open_cash_session().ok().flatten();
        self.pending_credits = db.list_pending_credits().unwrap_or_default();

        if let Some(sess) = self.open_session.as_ref() {
            self.session_summary = db.get_session_summary(sess.id).unwrap_or_default();
            self.recent_sales = db.list_sales_for_session(sess.id, 30).unwrap_or_default();
            self.movements = db.list_cash_movements(sess.id).unwrap_or_default();
            self.top_products = db.top_products_for_session(sess.id, 6).unwrap_or_default();
            self.category_sales = db
                .sales_by_category_for_session(sess.id)
                .unwrap_or_default();
        } else {
            self.session_summary = DailySummary::default();
            self.recent_sales.clear();
            self.movements.clear();
            self.top_products.clear();
            self.category_sales.clear();
        }
    }

    pub fn show_open_cash_pinpad(&mut self, cx: &mut Context<Self>) {
        let store = self.store.clone();
        let open_anim = self.open_anim.clone();
        self.open_modal.update(cx, |modal, cx| {
            modal.show(
                move |amount, cx| {
                    let user_name = store.read(cx).rules.active_user_name.clone();
                    let res = store.read(cx).db().open_cash_session(amount, &user_name);
                    match res {
                        Ok(_) => {
                            if UiConfig::get(cx).anim_lottie_cash {
                                open_anim.update(cx, |anim, cx| anim.trigger(amount, cx));
                            }
                            store.update(cx, |s, cx| {
                                s.notify_data_changed(cx);
                                s.toast_ok(
                                    format!("Caja abierta con {}", format_soles(amount)),
                                    cx,
                                );
                            });
                        }
                        Err(e) => {
                            store.update(cx, |s, cx| {
                                s.toast_err(format!("Error abriendo caja: {e}"), cx)
                            });
                        }
                    }
                },
                cx,
            );
        });
    }

    pub fn confirm_close_register(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(session) = self.open_session.clone() else {
            return;
        };
        let expected = self.session_summary.expected_cash;
        let counted_raw = self.close_cash_input.read(cx).value().trim().to_string();
        let counted = if counted_raw.is_empty() {
            expected
        } else {
            parse_money(&counted_raw)
        };
        let notes = self.close_notes_input.read(cx).value().trim().to_string();
        let diff = counted - expected;
        let diff_msg = if diff.abs() < 0.005 {
            "Cuadre exacto (S/ 0.00)".to_string()
        } else if diff > 0.0 {
            format!("Sobrante: +{}", format_soles(diff))
        } else {
            format!("Faltante: {}", format_soles(diff))
        };

        let store = self.store.clone();
        let close_in = self.close_cash_input.clone();
        let notes_in = self.close_notes_input.clone();
        let wh = window.window_handle();

        self.store.update(cx, |s, cx| {
            s.confirm(
                ConfirmData::danger(
                    format!("¿Cerrar Caja #{:02}?", session.id),
                    format!(
                        "Esperado: {} · Contado: {}\n{}",
                        format_soles(expected),
                        format_soles(counted),
                        diff_msg
                    ),
                    "Sí, cerrar caja",
                ),
                move |cx| {
                    if store
                        .read(cx)
                        .db()
                        .close_cash_session(session.id, counted, &notes)
                        .is_ok()
                    {
                        let _ = cx.update_window(wh, |_, window, cx| {
                            close_in.update(cx, |s, cx| s.set_value("", window, cx));
                            notes_in.update(cx, |s, cx| s.set_value("", window, cx));
                        });
                        store.update(cx, |s, cx| {
                            s.notify_data_changed(cx);
                            s.play_action_lottie(
                                ActionLottiePayload {
                                    kind: ActionLottieKind::CashClose,
                                    title: format!("Caja #{:02} cerrada con éxito", session.id),
                                    subtitle: format!(
                                        "Contado: {} · Esperado: {} · {diff_msg}",
                                        format_soles(counted),
                                        format_soles(expected)
                                    ),
                                    badge: "Arqueo Finalizado".to_string(),
                                    auto_dismiss_ms: None,
                                },
                                cx,
                            );
                            s.toast_ok(
                                format!(
                                    "Caja #{:02} cerrada — Contado {}",
                                    session.id,
                                    format_soles(counted)
                                ),
                                cx,
                            );
                        });
                    }
                },
                cx,
            );
        });
    }

    pub fn add_credit_entry(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let customer = self.credit_customer_input.read(cx).value().trim().to_string();
        let note = self.credit_note_input.read(cx).value().trim().to_string();
        let amount = parse_money(&self.credit_amount_input.read(cx).value());

        if customer.is_empty() {
            self.store
                .update(cx, |s, cx| s.toast_err("Ingresa el nombre del cliente.", cx));
            return;
        }
        if amount <= 0.0 {
            self.store
                .update(cx, |s, cx| s.toast_err("El monto fiado debe ser mayor a S/ 0.00.", cx));
            return;
        }

        let created_sess_id = self.open_session.as_ref().map(|s| s.id);
        let res = self
            .store
            .read(cx)
            .db()
            .add_credit(&customer, &note, amount, created_sess_id);
        match res {
            Ok(_) => {
                self.credit_customer_input
                    .update(cx, |s, cx| s.set_value("", window, cx));
                self.credit_note_input
                    .update(cx, |s, cx| s.set_value("", window, cx));
                self.credit_amount_input
                    .update(cx, |s, cx| s.set_value("", window, cx));
                self.store.update(cx, |s, cx| {
                    s.notify_data_changed(cx);
                    s.toast_ok(
                        format!("Fiado de {} registrado para {customer}.", format_soles(amount)),
                        cx,
                    );
                });
            }
            Err(e) => {
                self.store.update(cx, |s, cx| {
                    s.toast_err(format!("Error registrando fiado: {e}"), cx)
                });
            }
        }
    }

    pub fn add_manual_movement(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(session_id) = self.open_session.as_ref().map(|s| s.id) else {
            self.store.update(cx, |s, cx| {
                s.alert(
                    AlertData::warning(
                        "Caja cerrada",
                        "Debes aperturar tu caja para registrar ingresos o egresos.",
                    ),
                    cx,
                );
            });
            return;
        };
        let desc = self.mov_desc_input.read(cx).value().trim().to_string();
        let amount = parse_money(&self.mov_amount_input.read(cx).value());
        if desc.is_empty() {
            self.store
                .update(cx, |s, cx| s.toast_err("Ingresa un concepto o motivo.", cx));
            return;
        }
        if amount <= 0.0 {
            self.store
                .update(cx, |s, cx| s.toast_err("El monto debe ser mayor a S/ 0.00.", cx));
            return;
        }
        let kind = if self.mov_is_income { "Ingreso" } else { "Egreso" };
        let res = self
            .store
            .read(cx)
            .db()
            .add_cash_movement(session_id, kind, amount, &desc);
        match res {
            Ok(_) => {
                self.mov_desc_input
                    .update(cx, |s, cx| s.set_value("", window, cx));
                self.mov_amount_input
                    .update(cx, |s, cx| s.set_value("", window, cx));
                self.store.update(cx, |s, cx| {
                    s.notify_data_changed(cx);
                    s.play_action_lottie(
                        ActionLottiePayload {
                            kind: ActionLottieKind::CashMovement,
                            title: format!("{kind} registrado"),
                            subtitle: format!("{} · {desc}", format_soles(amount)),
                            badge: kind.to_string(),
                            auto_dismiss_ms: Some(1650),
                        },
                        cx,
                    );
                    s.toast_ok(format!("{kind} de {} registrado.", format_soles(amount)), cx);
                });
            }
            Err(e) => {
                self.store.update(cx, |s, cx| {
                    s.toast_err(format!("Error registrando movimiento: {e}"), cx)
                });
            }
        }
    }

    pub fn confirm_void_sale(&mut self, sale_id: i64, total: f64, cx: &mut Context<Self>) {
        let rules = self.store.read(cx).rules.clone();
        if !rules.is_owner && !rules.owner_pin.is_empty() {
            self.store.update(cx, |s, cx| {
                s.alert(
                    AlertData::warning(
                        "Permiso requerido",
                        "Solo el perfil Dueño puede anular ventas. Cambia a Dueño en Ajustes → Seguridad.",
                    ),
                    cx,
                );
            });
            return;
        }
        let store = self.store.clone();
        self.store.update(cx, |s, cx| {
            s.confirm(
                ConfirmData::danger(
                    format!("¿Anular Ticket #{:06}?", sale_id),
                    format!(
                        "Se devolverá el stock de los productos vendidos y se revertirán {} del cuadre de caja actual.",
                        format_soles(total)
                    ),
                    "Sí, anular venta",
                ),
                move |cx| {
                    let res = store.read(cx).db().void_sale(sale_id);
                    match res {
                        Ok(true) => store.update(cx, |s, cx| {
                            s.notify_data_changed(cx);
                            s.play_action_lottie(
                                ActionLottiePayload {
                                    kind: ActionLottieKind::SaleVoided,
                                    title: format!("Ticket #{:06} anulado", sale_id),
                                    subtitle: format!(
                                        "Stock devuelto y {} revertidos de caja.",
                                        format_soles(total)
                                    ),
                                    badge: "Venta Anulada".to_string(),
                                    auto_dismiss_ms: Some(1700),
                                },
                                cx,
                            );
                            s.toast_ok(
                                format!("Ticket #{:06} anulado y stock devuelto.", sale_id),
                                cx,
                            );
                        }),
                        Ok(false) => store.update(cx, |s, cx| {
                            s.toast_err("Esta venta ya fue anulada.", cx);
                        }),
                        Err(e) => store.update(cx, |s, cx| {
                            s.toast_err(format!("Error anulando venta: {e}"), cx);
                        }),
                    }
                },
                cx,
            );
        });
    }

    pub fn confirm_pay_credit(
        &mut self,
        id: i64,
        customer: String,
        amount: f64,
        cx: &mut Context<Self>,
    ) {
        let Some(session_id) = self.open_session.as_ref().map(|s| s.id) else {
            self.store.update(cx, |s, cx| {
                s.alert(
                    AlertData::warning(
                        "Caja cerrada",
                        "Debes aperturar tu caja primero para registrar el cobro del fiado.",
                    ),
                    cx,
                );
            });
            return;
        };
        let store = self.store.clone();
        self.store.update(cx, |s, cx| {
            s.confirm(
                ConfirmData::danger(
                    "¿Marcar fiado como cobrado?",
                    format!(
                        "Confirmar pago de {} por parte de {customer}. Este efectivo se sumará al total de la Caja #{:02}.",
                        format_soles(amount),
                        session_id
                    ),
                    "Sí, cobrar",
                ),
                move |cx| {
                    if store.read(cx).db().mark_credit_paid(id, session_id).is_ok() {
                        store.update(cx, |s, cx| {
                            s.notify_data_changed(cx);
                            s.toast_ok(
                                format!(
                                    "Fiado de {customer} ({}) sumado a Caja #{:02}.",
                                    format_soles(amount),
                                    session_id
                                ),
                                cx,
                            );
                        });
                    }
                },
                cx,
            );
        });
    }

    pub fn open_ticket_preview(&mut self, sale: SaleRecord, cx: &mut Context<Self>) {
        let res = self.store.read(cx).db().get_sale_items(sale.id);
        if let Ok(items) = res {
            let text = format_ticket_text(&sale, &items);
            self.preview_ticket = Some((sale, items, text));
            cx.notify();
        }
    }
}

impl Render for CashView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // Si la caja está cerrada, mostramos únicamente el resumen del último cierre
        // y el botón grande "Aperturar tu Caja" arriba a la derecha.
        if self.open_session.is_none() {
            return register_panel::render_closed_cash_screen(self, cx).into_any_element();
        }

        let p = Palette::at_zone(cx, 0.30);
        let s = &self.session_summary;
        let fiados_total: f64 = self.pending_credits.iter().map(|c| c.amount).sum();
        let fiados_count = self.pending_credits.len();
        let avg_ticket = if s.sales_count > 0 {
            s.total_sales / (s.sales_count as f64)
        } else {
            0.0
        };

        let show_profit = self.store.read(cx).rules.show_profit;
        let kpis = h_flex()
            .w_full()
            .gap_3()
            .child(KpiCard::new(
                "VENTAS DEL TURNO",
                format_soles(s.total_sales),
                format!(
                    "Efec {} · Yape {} · Tarj {}",
                    format_soles(s.cash_sales),
                    format_soles(s.yape_sales),
                    format_soles(s.card_sales)
                ),
                rgb(INFO_COLOR),
                IconName::Receipt,
            ))
            .child(KpiCard::new(
                "FIADOS POR COBRAR",
                format_soles(fiados_total),
                if s.credits_collected > 0.0 {
                    format!(
                        "{fiados_count} pend. · Cobrado hoy: {}",
                        format_soles(s.credits_collected)
                    )
                } else {
                    format!("{fiados_count} cliente(s) pendiente(s)")
                },
                rgb(WARNING_COLOR),
                IconName::Clock,
            ))
            .child(KpiCard::new(
                "N° DE TRANSACCIONES",
                format!("{}", s.sales_count),
                format!("Ticket promedio: {}", format_soles(avg_ticket)),
                rgb(PURPLE_COLOR),
                IconName::ShoppingBag,
            ))
            .children(show_profit.then(|| {
                KpiCard::new(
                    "GANANCIA NETA",
                    format_soles(s.net_profit),
                    format!("Costo mercadería: {}", format_soles(s.total_cost)),
                    rgb(SUCCESS_COLOR),
                    IconName::TrendingUp,
                )
            }));

        div()
            .id("cash-dashboard-scroll")
            .size_full()
            .min_h_0()
            .bg(p.canvas)
            .overflow_y_scroll()
            .p_4()
            .child(
                v_flex()
                    .w_full()
                    .gap_4()
                    .pb_6()
                    .child(register_panel::render_open_register_hero(self, cx))
                    .child(kpis)
                    .child(charts_panel::render_charts_section(self, cx))
                    .child(sales_history::render_bottom_tabs(self, cx)),
            )
            .into_any_element()
    }
}
