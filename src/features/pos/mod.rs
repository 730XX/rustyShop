mod cart_panel;
mod checkout_view;
mod product_card;
mod sale_success_view;

use crate::domain::money::{format_soles, parse_money};
use crate::domain::product::{PRODUCT_CATEGORIES, Product};
use crate::domain::sale::{CartItem, PaymentMethod, SaleItemRecord, SaleRecord, SaleUnitMode};
use crate::infra::ticket::{print_ticket_windows, save_ticket_file};
use crate::state::store::{AppStore, StoreEvent};
use crate::ui::motion::{DURATION_NORMAL, lerp};
use crate::ui::tokens::Palette;
use crate::ui::{AppIcon, EmptyState, SearchBar};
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
    pub search_input: Entity<InputState>,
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
    pub cart: Vec<CartItem>,
    pub payment_method: PaymentMethod,
    pub pending_payments: Vec<PendingPayment>,
    pub next_payment_id: usize,
    pub cash_received_input: Entity<InputState>,
    pub last_sale: Option<(SaleRecord, Vec<SaleItemRecord>)>,
    _subscriptions: Vec<Subscription>,
}

impl PosView {
    pub fn new(store: Entity<AppStore>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let search_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder("Escanear código o buscar rápido...")
        });
        let catalog_search_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("Buscar en todos los productos por nombre, categoría o código...")
        });
        let cash_received_input =
            cx.new(|cx| InputState::new(window, cx).placeholder("Efectivo recibido (S/)"));

        let sub_search = cx.subscribe_in(
            &search_input,
            window,
            |this, state, event: &InputEvent, window, cx| match event {
                InputEvent::Change => {
                    let q = state.read(cx).value().to_string();
                    if !q.trim().is_empty() {
                        this.switch_catalog_tab(CatalogTab::AllProducts, cx);
                        if this.right_mode != PosRightMode::Catalog {
                            this.switch_right_mode(PosRightMode::Catalog, -18.0, cx);
                        }
                    }
                    this.reload_products(cx);
                    cx.notify();
                }
                InputEvent::PressEnter { .. } => {
                    let q = state.read(cx).value().to_string();
                    this.handle_barcode_or_quick_add(&q, window, cx);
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
                    let q = state.read(cx).value().to_string();
                    if let Some(first) = this.filtered_products.first().cloned() {
                        this.add_to_cart(first.clone(), SaleUnitMode::Unit, cx);
                        let msg = format!("Agregado: {}", first.name);
                        this.store.update(cx, |s, cx| s.toast_ok(msg, cx));
                        state.update(cx, |s, cx| s.set_value("", window, cx));
                        this.reload_products(cx);
                        cx.notify();
                    } else if !q.trim().is_empty() {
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
                cx.notify();
            }
        });

        let mut view = Self {
            store,
            search_input,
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
            cart: Vec::new(),
            payment_method: PaymentMethod::Efectivo,
            pending_payments: Vec::new(),
            next_payment_id: 1,
            cash_received_input,
            last_sale: None,
            _subscriptions: vec![sub_search, sub_cat_search, sub_cash, sub_store],
        };
        view.reload_products(cx);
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
        let left_q = self.search_input.read(cx).value().trim().to_string();
        let cat_q = self.catalog_search_input.read(cx).value().trim().to_string();
        let effective_q = if self.catalog_tab == CatalogTab::AllProducts && !cat_q.is_empty() {
            cat_q
        } else {
            left_q
        };

        let db = self.store.read(cx).db();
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

    pub fn handle_barcode_or_quick_add(
        &mut self,
        query: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let trimmed = query.trim();
        if trimmed.is_empty() {
            return;
        }

        let found = self
            .store
            .read(cx)
            .db()
            .find_by_barcode(trimmed)
            .ok()
            .flatten();
        if let Some(product) = found {
            self.add_to_cart(product.clone(), SaleUnitMode::Unit, cx);
            let msg = format!(
                "Escaneado: {} ({})",
                product.name,
                format_soles(product.unit_price)
            );
            self.store.update(cx, |s, cx| s.toast_ok(msg, cx));
            self.search_input
                .update(cx, |s, cx| s.set_value("", window, cx));
            self.reload_products(cx);
            cx.notify();
            return;
        }

        if let Some(first) = self.filtered_products.first().cloned() {
            self.add_to_cart(first.clone(), SaleUnitMode::Unit, cx);
            let msg = format!("Agregado: {}", first.name);
            self.store.update(cx, |s, cx| s.toast_ok(msg, cx));
            self.search_input
                .update(cx, |s, cx| s.set_value("", window, cx));
            self.reload_products(cx);
            cx.notify();
        } else {
            let msg = format!("No se encontró producto para '{trimmed}'");
            self.store.update(cx, |s, cx| s.toast_err(msg, cx));
        }
    }

    pub fn add_to_cart(&mut self, product: Product, mode: SaleUnitMode, cx: &mut Context<Self>) {
        if product.stock_units <= 0 {
            let msg = format!("'{}' está agotado (stock 0).", product.name);
            self.store.update(cx, |s, cx| s.toast_err(msg, cx));
            return;
        }

        let needed = match mode {
            SaleUnitMode::Unit => 1,
            SaleUnitMode::Pack => product.units_per_pack.max(1),
        };
        let in_cart: i32 = self
            .cart
            .iter()
            .filter(|c| c.product.id == product.id)
            .map(|c| c.units_deducted())
            .sum();

        if in_cart + needed > product.stock_units {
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
            let pid = self.cart[idx].product.id;
            let max_stock = self.cart[idx].product.stock_units;
            let step = match self.cart[idx].mode {
                SaleUnitMode::Unit => delta,
                SaleUnitMode::Pack => delta * self.cart[idx].product.units_per_pack.max(1),
            };
            let current: i32 = self
                .cart
                .iter()
                .filter(|c| c.product.id == pid)
                .map(|c| c.units_deducted())
                .sum();
            if current + step > max_stock {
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

        let total = self.cart_total();
        let entered = self.total_paid_entered(cx);
        let effective_method = self
            .pending_payments
            .last()
            .map(|p| p.method)
            .unwrap_or(self.payment_method);

        let cash_received = if entered > 0.0 {
            if entered < total - 0.001 {
                let msg = format!(
                    "Monto insuficiente: falta {}",
                    format_soles(total - entered)
                );
                self.store.update(cx, |s, cx| s.toast_err(msg, cx));
                return;
            }
            entered
        } else {
            total
        };

        let result = self
            .store
            .read(cx)
            .db()
            .record_sale(&self.cart, effective_method, cash_received);

        match result {
            Ok((sale, items)) => {
                let _ = save_ticket_file(&sale, &items);
                let mut msg = format!(
                    "Venta #{:06} finalizada — Total {} | Vuelto {}",
                    sale.id,
                    format_soles(sale.total),
                    format_soles(sale.change_amount)
                );
                if and_print {
                    match print_ticket_windows(&sale, &items) {
                        Ok(_) => msg.push_str(" (Enviado a impresora)"),
                        Err(e) => msg.push_str(&format!(" (Ticket guardado; aviso: {e})")),
                    }
                }
                self.last_sale = Some((sale, items));
                self.cart.clear();
                self.pending_payments.clear();
                self.cash_received_input
                    .update(cx, |s, cx| s.set_value("", window, cx));
                self.store.update(cx, |s, cx| {
                    s.notify_data_changed(cx);
                    s.toast_ok(msg, cx);
                });
                // Transición a la pantalla dedicada de Venta Exitosa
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

    /// Calcula el ancho exacto por tarjeta para llenar el 100% del panel derecho
    /// en cualquier resolución (equivalente a CSS Grid `repeat(auto-fill, minmax(204px, 1fr))`).
    fn compute_tile_width(window: &Window) -> f32 {
        let vp_w = f32::from(window.viewport_size().width);
        // 80px rail + 360px panel pedido + 36px gaps/padding externos + 40px padding interno + 6px scrollbar
        let inner_w = (vp_w - 80.0 - 360.0 - 36.0 - 40.0 - 6.0).max(220.0);
        let gap = 12.0_f32;
        let min_card_w = 204.0_f32;
        let cols = ((inner_w + gap) / (min_card_w + gap)).floor().max(1.0);
        ((inner_w - gap * (cols - 1.0)) / cols).floor().max(170.0)
    }

    fn render_category_grid(&self, tile_w: f32, cx: &mut Context<Self>) -> impl IntoElement {
        let mut grid = h_flex().w_full().flex_wrap().gap_3().pb_4();
        for (idx, &cat) in PRODUCT_CATEGORIES.iter().enumerate() {
            let count = self
                .all_products
                .iter()
                .filter(|prod| prod.category == cat)
                .count();
            let cat_s = cat.to_string();
            grid = grid.child(
                CategoryTileCard::new(idx, tile_w, cat, count).on_select(cx.listener(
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

    fn render_product_grid(&self, tile_w: f32, cx: &mut Context<Self>) -> impl IntoElement {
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
            let mut grid = h_flex().w_full().flex_wrap().gap_3().pb_4();
            for (idx, prod) in self.filtered_products.iter().enumerate() {
                let p_u = prod.clone();
                let p_k = prod.clone();
                let mut tile = ProductTileCard::new(idx, tile_w, prod.clone()).on_add_unit(
                    cx.listener(move |this, _, _, cx| {
                        this.add_to_cart(p_u.clone(), SaleUnitMode::Unit, cx);
                    }),
                );
                if prod.has_pack() {
                    tile = tile.on_add_pack(cx.listener(move |this, _, _, cx| {
                        this.add_to_cart(p_k.clone(), SaleUnitMode::Pack, cx);
                    }));
                }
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
        let tile_w = Self::compute_tile_width(window);
        let drill_from = self.drill_from_x;
        let mode_from = self.right_slide_from_x;

        let content = match self.right_mode {
            PosRightMode::Checkout => {
                checkout_view::render_checkout_view(self, cx).into_any_element()
            }
            PosRightMode::Catalog => {
                let inner = match (self.catalog_tab, &self.selected_category) {
                    (CatalogTab::Categories, None) => {
                        self.render_category_grid(tile_w, cx).into_any_element()
                    }
                    _ => self.render_product_grid(tile_w, cx).into_any_element(),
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
                                Animation::new(DURATION_NORMAL).with_easing(ease_out_quint()),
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
