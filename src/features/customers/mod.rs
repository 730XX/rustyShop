use crate::domain::cash::CreditEntry;
use crate::domain::customer::{Customer, CustomerSummary};
use crate::domain::money::format_soles;
use crate::domain::sale::SaleRecord;
use crate::state::store::{AppStore, StoreEvent};
use crate::ui::tokens::{DANGER_COLOR, FONT_HEADING, Palette, SUCCESS_COLOR, WARNING_COLOR, tint_bg};
use crate::ui::{
    ActionLottieKind, ActionLottiePayload, AlertData, AppIcon, Badge, ConfirmData, CustomerModal,
    EmptyState, OpenCashPinpadModal, SearchBar,
};
use gpui_kit::assets::IconName;
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::component::{StyledExt as _, h_flex, v_flex};
use gpui_kit::*;

/// Módulo dedicado de Clientes y Fiados (independiente de si la caja está abierta o cerrada):
/// - Izquierda: buscador + listado de clientes ordenados por deuda pendiente.
/// - Derecha: perfil, deuda acumulada, abonos parciales / cobro total de fiados e historial de compras.
pub struct CustomersView {
    store: Entity<AppStore>,
    customer_modal: Entity<CustomerModal>,
    pinpad_modal: Entity<OpenCashPinpadModal>,
    search_input: Entity<InputState>,
    customers: Vec<CustomerSummary>,
    selected_id: Option<i64>,
    selected_credits: Vec<CreditEntry>,
    selected_sales: Vec<SaleRecord>,
    _subscriptions: Vec<Subscription>,
}

impl CustomersView {
    pub fn new(
        store: Entity<AppStore>,
        customer_modal: Entity<CustomerModal>,
        pinpad_modal: Entity<OpenCashPinpadModal>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let search_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder("Buscar cliente por nombre, DNI o teléfono...")
        });

        let sub_search = cx.subscribe_in(
            &search_input,
            window,
            |this, _, ev: &InputEvent, _, cx| {
                if matches!(ev, InputEvent::Change) {
                    this.reload(cx);
                    cx.notify();
                }
            },
        );

        let sub_store = cx.subscribe(&store, |this, _, ev: &StoreEvent, cx| {
            if matches!(ev, StoreEvent::DataChanged) {
                this.reload(cx);
                cx.notify();
            }
        });

        let mut view = Self {
            store,
            customer_modal,
            pinpad_modal,
            search_input,
            customers: Vec::new(),
            selected_id: None,
            selected_credits: Vec::new(),
            selected_sales: Vec::new(),
            _subscriptions: vec![sub_search, sub_store],
        };
        view.reload(cx);
        view
    }

    pub fn reload(&mut self, cx: &App) {
        let q = self.search_input.read(cx).value().trim().to_string();
        let db = self.store.read(cx).db();
        self.customers = db.list_customers_with_summary(&q).unwrap_or_default();

        if let Some(sel) = self.selected_id {
            if !self.customers.iter().any(|c| c.customer.id == sel) {
                self.selected_id = self.customers.first().map(|c| c.customer.id);
            }
        } else {
            self.selected_id = self.customers.first().map(|c| c.customer.id);
        }

        if let Some(cid) = self.selected_id {
            self.selected_credits = db
                .list_pending_credits_for_customer(cid)
                .unwrap_or_default();
            self.selected_sales = db.list_sales_for_customer(cid, 25).unwrap_or_default();
        } else {
            self.selected_credits.clear();
            self.selected_sales.clear();
        }
    }

    fn open_new_customer(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let store = self.store.clone();
        let view_entity = cx.entity().clone();
        self.customer_modal.update(cx, |modal, cx| {
            modal.show_with_prefill(
                "",
                window,
                move |cust, cx| {
                    view_entity.update(cx, |this, cx| {
                        this.selected_id = Some(cust.id);
                        this.reload(cx);
                        cx.notify();
                    });
                    store.update(cx, |s, cx| s.notify_data_changed(cx));
                },
                cx,
            );
        });
    }

    fn open_edit_customer(&mut self, customer: Customer, window: &mut Window, cx: &mut Context<Self>) {
        let store = self.store.clone();
        let view_entity = cx.entity().clone();
        self.customer_modal.update(cx, |modal, cx| {
            modal.show_edit(
                customer,
                window,
                move |updated, cx| {
                    view_entity.update(cx, |this, cx| {
                        this.selected_id = Some(updated.id);
                        this.reload(cx);
                        cx.notify();
                    });
                    store.update(cx, |s, cx| s.notify_data_changed(cx));
                },
                cx,
            );
        });
    }

    fn pay_partial_credit(&mut self, credit: CreditEntry, cx: &mut Context<Self>) {
        let open_session_id = self
            .store
            .read(cx)
            .db()
            .get_open_cash_session()
            .ok()
            .flatten()
            .map(|s| s.id);
        let Some(session_id) = open_session_id else {
            self.store.update(cx, |s, cx| {
                s.alert(
                    AlertData::warning(
                        "Caja cerrada",
                        "Debes aperturar tu caja primero para registrar el abono del cliente.",
                    ),
                    cx,
                );
            });
            return;
        };

        let store = self.store.clone();
        let credit_id = credit.id;
        let max_rem = credit.remaining();
        let cname = credit.customer.clone();
        self.pinpad_modal.update(cx, |modal, cx| {
            modal.show_amount_only(
                move |amount, cx| {
                    if amount <= 0.004 {
                        return;
                    }
                    let applied = amount.min(max_rem);
                    let res = store.read(cx).db().pay_credit(credit_id, applied, session_id);
                    match res {
                        Ok(rem) => store.update(cx, |s, cx| {
                            s.notify_data_changed(cx);
                            let sub = if rem <= 0.005 {
                                format!("Deuda cancelada ({}) para {cname}. Ingresó a caja.", format_soles(applied))
                            } else {
                                format!("Abono de {} para {cname}. Saldo restante: {}", format_soles(applied), format_soles(rem))
                            };
                            s.play_action_lottie(
                                ActionLottiePayload {
                                    kind: ActionLottieKind::CreditPaid,
                                    title: if rem <= 0.005 {
                                        "¡Fiado cancelado!".to_string()
                                    } else {
                                        "¡Abono registrado!".to_string()
                                    },
                                    subtitle: sub.clone(),
                                    badge: format_soles(applied),
                                    auto_dismiss_ms: Some(1700),
                                },
                                cx,
                            );
                            s.toast_ok(sub, cx);
                        }),
                        Err(e) => store.update(cx, |s, cx| {
                            s.toast_err(format!("Error registrando abono: {e}"), cx);
                        }),
                    }
                },
                cx,
            );
        });
    }

    fn pay_full_credit(&mut self, credit: CreditEntry, cx: &mut Context<Self>) {
        let open_session_id = self
            .store
            .read(cx)
            .db()
            .get_open_cash_session()
            .ok()
            .flatten()
            .map(|s| s.id);
        let Some(session_id) = open_session_id else {
            self.store.update(cx, |s, cx| {
                s.alert(
                    AlertData::warning(
                        "Caja cerrada",
                        "Debes aperturar tu caja primero para cobrar este fiado.",
                    ),
                    cx,
                );
            });
            return;
        };

        let store = self.store.clone();
        let cid = credit.id;
        let rem = credit.remaining();
        let cname = credit.customer.clone();
        self.store.update(cx, |s, cx| {
            s.confirm(
                ConfirmData::danger(
                    "¿Cobrar saldo completo?",
                    format!(
                        "Se cobrarán {} de {cname} y se sumarán al efectivo de la caja abierta.",
                        format_soles(rem)
                    ),
                    "Sí, cobrar todo",
                ),
                move |cx| {
                    let res = store.read(cx).db().pay_credit(cid, rem, session_id);
                    match res {
                        Ok(_) => store.update(cx, |s, cx| {
                            s.notify_data_changed(cx);
                            s.play_action_lottie(
                                ActionLottiePayload {
                                    kind: ActionLottieKind::CreditPaid,
                                    title: "¡Fiado cobrado!".to_string(),
                                    subtitle: format!(
                                        "{} de {cname} ingresaron a tu caja abierta.",
                                        format_soles(rem)
                                    ),
                                    badge: format_soles(rem),
                                    auto_dismiss_ms: Some(1700),
                                },
                                cx,
                            );
                            s.toast_ok(
                                format!("Cobrado {} de {cname}.", format_soles(rem)),
                                cx,
                            );
                        }),
                        Err(e) => store.update(cx, |s, cx| {
                            s.toast_err(format!("Error cobrando fiado: {e}"), cx);
                        }),
                    }
                },
                cx,
            );
        });
    }
}

impl Render for CustomersView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = Palette::at_zone(cx, 0.45);
        let ok_green = rgb(SUCCESS_COLOR);
        let warn_amber = rgb(WARNING_COLOR);
        let danger_red = rgb(DANGER_COLOR);

        let total_debt_all: f64 = self.customers.iter().map(|c| c.pending_debt).sum();
        let debtors_count = self.customers.iter().filter(|c| c.pending_debt > 0.005).count();

        // ─── COLUMNA IZQUIERDA: Lista de clientes ───────────────────────────
        let mut list_rows = v_flex().w_full().gap_1p5();
        if self.customers.is_empty() {
            list_rows = list_rows.child(
                div().p_4().child(
                    EmptyState::new("Sin clientes registrados")
                        .icon(IconName::User)
                        .subtitle("Registra clientes frecuentes para llevar control de ventas y fiados."),
                ),
            );
        } else {
            for (idx, item) in self.customers.iter().enumerate() {
                let cid = item.customer.id;
                let selected = self.selected_id == Some(cid);
                let has_debt = item.pending_debt > 0.005;
                list_rows = list_rows.child(
                    h_flex()
                        .id(("cust-list-row", idx))
                        .cursor_pointer()
                        .w_full()
                        .px_3p5()
                        .py_3()
                        .rounded_xl()
                        .bg(if selected { p.primary_soft } else { p.surface_inset })
                        .border_1()
                        .border_color(if selected { p.primary } else { p.border })
                        .hover(move |s| {
                            if selected {
                                s
                            } else {
                                s.bg(p.surface_hover).border_color(p.border_hover)
                            }
                        })
                        .items_center()
                        .justify_between()
                        .gap_2()
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.selected_id = Some(cid);
                            this.reload(cx);
                            cx.notify();
                        }))
                        .child(
                            v_flex()
                                .flex_1()
                                .min_w_0()
                                .gap_0p5()
                                .child(
                                    div()
                                        .text_sm()
                                        .font_bold()
                                        .text_color(if selected { p.primary } else { p.text })
                                        .child(item.customer.full_name()),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(p.text_muted)
                                        .child(if !item.customer.dni.is_empty() {
                                            format!(
                                                "DNI {} · {} compra(s)",
                                                item.customer.dni, item.sales_count
                                            )
                                        } else {
                                            format!("{} compra(s)", item.sales_count)
                                        }),
                                ),
                        )
                        .child(if has_debt {
                            div()
                                .px_2()
                                .py_1()
                                .rounded_lg()
                                .bg(tint_bg(warn_amber, 0.16))
                                .border_1()
                                .border_color(tint_bg(warn_amber, 0.38))
                                .text_xs()
                                .font_bold()
                                .text_color(warn_amber)
                                .child(format_soles(item.pending_debt))
                                .into_any_element()
                        } else {
                            Badge::new("Al día").success().into_any_element()
                        }),
                );
            }
        }

        let left_panel = v_flex()
            .w(px(370.0))
            .flex_shrink_0()
            .h_full()
            .min_h_0()
            .rounded_2xl()
            .bg(p.surface)
            .border_1()
            .border_color(p.border)
            .shadow_sm()
            .overflow_hidden()
            .child(
                v_flex()
                    .w_full()
                    .p_4()
                    .gap_3()
                    .border_b_1()
                    .border_color(p.border)
                    .child(
                        h_flex()
                            .w_full()
                            .items_center()
                            .justify_between()
                            .child(
                                v_flex()
                                    .child(
                                        div()
                                            .font_family(FONT_HEADING)
                                            .text_xl()
                                            .font_bold()
                                            .text_color(p.text)
                                            .child("Clientes y Fiados"),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(p.text_muted)
                                            .child(format!(
                                                "{} cliente(s) · {} con deuda ({})",
                                                self.customers.len(),
                                                debtors_count,
                                                format_soles(total_debt_all)
                                            )),
                                    ),
                            )
                            .child(
                                h_flex()
                                    .id("cust-view-new-btn")
                                    .cursor_pointer()
                                    .px_3()
                                    .h(px(34.0))
                                    .rounded_xl()
                                    .bg(p.primary)
                                    .hover(move |s| s.bg(p.primary_hover))
                                    .items_center()
                                    .gap_1p5()
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.open_new_customer(window, cx);
                                    }))
                                    .child(
                                        AppIcon::new(IconName::Plus)
                                            .size(px(14.0))
                                            .color(rgb(0xffffff)),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_bold()
                                            .text_color(rgb(0xffffff))
                                            .child("Nuevo"),
                                    ),
                            ),
                    )
                    .child(SearchBar::new(&self.search_input)),
            )
            .child(
                div()
                    .id("cust-list-scroll")
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .overflow_y_scroll()
                    .p_3()
                    .child(list_rows),
            );

        // ─── COLUMNA DERECHA: Detalle del cliente seleccionado ──────────────
        let selected_summary = self
            .selected_id
            .and_then(|id| self.customers.iter().find(|c| c.customer.id == id))
            .cloned();

        let right_panel = if let Some(summary) = selected_summary {
            let cust = summary.customer.clone();
            let cust_edit = cust.clone();

            let mut credits_box = v_flex().w_full().gap_2();
            if self.selected_credits.is_empty() {
                credits_box = credits_box.child(
                    h_flex()
                        .w_full()
                        .p_4()
                        .rounded_xl()
                        .bg(tint_bg(ok_green, 0.08))
                        .border_1()
                        .border_color(tint_bg(ok_green, 0.25))
                        .items_center()
                        .gap_2()
                        .child(AppIcon::new(IconName::CircleCheck).size(px(16.0)).color(ok_green))
                        .child(
                            div()
                                .text_xs()
                                .font_semibold()
                                .text_color(ok_green)
                                .child("Este cliente no tiene fiados pendientes."),
                        ),
                );
            } else {
                for (idx, cr) in self.selected_credits.iter().enumerate() {
                    let cr_partial = cr.clone();
                    let cr_full = cr.clone();
                    let rem = cr.remaining();
                    credits_box = credits_box.child(
                        h_flex()
                            .id(("cust-cr-row", idx))
                            .w_full()
                            .px_4()
                            .py_3()
                            .rounded_xl()
                            .bg(p.surface_inset)
                            .border_1()
                            .border_color(p.border)
                            .items_center()
                            .justify_between()
                            .gap_3()
                            .child(
                                v_flex()
                                    .flex_1()
                                    .min_w_0()
                                    .gap_0p5()
                                    .child(
                                        div()
                                            .text_sm()
                                            .font_semibold()
                                            .text_color(p.text)
                                            .child(if cr.note.is_empty() {
                                                "Fiado registrado".to_string()
                                            } else {
                                                cr.note.clone()
                                            }),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(p.text_muted)
                                            .child(if cr.paid_amount > 0.005 {
                                                format!(
                                                    "{} · Total {} · Abonado {}",
                                                    cr.created_at,
                                                    format_soles(cr.amount),
                                                    format_soles(cr.paid_amount)
                                                )
                                            } else {
                                                cr.created_at.clone()
                                            }),
                                    ),
                            )
                            .child(
                                h_flex()
                                    .items_center()
                                    .gap_2()
                                    .child(
                                        div()
                                            .text_base()
                                            .font_bold()
                                            .text_color(warn_amber)
                                            .child(format_soles(rem)),
                                    )
                                    .child(
                                        h_flex()
                                            .id(("cust-cr-abono", idx))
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
                                                this.pay_partial_credit(cr_partial.clone(), cx);
                                            }))
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .font_semibold()
                                                    .text_color(p.primary)
                                                    .child("Abonar"),
                                            ),
                                    )
                                    .child(
                                        h_flex()
                                            .id(("cust-cr-full", idx))
                                            .cursor_pointer()
                                            .px_2p5()
                                            .py_1p5()
                                            .rounded_lg()
                                            .bg(tint_bg(ok_green, 0.14))
                                            .border_1()
                                            .border_color(tint_bg(ok_green, 0.36))
                                            .hover(move |s| s.bg(tint_bg(ok_green, 0.24)))
                                            .items_center()
                                            .gap_1()
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.pay_full_credit(cr_full.clone(), cx);
                                            }))
                                            .child(
                                                AppIcon::new(IconName::Check)
                                                    .size(px(12.0))
                                                    .color(ok_green),
                                            )
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .font_bold()
                                                    .text_color(ok_green)
                                                    .child("Cobrar todo"),
                                            ),
                                    ),
                            ),
                    );
                }
            }

            let mut sales_box = v_flex().w_full().gap_1p5();
            if self.selected_sales.is_empty() {
                sales_box = sales_box.child(
                    div()
                        .p_3()
                        .text_xs()
                        .text_color(p.text_muted)
                        .child("Aún no tiene ventas asociadas en el historial."),
                );
            } else {
                for (idx, s) in self.selected_sales.iter().enumerate() {
                    sales_box = sales_box.child(
                        h_flex()
                            .id(("cust-sale-row", idx))
                            .w_full()
                            .px_3p5()
                            .py_2()
                            .rounded_xl()
                            .bg(p.surface_inset)
                            .border_1()
                            .border_color(p.border)
                            .items_center()
                            .justify_between()
                            .child(
                                h_flex()
                                    .items_center()
                                    .gap_2()
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_bold()
                                            .text_color(p.text)
                                            .child(format!("Ticket #{:06}", s.id)),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(p.text_muted)
                                            .child(format!(
                                                "{} · {} ítem(s)",
                                                s.created_at, s.items_count
                                            )),
                                    )
                                    .children(s.is_voided().then(|| Badge::new("Anulada").danger()))
                                    .children((s.credit_amount > 0.005 && !s.is_voided()).then(
                                        || Badge::new("Con fiado").warning(),
                                    )),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .font_bold()
                                    .text_color(p.text)
                                    .child(format_soles(s.total)),
                            ),
                    );
                }
            }

            let mut info_parts = Vec::new();
            if !cust.dni.is_empty() {
                info_parts.push(format!("DNI: {}", cust.dni));
            }
            if !cust.phone.is_empty() {
                info_parts.push(format!("Tel: {}", cust.phone));
            }
            if !cust.birth_date.is_empty() {
                info_parts.push(format!("Nac: {}", cust.birth_date));
            }

            div()
                .id("cust-detail-scroll")
                .flex_1()
                .min_w_0()
                .h_full()
                .min_h_0()
                .overflow_y_scroll()
                .child(
                    v_flex()
                        .w_full()
                        .p_5()
                        .rounded_2xl()
                        .bg(p.surface)
                        .border_1()
                        .border_color(p.border)
                        .shadow_sm()
                        .gap_4()
                        // Cabecera del perfil
                        .child(
                            h_flex()
                                .w_full()
                                .items_center()
                                .justify_between()
                                .pb_3()
                                .border_b_1()
                                .border_color(p.border)
                                .child(
                                    h_flex()
                                        .items_center()
                                        .gap_3()
                                        .child(
                                            div()
                                                .size(px(44.0))
                                                .rounded_2xl()
                                                .bg(p.primary_soft)
                                                .border_1()
                                                .border_color(p.primary_border)
                                                .flex()
                                                .items_center()
                                                .justify_center()
                                                .child(
                                                    AppIcon::new(IconName::User)
                                                        .size(px(22.0))
                                                        .color(p.primary),
                                                ),
                                        )
                                        .child(
                                            v_flex()
                                                .child(
                                                    div()
                                                        .font_family(FONT_HEADING)
                                                        .text_xl()
                                                        .font_bold()
                                                        .text_color(p.text)
                                                        .child(cust.full_name()),
                                                )
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .text_color(p.text_muted)
                                                        .child(if info_parts.is_empty() {
                                                            "Sin datos adicionales".to_string()
                                                        } else {
                                                            info_parts.join(" · ")
                                                        }),
                                                ),
                                        ),
                                )
                                .child(
                                    h_flex()
                                        .id("cust-detail-edit")
                                        .cursor_pointer()
                                        .px_3()
                                        .py_1p5()
                                        .rounded_xl()
                                        .bg(p.surface_inset)
                                        .border_1()
                                        .border_color(p.border)
                                        .hover(move |s| {
                                            s.bg(p.primary_soft).border_color(p.primary)
                                        })
                                        .items_center()
                                        .gap_1p5()
                                        .on_click(cx.listener(move |this, _, window, cx| {
                                            this.open_edit_customer(cust_edit.clone(), window, cx);
                                        }))
                                        .child(
                                            AppIcon::new(IconName::SquarePen)
                                                .size(px(13.0))
                                                .color(p.primary),
                                        )
                                        .child(
                                            div()
                                                .text_xs()
                                                .font_semibold()
                                                .text_color(p.text)
                                                .child("Editar datos"),
                                        ),
                                ),
                        )
                        // KPIs del cliente
                        .child(
                            h_flex()
                                .w_full()
                                .gap_3()
                                .child(mini_kpi(
                                    "Deuda pendiente",
                                    format_soles(summary.pending_debt),
                                    if summary.pending_debt > 0.005 {
                                        danger_red.into()
                                    } else {
                                        ok_green.into()
                                    },
                                    p,
                                ))
                                .child(mini_kpi(
                                    "Total comprado",
                                    format_soles(summary.total_spent),
                                    p.primary,
                                    p,
                                ))
                                .child(mini_kpi(
                                    "N° de compras",
                                    summary.sales_count.to_string(),
                                    p.text,
                                    p,
                                )),
                        )
                        // Fiados pendientes
                        .child(
                            v_flex()
                                .w_full()
                                .gap_2()
                                .child(
                                    div()
                                        .font_family(FONT_HEADING)
                                        .text_sm()
                                        .font_bold()
                                        .text_color(p.text)
                                        .child("Fiados pendientes (con abonos parciales)"),
                                )
                                .child(credits_box),
                        )
                        // Historial de compras
                        .child(
                            v_flex()
                                .w_full()
                                .gap_2()
                                .child(
                                    div()
                                        .font_family(FONT_HEADING)
                                        .text_sm()
                                        .font_bold()
                                        .text_color(p.text)
                                        .child("Historial de compras"),
                                )
                                .child(sales_box),
                        ),
                )
                .into_any_element()
        } else {
            v_flex()
                .flex_1()
                .h_full()
                .rounded_2xl()
                .bg(p.surface)
                .border_1()
                .border_color(p.border)
                .items_center()
                .justify_center()
                .p_6()
                .child(
                    EmptyState::new("Selecciona un cliente")
                        .icon(IconName::User)
                        .subtitle("Aquí verás su deuda pendiente, abonos e historial de compras."),
                )
                .into_any_element()
        };

        h_flex()
            .size_full()
            .min_h_0()
            .p_4()
            .gap_4()
            .child(left_panel)
            .child(right_panel)
    }
}

fn mini_kpi(label: &'static str, value: String, color: Hsla, p: Palette) -> impl IntoElement {
    v_flex()
        .flex_1()
        .p_3p5()
        .rounded_xl()
        .bg(p.surface_inset)
        .border_1()
        .border_color(p.border)
        .gap_1()
        .child(div().text_xs().text_color(p.text_muted).child(label))
        .child(
            div()
                .font_family(FONT_HEADING)
                .text_lg()
                .font_bold()
                .text_color(color)
                .child(value),
        )
}
