//! Interactive surface: state layer, ripple, focus indicator and press shape morph
//!
//! Every clickable component wraps its container with [`interactive`], which owns the per-element
//! state through `Window::use_keyed_state`. Specs:
//! - <https://m3.material.io/foundations/interaction/states/state-layers>
//! - <https://m3.material.io/foundations/interaction/states/applying-states>
//! - <https://m3.material.io/foundations/designing/elevation> (focus indicator tokens)
//!
//! Desktop ripple behavior follows Flutter `InkRipple`: 75 ms fade in, a 1 second unconfirmed
//! expansion, accelerated on release to finish the remaining progress at a 225 ms rate, then
//! a 225 ms delay and 150 ms fade out from release. Cancelling fades out over 75 ms instead.
//! Radius and center share Flutter's ease curve, from 30% of the half-diagonal to that radius
//! plus 5 dp. Source: <https://github.com/flutter/flutter/blob/stable/packages/flutter/lib/src/material/ink_ripple.dart>
//! The ripple and state layer are drawn on top of the content. Ripple time comes
//! from the GPUI executor clock, the same clock springs use, so tests can drive it

use std::rc::Rc;
mod ripple;

use std::time::Instant;

use gpui::{
    AnyElement, App, Bounds, ClickEvent, Corners as GCorners, ElementId, FocusHandle, Hsla, InteractiveElement, IntoElement, MouseButton,
    ParentElement, Pixels, Stateful, Styled, Window, canvas, prelude::*, px, quad, transparent_black,
};

use self::ripple::{Ripple, RippleEnd, paint_ripples};
use super::elevation::{Elevation, shadows};
use super::feedback_clip;
use super::geometry::{fill_polygon, lerp_corners, rect, rounded_outline, rounded_rect, stroke_closed};
use super::spring::{SteppedSpring, frame};
use super::state::Interaction;
use super::tween::DualTrack;
use crate::core::motion::{TimedSpec, curve, settle};
use crate::core::style::DesignStyle;
use crate::core::tokens::{Corners, MotionKey, motion};

/// Focus indicator: 3 dp ring offset 2 dp outside the container, secondary color
pub const FOCUS_RING_THICKNESS: f32 = 3.0;
pub const FOCUS_RING_OFFSET: f32 = 2.0;

/// Click callback stored by component builders
pub type ClickHandler = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// Per-element interaction state
pub struct InteractionState {
    pub focus: FocusHandle,
    hovered: bool,
    pressed: bool,
    keyboard_pressed: bool,
    ripples: Vec<Ripple>,
    layer: LayerFade,
    morph: SteppedSpring,
    elevation: Option<DualTrack>,
}

#[derive(Default)]
struct LayerFade {
    value: f32,
    target: f32,
    start: Option<(Instant, f32, f32)>,
}

impl LayerFade {
    fn advance(&mut self, target: f32, now: Instant, duration_ms: f32, reduce: bool) -> bool {
        if reduce {
            *self = Self { value: target, target, start: None };
            return false;
        }
        if let Some((start, from, duration)) = self.start {
            let t = (now.saturating_duration_since(start).as_secs_f32() * 1000.0 / duration).min(1.0);
            self.value = from + (self.target - from) * t;
            if t >= 1.0 {
                self.value = self.target;
                self.start = None;
            }
        }
        if self.target != target {
            self.target = target;
            self.start = (self.value != target).then_some((now, self.value, duration_ms));
        }
        self.start.is_some()
    }
}

impl InteractionState {
    pub fn hovered(&self) -> bool {
        self.hovered
    }

    pub fn pressed(&self) -> bool {
        self.pressed || self.keyboard_pressed
    }

    fn release(&mut self, now: Instant) {
        self.finish(RippleEnd::Released(now));
    }

    fn cancel(&mut self, now: Instant) {
        self.finish(RippleEnd::Cancelled(now));
    }

    fn finish(&mut self, end: RippleEnd) {
        self.pressed = false;
        for r in self.ripples.iter_mut().filter(|r| r.end.is_none()) {
            r.end = Some(end);
        }
    }
}

/// Match GPUI focus-visible styling without changing which control owns focus
pub(crate) fn shows_focus(focus: &FocusHandle, window: &Window) -> bool {
    focus.is_focused(window) && window.last_input_was_keyboard()
}

/// GPUI 0.3.12 exposes the AccessKit node through this callback, but has no disabled builder
pub(crate) fn a11y_disabled<E: StatefulInteractiveElement>(element: E) -> E {
    element.a11y_synthetic_children(|tree| {
        let node = tree.parent_node();
        node.set_disabled();
        // The AT-SPI adapter bundled with GPUI still reports Enabled for these roles,
        // even when the AccessKit node is disabled. Keep their roles and expose a spoken hint
        #[cfg(target_os = "linux")]
        if matches!(node.role(), gpui::Role::Button | gpui::Role::MenuItem | gpui::Role::ListItem | gpui::Role::Tab) {
            let description = node.description().map_or_else(|| "Unavailable".to_owned(), |text| format!("{text} — unavailable"));
            node.set_description(description);
        }
    })
}

/// How a surface reacts to interaction
#[derive(Debug, Clone, Copy)]
pub struct Surface {
    pub style: DesignStyle,
    /// State layer and ripple color, normally the content color
    pub layer: Hsla,
    /// Resting corners
    pub corners: Corners,
    /// Corners while pressed, `None` to keep the resting shape
    pub pressed: Option<Corners>,
    /// Container height, used to resolve fully rounded corners on the element itself
    pub height: f32,
    pub disabled: bool,
    /// Focus indicator color, `None` to draw no ring
    pub focus_ring: Option<Hsla>,
    /// Shadow elevation per state, animated on the effects spring; `None` casts no shadow
    pub elevation: Option<Elevation>,
    /// Outline drawn along the surface's current shape, following the press morph
    pub outline: Option<Outline>,
}

/// A stroke along the inside edge of a shape
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Outline {
    pub color: Hsla,
    pub width: f32,
}

impl Outline {
    pub fn new(color: Hsla, width: f32) -> Self {
        Self { color, width }
    }
}

/// A layer covering its parent that strokes an outline with these corners
///
/// Thin quad borders look uneven on round shapes at fractional scale factors (see
/// `HANDOFF.md`), so outlines are painted as multisampled paths instead. The parent must be
/// `relative`, as every interactive surface is
pub fn outline_layer(corners: Corners, outline: Outline) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |b: Bounds<Pixels>, _, window, _| {
            if outline.color.a > 0.0 && outline.width > 0.0 {
                stroke_closed(window, &rounded_outline(b, outline.width, corners), outline.width, outline.color)
            }
        },
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
}

/// Round an element with resolved token corners
pub fn round<E: Styled>(el: E, c: Corners) -> E {
    el.rounded_tl(px(c.top_start)).rounded_tr(px(c.top_end)).rounded_br(px(c.bottom_end)).rounded_bl(px(c.bottom_start))
}

fn gpui_corners(c: Corners) -> GCorners<Pixels> {
    GCorners { top_left: px(c.top_start), top_right: px(c.top_end), bottom_right: px(c.bottom_end), bottom_left: px(c.bottom_start) }
}

/// Id of a child element derived from its parent's id, e.g. the n-th item of a menu
pub fn child_id(parent: &ElementId, key: impl Into<gpui::SharedString>) -> ElementId {
    ElementId::NamedChild(std::sync::Arc::new(parent.clone()), key.into())
}

/// Read the interaction state of the element with this id, creating it on first use
pub fn use_state(id: &ElementId, window: &mut Window, cx: &mut App) -> gpui::Entity<InteractionState> {
    window.use_keyed_state(id.clone(), cx, |_, cx| InteractionState {
        focus: cx.focus_handle().tab_stop(true),
        hovered: false,
        pressed: false,
        keyboard_pressed: false,
        ripples: Vec::new(),
        layer: LayerFade::default(),
        morph: SteppedSpring::at(0.0),
        elevation: None,
    })
}

/// Make `el` an interactive Material surface
///
/// `el` must already carry its container background, children and click handler; this adds
/// focus tracking, hover and press tracking, the press morph and the overlay painting
///
/// Feedback uses one state entity and adds a canvas only while it is visible. Hover and focus
/// fade with Flutter InkWell timing; shape and elevation follow their Material motion scheme
pub fn interactive(el: Stateful<gpui::Div>, id: ElementId, s: Surface, window: &mut Window, cx: &mut App) -> AnyElement {
    interactive_in(el, id, s, None, 0.0, window, cx)
}

/// Change sequential traversal without removing mouse or programmatic focus
pub(crate) fn tab_stop(id: &ElementId, included: bool, window: &mut Window, cx: &mut App) {
    let state = use_state(id, window, cx);
    if state.read(cx).focus.tab_stop != included {
        state.update(cx, |s, _| s.focus = s.focus.clone().tab_stop(included));
    }
}

/// A persistent state layer, for selected surfaces whose container color does not change
pub fn interactive_with_layer(
    el: Stateful<gpui::Div>,
    id: ElementId,
    s: Surface,
    layer: f32,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    interactive_in(el, id, s, None, layer, window, cx)
}

/// The part of an interactive element that shows its states, centered horizontally
///
/// Navigation destinations take input across the whole item while hover, focus and press
/// show on the active indicator that hugs the icon, as the navigation rail spec states
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Indicator {
    /// `None` spans the element's full width
    pub width: Option<f32>,
    pub height: f32,
    /// Distance from the element's top edge
    pub top: f32,
    /// Start edge of a moving indicator, `None` keeps it centered
    pub left: Option<f32>,
}

/// [`interactive`] for an element whose states show on `region` only; `s.corners` and
/// `s.height` describe the region's shape
pub fn interactive_indicator(
    el: Stateful<gpui::Div>,
    id: ElementId,
    s: Surface,
    region: Indicator,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    interactive_in(el, id, s, Some(region), 0.0, window, cx)
}

fn interactive_in(
    el: Stateful<gpui::Div>,
    id: ElementId,
    s: Surface,
    region: Option<Indicator>,
    minimum_layer: f32,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    // A region's corners belong to the region, the element itself keeps square corners
    let rest = s.corners.resolve(f32::INFINITY, s.height);
    let elevation = s.elevation.filter(|e| !e.is_flat());
    if s.disabled {
        let el = a11y_disabled(el);
        // A disabled surface must not resurrect a held press or ripple when re-enabled
        use_state(&id, window, cx).update(cx, |s, _| {
            s.hovered = false;
            s.pressed = false;
            s.keyboard_pressed = false;
            s.ripples.clear();
            s.layer = LayerFade::default();
            s.morph = SteppedSpring::at(0.0);
            s.elevation = None;
        });
        let el = match elevation {
            Some(e) => el.shadow(shadows(e.rest, e.color)),
            None => el,
        };
        let el = match s.outline {
            Some(o) => el.relative().child(outline_layer(s.corners, o)),
            None => el,
        };
        return if region.is_some() { el } else { round(el, rest) }.into_any_element();
    }
    let st = use_state(&id, window, cx);
    if st.read(cx).keyboard_pressed && !st.read(cx).focus.is_focused(window) {
        st.update(cx, |s, _| s.keyboard_pressed = false);
    }
    let (hovered, pressed, keyboard_pressed, focus, rippling) = {
        let st = st.read(cx);
        (st.hovered, st.pressed(), st.keyboard_pressed, st.focus.clone(), !st.ripples.is_empty())
    };
    let focused = shows_focus(&focus, window);
    // Pressed feedback is the ripple; the layer keeps showing hover or focus underneath it
    let layer_target = if keyboard_pressed || (pressed && cx.reduce_motion()) {
        Interaction::Pressed.layer_opacity()
    } else if focused {
        Interaction::Focused.layer_opacity()
    } else if hovered {
        Interaction::Hovered.layer_opacity()
    } else {
        0.0
    }
    .max(minimum_layer);
    let ring = s.focus_ring.filter(|_| focused);
    let pressed_corners = s.pressed.map(|p| p.resolve(f32::INFINITY, s.height));

    let (on_hover, on_down, on_up, on_up_out) = (st.clone(), st.clone(), st.clone(), st.clone());
    let (key_down, key_up) = (st.clone(), st.clone());
    let el = el
        .relative()
        .track_focus(&focus)
        .on_key_down(move |e, window, cx| {
            if e.is_held || !key_down.read(cx).focus.is_focused(window) {
                return;
            }
            let pressed = matches!(e.keystroke.key.as_str(), "enter" | "space") && !e.keystroke.modifiers.modified();
            key_down.update(cx, |s, cx| {
                s.keyboard_pressed = pressed;
                cx.notify();
            });
        })
        // Release before GPUI's keyboard click handler, which may stop propagation
        .capture_key_up(move |_, _, cx| {
            if key_up.read(cx).keyboard_pressed {
                key_up.update(cx, |s, cx| {
                    s.keyboard_pressed = false;
                    cx.notify();
                });
            }
        })
        .on_hover(move |h, _, cx| {
            on_hover.update(cx, |s, cx| {
                // GPUI reports hover=false on any MouseMove while its click is pending,
                // even if the pointer remains inside the target — actual exit is tracked below
                if s.pressed && !*h {
                    return;
                }
                s.hovered = *h;
                cx.notify();
            })
        })
        .on_mouse_down(MouseButton::Left, move |e, window, cx| {
            // Stopping the bubble phase also skips GPUI's default focus listener
            let focus = on_down.read(cx).focus.clone();
            window.focus(&focus, cx);
            on_down.update(cx, |s, cx| {
                s.pressed = true;
                if !cx.reduce_motion() {
                    s.ripples.push(Ripple { origin: e.position, start: cx.background_executor().now(), end: None });
                }
                cx.notify();
            });
            window.refresh();
            // The innermost Material target owns the gesture, as in Flutter's gesture arena
            cx.stop_propagation();
        })
        .on_mouse_up_out(MouseButton::Left, move |_, _, cx| {
            if !on_up_out.read(cx).pressed {
                return;
            }
            on_up_out.update(cx, |s, cx| {
                s.cancel(cx.background_executor().now());
                cx.notify();
            })
        })
        // Release in the capture phase: a click handler calling `stop_propagation` would otherwise
        // swallow the bubble-phase mouse up and leave the surface pressed
        .capture_any_mouse_up(move |e, _, cx| {
            if e.button == MouseButton::Left && on_up.read(cx).pressed {
                on_up.update(cx, |s, cx| {
                    s.release(cx.background_executor().now());
                    cx.notify();
                })
            }
        });

    let now = cx.background_executor().now();
    let reduce = cx.reduce_motion();
    let spatial = pressed_corners.map(|_| frame(s.style, MotionKey::FastSpatial, cx));
    let effects = elevation.filter(|e| e.rest != e.hovered || e.rest != e.pressed).map(|_| frame(s.style, MotionKey::FastEffects, cx));
    let elev_spec = TimedSpec::symmetric(motion::DURATION_SHORT4, curve::FAST_OUT_SLOW_IN);
    let (m, layer, elev, moving) = st.update(cx, |state, _| {
        // Flutter InkWell uses the same 50 ms fade for hover and focus
        let mut moving = state.layer.advance(layer_target, now, motion::DURATION_SHORT1, reduce);
        if let Some(frame) = spatial {
            moving |= state.morph.advance(&frame, f32::from(pressed), settle::PROGRESS);
        } else {
            state.morph = SteppedSpring::at(0.0);
        }
        let elev = elevation.map_or(0.0, |e| {
            let Some(frame) = effects else { return e.rest };
            let target = if pressed {
                e.pressed
            } else if hovered {
                e.hovered
            } else {
                e.rest
            };
            let anim = state.elevation.get_or_insert_with(|| DualTrack::at(target));
            moving |= anim.advance_frame(s.style, &frame, target, settle::FADE, elev_spec);
            anim.value()
        });
        (state.morph.position().clamp(0.0, 1.5), state.layer.value, elev, moving)
    });
    if moving {
        window.request_animation_frame();
    }

    let el = match (pressed_corners, region) {
        (_, Some(_)) => el,
        (Some(p), None) => round(el, lerp_corners(rest, p, m)),
        (None, None) => round(el, rest),
    };
    let el = match elevation {
        Some(e) => el.shadow(shadows(elev.max(0.0), e.color)),
        None => el,
    };
    let el = match s.outline {
        Some(o) => el.child(morph_outline(MorphCorners { rest: s.corners, pressed: s.pressed.unwrap_or(s.corners), t: m }, o)),
        None => el,
    };
    if layer > settle::STATE_LAYER || rippling || ring.is_some() || st.read(cx).pressed {
        el.child(overlay(st, s, m, layer, ring, region)).into_any_element()
    } else {
        el.into_any_element()
    }
}

/// Corners between rest and pressed at morph progress `t`, resolved against painted bounds
#[derive(Clone, Copy)]
struct MorphCorners {
    rest: Corners,
    pressed: Corners,
    t: f32,
}

fn morph_outline(c: MorphCorners, outline: Outline) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |b: Bounds<Pixels>, _, window, _| {
            let (_, _, w, h) = rect(b);
            let corners = lerp_corners(c.rest.resolve(w, h), c.pressed.resolve(w, h), c.t);
            stroke_closed(window, &rounded_outline(b, outline.width, corners), outline.width, outline.color)
        },
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
}

/// State layer, ripples and focus ring painted over the content
fn overlay(
    st: gpui::Entity<InteractionState>,
    s: Surface,
    morph: f32,
    layer: f32,
    ring: Option<Hsla>,
    region: Option<Indicator>,
) -> impl IntoElement {
    let pressed = s.pressed;
    canvas(
        |_, _, _| {},
        move |bounds: Bounds<Pixels>, _, window, cx| {
            if st.read(cx).pressed {
                let target = bounds.intersect(&window.content_mask().bounds);
                let moving = st.clone();
                window.on_mouse_event(move |event: &gpui::MouseMoveEvent, phase, _, cx| {
                    if phase == gpui::DispatchPhase::Capture && !target.contains(&event.position) && moving.read(cx).pressed {
                        moving.update(cx, |s, cx| {
                            s.hovered = false;
                            s.cancel(cx.background_executor().now());
                            cx.notify();
                        });
                    }
                });
                let exiting = st.clone();
                window.on_mouse_event(move |_: &gpui::MouseExitEvent, phase, _, cx| {
                    if phase == gpui::DispatchPhase::Capture && exiting.read(cx).pressed {
                        exiting.update(cx, |s, cx| {
                            s.hovered = false;
                            s.cancel(cx.background_executor().now());
                            cx.notify();
                        });
                    }
                });
            }
            let bounds = match region {
                Some(r) => {
                    let w = r.width.map_or(bounds.size.width, px);
                    Bounds::new(
                        gpui::point(bounds.origin.x + r.left.map_or((bounds.size.width - w) / 2.0, px), bounds.origin.y + px(r.top)),
                        gpui::size(w, px(r.height)),
                    )
                }
                None => bounds,
            };
            let (x, y, w, h) = rect(bounds);
            let corners = match pressed {
                Some(p) => lerp_corners(s.corners.resolve(w, h), p.resolve(w, h), morph),
                None => s.corners.resolve(w, h),
            }
            .resolve(w, h);
            if layer > settle::STATE_LAYER {
                if feedback_clip::active() {
                    fill_polygon(window, &feedback_clip::polygon(&rounded_rect(x, y, w, h, corners, 16)), s.layer.opacity(layer));
                } else {
                    window.paint_quad(quad(
                        bounds,
                        gpui_corners(corners),
                        s.layer.opacity(layer),
                        px(0.0),
                        transparent_black(),
                        Default::default(),
                    ));
                }
            }
            paint_ripples(&st, bounds, corners, s.layer, window, cx);
            if let Some(ring) = ring {
                let d = FOCUS_RING_OFFSET + FOCUS_RING_THICKNESS;
                let outer = Bounds::new(gpui::point(px(x - d), px(y - d)), gpui::size(px(w + 2.0 * d), px(h + 2.0 * d)));
                let grow = |r: f32| r + d;
                let oc = Corners::new(grow(corners.top_start), grow(corners.top_end), grow(corners.bottom_end), grow(corners.bottom_start));
                // Stroked as a path like outlines: a quad border on a round shape looks uneven at fractional scale factors
                stroke_closed(window, &rounded_outline(outer, FOCUS_RING_THICKNESS, oc), FOCUS_RING_THICKNESS, ring);
            }
        },
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
}
