mod extra_panels;
mod product_editor;
mod product_inspector;
mod product_table;

use crate::domain::money::{format_soles, parse_money, parse_non_neg_i32, round_money};
use crate::domain::product::{CategoryRecord, Product, ProductPresentation, StockMovement};
use crate::infra::config::UiConfig;
use crate::state::store::{AppStore, StoreEvent};
use crate::ui::motion::{DURATION_FAST, DURATION_NORMAL, lerp};
use crate::ui::tokens::{
    DANGER_COLOR, FONT_HEADING, Palette, SUCCESS_COLOR, ThemeMotion, WARNING_COLOR, tint_bg,
};
use crate::ui::{ActionLottieKind, ActionLottiePayload, AppIcon, KpiCard, SearchBar};
use chrono::{Duration, Local};
use gpui_kit::assets::IconName;
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::component::{StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InventoryTab {
    Products,
    Categories,
    Kardex,
}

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
    pub presentations: Vec<ProductPresentation>,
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
                .new(|cx| InputState::new(window, cx).placeholder("assets/products/dulces.jpg")),
            cost: cx.new(|cx| InputState::new(window, cx).placeholder("0.00")),
            unit_price: cx.new(|cx| InputState::new(window, cx).placeholder("0.00")),
            pack_price: cx.new(|cx| InputState::new(window, cx).placeholder("Precio S/")),
            units_per_pack: cx.new(|cx| InputState::new(window, cx).placeholder("Unds.")),
            pack_label: cx
                .new(|cx| InputState::new(window, cx).placeholder("Ej. Docena / Bolsa x100")),
            presentations: Vec::new(),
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
            .update(cx, |s, cx| s.set_value("", window, cx));
        self.units_per_pack
            .update(cx, |s, cx| s.set_value("", window, cx));
        self.pack_label
            .update(cx, |s, cx| s.set_value("", window, cx));
        self.presentations.clear();
        self.stock.update(cx, |s, cx| s.set_value("0", window, cx));
        self.min_stock
            .update(cx, |s, cx| s.set_value("5", window, cx));
    }

    fn load_product(&mut self, p: &Product, window: &mut Window, cx: &mut Context<InventoryView>) {
        self.category = p.category.clone();
        self.presentations = p.presentations.clone();
        let fields = [
            (&self.barcode, p.barcode.clone()),
            (&self.name, p.name.clone()),
            (&self.image_path, p.image_path.clone()),
            (&self.cost, format!("{:.2}", p.cost_price)),
            (&self.unit_price, format!("{:.2}", p.unit_price)),
            (&self.pack_price, String::new()),
            (&self.units_per_pack, String::new()),
            (&self.pack_label, String::new()),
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
    pub active_tab: InventoryTab,
    pub search_input: Entity<InputState>,
    pub selected_category: String,
    pub only_low_stock: bool,
    pub products: Vec<Product>,
    pub selected_product_id: Option<i64>,
    pub selected_movements: Vec<StockMovement>,
    pub show_kpis: bool,
    pub kpis_seq: usize,
    pub inv_value_total: f64,
    pub inv_total_count: usize,
    pub inv_out_count: usize,
    pub categories: Vec<CategoryRecord>,
    pub stock_movements: Vec<StockMovement>,
    pub kardex_search_input: Entity<InputState>,
    pub kardex_kind_filter: String,
    pub kardex_days_filter: Option<i64>,
    pub cat_name_input: Entity<InputState>,
    pub editing_cat_id: Option<i64>,
    pub editing_id: Option<i64>, // Some(0) = new, Some(id) = edit
    pub editor_closing: bool,
    pub editor_seq: usize,
    pub form: ProductForm,
    pub restock_product: Option<Product>,
    pub restock_qty_input: Entity<InputState>,
    pub restock_cost_input: Entity<InputState>,
    pub restock_supplier_input: Entity<InputState>,
    pub restock_note_input: Entity<InputState>,
    pub restock_as_egreso: bool,
    _subscriptions: Vec<Subscription>,
}

impl InventoryView {
    pub fn new(store: Entity<AppStore>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let search_input =
            cx.new(|cx| InputState::new(window, cx).placeholder("Buscar producto o código..."));
        let kardex_search_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder("Buscar producto, proveedor o ticket...")
        });
        let cat_name_input =
            cx.new(|cx| InputState::new(window, cx).placeholder("Nombre de la categoría (ej. Helados, Abarrotes)..."));
        let restock_qty_input =
            cx.new(|cx| InputState::new(window, cx).placeholder("Ej. 24"));
        let restock_cost_input =
            cx.new(|cx| InputState::new(window, cx).placeholder("Ej. 48.00"));
        let restock_supplier_input =
            cx.new(|cx| InputState::new(window, cx).placeholder("Ej. Distribuidora Lima"));
        let restock_note_input =
            cx.new(|cx| InputState::new(window, cx).placeholder("Ej. 2 paquetes x12"));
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

        let sub_kardex_search = cx.subscribe_in(
            &kardex_search_input,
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
            active_tab: InventoryTab::Products,
            search_input,
            selected_category: "Todos".to_string(),
            only_low_stock: false,
            products: Vec::new(),
            selected_product_id: None,
            selected_movements: Vec::new(),
            show_kpis: false,
            kpis_seq: 0,
            inv_value_total: 0.0,
            inv_total_count: 0,
            inv_out_count: 0,
            categories: Vec::new(),
            stock_movements: Vec::new(),
            kardex_search_input,
            kardex_kind_filter: "Todos".to_string(),
            kardex_days_filter: Some(29),
            cat_name_input,
            editing_cat_id: None,
            editing_id: None,
            editor_closing: false,
            editor_seq: 0,
            form,
            restock_product: None,
            restock_qty_input,
            restock_cost_input,
            restock_supplier_input,
            restock_note_input,
            restock_as_egreso: true,
            _subscriptions: vec![sub_search, sub_kardex_search, sub_store],
        };
        view.reload(cx);
        view
    }

    pub fn select_product(&mut self, product_id: i64, cx: &mut Context<Self>) {
        self.selected_product_id = Some(product_id);
        self.editing_id = None;
        self.restock_product = None;
        self.selected_movements = self
            .store
            .read(cx)
            .db()
            .list_stock_movements_for_product(product_id, 5)
            .unwrap_or_default();
        cx.notify();
    }

    pub fn reload(&mut self, cx: &App) {
        let q = self.search_input.read(cx).value().to_string();
        let kq = self.kardex_search_input.read(cx).value().to_string();
        let since_str = self.kardex_days_filter.map(|d| {
            (Local::now().date_naive() - Duration::days(d))
                .format("%Y-%m-%d")
                .to_string()
        });

        let db = self.store.read(cx).db();
        self.categories = db.list_categories().unwrap_or_default();
        self.stock_movements = db
            .list_stock_movements_filtered(&kq, &self.kardex_kind_filter, since_str.as_deref(), 120)
            .unwrap_or_default();

        if let Ok(all) = db.list_products("", "Todos") {
            self.inv_total_count = all.len();
            self.inv_out_count = all.iter().filter(|p| p.stock_units <= 0).count();
            self.inv_value_total = round_money(
                all.iter()
                    .map(|p| p.cost_price * p.stock_units.max(0) as f64)
                    .sum(),
            );
        }

        if let Ok(mut list) = db.list_products(&q, &self.selected_category) {
            if self.only_low_stock {
                list.retain(|p| p.is_low_stock());
            }
            self.products = list;
        }

        if let Some(sel) = self.selected_product_id {
            if !self.products.iter().any(|p| p.id == sel) {
                self.selected_product_id = self.products.first().map(|p| p.id);
            }
        } else {
            self.selected_product_id = self.products.first().map(|p| p.id);
        }

        if let Some(sel) = self.selected_product_id {
            self.selected_movements = db
                .list_stock_movements_for_product(sel, 5)
                .unwrap_or_default();
        } else {
            self.selected_movements.clear();
        }
    }

    pub fn save_category(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let name = self.cat_name_input.read(cx).value().trim().to_string();
        if name.is_empty() {
            self.store
                .update(cx, |s, cx| s.toast_err("Ingresa el nombre de la categoría.", cx));
            return;
        }
        let res = if let Some(cid) = self.editing_cat_id {
            self.store.read(cx).db().rename_category(cid, &name)
        } else {
            self.store
                .read(cx)
                .db()
                .create_category(&name)
                .map(|_| ())
        };
        match res {
            Ok(_) => {
                let verb = if self.editing_cat_id.is_some() {
                    "renombrada"
                } else {
                    "creada"
                };
                self.editing_cat_id = None;
                self.cat_name_input
                    .update(cx, |s, cx| s.set_value("", window, cx));
                self.store.update(cx, |s, cx| {
                    s.notify_data_changed(cx);
                    s.toast_ok(format!("Categoría '{name}' {verb}."), cx);
                });
            }
            Err(e) => {
                self.store.update(cx, |s, cx| {
                    s.toast_err(format!("No se pudo guardar la categoría: {e}"), cx);
                });
            }
        }
    }

    pub fn open_restock(&mut self, product: Product, window: &mut Window, cx: &mut Context<Self>) {
        self.editing_id = None;
        self.restock_product = Some(product);
        self.restock_qty_input
            .update(cx, |s, cx| s.set_value("", window, cx));
        self.restock_cost_input
            .update(cx, |s, cx| s.set_value("", window, cx));
        self.restock_supplier_input
            .update(cx, |s, cx| s.set_value("", window, cx));
        self.restock_note_input
            .update(cx, |s, cx| s.set_value("", window, cx));
        cx.notify();
    }

    pub fn confirm_restock(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(prod) = self.restock_product.clone() else {
            return;
        };
        let qty = parse_non_neg_i32(&self.restock_qty_input.read(cx).value(), 0);
        if qty <= 0 {
            self.store.update(cx, |s, cx| {
                s.toast_err("Ingresa una cantidad mayor a 0.", cx);
            });
            return;
        }
        let total_cost = parse_money(&self.restock_cost_input.read(cx).value());
        let supplier = self.restock_supplier_input.read(cx).value().trim().to_string();
        let note = self.restock_note_input.read(cx).value().trim().to_string();

        let session_id = if self.restock_as_egreso && total_cost > 0.004 {
            self.store
                .read(cx)
                .db()
                .get_open_cash_session()
                .ok()
                .flatten()
                .map(|s| s.id)
        } else {
            None
        };

        let res = self.store.read(cx).db().restock_product(
            prod.id,
            qty,
            total_cost,
            &supplier,
            &note,
            session_id,
        );
        match res {
            Ok(_) => {
                self.restock_product = None;
                self.restock_qty_input
                    .update(cx, |s, cx| s.set_value("", window, cx));
                let mut msg = format!("Stock repuesto: +{} und. de '{}'", qty, prod.name);
                if session_id.is_some() {
                    msg.push_str(&format!(" (Egreso {} en caja)", format_soles(total_cost)));
                }
                self.store.update(cx, |s, cx| {
                    s.notify_data_changed(cx);
                    s.play_action_lottie(
                        ActionLottiePayload {
                            kind: ActionLottieKind::Restock,
                            title: format!("+{qty} und. agregadas"),
                            subtitle: msg.clone(),
                            badge: "Stock Repuesto".to_string(),
                            auto_dismiss_ms: Some(1700),
                        },
                        cx,
                    );
                    s.toast_ok(msg, cx);
                });
            }
            Err(e) => {
                self.store.update(cx, |s, cx| {
                    s.toast_err(format!("Error reponiendo stock: {e}"), cx);
                });
            }
        }
    }

    pub fn start_new(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.restock_product = None;
        let was_open = self.editing_id.is_some() && !self.editor_closing;
        self.editing_id = Some(0);
        self.editor_closing = false;
        if !was_open {
            self.editor_seq += 1;
        }
        self.form.reset(window, cx);
        cx.notify();
    }

    pub fn start_edit(&mut self, p: &Product, window: &mut Window, cx: &mut Context<Self>) {
        self.restock_product = None;
        let was_open = self.editing_id.is_some() && !self.editor_closing;
        self.editing_id = Some(p.id);
        self.editor_closing = false;
        if !was_open {
            self.editor_seq += 1;
        }
        self.form.load_product(p, window, cx);
        cx.notify();
    }

    pub fn close_editor_animated(&mut self, cx: &mut Context<Self>) {
        if self.editing_id.is_none() || self.editor_closing {
            return;
        }
        self.editor_closing = true;
        self.editor_seq += 1;
        let seq = self.editor_seq;
        cx.notify();

        cx.spawn(async move |weak, cx| {
            cx.background_executor().timer(DURATION_FAST).await;
            let _ = weak.update(cx, |this, cx| {
                if this.editor_seq == seq && this.editor_closing {
                    this.editing_id = None;
                    this.editor_closing = false;
                    cx.notify();
                }
            });
        })
        .detach();
    }

    /// Abre el selector nativo de archivos de Windows para elegir una foto del producto.
    pub fn pick_product_image(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let receiver = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some("Seleccionar imagen del producto (.png / .jpg)".into()),
        });
        let img_input = self.form.image_path.clone();
        let window_handle = window.window_handle();

        cx.spawn(async move |weak, cx| {
            if let Ok(Ok(Some(paths))) = receiver.await
                && let Some(first) = paths.into_iter().next()
            {
                let path_str = first.to_string_lossy().to_string();
                let _ = cx.update_window(window_handle, |_, window, cx| {
                    img_input.update(cx, |s, cx| s.set_value(path_str, window, cx));
                });
                let _ = weak.update(cx, |_, cx| cx.notify());
            }
        })
        .detach();
    }

    pub fn add_presentation_to_form(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let label = self.form.pack_label.read(cx).value().trim().to_string();
        let units = parse_non_neg_i32(&self.form.units_per_pack.read(cx).value(), 0);
        let price = parse_money(&self.form.pack_price.read(cx).value());

        if label.is_empty() || units <= 0 || price <= 0.0 {
            self.store.update(cx, |s, cx| {
                s.toast_err(
                    "Completa nombre, unidades (>0) y precio (>0) para agregar la presentación.",
                    cx,
                )
            });
            return;
        }
        self.form.presentations.push(ProductPresentation {
            id: 0,
            label,
            units_per_pack: units,
            price,
        });
        self.form
            .pack_label
            .update(cx, |s, cx| s.set_value("", window, cx));
        self.form
            .units_per_pack
            .update(cx, |s, cx| s.set_value("", window, cx));
        self.form
            .pack_price
            .update(cx, |s, cx| s.set_value("", window, cx));
        cx.notify();
    }

    pub fn remove_presentation_from_form(&mut self, idx: usize, cx: &mut Context<Self>) {
        if idx < self.form.presentations.len() {
            self.form.presentations.remove(idx);
            cx.notify();
        }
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
            presentations: self.form.presentations.clone(),
        };

        let res = self.store.read(cx).db().upsert_product(&product);
        match res {
            Ok(_) => {
                self.close_editor_animated(cx);
                self.store.update(cx, |s, cx| {
                    s.notify_data_changed(cx);
                    s.toast_ok(format!("Producto '{name}' guardado."), cx);
                });
            }
            Err(e) => {
                self.store
                    .update(cx, |s, cx| s.toast_err(format!("Error guardando: {e}"), cx));
            }
        }
    }

    fn render_category_filters(&self, p: Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let mut row = h_flex().w_full().gap_1p5().flex_wrap();
        let mut all_cats = vec!["Todos".to_string()];
        all_cats.extend(self.categories.iter().map(|c| c.name.clone()));
        for (i, cat) in all_cats.into_iter().enumerate() {
            let active = self.selected_category == cat;
            let cat_s = cat.clone();
            row = row.child(
                div()
                    .id(("inv-cat-pill", i))
                    .cursor_pointer()
                    .px_3()
                    .py_1()
                    .rounded_full()
                    .bg(if active { p.primary } else { p.surface_inset })
                    .border_1()
                    .border_color(if active { p.primary } else { p.border })
                    .hover(move |s| {
                        if active {
                            s.bg(p.primary_hover)
                        } else {
                            s.bg(p.primary_soft).border_color(p.primary_border)
                        }
                    })
                    .text_xs()
                    .font_semibold()
                    .text_color(if active { rgb(0xffffff).into() } else { p.text_muted })
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.selected_category = cat_s.clone();
                        this.reload(cx);
                        cx.notify();
                    }))
                    .child(cat),
            );
        }
        row
    }
}

impl Render for InventoryView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = Palette::at_zone(cx, 0.45);
        let low_count = self.store.read(cx).low_stock_count;
        let warn = rgb(WARNING_COLOR);
        let low_active = self.only_low_stock;

        let low_btn = h_flex()
            .id("inv-filter-low")
            .cursor_pointer()
            .h(px(34.0))
            .px_3()
            .rounded_lg()
            .bg(if low_active {
                tint_bg(warn, 0.16)
            } else {
                p.surface_inset
            })
            .border_1()
            .border_color(if low_active {
                tint_bg(warn, 0.55)
            } else {
                p.border
            })
            .hover(move |s| s.border_color(tint_bg(warn, 0.60)))
            .items_center()
            .gap_1p5()
            .on_click(cx.listener(|this, _, _, cx| {
                this.only_low_stock = !this.only_low_stock;
                this.reload(cx);
                cx.notify();
            }))
            .child(
                AppIcon::new(IconName::TriangleAlert)
                    .size(px(14.0))
                    .color(if low_active { warn.into() } else { p.text_muted }),
            )
            .child(
                div()
                    .text_xs()
                    .font_semibold()
                    .text_color(if low_active { warn.into() } else { p.text })
                    .child(format!("Stock bajo ({low_count})")),
            );

        let new_btn = h_flex()
            .id("inv-new-product")
            .cursor_pointer()
            .h(px(34.0))
            .px_3p5()
            .rounded_lg()
            .bg(p.primary)
            .hover(move |s| s.bg(p.primary_hover))
            .active(move |s| s.bg(p.primary_active))
            .items_center()
            .gap_1p5()
            .on_click(cx.listener(|this, _, window, cx| {
                this.start_new(window, cx);
            }))
            .child(AppIcon::new(IconName::Plus).size(px(15.0)).color(rgb(0xffffff)))
            .child(
                div()
                    .text_xs()
                    .font_bold()
                    .text_color(rgb(0xffffff))
                    .child("Nuevo Producto"),
            );

        let inv_tab_pill = |id: &'static str, label: String, tab: InventoryTab, cx: &mut Context<Self>| {
            let active = self.active_tab == tab;
            div()
                .id(id)
                .cursor_pointer()
                .px_3()
                .py_1p5()
                .rounded_lg()
                .bg(if active { p.primary } else { p.surface_inset })
                .border_1()
                .border_color(if active { p.primary } else { p.border })
                .text_xs()
                .font_semibold()
                .text_color(if active { rgb(0xffffff).into() } else { p.text_muted })
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.active_tab = tab;
                    this.reload(cx);
                    cx.notify();
                }))
                .child(label)
        };

        let toolbar = v_flex()
            .w_full()
            .p_4()
            .gap_2p5()
            .border_b_1()
            .border_color(p.border)
            .child(
                h_flex()
                    .w_full()
                    .items_center()
                    .justify_between()
                    .flex_wrap()
                    .gap_2()
                    .child(
                        h_flex()
                            .items_center()
                            .gap_2()
                            .child(AppIcon::new(IconName::Package).size(px(20.0)).color(p.primary))
                            .child(
                                div()
                                    .font_family(FONT_HEADING)
                                    .text_xl()
                                    .font_bold()
                                    .text_color(p.text)
                                    .child("Gestión de Inventario"),
                            )
                            .children((self.active_tab == InventoryTab::Products).then(|| {
                                let expanded = self.show_kpis;
                                h_flex()
                                    .id("inv-toggle-kpis")
                                    .cursor_pointer()
                                    .px_2()
                                    .h(px(28.0))
                                    .rounded_lg()
                                    .bg(if expanded { p.primary_soft } else { p.surface_inset })
                                    .border_1()
                                    .border_color(if expanded { p.primary_border } else { p.border })
                                    .hover(move |s| {
                                        s.bg(p.primary_soft).border_color(p.primary)
                                    })
                                    .items_center()
                                    .gap_1()
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.show_kpis = !this.show_kpis;
                                        this.kpis_seq += 1;
                                        cx.notify();
                                    }))
                                    .child(
                                        AppIcon::new(if expanded {
                                            IconName::ChevronUp
                                        } else {
                                            IconName::ChevronDown
                                        })
                                        .size(px(14.0))
                                        .color(if expanded { p.primary } else { p.text_muted }),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_semibold()
                                            .text_color(if expanded {
                                                p.primary
                                            } else {
                                                p.text_muted
                                            })
                                            .child("Resumen"),
                                    )
                            }))
                            .child(
                                h_flex()
                                    .ml_2()
                                    .gap_1p5()
                                    .child(inv_tab_pill(
                                        "inv-tab-prods",
                                        format!("Productos ({})", self.products.len()),
                                        InventoryTab::Products,
                                        cx,
                                    ))
                                    .child(inv_tab_pill(
                                        "inv-tab-cats",
                                        format!("Categorías ({})", self.categories.len()),
                                        InventoryTab::Categories,
                                        cx,
                                    ))
                                    .child(inv_tab_pill(
                                        "inv-tab-kardex",
                                        format!("Kardex ({})", self.stock_movements.len()),
                                        InventoryTab::Kardex,
                                        cx,
                                    )),
                            ),
                    )
                    .child(h_flex().gap_2().child(low_btn).child(new_btn)),
            )
            .children((self.active_tab == InventoryTab::Products).then(|| {
                let ok_green = rgb(SUCCESS_COLOR);
                let danger_red = rgb(DANGER_COLOR);
                let sc = ThemeMotion::current_scale(cx);
                let target_h = 156.0 * sc;
                let expanded = self.show_kpis;
                let anim_seq = self.kpis_seq;
                let anim_dur = UiConfig::anim_dur(cx, DURATION_NORMAL);

                let kpis_drawer = (expanded || anim_seq > 0).then(|| {
                    let from_h = if expanded { 0.0 } else { target_h };
                    let to_h = if expanded { target_h } else { 0.0 };
                    let from_op = if expanded { 0.0 } else { 1.0 };
                    let to_op = if expanded { 1.0 } else { 0.0 };

                    div()
                        .w_full()
                        .overflow_hidden()
                        .child(
                            h_flex()
                                .w_full()
                                .pt_1()
                                .pb_5()
                                .gap_2p5()
                                .child(KpiCard::new(
                                    "Valor de Inventario",
                                    format_soles(self.inv_value_total),
                                    "Costo en stock actual",
                                    p.primary.into(),
                                    IconName::Wallet,
                                ))
                                .child(KpiCard::new(
                                    "Total Productos",
                                    self.inv_total_count.to_string(),
                                    format!("{} categorías", self.categories.len()),
                                    p.primary.into(),
                                    IconName::Package,
                                ))
                                .child(KpiCard::new(
                                    "Stock Bajo",
                                    low_count.to_string(),
                                    "Por debajo del mínimo",
                                    warn,
                                    IconName::TriangleAlert,
                                ))
                                .child(KpiCard::new(
                                    "Sin Stock",
                                    self.inv_out_count.to_string(),
                                    if self.inv_out_count == 0 {
                                        "Todo disponible"
                                    } else {
                                        "Requiere reposición"
                                    },
                                    if self.inv_out_count == 0 {
                                        ok_green
                                    } else {
                                        danger_red
                                    },
                                    IconName::CircleCheck,
                                )),
                        )
                        .with_animation(
                            ("inv-kpis-slide", anim_seq),
                            Animation::new(anim_dur).with_easing(ease_out_quint()),
                            move |el, delta| {
                                el.h(px(lerp(from_h, to_h, delta)))
                                    .opacity(lerp(from_op, to_op, delta))
                            },
                        )
                });

                v_flex()
                    .w_full()
                    .children(kpis_drawer)
                    .child(
                        v_flex()
                            .w_full()
                            .gap_2p5()
                            .child(SearchBar::new(&self.search_input))
                            .child(self.render_category_filters(p, cx)),
                    )
            }));

        let main_body = match self.active_tab {
            InventoryTab::Products => product_table::render_table(self, cx).into_any_element(),
            InventoryTab::Categories => extra_panels::render_categories_panel(self, cx),
            InventoryTab::Kardex => extra_panels::render_kardex_panel(self, cx),
        };

        let show_inspector = self.active_tab == InventoryTab::Products
            && self.editing_id.is_none()
            && self.restock_product.is_none();

        h_flex()
            .size_full()
            .min_h_0()
            .p_3()
            .gap_3()
            .bg(p.canvas)
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .rounded_xl()
                    .overflow_hidden()
                    .bg(p.surface)
                    .border_1()
                    .border_color(p.border)
                    .shadow_sm()
                    .child(toolbar)
                    .child(main_body),
            )
            .when(show_inspector, |el| {
                el.child(
                    v_flex()
                        .w(px(360.0))
                        .flex_shrink_0()
                        .h_full()
                        .rounded_xl()
                        .overflow_hidden()
                        .bg(p.surface)
                        .border_1()
                        .border_color(p.border)
                        .shadow_sm()
                        .p_4()
                        .child(product_inspector::render_inspector(self, cx)),
                )
            })
            .when(self.restock_product.is_some(), |el| {
                el.child(
                    v_flex()
                        .w(px(360.0))
                        .h_full()
                        .rounded_xl()
                        .overflow_hidden()
                        .bg(p.surface)
                        .border_1()
                        .border_color(p.border)
                        .shadow_sm()
                        .p_4()
                        .child(extra_panels::render_restock_drawer(self, cx)),
                )
            })
            .when(self.editing_id.is_some(), |el| {
                let closing = self.editor_closing;
                let base_dur = if closing {
                    DURATION_FAST
                } else {
                    DURATION_NORMAL
                };
                let anim_dur = UiConfig::anim_dur(cx, base_dur);
                el.child(
                    div()
                        .h_full()
                        .overflow_hidden()
                        .child(
                            v_flex()
                                .w(px(400.0))
                                .h_full()
                                .rounded_xl()
                                .overflow_hidden()
                                .bg(p.surface)
                                .border_1()
                                .border_color(p.border)
                                .shadow_sm()
                                .p_4()
                                .child(product_editor::render_editor(self, cx)),
                        )
                        .with_animation(
                            ("inv-editor-drawer", self.editor_seq),
                            Animation::new(anim_dur).with_easing(ease_out_quint()),
                            move |el, delta| {
                                let progress = if closing { 1.0 - delta } else { delta };
                                el.w(px(lerp(0.0, 400.0, progress))).opacity(progress)
                            },
                        ),
                )
            })
    }
}
