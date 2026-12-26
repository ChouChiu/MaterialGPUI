//! Bottom sheets: standard and modal, with a drag handle
//!
//! Spec: <https://m3.material.io/components/bottom-sheets/specs>
//!
//! A sheet is at most 640 dp wide, centred, on the low surface container with extra large top
//! corners and level 1 elevation. Its optional drag handle is a 32 by 4 dp on surface variant
//! pill centred in a 48 dp tall target at the top. A standard sheet sits in the layout where the
//! app puts it, at the bottom of its container. A modal sheet rises from the window bottom over a
//! scrim with Flutter BottomSheet timing, closes on a click on the scrim or Escape, and can be
//! dragged down by its handle: let go past a quarter of its height and it dismisses, otherwise
//! it springs back
//! <https://github.com/flutter/flutter/blob/stable/packages/flutter/lib/src/material/bottom_sheet.dart>

mod style;

use std::rc::Rc;
use std::time::Instant;

use gpui::{
    AnyElement, App, ClickEvent, DispatchPhase, ElementId, InteractiveElement, IntoElement, MouseButton, MouseMoveEvent, MouseUpEvent,
    ParentElement, RenderOnce, Role, SharedString, StatefulInteractiveElement, Styled, Window, canvas, div, px,
};

use crate::core::motion::{TimedSpec, curve, settle};
use crate::core::theme::ActiveTheme;
use crate::core::tokens::{MotionKey, motion, scrim, sheet_bottom as tk};
use crate::shared::elevation::shadows;
use crate::shared::interaction::{ClickHandler, child_id};
use crate::shared::overlay;
use crate::shared::presence::style_presence;
use crate::shared::tween::DualTrack;

pub use style::*;

#[derive(IntoElement)]
pub struct BottomSheet {
    id: ElementId,
    modal: Option<bool>,
    handle: bool,
    accessible_label: Option<SharedString>,
    content: Vec<AnyElement>,
    on_dismiss: Option<ClickHandler>,
}

impl BottomSheet {
    pub fn standard(id: impl Into<ElementId>) -> Self {
        Self { id: id.into(), modal: None, handle: true, accessible_label: None, content: Vec::new(), on_dismiss: None }
    }

    /// A sheet over a scrim, shown while `open`
    pub fn modal(id: impl Into<ElementId>, open: bool) -> Self {
        Self { modal: Some(open), ..Self::standard(id) }
    }

    pub fn drag_handle(mut self, handle: bool) -> Self {
        self.handle = handle;
        self
    }

    /// Screen-reader label for the sheet container
    pub fn accessible_label(mut self, label: impl Into<SharedString>) -> Self {
        self.accessible_label = Some(label.into());
        self
    }

    /// Called on a click on the scrim, on Escape and when dragged away
    pub fn on_dismiss(mut self, f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_dismiss = Some(Rc::new(f));
        self
    }
}

impl gpui::ParentElement for BottomSheet {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.content.extend(elements);
    }
}

/// Whether a drag of `offset` dp on a sheet `height` dp tall dismisses it
pub fn drag_dismisses(offset: f32, height: f32) -> bool {
    offset > height * DISMISS_FRACTION
}

/// Whether a drag release dismisses the sheet by distance or downward fling velocity
pub fn drag_release_dismisses(offset: f32, velocity_dp_per_sec: f32, height: f32) -> bool {
    drag_dismisses(offset, height) || (offset > 0.0 && velocity_dp_per_sec >= MIN_FLING_VELOCITY)
}

/// Drag offset of a modal sheet, where the drag started, velocity tracking, and whether it was let go to dismiss
#[derive(Default)]
struct Drag {
    offset: DualTrack,
    from: Option<f32>,
    last_sample: Option<(Instant, f32)>,
    velocity: f32,
    away: bool,
}

impl RenderOnce for BottomSheet {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme().clone();
        let modal = self.modal;
        let drag = window.use_keyed_state(child_id(&self.id, "drag"), cx, |_, _| Drag::default());
        let tracker = overlay::tracker(&child_id(&self.id, "sheet"), window, cx);

        let mut sheet = div()
            .id(child_id(&self.id, "sheet"))
            .role(Role::Dialog)
            .aria_label(self.accessible_label.unwrap_or_else(|| "Bottom sheet".into()))
            .relative()
            .occlude()
            .flex()
            .flex_col()
            .w_full()
            .max_w(px(max_width(f32::from(window.viewport_size().width))))
            .bg(theme.color(tk::DOCKED_CONTAINER_COLOR))
            .rounded_t(px(tk::DOCKED_CONTAINER_SHAPE.corners().top_start))
            .shadow(shadows(tk::DOCKED_MODAL_CONTAINER_ELEVATION, theme.colors.shadow))
            .child(overlay::probe(&tracker, cx));
        if self.handle {
            let mut handle =
                div().id(child_id(&self.id, "handle")).flex().items_center().justify_center().w_full().h(px(HANDLE_TARGET)).child(
                    div()
                        .w(px(tk::DOCKED_DRAG_HANDLE_WIDTH))
                        .h(px(tk::DOCKED_DRAG_HANDLE_HEIGHT))
                        .rounded_full()
                        .bg(theme.color(tk::DOCKED_DRAG_HANDLE_COLOR)),
                );
            if modal.is_some() {
                let start = drag.clone();
                handle = handle.cursor_grab().on_mouse_down(MouseButton::Left, move |e, window, cx| {
                    let now = cx.background_executor().now();
                    start.update(cx, |d, cx| {
                        let y = f32::from(e.position.y);
                        d.from = Some(y - d.offset.value());
                        d.last_sample = Some((now, y));
                        d.velocity = 0.0;
                        d.away = false;
                        cx.notify();
                    });
                    window.refresh();
                });
            }
            sheet = sheet.child(handle);
        }
        sheet = sheet.children(self.content);

        let Some(open) = modal else { return div().flex().justify_center().w_full().child(sheet).into_any_element() };
        let timed =
            TimedSpec::asymmetric(motion::DURATION_MEDIUM1, motion::DURATION_SHORT4, curve::LEGACY_DECELERATE, curve::LEGACY_ACCELERATE);
        let progress = style_presence(&self.id, open, MotionKey::DefaultSpatial, timed, window, cx);
        let focus = overlay::trap_focus(&self.id, progress.is_some(), window, cx);
        let Some(p) = progress else {
            drag.update(cx, |d, _| *d = Drag::default());
            return div().into_any_element();
        };
        let viewport = window.viewport_size();
        let height = overlay::bounds(&tracker, cx).map_or(f32::from(viewport.height), |b| f32::from(b.size.height));
        let snap_spec = TimedSpec::symmetric(motion::DURATION_SHORT4, curve::LEGACY_DECELERATE);
        let (offset, dragging, moving) = drag.update(cx, |d, cx| {
            let moving =
                d.from.is_none() && !d.away && d.offset.advance(theme.style, 0.0, MotionKey::DefaultSpatial, settle::PIXELS, snap_spec, cx);
            (d.offset.value(), d.from.is_some(), moving)
        });
        if moving {
            window.request_animation_frame();
        }
        let dismiss = self.on_dismiss.filter(|_| open);
        let sheet = sheet.max_h(px(f32::from(viewport.height) - top_margin(f32::from(viewport.width))));
        let sheet = overlay::focus_scope(sheet, &focus, dismiss.clone());
        let drag_fade = if height > 0.0 { (1.0 - offset / height).clamp(0.0, 1.0) } else { 1.0 };
        let fade = p.clamp(0.0, 1.0) * drag_fade;
        let shift = height * (1.0 - p.min(1.0)) + offset;
        let mut place = div().absolute().left_0().right_0().bottom(px(-shift)).flex().justify_center().child(sheet);
        if dragging {
            let (mv, up, dismiss) = (drag.clone(), drag.clone(), dismiss.clone());
            place = place.child(
                canvas(
                    |_, _, _| {},
                    move |_, _, window, _| {
                        let mv = mv.clone();
                        window.on_mouse_event(move |e: &MouseMoveEvent, phase, window, cx| {
                            if phase == DispatchPhase::Bubble {
                                let now = cx.background_executor().now();
                                let moved = mv.update(cx, |d, cx| {
                                    if let Some(from) = d.from {
                                        let y = f32::from(e.position.y);
                                        if let Some((prev_t, prev_y)) = d.last_sample {
                                            let dt = now.saturating_duration_since(prev_t).as_secs_f32();
                                            if dt > 1e-4 {
                                                d.velocity = (y - prev_y) / dt;
                                            }
                                        }
                                        d.last_sample = Some((now, y));
                                        d.offset.snap((y - from).max(0.0));
                                        cx.notify();
                                        return true;
                                    }
                                    false
                                });
                                if moved {
                                    window.refresh();
                                }
                            }
                        });
                        let (up, dismiss) = (up.clone(), dismiss.clone());
                        window.on_mouse_event(move |e: &MouseUpEvent, phase, window, cx| {
                            if phase != DispatchPhase::Capture || e.button != MouseButton::Left {
                                return;
                            }
                            let away = up.update(cx, |d, cx| {
                                d.from = None;
                                d.last_sample = None;
                                // A sheet let go short of the threshold springs back to rest
                                let away = drag_release_dismisses(d.offset.value(), d.velocity, height);
                                d.away = away;
                                cx.notify();
                                away
                            });
                            window.refresh();
                            if away && let Some(f) = &dismiss {
                                f(&ClickEvent::default(), window, cx)
                            }
                        });
                    },
                )
                .absolute()
                .size_0(),
            );
        }
        let mut catcher = div().id(child_id(&self.id, "scrim")).absolute().top_0().left_0().size_full();
        if let Some(f) = dismiss {
            catcher = catcher.on_click(move |e, w, cx| f(e, w, cx));
        }
        let scrim_color = theme.color(scrim::CONTAINER_COLOR).opacity(scrim::CONTAINER_OPACITY * fade);
        overlay::modal(child_id(&self.id, "layer"), Some(scrim_color), [catcher.into_any_element(), place.into_any_element()], window)
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_quarter_of_the_height_dismisses() {
        assert!(!drag_dismisses(90.0, 400.0));
        assert!(drag_dismisses(110.0, 400.0));
    }
}
