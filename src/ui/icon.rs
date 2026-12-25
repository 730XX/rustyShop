use gpui_kit::assets::IconName;
use gpui_kit::prelude::IntoElement;
use gpui_kit::*;

/// Ícono Lucide vectorial con tamaño y color explícitos (renderizado directo por GPU).
#[derive(IntoElement)]
pub struct AppIcon {
    name: IconName,
    size: Pixels,
    color: Option<Hsla>,
}

impl AppIcon {
    pub fn new(name: IconName) -> Self {
        Self {
            name,
            size: px(16.0),
            color: None,
        }
    }

    pub fn size(mut self, size: Pixels) -> Self {
        self.size = size;
        self
    }

    pub fn color(mut self, color: impl Into<Hsla>) -> Self {
        self.color = Some(color.into());
        self
    }
}

impl RenderOnce for AppIcon {
    fn render(self, window: &mut Window, _cx: &mut App) -> impl IntoElement {
        let color = self.color.unwrap_or_else(|| window.text_style().color);
        svg()
            .path(self.name.path())
            .flex_shrink_0()
            .size(self.size)
            .text_color(color)
    }
}

