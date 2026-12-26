//! Common buttons: filled, tonal, elevated, outlined and text
//!
//! Spec: <https://m3.material.io/components/buttons/specs>
//!
//! Baseline (`Md3`) has one 40 dp size. Expressive (`M3e`) adds five sizes, round and square
//! shapes, toggle selection that swaps the shape family, and a corner morph while pressed.
//! Leading and trailing icons share one size and the same space to the label
//! (<https://m3.material.io/components/buttons/overview>)

mod style;

use std::cell::RefCell;
use std::rc::Rc;

use gpui::{
    AnyElement, App, ClickEvent, ElementId, IntoElement, ParentElement, RenderOnce, SharedString, Styled, Window, div, prelude::*, px,
};

use crate::core::color::mix;
use crate::core::motion::{TimedSpec, curve, settle};
use crate::core::style::DesignStyle;
use crate::core::theme::ActiveTheme;
use crate::core::tokens::{ColorRole, Corners, MotionKey, motion};
use crate::shared::elevation::Elevation;
use crate::shared::geometry::lerp_corners;
use crate::shared::icon::{Icon, IconName};
use crate::shared::interaction::{ClickHandler, Outline, Surface, child_id, interactive_with_layer, use_state};
use crate::shared::text::Typeset;
use crate::shared::tween::DualTrack;

pub use style::{Colors, Metrics, colors, metrics};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum ButtonVariant {
    #[default]
    Filled,
    Tonal,
    Elevated,
    Outlined,
    Text,
}

impl ButtonVariant {
    pub const ALL: [Self; 5] = [Self::Filled, Self::Tonal, Self::Elevated, Self::Outlined, Self::Text];
}

/// Expressive sizes, baseline always renders at its single size
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum ButtonSize {
    ExtraSmall,
    #[default]
    Small,
    Medium,
    Large,
    ExtraLarge,
}

impl ButtonSize {
    pub const ALL: [Self; 5] = [Self::ExtraSmall, Self::Small, Self::Medium, Self::Large, Self::ExtraLarge];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum ButtonShape {
    #[default]
    Round,
    Square,
}

/// Shared focus-handle slots filled by buttons inside a group for keyboard traversal
pub(crate) type FocusSlots = Rc<RefCell<Vec<Option<gpui::FocusHandle>>>>;

#[derive(IntoElement)]
pub struct Button {
    id: ElementId,
    accessible_label: Option<gpui::SharedString>,
    expanded: Option<bool>,
    skip_traversal: bool,
    focus_sink: Option<(FocusSlots, usize)>,
    label: SharedString,
    variant: ButtonVariant,
    size: ButtonSize,
    shape: ButtonShape,
    icon: Option<IconName>,
    icon_element: Option<AnyElement>,
    state_layer: f32,
    trailing_icon: Option<IconName>,
    selected: Option<bool>,
    disabled: bool,
    style: Option<DesignStyle>,
    corners: Option<(Corners, Option<Corners>)>,
    hovered_corners: Option<Corners>,
    padding: Option<(f32, f32)>,
    width: Option<f32>,
    content: Option<ColorRole>,
    on_click: Option<ClickHandler>,
}

impl Button {
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>, variant: ButtonVariant) -> Self {
        Self {
            id: id.into(),
            accessible_label: None,
            expanded: None,
            skip_traversal: false,
            focus_sink: None,
            label: label.into(),
            variant,
            size: ButtonSize::default(),
            shape: ButtonShape::default(),
            icon: None,
            icon_element: None,
            state_layer: 0.0,
            trailing_icon: None,
            selected: None,
            disabled: false,
            style: None,
            corners: None,
            hovered_corners: None,
            padding: None,
            width: None,
            content: None,
            on_click: None,
        }
    }

    pub fn filled(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self::new(id, label, ButtonVariant::Filled)
    }

    pub fn tonal(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self::new(id, label, ButtonVariant::Tonal)
    }

    pub fn elevated(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self::new(id, label, ButtonVariant::Elevated)
    }

    pub fn outlined(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self::new(id, label, ButtonVariant::Outlined)
    }

    pub fn text(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self::new(id, label, ButtonVariant::Text)
    }

    pub fn size(mut self, size: ButtonSize) -> Self {
        self.size = size;
        self
    }

    pub fn shape(mut self, shape: ButtonShape) -> Self {
        self.shape = shape;
        self
    }

    /// Leading icon
    pub fn icon(mut self, icon: impl Into<IconName>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    /// An embedded component can supply its own token-sized, animated icon
    pub(crate) fn icon_element(mut self, icon: impl IntoElement) -> Self {
        self.icon_element = Some(icon.into_any_element());
        self
    }

    pub(crate) fn state_layer(mut self, opacity: f32) -> Self {
        self.state_layer = opacity;
        self
    }

    /// Icon after the label, such as the arrow of a button that opens a menu
    pub fn trailing_icon(mut self, icon: impl Into<IconName>) -> Self {
        self.trailing_icon = Some(icon.into());
        self
    }

    /// Make this a toggle button in the given selection state
    pub fn toggle(mut self, selected: bool) -> Self {
        self.selected = Some(selected);
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Override the theme's design style for this button
    pub fn style(mut self, style: DesignStyle) -> Self {
        self.style = Some(style);
        self
    }

    /// Override the resting and pressed corners, used by button groups and split buttons
    pub fn corners(mut self, rest: Corners, pressed: Option<Corners>) -> Self {
        self.corners = Some((rest, pressed));
        self
    }

    pub(crate) fn hovered_corners(mut self, corners: Corners) -> Self {
        self.hovered_corners = Some(corners);
        self
    }

    /// Override leading and trailing padding in dp
    pub fn padding(mut self, leading: f32, trailing: f32) -> Self {
        self.padding = Some((leading, trailing));
        self
    }

    /// Fix the container width in dp, used by button groups while they hand width between items
    pub fn width(mut self, width: f32) -> Self {
        self.width = Some(width);
        self
    }

    /// Label and icon color role, for buttons embedded in components whose spec names their own
    /// action color (rich tooltips, dialogs, snackbars); disabled buttons keep the disabled color
    pub fn content_color(mut self, role: ColorRole) -> Self {
        self.content = Some(role);
        self
    }

    /// Override the name announced by assistive technology
    pub fn accessible_label(mut self, label: impl Into<gpui::SharedString>) -> Self {
        self.accessible_label = Some(label.into());
        self
    }

    /// Set `aria-expanded` for buttons that open or close a popup or menu
    pub fn aria_expanded(mut self, expanded: bool) -> Self {
        self.expanded = Some(expanded);
        self
    }

    /// Record this button's focus handle into a parent group's slot for keyboard traversal
    pub(crate) fn focus_sink(mut self, handles: FocusSlots, index: usize) -> Self {
        self.focus_sink = Some((handles, index));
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

impl RenderOnce for Button {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        crate::shared::interaction::tab_stop(&self.id, !self.skip_traversal, window, cx);
        let theme = cx.theme().clone();
        let style = self.style.unwrap_or(theme.style);
        let m = metrics(style, self.size);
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
                elevation: off.elevation + (on.elevation - off.elevation) * ct,
                hover_elevation: off.hover_elevation + (on.hover_elevation - off.hover_elevation) * ct,
                pressed_elevation: off.pressed_elevation + (on.pressed_elevation - off.pressed_elevation) * ct,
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
        let shadow = theme.colors.shadow;
        let focus_ring = theme.color(ColorRole::Secondary);

        let mut el = div()
            .id(self.id.clone())
            .role(gpui::Role::Button)
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .gap(px(m.icon_gap))
            .h(px(m.height))
            .min_w(px(m.height))
            .pl(px(self.padding.map_or(m.leading, |p| p.0)))
            .pr(px(self.padding.map_or(m.trailing, |p| p.1)))
            .bg(c.container)
            .text_color(c.content)
            .typeset(m.label, &theme.typography);
        if let Some(w) = self.width {
            el = el.w(px(w)).min_w(px(0.0));
        }
        if let Some(icon) = self.icon_element {
            el = el.child(icon);
        } else if let Some(icon) = self.icon {
            el = el.child(Icon::new(icon).size(m.icon_size));
        }
        // An empty label makes an icon-only button, e.g. the trailing half of a split button
        if !self.label.is_empty() {
            el = el.child(self.label.clone());
        }
        if let Some(icon) = self.trailing_icon {
            el = el.child(Icon::new(icon).size(m.icon_size));
        }
        if let Some(label) = self.accessible_label.or_else(|| (!self.label.is_empty()).then(|| self.label.clone())) {
            el = el.aria_label(label);
        }
        if let Some(selected) = self.selected {
            el = el.aria_toggled(if selected { gpui::Toggled::True } else { gpui::Toggled::False });
        }
        if let Some(expanded) = self.expanded {
            el = el.aria_expanded(expanded);
        }
        if let Some((handles, index)) = self.focus_sink
            && !self.disabled
        {
            let focus = use_state(&self.id, window, cx).read(cx).focus.clone();
            if let Some(slot) = handles.borrow_mut().get_mut(index) {
                *slot = Some(focus);
            }
        }
        if !self.disabled {
            el = el.cursor_pointer();
            if let Some(f) = self.on_click {
                el = el.on_click(move |e, w, cx| f(e, w, cx));
            }
        }
        let (mut rest, pressed) = self.corners.unwrap_or((shape_corners, m.pressed.map(|k| k.corners())));
        if let Some(hovered) = self.hovered_corners {
            // The button owns its state at this RenderOnce id depth; a containing split button
            // cannot read it through the parent's keyed state scope
            let state = use_state(&self.id, window, cx);
            let state = state.read(cx);
            let active = !self.disabled && (state.hovered() || (crate::shared::interaction::shows_focus(&state.focus, window)));
            let progress = window.use_keyed_state(child_id(&self.id, "hover-shape"), cx, |_, _| DualTrack::at(0.0));
            let hover_spec = TimedSpec::symmetric(motion::DURATION_SHORT3, curve::FAST_OUT_SLOW_IN);
            if progress.update(cx, |p, cx| {
                p.advance(style, if active { 1.0 } else { 0.0 }, MotionKey::FastSpatial, settle::PROGRESS, hover_spec, cx)
            }) {
                window.request_animation_frame();
            }
            rest = lerp_corners(
                rest.resolve(m.height, m.height),
                hovered.resolve(m.height, m.height),
                progress.read(cx).value().clamp(0.0, 1.5),
            );
        }
        let surface = Surface {
            style,
            layer: c.content,
            corners: rest,
            pressed,
            height: m.height,
            disabled: self.disabled,
            focus_ring: Some(focus_ring),
            elevation: Some(Elevation::new(c.elevation, c.hover_elevation, c.pressed_elevation, shadow)),
            // Painted along the morphing shape; the border is inside the button, as in Compose
            outline: c.outline.map(|o| Outline::new(o, m.outline_width)),
        };
        interactive_with_layer(el, self.id, surface, self.state_layer, window, cx)
    }
}
