mod product_editor;
mod product_table;

use crate::domain::money::{parse_money, parse_non_neg_i32};
use crate::domain::product::Product;
use crate::state::store::{AppStore, StoreEvent};
use crate::ui::motion::{DURATION_NORMAL, lerp};
use crate::ui::SearchBar;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::component::{ActiveTheme as _, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

pub struct ProductForm {
    pub barcode: Entity<InputState>,
    pub name: Entity<InputState>,
    pub category: String,
    pub image_path: Entity<InputState>,
    pub cost: Entity<InputState>,
    pub unit_price: Entity<InputState>,
    pub pack_price: Entity<InputState>,
    pub units_per_pack: Entity<InputState>,
    pub pack_label: Entity<InputState>,
    pub stock: Entity<InputState>,
    pub min_stock: Entity<InputState>,
}

impl ProductForm {
    fn new(window: &mut Window, cx: &mut Context<InventoryView>) -> Self {
        Self {
            barcode: cx.new(|cx| InputState::new(window, cx).placeholder("Ej. 7750885001234")),
            name: cx.new(|cx| InputState::new(window, cx).placeholder("Ej. Sublime Clásico 30g")),
            category: "Dulces".to_string(),
            image_path: cx
                .new(|cx| InputState::new(window, cx).placeholder("assets/products/dulces.png")),
            cost: cx.new(|cx| InputState::new(window, cx).placeholder("0.00")),
            unit_price: cx.new(|cx| InputState::new(window, cx).placeholder("0.00")),
            pack_price: cx.new(|cx| InputState::new(window, cx).placeholder("0.00")),
            units_per_pack: cx.new(|cx| InputState::new(window, cx).placeholder("1")),
            pack_label: cx
                .new(|cx| InputState::new(window, cx).placeholder("Paquete / Docena / Caja")),
            stock: cx.new(|cx| InputState::new(window, cx).placeholder("0")),
            min_stock: cx.new(|cx| InputState::new(window, cx).placeholder("5")),
        }
    }

    fn reset(&mut self, window: &mut Window, cx: &mut Context<InventoryView>) {
        self.category = "Dulces".to_string();
        self.barcode.update(cx, |s, cx| s.set_value("", window, cx));
        self.name.update(cx, |s, cx| s.set_value("", window, cx));
        self.image_path
            .update(cx, |s, cx| s.set_value("", window, cx));
        self.cost.update(cx, |s, cx| s.set_value("0.00", window, cx));
        self.unit_price
            .update(cx, |s, cx| s.set_value("0.00", window, cx));
        self.pack_price
            .update(cx, |s, cx| s.set_value("0.00", window, cx));
        self.units_per_pack
            .update(cx, |s, cx| s.set_value("1", window, cx));
        self.pack_label
            .update(cx, |s, cx| s.set_value("Paquete", window, cx));
        self.stock.update(cx, |s, cx| s.set_value("0", window, cx));
        self.min_stock
            .update(cx, |s, cx| s.set_value("5", window, cx));
    }

    fn load_product(&mut self, p: &Product, window: &mut Window, cx: &mut Context<InventoryView>) {
        self.category = p.category.clone();
        let fields = [
            (&self.barcode, p.barcode.clone()),
            (&self.name, p.name.clone()),
            (&self.image_path, p.image_path.clone()),
            (&self.cost, format!("{:.2}", p.cost_price)),
            (&self.unit_price, format!("{:.2}", p.unit_price)),
            (&self.pack_price, format!("{:.2}", p.pack_price)),
            (&self.units_per_pack, p.units_per_pack.to_string()),
            (&self.pack_label, p.pack_label.clone()),
            (&self.stock, p.stock_units.to_string()),
            (&self.min_stock, p.min_stock.to_string()),
        ];
        for (entity, val) in fields {
            entity.update(cx, |s, cx| s.set_value(val, window, cx));
        }
    }
}

pub struct InventoryView {
    pub store: Entity<AppStore>,
    pub search_input: Entity<InputState>,
    pub only_low_stock: bool,
    pub products: Vec<Product>,
    pub editing_id: Option<i64>, // Some(0) = new, Some(id) = edit
    pub editor_seq: usize,
    pub form: ProductForm,
    _subscriptions: Vec<Subscription>,
}

impl InventoryView {
    pub fn new(store: Entity<AppStore>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let search_input =
            cx.new(|cx| InputState::new(window, cx).placeholder("Buscar producto o código..."));
        let form = ProductForm::new(window, cx);

        let sub_search = cx.subscribe_in(
            &search_input,
            window,
            |this, _, event: &InputEvent, _, cx| {
                if matches!(event, InputEvent::Change) {
                    this.reload(cx);
                    cx.notify();
                }
            },
        );

        let sub_store = cx.subscribe(&store, |this, _, event: &StoreEvent, cx| {
            if matches!(event, StoreEvent::DataChanged) {
                this.reload(cx);
                cx.notify();
            }
        });

        let mut view = Self {
            store,
            search_input,
            only_low_stock: false,
            products: Vec::new(),
            editing_id: None,
            editor_seq: 0,
            form,
            _subscriptions: vec![sub_search, sub_store],
        };
        view.reload(cx);
        view
    }

    pub fn reload(&mut self, cx: &App) {
        let q = self.search_input.read(cx).value().to_string();
        let db = self.store.read(cx).db();
        if let Ok(mut list) = db.list_products(&q, "Todos") {
            if self.only_low_stock {
                list.retain(|p| p.is_low_stock());
            }
            self.products = list;
        }
    }

    pub fn start_new(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.editing_id = Some(0);
        self.editor_seq += 1;
        self.form.reset(window, cx);
        cx.notify();
    }

    pub fn start_edit(&mut self, p: &Product, window: &mut Window, cx: &mut Context<Self>) {
        self.editing_id = Some(p.id);
        self.editor_seq += 1;
        self.form.load_product(p, window, cx);
        cx.notify();
    }

    pub fn save_product(&mut self, cx: &mut Context<Self>) {
        let Some(id) = self.editing_id else { return };
        let name = self.form.name.read(cx).value().trim().to_string();
        if name.is_empty() {
            self.store
                .update(cx, |s, cx| s.toast_err("El nombre es obligatorio.", cx));
            return;
        }

        let pack_label = self.form.pack_label.read(cx).value().trim().to_string();
        let product = Product {
            id,
            barcode: self.form.barcode.read(cx).value().trim().to_string(),
            name: name.clone(),
            category: self.form.category.clone(),
            image_path: self.form.image_path.read(cx).value().trim().to_string(),
            cost_price: parse_money(&self.form.cost.read(cx).value()),
            unit_price: parse_money(&self.form.unit_price.read(cx).value()),
            pack_price: parse_money(&self.form.pack_price.read(cx).value()),
            units_per_pack: parse_non_neg_i32(&self.form.units_per_pack.read(cx).value(), 1).max(1),
            pack_label: if pack_label.is_empty() {
                "Paquete".to_string()
            } else {
                pack_label
            },
            stock_units: parse_non_neg_i32(&self.form.stock.read(cx).value(), 0),
            min_stock: parse_non_neg_i32(&self.form.min_stock.read(cx).value(), 5),
        };

        let res = self.store.read(cx).db().upsert_product(&product);
        match res {
            Ok(_) => {
                self.editing_id = None;
                self.store.update(cx, |s, cx| {
                    s.notify_data_changed(cx);
                    s.toast_ok(format!("Producto '{name}' guardado."), cx);
                });
                cx.notify();
            }
            Err(e) => {
                self.store
                    .update(cx, |s, cx| s.toast_err(format!("Error guardando: {e}"), cx));
            }
        }
    }
}

impl Render for InventoryView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme().clone();
        let low_count = self.store.read(cx).low_stock_count;

        let low_btn = Button::new("inv-filter-low")
            .small()
            .label(format!("Solo stock bajo ({low_count})"));
        let low_btn = if self.only_low_stock {
            low_btn.warning()
        } else {
            low_btn.secondary()
        };

        let toolbar = SearchBar::new(&self.search_input)
            .action(low_btn.on_click(cx.listener(|this, _, _, cx| {
                this.only_low_stock = !this.only_low_stock;
                this.reload(cx);
                cx.notify();
            })))
            .action(
                Button::new("inv-new-product")
                    .small()
                    .primary()
                    .label("+ Nuevo Producto")
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.start_new(window, cx);
                    })),
            );

        h_flex()
            .size_full()
            .min_h_0()
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .p_4()
                    .gap_3()
                    .child(toolbar)
                    .child(product_table::render_table(self, cx)),
            )
            .when(self.editing_id.is_some(), |el| {
                el.child(
                    v_flex()
                        .w(px(390.0))
                        .h_full()
                        .bg(theme.secondary)
                        .border_l_1()
                        .border_color(theme.border)
                        .p_4()
                        .child(product_editor::render_editor(self, cx))
                        .with_animation(
                            ("inv-editor-slide", self.editor_seq),
                            Animation::new(DURATION_NORMAL).with_easing(ease_out_quint()),
                            |el, delta| el.opacity(delta).mr(px(lerp(-24.0, 0.0, delta))),
                        ),
                )
            })
    }
}

