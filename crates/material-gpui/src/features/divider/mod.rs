//! Dividers: full width or inset, horizontal or vertical
//!
//! Spec: <https://m3.material.io/components/divider/specs>

use gpui::{App, IntoElement, ParentElement, RenderOnce, Styled, Window, div, px};

use crate::core::theme::ActiveTheme;
use crate::core::tokens::divider as d;

#[derive(IntoElement)]
pub struct Divider {
    vertical: bool,
    inset: (f32, f32),
}

impl Divider {
    pub fn horizontal() -> Self {
        Self { vertical: false, inset: (0.0, 0.0) }
    }

    pub fn vertical() -> Self {
        Self { vertical: true, inset: (0.0, 0.0) }
    }

    /// Inset from the start and end in dp (16 dp is the common list inset)
    pub fn inset(mut self, start: f32, end: f32) -> Self {
        self.inset = (start, end);
        self
    }
}

impl RenderOnce for Divider {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let color = cx.theme().color(d::COLOR);
        // The inset is padding on a wrapper so the line never overflows its parent
        let (start, end) = self.inset;
        if self.vertical {
            div().flex_none().h_full().pt(px(start)).pb(px(end)).child(div().w(px(d::THICKNESS)).h_full().bg(color))
        } else {
            div().flex_none().w_full().pl(px(start)).pr(px(end)).child(div().h(px(d::THICKNESS)).w_full().bg(color))
        }
    }
}
