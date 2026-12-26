//! Split button: a primary action joined to a menu toggle
//!
//! Spec: <https://m3.material.io/components/split-button/specs>
//!
//! Expressive only; in the baseline style it renders at the small size without the press morph.
//! The trailing half rounds into a circle while its menu is open
//! and rotates its symbol 180 degrees on the standard motion scheme
//! (<https://m3.material.io/components/split-button/guidelines>)

mod style;

use std::rc::Rc;

use gpui::{App, ClickEvent, ElementId, InteractiveElement, IntoElement, ParentElement, RenderOnce, SharedString, Styled, Window, div, px};

use crate::core::motion::settle;
use crate::core::style::DesignStyle;
use crate::core::theme::ActiveTheme;
use crate::core::tokens::{Corners, MotionKey};
use crate::features::button::{Button, ButtonSize, ButtonVariant, metrics as button_metrics};
use crate::shared::geometry::lerp_corners;
use crate::shared::icon::{Icon, IconName, symbol};
use crate::shared::interaction::{ClickHandler, child_id};
use crate::shared::spring::{SteppedSpring, frame};

pub use style::*;

#[derive(IntoElement)]
pub struct SplitButton {
    id: ElementId,
    label: SharedString,
    icon: Option<IconName>,
    variant: ButtonVariant,
    size: ButtonSize,
    open: bool,
    disabled: bool,
    on_click: Option<ClickHandler>,
    on_toggle: Option<ClickHandler>,
}

impl SplitButton {
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            icon: None,
            variant: ButtonVariant::Filled,
            size: ButtonSize::Small,
            open: false,
            disabled: false,
            on_click: None,
            on_toggle: None,
        }
    }

    pub fn icon(mut self, icon: impl Into<IconName>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    /// Filled, tonal, elevated or outlined; text is not a split button style and falls back to filled
    pub fn variant(mut self, variant: ButtonVariant) -> Self {
        self.variant = if variant == ButtonVariant::Text { ButtonVariant::Filled } else { variant };
        self
    }

    pub fn size(mut self, size: ButtonSize) -> Self {
        self.size = size;
        self
    }

    /// Whether the attached menu is open
    pub fn open(mut self, open: bool) -> Self {
        self.open = open;
        self
    }

    /// Disable both halves, the action and the menu toggle
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn on_click(mut self, f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_click = Some(Rc::new(f));
        self
    }

    pub fn on_toggle(mut self, f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_toggle = Some(Rc::new(f));
        self
    }
}

impl RenderOnce for SplitButton {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let expressive = cx.theme().style.is_expressive();
        let size = if expressive { self.size } else { ButtonSize::Small };
        let m = metrics(size);
        let full = f32::INFINITY;
        let morph = |c: Corners| expressive.then_some(c);
        let progress =
            window.use_keyed_state(child_id(&self.id, "menu-progress"), cx, |_, _| SteppedSpring::at(if self.open { 1.0 } else { 0.0 }));
        // The spec explicitly asks for standard motion even in the expressive style
        let frame = frame(DesignStyle::Md3, MotionKey::FastSpatial, cx);
        if progress.update(cx, |p, _| p.advance(&frame, if self.open { 1.0 } else { 0.0 }, settle::PROGRESS)) {
            window.request_animation_frame();
        }
        let p = progress.read(cx).position().clamp(0.0, 1.0);
        let height = button_metrics(cx.theme().style, size).height;

        let mut lead = Button::new(child_id(&self.id, "primary"), self.label, self.variant)
            .size(size)
            .disabled(self.disabled)
            .padding(m.leading.0, m.leading.1)
            .corners(Corners::new(full, m.inner, m.inner, full), morph(Corners::new(full, m.inner_pressed, m.inner_pressed, full)));
        if expressive {
            lead = lead.hovered_corners(Corners::new(full, m.inner_hovered, m.inner_hovered, full));
        }
        if let Some(icon) = self.icon {
            lead = lead.icon(icon);
        }
        if let Some(f) = self.on_click {
            lead = lead.on_click(move |e, w, cx| f(e, w, cx));
        }

        let rest =
            lerp_corners(Corners::new(m.inner, full, full, m.inner).resolve(height, height), Corners::FULL.resolve(height, height), p);
        let center_padding = (m.trailing.0 + m.trailing.1) / 2.0;
        let mut trail = Button::new(child_id(&self.id, "menu"), "", self.variant)
            .accessible_label("More options")
            .aria_expanded(self.open)
            .size(size)
            .disabled(self.disabled)
            .icon_element(Icon::new(symbol::EXPAND).size(m.trailing_icon).rotation(-std::f32::consts::PI * p))
            .state_layer(if self.open { SELECTED_LAYER } else { 0.0 })
            .padding(m.trailing.0 + (center_padding - m.trailing.0) * p, m.trailing.1 + (center_padding - m.trailing.1) * p)
            .corners(rest, morph(if self.open { rest } else { Corners::new(m.inner_pressed, full, full, m.inner_pressed) }));
        if expressive {
            trail = trail.hovered_corners(if self.open { rest } else { Corners::new(m.inner_hovered, full, full, m.inner_hovered) });
        }
        if let Some(f) = self.on_toggle {
            let key_toggle = f.clone();
            let open = self.open;
            trail = trail.on_click(move |e, w, cx| f(e, w, cx));
            if !self.disabled && !open {
                let trail_id = child_id(&self.id, "menu");
                return div().flex().items_center().gap(px(m.gap)).child(lead).child(
                    div()
                        .id(child_id(&trail_id, "wrap"))
                        .on_key_down(move |e: &gpui::KeyDownEvent, w, cx| {
                            if !e.is_held && !e.keystroke.modifiers.modified() && e.keystroke.key == "down" {
                                cx.stop_propagation();
                                key_toggle(&ClickEvent::default(), w, cx);
                            }
                        })
                        .child(trail),
                );
            }
        }
        div().flex().items_center().gap(px(m.gap)).child(lead).child(trail)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_read_split_tokens() {
        assert_eq!(metrics(ButtonSize::Small).inner, 4.0);
        assert_eq!(metrics(ButtonSize::ExtraLarge).trailing_icon, 50.0);
    }

    #[test]
    fn text_variant_falls_back_to_filled() {
        let b = SplitButton::new("split", "Send").variant(ButtonVariant::Text).open(true);
        assert_eq!(b.variant, ButtonVariant::Filled);
        assert!(b.open);
        let outlined = SplitButton::new("split-o", "Send").variant(ButtonVariant::Outlined);
        assert_eq!(outlined.variant, ButtonVariant::Outlined);
    }
}
