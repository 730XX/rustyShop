mod cart_panel;
mod checkout_view;
mod product_card;
mod sale_success_view;

use crate::domain::customer::Customer;
use crate::domain::money::{format_soles, parse_money};
use crate::domain::product::Product;
use crate::domain::sale::{
    CartItem, PaymentMethod, ReceiptType, SaleItemRecord, SaleRecord, SaleUnitMode,
};
use crate::infra::config::UiConfig;
use crate::infra::ticket::{print_ticket_windows, save_ticket_file};
use crate::state::store::{AppStore, StoreEvent};
use crate::ui::motion::{DURATION_NORMAL, lerp};
use crate::ui::tokens::{Palette, ThemeMotion};
use crate::ui::{
    AlertData, AppIcon, ConfirmData, CustomerModal, EmptyState, LottiePlayer, OpenCashPinpadModal,
    PresentationsModal, SearchBar,
};
use gpui_kit::assets::IconName;
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::component::{StyledExt as _, h_flex, v_flex};
use gpui_kit::*;
use product_card::{CategoryTileCard, ProductTileCard};

#[derive(Debug, Clone)]
pub struct PendingPayment {
    pub id: usize,
    pub method: PaymentMethod,
    pub amount: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CatalogTab {
    Categories,
    AllProducts,
}

impl CatalogTab {
    fn index(self) -> usize {
        match self {
            CatalogTab::Categories => 0,
            CatalogTab::AllProducts => 1,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PosRightMode {
    Catalog,
    Checkout,
    SaleSuccess,
}

pub struct PosView {
    pub store: Entity<AppStore>,
    pub customer_search_input: Entity<InputState>,
    pub customer_results: Vec<Customer>,
    pub customer_dropdown_open: bool,
    pub selected_customer: Option<Customer>,
    pub catalog_search_input: Entity<InputState>,
    pub prev_catalog_tab: CatalogTab,
    pub catalog_tab: CatalogTab,
    pub catalog_tab_seq: usize,
    pub selected_category: Option<String>,
    pub drill_seq: usize,
    pub drill_from_x: f32,
    pub right_mode: PosRightMode,
    pub right_mode_seq: usize,
    pub right_slide_from_x: f32,
    pub cart_pulse_seq: usize,
    pub all_products: Vec<Product>,
    pub filtered_products: Vec<Product>,
    pub categories: Vec<String>,
    pub cart: Vec<CartItem>,
    pub payment_method: PaymentMethod,
    pub receipt_type: ReceiptType,
    pub pending_payments: Vec<PendingPayment>,
    pub next_payment_id: usize,
    pub cash_received_input: Entity<InputState>,
    pub last_sale: Option<(SaleRecord, Vec<SaleItemRecord>)>,
    pub success_lottie: Entity<LottiePlayer>,
    pub pinpad_modal: Entity<OpenCashPinpadModal>,
    pub presentations_modal: Entity<PresentationsModal>,
    pub customer_modal: Entity<CustomerModal>,
    _subscriptions: Vec<Subscription>,
}

impl PosView {
    pub fn new(
        store: Entity<AppStore>,
        pinpad_modal: Entity<OpenCashPinpadModal>,
        presentations_modal: Entity<PresentationsModal>,
        customer_modal: Entity<CustomerModal>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let customer_search_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder("Buscar cliente (nombre o DNI)...")
        });
        let catalog_search_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("Buscar en todos los productos por nombre, categoría o código...")
        });
        let cash_received_input =
            cx.new(|cx| InputState::new(window, cx).placeholder("Efectivo recibido (S/)"));

        let sub_cust_search = cx.subscribe_in(
            &customer_search_input,
            window,
            |this, state, event: &InputEvent, window, cx| match event {
                InputEvent::Change => {
                    let q = state.read(cx).value().trim().to_string();
                    if q.is_empty() {
                        this.customer_dropdown_open = false;
                        this.customer_results.clear();
                    } else {
                        this.refresh_customer_results(cx);
                        this.customer_dropdown_open = true;
                    }
                    cx.notify();
                }
                InputEvent::PressEnter { .. } => {
                    let q = state.read(cx).value().trim().to_string();
                    if !q.is_empty() {
                        if let Some(first) = this.customer_results.first().cloned() {
                            this.select_customer(first, window, cx);
                        }
                    }
                }
                _ => {}
            },
        );

        let sub_cat_search = cx.subscribe_in(
            &catalog_search_input,
            window,
            |this, state, event: &InputEvent, window, cx| match event {
                InputEvent::Change => {
                    this.reload_products(cx);
                    cx.notify();
                }
                InputEvent::PressEnter { .. } => {
                    let q = state.read(cx).value().trim().to_string();
                    if q.is_empty() {
                        return;
                    }
                    let by_barcode = this
                        .store
                        .read(cx)
                        .db()
                        .find_by_barcode(&q)
                        .ok()
                        .flatten();
                    if let Some(prod) = by_barcode.or_else(|| this.filtered_products.first().cloned())
                    {
                        this.add_to_cart(prod.clone(), SaleUnitMode::Unit, cx);
                        let msg = format!("Agregado: {}", prod.name);
                        this.store.update(cx, |s, cx| s.toast_ok(msg, cx));
                        state.update(cx, |s, cx| s.set_value("", window, cx));
                        this.reload_products(cx);
                        cx.notify();
                    } else {
                        this.store.update(cx, |s, cx| {
                            s.toast_err(format!("No se encontró '{q}'"), cx)
                        });
                    }
                }
                _ => {}
            },
        );

        let sub_cash = cx.subscribe_in(
            &cash_received_input,
            window,
            |_this, _state, event: &InputEvent, _window, cx| {
                if matches!(event, InputEvent::Change) {
                    cx.notify();
                }
            },
        );

        let sub_store = cx.subscribe(&store, |this, _, event: &StoreEvent, cx| {
            if matches!(event, StoreEvent::DataChanged) {
                this.reload_products(cx);
                this.refresh_customer_results(cx);
                cx.notify();
            }
        });

        let success_lottie = cx.new(|_| {
            LottiePlayer::from_json(
                include_str!("../../../assets/animations/successfully-done.json"),
                px(164.0),
            )
            .expect("successfully-done.json válido")
            .stop_at_frame(76.0)
            .speed(1.15)
        });

        let mut view = Self {
            store,
            customer_search_input,
            customer_results: Vec::new(),
            customer_dropdown_open: false,
            selected_customer: None,
            catalog_search_input,
            prev_catalog_tab: CatalogTab::Categories,
            catalog_tab: CatalogTab::Categories,
            catalog_tab_seq: 1,
            selected_category: None,
            drill_seq: 1,
            drill_from_x: 0.0,
            right_mode: PosRightMode::Catalog,
            right_mode_seq: 1,
            right_slide_from_x: 0.0,
            cart_pulse_seq: 1,
            all_products: Vec::new(),
            filtered_products: Vec::new(),
            categories: Vec::new(),
            cart: Vec::new(),
            payment_method: PaymentMethod::Efectivo,
            receipt_type: ReceiptType::Boleta,
            pending_payments: Vec::new(),
            next_payment_id: 1,
            cash_received_input,
            last_sale: None,
            success_lottie,
            pinpad_modal,
            presentations_modal,
            customer_modal,
            _subscriptions: vec![sub_cust_search, sub_cat_search, sub_cash, sub_store],
        };
        view.reload_products(cx);
        view.refresh_customer_results(cx);
        view
    }

    pub fn switch_right_mode(
        &mut self,
        next: PosRightMode,
        slide_from_x: f32,
        cx: &mut Context<Self>,
    ) {
        if self.right_mode != next {
            self.right_mode = next;
            self.right_mode_seq += 1;
            self.right_slide_from_x = slide_from_x;
            cx.notify();
        }
    }

    pub fn switch_catalog_tab(&mut self, next: CatalogTab, cx: &mut Context<Self>) {
        if self.catalog_tab != next {
            self.prev_catalog_tab = self.catalog_tab;
            self.catalog_tab = next;
            self.catalog_tab_seq += 1;
            if next == CatalogTab::Categories {
                self.selected_category = None;
            }
            self.reload_products(cx);
            cx.notify();
        }
    }

    pub fn reload_products(&mut self, cx: &App) {
        let effective_q = if self.catalog_tab == CatalogTab::AllProducts {
            self.catalog_search_input.read(cx).value().trim().to_string()
        } else {
            String::new()
        };

        let db = self.store.read(cx).db();
        if let Ok(cats) = db.list_category_names() {
            self.categories = cats;
        }
        if let Ok(all) = db.list_products("", "Todos") {
            self.all_products = all;
        }
        let cat = match self.catalog_tab {
            CatalogTab::Categories => self.selected_category.as_deref().unwrap_or("Todos"),
            CatalogTab::AllProducts => "Todos",
        };
        if let Ok(list) = db.list_products(&effective_q, cat) {
            self.filtered_products = list;
        }
    }

    pub fn refresh_customer_results(&mut self, cx: &App) {
        let q = self.customer_search_input.read(cx).value().trim().to_string();
        if let Ok(list) = self.store.read(cx).db().search_customers(&q, 6) {
            self.customer_results = list;
        }
    }

    pub fn select_customer(
        &mut self,
        customer: Customer,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let name = customer.full_name();
        self.selected_customer = Some(customer);
        self.customer_dropdown_open = false;
        self.customer_search_input
            .update(cx, |s, cx| s.set_value("", window, cx));
        self.store
            .update(cx, |s, cx| s.toast_ok(format!("Cliente seleccionado: {name}"), cx));
        cx.notify();
    }

    pub fn clear_customer(&mut self, cx: &mut Context<Self>) {
        self.selected_customer = None;
        self.customer_dropdown_open = false;
        cx.notify();
    }

    pub fn open_new_customer_modal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let prefill = self.customer_search_input.read(cx).value().trim().to_string();
        self.open_new_customer_modal_prefilled(prefill, window, cx);
    }

    pub fn open_new_customer_modal_prefilled(
        &mut self,
        prefill: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.customer_dropdown_open = false;
        self.customer_search_input
            .update(cx, |s, cx| s.set_value("", window, cx));
        let pos_entity = cx.entity().clone();
        self.customer_modal.update(cx, |modal, cx| {
            modal.show_with_prefill(
                &prefill,
                window,
                move |cust, cx| {
                    pos_entity.update(cx, |this, cx| {
                        this.selected_customer = Some(cust);
                        this.customer_dropdown_open = false;
                        this.refresh_customer_results(cx);
                        cx.notify();
                    });
                },
                cx,
            );
        });
        cx.notify();
    }

    pub fn open_edit_customer_modal(
        &mut self,
        customer: Customer,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.customer_dropdown_open = false;
        self.customer_search_input
            .update(cx, |s, cx| s.set_value("", window, cx));
        let pos_entity = cx.entity().clone();
        self.customer_modal.update(cx, |modal, cx| {
            modal.show_edit(
                customer,
                window,
                move |updated, cx| {
                    pos_entity.update(cx, |this, cx| {
                        this.selected_customer = Some(updated);
                        this.customer_dropdown_open = false;
                        this.refresh_customer_results(cx);
                        cx.notify();
                    });
                },
                cx,
            );
        });
        cx.notify();
    }

    pub fn open_presentations_modal(&mut self, product: Product, cx: &mut Context<Self>) {
        let pos_entity = cx.entity().clone();
        self.presentations_modal.update(cx, |modal, cx| {
            modal.show(
                product,
                move |prod, mode, cx| {
                    pos_entity.update(cx, |this, cx| {
                        this.add_to_cart(prod, mode, cx);
                    });
                },
                cx,
            );
        });
    }

    pub fn add_to_cart(&mut self, product: Product, mode: SaleUnitMode, cx: &mut Context<Self>) {
        let allow_zero = self.store.read(cx).rules.allow_zero_stock;
        if !allow_zero && product.stock_units <= 0 {
            let msg = format!("'{}' está agotado (stock 0).", product.name);
            self.store.update(cx, |s, cx| s.toast_err(msg, cx));
            return;
        }

        let needed = mode.units_per_item();
        let in_cart: i32 = self
            .cart
            .iter()
            .filter(|c| c.product.id == product.id)
            .map(|c| c.units_deducted())
            .sum();

        if !allow_zero && in_cart + needed > product.stock_units {
            let msg = format!(
                "Stock insuficiente de '{}' (disponible: {} und.)",
                product.name, product.stock_units
            );
            self.store.update(cx, |s, cx| s.toast_err(msg, cx));
            return;
        }

        if let Some(existing) = self
            .cart
            .iter_mut()
            .find(|c| c.product.id == product.id && c.mode == mode)
        {
            existing.quantity += 1;
        } else {
            self.cart.push(CartItem {
                product,
                mode,
                quantity: 1,
            });
        }
        self.cart_pulse_seq += 1;
        cx.notify();
    }

    pub fn update_cart_qty(&mut self, idx: usize, delta: i32, cx: &mut Context<Self>) {
        if idx >= self.cart.len() {
            return;
        }
        let next_qty = self.cart[idx].quantity + delta;
        if next_qty <= 0 {
            self.cart.remove(idx);
            self.cart_pulse_seq += 1;
            if self.cart.is_empty() {
                self.switch_right_mode(PosRightMode::Catalog, -18.0, cx);
            } else {
                cx.notify();
            }
            return;
        }
        if delta > 0 {
            let allow_zero = self.store.read(cx).rules.allow_zero_stock;
            let pid = self.cart[idx].product.id;
            let max_stock = self.cart[idx].product.stock_units;
            let step = delta * self.cart[idx].mode.units_per_item();
            let current: i32 = self
                .cart
                .iter()
                .filter(|c| c.product.id == pid)
                .map(|c| c.units_deducted())
                .sum();
            if !allow_zero && current + step > max_stock {
                let msg = format!("Stock máximo alcanzado ({max_stock} und.)");
                self.store.update(cx, |s, cx| s.toast_err(msg, cx));
                return;
            }
        }
        self.cart[idx].quantity = next_qty;
        self.cart_pulse_seq += 1;
        cx.notify();
    }

    pub fn cart_total(&self) -> f64 {
        self.cart.iter().map(|i| i.subtotal()).sum()
    }

    pub fn parsed_cash_received(&self, cx: &App) -> f64 {
        parse_money(&self.cash_received_input.read(cx).value())
    }

    pub fn add_pending_payment(&mut self, method: PaymentMethod, amount: f64, cx: &mut Context<Self>) {
        if amount <= 0.0 {
            return;
        }
        let id = self.next_payment_id;
        self.next_payment_id += 1;
        self.pending_payments.push(PendingPayment { id, method, amount });
        cx.notify();
    }

    pub fn remove_pending_payment(&mut self, id: usize, cx: &mut Context<Self>) {
        self.pending_payments.retain(|p| p.id != id);
        cx.notify();
    }

    pub fn total_paid_entered(&self, cx: &App) -> f64 {
        let listed: f64 = self.pending_payments.iter().map(|p| p.amount).sum();
        let typed = self.parsed_cash_received(cx);
        if listed > 0.0 { listed + typed } else { typed }
    }

    pub fn open_payment_pinpad(&mut self, cx: &mut Context<Self>) {
        let pos_entity = cx.entity().clone();
        self.pinpad_modal.update(cx, |modal, cx| {
            modal.show_amount_only(
                move |amount, cx| {
                    if amount > 0.0 {
                        pos_entity.update(cx, |this, cx| {
                            this.add_pending_payment(this.payment_method, amount, cx);
                        });
                    }
                },
                cx,
            );
        });
    }

    pub fn complete_sale(
        &mut self,
        and_print: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.cart.is_empty() {
            self.store
                .update(cx, |s, cx| s.toast_err("El carrito está vacío.", cx));
            return;
        }

        // Regla de negocio: obligatoriamente debe haber una caja abierta para vender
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
                        "Debes aperturar tu caja primero en el módulo de Caja antes de registrar una venta.",
                    ),
                    cx,
                );
            });
            return;
        };

        let total = self.cart_total();
        let paid = self.total_paid_entered(cx);
        let mut payments: Vec<(PaymentMethod, f64)> = self
            .pending_payments
            .iter()
            .map(|p| (p.method, p.amount))
            .collect();
        let typed_cash = self.parsed_cash_received(cx);
        if typed_cash > 0.004 {
            payments.push((self.payment_method, typed_cash));
        }

        if paid >= total - 0.001 {
            self.execute_record_sale(
                session_id,
                payments,
                0.0,
                and_print,
                Some(window),
                cx,
            );
            return;
        }

        // Saldo impago (incluyendo S/ 0.00 sin ningún medio de pago) → Fiado automático
        let credit_amount = (total - paid).max(0.0);
        let Some(cust) = self.selected_customer.clone() else {
            self.store.update(cx, |s, cx| {
                s.alert(
                    AlertData::warning(
                        "Selecciona un cliente para fiar",
                        format!(
                            "Faltan {} por pagar y no se ha seleccionado ningún cliente. Busca o registra al cliente en el panel izquierdo para poder fiarle esta venta.",
                            format_soles(credit_amount)
                        ),
                    ),
                    cx,
                );
            });
            return;
        };

        let pos_entity = cx.entity().clone();
        let msg = if paid > 0.005 {
            format!(
                "Pagado ahora: {} · Saldo restante: {}.\n¿Registrar {} como FIADO para {}?",
                format_soles(paid),
                format_soles(credit_amount),
                format_soles(credit_amount),
                cust.full_name()
            )
        } else {
            format!(
                "No se registró ningún pago. ¿Registrar el total de {} como FIADO para {}?",
                format_soles(credit_amount),
                cust.full_name()
            )
        };
        self.store.update(cx, |s, cx| {
            s.confirm(
                ConfirmData::danger(
                    "¿Finalizar venta con fiado?",
                    msg,
                    "Sí, fiar y finalizar",
                ),
                move |cx| {
                    let pays = payments.clone();
                    pos_entity.update(cx, |this, cx| {
                        this.execute_record_sale(
                            session_id,
                            pays,
                            credit_amount,
                            and_print,
                            None,
                            cx,
                        );
                    });
                },
                cx,
            );
        });
    }

    #[allow(clippy::too_many_arguments)]
    fn execute_record_sale(
        &mut self,
        session_id: i64,
        payments: Vec<(PaymentMethod, f64)>,
        credit_amount: f64,
        and_print: bool,
        window: Option<&mut Window>,
        cx: &mut Context<Self>,
    ) {
        let customer_ref = self.selected_customer.clone();
        let result = self.store.read(cx).db().record_sale(
            session_id,
            &self.cart,
            &payments,
            self.receipt_type,
            0.0,
            credit_amount,
            customer_ref.as_ref(),
        );

        match result {
            Ok((sale, items)) => {
                let _ = save_ticket_file(&sale, &items);
                let mut msg = if sale.credit_amount > 0.005 {
                    format!(
                        "Venta #{:06} registrada con FIADO de {} ({})",
                        sale.id,
                        format_soles(sale.credit_amount),
                        sale.customer_name
                    )
                } else {
                    format!(
                        "Venta #{:06} finalizada — Total {} | Vuelto {}",
                        sale.id,
                        format_soles(sale.total),
                        format_soles(sale.change_amount)
                    )
                };
                if and_print {
                    match print_ticket_windows(&sale, &items) {
                        Ok(_) => msg.push_str(" (Enviado a impresora)"),
                        Err(e) => msg.push_str(&format!(" (Ticket guardado; aviso: {e})")),
                    }
                }
                self.last_sale = Some((sale, items));
                self.cart.clear();
                self.pending_payments.clear();
                self.selected_customer = None;
                self.customer_dropdown_open = false;
                if let Some(win) = window {
                    self.cash_received_input
                        .update(cx, |s, cx| s.set_value("", win, cx));
                    self.customer_search_input
                        .update(cx, |s, cx| s.set_value("", win, cx));
                }
                self.store.update(cx, |s, cx| {
                    s.notify_data_changed(cx);
                    s.toast_ok(msg, cx);
                });
                self.success_lottie.update(cx, |lottie, cx| lottie.replay(cx));
                self.switch_right_mode(PosRightMode::SaleSuccess, 18.0, cx);
            }
            Err(e) => {
                let msg = format!("Error al registrar venta: {e}");
                self.store.update(cx, |s, cx| s.toast_err(msg, cx));
            }
        }
    }

    fn render_catalog_tabs(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let p = Palette::at_zone(cx, 0.18);
        let from_pct = self.prev_catalog_tab.index() as f32 * 0.5;
        let to_pct = self.catalog_tab.index() as f32 * 0.5;

        let tab_btn = |id: &'static str, label: &'static str, tab: CatalogTab, cx: &mut Context<Self>| {
            let active = self.catalog_tab == tab;
            h_flex()
                .id(id)
                .flex_1()
                .h_full()
                .cursor_pointer()
                .items_center()
                .justify_center()
                .hover(move |s| s.bg(p.surface_hover))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.switch_catalog_tab(tab, cx);
                }))
                .child(
                    div()
                        .text_xs()
                        .font_semibold()
                        .text_color(if active { p.primary } else { p.text_muted })
                        .child(label),
                )
        };

        let sliding_bar = div()
            .absolute()
            .bottom_0()
            .w(relative(0.5))
            .h(px(2.5))
            .bg(p.primary)
            .with_animation(
                ("cat-tab-underline", self.catalog_tab_seq),
                Animation::new(DURATION_NORMAL).with_easing(ease_out_quint()),
                move |el, delta| el.left(relative(lerp(from_pct, to_pct, delta))),
            );

        div()
            .relative()
            .w_full()
            .h(px(46.0))
            .border_b_1()
            .border_color(p.border)
            .child(
                h_flex()
                    .size_full()
                    .child(tab_btn("tab-cats", "Categoría", CatalogTab::Categories, cx))
                    .child(tab_btn(
                        "tab-all",
                        "Todos los Productos",
                        CatalogTab::AllProducts,
                        cx,
                    )),
            )
            .child(sliding_bar)
    }

    /// Calcula el número óptimo de columnas para CSS Grid nativo de GPUI
    /// (llena exactamente el 100% del ancho disponible en cualquier resolución y escala).
    fn compute_grid_cols(window: &Window, cx: &App) -> u16 {
        let sc = ThemeMotion::current_scale(cx);
        let vp_w = f32::from(window.viewport_size().width);
        let rail_w = UiConfig::get(cx).sidebar_width.clamp(72.0, 220.0);
        let approx_panel = (vp_w - rail_w - 360.0 - 72.0 * sc).max(260.0);
        let min_card_w = 176.0 * sc;
        let gap = 12.0 * sc;
        ((approx_panel + gap) / (min_card_w + gap))
            .floor()
            .clamp(2.0, 7.0) as u16
    }

    fn render_category_grid(&self, cols: u16, cx: &mut Context<Self>) -> impl IntoElement {
        let mut grid = div().grid().grid_cols(cols).w_full().gap_3().pb_4();
        for (idx, cat) in self.categories.iter().enumerate() {
            let count = self
                .all_products
                .iter()
                .filter(|prod| &prod.category == cat)
                .count();
            let cat_s = cat.clone();
            grid = grid.child(
                CategoryTileCard::new(idx, cat.clone(), count).on_select(cx.listener(
                    move |this, _, _, cx| {
                        this.selected_category = Some(cat_s.clone());
                        this.drill_seq += 1;
                        this.drill_from_x = 16.0;
                        this.reload_products(cx);
                        cx.notify();
                    },
                )),
            );
        }

        div()
            .id("pos-cat-grid-scroll")
            .size_full()
            .min_h_0()
            .overflow_y_scroll()
            .p_5()
            .child(grid)
    }

    fn render_product_grid(&self, cols: u16, cx: &mut Context<Self>) -> impl IntoElement {
        let p = Palette::at_zone(cx, 0.25);

        let search_header = (self.catalog_tab == CatalogTab::AllProducts).then(|| {
            div().w_full().px_5().pt_4().pb_1().child(
                SearchBar::new(&self.catalog_search_input).action(
                    div()
                        .px_2p5()
                        .py_1()
                        .rounded_lg()
                        .bg(p.surface_inset)
                        .border_1()
                        .border_color(p.border)
                        .text_xs()
                        .font_medium()
                        .text_color(p.text_muted)
                        .child(format!("{} prod.", self.filtered_products.len())),
                ),
            )
        });

        let breadcrumb = (self.catalog_tab == CatalogTab::Categories)
            .then(|| self.selected_category.clone())
            .flatten()
            .map(|cat| {
                h_flex()
                    .id("back-to-cats")
                    .cursor_pointer()
                    .px_5()
                    .pt_4()
                    .pb_1()
                    .items_center()
                    .gap_2()
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.selected_category = None;
                        this.drill_seq += 1;
                        this.drill_from_x = -16.0;
                        this.reload_products(cx);
                        cx.notify();
                    }))
                    .child(
                        AppIcon::new(IconName::ArrowDownLeft)
                            .size(px(16.0))
                            .color(p.primary),
                    )
                    .child(
                        v_flex()
                            .child(
                                div()
                                    .text_sm()
                                    .font_bold()
                                    .text_color(p.primary)
                                    .child(cat.to_uppercase()),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(p.text_muted)
                                    .child("Todas las categorías"),
                            ),
                    )
            });

        let body = if self.filtered_products.is_empty() {
            div()
                .flex_1()
                .p_5()
                .child(
                    EmptyState::new("Sin productos")
                        .icon(IconName::Search)
                        .subtitle("No hay productos que coincidan con tu búsqueda."),
                )
                .into_any_element()
        } else {
            let mut grid = div().grid().grid_cols(cols).w_full().gap_3().pb_4();
            for (idx, prod) in self.filtered_products.iter().enumerate() {
                let p_u = prod.clone();
                let p_m = prod.clone();
                let tile = ProductTileCard::new(idx, prod.clone())
                    .on_add_unit(cx.listener(move |this, _, _, cx| {
                        this.add_to_cart(p_u.clone(), SaleUnitMode::Unit, cx);
                    }))
                    .on_open_presentations(cx.listener(move |this, _, _, cx| {
                        this.open_presentations_modal(p_m.clone(), cx);
                    }));
                grid = grid.child(tile);
            }

            div()
                .id("pos-prod-grid-scroll")
                .flex_1()
                .min_h_0()
                .w_full()
                .overflow_y_scroll()
                .p_5()
                .child(grid)
                .into_any_element()
        };

        v_flex()
            .size_full()
            .min_h_0()
            .overflow_hidden()
            .children(search_header)
            .children(breadcrumb)
            .child(body)
    }

    fn render_right_panel(&self, window: &Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = Palette::at_zone(cx, 0.32);
        let cols = Self::compute_grid_cols(window, cx);
        let drill_from = self.drill_from_x;
        let mode_from = self.right_slide_from_x;

        let content = match self.right_mode {
            PosRightMode::Checkout => {
                checkout_view::render_checkout_view(self, cx).into_any_element()
            }
            PosRightMode::Catalog => {
                let inner = match (self.catalog_tab, &self.selected_category) {
                    (CatalogTab::Categories, None) => {
                        self.render_category_grid(cols, cx).into_any_element()
                    }
                    _ => self.render_product_grid(cols, cx).into_any_element(),
                };
                let drill_key = self.drill_seq * 10 + self.catalog_tab_seq;
                v_flex()
                    .size_full()
                    .min_h_0()
                    .overflow_hidden()
                    .child(self.render_catalog_tabs(cx))
                    .child(
                        v_flex()
                            .flex_1()
                            .min_h_0()
                            .w_full()
                            .overflow_hidden()
                            .child(inner)
                            .with_animation(
                                ("pos-drill", drill_key),
                                Animation::new(UiConfig::anim_dur(cx, DURATION_NORMAL))
                                    .with_easing(ease_out_quint()),
                                move |el, delta| {
                                    el.opacity(delta).ml(px(lerp(drill_from, 0.0, delta)))
                                },
                            ),
                    )
                    .into_any_element()
            }
            PosRightMode::SaleSuccess => div().size_full().into_any_element(),
        };

        v_flex()
            .flex_1()
            .min_w_0()
            .h_full()
            .min_h_0()
            .rounded_xl()
            .overflow_hidden()
            .bg(p.surface)
            .border_1()
            .border_color(p.border)
            .shadow_sm()
            .child(
                v_flex()
                    .flex_1()
                    .min_h_0()
                    .size_full()
                    .overflow_hidden()
                    .child(content)
                    .with_animation(
                        ("pos-mode-slide", self.right_mode_seq),
                        Animation::new(DURATION_NORMAL).with_easing(ease_out_quint()),
                        move |el, delta| el.opacity(delta).ml(px(lerp(mode_from, 0.0, delta))),
                    ),
            )
    }
}

impl Render for PosView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = Palette::at_zone(cx, 0.50);

        // Paso 3: Pantalla entera dedicada para Venta Exitosa
        if self.right_mode == PosRightMode::SaleSuccess {
            return div()
                .size_full()
                .min_h_0()
                .bg(p.canvas)
                .child(sale_success_view::render_sale_success_view(self, cx))
                .into_any_element();
        }

        h_flex()
            .size_full()
            .min_h_0()
            .p_3()
            .gap_3()
            .bg(p.canvas)
            .child(cart_panel::render_order_panel(self, cx))
            .child(self.render_right_panel(window, cx))
            .into_any_element()
    }
}
