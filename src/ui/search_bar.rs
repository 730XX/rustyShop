use crate::ui::icon::AppIcon;
use gpui_kit::assets::IconName;
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::{ActiveTheme as _, h_flex};
use gpui_kit::prelude::IntoElement;
use gpui_kit::*;

/// Barra de búsqueda reutilizable con ícono Lucide prefijo, `Input` limpiable y acciones.
#[derive(IntoElement)]
pub struct SearchBar {
    input: Entity<InputState>,
    prefix_icon: IconName,
    actions: Vec<AnyElement>,
}

impl SearchBar {
    pub fn new(input: &Entity<InputState>) -> Self {
        Self {
            input: input.clone(),
            prefix_icon: IconName::Search,
            actions: Vec::new(),
        }
    }

    #[allow(dead_code)]
    pub fn icon(mut self, icon: IconName) -> Self {
        self.prefix_icon = icon;
        self
    }

    pub fn action(mut self, el: impl IntoElement) -> Self {
        self.actions.push(el.into_any_element());
        self
    }
}

impl RenderOnce for SearchBar {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let muted = cx.theme().muted_foreground;
        h_flex()
            .w_full()
            .gap_2()
            .items_center()
            .child(
                div().flex_1().child(
                    Input::new(&self.input)
                        .cleanable(true)
                        .prefix(AppIcon::new(self.prefix_icon).size(px(15.0)).color(muted)),
                ),
            )
            .children(self.actions)
    }
}
