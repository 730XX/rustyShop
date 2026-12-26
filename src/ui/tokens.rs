use gpui_kit::component::Theme;
use gpui_kit::*;
use std::borrow::Cow;

/// Tipografía principal de interfaz (cuerpo, tablas, botones, inputs).
pub const FONT_BODY: &str = "Inter";
/// Tipografía de alto impacto (títulos, KPIs, totales, encabezados en negrita).
pub const FONT_HEADING: &str = "Plus Jakarta Sans";

/// Color de acento principal por defecto (Azul Real RustShop).
pub const DEFAULT_ACCENT_HEX: u32 = 0x2B7FFF;
/// Clave de persistencia y opciones de escala de interfaz (80% a 150%).
pub const UI_SCALE_PRESETS: &[f32] = &[0.80, 1.00, 1.15, 1.25, 1.50];

/// Registra en GPUI las variantes estáticas de `Inter` (400..700) y
/// `Plus Jakarta Sans` (600..800) embebidas en el binario.
pub fn load_app_fonts(cx: &mut App) {
    let fonts: Vec<Cow<'static, [u8]>> = vec![
        Cow::Borrowed(include_bytes!("../../assets/fonts/Inter-400.ttf")),
        Cow::Borrowed(include_bytes!("../../assets/fonts/Inter-500.ttf")),
        Cow::Borrowed(include_bytes!("../../assets/fonts/Inter-600.ttf")),
        Cow::Borrowed(include_bytes!("../../assets/fonts/Inter-700.ttf")),
        Cow::Borrowed(include_bytes!("../../assets/fonts/PlusJakartaSans-600.ttf")),
        Cow::Borrowed(include_bytes!("../../assets/fonts/PlusJakartaSans-700.ttf")),
        Cow::Borrowed(include_bytes!("../../assets/fonts/PlusJakartaSans-800.ttf")),
    ];
    let _ = cx.text_system().add_fonts(fonts);
}

/// Parsea un código hexadecimal `#RRGGBB` o `RRGGBB`.
pub fn parse_hex_color(input: &str) -> Option<u32> {
    let clean = input.trim().trim_start_matches('#');
    if clean.len() != 6 || !clean.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    u32::from_str_radix(clean, 16).ok()
}

pub fn format_hex_color(hex: u32) -> String {
    format!("#{:06X}", hex & 0x00FF_FFFF)
}

/// Ajusta los colores del `Theme` global de `gpui-kit` (inputs, buscadores,
/// placeholders, bordes y fuente por defecto) respetando el color de acento activo.
pub fn apply_theme_tokens(cx: &mut App, is_dark: bool) {
    let accent = ThemeMotion::current_accent(cx);
    let p = Palette::for_mode_and_accent(is_dark, accent);
    let theme = Theme::global_mut(cx);
    theme.font_family = FONT_BODY.into();
    if is_dark {
        theme.colors.background = rgb(0x223047).into();
        theme.colors.secondary = rgb(0x26354d).into();
        theme.colors.input = rgb(0x3c4f6e).into();
        theme.colors.border = rgb(0x354766).into();
        theme.colors.foreground = rgb(0xf8fafc).into();
        theme.colors.muted_foreground = rgb(0xa8b9d0).into();
        theme.colors.ring = p.primary_hover;
    } else {
        theme.colors.background = rgb(0xffffff).into();
        theme.colors.secondary = p.surface_inset;
        theme.colors.input = rgb(0xcbd5e1).into();
        theme.colors.border = p.border;
        theme.colors.foreground = p.text;
        theme.colors.muted_foreground = p.text_muted;
        theme.colors.ring = p.primary;
    }
}

/// Aplica la escala de interfaz (0.80..=1.50) a `rem_size` de GPUI y al `Theme` global,
/// agrandando fuentes, tarjetas, espaciados y controles de forma uniforme en GPU.
pub fn apply_ui_scale(window: &mut Window, cx: &mut App, scale: f32) {
    let clamped = scale.clamp(0.80, 1.50);
    let rem = px(16.0 * clamped);
    window.set_rem_size(rem);
    Theme::global_mut(cx).font_size = rem;
}

/// Estado global de tema: modo claro/oscuro + color de acento + escala de interfaz.
pub struct ThemeMotion {
    pub is_dark: bool,
    pub accent_hex: u32,
    pub ui_scale: f32,
}

impl Global for ThemeMotion {}

impl ThemeMotion {
    pub fn init(cx: &mut App, is_dark: bool, accent_hex: u32) {
        cx.set_global(Self {
            is_dark,
            accent_hex,
            ui_scale: 1.0,
        });
    }

    pub fn set_dark(cx: &mut App, is_dark: bool) {
        let accent = Self::current_accent(cx);
        let ui_scale = Self::current_scale(cx);
        cx.set_global(Self {
            is_dark,
            accent_hex: accent,
            ui_scale,
        });
    }

    pub fn set_accent(cx: &mut App, accent_hex: u32) {
        let is_dark = cx.try_global::<Self>().is_some_and(|m| m.is_dark);
        let ui_scale = Self::current_scale(cx);
        cx.set_global(Self {
            is_dark,
            accent_hex,
            ui_scale,
        });
        apply_theme_tokens(cx, is_dark);
    }

    pub fn set_scale(window: &mut Window, cx: &mut App, scale: f32) {
        let clamped = scale.clamp(0.80, 1.50);
        let (is_dark, accent_hex) = cx
            .try_global::<Self>()
            .map(|m| (m.is_dark, m.accent_hex))
            .unwrap_or((false, DEFAULT_ACCENT_HEX));
        cx.set_global(Self {
            is_dark,
            accent_hex,
            ui_scale: clamped,
        });
        apply_ui_scale(window, cx, clamped);
    }

    pub fn current_accent(cx: &App) -> u32 {
        cx.try_global::<Self>()
            .map(|m| m.accent_hex)
            .unwrap_or(DEFAULT_ACCENT_HEX)
    }

    pub fn current_scale(cx: &App) -> f32 {
        cx.try_global::<Self>()
            .map(|m| m.ui_scale)
            .unwrap_or(1.0)
    }
}

/// Paleta limpia de POS profesional (Modo Claro + Modo Oscuro de alto contraste
/// con acento dinámico derivado del color elegido por el usuario).
#[derive(Debug, Clone, Copy)]
pub struct Palette {
    pub canvas: Hsla,
    pub sidebar: Hsla,
    pub surface: Hsla,
    pub surface_hover: Hsla,
    pub surface_inset: Hsla,
    pub border: Hsla,
    pub border_hover: Hsla,
    pub text: Hsla,
    pub text_muted: Hsla,
    pub primary: Hsla,
    pub primary_hover: Hsla,
    pub primary_active: Hsla,
    pub primary_soft: Hsla,
    pub primary_border: Hsla,
}

impl Palette {
    pub fn for_mode_and_accent(is_dark: bool, accent_hex: u32) -> Self {
        let base: Hsla = rgb(accent_hex).into();

        if is_dark {
            // En modo oscuro elevamos la luminosidad mínima del acento para que siempre resalte
            let primary = Hsla {
                h: base.h,
                s: base.s.max(0.10),
                l: base.l.clamp(0.54, 0.68),
                a: 1.0,
            };
            let primary_hover = Hsla {
                h: primary.h,
                s: primary.s,
                l: (primary.l + 0.08).min(0.78),
                a: 1.0,
            };
            let primary_active = Hsla {
                h: primary.h,
                s: primary.s,
                l: (primary.l - 0.08).max(0.38),
                a: 1.0,
            };
            let primary_soft = Hsla {
                h: primary.h,
                s: primary.s,
                l: (primary.l + 0.04).min(0.72),
                a: 0.22,
            };
            let primary_border = Hsla {
                h: primary.h,
                s: primary.s,
                l: (primary.l + 0.10).min(0.76),
                a: 0.55,
            };

            Self {
                canvas: rgb(0x0e1525).into(),
                sidebar: rgb(0x131c30).into(),
                surface: rgb(0x192438).into(),
                surface_hover: rgb(0x24334d).into(),
                surface_inset: rgb(0x212f46).into(),
                border: rgb(0x334463).into(),
                border_hover: primary_hover,
                text: rgb(0xf8fafc).into(),
                text_muted: rgb(0xb8c7dc).into(),
                primary,
                primary_hover,
                primary_active,
                primary_soft,
                primary_border,
            }
        } else {
            let primary = Hsla {
                h: base.h,
                s: base.s,
                l: base.l.clamp(0.36, 0.58),
                a: 1.0,
            };
            let primary_hover = Hsla {
                h: primary.h,
                s: primary.s,
                l: (primary.l - 0.06).max(0.28),
                a: 1.0,
            };
            let primary_active = Hsla {
                h: primary.h,
                s: primary.s,
                l: (primary.l - 0.12).max(0.22),
                a: 1.0,
            };
            let primary_soft = Hsla {
                h: primary.h,
                s: (primary.s * 0.92).min(0.95),
                l: 0.95,
                a: 1.0,
            };
            let primary_border = Hsla {
                h: primary.h,
                s: (primary.s * 0.85).min(0.90),
                l: 0.78,
                a: 1.0,
            };

            Self {
                canvas: rgb(0xf3f5f9).into(),
                sidebar: rgb(0xffffff).into(),
                surface: rgb(0xffffff).into(),
                surface_hover: rgb(0xf8fafc).into(),
                surface_inset: rgb(0xf1f5f9).into(),
                border: rgb(0xe2e8f0).into(),
                border_hover: primary,
                text: rgb(0x1e293b).into(),
                text_muted: rgb(0x64748b).into(),
                primary,
                primary_hover,
                primary_active,
                primary_soft,
                primary_border,
            }
        }
    }

    pub fn at_zone(cx: &App, _radial_dist: f32) -> Self {
        let (is_dark, accent) = cx
            .try_global::<ThemeMotion>()
            .map(|m| (m.is_dark, m.accent_hex))
            .unwrap_or((false, DEFAULT_ACCENT_HEX));
        Self::for_mode_and_accent(is_dark, accent)
    }

    pub fn from_app(cx: &App) -> Self {
        Self::at_zone(cx, 0.5)
    }
}

/// Fondo tintado sutil (alpha baja) derivado de un color `Rgba`.
pub fn tint_bg(color: Rgba, alpha: f32) -> Hsla {
    let mut h: Hsla = color.into();
    h.a = alpha;
    h
}

pub const SUCCESS_COLOR: u32 = 0x16a34a;
pub const WARNING_COLOR: u32 = 0xd97706;
pub const DANGER_COLOR: u32 = 0xdc2626;
pub const INFO_COLOR: u32 = 0x2563eb;
pub const PURPLE_COLOR: u32 = 0x7c3aed;

// Tonos luminosos para badges/acentos sobre fondos oscuros
pub const SUCCESS_DARK_FG: u32 = 0x4ade80;
pub const WARNING_DARK_FG: u32 = 0xfbbf24;
pub const DANGER_DARK_FG: u32 = 0xf87171;
