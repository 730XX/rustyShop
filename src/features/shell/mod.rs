use crate::features::cash::CashView;
use crate::features::customers::CustomersView;
use crate::features::inventory::InventoryView;
use crate::features::pos::PosView;
use crate::features::settings::SettingsView;
use crate::infra::config::UiConfig;
use crate::state::store::{AppStore, ConfirmRequest, StoreEvent, ToastMessage};
use crate::ui::motion::{DURATION_FAST, DURATION_NORMAL, lerp};
use crate::ui::tokens::{
    FONT_BODY, FONT_HEADING, Palette, ThemeMotion, WARNING_COLOR, apply_theme_tokens,
};
use crate::ui::{
    AlertData, AlertDialog, AppIcon, CashOpenAnimationOverlay, CashOpenOverlayStateChanged,
    ConfirmDialog, CustomerModal, CustomerModalStateChanged, OpenCashModalStateChanged,
    OpenCashPinpadModal, PresentationsModal, PresentationsModalStateChanged, RadialRevealFinished,
    RadialRevealOverlay, ToastBanner,
};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{Sizable as _, StyledExt as _, Theme, ThemeMode, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use std::time::Duration;

const RAIL_ITEM_H: f32 = 58.0;
const RAIL_ITEM_GAP: f32 = 8.0;
pub const APP_VERSION: &str = "v0.27";

#[cfg(windows)]
fn current_process_ram_mb() -> f64 {
    use windows_sys::Win32::System::ProcessStatus::{
        K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX2,
    };
    use windows_sys::Win32::System::Threading::GetCurrentProcess;
    unsafe {
        // `PrivateWorkingSetSize` es exactamente la misma métrica que muestra
        // la columna "Memoria" del Administrador de tareas de Windows 10/11.
        let mut pmc2: PROCESS_MEMORY_COUNTERS_EX2 = std::mem::zeroed();
        pmc2.cb = std::mem::size_of::<PROCESS_MEMORY_COUNTERS_EX2>() as u32;
        if K32GetProcessMemoryInfo(
            GetCurrentProcess(),
            (&mut pmc2 as *mut PROCESS_MEMORY_COUNTERS_EX2).cast::<PROCESS_MEMORY_COUNTERS>(),
            pmc2.cb,
        ) != 0
            && pmc2.PrivateWorkingSetSize > 0
        {
            return (pmc2.PrivateWorkingSetSize as f64) / (1024.0 * 1024.0);
        }

        let mut pmc: PROCESS_MEMORY_COUNTERS = std::mem::zeroed();
        pmc.cb = std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32;
        if K32GetProcessMemoryInfo(GetCurrentProcess(), &mut pmc, pmc.cb) != 0 {
            return (pmc.WorkingSetSize as f64) / (1024.0 * 1024.0);
        }
    }
    0.0
}

#[cfg(not(windows))]
fn current_process_ram_mb() -> f64 {
    0.0
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActiveTab {
    Pos,
    Inventory,
    Cash,
    Customers,
    Settings,
}

impl ActiveTab {
    fn index(self) -> usize {
        match self {
            ActiveTab::Pos => 0,
            ActiveTab::Inventory => 1,
            ActiveTab::Cash => 2,
            ActiveTab::Customers => 3,
            ActiveTab::Settings => 4,
        }
    }

    fn is_main_rail(self) -> bool {
        !matches!(self, ActiveTab::Settings)
    }

    fn offset_y(self) -> f32 {
        self.index().min(3) as f32 * (RAIL_ITEM_H + RAIL_ITEM_GAP)
    }
}

/// Shell principal: Top Header + Slim Left Icon Rail + Modal `AlertDialog`
/// + transición de tema por onda radial real por componente (`ThemeMotion`).
pub struct AppShell {
    store: Entity<AppStore>,
    pos_view: Entity<PosView>,
    inventory_view: Entity<InventoryView>,
    cash_view: Entity<CashView>,
    customers_view: Entity<CustomersView>,
    settings_view: Entity<SettingsView>,
    prev_tab: ActiveTab,
    active_tab: ActiveTab,
    tab_seq: usize,
    radial_overlay: Entity<RadialRevealOverlay>,
    cash_open_anim: Entity<CashOpenAnimationOverlay>,
    open_cash_modal: Entity<OpenCashPinpadModal>,
    presentations_modal: Entity<PresentationsModal>,
    customer_modal: Entity<CustomerModal>,
    alert: Option<(usize, AlertData, bool)>, // (seq, data, closing)
    alert_seq: usize,
    confirm: Option<(usize, ConfirmRequest, bool)>, // (seq, req, closing)
    confirm_seq: usize,
    toast: Option<(usize, ToastMessage)>,
    toast_seq: usize,
    ram_mb: f64,
    sidebar_width: f32,
    resizing_sidebar: bool,
    _subscriptions: Vec<Subscription>,
}

impl AppShell {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let store = cx.new(|_| AppStore::new());
        let cash_open_anim = cx.new(|_| CashOpenAnimationOverlay::new());
        let open_cash_modal = cx.new(|_| OpenCashPinpadModal::new());
        let presentations_modal = cx.new(|_| PresentationsModal::new());
        let customer_modal = cx.new(|cx| CustomerModal::new(store.clone(), window, cx));
        let pos_view = cx.new(|cx| {
            PosView::new(
                store.clone(),
                open_cash_modal.clone(),
                presentations_modal.clone(),
                customer_modal.clone(),
                window,
                cx,
            )
        });
        let inventory_view = cx.new(|cx| InventoryView::new(store.clone(), window, cx));
        let cash_view = cx.new(|cx| {
            CashView::new(
                store.clone(),
                cash_open_anim.clone(),
                open_cash_modal.clone(),
                window,
                cx,
            )
        });
        let customers_view = cx.new(|cx| {
            CustomersView::new(
                store.clone(),
                customer_modal.clone(),
                open_cash_modal.clone(),
                window,
                cx,
            )
        });
        let settings_view = cx.new(|cx| SettingsView::new(store.clone(), window, cx));
        let radial_overlay = cx.new(|_| RadialRevealOverlay::new());

        let sub_cash_anim = cx.subscribe(
            &cash_open_anim,
            |_this, _, _: &CashOpenOverlayStateChanged, cx| {
                cx.notify();
            },
        );
        let sub_open_modal = cx.subscribe(
            &open_cash_modal,
            |_this, _, _: &OpenCashModalStateChanged, cx| {
                cx.notify();
            },
        );
        let sub_pres_modal = cx.subscribe(
            &presentations_modal,
            |_this, _, _: &PresentationsModalStateChanged, cx| {
                cx.notify();
            },
        );
        let sub_cust_modal = cx.subscribe(
            &customer_modal,
            |_this, _, _: &CustomerModalStateChanged, cx| {
                cx.notify();
            },
        );

        let sub_reveal = cx.subscribe(
            &radial_overlay,
            |_this, _, _: &RadialRevealFinished, cx| {
                // Desbloquea el botón de tema cuando termina el barrido
                cx.notify();
            },
        );

        let sub_store = cx.subscribe(&store, |this, _, event: &StoreEvent, cx| match event {
            StoreEvent::DataChanged => cx.notify(),
            StoreEvent::Alert(data) => {
                this.alert_seq += 1;
                this.alert = Some((this.alert_seq, data.clone(), false));
                cx.notify();
            }
            StoreEvent::Confirm(req) => {
                this.confirm_seq += 1;
                this.confirm = Some((this.confirm_seq, req.clone(), false));
                cx.notify();
            }
            StoreEvent::Toast(msg) => {
                this.toast_seq += 1;
                let seq = this.toast_seq;
                this.toast = Some((seq, msg.clone()));
                cx.notify();
                cx.spawn(async move |weak, cx| {
                    cx.background_executor()
                        .timer(Duration::from_millis(2600))
                        .await;
                    let _ = weak.update(cx, |this, cx| {
                        if this.toast.as_ref().is_some_and(|(s, _)| *s == seq) {
                            this.toast = None;
                            cx.notify();
                        }
                    });
                })
                .detach();
            }
        });

        // Actualiza el uso de RAM real del proceso (.exe) cada 2 segundos
        cx.spawn(async move |weak, cx| loop {
            cx.background_executor().timer(Duration::from_secs(2)).await;
            let mb = current_process_ram_mb();
            let alive = weak
                .update(cx, |this, cx| {
                    this.ram_mb = mb;
                    cx.notify();
                })
                .is_ok();
            if !alive {
                break;
            }
        })
        .detach();

        Self {
            store,
            pos_view,
            inventory_view,
            cash_view,
            customers_view,
            settings_view,
            prev_tab: ActiveTab::Pos,
            active_tab: ActiveTab::Pos,
            tab_seq: 1,
            radial_overlay,
            cash_open_anim,
            open_cash_modal,
            presentations_modal,
            customer_modal,
            alert: None,
            alert_seq: 0,
            confirm: None,
            confirm_seq: 0,
            toast: None,
            toast_seq: 0,
            ram_mb: current_process_ram_mb(),
            sidebar_width: UiConfig::get(cx).sidebar_width.clamp(72.0, 220.0),
            resizing_sidebar: false,
            _subscriptions: vec![
                sub_store,
                sub_reveal,
                sub_cash_anim,
                sub_open_modal,
                sub_pres_modal,
                sub_cust_modal,
            ],
        }
    }

    fn toggle_theme_with_radial_reveal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // Bloquea spam de clics mientras la animación radial está en curso
        if self.radial_overlay.read(cx).is_active() {
            return;
        }

        // 1. Solo dispara la onda radial GPU si la preferencia `anim_radial_theme` está activa
        if UiConfig::get(cx).anim_radial_theme {
            let vp = window.viewport_size();
            let origin_x = f32::from(vp.width) - 72.0;
            let origin_y = 26.0;
            self.radial_overlay.update(cx, |overlay, cx| {
                overlay.start(window, origin_x, origin_y, cx);
            });
        }

        // 2. Cambia inmediatamente al tema nuevo 100% nítido y persiste en `config.json`
        let next_dark = !cx.try_global::<ThemeMotion>().is_some_and(|m| m.is_dark);
        ThemeMotion::set_dark(cx, next_dark);
        UiConfig::update_and_save(cx, |cfg| cfg.is_dark = next_dark);
        let mode = if next_dark {
            ThemeMode::Dark
        } else {
            ThemeMode::Light
        };
        Theme::change(mode, Some(window), cx);
        apply_theme_tokens(cx, next_dark);
        cx.notify();
    }

    fn close_alert_animated(&mut self, cx: &mut Context<Self>) {
        let Some((seq, data, closing)) = self.alert.clone() else {
            return;
        };
        if closing {
            return;
        }
        self.alert = Some((seq, data, true));
        cx.notify();

        cx.spawn(async move |weak, cx| {
            cx.background_executor().timer(DURATION_FAST).await;
            let _ = weak.update(cx, |this, cx| {
                if this.alert.as_ref().is_some_and(|(s, _, _)| *s == seq) {
                    this.alert = None;
                    cx.notify();
                }
            });
        })
        .detach();
    }

    fn close_confirm_animated(&mut self, execute: bool, cx: &mut Context<Self>) {
        let Some((seq, req, closing)) = self.confirm.clone() else {
            return;
        };
        if closing {
            return;
        }
        if execute {
            (req.on_confirm)(cx);
        }
        self.confirm = Some((seq, req, true));
        cx.notify();

        cx.spawn(async move |weak, cx| {
            cx.background_executor().timer(DURATION_FAST).await;
            let _ = weak.update(cx, |this, cx| {
                if this.confirm.as_ref().is_some_and(|(s, _, _)| *s == seq) {
                    this.confirm = None;
                    cx.notify();
                }
            });
        })
        .detach();
    }

    fn render_top_header(&self, cx: &mut Context<Self>) -> impl IntoElement {
        // El header está en el origen de la onda radial (distancias 0.02..0.15)
        let p_right = Palette::at_zone(cx, 0.02);
        let p_left = Palette::at_zone(cx, 0.35);
        let is_dark = cx.try_global::<ThemeMotion>().is_some_and(|m| m.is_dark);
        let theme_busy = self.radial_overlay.read(cx).is_active();
        let ram_text = format!("{:.1} MB", self.ram_mb);

        h_flex()
            .w_full()
            .h(px(52.0))
            .px_4()
            .bg(p_right.sidebar)
            .border_b_1()
            .border_color(p_right.border)
            .items_center()
            .justify_between()
            .child(
                h_flex()
                    .items_center()
                    .gap_2p5()
                    .child(
                        div()
                            .size(px(32.0))
                            .rounded_lg()
                            .bg(p_left.primary)
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(
                                AppIcon::new(IconName::Store)
                                    .size(px(17.0))
                                    .color(rgb(0xffffff)),
                            ),
                    )
                    .child(
                        v_flex()
                            .child(
                                h_flex()
                                    .font_family(FONT_HEADING)
                                    .items_baseline()
                                    .gap_0p5()
                                    .child(
                                        div()
                                            .font_bold()
                                            .text_sm()
                                            .text_color(p_left.text)
                                            .child("RUSTSHOP"),
                                    )
                                    .child(
                                        div()
                                            .font_bold()
                                            .text_xs()
                                            .text_color(p_left.primary)
                                            .child(".POS"),
                                    ),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(p_left.text_muted)
                                    .child("Tiendita · Soles (S/)"),
                            ),
                    ),
            )
            .child(
                h_flex()
                    .items_center()
                    .gap_2()
                    // Versión actual (texto limpio sin color, fondo ni borde)
                    .child(
                        div()
                            .px_1()
                            .font_family(FONT_HEADING)
                            .text_xs()
                            .font_semibold()
                            .text_color(p_right.text_muted)
                            .child(APP_VERSION),
                    )
                    // Contador en vivo de RAM del ejecutable (.exe)
                    .child(
                        h_flex()
                            .px_2p5()
                            .py_1()
                            .rounded_lg()
                            .bg(p_right.surface_inset)
                            .border_1()
                            .border_color(p_right.border)
                            .items_center()
                            .gap_1p5()
                            .child(
                                AppIcon::new(IconName::Cpu)
                                    .size(px(13.0))
                                    .color(p_right.primary),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(p_right.text_muted)
                                    .child("RAM:"),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .font_bold()
                                    .text_color(p_right.text)
                                    .child(ram_text),
                            ),
                    )
                    // Botón de Modo Claro / Oscuro
                    .child(
                        div()
                            .id("toggle-theme-btn")
                            .cursor_pointer()
                            .size(px(32.0))
                            .rounded_lg()
                            .bg(p_right.surface_inset)
                            .border_1()
                            .border_color(p_right.border)
                            .opacity(if theme_busy { 0.45 } else { 1.0 })
                            .hover(move |s| {
                                if theme_busy {
                                    s
                                } else {
                                    s.bg(p_right.surface_hover)
                                        .border_color(p_right.border_hover)
                                }
                            })
                            .flex()
                            .items_center()
                            .justify_center()
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.toggle_theme_with_radial_reveal(window, cx);
                            }))
                            .child(
                                AppIcon::new(if is_dark {
                                    IconName::Sun
                                } else {
                                    IconName::Moon
                                })
                                .size(px(15.0))
                                .color(p_right.text_muted),
                            ),
                    )
                    // Logo / Avatar de Usuario al costado derecho del botón de tema
                    .child(
                        div()
                            .id("header-user-avatar")
                            .cursor_pointer()
                            .size(px(32.0))
                            .rounded_full()
                            .bg(p_right.primary_soft)
                            .border_1()
                            .border_color(p_right.primary_border)
                            .hover(move |s| {
                                s.bg(p_right.primary)
                                    .border_color(p_right.primary)
                            })
                            .flex()
                            .items_center()
                            .justify_center()
                            .on_click(cx.listener(|this, _, _, cx| {
                                let rules = this.store.read(cx).rules.clone();
                                let role = if rules.is_owner { "Dueño" } else { "Cajero" };
                                this.store.update(cx, |s, cx| {
                                    s.toast_ok(
                                        format!(
                                            "{} ({role}) · RustShop {APP_VERSION}",
                                            rules.active_user_name
                                        ),
                                        cx,
                                    )
                                });
                            }))
                            .child(
                                AppIcon::new(IconName::User)
                                    .size(px(15.0))
                                    .color(p_right.primary),
                            ),
                    ),
            )
    }

    fn rail_item(
        &self,
        id: &'static str,
        icon: IconName,
        label: &'static str,
        tab: ActiveTab,
        badge_count: Option<usize>,
        p: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let active = self.active_tab == tab;
        let fg: Hsla = if active {
            rgb(0xffffff).into()
        } else {
            p.text_muted
        };

        let expanded = self.sidebar_width >= 132.0;

        if expanded {
            return h_flex()
                .id(id)
                .w_full()
                .h(px(RAIL_ITEM_H))
                .px_3()
                .rounded_xl()
                .cursor_pointer()
                .items_center()
                .gap_2p5()
                .hover(move |s| if active { s } else { s.bg(p.surface_inset) })
                .on_click(cx.listener(move |this, _, _, cx| {
                    if this.active_tab != tab {
                        this.prev_tab = this.active_tab;
                        this.active_tab = tab;
                        this.tab_seq += 1;
                        cx.notify();
                    }
                }))
                .child(AppIcon::new(icon).size(px(18.0)).color(fg))
                .child(
                    div()
                        .text_sm()
                        .font_semibold()
                        .whitespace_nowrap()
                        .text_color(fg)
                        .child(label),
                )
                .into_any_element();
        }

        v_flex()
            .id(id)
            .w_full()
            .h(px(RAIL_ITEM_H))
            .px_1()
            .rounded_xl()
            .cursor_pointer()
            .items_center()
            .justify_center()
            .gap_1()
            .hover(move |s| if active { s } else { s.bg(p.surface_inset) })
            .on_click(cx.listener(move |this, _, _, cx| {
                if this.active_tab != tab {
                    this.prev_tab = this.active_tab;
                    this.active_tab = tab;
                    this.tab_seq += 1;
                    cx.notify();
                }
            }))
            .child(
                h_flex()
                    .items_center()
                    .justify_center()
                    .gap_0p5()
                    .child(AppIcon::new(icon).size(px(18.0)).color(fg))
                    .children(badge_count.filter(|&c| c > 0).map(|count| {
                        let warn = rgb(WARNING_COLOR);
                        div()
                            .px_1()
                            .rounded_full()
                            .bg(if active { rgb(0xffffff) } else { warn })
                            .text_color(if active {
                                p.primary
                            } else {
                                rgb(0xffffff).into()
                            })
                            .text_xs()
                            .font_bold()
                            .child(count.to_string())
                    })),
            )
            .child(
                div()
                    .text_xs()
                    .font_medium()
                    .text_center()
                    .whitespace_nowrap()
                    .text_color(fg)
                    .child(label),
            )
            .into_any_element()
    }

    fn render_left_rail(&self, cx: &mut Context<Self>) -> impl IntoElement {
        // El rail izquierdo es el extremo opuesto al botón de tema (distancia ~0.88)
        let p = Palette::at_zone(cx, 0.88);
        let from_y = self.prev_tab.offset_y();
        let to_y = self.active_tab.offset_y();

        let sliding_pill = div()
            .absolute()
            .left_0()
            .right_0()
            .h(px(RAIL_ITEM_H))
            .rounded_xl()
            .bg(p.primary)
            .shadow_sm()
            .with_animation(
                ("rail-slide", self.tab_seq),
                Animation::new(UiConfig::anim_dur(cx, DURATION_NORMAL))
                    .with_easing(ease_out_quint()),
                move |el, delta| el.top(px(lerp(from_y, to_y, delta))),
            );

        let show_main_pill = self.active_tab.is_main_rail();
        let settings_active = self.active_tab == ActiveTab::Settings;

        let items_stack = div()
            .relative()
            .w_full()
            .when(show_main_pill, |el| el.child(sliding_pill))
            .child(
                v_flex()
                    .w_full()
                    .gap(px(RAIL_ITEM_GAP))
                    .child(self.rail_item(
                        "rail-pos",
                        IconName::ShoppingCart,
                        "Venta",
                        ActiveTab::Pos,
                        None,
                        p,
                        cx,
                    ))
                    .child(self.rail_item(
                        "rail-inv",
                        IconName::Package,
                        "Stock",
                        ActiveTab::Inventory,
                        None,
                        p,
                        cx,
                    ))
                    .child(self.rail_item(
                        "rail-cash",
                        IconName::Wallet,
                        "Caja",
                        ActiveTab::Cash,
                        None,
                        p,
                        cx,
                    ))
                    .child(self.rail_item(
                        "rail-customers",
                        IconName::User,
                        "Clientes",
                        ActiveTab::Customers,
                        None,
                        p,
                        cx,
                    )),
            );

        let settings_item = div()
            .w_full()
            .rounded_xl()
            .when(settings_active, |el| el.bg(p.primary).shadow_sm())
            .child(self.rail_item(
                "rail-settings",
                IconName::Settings,
                "Ajustes",
                ActiveTab::Settings,
                None,
                p,
                cx,
            ));

        let resizing = self.resizing_sidebar;
        let rail_w = self.sidebar_width.clamp(72.0, 220.0);

        div()
            .relative()
            .w(px(rail_w))
            .flex_shrink_0()
            .h_full()
            .bg(p.sidebar)
            .border_r_1()
            .border_color(if resizing { p.primary } else { p.border })
            .child(
                v_flex()
                    .size_full()
                    .p_2()
                    .gap_2()
                    .items_center()
                    .child(
                        div()
                            .pt_1()
                            .pb_1()
                            .text_xs()
                            .font_bold()
                            .text_color(p.primary)
                            .child("MENÚ"),
                    )
                    .child(items_stack)
                    // Empuja el apartado de Configuración al final del sidebar
                    .child(div().flex_1())
                    .child(div().w_full().h(px(1.0)).bg(p.border).my_1())
                    .child(settings_item),
            )
            // Handle de redimensionamiento estilo VS Code en el borde derecho del sidebar
            .child(
                div()
                    .id("sidebar-resize-handle")
                    .absolute()
                    .top_0()
                    .bottom_0()
                    .right(px(-3.0))
                    .w(px(6.0))
                    .cursor_col_resize()
                    .hover(move |s| s.bg(p.primary_border))
                    .when(resizing, |el| el.bg(p.primary))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, _, cx| {
                            this.resizing_sidebar = true;
                            cx.stop_propagation();
                            cx.notify();
                        }),
                    ),
            )
    }
}

impl Render for AppShell {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = Palette::at_zone(cx, 0.50);

        let active_view = match self.active_tab {
            ActiveTab::Pos => self.pos_view.clone().into_any_element(),
            ActiveTab::Inventory => self.inventory_view.clone().into_any_element(),
            ActiveTab::Cash => self.cash_view.clone().into_any_element(),
            ActiveTab::Customers => self.customers_view.clone().into_any_element(),
            ActiveTab::Settings => self.settings_view.clone().into_any_element(),
        };

        let slide_dir: f32 = if self.active_tab.index() >= self.prev_tab.index() {
            10.0
        } else {
            -10.0
        };

        let floating_toast = self.toast.clone().map(|(seq, toast)| {
            div()
                .absolute()
                .bottom_4()
                .right_4()
                .w(px(380.0))
                .rounded_xl()
                .overflow_hidden()
                .shadow_md()
                .bg(p.surface)
                .border_1()
                .border_color(p.border)
                .child(
                    ToastBanner::new(seq, toast).action(
                        Button::new("dismiss-toast")
                            .xsmall()
                            .ghost()
                            .label("×")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.toast = None;
                                cx.notify();
                            })),
                    ),
                )
        });

        let alert_modal = self.alert.clone().map(|(seq, data, closing)| {
            AlertDialog::new(seq, data, closing).on_close(cx.listener(|this, _, _, cx| {
                this.close_alert_animated(cx);
            }))
        });

        let confirm_modal = self.confirm.clone().map(|(seq, req, closing)| {
            ConfirmDialog::new(seq, req.data, closing)
                .on_cancel(cx.listener(|this, _, _, cx| {
                    this.close_confirm_animated(false, cx);
                }))
                .on_confirm(cx.listener(|this, _, _, cx| {
                    this.close_confirm_animated(true, cx);
                }))
        });

        div()
            .relative()
            .size_full()
            .font_family(FONT_BODY)
            .bg(p.canvas)
            .text_color(p.text)
            .on_mouse_move(cx.listener(|this, ev: &MouseMoveEvent, _, cx| {
                if this.resizing_sidebar {
                    let next = f32::from(ev.position.x).clamp(72.0, 220.0);
                    if (next - this.sidebar_width).abs() >= 1.0 {
                        this.sidebar_width = next;
                        let mut cfg = UiConfig::get(cx);
                        cfg.sidebar_width = next;
                        cx.set_global(cfg);
                        cx.notify();
                    }
                }
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    if this.resizing_sidebar {
                        this.resizing_sidebar = false;
                        let w = this.sidebar_width;
                        UiConfig::update_and_save(cx, |cfg| cfg.sidebar_width = w);
                        cx.notify();
                    }
                }),
            )
            .child(
                v_flex()
                    .size_full()
                    .child(self.render_top_header(cx))
                    .child(
                        h_flex()
                            .flex_1()
                            .min_h_0()
                            .w_full()
                            .child(self.render_left_rail(cx))
                            .child(
                                v_flex()
                                    .flex_1()
                                    .min_w_0()
                                    .h_full()
                                    .overflow_hidden()
                                    .child(active_view)
                                    .with_animation(
                                        ("tab-transition", self.tab_seq),
                                        Animation::new(UiConfig::anim_dur(cx, DURATION_NORMAL))
                                            .with_easing(ease_out_quint()),
                                        move |el, delta| {
                                            el.opacity(delta)
                                                .mt(px(lerp(slide_dir, 0.0, delta)))
                                        },
                                    ),
                            ),
                    ),
            )
            .children(floating_toast)
            .children(alert_modal)
            .children(confirm_modal)
            .when(self.open_cash_modal.read(cx).is_active(), |el| {
                el.child(
                    div()
                        .absolute()
                        .inset_0()
                        .occlude()
                        .child(self.open_cash_modal.clone()),
                )
            })
            .when(self.presentations_modal.read(cx).is_active(), |el| {
                el.child(
                    div()
                        .absolute()
                        .inset_0()
                        .occlude()
                        .child(self.presentations_modal.clone()),
                )
            })
            .when(self.customer_modal.read(cx).is_active(), |el| {
                el.child(
                    div()
                        .absolute()
                        .inset_0()
                        .occlude()
                        .child(self.customer_modal.clone()),
                )
            })
            .when(self.cash_open_anim.read(cx).is_active(), |el| {
                el.child(
                    div()
                        .absolute()
                        .inset_0()
                        .occlude()
                        .child(self.cash_open_anim.clone()),
                )
            })
            .when(self.radial_overlay.read(cx).is_active(), |el| {
                el.child(
                    div()
                        .absolute()
                        .inset_0()
                        .occlude()
                        .child(self.radial_overlay.clone()),
                )
            })
    }
}
