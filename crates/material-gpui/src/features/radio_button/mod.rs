//! Radio button
//!
//! Spec: <https://m3.material.io/components/radio-button/specs>

mod style;

use std::rc::Rc;

use gpui::{App, ClickEvent, ElementId, IntoElement, ParentElement, RenderOnce, Styled, Window, div, prelude::*, px};

use crate::core::motion::{TimedSpec, curve, settle};
use crate::core::theme::ActiveTheme;
use crate::core::tokens::{ColorRole, Corners, MotionKey, radio_button as rb};
use crate::shared::interaction::{ClickHandler, Outline, Surface, child_id, interactive, outline_layer};
use crate::shared::tween::DualTrack;

use style::*;

#[derive(IntoElement)]
pub struct RadioButton {
    id: ElementId,
    accessible_label: Option<gpui::SharedString>,
    selected: bool,
    disabled: bool,
    on_click: Option<ClickHandler>,
}

impl RadioButton {
    pub fn new(id: impl Into<ElementId>, selected: bool) -> Self {
        Self { id: id.into(), accessible_label: None, selected, disabled: false, on_click: None }
    }

    /// Name announced by assistive technology for this control
    pub fn accessible_label(mut self, label: impl Into<gpui::SharedString>) -> Self {
        self.accessible_label = Some(label.into());
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn on_click(mut self, f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_click = Some(Rc::new(f));
        self
    }
}

impl RenderOnce for RadioButton {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let style = theme.style;
        let c = |r: ColorRole| theme.color(r);
        let color = match (self.disabled, self.selected) {
            (true, true) => c(rb::DISABLED_SELECTED_ICON_COLOR).opacity(rb::DISABLED_SELECTED_ICON_OPACITY),
            (true, false) => c(rb::DISABLED_UNSELECTED_ICON_COLOR).opacity(rb::DISABLED_UNSELECTED_ICON_OPACITY),
            (false, true) => c(rb::SELECTED_ICON_COLOR),
            (false, false) => c(rb::UNSELECTED_ICON_COLOR),
        };
        let layer = if self.selected { c(rb::SELECTED_ICON_COLOR) } else { c(ColorRole::OnSurface) };
        let ring = c(ColorRole::Secondary);
        let size = rb::ICON_SIZE;
        let dot_state = window.use_keyed_state(child_id(&self.id, "dot"), cx, |_, _| DualTrack::at(if self.selected { 1.0 } else { 0.0 }));
        let spec = TimedSpec::symmetric(TOGGLE_MS, curve::FAST_OUT_SLOW_IN);
        if dot_state
            .update(cx, |d, cx| d.advance(style, if self.selected { 1.0 } else { 0.0 }, MotionKey::FastSpatial, settle::PROGRESS, spec, cx))
        {
            window.request_animation_frame();
        }
        let v = dot_state.read(cx).value();
        let dot = div().size(px((DOT * v.max(0.0)).max(0.0))).rounded_full().bg(color).opacity(v.clamp(0.0, 1.0));
        let circle = div()
            .relative()
            .flex()
            .items_center()
            .justify_center()
            .size(px(size))
            .child(outline_layer(Corners::FULL, Outline::new(color, RING_WIDTH)))
            .child(dot);
        let target = rb::STATE_LAYER_SIZE;
        let mut el = div()
            .id(self.id.clone())
            .role(gpui::Role::RadioButton)
            .aria_toggled(if self.selected { gpui::Toggled::True } else { gpui::Toggled::False })
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .size(px(target))
            .child(circle);
        if let Some(label) = self.accessible_label {
            el = el.aria_label(label);
        }
        if !self.disabled {
            el = el.cursor_pointer();
            if let Some(f) = self.on_click {
                el = el.on_click(move |e, w, cx| f(e, w, cx));
            }
        }
        let surface = Surface {
            style,
            layer,
            corners: Corners::FULL,
            pressed: None,
            height: target,
            disabled: self.disabled,
            focus_ring: Some(ring),
            elevation: None,
            outline: None,
        };
        interactive(el, self.id, surface, window, cx)
    }
}
