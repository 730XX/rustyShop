use gpui_kit::component::Theme;
use gpui_kit::*;

/// Estado global de tema (nítido al 100%, la transición visual la hace `RadialReveal`).
pub struct ThemeMotion {
    pub is_dark: bool,
}

impl Global for ThemeMotion {}

impl ThemeMotion {
    pub fn init(cx: &mut App, is_dark: bool) {
        cx.set_global(Self { is_dark });
    }

    pub fn set_dark(cx: &mut App, is_dark: bool) {
        cx.set_global(Self { is_dark });
    }
}

/// Paleta limpia de POS profesional (Modo Claro + Modo Oscuro con acento Azul Real).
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
    pub fn dark() -> Self {
        Self {
            canvas: rgb(0x0f1218).into(),
            sidebar: rgb(0x141821).into(),
            surface: rgb(0x181d27).into(),
            surface_hover: rgb(0x202736).into(),
            surface_inset: rgb(0x12161f).into(),
            border: rgb(0x273042).into(),
            border_hover: rgb(0x3b82f6).into(),
            text: rgb(0xf1f5f9).into(),
            text_muted: rgb(0x94a3b8).into(),
            primary: rgb(0x3b82f6).into(),
            primary_hover: rgb(0x60a5fa).into(),
            primary_active: rgb(0x2563eb).into(),
            primary_soft: hsla(0.60, 0.85, 0.55, 0.14),
            primary_border: hsla(0.60, 0.85, 0.58, 0.50),
        }
    }

    pub fn light() -> Self {
        Self {
            canvas: rgb(0xf3f5f9).into(),
            sidebar: rgb(0xffffff).into(),
            surface: rgb(0xffffff).into(),
            surface_hover: rgb(0xf8fafc).into(),
            surface_inset: rgb(0xf1f5f9).into(),
            border: rgb(0xe2e8f0).into(),
            border_hover: rgb(0x3b82f6).into(),
            text: rgb(0x1e293b).into(),
            text_muted: rgb(0x64748b).into(),
            primary: rgb(0x2b7fff).into(),
            primary_hover: rgb(0x1d6ff2).into(),
            primary_active: rgb(0x155dd1).into(),
            primary_soft: rgb(0xeff6ff).into(),
            primary_border: rgb(0x93c5fd).into(),
        }
    }

    pub fn for_mode(is_dark: bool) -> Self {
        if is_dark { Self::dark() } else { Self::light() }
    }

    pub fn at_zone(cx: &App, _radial_dist: f32) -> Self {
        let is_dark = cx.try_global::<ThemeMotion>().is_some_and(|m| m.is_dark);
        Self::for_mode(is_dark)
    }

    pub fn from_theme(theme: &Theme) -> Self {
        Self::for_mode(theme.mode.is_dark())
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
