//! Sliders: standard, centered and range, with stops, a value indicator, sizes and orientation
//!
//! Spec: <https://m3.material.io/components/sliders/specs>
//! Each thumb exposes its own keyboard focus and accessible value and actions
//!
//! The track is split by a 4 dp handle with 6 dp of space on either side; outer track corners
//! follow the size's shape and the corners next to the handle are 2 dp. While dragged or focused
//! the handle narrows to 2 dp. Stops are 4 dp dots, and a track without stops still shows one at
//! its far end. Baseline (`Md3`) has the extra small size only; M3 Expressive adds S, M, L and XL
//! from the spec's size table, vertical orientation and an inset icon from M up.
//!
//! The generated stop indicator tokens name secondary container for both tracks, but the spec's
//! color table gives on secondary container on the inactive track and on primary on the active
//! one, which is what Compose draws; the spec table is followed here.
//!
//! Tracks and handles are painted in one canvas so both orientations share the geometry. Values
//! change by dragging, clicking the track, or with the arrow, Home and End keys while focused
//! Desktop thumb overlays follow <https://api.flutter.dev/flutter/material/RoundSliderOverlayShape-class.html>

mod style;

use std::cell::Cell;
use std::rc::Rc;

use gpui::{
    App, Bounds, Corners as GCorners, DispatchPhase, ElementId, FocusHandle, InteractiveElement, IntoElement, KeyDownEvent, MouseButton,
    MouseDownEvent, MouseMoveEvent, MouseUpEvent, ParentElement, Pixels, RenderOnce, SharedString, Styled, Window, canvas, div, point, px,
    quad, size, transparent_black,
};

use crate::core::motion::{TimedSpec, curve, settle};
use crate::core::theme::ActiveTheme;
use crate::core::tokens::{ColorRole, MotionKey, slider as tk, state_layer};
use crate::shared::icon::{Icon, IconName};
use crate::shared::interaction::child_id;
use crate::shared::overlay;
use crate::shared::text::Typeset;
use crate::shared::tween::DualTrack;
use gpui::StatefulInteractiveElement;

pub use style::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum SliderSize {
    #[default]
    ExtraSmall,
    Small,
    Medium,
    Large,
    ExtraLarge,
}

impl SliderSize {
    pub const ALL: [Self; 5] = [Self::ExtraSmall, Self::Small, Self::Medium, Self::Large, Self::ExtraLarge];

    /// Track height, handle height, track corner radius and inset icon size from the spec table
    pub const fn metrics(self) -> (f32, f32, f32, Option<f32>) {
        match self {
            Self::ExtraSmall => (tk::INACTIVE_TRACK_HEIGHT, tk::HANDLE_HEIGHT, 8.0, None),
            Self::Small => (24.0, 44.0, 8.0, None),
            Self::Medium => (40.0, 52.0, 12.0, Some(24.0)),
            Self::Large => (56.0, 68.0, 16.0, Some(24.0)),
            Self::ExtraLarge => (96.0, 108.0, 28.0, Some(32.0)),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum SliderKind {
    #[default]
    Standard,
    /// The active track runs from the middle of the range to the handle
    Centered,
    /// Two handles with the active track between them
    Range,
}

pub type ChangeHandler = Rc<dyn Fn(&[f32], &mut Window, &mut App)>;
pub type Formatter = Rc<dyn Fn(f32) -> SharedString>;

#[derive(IntoElement)]
pub struct Slider {
    id: ElementId,
    kind: SliderKind,
    accessible_label: Option<gpui::SharedString>,
    values: Vec<f32>,
    min: f32,
    max: f32,
    steps: Option<usize>,
    size: SliderSize,
    vertical: bool,
    length: f32,
    fill: bool,
    icon: Option<IconName>,
    value_indicator: bool,
    format: Option<Formatter>,
    disabled: bool,
    on_change: Option<ChangeHandler>,
}

impl Slider {
    fn with(id: impl Into<ElementId>, kind: SliderKind, values: Vec<f32>) -> Self {
        Self {
            id: id.into(),
            kind,
            accessible_label: None,
            values,
            min: 0.0,
            max: 1.0,
            steps: None,
            size: SliderSize::default(),
            vertical: false,
            length: 240.0,
            fill: false,
            icon: None,
            value_indicator: false,
            format: None,
            disabled: false,
            on_change: None,
        }
    }

    pub fn new(id: impl Into<ElementId>, value: f32) -> Self {
        Self::with(id, SliderKind::Standard, vec![value])
    }

    pub fn centered(id: impl Into<ElementId>, value: f32) -> Self {
        Self::with(id, SliderKind::Centered, vec![value])
    }

    pub fn range(id: impl Into<ElementId>, start: f32, end: f32) -> Self {
        Self::with(id, SliderKind::Range, vec![start.min(end), start.max(end)])
    }

    /// Name announced by assistive technology
    pub fn accessible_label(mut self, label: impl Into<SharedString>) -> Self {
        self.accessible_label = Some(label.into());
        self
    }

    /// Value range, `0..=1` by default
    ///
    /// Equal or reversed finite bounds fix the value at `min`; non-finite bounds use the default range
    pub fn bounds(mut self, min: f32, max: f32) -> Self {
        (self.min, self.max) = if min.is_finite() && max.is_finite() { (min, max.max(min)) } else { (0.0, 1.0) };
        self
    }

    /// Snap to `steps` equal intervals and show a stop at each
    pub fn steps(mut self, steps: usize) -> Self {
        self.steps = (steps > 0).then_some(steps);
        self
    }

    pub fn size(mut self, size: SliderSize) -> Self {
        self.size = size;
        self
    }

    pub fn vertical(mut self, vertical: bool) -> Self {
        self.vertical = vertical;
        self
    }

    /// Stretch a horizontal slider across its container, so it lines up with list rows and
    /// fields around it; the track takes the width laid out in the previous frame, `length`
    /// until the first layout
    pub fn fill(mut self, fill: bool) -> Self {
        self.fill = fill;
        self
    }

    /// Track length in dp, 240 by default
    pub fn length(mut self, length: f32) -> Self {
        self.length = length;
        self
    }

    /// Icon inside the start of the track, from the medium size up
    pub fn icon(mut self, icon: impl Into<IconName>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    /// Show the value above the handle while it is dragged or focused
    pub fn value_indicator(mut self, show: bool) -> Self {
        self.value_indicator = show;
        self
    }

    pub fn format(mut self, f: impl Fn(f32) -> SharedString + 'static) -> Self {
        self.format = Some(Rc::new(f));
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Called with the new values, one for standard and centered sliders, two for range sliders
    pub fn on_change(mut self, f: impl Fn(&[f32], &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(f));
        self
    }
}

/// Fraction of the range for a value
pub fn fraction(value: f32, min: f32, max: f32) -> f32 {
    let span = f64::from(max) - f64::from(min);
    if span <= 0.0 || !span.is_finite() || value.is_nan() {
        return 0.0;
    }
    ((f64::from(value) - f64::from(min)) / span).clamp(0.0, 1.0) as f32
}

/// Value for a fraction, snapped to the nearest step when there are steps
pub fn value_at(fraction: f32, min: f32, max: f32, steps: Option<usize>) -> f32 {
    if max <= min {
        return min;
    }
    let f = if fraction.is_nan() { 0.0 } else { f64::from(fraction).clamp(0.0, 1.0) };
    let f = match steps {
        Some(n) if n > 0 => (f * n as f64).round() / n as f64,
        _ => f,
    };
    if f == 1.0 { max } else { (f64::from(min) + f * (f64::from(max) - f64::from(min))) as f32 }
}

/// One axis-aligned piece of the slider along its main axis
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Segment {
    pub start: f32,
    pub end: f32,
    pub active: bool,
    /// Whether each end is the outer end of the track (rounded to the track shape) or next to a handle
    pub outer: (bool, bool),
}

/// Track segments and handle centres for handle fractions `f` on a track `len` long
pub fn layout(kind: SliderKind, f: &[f32], len: f32, handle: f32) -> (Vec<Segment>, Vec<f32>) {
    let gap = tk::ACTIVE_HANDLE_LEADING_SPACE;
    let travel = len - handle;
    let centres: Vec<f32> = f.iter().map(|f| handle / 2.0 + f * travel).collect();
    let cut = |c: f32| (c - handle / 2.0 - gap, c + handle / 2.0 + gap);
    let mut segs = Vec::new();
    let mut push = |start: f32, end: f32, active: bool, outer: (bool, bool)| {
        if end - start > 0.5 {
            segs.push(Segment { start, end, active, outer });
        }
    };
    match kind {
        SliderKind::Standard => {
            let (a, b) = cut(centres[0]);
            push(0.0, a, true, (true, false));
            push(b, len, false, (false, true));
        }
        SliderKind::Centered => {
            let mid = len / 2.0;
            let (a, b) = cut(centres[0]);
            if centres[0] >= mid {
                push(0.0, mid.min(a), false, (true, false));
                push(mid, a, true, (false, false));
                push(b, len, false, (false, true));
            } else {
                push(0.0, a, false, (true, false));
                push(b, mid, true, (false, false));
                push(mid.max(b), len, false, (false, true));
            }
        }
        SliderKind::Range => {
            let (a0, b0) = cut(centres[0]);
            let (a1, b1) = cut(centres[1]);
            push(0.0, a0, false, (true, false));
            push(b0, a1, true, (false, false));
            push(b1, len, false, (false, true));
        }
    }
    (segs, centres)
}

/// Which handle is held, and the focus handle for keyboard input
struct SliderState {
    focus: [FocusHandle; 2],
    dragging: Option<usize>,
    /// Handle last moved, which the keyboard moves next
    current: usize,
    /// Width the element was laid out at, for sliders that fill their container
    measured: Rc<Cell<f32>>,
    hovered: Option<usize>,
    overlay: DualTrack,
    indicator: DualTrack,
}

fn change_thumb(values: &[f32], index: usize, value: f32, handler: Option<&ChangeHandler>, window: &mut Window, cx: &mut App) {
    let Some(handler) = handler else { return };
    let mut next = values.to_vec();
    next[index] = match (values, index) {
        ([_, upper], 0) => value.min(*upper),
        ([lower, _], 1) => value.max(*lower),
        _ => value,
    };
    if next != values {
        handler(&next, window, cx);
    }
}

impl RenderOnce for Slider {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let state = window.use_keyed_state(child_id(&self.id, "slider"), cx, |_, cx| SliderState {
            focus: std::array::from_fn(|_| cx.focus_handle().tab_stop(true)),
            dragging: None,
            current: 0,
            measured: Rc::new(Cell::new(0.0)),
            hovered: None,
            overlay: DualTrack::at(0.0),
            indicator: DualTrack::at(0.0),
        });
        if self.disabled {
            state.update(cx, |s, _| {
                s.dragging = None;
                s.hovered = None;
            });
        }
        let theme = cx.theme().clone();
        let expressive = theme.style.is_expressive();
        let slider_size = if expressive { self.size } else { SliderSize::ExtraSmall };
        let vertical = self.vertical && expressive;
        let (track_h, handle_h, radius, icon_size) = slider_size.metrics();
        let col = colors(&theme, self.disabled);
        let (min, max, steps, kind) = (self.min, self.max, self.steps, self.kind);
        let values: Vec<f32> = self.values.iter().map(|v| if v.is_nan() { min } else { v.clamp(min, max) }).collect();
        let f: Vec<f32> = values.iter().map(|v| fraction(*v, min, max)).collect();
        let (dragging, focus) = {
            let s = state.read(cx);
            (s.dragging, s.focus.clone())
        };
        let focused_thumb = (!self.disabled)
            .then(|| focus.iter().take(values.len()).position(|handle| crate::shared::interaction::shows_focus(handle, window)))
            .flatten();
        let focused = focused_thumb.is_some();
        let narrow = dragging.is_some() || focused;
        let handle_w = if narrow { tk::PRESSED_HANDLE_WIDTH } else { tk::HANDLE_WIDTH };
        let fill = self.fill && !vertical;
        let measured = state.read(cx).measured.clone();
        let len = (if fill && measured.get() > 0.0 { measured.get() } else { self.length }).max(tk::HANDLE_WIDTH);
        let cross = handle_h.max(track_h);
        let disabled = self.disabled;
        let hover = state.read(cx).hovered;
        let overlay_target = if disabled {
            0.0
        } else if dragging.is_some() || focused {
            state_layer::FOCUS_OPACITY
        } else if hover.is_some() {
            state_layer::HOVER_OPACITY
        } else {
            0.0
        };
        let overlay_spec = TimedSpec::symmetric(OVERLAY_MS, curve::FAST_OUT_SLOW_IN);
        let indicator_target = if self.value_indicator && (dragging.is_some() || focused) && !self.disabled { 1.0 } else { 0.0 };
        let moving = state.update(cx, |s, cx| {
            s.overlay.advance(theme.style, overlay_target, MotionKey::FastEffects, settle::STATE_LAYER, overlay_spec, cx)
                | s.indicator.advance(theme.style, indicator_target, MotionKey::FastEffects, settle::FADE, overlay_spec, cx)
        });
        if moving {
            window.request_animation_frame();
        }
        let overlay_alpha = state.read(cx).overlay.value().max(0.0);
        let indicator_alpha = state.read(cx).indicator.value().clamp(0.0, 1.0);
        let overlay_index = dragging.or(focused_thumb).or(hover).unwrap_or(state.read(cx).current).min(values.len() - 1);

        let (segments, centres) = layout(kind, &f, len, tk::HANDLE_WIDTH);
        let stops: Vec<f32> = match steps {
            Some(n) => (0..=n).map(|i| i as f32 / n as f32).collect(),
            None => vec![1.0],
        };
        let on_change = self.on_change.clone();
        let paint_state = state.clone();
        let (centres_paint, values_paint) = (centres.clone(), values.clone());
        let painter = canvas(
            move |bounds, window, _| (!disabled).then(|| window.insert_hitbox(bounds, gpui::HitboxBehavior::Normal)),
            move |bounds: Bounds<Pixels>, hitbox, window, _| {
                if fill {
                    let w = f32::from(bounds.size.width);
                    if (w - measured.get()).abs() > 0.5 {
                        // Lay out again at the new width; this frame still paints the old track
                        measured.set(w);
                        window.refresh();
                    }
                }
                let (centres, values) = (&centres_paint, &values_paint);
                let origin = bounds.origin;
                // Main axis runs left to right, or bottom to top when vertical
                let place = |m0: f32, m1: f32, c0: f32, c1: f32| -> Bounds<Pixels> {
                    if vertical {
                        Bounds::new(point(origin.x + px(c0), origin.y + px(len - m1)), size(px(c1 - c0), px(m1 - m0)))
                    } else {
                        Bounds::new(point(origin.x + px(m0), origin.y + px(c0)), size(px(m1 - m0), px(c1 - c0)))
                    }
                };
                let (t0, t1) = ((cross - track_h) / 2.0, (cross + track_h) / 2.0);
                if overlay_alpha > settle::STATE_LAYER {
                    let c = centres[overlay_index];
                    let (b, r) = if expressive {
                        let hw = handle_w / 2.0 + EXPRESSIVE_HALO_PAD;
                        let hh = handle_h / 2.0 + EXPRESSIVE_HALO_PAD;
                        (place(c - hw, c + hw, cross / 2.0 - hh, cross / 2.0 + hh), hw)
                    } else {
                        let r = OVERLAY_RADIUS;
                        (place(c - r, c + r, cross / 2.0 - r, cross / 2.0 + r), r)
                    };
                    window.paint_quad(quad(
                        b,
                        GCorners::all(px(r)),
                        col.handle.opacity(overlay_alpha),
                        px(0.0),
                        transparent_black(),
                        Default::default(),
                    ));
                }
                for s in &segments {
                    let r0 = if s.outer.0 { radius } else { INSIDE_CORNER };
                    let r1 = if s.outer.1 { radius } else { INSIDE_CORNER };
                    // r0 is at the main-axis start: left, or bottom when vertical
                    let corners = if vertical {
                        GCorners { top_left: px(r1), top_right: px(r1), bottom_right: px(r0), bottom_left: px(r0) }
                    } else {
                        GCorners { top_left: px(r0), top_right: px(r1), bottom_right: px(r1), bottom_left: px(r0) }
                    };
                    let color = if s.active { col.active } else { col.inactive };
                    window.paint_quad(quad(
                        place(s.start, s.end, t0, t1),
                        corners,
                        color,
                        px(0.0),
                        transparent_black(),
                        Default::default(),
                    ));
                }
                // Stops, skipped where a handle and its gaps cover them
                let dot = tk::STOP_INDICATOR_SIZE;
                let inset = tk::STOP_INDICATOR_TRAILING_SPACE;
                for &sf in &stops {
                    let m = inset + dot / 2.0 + sf * (len - 2.0 * inset - dot);
                    let Some(seg) = segments.iter().find(|s| m - dot / 2.0 >= s.start && m + dot / 2.0 <= s.end) else { continue };
                    let color = if seg.active { col.stop_active } else { col.stop_inactive };
                    let c = cross / 2.0;
                    window.paint_quad(quad(
                        place(m - dot / 2.0, m + dot / 2.0, c - dot / 2.0, c + dot / 2.0),
                        GCorners::all(px(dot / 2.0)),
                        color,
                        px(0.0),
                        transparent_black(),
                        Default::default(),
                    ));
                }
                for &c in centres {
                    let (c0, c1) = ((cross - handle_h) / 2.0, (cross + handle_h) / 2.0);
                    window.paint_quad(quad(
                        place(c - handle_w / 2.0, c + handle_w / 2.0, c0, c1),
                        GCorners::all(px(handle_w / 2.0)),
                        col.handle,
                        px(0.0),
                        transparent_black(),
                        Default::default(),
                    ));
                }
                if disabled {
                    return;
                }
                let hitbox = hitbox.expect("enabled slider hitbox");
                let hovered_state = paint_state.clone();
                let hovered_hitbox = hitbox.clone();
                let hover_centres = centres.to_vec();
                window.on_mouse_event(move |e: &MouseMoveEvent, phase, window, cx| {
                    if phase != DispatchPhase::Capture {
                        return;
                    }
                    let m = if vertical { f32::from(origin.y) + len - f32::from(e.position.y) } else { f32::from(e.position.x - origin.x) };
                    let nearest = hover_centres.iter().enumerate().min_by(|(_, a), (_, b)| (*a - m).abs().total_cmp(&(*b - m).abs()));
                    let hovered =
                        nearest.filter(|(_, c)| hovered_hitbox.is_hovered(window) && (**c - m).abs() <= OVERLAY_RADIUS).map(|(i, _)| i);
                    if hovered_state.read(cx).hovered != hovered {
                        hovered_state.update(cx, |s, cx| {
                            s.hovered = hovered;
                            cx.notify();
                        });
                    }
                });
                let exit_state = paint_state.clone();
                window.on_mouse_event(move |_: &gpui::MouseExitEvent, phase, _, cx| {
                    if phase == DispatchPhase::Capture && exit_state.read(cx).hovered.is_some() {
                        exit_state.update(cx, |s, cx| {
                            s.hovered = None;
                            cx.notify();
                        });
                    }
                });
                // Pointer input: a press picks the nearest handle, then the drag follows anywhere in the window
                let travel = len - tk::HANDLE_WIDTH;
                let to_fraction = move |p: gpui::Point<Pixels>| {
                    let m = if vertical { f32::from(origin.y) + len - f32::from(p.y) } else { f32::from(p.x - origin.x) };
                    if travel > 0.0 { (m - tk::HANDLE_WIDTH / 2.0) / travel } else { 0.0 }
                };
                let emit = {
                    let values = values.to_vec();
                    let on_change = on_change.clone();
                    move |i: usize, frac: f32, window: &mut Window, cx: &mut App| {
                        change_thumb(&values, i, value_at(frac, min, max, steps), on_change.as_ref(), window, cx);
                    }
                };
                let (down_state, centres_down, emit_down) = (paint_state.clone(), centres.to_vec(), emit.clone());
                window.on_mouse_event(move |e: &MouseDownEvent, phase, window, cx| {
                    if phase != DispatchPhase::Bubble
                        || e.button != MouseButton::Left
                        || !hitbox.is_hovered(window)
                        || !bounds.contains(&e.position)
                    {
                        return;
                    }
                    let frac = to_fraction(e.position);
                    let at = frac * travel + tk::HANDLE_WIDTH / 2.0;
                    let i = (0..centres_down.len())
                        .min_by(|&a, &b| (centres_down[a] - at).abs().total_cmp(&(centres_down[b] - at).abs()))
                        .unwrap_or(0);
                    let focus = down_state.update(cx, |s, cx| {
                        s.dragging = Some(i);
                        s.current = i;
                        cx.notify();
                        s.focus[i].clone()
                    });
                    window.focus(&focus, cx);
                    emit_down(i, frac, window, cx);
                    cx.stop_propagation();
                });
                if let Some(i) = dragging {
                    let emit_move = emit.clone();
                    window.on_mouse_event(move |e: &MouseMoveEvent, phase, window, cx| {
                        if phase == DispatchPhase::Bubble && e.dragging() {
                            emit_move(i, to_fraction(e.position), window, cx);
                        }
                    });
                    let up_state = paint_state.clone();
                    window.on_mouse_event(move |e: &MouseUpEvent, phase, _, cx| {
                        if phase == DispatchPhase::Capture && e.button == MouseButton::Left {
                            up_state.update(cx, |s, cx| {
                                s.dragging = None;
                                cx.notify();
                            });
                        }
                    });
                }
            },
        )
        .absolute()
        .top_0()
        .left_0()
        .size_full();

        let (w, h) = if vertical { (cross, len) } else { (len, cross) };
        let el = div().id(self.id.clone()).relative().flex_none().h(px(h));
        let mut el = if fill { el.w_full() } else { el.w(px(w)) }.child(painter);
        let step = steps.map_or(0.01, |n| 1.0 / n as f32);
        if values.len() > 1 {
            el = el.role(gpui::Role::Group);
            if let Some(label) = self.accessible_label.clone() {
                el = el.aria_label(label);
            }
        }
        let thumb_values: Rc<[f32]> = values.clone().into();
        for (i, (focus, &value)) in focus.iter().zip(&values).enumerate() {
            let low = if i == 1 { values[0] } else { min };
            let high = if i == 0 { values.get(1).copied().unwrap_or(max) } else { max };
            let id = child_id(&self.id, format!("thumb-{i}"));
            let mut thumb = div()
                .id(id)
                .absolute()
                .size(px(SLIDER_THUMB_TARGET))
                .role(gpui::Role::Slider)
                .aria_numeric_value(f64::from(value))
                .aria_min_numeric_value(f64::from(low))
                .aria_max_numeric_value(f64::from(high))
                .aria_numeric_value_step((f64::from(max) - f64::from(min)) * f64::from(step))
                .aria_orientation(if vertical { gpui::Orientation::Vertical } else { gpui::Orientation::Horizontal });
            let centre = centres[i];
            let half = SLIDER_THUMB_TARGET / 2.0;
            thumb = if vertical {
                thumb.left(px(cross / 2.0 - half)).bottom(px(centre - half))
            } else {
                thumb.left(px(centre - half)).top(px(cross / 2.0 - half))
            };
            match (values.len(), &self.accessible_label, i) {
                (1, Some(label), _) => thumb = thumb.aria_label(label.clone()),
                (2, _, 0) => thumb = thumb.aria_label("Lower value"),
                (2, _, _) => thumb = thumb.aria_label("Upper value"),
                _ => {}
            }
            if window.is_a11y_active()
                && let Some(format) = &self.format
            {
                thumb = thumb.aria_value(format(value));
            }
            if self.disabled {
                thumb = crate::shared::interaction::a11y_disabled(thumb);
            } else {
                let all = thumb_values.clone();
                let handler = self.on_change.clone();
                let apply = move |v: f32, w: &mut Window, cx: &mut App| {
                    change_thumb(&all, i, value_at(v, min, max, steps), handler.as_ref(), w, cx);
                };
                let current = fraction(value, min, max);
                let on_key = apply.clone();
                thumb = thumb.track_focus(focus).on_key_down(move |e: &KeyDownEvent, w, cx| {
                    if e.keystroke.modifiers.modified() {
                        return;
                    }
                    let next = match e.keystroke.key.as_str() {
                        "right" | "up" => current + step,
                        "left" | "down" => current - step,
                        "home" => 0.0,
                        "end" => 1.0,
                        "pageup" => current + step * 10.0,
                        "pagedown" => current - step * 10.0,
                        _ => return,
                    };
                    cx.stop_propagation();
                    on_key(next, w, cx);
                });
                if self.on_change.is_some() {
                    let increment = apply.clone();
                    let decrement = apply.clone();
                    thumb = thumb
                        .on_a11y_action(gpui::AccessibleAction::Increment, move |_, w, cx| increment(current + step, w, cx))
                        .on_a11y_action(gpui::AccessibleAction::Decrement, move |_, w, cx| decrement(current - step, w, cx))
                        .on_a11y_action(gpui::AccessibleAction::SetValue, move |data, w, cx| {
                            if let Some(gpui::accesskit::ActionData::NumericValue(v)) = data
                                && v.is_finite()
                            {
                                apply(fraction(*v as f32, min, max), w, cx);
                            }
                        });
                }
            }
            el = el.child(thumb);
        }
        // Inset icon at the start of the active track, on medium and larger sizes
        if let (Some(icon), Some(sz)) = (self.icon.clone(), icon_size) {
            let first = centres[0];
            let room = first - tk::HANDLE_WIDTH / 2.0 - tk::ACTIVE_HANDLE_LEADING_SPACE;
            let on_active = kind == SliderKind::Standard && room >= sz + 2.0 * 8.0;
            let color = if self.disabled {
                if on_active { col.stop_active } else { col.stop_inactive }
            } else if on_active {
                theme.color(INSET_ICON_COLOR_ACTIVE)
            } else {
                theme.color(ColorRole::OnSecondaryContainer)
            };
            let start =
                if on_active { 8.0 } else { (first + tk::HANDLE_WIDTH / 2.0 + tk::ACTIVE_HANDLE_LEADING_SPACE + 8.0).min(len - sz - 8.0) };
            let icon = Icon::new(icon).size(sz).color(color);
            el = el.child(if vertical {
                div().absolute().left(px((cross - sz) / 2.0)).bottom(px(start)).child(icon)
            } else {
                div().absolute().top(px((cross - sz) / 2.0)).left(px(start)).child(icon)
            });
        }
        // Value indicator above the held or focused handle, animated with Flutter 100 ms curve / M3E spring
        if self.value_indicator && indicator_alpha > settle::FADE && !self.disabled {
            let i = dragging.or(focused_thumb).unwrap_or(state.read(cx).current).min(values.len() - 1);
            let label = match &self.format {
                Some(f) => f(values[i]),
                None => SharedString::from(format!("{}", values[i].round() as i64)),
            };
            let c = centres[i];
            let lift = (cross - handle_h) / 2.0 - VALUE_INDICATOR_SPACE - VALUE_INDICATOR_HEIGHT;
            let bubble = div()
                .absolute()
                .flex()
                .items_center()
                .justify_center()
                .min_w(px(VALUE_INDICATOR_WIDTH))
                .px(px(VALUE_INDICATOR_PADDING))
                .h(px(VALUE_INDICATOR_HEIGHT))
                .rounded_full()
                .bg(theme.color(tk::VALUE_INDICATOR_CONTAINER_COLOR))
                .text_color(theme.color(tk::VALUE_INDICATOR_LABEL_LABEL_TEXT_COLOR))
                .typeset(tk::VALUE_INDICATOR_LABEL_LABEL_TEXT_FONT, &theme.typography)
                .whitespace_nowrap()
                .opacity(indicator_alpha)
                .child(label);
            let bubble = if vertical {
                bubble.left(px(cross + VALUE_INDICATOR_SPACE)).bottom(px(c - VALUE_INDICATOR_HEIGHT / 2.0))
            } else {
                bubble.top(px(lift)).left(px(c - VALUE_INDICATOR_WIDTH / 2.0))
            };
            // Deferred so content painted after the slider cannot cover it
            el = el.child(gpui::deferred(bubble).priority(overlay::priority::TOOLTIP));
        }
        el
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_snap_to_steps() {
        assert_eq!(value_at(0.33, 0.0, 10.0, Some(10)), 3.0);
        assert_eq!(value_at(1.4, 0.0, 10.0, None), 10.0);
        assert_eq!(fraction(5.0, 0.0, 10.0), 0.5);
    }

    #[test]
    fn degenerate_and_wide_ranges_keep_slider_geometry_and_values_finite() {
        for upper in [100.0, 50.0] {
            let slider = Slider::new("fixed", 100.0).bounds(100.0, upper);
            let f = fraction(100.0, slider.min, slider.max);
            assert_eq!(f, 0.0);
            assert_eq!(value_at(0.9, slider.min, slider.max, Some(10)), 100.0);
            let (_, centres) = layout(SliderKind::Standard, &[f], 200.0, 4.0);
            assert_eq!(centres, vec![2.0]);
        }
        assert_eq!(fraction(0.0, -f32::MAX, f32::MAX), 0.5);
        assert_eq!(value_at(0.5, -f32::MAX, f32::MAX, None), 0.0);
        assert_eq!(value_at(1.0, -f32::MAX, 5.0, None), 5.0);
    }

    #[test]
    fn handle_splits_the_track_with_gaps() {
        let (segs, centres) = layout(SliderKind::Standard, &[0.5], 204.0, 4.0);
        assert_eq!(centres, vec![102.0]);
        assert_eq!(segs.len(), 2);
        assert_eq!((segs[0].end, segs[1].start), (102.0 - 2.0 - 6.0, 102.0 + 2.0 + 6.0));
        assert!(segs[0].active && !segs[1].active);
        let (segs, _) = layout(SliderKind::Range, &[0.25, 0.75], 204.0, 4.0);
        assert_eq!(segs.iter().filter(|s| s.active).count(), 1);
        let (segs, _) = layout(SliderKind::Centered, &[0.75], 204.0, 4.0);
        assert!(segs.iter().any(|s| s.active && s.start == 102.0));
    }

    #[test]
    fn disabled_inset_icon_contrasts_with_active_track() {
        let theme = crate::core::theme::Theme::default();
        let col = colors(&theme, true);
        assert_ne!(col.stop_active, col.active);
    }
}
