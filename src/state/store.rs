use crate::infra::config::BusinessRules;
use crate::infra::db::Database;
use crate::ui::{ActionLottiePayload, AlertData, ConfirmData};
use gpui_kit::*;
use std::cell::{Ref, RefCell};
use std::rc::Rc;

#[derive(Debug, Clone)]
pub struct ToastMessage {
    pub text: String,
    pub is_error: bool,
}

#[derive(Clone)]
pub struct ConfirmRequest {
    pub data: ConfirmData,
    pub on_confirm: Rc<dyn Fn(&mut App)>,
}

/// Eventos de dominio emitidos por `AppStore` para mantener sincronizadas
/// todas las vistas (POS, Inventario, Caja, Navbar) sin acoplamiento directo.
#[derive(Clone)]
pub enum StoreEvent {
    DataChanged,
    Toast(ToastMessage),
    Alert(AlertData),
    Confirm(ConfirmRequest),
    ActionLottie(ActionLottiePayload),
}

/// Contenedor reactivo compartido (Entity) que centraliza acceso a BD y
/// métricas globales de la tienda.
pub struct AppStore {
    db: Rc<RefCell<Database>>,
    pub low_stock_count: usize,
    pub rules: BusinessRules,
}

impl EventEmitter<StoreEvent> for AppStore {}

fn load_bool_setting(db: &Database, key: &str, default: bool) -> bool {
    db.get_setting(key)
        .map(|v| v == "1" || v.eq_ignore_ascii_case("true"))
        .unwrap_or(default)
}

impl AppStore {
    pub fn new() -> Self {
        let db = Database::open_default().expect("No se pudo abrir la base de datos rustshop.db");
        let low_stock_count = db.low_stock_count().unwrap_or(0);
        let active_user_name = db
            .get_setting("active_user_name")
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| "Dueño".to_string());
        let is_owner = load_bool_setting(&db, "active_user_is_owner", true);
        let owner_pin = db.get_setting("owner_pin").unwrap_or_default();
        let rules = BusinessRules {
            show_profit: load_bool_setting(&db, "rule_show_profit", true),
            allow_zero_stock: load_bool_setting(&db, "rule_allow_zero_stock", false),
            low_stock_alert: load_bool_setting(&db, "rule_low_stock_alert", true),
            active_user_name,
            is_owner,
            owner_pin,
        };
        Self {
            db: Rc::new(RefCell::new(db)),
            low_stock_count,
            rules,
        }
    }

    pub fn set_active_profile(&mut self, name: &str, is_owner: bool, cx: &mut Context<Self>) {
        self.rules.active_user_name = name.trim().to_string();
        self.rules.is_owner = is_owner;
        let _ = self
            .db
            .borrow()
            .set_setting("active_user_name", &self.rules.active_user_name);
        let _ = self
            .db
            .borrow()
            .set_setting("active_user_is_owner", if is_owner { "1" } else { "0" });
        self.notify_data_changed(cx);
    }

    pub fn set_owner_pin(&mut self, pin: &str, cx: &mut Context<Self>) {
        self.rules.owner_pin = pin.trim().to_string();
        let _ = self
            .db
            .borrow()
            .set_setting("owner_pin", &self.rules.owner_pin);
        self.notify_data_changed(cx);
    }

    pub fn set_show_profit(&mut self, val: bool, cx: &mut Context<Self>) {
        self.rules.show_profit = val;
        let _ = self
            .db
            .borrow()
            .set_setting("rule_show_profit", if val { "1" } else { "0" });
        self.notify_data_changed(cx);
    }

    pub fn set_allow_zero_stock(&mut self, val: bool, cx: &mut Context<Self>) {
        self.rules.allow_zero_stock = val;
        let _ = self
            .db
            .borrow()
            .set_setting("rule_allow_zero_stock", if val { "1" } else { "0" });
        self.notify_data_changed(cx);
    }

    pub fn set_low_stock_alert(&mut self, val: bool, cx: &mut Context<Self>) {
        self.rules.low_stock_alert = val;
        let _ = self
            .db
            .borrow()
            .set_setting("rule_low_stock_alert", if val { "1" } else { "0" });
        self.notify_data_changed(cx);
    }

    pub fn db(&self) -> Ref<'_, Database> {
        self.db.borrow()
    }

    pub fn notify_data_changed(&mut self, cx: &mut Context<Self>) {
        self.low_stock_count = self.db.borrow().low_stock_count().unwrap_or(0);
        cx.emit(StoreEvent::DataChanged);
        cx.notify();
    }

    /// Notificación rápida no bloqueante (ej. escaneo de código de barras o producto agregado).
    pub fn toast_ok(&mut self, msg: impl Into<String>, cx: &mut Context<Self>) {
        cx.emit(StoreEvent::Toast(ToastMessage {
            text: msg.into(),
            is_error: false,
        }));
    }

    /// Abre un `AlertDialog` modal de error limpio y animado.
    pub fn toast_err(&mut self, msg: impl Into<String>, cx: &mut Context<Self>) {
        cx.emit(StoreEvent::Alert(AlertData::error(
            "No se pudo completar la acción",
            msg,
        )));
    }

    #[allow(dead_code)]
    pub fn alert(&mut self, data: AlertData, cx: &mut Context<Self>) {
        cx.emit(StoreEvent::Alert(data));
    }

    /// Dispara una animación Lottie vectorial de feedback (Reposición, Ingreso/Egreso, Fiado, Cierre, Anulación).
    pub fn play_action_lottie(&mut self, payload: ActionLottiePayload, cx: &mut Context<Self>) {
        cx.emit(StoreEvent::ActionLottie(payload));
    }

    /// Abre un modal de confirmación global (pantalla completa con bloqueo del fondo).
    pub fn confirm(
        &mut self,
        data: ConfirmData,
        on_confirm: impl Fn(&mut App) + 'static,
        cx: &mut Context<Self>,
    ) {
        cx.emit(StoreEvent::Confirm(ConfirmRequest {
            data,
            on_confirm: Rc::new(on_confirm),
        }));
    }
}
