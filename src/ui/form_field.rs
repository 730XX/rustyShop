use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::{ActiveTheme as _, StyledExt as _, v_flex};
use gpui_kit::prelude::IntoElement;
use gpui_kit::*;

/// Campo de formulario reutilizable con etiqueta tipográfica consistente.
#[derive(IntoElement)]
pub struct FormField {
    label: SharedString,
    input: Entity<InputState>,
}

impl FormField {
    pub fn new(label: impl Into<SharedString>, input: &Entity<InputState>) -> Self {
        Self {
            label: label.into(),
            input: input.clone(),
        }
    }
}

impl RenderOnce for FormField {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        v_flex()
            .w_full()
            .gap_1()
            .child(
                div()
                    .text_xs()
                    .font_semibold()
                    .text_color(theme.muted_foreground)
                    .child(self.label),
            )
            .child(Input::new(&self.input))
    }
}
