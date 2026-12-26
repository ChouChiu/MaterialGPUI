//! Icons from Material Symbols Outlined
//!
//! Spec: <https://m3.material.io/styles/icons/overview>
//!
//! An [`IconName`] is a Material Symbols name such as `"favorite"` or `"arrow_drop_down"`, see
//! <https://fonts.google.com/icons>. The icon is that name set in the Material Symbols font, whose
//! ligatures turn it into one glyph, in a `size` x `size` box in the current text color. Selected
//! states use the filled style. Without the `embed-icons` feature an installed Material Symbols
//! Outlined font is used; if none is installed the name shows as plain text

use gpui::{App, FontWeight, Hsla, IntoElement, ParentElement, RenderOnce, SharedString, Styled, Window, div, px};

#[cfg(feature = "embed-icons")]
mod outline;

use super::fonts::{SYMBOLS_FILLED, SYMBOLS_OUTLINED};

/// A Material Symbols icon name
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct IconName(pub SharedString);

impl<T: Into<SharedString>> From<T> for IconName {
    fn from(v: T) -> Self {
        Self(v.into())
    }
}

/// Names of the symbols components draw themselves
pub mod symbol {
    pub const CHECK: &str = "check";
    pub const CLOSE: &str = "close";
    pub const EXPAND: &str = "keyboard_arrow_down";
    pub const COLLAPSE: &str = "keyboard_arrow_up";
}

#[derive(IntoElement)]
pub struct Icon {
    name: IconName,
    size: f32,
    color: Option<Hsla>,
    filled: bool,
    rotation: Option<f32>,
}

impl Icon {
    pub fn new(name: impl Into<IconName>) -> Self {
        Self { name: name.into(), size: 24.0, color: None, filled: false, rotation: None }
    }

    pub fn size(mut self, size: f32) -> Self {
        self.size = size;
        self
    }

    pub fn color(mut self, color: Hsla) -> Self {
        self.color = Some(color);
        self
    }

    /// Use the filled style, as selected toggles and active destinations do
    pub fn filled(mut self, filled: bool) -> Self {
        self.filled = filled;
        self
    }

    /// Rotate clockwise in radians around the icon center
    ///
    /// Uses the embedded symbol's cached outline; without `embed-icons` the installed-font
    /// fallback remains unrotated because GPUI cannot transform text
    pub fn rotation(mut self, radians: f32) -> Self {
        self.rotation = Some(radians);
        self
    }
}

impl RenderOnce for Icon {
    fn render(self, window: &mut Window, _cx: &mut App) -> impl IntoElement {
        #[cfg(not(feature = "embed-icons"))]
        let _ = window;
        // The symbols are drawn on a 24 dp grid at a font size equal to the icon size
        let mut el = div()
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .size(px(self.size))
            .overflow_hidden()
            .font_family(if self.filled { SYMBOLS_FILLED } else { SYMBOLS_OUTLINED })
            .font_weight(FontWeight::NORMAL)
            .text_size(px(self.size))
            .line_height(px(self.size));
        if let Some(c) = self.color {
            el = el.text_color(c);
        }
        #[cfg(feature = "embed-icons")]
        if let Some(angle) = self.rotation
            && let Some(data) = outline::svg(&self.name.0, self.filled)
        {
            return el.child(
                gpui::svg()
                    .data(data.as_bytes())
                    .size_full()
                    .text_color(self.color.unwrap_or(window.text_style().color))
                    .with_transformation(gpui::Transformation::rotate(gpui::radians(angle))),
            );
        }
        el.child(self.name.0)
    }
}
