mod security_section;

use crate::infra::config::UiConfig;
use crate::state::store::AppStore;
use crate::ui::motion::{DURATION_NORMAL, lerp};
use crate::ui::tokens::{
    DEFAULT_ACCENT_HEX, FONT_HEADING, Palette, ThemeMotion, UI_SCALE_PRESETS,
    format_hex_color, parse_hex_color,
};
use crate::ui::{AppIcon, Badge, SectionHeader};
use gpui_kit::assets::IconName;
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::{StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

const NAV_ITEM_H: f32 = 46.0;
const NAV_ITEM_GAP: f32 = 6.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SettingsSection {
    Theme,
    Scale,
    Animations,
    Display,
    Products,
    Security,
}

impl SettingsSection {
    const ALL: &'static [Self] = &[
        Self::Theme,
        Self::Scale,
        Self::Animations,
        Self::Display,
        Self::Products,
        Self::Security,
    ];

    fn index(self) -> usize {
        match self {
            Self::Theme => 0,
            Self::Scale => 1,
            Self::Animations => 2,
            Self::Display => 3,
            Self::Products => 4,
            Self::Security => 5,
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::Theme => "Tema y Colores",
            Self::Scale => "Escala de Interfaz",
            Self::Animations => "Animaciones",
            Self::Display => "Visualización",
            Self::Products => "Ajustes de Productos",
            Self::Security => "Seguridad y Respaldos",
        }
    }

    fn subtitle(self) -> &'static str {
        match self {
            Self::Theme => "Color principal y acentos",
            Self::Scale => "Zoom de texto y tarjetas",
            Self::Animations => "Lottie y transiciones GPU",
            Self::Display => "Tablas, fotos y moneda",
            Self::Products => "Stock mínimo y paquetes",
            Self::Security => "Perfiles, PIN, backup y CSV",
        }
    }

    fn icon(self) -> IconName {
        match self {
            Self::Theme => IconName::Palette,
            Self::Scale => IconName::Maximize2,
            Self::Animations => IconName::Sparkles,
            Self::Display => IconName::Eye,
            Self::Products => IconName::Package,
            Self::Security => IconName::Shield,
        }
    }

    fn offset_y(self, sc: f32) -> f32 {
        self.index() as f32 * (NAV_ITEM_H * sc + NAV_ITEM_GAP * sc)
    }
}

struct AccentPreset {
    name: &'static str,
    hex: u32,
}

const ACCENT_PRESETS: &[AccentPreset] = &[
    AccentPreset { name: "Azul Real", hex: 0x2B7FFF },
    AccentPreset { name: "Índigo", hex: 0x6366F1 },
    AccentPreset { name: "Violeta", hex: 0x8B5CF6 },
    AccentPreset { name: "Esmeralda", hex: 0x10B981 },
    AccentPreset { name: "Turquesa", hex: 0x06B6D4 },
    AccentPreset { name: "Rosa", hex: 0xEC4899 },
    AccentPreset { name: "Rojo Coral", hex: 0xEF4444 },
    AccentPreset { name: "Naranja", hex: 0xF97316 },
    AccentPreset { name: "Ámbar", hex: 0xF59E0B },
    AccentPreset { name: "Grafito", hex: 0x475569 },
];

pub struct SettingsView {
    pub(super) store: Entity<AppStore>,
    hex_input: Entity<InputState>,
    pub(super) user_name_input: Entity<InputState>,
    pub(super) pin_input: Entity<InputState>,
    prev_section: SettingsSection,
    active_section: SettingsSection,
    section_seq: usize,
    _subscriptions: Vec<Subscription>,
}

impl SettingsView {
    pub fn new(store: Entity<AppStore>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let initial_hex = format_hex_color(ThemeMotion::current_accent(cx));
        let initial_user = store.read(cx).rules.active_user_name.clone();
        let hex_input = cx.new(|cx| {
            let mut st = InputState::new(window, cx).placeholder("#2B7FFF");
            st.set_value(initial_hex, window, cx);
            st
        });
        let user_name_input = cx.new(|cx| {
            let mut st = InputState::new(window, cx).placeholder("Nombre del cajero o dueño");
            st.set_value(initial_user, window, cx);
            st
        });
        let pin_input = cx.new(|cx| InputState::new(window, cx).placeholder("PIN de 4 dígitos"));

        let sub_hex = cx.subscribe_in(
            &hex_input,
            window,
            |this, _state, event: &InputEvent, window, cx| match event {
                InputEvent::Change => cx.notify(),
                InputEvent::PressEnter { .. } => {
                    this.apply_typed_hex(window, cx);
                }
                _ => {}
            },
        );

        Self {
            store,
            hex_input,
            user_name_input,
            pin_input,
            prev_section: SettingsSection::Theme,
            active_section: SettingsSection::Theme,
            section_seq: 1,
            _subscriptions: vec![sub_hex],
        }
    }

    pub(super) fn switch_to_owner(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let rules = self.store.read(cx).rules.clone();
        if rules.is_owner {
            return;
        }
        if !rules.owner_pin.is_empty() {
            let typed = self.pin_input.read(cx).value().trim().to_string();
            if typed != rules.owner_pin {
                self.store.update(cx, |s, cx| {
                    s.toast_err(
                        "Ingresa el PIN de Dueño en el campo PIN antes de cambiar a Modo Dueño.",
                        cx,
                    );
                });
                return;
            }
            self.pin_input.update(cx, |s, cx| s.set_value("", window, cx));
        }
        let name = self.user_name_input.read(cx).value().trim().to_string();
        let eff = if name.is_empty() { "Dueño".to_string() } else { name };
        self.store.update(cx, |s, cx| {
            s.set_active_profile(&eff, true, cx);
            s.toast_ok("Cambiado a Modo Dueño.", cx);
        });
        cx.notify();
    }

    pub(super) fn save_owner_pin(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let rules = self.store.read(cx).rules.clone();
        if !rules.is_owner && !rules.owner_pin.is_empty() {
            self.store.update(cx, |s, cx| {
                s.toast_err("Solo en Modo Dueño puedes cambiar el PIN.", cx);
            });
            return;
        }
        let pin = self.pin_input.read(cx).value().trim().to_string();
        if !pin.is_empty() && (pin.len() < 4 || !pin.chars().all(|c| c.is_ascii_digit())) {
            self.store.update(cx, |s, cx| {
                s.toast_err("El PIN debe tener al menos 4 dígitos numéricos.", cx);
            });
            return;
        }
        let msg = if pin.is_empty() {
            "PIN desactivado.".to_string()
        } else {
            "PIN de Dueño actualizado.".to_string()
        };
        self.store.update(cx, |s, cx| {
            s.set_owner_pin(&pin, cx);
            s.toast_ok(msg, cx);
        });
        self.pin_input.update(cx, |s, cx| s.set_value("", window, cx));
        cx.notify();
    }

    fn switch_section(&mut self, section: SettingsSection, cx: &mut Context<Self>) {
        if self.active_section != section {
            self.prev_section = self.active_section;
            self.active_section = section;
            self.section_seq += 1;
            cx.notify();
        }
    }

    fn select_accent(&mut self, hex: u32, window: &mut Window, cx: &mut Context<Self>) {
        let formatted = format_hex_color(hex);
        ThemeMotion::set_accent(cx, hex);
        UiConfig::update_and_save(cx, |cfg| cfg.accent_hex = formatted.clone());
        self.hex_input
            .update(cx, |s, cx| s.set_value(formatted.clone(), window, cx));
        self.store.update(cx, |s, cx| {
            s.notify_data_changed(cx);
            s.toast_ok(format!("Color principal actualizado a {formatted}"), cx);
        });
        cx.notify();
    }

    fn select_scale(&mut self, scale: f32, window: &mut Window, cx: &mut Context<Self>) {
        ThemeMotion::set_scale(window, cx, scale);
        UiConfig::update_and_save(cx, |cfg| cfg.ui_scale = scale);
        let pct = (scale * 100.0).round() as i32;
        self.store.update(cx, |s, cx| {
            s.notify_data_changed(cx);
            s.toast_ok(format!("Escala de interfaz ajustada al {pct}%"), cx);
        });
        cx.notify();
    }

    fn apply_typed_hex(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let raw = self.hex_input.read(cx).value().to_string();
        if let Some(hex) = parse_hex_color(&raw) {
            self.select_accent(hex, window, cx);
        } else {
            self.store.update(cx, |s, cx| {
                s.toast_err(
                    "Ingresa un código hexadecimal válido de 6 dígitos (ejemplo: #2B7FFF o #10B981).",
                    cx,
                );
            });
        }
    }

    /// Menú lateral segmentado con indicador vertical deslizante.
    fn render_settings_nav(&self, p: Palette, sc: f32, cx: &mut Context<Self>) -> impl IntoElement {
        let from_y = self.prev_section.offset_y(sc);
        let to_y = self.active_section.offset_y(sc);

        let sliding_bg = div()
            .absolute()
            .left_0()
            .right_0()
            .h(px(NAV_ITEM_H * sc))
            .rounded_xl()
            .bg(p.primary_soft)
            .border_1()
            .border_color(p.primary_border)
            .with_animation(
                ("settings-nav-pill", self.section_seq),
                Animation::new(UiConfig::anim_dur(cx, DURATION_NORMAL))
                    .with_easing(ease_out_quint()),
                move |el, delta| el.top(px(lerp(from_y, to_y, delta))),
            );

        let mut list = v_flex().w_full().gap(px(NAV_ITEM_GAP * sc));
        for &sec in SettingsSection::ALL {
            let active = self.active_section == sec;
            list = list.child(
                h_flex()
                    .id(("settings-nav", sec.index()))
                    .w_full()
                    .h(px(NAV_ITEM_H * sc))
                    .px_3()
                    .rounded_xl()
                    .cursor_pointer()
                    .items_center()
                    .gap_2p5()
                    .hover(move |s| if active { s } else { s.bg(p.surface_hover) })
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.switch_section(sec, cx);
                    }))
                    .child(
                        AppIcon::new(sec.icon())
                            .size(px(16.0 * sc))
                            .color(if active { p.primary } else { p.text_muted }),
                    )
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w_0()
                            .child(
                                div()
                                    .text_xs()
                                    .font_bold()
                                    .whitespace_nowrap()
                                    .text_color(if active { p.primary } else { p.text })
                                    .child(sec.label()),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .whitespace_nowrap()
                                    .overflow_hidden()
                                    .text_color(p.text_muted)
                                    .child(sec.subtitle()),
                            ),
                    ),
            );
        }

        v_flex()
            .w(px((248.0 * sc).min(310.0)))
            .flex_shrink_0()
            .h_full()
            .p_4()
            .rounded_2xl()
            .bg(p.surface)
            .border_1()
            .border_color(p.border)
            .shadow_sm()
            .gap_4()
            .child(
                v_flex()
                    .px_1()
                    .gap_0p5()
                    .child(
                        div()
                            .font_family(FONT_HEADING)
                            .text_lg()
                            .font_bold()
                            .text_color(p.text)
                            .child("Configuración"),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(p.text_muted)
                            .child("Ajustes de RustShop POS"),
                    ),
            )
            .child(div().relative().w_full().child(sliding_bg).child(list))
    }

    fn render_theme_section(&self, p: Palette, sc: f32, cx: &mut Context<Self>) -> AnyElement {
        let active_hex = ThemeMotion::current_accent(cx);
        let typed_raw = self.hex_input.read(cx).value().to_string();
        let preview_hex = parse_hex_color(&typed_raw).unwrap_or(active_hex);

        // CSS Grid de 5 columnas uniformes: nunca parte el texto ni desiguala el alto
        let mut droplets = div().grid().grid_cols(5).w_full().gap_2p5();
        for (idx, preset) in ACCENT_PRESETS.iter().enumerate() {
            let selected = active_hex == preset.hex;
            let swatch_color = rgb(preset.hex);
            let hex = preset.hex;

            droplets = droplets.child(
                v_flex()
                    .id(("accent-droplet", idx))
                    .w_full()
                    .h(px(86.0 * sc))
                    .px_2()
                    .rounded_xl()
                    .cursor_pointer()
                    .bg(if selected {
                        p.primary_soft
                    } else {
                        p.surface_inset
                    })
                    .border_1()
                    .border_color(if selected { p.primary } else { p.border })
                    .hover(move |s| s.border_color(p.primary).bg(p.surface_hover))
                    .items_center()
                    .justify_center()
                    .gap_2()
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.select_accent(hex, window, cx);
                    }))
                    .child(
                        div()
                            .size(px(34.0 * sc))
                            .flex_shrink_0()
                            .rounded_full()
                            .bg(swatch_color)
                            .border_2()
                            .border_color(if selected {
                                rgb(0xffffff).into()
                            } else {
                                hsla(0.0, 0.0, 1.0, 0.25)
                            })
                            .shadow_sm()
                            .flex()
                            .items_center()
                            .justify_center()
                            .when(selected, |el| {
                                el.child(
                                    AppIcon::new(IconName::Check)
                                        .size(px(15.0 * sc))
                                        .color(rgb(0xffffff)),
                                )
                            }),
                    )
                    .child(
                        div()
                            .text_xs()
                            .font_medium()
                            .whitespace_nowrap()
                            .text_center()
                            .text_color(if selected { p.text } else { p.text_muted })
                            .child(preset.name),
                    ),
            );
        }

        let live_preview = v_flex()
            .w_full()
            .p_4()
            .rounded_xl()
            .bg(p.surface_inset)
            .border_1()
            .border_color(p.border)
            .gap_3()
            .child(
                div()
                    .text_xs()
                    .font_semibold()
                    .text_color(p.text_muted)
                    .child("VISTA PREVIA EN VIVO"),
            )
            .child(
                h_flex()
                    .w_full()
                    .items_center()
                    .gap_3()
                    .flex_wrap()
                    .child(
                        h_flex()
                            .px_4()
                            .py_2()
                            .rounded_xl()
                            .bg(p.primary)
                            .text_xs()
                            .font_bold()
                            .text_color(rgb(0xffffff))
                            .gap_1p5()
                            .items_center()
                            .child(
                                AppIcon::new(IconName::ShoppingCart)
                                    .size(px(14.0))
                                    .color(rgb(0xffffff)),
                            )
                            .child("Botón principal"),
                    )
                    .child(
                        h_flex()
                            .px_4()
                            .py_2()
                            .rounded_xl()
                            .bg(p.surface)
                            .border_1()
                            .border_color(p.primary)
                            .text_xs()
                            .font_semibold()
                            .text_color(p.primary)
                            .child("Botón secundario"),
                    )
                    .child(Badge::new("Categoría activa").info())
                    .child(
                        h_flex()
                            .px_3()
                            .py_1p5()
                            .rounded_full()
                            .bg(p.primary)
                            .font_family(FONT_HEADING)
                            .text_xs()
                            .font_bold()
                            .text_color(rgb(0xffffff))
                            .gap_2()
                            .child("TOTAL")
                            .child("S/ 45.00"),
                    ),
            );

        v_flex()
            .w_full()
            .gap_5()
            .child(
                h_flex()
                    .w_full()
                    .items_center()
                    .justify_between()
                    .child(
                        SectionHeader::new("Tema y Color Principal")
                            .icon(IconName::Palette)
                            .badge(Badge::new(format_hex_color(active_hex)).info()),
                    )
                    .when(active_hex != DEFAULT_ACCENT_HEX, |el| {
                        el.child(
                            h_flex()
                                .id("reset-accent-btn")
                                .cursor_pointer()
                                .px_3()
                                .py_1p5()
                                .rounded_lg()
                                .bg(p.surface_inset)
                                .border_1()
                                .border_color(p.border)
                                .hover(move |s| s.bg(p.surface_hover).border_color(p.primary))
                                .text_xs()
                                .font_semibold()
                                .text_color(p.text)
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.select_accent(DEFAULT_ACCENT_HEX, window, cx);
                                }))
                                .child("Restaurar Azul Original"),
                        )
                    }),
            )
            .child(
                v_flex()
                    .w_full()
                    .gap_2p5()
                    .child(
                        div()
                            .text_xs()
                            .font_semibold()
                            .text_color(p.text_muted)
                            .child("Elige un color preestablecido"),
                    )
                    .child(droplets),
            )
            .child(
                v_flex()
                    .w_full()
                    .pt_4()
                    .border_t_1()
                    .border_color(p.border)
                    .gap_2()
                    .child(
                        div()
                            .text_xs()
                            .font_semibold()
                            .text_color(p.text_muted)
                            .child("O ingresa un código hexadecimal exacto (#RRGGBB)"),
                    )
                    .child(
                        h_flex()
                            .w_full()
                            .items_center()
                            .gap_2p5()
                            .child(
                                div()
                                    .size(px(38.0))
                                    .flex_shrink_0()
                                    .rounded_xl()
                                    .bg(rgb(preview_hex))
                                    .border_2()
                                    .border_color(p.border)
                                    .shadow_sm(),
                            )
                            .child(div().w(px(200.0)).child(Input::new(&self.hex_input)))
                            .child(
                                h_flex()
                                    .id("apply-hex-btn")
                                    .cursor_pointer()
                                    .h(px(36.0))
                                    .px_4()
                                    .rounded_xl()
                                    .bg(p.primary)
                                    .hover(move |s| s.bg(p.primary_hover))
                                    .active(move |s| s.bg(p.primary_active))
                                    .items_center()
                                    .justify_center()
                                    .gap_1p5()
                                    .text_xs()
                                    .font_bold()
                                    .text_color(rgb(0xffffff))
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.apply_typed_hex(window, cx);
                                    }))
                                    .child(
                                        AppIcon::new(IconName::Check)
                                            .size(px(14.0))
                                            .color(rgb(0xffffff)),
                                    )
                                    .child("Aplicar color"),
                            ),
                    ),
            )
            .child(live_preview)
            .into_any_element()
    }

    fn render_scale_section(&self, p: Palette, cx: &mut Context<Self>) -> AnyElement {
        let active_scale = ThemeMotion::current_scale(cx);
        let active_pct = (active_scale * 100.0).round() as i32;

        let mut grid = div().grid().grid_cols(5).w_full().gap_2p5();
        for (idx, &sc_opt) in UI_SCALE_PRESETS.iter().enumerate() {
            let pct = (sc_opt * 100.0).round() as i32;
            let selected = (active_scale - sc_opt).abs() < 0.02;
            let hint = match pct {
                80 => "Compacto",
                100 => "Estándar",
                115 => "Cómodo",
                125 => "Grande",
                _ => "Máximo",
            };
            grid = grid.child(
                v_flex()
                    .id(("ui-scale-opt", idx))
                    .w_full()
                    .py_3p5()
                    .px_2()
                    .rounded_xl()
                    .cursor_pointer()
                    .bg(if selected { p.primary } else { p.surface_inset })
                    .border_1()
                    .border_color(if selected { p.primary } else { p.border })
                    .hover(move |s| {
                        if selected {
                            s.bg(p.primary_hover)
                        } else {
                            s.bg(p.surface_hover).border_color(p.primary)
                        }
                    })
                    .items_center()
                    .gap_1()
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.select_scale(sc_opt, window, cx);
                    }))
                    .child(
                        div()
                            .font_family(FONT_HEADING)
                            .text_lg()
                            .font_bold()
                            .text_color(if selected { rgb(0xffffff).into() } else { p.text })
                            .child(format!("{pct}%")),
                    )
                    .child(
                        div()
                            .text_xs()
                            .whitespace_nowrap()
                            .text_color(if selected {
                                hsla(0.0, 0.0, 1.0, 0.85)
                            } else {
                                p.text_muted
                            })
                            .child(hint),
                    ),
            );
        }

        v_flex()
            .w_full()
            .gap_5()
            .child(
                SectionHeader::new("Escala de Interfaz y Accesibilidad")
                    .icon(IconName::Maximize2)
                    .badge(Badge::new(format!("{active_pct}%")).info()),
            )
            .child(
                div()
                    .text_sm()
                    .text_color(p.text_muted)
                    .child("Aumenta o reduce de forma proporcional todas las tarjetas, botones, tablas y fuentes de la aplicación (hasta 150%). Ideal para lectura cómoda en mostrador."),
            )
            .child(grid)
            .child(
                v_flex()
                    .w_full()
                    .p_4()
                    .rounded_xl()
                    .bg(p.surface_inset)
                    .border_1()
                    .border_color(p.border)
                    .gap_1p5()
                    .child(
                        div()
                            .text_xs()
                            .font_semibold()
                            .text_color(p.text_muted)
                            .child("EJEMPLO DE LECTURA ACTUAL"),
                    )
                    .child(
                        div()
                            .font_family(FONT_HEADING)
                            .text_xl()
                            .font_bold()
                            .text_color(p.text)
                            .child("Total a pagar: S/ 125.50"),
                    )
                    .child(
                        div()
                            .text_sm()
                            .text_color(p.text_muted)
                            .child("Inca Kola 500ml · Paquete x12 · Stock disponible: 24 und."),
                    ),
            )
            .into_any_element()
    }

    fn toggle_row(
        id: &'static str,
        title: &'static str,
        desc: &'static str,
        enabled: bool,
        p: Palette,
        on_toggle: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> impl IntoElement {
        h_flex()
            .id(id)
            .w_full()
            .p_4()
            .rounded_xl()
            .bg(p.surface_inset)
            .border_1()
            .border_color(p.border)
            .hover(move |s| s.bg(p.surface_hover))
            .cursor_pointer()
            .items_center()
            .justify_between()
            .gap_4()
            .on_click(on_toggle)
            .child(
                v_flex()
                    .flex_1()
                    .gap_0p5()
                    .child(
                        div()
                            .text_sm()
                            .font_semibold()
                            .text_color(p.text)
                            .child(title),
                    )
                    .child(div().text_xs().text_color(p.text_muted).child(desc)),
            )
            .child(
                // Switch pill limpio
                h_flex()
                    .w(px(44.0))
                    .h(px(24.0))
                    .p_0p5()
                    .rounded_full()
                    .bg(if enabled { p.primary } else { p.border })
                    .items_center()
                    .justify_end()
                    .when(!enabled, |el| el.justify_start())
                    .child(
                        div()
                            .size(px(18.0))
                            .rounded_full()
                            .bg(rgb(0xffffff))
                            .shadow_sm(),
                    ),
            )
    }

    fn render_animations_section(&self, p: Palette, cx: &mut Context<Self>) -> AnyElement {
        let cfg = UiConfig::get(cx);
        v_flex()
            .w_full()
            .gap_4()
            .child(
                SectionHeader::new("Animaciones y Efectos GPU")
                    .icon(IconName::Sparkles)
                    .badge(Badge::new("config.json").info()),
            )
            .child(
                div()
                    .text_sm()
                    .text_color(p.text_muted)
                    .child("Controla las transiciones aceleradas por GPU (>120 FPS) y animaciones Lottie vectoriales."),
            )
            .child(
                v_flex()
                    .w_full()
                    .gap_2p5()
                    .child(Self::toggle_row(
                        "tog-radial",
                        "Transición radial al cambiar tema Claro / Oscuro",
                        "Efecto de barrido circular GPU al cambiar de modo.",
                        cfg.anim_radial_theme,
                        p,
                        cx.listener(|this, _, _, cx| {
                            UiConfig::update_and_save(cx, |c| {
                                c.anim_radial_theme = !c.anim_radial_theme;
                            });
                            this.store.update(cx, |s, cx| s.notify_data_changed(cx));
                            cx.notify();
                        }),
                    ))
                    .child(Self::toggle_row(
                        "tog-lottie-cash",
                        "Animación Lottie de apertura de caja",
                        "Muestra la caja registradora vectorial abriendo la gaveta al iniciar turno.",
                        cfg.anim_lottie_cash,
                        p,
                        cx.listener(|this, _, _, cx| {
                            UiConfig::update_and_save(cx, |c| {
                                c.anim_lottie_cash = !c.anim_lottie_cash;
                            });
                            this.store.update(cx, |s, cx| s.notify_data_changed(cx));
                            cx.notify();
                        }),
                    ))
                    .child(Self::toggle_row(
                        "tog-lottie-sale",
                        "Animación Lottie en Venta Exitosa",
                        "Check animado con partículas al finalizar cada venta en el POS.",
                        cfg.anim_lottie_sale,
                        p,
                        cx.listener(|this, _, _, cx| {
                            UiConfig::update_and_save(cx, |c| {
                                c.anim_lottie_sale = !c.anim_lottie_sale;
                            });
                            this.store.update(cx, |s, cx| s.notify_data_changed(cx));
                            cx.notify();
                        }),
                    ))
                    .child(Self::toggle_row(
                        "tog-micro-ui",
                        "Micro-animaciones de navegación y modales",
                        "Deslizamiento suave en sidebar, tabs, drawers y cuadros de diálogo.",
                        cfg.anim_micro_ui,
                        p,
                        cx.listener(|this, _, _, cx| {
                            UiConfig::update_and_save(cx, |c| {
                                c.anim_micro_ui = !c.anim_micro_ui;
                            });
                            this.store.update(cx, |s, cx| s.notify_data_changed(cx));
                            cx.notify();
                        }),
                    )),
            )
            .into_any_element()
    }

    fn render_display_section(&self, p: Palette, cx: &mut Context<Self>) -> AnyElement {
        let cfg = UiConfig::get(cx);
        let show_profit = self.store.read(cx).rules.show_profit;
        v_flex()
            .w_full()
            .gap_4()
            .child(
                SectionHeader::new("Visualización")
                    .icon(IconName::Eye)
                    .badge(Badge::new("config.json + BD").info()),
            )
            .child(
                div()
                    .text_sm()
                    .text_color(p.text_muted)
                    .child("Configura qué información se muestra en las tarjetas del POS y tablas de inventario."),
            )
            .child(
                v_flex()
                    .w_full()
                    .gap_2p5()
                    .child(Self::toggle_row(
                        "tog-photos",
                        "Mostrar fotos en tarjetas de productos y tabla de Stock",
                        "Preferencia visual (config.json): muestra miniaturas para identificación rápida.",
                        cfg.disp_show_photos,
                        p,
                        cx.listener(|this, _, _, cx| {
                            UiConfig::update_and_save(cx, |c| {
                                c.disp_show_photos = !c.disp_show_photos;
                            });
                            this.store.update(cx, |s, cx| s.notify_data_changed(cx));
                            cx.notify();
                        }),
                    ))
                    .child(Self::toggle_row(
                        "tog-profit",
                        "Mostrar ganancia estimada en tiempo real",
                        "Regla de negocio (SQLite): visualiza los márgenes (+S/) en Stock, Ventas y Caja.",
                        show_profit,
                        p,
                        cx.listener(move |this, _, _, cx| {
                            this.store
                                .update(cx, |s, cx| s.set_show_profit(!show_profit, cx));
                            cx.notify();
                        }),
                    ))
                    .child(Self::toggle_row(
                        "tog-compact",
                        "Modo compacto en tablas de Stock y Caja",
                        "Preferencia visual (config.json): reduce el alto de filas para ver más registros.",
                        cfg.disp_compact_tables,
                        p,
                        cx.listener(|this, _, _, cx| {
                            UiConfig::update_and_save(cx, |c| {
                                c.disp_compact_tables = !c.disp_compact_tables;
                            });
                            this.store.update(cx, |s, cx| s.notify_data_changed(cx));
                            cx.notify();
                        }),
                    )),
            )
            .into_any_element()
    }

    fn render_products_section(&self, p: Palette, cx: &mut Context<Self>) -> AnyElement {
        let rules = self.store.read(cx).rules.clone();
        v_flex()
            .w_full()
            .gap_4()
            .child(
                SectionHeader::new("Ajustes de Productos")
                    .icon(IconName::Package)
                    .badge(Badge::new("Base de datos").info()),
            )
            .child(
                div()
                    .text_sm()
                    .text_color(p.text_muted)
                    .child("Reglas operativas guardadas en SQLite que aplican al control de inventario y ventas."),
            )
            .child(
                v_flex()
                    .w_full()
                    .gap_2p5()
                    .child(Self::toggle_row(
                        "tog-zero-stock",
                        "Permitir vender productos con stock en 0",
                        "Si está apagado, el POS bloqueará agregar productos agotados al carrito.",
                        rules.allow_zero_stock,
                        p,
                        cx.listener(move |this, _, _, cx| {
                            this.store.update(cx, |s, cx| {
                                s.set_allow_zero_stock(!rules.allow_zero_stock, cx)
                            });
                            cx.notify();
                        }),
                    ))
                    .child(Self::toggle_row(
                        "tog-low-alert",
                        "Resaltar alerta visual de stock bajo",
                        "Pinta en ámbar/rojo los productos que bajen del stock mínimo configurado.",
                        rules.low_stock_alert,
                        p,
                        cx.listener(move |this, _, _, cx| {
                            this.store.update(cx, |s, cx| {
                                s.set_low_stock_alert(!rules.low_stock_alert, cx)
                            });
                            cx.notify();
                        }),
                    )),
            )
            .into_any_element()
    }
}

impl Render for SettingsView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = Palette::at_zone(cx, 0.35);
        let sc = ThemeMotion::current_scale(cx);

        let slide_dir: f32 = if self.active_section.index() >= self.prev_section.index() {
            12.0
        } else {
            -12.0
        };

        let section_content = match self.active_section {
            SettingsSection::Theme => self.render_theme_section(p, sc, cx),
            SettingsSection::Scale => self.render_scale_section(p, cx),
            SettingsSection::Animations => self.render_animations_section(p, cx),
            SettingsSection::Display => self.render_display_section(p, cx),
            SettingsSection::Products => self.render_products_section(p, cx),
            SettingsSection::Security => security_section::render_security_section(self, p, cx),
        };

        h_flex()
            .size_full()
            .min_h_0()
            .p_4()
            .gap_4()
            .bg(p.canvas)
            // Panel izquierdo: menú segmentado de secciones
            .child(self.render_settings_nav(p, sc, cx))
            // Panel derecho: solo la sección seleccionada, con animación fluida de entrada
            .child(
                div()
                    .id("settings-detail-scroll")
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .min_h_0()
                    .rounded_2xl()
                    .bg(p.surface)
                    .border_1()
                    .border_color(p.border)
                    .shadow_sm()
                    .overflow_y_scroll()
                    .p_6()
                    .child(
                        v_flex()
                            .w_full()
                            .max_w(px(820.0))
                            .child(section_content)
                            .with_animation(
                                ("settings-section-slide", self.section_seq),
                                Animation::new(UiConfig::anim_dur(cx, DURATION_NORMAL))
                                    .with_easing(ease_out_quint()),
                                move |el, delta| {
                                    el.opacity(delta).mt(px(lerp(slide_dir, 0.0, delta)))
                                },
                            ),
                    ),
            )
    }
}
