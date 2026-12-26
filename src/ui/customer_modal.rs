use crate::domain::customer::Customer;
use crate::infra::config::UiConfig;
use crate::state::store::AppStore;
use crate::ui::form_field::FormField;
use crate::ui::icon::AppIcon;
use crate::ui::motion::{DURATION_FAST, DURATION_NORMAL, lerp};
use crate::ui::tokens::{FONT_HEADING, Palette};
use gpui_kit::assets::IconName;
use gpui_kit::component::input::InputState;
use gpui_kit::component::{StyledExt as _, h_flex, v_flex};
use gpui_kit::*;
use std::rc::Rc;

pub struct CustomerModalStateChanged;

/// Modal a pantalla completa (con `.occlude()`) para registrar rápidamente un nuevo cliente
/// (Nombres, Apellidos, DNI, Fecha de nacimiento y Teléfono) y seleccionarlo en la venta.
pub struct CustomerModal {
    store: Entity<AppStore>,
    open: bool,
    closing: bool,
    seq: usize,
    editing_id: Option<i64>,
    first_name: Entity<InputState>,
    last_name: Entity<InputState>,
    dni: Entity<InputState>,
    birth_date: Entity<InputState>,
    phone: Entity<InputState>,
    on_created: Option<Rc<dyn Fn(Customer, &mut App)>>,
}

impl EventEmitter<CustomerModalStateChanged> for CustomerModal {}

impl CustomerModal {
    pub fn new(store: Entity<AppStore>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self {
            store,
            open: false,
            closing: false,
            seq: 0,
            editing_id: None,
            first_name: cx.new(|cx| InputState::new(window, cx).placeholder("Ej. Juan Carlos")),
            last_name: cx.new(|cx| InputState::new(window, cx).placeholder("Ej. Pérez Quispe")),
            dni: cx.new(|cx| InputState::new(window, cx).placeholder("Ej. 74125896")),
            birth_date: cx.new(|cx| InputState::new(window, cx).placeholder("DD/MM/AAAA (opcional)")),
            phone: cx.new(|cx| InputState::new(window, cx).placeholder("Ej. 987654321")),
            on_created: None,
        }
    }

    pub fn is_active(&self) -> bool {
        self.open
    }

    pub fn dismiss(&mut self, cx: &mut Context<Self>) {
        self.close_animated(cx);
    }

    pub fn show_with_prefill(
        &mut self,
        prefill_name: &str,
        window: &mut Window,
        on_created: impl Fn(Customer, &mut App) + 'static,
        cx: &mut Context<Self>,
    ) {
        self.editing_id = None;
        self.first_name
            .update(cx, |s, cx| s.set_value(prefill_name.trim(), window, cx));
        for field in [&self.last_name, &self.dni, &self.birth_date, &self.phone] {
            field.update(cx, |s, cx| s.set_value("", window, cx));
        }
        self.open = true;
        self.closing = false;
        self.seq += 1;
        self.on_created = Some(Rc::new(on_created));
        cx.emit(CustomerModalStateChanged);
        cx.notify();
    }

    pub fn show_edit(
        &mut self,
        customer: Customer,
        window: &mut Window,
        on_saved: impl Fn(Customer, &mut App) + 'static,
        cx: &mut Context<Self>,
    ) {
        self.editing_id = Some(customer.id);
        self.first_name
            .update(cx, |s, cx| s.set_value(customer.first_name, window, cx));
        self.last_name
            .update(cx, |s, cx| s.set_value(customer.last_name, window, cx));
        self.dni
            .update(cx, |s, cx| s.set_value(customer.dni, window, cx));
        self.birth_date
            .update(cx, |s, cx| s.set_value(customer.birth_date, window, cx));
        self.phone
            .update(cx, |s, cx| s.set_value(customer.phone, window, cx));
        self.open = true;
        self.closing = false;
        self.seq += 1;
        self.on_created = Some(Rc::new(on_saved));
        cx.emit(CustomerModalStateChanged);
        cx.notify();
    }

    fn close_animated(&mut self, cx: &mut Context<Self>) {
        if !self.open || self.closing {
            return;
        }
        self.closing = true;
        let seq = self.seq;
        let dur = UiConfig::anim_dur(cx, DURATION_FAST);
        cx.notify();

        cx.spawn(async move |weak, cx| {
            cx.background_executor().timer(dur).await;
            let _ = weak.update(cx, |this, cx| {
                if this.seq == seq && this.closing {
                    this.open = false;
                    this.closing = false;
                    this.on_created = None;
                    cx.emit(CustomerModalStateChanged);
                    cx.notify();
                }
            });
        })
        .detach();
    }

    fn save(&mut self, cx: &mut Context<Self>) {
        if self.closing {
            return;
        }
        let first = self.first_name.read(cx).value().trim().to_string();
        if first.is_empty() {
            self.store.update(cx, |s, cx| {
                s.toast_err("El nombre del cliente es obligatorio.", cx)
            });
            return;
        }
        let last = self.last_name.read(cx).value().trim().to_string();
        let dni = self.dni.read(cx).value().trim().to_string();
        let birth = self.birth_date.read(cx).value().trim().to_string();
        let phone = self.phone.read(cx).value().trim().to_string();

        if !dni.is_empty() {
            let dup = self
                .store
                .read(cx)
                .db()
                .find_customer_by_dni(&dni, self.editing_id)
                .ok()
                .flatten();
            if let Some(dup) = dup {
                let msg = format!(
                    "El DNI '{}' ya está registrado para {}.",
                    dni,
                    dup.full_name()
                );
                self.store.update(cx, |s, cx| s.toast_err(msg, cx));
                return;
            }
        }

        let is_edit = self.editing_id.is_some();
        let res = if let Some(id) = self.editing_id {
            self.store
                .read(cx)
                .db()
                .update_customer(id, &first, &last, &dni, &birth, &phone)
        } else {
            self.store
                .read(cx)
                .db()
                .create_customer(&first, &last, &dni, &birth, &phone)
        };

        match res {
            Ok(customer) => {
                let full = customer.full_name();
                if let Some(cb) = self.on_created.clone() {
                    cb(customer, cx);
                }
                let toast_msg = if is_edit {
                    format!("Cliente '{full}' actualizado.")
                } else {
                    format!("Cliente '{full}' registrado.")
                };
                self.store.update(cx, |s, cx| {
                    s.toast_ok(toast_msg, cx);
                });
                self.close_animated(cx);
            }
            Err(e) => {
                self.store.update(cx, |s, cx| {
                    s.toast_err(format!("Error registrando cliente: {e}"), cx);
                });
            }
        }
    }
}

impl Render for CustomerModal {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if !self.open {
            return div().into_any_element();
        }

        let p = Palette::at_zone(cx, 0.5);
        let closing = self.closing;
        let phase_id = self.seq * 2 + usize::from(closing);
        let anim_dur = UiConfig::anim_dur(
            cx,
            if closing {
                DURATION_FAST
            } else {
                DURATION_NORMAL
            },
        );

        let card = v_flex()
            .id("customer-modal-card")
            .w(px(460.0))
            .max_w_full()
            .p_5()
            .rounded_2xl()
            .bg(p.surface)
            .border_1()
            .border_color(p.border)
            .shadow_lg()
            .gap_3p5()
            .occlude()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(|_, _, cx| cx.stop_propagation())
            .child(
                h_flex()
                    .w_full()
                    .items_center()
                    .justify_between()
                    .child(
                        h_flex()
                            .items_center()
                            .gap_2p5()
                            .child(
                                div()
                                    .size(px(36.0))
                                    .rounded_xl()
                                    .bg(p.primary_soft)
                                    .border_1()
                                    .border_color(p.primary_border)
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .child(
                                        AppIcon::new(IconName::User)
                                            .size(px(18.0))
                                            .color(p.primary),
                                    ),
                            )
                            .child(
                                v_flex()
                                    .child(
                                        div()
                                            .font_family(FONT_HEADING)
                                            .text_base()
                                            .font_bold()
                                            .text_color(p.text)
                                            .child(if self.editing_id.is_some() {
                                                "Editar Cliente"
                                            } else {
                                                "Nuevo Cliente"
                                            }),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(p.text_muted)
                                            .child(if self.editing_id.is_some() {
                                                "Actualiza los datos del cliente seleccionado."
                                            } else {
                                                "Registra un cliente para ventas y fiados."
                                            }),
                                    ),
                            ),
                    )
                    .child(
                        div()
                            .id("cust-modal-close")
                            .size(px(30.0))
                            .rounded_lg()
                            .bg(p.surface_inset)
                            .border_1()
                            .border_color(p.border)
                            .hover(move |s| s.bg(p.surface_hover).border_color(p.primary))
                            .flex()
                            .items_center()
                            .justify_center()
                            .cursor_pointer()
                            .on_click(cx.listener(|this, _, _, cx| {
                                cx.stop_propagation();
                                this.close_animated(cx);
                            }))
                            .child(AppIcon::new(IconName::Close).size(px(14.0)).color(p.text)),
                    ),
            )
            .child(
                h_flex()
                    .w_full()
                    .gap_2p5()
                    .child(div().flex_1().child(FormField::new("Nombres *", &self.first_name)))
                    .child(div().flex_1().child(FormField::new("Apellidos", &self.last_name))),
            )
            .child(
                h_flex()
                    .w_full()
                    .gap_2p5()
                    .child(div().flex_1().child(FormField::new("DNI", &self.dni)))
                    .child(div().flex_1().child(FormField::new("Teléfono", &self.phone))),
            )
            .child(FormField::new("Fecha de nacimiento", &self.birth_date))
            .child(
                h_flex()
                    .w_full()
                    .pt_2()
                    .gap_2()
                    .child(
                        h_flex()
                            .id("cust-modal-cancel")
                            .flex_1()
                            .h(px(40.0))
                            .cursor_pointer()
                            .rounded_xl()
                            .bg(p.surface_inset)
                            .border_1()
                            .border_color(p.border)
                            .hover(move |s| s.bg(p.surface_hover))
                            .items_center()
                            .justify_center()
                            .text_xs()
                            .font_semibold()
                            .text_color(p.text)
                            .on_click(cx.listener(|this, _, _, cx| {
                                cx.stop_propagation();
                                this.close_animated(cx);
                            }))
                            .child("Cancelar"),
                    )
                    .child(
                        h_flex()
                            .id("cust-modal-save")
                            .flex_1()
                            .h(px(40.0))
                            .cursor_pointer()
                            .rounded_xl()
                            .bg(p.primary)
                            .hover(move |s| s.bg(p.primary_hover))
                            .active(move |s| s.bg(p.primary_active))
                            .items_center()
                            .justify_center()
                            .gap_1p5()
                            .on_click(cx.listener(|this, _, _, cx| {
                                cx.stop_propagation();
                                this.save(cx);
                            }))
                            .child(
                                AppIcon::new(IconName::Check)
                                    .size(px(15.0))
                                    .color(rgb(0xffffff)),
                            )
                            .child(
                                div()
                                    .font_family(FONT_HEADING)
                                    .text_xs()
                                    .font_bold()
                                    .text_color(rgb(0xffffff))
                                    .child(if self.editing_id.is_some() {
                                        "Actualizar Cliente"
                                    } else {
                                        "Guardar Cliente"
                                    }),
                            ),
                    ),
            )
            .with_animation(
                ("cust-card-anim", phase_id),
                Animation::new(anim_dur).with_easing(ease_out_quint()),
                move |el, delta| {
                    let progress = if closing { 1.0 - delta } else { delta };
                    el.opacity(progress).mt(px(lerp(16.0, 0.0, progress)))
                },
            );

        div()
            .id("customer-modal-backdrop")
            .absolute()
            .inset_0()
            .occlude()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_mouse_down(MouseButton::Right, |_, _, cx| cx.stop_propagation())
            .on_scroll(|_, _, cx| cx.stop_propagation())
            .flex()
            .items_center()
            .justify_center()
            .p_4()
            .on_click(cx.listener(|this, _, _, cx| {
                this.close_animated(cx);
            }))
            .child(card)
            .with_animation(
                ("cust-backdrop-anim", phase_id),
                Animation::new(anim_dur).with_easing(ease_out_quint()),
                move |el, delta| {
                    let alpha = if closing {
                        lerp(0.46, 0.0, delta)
                    } else {
                        lerp(0.0, 0.46, delta)
                    };
                    el.bg(hsla(0.0, 0.0, 0.0, alpha))
                },
            )
            .into_any_element()
    }
}
