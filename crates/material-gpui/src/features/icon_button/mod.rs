//! Icon buttons: standard, filled, tonal and outlined
//!
//! Spec: <https://m3.material.io/components/icon-buttons/specs>
//!
//! Baseline (`Md3`) is a 40 dp target with a 24 dp icon. Expressive (`M3e`) adds five sizes,
//! narrow, default and wide widths, round and square shapes, a toggle that swaps the shape, and a
//! corner morph while pressed

mod style;

use std::rc::Rc;

use gpui::{App, ClickEvent, ElementId, IntoElement, RenderOnce, Styled, Window, div, prelude::*, px};

use crate::core::color::mix;
use crate::core::motion::{TimedSpec, curve, settle};
use crate::core::style::DesignStyle;
use crate::core::theme::ActiveTheme;
use crate::core::tokens::{ColorRole, Corners, MotionKey, motion};
use crate::features::button::{ButtonShape, ButtonSize};
use crate::shared::geometry::lerp_corners;
use crate::shared::icon::{Icon, IconName};
use crate::shared::interaction::{ClickHandler, Outline, Surface, child_id, interactive};
use crate::shared::tween::DualTrack;

pub use style::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum IconButtonVariant {
    #[default]
    Standard,
    Filled,
    Tonal,
    Outlined,
}

impl IconButtonVariant {
    pub const ALL: [Self; 4] = [Self::Standard, Self::Filled, Self::Tonal, Self::Outlined];
}

/// Horizontal padding preset, expressive only
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum IconButtonWidth {
    Narrow,
    #[default]
    Default,
    Wide,
}

impl IconButtonWidth {
    pub const ALL: [Self; 3] = [Self::Narrow, Self::Default, Self::Wide];
}

#[derive(IntoElement)]
pub struct IconButton {
    id: ElementId,
    accessible_label: Option<gpui::SharedString>,
    skip_traversal: bool,
    icon: IconName,
    variant: IconButtonVariant,
    size: ButtonSize,
    width: IconButtonWidth,
    shape: ButtonShape,
    selected: Option<bool>,
    disabled: bool,
    style: Option<DesignStyle>,
    corners: Option<(Corners, Option<Corners>)>,
    padding: Option<f32>,
    content: Option<ColorRole>,
    on_click: Option<ClickHandler>,
}

impl IconButton {
    pub fn new(id: impl Into<ElementId>, icon: impl Into<IconName>, variant: IconButtonVariant) -> Self {
        Self {
            id: id.into(),
            accessible_label: None,
            skip_traversal: false,
            icon: icon.into(),
            variant,
            size: ButtonSize::default(),
            width: IconButtonWidth::default(),
            shape: ButtonShape::default(),
            selected: None,
            disabled: false,
            style: None,
            corners: None,
            padding: None,
            content: None,
            on_click: None,
        }
    }

    pub fn standard(id: impl Into<ElementId>, icon: impl Into<IconName>) -> Self {
        Self::new(id, icon, IconButtonVariant::Standard)
    }

    pub fn filled(id: impl Into<ElementId>, icon: impl Into<IconName>) -> Self {
        Self::new(id, icon, IconButtonVariant::Filled)
    }

    pub fn tonal(id: impl Into<ElementId>, icon: impl Into<IconName>) -> Self {
        Self::new(id, icon, IconButtonVariant::Tonal)
    }

    pub fn outlined(id: impl Into<ElementId>, icon: impl Into<IconName>) -> Self {
        Self::new(id, icon, IconButtonVariant::Outlined)
    }

    pub fn size(mut self, size: ButtonSize) -> Self {
        self.size = size;
        self
    }

    pub fn width(mut self, width: IconButtonWidth) -> Self {
        self.width = width;
        self
    }

    pub fn shape(mut self, shape: ButtonShape) -> Self {
        self.shape = shape;
        self
    }

    pub fn toggle(mut self, selected: bool) -> Self {
        self.selected = Some(selected);
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn style(mut self, style: DesignStyle) -> Self {
        self.style = Some(style);
        self
    }

    /// Override the resting and pressed corners, used by split buttons
    pub fn corners(mut self, rest: Corners, pressed: Option<Corners>) -> Self {
        self.corners = Some((rest, pressed));
        self
    }

    /// Override the horizontal padding on each side in dp
    pub fn padding(mut self, padding: f32) -> Self {
        self.padding = Some(padding);
        self
    }

    /// Icon color role, for icon buttons on colored containers such as a vibrant toolbar;
    /// disabled buttons keep the disabled color
    pub fn content_color(mut self, role: ColorRole) -> Self {
        self.content = Some(role);
        self
    }

    /// Override the name announced by assistive technology
    pub fn accessible_label(mut self, label: impl Into<gpui::SharedString>) -> Self {
        self.accessible_label = Some(label.into());
        self
    }

    /// Skip Tab traversal while leaving pointer and assistive technology focus available
    pub fn skip_traversal(mut self, skip: bool) -> Self {
        self.skip_traversal = skip;
        self
    }

    pub fn on_click(mut self, f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_click = Some(Rc::new(f));
        self
    }
}

impl RenderOnce for IconButton {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        crate::shared::interaction::tab_stop(&self.id, !self.skip_traversal, window, cx);
        let theme = cx.theme().clone();
        let style = self.style.unwrap_or(theme.style);
        let m = metrics(style, self.size, self.width);
        let ring = theme.color(ColorRole::Secondary);
        let padding = self.padding.unwrap_or(m.padding);

        let (mut c, shape_corners) = if let Some(selected) = self.selected {
            let target = if selected { 1.0 } else { 0.0 };
            let toggle_color = window.use_keyed_state(child_id(&self.id, "toggle-color"), cx, |_, _| DualTrack::at(target));
            let toggle_shape = window.use_keyed_state(child_id(&self.id, "toggle-shape"), cx, |_, _| DualTrack::at(target));
            let timed = TimedSpec::symmetric(motion::DURATION_SHORT4, curve::FAST_OUT_SLOW_IN);
            let moving = toggle_color.update(cx, |s, cx| s.advance(style, target, MotionKey::FastEffects, settle::FADE, timed, cx))
                | toggle_shape.update(cx, |s, cx| s.advance(style, target, MotionKey::FastSpatial, settle::PROGRESS, timed, cx));
            if moving {
                window.request_animation_frame();
            }
            let ct = toggle_color.read(cx).value().clamp(0.0, 1.0);
            let st = toggle_shape.read(cx).value().clamp(0.0, 1.0);
            let off = colors(&theme, self.variant, Some(false), self.disabled);
            let on = colors(&theme, self.variant, Some(true), self.disabled);
            let blended = Colors {
                container: mix(off.container, on.container, ct),
                content: mix(off.content, on.content, ct),
                outline: match (off.outline, on.outline) {
                    (Some(a), Some(b)) => Some(mix(a, b, ct)),
                    (Some(a), None) if ct < 0.99 => Some(a.opacity(a.a * (1.0 - ct))),
                    (None, Some(b)) if ct > 0.01 => Some(b.opacity(b.a * ct)),
                    _ => None,
                },
            };
            let c0 = m.shape(self.shape, Some(false)).corners().resolve(m.height, m.height);
            let c1 = m.shape(self.shape, Some(true)).corners().resolve(m.height, m.height);
            (blended, lerp_corners(c0, c1, st))
        } else {
            (colors(&theme, self.variant, None, self.disabled), m.shape(self.shape, None).corners())
        };
        if let Some(role) = self.content.filter(|_| !self.disabled) {
            c.content = theme.color(role);
        }

        let label = self.accessible_label.unwrap_or_else(|| self.icon.0.replace('_', " ").into());
        let mut el = div()
            .id(self.id.clone())
            .role(gpui::Role::Button)
            .aria_label(label)
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .h(px(m.height))
            .px(px(padding))
            .bg(c.container)
            .text_color(c.content)
            .child(Icon::new(self.icon).size(m.icon_size).filled(self.selected == Some(true)));
        if let Some(selected) = self.selected {
            el = el.aria_toggled(if selected { gpui::Toggled::True } else { gpui::Toggled::False });
        }
        if !self.disabled {
            el = el.cursor_pointer();
            if let Some(f) = self.on_click {
                el = el.on_click(move |e, w, cx| f(e, w, cx));
            }
        }
        let (rest, pressed) = self.corners.unwrap_or((shape_corners, m.pressed.map(|k| k.corners())));
        let surface = Surface {
            style,
            layer: c.content,
            corners: rest,
            pressed,
            height: m.height,
            disabled: self.disabled,
            focus_ring: Some(ring),
            elevation: None,
            // Painted along the morphing shape; the border is inside the button, as in Compose
            outline: c.outline.map(|o| Outline::new(o, m.outline_width)),
        };
        interactive(el, self.id, surface, window, cx)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::tokens::ShapeKey;

    #[test]
    fn widths_follow_size_tokens() {
        let s = |w| metrics(DesignStyle::M3e, ButtonSize::Medium, w).padding;
        assert_eq!((s(IconButtonWidth::Narrow), s(IconButtonWidth::Default), s(IconButtonWidth::Wide)), (12.0, 16.0, 24.0));
        assert_eq!(metrics(DesignStyle::M3e, ButtonSize::Large, IconButtonWidth::Default).padding, 32.0);
        assert_eq!(metrics(DesignStyle::Md3, ButtonSize::ExtraLarge, IconButtonWidth::Wide).height, 40.0);
    }

    #[test]
    fn selected_round_becomes_square() {
        let m = metrics(DesignStyle::M3e, ButtonSize::Small, IconButtonWidth::Default);
        assert_eq!(m.shape(ButtonShape::Round, Some(true)), ShapeKey::CornerMedium);
        assert_eq!(m.shape(ButtonShape::Square, Some(true)), ShapeKey::CornerFull);
    }
}
