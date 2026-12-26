//! Cards: elevated, filled and outlined, optionally clickable
//!
//! Spec: <https://m3.material.io/components/cards/specs>

use std::rc::Rc;

use gpui::{
    AnyElement, App, ClickEvent, ElementId, IntoElement, ParentElement, RenderOnce, Styled, Window, div, prelude::*, px, transparent_black,
};

use crate::core::theme::ActiveTheme;
use crate::core::tokens::{ColorRole, elevated_card as elevated, filled_card as filled, outlined_card as outlined};
use crate::shared::elevation::{self, Elevation};
use crate::shared::interaction::{ClickHandler, Outline, Surface, interactive, outline_layer};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum CardVariant {
    #[default]
    Elevated,
    Filled,
    Outlined,
}

impl CardVariant {
    pub const ALL: [Self; 3] = [Self::Elevated, Self::Filled, Self::Outlined];
}

#[derive(IntoElement)]
pub struct Card {
    id: ElementId,
    variant: CardVariant,
    disabled: bool,
    on_click: Option<ClickHandler>,
    children: Vec<AnyElement>,
}

impl Card {
    pub fn new(id: impl Into<ElementId>, variant: CardVariant) -> Self {
        Self { id: id.into(), variant, disabled: false, on_click: None, children: Vec::new() }
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Make the whole card a single click target
    pub fn on_click(mut self, f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_click = Some(Rc::new(f));
        self
    }
}

impl ParentElement for Card {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for Card {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let c = |r: ColorRole| theme.color(r);
        let shadow = theme.colors.shadow;
        let (bg, elev, outline, shape) = match (self.variant, self.disabled) {
            (CardVariant::Elevated, false) => {
                (c(elevated::CONTAINER_COLOR), elevated::CONTAINER_ELEVATION, None, elevated::CONTAINER_SHAPE)
            }
            (CardVariant::Elevated, true) => (
                c(elevated::DISABLED_CONTAINER_COLOR).opacity(elevated::DISABLED_CONTAINER_OPACITY),
                elevated::DISABLED_CONTAINER_ELEVATION,
                None,
                elevated::CONTAINER_SHAPE,
            ),
            (CardVariant::Filled, false) => (c(filled::CONTAINER_COLOR), filled::CONTAINER_ELEVATION, None, filled::CONTAINER_SHAPE),
            (CardVariant::Filled, true) => {
                (c(filled::DISABLED_CONTAINER_COLOR).opacity(filled::DISABLED_CONTAINER_OPACITY), 0.0, None, filled::CONTAINER_SHAPE)
            }
            (CardVariant::Outlined, false) => {
                (c(outlined::CONTAINER_COLOR), 0.0, Some(c(outlined::OUTLINE_COLOR)), outlined::CONTAINER_SHAPE)
            }
            (CardVariant::Outlined, true) => (
                transparent_black(),
                0.0,
                Some(c(outlined::DISABLED_OUTLINE_COLOR).opacity(outlined::DISABLED_OUTLINE_OPACITY)),
                outlined::CONTAINER_SHAPE,
            ),
        };
        let layer = c(ColorRole::OnSurface);
        let ring = c(ColorRole::Secondary);
        let r = shape.corners().top_start;
        let el = div().id(self.id.clone()).flex().flex_col().overflow_hidden().bg(bg).children(self.children);
        let line = outline.map(|o| Outline::new(o, outlined::OUTLINE_WIDTH));
        match self.on_click {
            Some(f) if !self.disabled => {
                let (hovered, pressed) = match self.variant {
                    CardVariant::Elevated => (elevated::HOVER_CONTAINER_ELEVATION, elevated::PRESSED_CONTAINER_ELEVATION),
                    CardVariant::Filled => (filled::HOVER_CONTAINER_ELEVATION, filled::PRESSED_CONTAINER_ELEVATION),
                    CardVariant::Outlined => (outlined::HOVER_CONTAINER_ELEVATION, outlined::PRESSED_CONTAINER_ELEVATION),
                };
                let el = el.cursor_pointer().on_click(move |e, w, cx| f(e, w, cx));
                let surface = Surface {
                    style: theme.style,
                    layer,
                    corners: shape.corners(),
                    pressed: None,
                    height: 2.0 * r,
                    disabled: false,
                    focus_ring: Some(ring),
                    elevation: Some(Elevation::new(elev, hovered, pressed, shadow)),
                    outline: line,
                };
                interactive(el, self.id, surface, window, cx)
            }
            _ => {
                let el = el.rounded(px(r)).shadow(elevation::shadows(elev, shadow));
                match line {
                    Some(o) => el.relative().child(outline_layer(shape.corners(), o)).into_any_element(),
                    None => el.into_any_element(),
                }
            }
        }
    }
}
