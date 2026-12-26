//! Smooth scrolling with Flutter-aligned desktop scrollbars for GPUI overflow containers
//!
//! GPUI's built-in `.overflow_y_scroll()` / `.overflow_x_scroll()` applies each scroll wheel delta
//! in a single frame, which makes notched mouse wheels jump abruptly and draws no scrollbar.
//! [`SmoothScroll`] intercepts bubble-phase scroll events inside a tracked `ScrollHandle`:
//! discrete mouse wheel clicks glide smoothly on a critically-damped spring (preserving velocity
//! across rapid consecutive ticks with zero overshoot), continuous trackpad pixel deltas track 1:1
//! with zero latency, and boundary scrolls bubble cleanly to enclosing scroll containers.
//!
//! Desktop scrollbar behavior follows Flutter `Scrollbar` (`scrollbar.dart`):
//! - Hovering the track smoothly widens the thumb from 6 dp to 10 dp
//! - Dragging the thumb scrolls 1:1 across the full range; clicking the track jumps by one viewport
//! - In `Auto` visibility mode, the thumb appears on scroll or track hover and fades out after
//!   600 ms of inactivity, requesting zero frames while resting

use std::time::Duration;

use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, App, Bounds, Corners as GCorners, DispatchPhase, ElementId, InteractiveElement, IntoElement, MouseButton, MouseDownEvent,
    MouseMoveEvent, MouseUpEvent, ParentElement, Pixels, RenderOnce, ScrollDelta, ScrollEvent, ScrollHandle, SpringConfig,
    StatefulInteractiveElement, Styled, Task, Window, canvas, div, point, px, quad, size, transparent_black,
};

use super::interaction::child_id;
use super::spring::SteppedSpring;
use super::tween::DualTrack;
use crate::core::motion::{TimedSpec, curve, settle};
use crate::core::theme::ActiveTheme;
use crate::core::tokens::{ColorRole, MotionKey, motion};

/// Pixels scrolled per line on discrete `ScrollDelta::Lines` events (3 lines -> 120 dp per detent)
const LINE_PIXELS: f32 = 40.0;
/// Pixel delta threshold above which a single Wayland event is a notched mouse wheel detent (45 dp)
const DETENT_PIXELS: f32 = 28.0;
/// Multiplier for Wayland notched wheel pulses (`45 dp * 2.0 = 90 dp`) for comfortable page travel
const DETENT_BOOST: f32 = 2.0;
/// Critically-damped spring (`damping_ratio = 1.0`, stiffness `240.0`): silky ~180 ms glide, no overshoot
const STIFFNESS: f32 = 240.0;

/// Flutter desktop scrollbar dimensions and fade timing
const THUMB_THICKNESS_REST: f32 = 6.0;
const THUMB_THICKNESS_HOVER: f32 = 10.0;
const TRACK_HIT_WIDTH: f32 = 16.0;
const TRACK_MARGIN: f32 = 3.0;
const THUMB_MIN_LENGTH: f32 = 32.0;
const FADE_IDLE_MS: u64 = 600;
const OPACITY_REST: f32 = 0.38;
const OPACITY_HOVER: f32 = 0.56;
const OPACITY_DRAG: f32 = 0.74;

fn scroll_spring() -> SpringConfig {
    SpringConfig::new(STIFFNESS, 2.0 * STIFFNESS.sqrt(), 1.0)
}

/// Axis of a [`SmoothScroll`] container
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ScrollAxis {
    #[default]
    Vertical,
    Horizontal,
}

/// When the desktop scrollbar thumb is shown
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ScrollbarVisibility {
    /// Appear on scroll or track hover and fade out after inactivity (Flutter desktop default)
    #[default]
    Auto,
    /// Always visible whenever content overflows
    Always,
    /// Never draw a scrollbar
    Hidden,
}

struct SmoothState {
    handle: ScrollHandle,
    pos: SteppedSpring,
    target: f32,
    animating: bool,
    /// Whether the scrollbar was recently active (scrolling) in `Auto` mode
    recently_scrolled: bool,
    track_hovered: bool,
    dragging: Option<(f32, f32)>, // (pointer start along axis, scroll offset start)
    visibility: DualTrack,
    thickness: DualTrack,
    fade_task: Option<Task<()>>,
}

/// Convert one `ScrollEvent` along `axis` into `(delta_pixels, should_animate)`
pub fn wheel_delta_axis(delta: ScrollDelta, axis: ScrollAxis) -> (f32, bool) {
    match delta {
        ScrollDelta::Lines(p) => {
            let v = match axis {
                ScrollAxis::Vertical => p.y,
                ScrollAxis::Horizontal => {
                    if p.x != 0.0 {
                        p.x
                    } else {
                        p.y
                    }
                }
            };
            if v.is_finite() && v != 0.0 { (v * LINE_PIXELS, true) } else { (0.0, false) }
        }
        ScrollDelta::Pixels(p) => {
            let d = match axis {
                ScrollAxis::Vertical => f32::from(p.y),
                ScrollAxis::Horizontal => {
                    let dx = f32::from(p.x);
                    if dx != 0.0 { dx } else { f32::from(p.y) }
                }
            };
            if !d.is_finite() || d == 0.0 {
                (0.0, false)
            } else if d.abs() >= DETENT_PIXELS {
                (d * DETENT_BOOST, true)
            } else {
                (d, false)
            }
        }
    }
}

/// Convert one vertical `ScrollEvent` into `(delta_y_pixels, should_animate)`
pub fn wheel_delta(delta: ScrollDelta) -> (f32, bool) {
    wheel_delta_axis(delta, ScrollAxis::Vertical)
}

/// Compute thumb `(start, length)` along a track of `track_len` for viewport `viewport`, max scroll `max_scroll` and current scroll magnitude `scroll_mag`
pub fn thumb_metrics(track_len: f32, viewport: f32, max_scroll: f32, scroll_mag: f32) -> Option<(f32, f32)> {
    if max_scroll <= 0.5 || track_len <= THUMB_MIN_LENGTH || viewport <= 0.0 {
        return None;
    }
    let content = viewport + max_scroll;
    let length = ((viewport / content) * track_len).clamp(THUMB_MIN_LENGTH, track_len);
    let travel = (track_len - length).max(0.0);
    let frac = (scroll_mag / max_scroll).clamp(0.0, 1.0);
    Some((travel * frac, length))
}

/// A scrollable container with smooth mouse-wheel gliding, 1:1 trackpad tracking and a Flutter-aligned desktop scrollbar
#[derive(IntoElement)]
pub struct SmoothScroll {
    id: ElementId,
    axis: ScrollAxis,
    handle: Option<ScrollHandle>,
    scrollbar: ScrollbarVisibility,
    children: Vec<AnyElement>,
}

impl SmoothScroll {
    pub fn vertical(id: impl Into<ElementId>) -> Self {
        Self { id: id.into(), axis: ScrollAxis::Vertical, handle: None, scrollbar: ScrollbarVisibility::Auto, children: Vec::new() }
    }

    pub fn horizontal(id: impl Into<ElementId>) -> Self {
        Self { id: id.into(), axis: ScrollAxis::Horizontal, handle: None, scrollbar: ScrollbarVisibility::Auto, children: Vec::new() }
    }

    /// Use an external `ScrollHandle` so callers (e.g. `TopAppBar::scroll_handle`) can inspect or jump offsets
    pub fn handle(mut self, handle: ScrollHandle) -> Self {
        self.handle = Some(handle);
        self
    }

    /// Control desktop scrollbar visibility (`Auto`, `Always`, `Hidden`)
    pub fn scrollbar(mut self, visibility: ScrollbarVisibility) -> Self {
        self.scrollbar = visibility;
        self
    }
}

impl ParentElement for SmoothScroll {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

fn axis_offset(handle: &ScrollHandle, axis: ScrollAxis) -> (f32, f32, f32) {
    let bounds = handle.bounds();
    match axis {
        ScrollAxis::Vertical => {
            let max = f32::from(handle.max_offset().y).max(0.0);
            let cur = f32::from(handle.offset().y).clamp(-max, 0.0);
            (cur, max, f32::from(bounds.size.height))
        }
        ScrollAxis::Horizontal => {
            let max = f32::from(handle.max_offset().x).max(0.0);
            let cur = f32::from(handle.offset().x).clamp(-max, 0.0);
            (cur, max, f32::from(bounds.size.width))
        }
    }
}

fn set_axis_offset(handle: &ScrollHandle, axis: ScrollAxis, value: f32) {
    let cur = handle.offset();
    match axis {
        ScrollAxis::Vertical => handle.set_offset(point(cur.x, px(value))),
        ScrollAxis::Horizontal => handle.set_offset(point(px(value), cur.y)),
    }
}

fn arm_fade_timer(state: &gpui::Entity<SmoothState>, window: &mut Window, cx: &mut App) {
    let st = state.clone();
    let task = window.spawn(cx, async move |cx| {
        cx.background_executor().timer(Duration::from_millis(FADE_IDLE_MS)).await;
        cx.update(|window, cx| {
            st.update(cx, |s, cx| {
                s.recently_scrolled = false;
                s.fade_task = None;
                cx.notify();
            });
            window.refresh();
        })
        .ok();
    });
    state.update(cx, |s, _| s.fade_task = Some(task));
}

impl RenderOnce for SmoothScroll {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let axis = self.axis;
        let visibility_mode = self.scrollbar;
        let external = self.handle;
        let initial_vis = if visibility_mode == ScrollbarVisibility::Always { 1.0 } else { 0.0 };
        let state = window.use_keyed_state(child_id(&self.id, "smooth-scroll"), cx, |_, _| SmoothState {
            handle: external.clone().unwrap_or_default(),
            pos: SteppedSpring::at(0.0),
            target: 0.0,
            animating: false,
            recently_scrolled: false,
            track_hovered: false,
            dragging: None,
            visibility: DualTrack::at(initial_vis),
            thickness: DualTrack::at(THUMB_THICKNESS_REST),
            fade_task: None,
        });
        if let Some(h) = external {
            state.update(cx, |s, _| s.handle = h);
        }
        let now = cx.background_executor().now();
        let reduce = cx.reduce_motion();
        let style = cx.theme().style;
        let fade_spec = TimedSpec::asymmetric(motion::DURATION_SHORT2, motion::DURATION_MEDIUM2, curve::EASE_OUT, curve::EASE_IN);
        let thick_spec = TimedSpec::symmetric(motion::DURATION_SHORT3, curve::FAST_OUT_SLOW_IN);

        let (handle, moving, vis, thick, hovered, dragging) = state.update(cx, |s, cx| {
            let (actual, max_scroll, _) = axis_offset(&s.handle, axis);
            let mut moving = false;
            if !s.animating {
                s.pos = SteppedSpring::at(actual);
                s.target = actual;
            } else {
                s.target = s.target.clamp(-max_scroll, 0.0);
                let step_moving = if reduce {
                    s.pos = SteppedSpring::at(s.target);
                    false
                } else {
                    s.pos.step(scroll_spring(), s.target, settle::PIXELS, now)
                };
                let next = s.pos.position().clamp(-max_scroll, 0.0);
                set_axis_offset(&s.handle, axis, next);
                if !step_moving {
                    s.animating = false;
                }
                moving |= step_moving;
            }
            let overflows = max_scroll > 0.5;
            let show = match visibility_mode {
                ScrollbarVisibility::Hidden => false,
                ScrollbarVisibility::Always => overflows,
                ScrollbarVisibility::Auto => overflows && (s.recently_scrolled || s.track_hovered || s.dragging.is_some()),
            };
            moving |= s.visibility.advance(style, if show { 1.0 } else { 0.0 }, MotionKey::FastEffects, settle::FADE, fade_spec, cx);
            let thick_target = if s.track_hovered || s.dragging.is_some() { THUMB_THICKNESS_HOVER } else { THUMB_THICKNESS_REST };
            moving |= s.thickness.advance(style, thick_target, MotionKey::FastSpatial, settle::PIXELS, thick_spec, cx);
            (
                s.handle.clone(),
                moving,
                s.visibility.value().clamp(0.0, 1.0),
                s.thickness.value().clamp(THUMB_THICKNESS_REST, THUMB_THICKNESS_HOVER),
                s.track_hovered,
                s.dragging.is_some(),
            )
        });
        if moving {
            window.request_animation_frame();
        }

        let st = state.clone();
        let inner = div()
            .id(child_id(&self.id, "content"))
            .map(|el| match axis {
                ScrollAxis::Vertical => el.w_full().min_h_full(),
                ScrollAxis::Horizontal => el.h_full().min_w_full(),
            })
            .on_scroll(move |e: &ScrollEvent, window, cx| {
                let (delta, animate) = wheel_delta_axis(e.delta, axis);
                if delta == 0.0 {
                    return;
                }
                let reduce = cx.reduce_motion();
                let handled = st.update(cx, |s, cx| {
                    let (actual, max_scroll, _) = axis_offset(&s.handle, axis);
                    if max_scroll <= 0.5 {
                        return false;
                    }
                    let base = if s.animating { s.target } else { actual };
                    let next_target = (base + delta).clamp(-max_scroll, 0.0);
                    if (next_target - base).abs() < 0.01 && (actual - next_target).abs() < 0.01 {
                        return false;
                    }
                    s.target = next_target;
                    s.recently_scrolled = true;
                    if animate && !reduce {
                        if !s.animating {
                            s.pos = SteppedSpring::at(actual);
                        }
                        s.animating = true;
                    } else {
                        s.animating = false;
                        s.pos = SteppedSpring::at(next_target);
                        set_axis_offset(&s.handle, axis, next_target);
                    }
                    cx.notify();
                    true
                });
                if handled {
                    if visibility_mode == ScrollbarVisibility::Auto {
                        arm_fade_timer(&st, window, cx);
                    }
                    window.refresh();
                    cx.stop_propagation();
                }
            })
            .children(self.children);

        let scroller = div()
            .id(self.id.clone())
            .size_full()
            .min_h_0()
            .min_w_0()
            .map(|el| match axis {
                ScrollAxis::Vertical => el.overflow_y_scroll(),
                ScrollAxis::Horizontal => el.overflow_x_scroll(),
            })
            .track_scroll(&handle)
            .child(inner);

        if visibility_mode == ScrollbarVisibility::Hidden {
            return scroller.into_any_element();
        }

        let thumb_color = cx.theme().color(ColorRole::OnSurfaceVariant).opacity(
            vis * if dragging {
                OPACITY_DRAG
            } else if hovered {
                OPACITY_HOVER
            } else {
                OPACITY_REST
            },
        );
        let track_state = state.clone();
        let hover_state = state.clone();
        let bar_canvas = canvas(
            |_, _, _| {},
            move |bounds: Bounds<Pixels>, _, window, cx| {
                let (actual, max_scroll, viewport) = axis_offset(&track_state.read(cx).handle, axis);
                let track_len = match axis {
                    ScrollAxis::Vertical => (f32::from(bounds.size.height) - 2.0 * TRACK_MARGIN).max(0.0),
                    ScrollAxis::Horizontal => (f32::from(bounds.size.width) - 2.0 * TRACK_MARGIN).max(0.0),
                };
                let Some((thumb_start, thumb_len)) = thumb_metrics(track_len, viewport, max_scroll, -actual) else {
                    return;
                };
                if thumb_color.a > 0.004 {
                    let thumb_bounds = match axis {
                        ScrollAxis::Vertical => Bounds::new(
                            point(
                                bounds.origin.x + bounds.size.width - px(TRACK_MARGIN + thick),
                                bounds.origin.y + px(TRACK_MARGIN + thumb_start),
                            ),
                            size(px(thick), px(thumb_len)),
                        ),
                        ScrollAxis::Horizontal => Bounds::new(
                            point(
                                bounds.origin.x + px(TRACK_MARGIN + thumb_start),
                                bounds.origin.y + bounds.size.height - px(TRACK_MARGIN + thick),
                            ),
                            size(px(thumb_len), px(thick)),
                        ),
                    };
                    let r = px(thick / 2.0);
                    window.paint_quad(quad(thumb_bounds, GCorners::all(r), thumb_color, px(0.0), transparent_black(), Default::default()));
                }
                // Handle track press (thumb drag or track page-jump)
                let down_st = track_state.clone();
                let travel = (track_len - thumb_len).max(1.0);
                window.on_mouse_event(move |e: &MouseDownEvent, phase, window, cx| {
                    if phase != DispatchPhase::Bubble || e.button != MouseButton::Left || !bounds.contains(&e.position) {
                        return;
                    }
                    let local = match axis {
                        ScrollAxis::Vertical => f32::from(e.position.y - bounds.origin.y) - TRACK_MARGIN,
                        ScrollAxis::Horizontal => f32::from(e.position.x - bounds.origin.x) - TRACK_MARGIN,
                    };
                    let hit_thumb = local >= thumb_start && local <= thumb_start + thumb_len;
                    let ptr_axis = match axis {
                        ScrollAxis::Vertical => f32::from(e.position.y),
                        ScrollAxis::Horizontal => f32::from(e.position.x),
                    };
                    down_st.update(cx, |s, cx| {
                        let (cur, max_s, vp) = axis_offset(&s.handle, axis);
                        s.animating = false;
                        s.recently_scrolled = true;
                        if hit_thumb {
                            s.dragging = Some((ptr_axis, cur));
                        } else {
                            let step = if local < thumb_start { vp * 0.9 } else { -vp * 0.9 };
                            let next = (cur + step).clamp(-max_s, 0.0);
                            s.pos = SteppedSpring::at(next);
                            s.target = next;
                            set_axis_offset(&s.handle, axis, next);
                        }
                        cx.notify();
                    });
                    if visibility_mode == ScrollbarVisibility::Auto {
                        arm_fade_timer(&down_st, window, cx);
                    }
                    window.refresh();
                    cx.stop_propagation();
                });
                if dragging {
                    let mv_st = track_state.clone();
                    window.on_mouse_event(move |e: &MouseMoveEvent, phase, window, cx| {
                        if phase != DispatchPhase::Capture {
                            return;
                        }
                        let ptr_axis = match axis {
                            ScrollAxis::Vertical => f32::from(e.position.y),
                            ScrollAxis::Horizontal => f32::from(e.position.x),
                        };
                        let moved = mv_st.update(cx, |s, cx| {
                            if let Some((start_ptr, start_off)) = s.dragging {
                                let (_, max_s, _) = axis_offset(&s.handle, axis);
                                let delta = (ptr_axis - start_ptr) / travel * max_s;
                                let next = (start_off - delta).clamp(-max_s, 0.0);
                                s.pos = SteppedSpring::at(next);
                                s.target = next;
                                set_axis_offset(&s.handle, axis, next);
                                cx.notify();
                                true
                            } else {
                                false
                            }
                        });
                        if moved {
                            window.refresh();
                        }
                    });
                    let up_st = track_state.clone();
                    window.on_mouse_event(move |e: &MouseUpEvent, phase, window, cx| {
                        if phase != DispatchPhase::Capture || e.button != MouseButton::Left {
                            return;
                        }
                        let ended = up_st.update(cx, |s, cx| {
                            if s.dragging.take().is_some() {
                                cx.notify();
                                true
                            } else {
                                false
                            }
                        });
                        if ended {
                            if visibility_mode == ScrollbarVisibility::Auto {
                                arm_fade_timer(&up_st, window, cx);
                            }
                            window.refresh();
                        }
                    });
                }
            },
        )
        .size_full();

        let track = div()
            .id(child_id(&self.id, "scrollbar"))
            .absolute()
            .map(|el| match axis {
                ScrollAxis::Vertical => el.top_0().bottom_0().right_0().w(px(TRACK_HIT_WIDTH)),
                ScrollAxis::Horizontal => el.left_0().right_0().bottom_0().h(px(TRACK_HIT_WIDTH)),
            })
            .on_hover(move |h, window, cx| {
                let changed = hover_state.update(cx, |s, cx| {
                    if s.track_hovered != *h {
                        s.track_hovered = *h;
                        cx.notify();
                        true
                    } else {
                        false
                    }
                });
                if changed {
                    if !*h && visibility_mode == ScrollbarVisibility::Auto {
                        arm_fade_timer(&hover_state, window, cx);
                    }
                    window.refresh();
                }
            })
            .child(bar_canvas);

        div().relative().size_full().min_h_0().min_w_0().child(scroller).child(track).into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wheel_delta_animates_notched_wheels_and_tracks_fine_touchpads() {
        assert_eq!(wheel_delta(ScrollDelta::Lines(point(0.0, -3.0))), (-120.0, true));
        assert_eq!(wheel_delta(ScrollDelta::Pixels(point(px(0.0), px(-45.0)))), (-90.0, true));
        assert_eq!(wheel_delta(ScrollDelta::Pixels(point(px(0.0), px(-10.0)))), (-10.0, false));
        assert_eq!(wheel_delta_axis(ScrollDelta::Lines(point(-2.0, 0.0)), ScrollAxis::Horizontal), (-80.0, true));
    }

    #[test]
    fn thumb_metrics_clamps_minimum_and_tracks_scroll_position() {
        assert!(thumb_metrics(400.0, 400.0, 0.0, 0.0).is_none());
        let (top, len) = thumb_metrics(400.0, 400.0, 400.0, 0.0).unwrap();
        assert!((top - 0.0).abs() < 1e-3 && (len - 200.0).abs() < 1e-3);
        let (bottom, len2) = thumb_metrics(400.0, 400.0, 400.0, 400.0).unwrap();
        assert!((bottom - 200.0).abs() < 1e-3 && (len2 - 200.0).abs() < 1e-3);
        // Huge content clamps thumb to THUMB_MIN_LENGTH
        let (_, tiny) = thumb_metrics(400.0, 400.0, 50_000.0, 0.0).unwrap();
        assert_eq!(tiny, THUMB_MIN_LENGTH);
    }
}
