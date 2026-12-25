mod cart_panel;
mod checkout_view;
mod product_card;

use crate::domain::money::{format_soles, parse_money};
use crate::domain::product::{PRODUCT_CATEGORIES, Product};
use crate::domain::sale::{CartItem, PaymentMethod, SaleItemRecord, SaleRecord, SaleUnitMode};
use crate::infra::ticket::{print_ticket_windows, save_ticket_file};
use crate::state::store::{AppStore, StoreEvent};
use crate::ui::tokens::Palette;
use crate::ui::{AppIcon, EmptyState, SearchBar};
use gpui_kit::assets::IconName;
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::component::{ActiveTheme as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::*;
use product_card::{CategoryTileCard, ProductTileCard};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CatalogTab {
    Categories,
    AllProducts,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PosRightMode {
    Catalog,
    Checkout,
}

pub struct PosView {
    pub store: Entity<AppStore>,
    pub search_input: Entity<InputState>,
    pub catalog_search_input: Entity<InputState>,
    pub catalog_tab: CatalogTab,
    pub selected_category: Option<String>,
    pub right_mode: PosRightMode,
    pub all_products: Vec<Product>,
    pub filtered_products: Vec<Product>,
    pub cart: Vec<CartItem>,
    pub payment_method: PaymentMethod,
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
                        this.catalog_tab = CatalogTab::AllProducts;
                        this.right_mode = PosRightMode::Catalog;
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
            catalog_tab: CatalogTab::Categories,
            selected_category: None,
            right_mode: PosRightMode::Catalog,
            all_products: Vec::new(),
            filtered_products: Vec::new(),
            cart: Vec::new(),
            payment_method: PaymentMethod::Efectivo,
            cash_received_input,
            last_sale: None,
            _subscriptions: vec![sub_search, sub_cat_search, sub_cash, sub_store],
        };
        view.reload_products(cx);
        view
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
        cx.notify();
    }

    pub fn update_cart_qty(&mut self, idx: usize, delta: i32, cx: &mut Context<Self>) {
        if idx >= self.cart.len() {
            return;
        }
        let next_qty = self.cart[idx].quantity + delta;
        if next_qty <= 0 {
            self.cart.remove(idx);
            if self.cart.is_empty() {
                self.right_mode = PosRightMode::Catalog;
            }
            cx.notify();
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
        cx.notify();
    }

    pub fn cart_total(&self) -> f64 {
        self.cart.iter().map(|i| i.subtotal()).sum()
    }

    pub fn parsed_cash_received(&self, cx: &App) -> f64 {
        parse_money(&self.cash_received_input.read(cx).value())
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
        let cash_received = if self.payment_method == PaymentMethod::Efectivo {
            let entered = self.parsed_cash_received(cx);
            if entered > 0.0 && entered < total - 0.001 {
                let msg = format!(
                    "Efectivo insuficiente: falta {}",
                    format_soles(total - entered)
                );
                self.store.update(cx, |s, cx| s.toast_err(msg, cx));
                return;
            }
            if entered <= 0.0 { total } else { entered }
        } else {
            total
        };

        let result = self
            .store
            .read(cx)
            .db()
            .record_sale(&self.cart, self.payment_method, cash_received);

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
                self.right_mode = PosRightMode::Catalog;
                self.cash_received_input
                    .update(cx, |s, cx| s.set_value("", window, cx));
                self.store.update(cx, |s, cx| {
                    s.notify_data_changed(cx);
                    s.toast_ok(msg, cx);
                });
                cx.notify();
            }
            Err(e) => {
                let msg = format!("Error al registrar venta: {e}");
                self.store.update(cx, |s, cx| s.toast_err(msg, cx));
            }
        }
    }

    fn render_catalog_tabs(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let p = Palette::from_theme(cx.theme());
        let tab_btn = |id: &'static str, label: &'static str, tab: CatalogTab, cx: &mut Context<Self>| {
            let active = self.catalog_tab == tab;
            v_flex()
                .id(id)
                .flex_1()
                .h_full()
                .cursor_pointer()
                .items_center()
                .justify_between()
                .pt_3()
                .hover(move |s| s.bg(p.surface_hover))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.catalog_tab = tab;
                    if tab == CatalogTab::Categories {
                        this.selected_category = None;
                    }
                    this.reload_products(cx);
                    cx.notify();
                }))
                .child(
                    div()
                        .text_xs()
                        .font_semibold()
                        .text_color(if active { p.primary } else { p.text_muted })
                        .child(label),
                )
                .child(div().w_full().h(px(2.0)).bg(if active {
                    p.primary
                } else {
                    gpui_kit::transparent_black()
                }))
        };

        h_flex()
            .w_full()
            .h(px(46.0))
            .border_b_1()
            .border_color(p.border)
            .child(tab_btn("tab-cats", "Categoría", CatalogTab::Categories, cx))
            .child(tab_btn(
                "tab-all",
                "Todos los Productos",
                CatalogTab::AllProducts,
                cx,
            ))
    }

    fn render_category_grid(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let mut grid = v_flex().w_full().gap_3();
        for (row_i, chunk) in PRODUCT_CATEGORIES.chunks(4).enumerate() {
            let mut row = h_flex().w_full().gap_3().items_stretch();
            for (col_i, &cat) in chunk.iter().enumerate() {
                let idx = row_i * 4 + col_i;
                let count = self
                    .all_products
                    .iter()
                    .filter(|prod| prod.category == cat)
                    .count();
                let cat_s = cat.to_string();
                row = row.child(CategoryTileCard::new(idx, cat, count).on_select(cx.listener(
                    move |this, _, _, cx| {
                        this.selected_category = Some(cat_s.clone());
                        this.reload_products(cx);
                        cx.notify();
                    },
                )));
            }
            for _ in chunk.len()..4 {
                row = row.child(div().flex_1());
            }
            grid = grid.child(row);
        }

        div()
            .id("pos-cat-grid-scroll")
            .flex_1()
            .min_h_0()
            .w_full()
            .overflow_y_scroll()
            .p_5()
            .child(grid)
    }

    fn render_product_grid(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let p = Palette::from_theme(cx.theme());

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
            let mut grid = v_flex().w_full().gap_3();
            for (row_i, chunk) in self.filtered_products.chunks(4).enumerate() {
                let mut row = h_flex().w_full().gap_3().items_stretch();
                for (col_i, prod) in chunk.iter().enumerate() {
                    let idx = row_i * 4 + col_i;
                    let p_u = prod.clone();
                    let p_k = prod.clone();
                    let mut tile = ProductTileCard::new(idx, prod.clone()).on_add_unit(
                        cx.listener(move |this, _, _, cx| {
                            this.add_to_cart(p_u.clone(), SaleUnitMode::Unit, cx);
                        }),
                    );
                    if prod.has_pack() {
                        tile = tile.on_add_pack(cx.listener(move |this, _, _, cx| {
                            this.add_to_cart(p_k.clone(), SaleUnitMode::Pack, cx);
                        }));
                    }
                    row = row.child(tile);
                }
                for _ in chunk.len()..4 {
                    row = row.child(div().flex_1());
                }
                grid = grid.child(row);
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
            .flex_1()
            .min_h_0()
            .w_full()
            .children(search_header)
            .children(breadcrumb)
            .child(body)
    }

    fn render_right_panel(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let p = Palette::from_theme(cx.theme());

        let content = match self.right_mode {
            PosRightMode::Checkout => {
                checkout_view::render_checkout_view(self, cx).into_any_element()
            }
            PosRightMode::Catalog => {
                let inner = match (self.catalog_tab, &self.selected_category) {
                    (CatalogTab::Categories, None) => {
                        self.render_category_grid(cx).into_any_element()
                    }
                    _ => self.render_product_grid(cx).into_any_element(),
                };
                v_flex()
                    .size_full()
                    .child(self.render_catalog_tabs(cx))
                    .child(inner)
                    .into_any_element()
            }
        };

        div()
            .flex_1()
            .min_w_0()
            .h_full()
            .rounded_xl()
            .overflow_hidden()
            .bg(p.surface)
            .border_1()
            .border_color(p.border)
            .shadow_sm()
            .child(content)
    }
}

impl Render for PosView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = Palette::from_theme(cx.theme());

        h_flex()
            .size_full()
            .min_h_0()
            .p_3()
            .gap_3()
            .bg(p.canvas)
            .child(cart_panel::render_order_panel(self, cx))
            .child(self.render_right_panel(cx))
    }
}
