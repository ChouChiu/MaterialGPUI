//! Checkbox: unchecked, checked or indeterminate, with an error state
//!
//! Spec: <https://m3.material.io/components/checkbox/specs>
//!
//! Identical in both styles apart from the motion springs. The mark draws in along its path while
//! the container fill fades in over the outline, and both reverse when cleared

mod style;

use std::rc::Rc;

use gpui::{App, ClickEvent, ElementId, IntoElement, ParentElement, PathBuilder, RenderOnce, Styled, Window, canvas, div, prelude::*, px};

use crate::core::motion::{TimedSpec, curve, settle};
use crate::core::theme::ActiveTheme;
use crate::core::tokens::{ColorRole, Corners, MotionKey, checkbox as cb};
use crate::shared::geometry::to_point;
use crate::shared::interaction::{ClickHandler, Outline, Surface, child_id, interactive, outline_layer};
use crate::shared::tween::DualTrack;

use style::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum CheckState {
    #[default]
    Unchecked,
    Checked,
    Indeterminate,
}

#[derive(IntoElement)]
pub struct Checkbox {
    id: ElementId,
    accessible_label: Option<gpui::SharedString>,
    state: CheckState,
    error: bool,
    disabled: bool,
    on_click: Option<ClickHandler>,
}

impl Checkbox {
    pub fn new(id: impl Into<ElementId>, state: CheckState) -> Self {
        Self { id: id.into(), accessible_label: None, state, error: false, disabled: false, on_click: None }
    }

    pub fn checked(id: impl Into<ElementId>, checked: bool) -> Self {
        Self::new(id, if checked { CheckState::Checked } else { CheckState::Unchecked })
    }

    pub fn error(mut self, error: bool) -> Self {
        self.error = error;
        self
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

/// Check mark polyline inside the 18 dp box, and the indeterminate dash
const CHECK: [(f32, f32); 3] = [(3.5, 9.5), (7.5, 13.5), (14.5, 5.5)];
const DASH: [(f32, f32); 2] = [(4.0, 9.0), (14.0, 9.0)];

impl RenderOnce for Checkbox {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        // The mark keeps its last shape while it draws out, so a cleared dash does not turn into a check
        let last = window.use_keyed_state(child_id(&self.id, "mark"), cx, |_, _| CheckState::Checked);
        if self.state != CheckState::Unchecked {
            last.update(cx, |m, _| *m = self.state);
        }
        let dash = *last.read(cx) == CheckState::Indeterminate;
        let theme = cx.theme();
        let style = theme.style;
        let c = |r: ColorRole| theme.color(r);
        let selected = self.state != CheckState::Unchecked;
        // Both ends of the transition: the selected container and mark, and the unselected outline
        let (fill, mark, outline) = match (self.disabled, self.error) {
            (true, _) => (
                c(cb::SELECTED_DISABLED_CONTAINER_COLOR).opacity(cb::SELECTED_DISABLED_CONTAINER_OPACITY),
                c(cb::SELECTED_DISABLED_ICON_COLOR),
                c(cb::UNSELECTED_DISABLED_OUTLINE_COLOR).opacity(cb::UNSELECTED_DISABLED_CONTAINER_OPACITY),
            ),
            (false, true) => {
                (c(cb::SELECTED_ERROR_CONTAINER_COLOR), c(cb::SELECTED_ERROR_ICON_COLOR), c(cb::UNSELECTED_ERROR_OUTLINE_COLOR))
            }
            (false, false) => (c(cb::SELECTED_CONTAINER_COLOR), c(cb::SELECTED_ICON_COLOR), c(cb::UNSELECTED_OUTLINE_COLOR)),
        };
        let layer = if self.error {
            c(ColorRole::Error)
        } else if selected {
            c(cb::SELECTED_CONTAINER_COLOR)
        } else {
            c(ColorRole::OnSurface)
        };
        let ring = c(ColorRole::Secondary);
        let size = cb::CONTAINER_SIZE;
        let border = cb::UNSELECTED_OUTLINE_WIDTH;

        let progress_state =
            window.use_keyed_state(child_id(&self.id, "check"), cx, |_, _| DualTrack::at(if selected { 1.0 } else { 0.0 }));
        let spec = TimedSpec::symmetric(TOGGLE_MS, curve::FAST_OUT_SLOW_IN);
        let target_val = if selected { 1.0 } else { 0.0 };
        let moving = progress_state.update(cx, |p, cx| p.advance(style, target_val, MotionKey::FastEffects, settle::PROGRESS, spec, cx));
        if moving {
            window.request_animation_frame();
        }
        let v = progress_state.read(cx).value().clamp(0.0, 1.0);
        // Flutter `checkbox.dart`: fill completes over the first quarter, mark draws over the remainder
        let (fill_alpha, mark_t) = if style.is_expressive() { (v, v) } else { ((v * 4.0).min(1.0), ((v - 0.25) / 0.75).clamp(0.0, 1.0)) };

        let mark_canvas = canvas(
            |_, _, _| {},
            move |bounds, _, window, _| {
                if mark_t <= 0.001 {
                    return;
                }
                let o = bounds.origin;
                let at = |p: (f32, f32)| to_point((f32::from(o.x) + p.0, f32::from(o.y) + p.1));
                let pts: &[(f32, f32)] = if dash { &DASH } else { &CHECK };
                // Draw the polyline up to fraction `mark_t` of its length
                let lens: Vec<f32> = pts.windows(2).map(|w| ((w[1].0 - w[0].0).powi(2) + (w[1].1 - w[0].1).powi(2)).sqrt()).collect();
                let mut left = lens.iter().sum::<f32>() * mark_t;
                let mut path = PathBuilder::stroke(px(MARK_WIDTH));
                path.move_to(at(pts[0]));
                for (w, len) in pts.windows(2).zip(&lens) {
                    let f = (left / len).min(1.0);
                    path.line_to(at((w[0].0 + (w[1].0 - w[0].0) * f, w[0].1 + (w[1].1 - w[0].1) * f)));
                    left -= len;
                    if left <= 0.0 {
                        break;
                    }
                }
                if let Ok(path) = path.build() {
                    window.paint_path(path, mark);
                }
            },
        )
        .absolute()
        .top_0()
        .left_0()
        .size(px(size));

        // The outline is painted, not a layout border, and fades out as the fill fades in
        let shape = cb::CONTAINER_SHAPE;
        let boxed = div()
            .relative()
            .size(px(size))
            .rounded(px(shape.top_start))
            .bg(fill.opacity(fill_alpha))
            .child(outline_layer(shape, Outline::new(outline.opacity(1.0 - fill_alpha), border)))
            .child(mark_canvas);

        let target = cb::STATE_LAYER_SIZE;
        let mut el = div()
            .id(self.id.clone())
            .role(gpui::Role::CheckBox)
            .aria_toggled(match self.state {
                CheckState::Unchecked => gpui::Toggled::False,
                CheckState::Checked => gpui::Toggled::True,
                CheckState::Indeterminate => gpui::Toggled::Mixed,
            })
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .size(px(target))
            .child(boxed);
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
