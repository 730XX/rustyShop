use crate::domain::money::format_soles;
use crate::features::cash::CashView;
use crate::features::inventory::InventoryView;
use crate::features::pos::PosView;
use crate::state::store::{AppStore, StoreEvent, ToastMessage};
use crate::ui::tokens::{Palette, SUCCESS_COLOR, WARNING_COLOR, tint_bg};
use crate::ui::{AppIcon, ToastBanner};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{
    ActiveTheme as _, Sizable as _, StyledExt as _, Theme, ThemeMode, h_flex, v_flex,
};
use gpui_kit::*;
use std::time::Duration;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActiveTab {
    Pos,
    Inventory,
    Cash,
}

/// Shell principal estilo POS comercial limpio: Top Header + Slim Left Icon Rail.
pub struct AppShell {
    store: Entity<AppStore>,
    pos_view: Entity<PosView>,
    inventory_view: Entity<InventoryView>,
    cash_view: Entity<CashView>,
    active_tab: ActiveTab,
    tab_seq: usize,
    is_dark: bool,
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

        let sub_store = cx.subscribe(&store, |this, _, event: &StoreEvent, cx| match event {
            StoreEvent::DataChanged => cx.notify(),
            StoreEvent::Toast(msg) => {
                this.toast_seq += 1;
                this.toast = Some((this.toast_seq, msg.clone()));
                cx.notify();
            }
        });

        Self {
            store,
            pos_view,
            inventory_view,
            cash_view,
            active_tab: ActiveTab::Pos,
            tab_seq: 1,
            is_dark: false,
            toast: None,
            toast_seq: 0,
            _subscriptions: vec![sub_store],
        }
    }

    fn render_top_header(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let p = Palette::from_theme(cx.theme());
        let store = self.store.read(cx);
        let today_sales = store.daily_summary.total_sales;
        let today_profit = store.daily_summary.net_profit;
        let is_dark = self.is_dark;
        let ok_green = rgb(SUCCESS_COLOR);

        h_flex()
            .w_full()
            .h(px(52.0))
            .px_4()
            .bg(p.sidebar)
            .border_b_1()
            .border_color(p.border)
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
                            .bg(p.primary)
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
                                            .text_color(p.text)
                                            .child("RUSTSHOP"),
                                    )
                                    .child(
                                        div()
                                            .font_bold()
                                            .text_xs()
                                            .text_color(p.primary)
                                            .child(".POS"),
                                    ),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(p.text_muted)
                                    .child("Tiendita · Soles (S/)"),
                            ),
                    ),
            )
            .child(
                h_flex()
                    .items_center()
                    .gap_2()
                    .child(
                        h_flex()
                            .px_2p5()
                            .py_1()
                            .rounded_full()
                            .bg(tint_bg(ok_green, 0.10))
                            .border_1()
                            .border_color(tint_bg(ok_green, 0.28))
                            .items_center()
                            .gap_1p5()
                            .child(
                                AppIcon::new(IconName::CircleCheck)
                                    .size(px(13.0))
                                    .color(ok_green),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .font_medium()
                                    .text_color(ok_green)
                                    .child("Local · Sin internet"),
                            ),
                    )
                    .child(
                        h_flex()
                            .px_3()
                            .py_1()
                            .rounded_lg()
                            .bg(p.surface_inset)
                            .border_1()
                            .border_color(p.border)
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(p.text_muted)
                                    .child("Hoy:"),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .font_bold()
                                    .text_color(p.text)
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
                            .bg(p.surface_inset)
                            .border_1()
                            .border_color(p.border)
                            .hover(move |s| s.bg(p.surface_hover).border_color(p.border_hover))
                            .flex()
                            .items_center()
                            .justify_center()
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.is_dark = !this.is_dark;
                                let mode = if this.is_dark {
                                    ThemeMode::Dark
                                } else {
                                    ThemeMode::Light
                                };
                                Theme::change(mode, Some(window), cx);
                                cx.notify();
                            }))
                            .child(
                                AppIcon::new(if is_dark {
                                    IconName::Sun
                                } else {
                                    IconName::Moon
                                })
                                .size(px(15.0))
                                .color(p.text_muted),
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
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let p = Palette::from_theme(cx.theme());
        let active = self.active_tab == tab;

        let bg = if active {
            p.primary
        } else {
            gpui_kit::transparent_black()
        };
        let fg: Hsla = if active {
            rgb(0xffffff).into()
        } else {
            p.text_muted
        };

        v_flex()
            .id(id)
            .w_full()
            .py_2p5()
            .px_1()
            .rounded_xl()
            .cursor_pointer()
            .items_center()
            .justify_center()
            .gap_1()
            .bg(bg)
            .hover(move |s| {
                if active {
                    s.bg(p.primary_hover)
                } else {
                    s.bg(p.surface_inset)
                }
            })
            .on_click(cx.listener(move |this, _, _, cx| {
                if this.active_tab != tab {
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
                            .text_color(if active { p.primary } else { rgb(0xffffff).into() })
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
        let p = Palette::from_theme(cx.theme());
        let low_count = self.store.read(cx).low_stock_count;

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
            .child(self.rail_item(
                "rail-pos",
                IconName::ShoppingCart,
                "Venta",
                ActiveTab::Pos,
                None,
                cx,
            ))
            .child(self.rail_item(
                "rail-inv",
                IconName::Package,
                "Stock",
                ActiveTab::Inventory,
                Some(low_count),
                cx,
            ))
            .child(self.rail_item(
                "rail-cash",
                IconName::Wallet,
                "Caja",
                ActiveTab::Cash,
                None,
                cx,
            ))
    }
}

impl Render for AppShell {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = Palette::from_theme(cx.theme());

        let active_view = match self.active_tab {
            ActiveTab::Pos => self.pos_view.clone().into_any_element(),
            ActiveTab::Inventory => self.inventory_view.clone().into_any_element(),
            ActiveTab::Cash => self.cash_view.clone().into_any_element(),
        };

        let toast_el = self.toast.clone().map(|(seq, toast)| {
            ToastBanner::new(seq, toast).action(
                Button::new("dismiss-toast")
                    .xsmall()
                    .ghost()
                    .label("Cerrar")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.toast = None;
                        cx.notify();
                    })),
            )
        });

        v_flex()
            .size_full()
            .bg(p.canvas)
            .text_color(p.text)
            .child(self.render_top_header(cx))
            .children(toast_el)
            .child(
                h_flex()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .child(self.render_left_rail(cx))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .h_full()
                            .child(active_view)
                            .with_animation(
                                ("tab-transition", self.tab_seq),
                                Animation::new(Duration::from_millis(180))
                                    .with_easing(ease_out_quint()),
                                |el, delta| el.opacity(delta).mt(px((1.0 - delta) * 4.0)),
                            ),
                    ),
            )
    }
}
