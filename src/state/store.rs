use crate::domain::cash::DailySummary;
use crate::infra::db::Database;
use crate::ui::AlertData;
use gpui_kit::*;
use std::cell::{Ref, RefCell};
use std::rc::Rc;

#[derive(Debug, Clone)]
pub struct ToastMessage {
    pub text: String,
    pub is_error: bool,
}

/// Eventos de dominio emitidos por `AppStore` para mantener sincronizadas
/// todas las vistas (POS, Inventario, Caja, Navbar) sin acoplamiento directo.
#[derive(Debug, Clone)]
pub enum StoreEvent {
    DataChanged,
    Toast(ToastMessage),
    Alert(AlertData),
}

/// Contenedor reactivo compartido (Entity) que centraliza acceso a BD y
/// métricas globales de la tienda.
pub struct AppStore {
    db: Rc<RefCell<Database>>,
    pub daily_summary: DailySummary,
    pub low_stock_count: usize,
}

impl EventEmitter<StoreEvent> for AppStore {}

impl AppStore {
    pub fn new() -> Self {
        let db = Database::open_default().expect("No se pudo abrir la base de datos rustshop.db");
        let daily_summary = db.get_daily_summary().unwrap_or_default();
        let low_stock_count = db.low_stock_count().unwrap_or(0);
        Self {
            db: Rc::new(RefCell::new(db)),
            daily_summary,
            low_stock_count,
        }
    }

    pub fn db(&self) -> Ref<'_, Database> {
        self.db.borrow()
    }

    pub fn notify_data_changed(&mut self, cx: &mut Context<Self>) {
        self.daily_summary = self.db.borrow().get_daily_summary().unwrap_or_default();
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
}
