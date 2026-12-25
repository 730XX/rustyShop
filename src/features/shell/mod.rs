use crate::domain::money::format_soles;
use crate::features::cash::CashView;
use crate::features::inventory::InventoryView;
use crate::features::pos::PosView;
use crate::state::store::{AppStore, StoreEvent, ToastMessage};
use crate::ui::motion::{DURATION_FAST, DURATION_NORMAL, lerp};
use crate::ui::tokens::{Palette, SUCCESS_COLOR, ThemeMotion, WARNING_COLOR};
use crate::ui::{
    AlertData, AlertDialog, AppIcon, RadialRevealFinished, RadialRevealOverlay, ToastBanner,
};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{Sizable as _, StyledExt as _, Theme, ThemeMode, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use std::time::Duration;

const RAIL_ITEM_H: f32 = 58.0;
const RAIL_ITEM_GAP: f32 = 8.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActiveTab {
    Pos,
    Inventory,
    Cash,
}

impl ActiveTab {
    fn index(self) -> usize {
        match self {
            ActiveTab::Pos => 0,
            ActiveTab::Inventory => 1,
            ActiveTab::Cash => 2,
        }
    }

    fn offset_y(self) -> f32 {
        self.index() as f32 * (RAIL_ITEM_H + RAIL_ITEM_GAP)
    }
}

/// Shell principal: Top Header + Slim Left Icon Rail + Modal `AlertDialog`
/// + transición de tema por onda radial real por componente (`ThemeMotion`).
pub struct AppShell {
    store: Entity<AppStore>,
    pos_view: Entity<PosView>,
    inventory_view: Entity<InventoryView>,
    cash_view: Entity<CashView>,
    prev_tab: ActiveTab,
    active_tab: ActiveTab,
    tab_seq: usize,
    radial_overlay: Entity<RadialRevealOverlay>,
    alert: Option<(usize, AlertData, bool)>, // (seq, data, closing)
    alert_seq: usize,
    toast: Option<(usize, ToastMessage)>,
    toast_seq: usize,
    _subscriptions: Vec<Subscription>,
}

impl AppShell {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let store = cx.new(|_| AppStore::new());
        let pos_view = cx.new(|cx| PosView::new(store.clone(), window, cx));
        let inventory_view = cx.new(|cx| InventoryView::new(store.clone(), window, cx));
        let cash_view = cx.new(|cx| CashView::new(store.clone(), window, cx));
        let radial_overlay = cx.new(|_| RadialRevealOverlay::new());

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

        Self {
            store,
            pos_view,
            inventory_view,
            cash_view,
            prev_tab: ActiveTab::Pos,
            active_tab: ActiveTab::Pos,
            tab_seq: 1,
            radial_overlay,
            alert: None,
            alert_seq: 0,
            toast: None,
            toast_seq: 0,
            _subscriptions: vec![sub_store, sub_reveal],
        }
    }

    fn toggle_theme_with_radial_reveal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // Bloquea spam de clics mientras la animación radial está en curso
        if self.radial_overlay.read(cx).is_active() {
            return;
        }

        // 1. Captura el frame actual (tema viejo) en la Entity aislada (0 re-render de UI durante la onda)
        let vp = window.viewport_size();
        let origin_x = f32::from(vp.width) - 32.0;
        let origin_y = 26.0;
        self.radial_overlay.update(cx, |overlay, cx| {
            overlay.start(window, origin_x, origin_y, cx);
        });

        // 2. Cambia inmediatamente al tema nuevo 100% nítido por debajo (solo 1 render!)
        let next_dark = !cx.try_global::<ThemeMotion>().is_some_and(|m| m.is_dark);
        ThemeMotion::set_dark(cx, next_dark);
        let mode = if next_dark {
            ThemeMode::Dark
        } else {
            ThemeMode::Light
        };
        Theme::change(mode, Some(window), cx);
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

    fn render_top_header(&self, cx: &mut Context<Self>) -> impl IntoElement {
        // El header está en el origen de la onda radial (distancias 0.02..0.15)
        let p_right = Palette::at_zone(cx, 0.02);
        let p_left = Palette::at_zone(cx, 0.35);
        let is_dark = cx.try_global::<ThemeMotion>().is_some_and(|m| m.is_dark);

        let store = self.store.read(cx);
        let today_sales = store.daily_summary.total_sales;
        let today_profit = store.daily_summary.net_profit;
        let ok_green = rgb(SUCCESS_COLOR);
        let theme_busy = self.radial_overlay.read(cx).is_active();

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
                    .gap_2p5()
                    .child(
                        h_flex()
                            .px_3()
                            .py_1()
                            .rounded_lg()
                            .bg(p_right.surface_inset)
                            .border_1()
                            .border_color(p_right.border)
                            .items_center()
                            .gap_2()
                            .child(div().text_xs().text_color(p_right.text_muted).child("Hoy:"))
                            .child(
                                div()
                                    .text_xs()
                                    .font_bold()
                                    .text_color(p_right.text)
                                    .child(format_soles(today_sales)),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .font_semibold()
                                    .text_color(ok_green)
                                    .child(format!("(+{})", format_soles(today_profit))),
                            ),
                    )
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
                    .text_color(fg)
                    .child(label),
            )
    }

    fn render_left_rail(&self, cx: &mut Context<Self>) -> impl IntoElement {
        // El rail izquierdo es el extremo opuesto al botón de tema (distancia ~0.88)
        let p = Palette::at_zone(cx, 0.88);
        let low_count = self.store.read(cx).low_stock_count;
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
                Animation::new(DURATION_NORMAL).with_easing(ease_out_quint()),
                move |el, delta| el.top(px(lerp(from_y, to_y, delta))),
            );

        let items_stack = div()
            .relative()
            .w_full()
            .child(sliding_pill)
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
                        Some(low_count),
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
                    )),
            );

        v_flex()
            .w(px(80.0))
            .h_full()
            .bg(p.sidebar)
            .border_r_1()
            .border_color(p.border)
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
    }
}

impl Render for AppShell {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = Palette::at_zone(cx, 0.50);

        let active_view = match self.active_tab {
            ActiveTab::Pos => self.pos_view.clone().into_any_element(),
            ActiveTab::Inventory => self.inventory_view.clone().into_any_element(),
            ActiveTab::Cash => self.cash_view.clone().into_any_element(),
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

        div()
            .relative()
            .size_full()
            .bg(p.canvas)
            .text_color(p.text)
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
                                        Animation::new(DURATION_NORMAL)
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
            .when(self.radial_overlay.read(cx).is_active(), |el| {
                el.child(
                    div()
                        .absolute()
                        .inset_0()
                        .child(self.radial_overlay.clone()),
                )
            })
    }
}
