//! Progress indicators: linear and circular, determinate or indeterminate, flat or wavy
//!
//! Spec: <https://m3.material.io/components/progress-indicators/specs>
//!
//! Both styles draw an active indicator, a track separated by a 4 dp gap, and on determinate
//! linear indicators a stop dot. Expressive (`M3e`) can make the active indicator wavy.
//! Baseline indeterminate motion follows [Flutter Material](https://github.com/flutter/flutter/blob/3.50.0/packages/flutter/lib/src/material/progress_indicator.dart)
//! Expressive indeterminate motion follows Compose `ProgressIndicator.kt`: the linear form runs two lines on
//! a 1750 ms cycle with emphasized-accelerate easing, the circular form sweeps between 10% and
//! 87% every 3 s with standard easing while rotating 1080 degrees per 6 s plus quarter steps

mod desktop;
mod style;

use std::f32::consts::{PI, TAU};
use std::time::Duration;

use gpui::{App, Bounds, ElementId, IntoElement, ParentElement, Pixels, RenderOnce, SharedString, Styled, Window, canvas, px};

use crate::core::motion::{TimedSpec, curve, settle};
use crate::core::theme::ActiveTheme;
use crate::core::tokens::{
    Easing, MotionKey, circular_progress_indicator as circ, linear_progress_indicator as lin, motion, progress_indicator as pi,
};
use crate::shared::geometry::{Pt, rect, stroke_polyline};
use crate::shared::interaction::child_id;
use crate::shared::tween::DualTrack;
use crate::shared::{clock, progress};

use style::*;

#[derive(IntoElement)]
pub struct LinearProgress {
    id: ElementId,
    value: Option<f32>,
    label: Option<SharedString>,
    wavy: bool,
}

impl LinearProgress {
    /// Indeterminate until [`LinearProgress::value`] is set
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self { id: id.into(), value: None, label: None, wavy: false }
    }

    pub fn value(mut self, value: f32) -> Self {
        self.value = progress::fraction(value);
        self
    }

    /// Name the task whose progress is being shown
    pub fn accessible_label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Wavy active indicator, expressive only
    pub fn wavy(mut self, wavy: bool) -> Self {
        self.wavy = wavy;
        self
    }
}

/// Fraction of a keyframe segment `[delay, delay + duration]` within a cycle, eased
fn segment(ms: f32, delay: f32, duration: f32, easing: Easing) -> f32 {
    easing.apply(((ms - delay) / duration).clamp(0.0, 1.0))
}

/// Head and tail of the two indeterminate lines, in track fractions, at `t`
pub fn linear_lines(t: Duration) -> [(f32, f32); 2] {
    let ms = (t.as_millis() % 1750) as f32;
    let e = motion::EASING_EMPHASIZED_ACCELERATE_CUBIC_BEZIER;
    [(segment(ms, 0.0, 1000.0, e), segment(ms, 250.0, 1000.0, e)), (segment(ms, 650.0, 850.0, e), segment(ms, 900.0, 850.0, e))]
}

/// A horizontal line from `x0` to `x1` at height `y`, wavy if `amp > 0`
fn line(x0: f32, x1: f32, y: f32, amp: f32, wavelength: f32, phase: f32) -> Vec<Pt> {
    if amp <= 0.0 {
        return vec![(x0, y), (x1, y)];
    }
    let steps = (((x1 - x0) / 2.0).ceil() as usize).max(2);
    (0..=steps)
        .map(|i| {
            let x = x0 + (x1 - x0) * i as f32 / steps as f32;
            (x, y + amp * ((x / wavelength) * TAU + phase).sin())
        })
        .collect()
}

/// Active indicator, track and stop dot colors
#[derive(Debug, Clone, Copy)]
struct Palette {
    active: gpui::Hsla,
    track: gpui::Hsla,
    stop: gpui::Hsla,
}

#[allow(clippy::too_many_arguments)]
fn paint_linear(
    bounds: Bounds<Pixels>,
    value: Option<f32>,
    wavy: bool,
    expressive: bool,
    t: Duration,
    colors: Palette,
    window: &mut Window,
) {
    let Palette { active, track, stop } = colors;
    let (x, y, w, h) = rect(bounds);
    let thick = lin::ACTIVE_THICKNESS;
    let cy = y + h / 2.0;
    let gap = lin::TRACK_ACTIVE_SPACE + thick;
    let (amp, wavelength) = if wavy {
        (lin::ACTIVE_WAVE_AMPLITUDE, if value.is_some() { lin::ACTIVE_WAVE_WAVELENGTH } else { lin::INDETERMINATE_ACTIVE_WAVE_WAVELENGTH })
    } else {
        (0.0, 1.0)
    };
    // The wave travels one wavelength per second
    let phase = -(t.as_secs_f32() % 1.0) * TAU;
    // Rounded caps are emulated by insetting by half the thickness
    let (l, r) = (x + thick / 2.0, x + w - thick / 2.0);
    let span = r - l;
    if span <= 0.0 {
        return;
    }
    let draw_track = |window: &mut Window, a: f32, b: f32| {
        if b - a > 0.5 {
            stroke_polyline(window, &[(a, cy), (b, cy)], thick, track);
        }
    };
    match value {
        Some(v) => {
            let end = l + span * v;
            if v > 0.0 {
                stroke_polyline(window, &line(l, end, cy, amp, wavelength, phase), thick, active);
            }
            draw_track(window, if v > 0.0 { end + gap } else { l }, r);
            let s = lin::STOP_SIZE / 2.0;
            let pts: Vec<Pt> = (0..16).map(|i| (r + s * (i as f32 / 16.0 * TAU).cos(), cy + s * (i as f32 / 16.0 * TAU).sin())).collect();
            crate::shared::geometry::fill_polygon(window, &pts, stop);
        }
        None => {
            let lines = if expressive { linear_lines(t) } else { desktop::linear_lines(t) };
            let mut cursor = l;
            for (head, tail) in lines.iter().rev() {
                // Line two trails line one, so draw from the left: line two first, then line one
                let (a, b) = (l + span * tail, l + span * head);
                if b - a > 0.5 {
                    draw_track(window, cursor, a - gap);
                    stroke_polyline(window, &line(a, b, cy, amp, wavelength, phase), thick, active);
                    cursor = b + gap;
                }
            }
            draw_track(window, cursor, r);
        }
    }
}

impl RenderOnce for LinearProgress {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let style = cx.theme().style;
        let expressive = style.is_expressive();
        let wavy = self.wavy && expressive;
        let colors = {
            let theme = cx.theme();
            Palette {
                active: theme.color(pi::ACTIVE_INDICATOR_COLOR),
                track: theme.color(pi::TRACK_COLOR),
                stop: theme.color(pi::STOP_COLOR),
            }
        };
        let value = self.value.map(|target| {
            let anim = window.use_keyed_state(child_id(&self.id, "value"), cx, |_, _| DualTrack::at(target));
            let spec = TimedSpec::symmetric(VALUE_TRANSITION_MS, curve::FAST_OUT_SLOW_IN);
            if anim.update(cx, |a, cx| a.advance(style, target, MotionKey::DefaultSpatial, settle::PROGRESS, spec, cx)) {
                window.request_animation_frame();
            }
            anim.read(cx).value().clamp(0.0, 1.0)
        });
        let has_wave = wavy && value.is_none_or(|v| v > 0.001);
        let (t, animated) =
            if value.is_none() || has_wave { clock::looping(&self.id, LINEAR_STILL, window, cx) } else { (Duration::ZERO, false) };
        let height = if wavy { lin::LARGE_HEIGHT } else { lin::HEIGHT };
        progress::indicator(self.id, self.value, self.label).w_full().h(px(height)).child(
            canvas(
                |_, _, _| {},
                move |bounds, _, window, _| {
                    paint_linear(bounds, value, wavy, expressive, t, colors, window);
                    if animated {
                        window.request_animation_frame();
                    }
                },
            )
            .size_full(),
        )
    }
}

#[derive(IntoElement)]
pub struct CircularProgress {
    id: ElementId,
    value: Option<f32>,
    label: Option<SharedString>,
    wavy: bool,
    size: Option<f32>,
}

impl CircularProgress {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self { id: id.into(), value: None, label: None, wavy: false, size: None }
    }

    pub fn value(mut self, value: f32) -> Self {
        self.value = progress::fraction(value);
        self
    }

    pub fn accessible_label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Wavy active indicator, expressive only
    pub fn wavy(mut self, wavy: bool) -> Self {
        self.wavy = wavy;
        self
    }

    /// Override the indicator diameter in dp (for compact containers such as `RefreshIndicator`)
    pub fn size(mut self, size: f32) -> Self {
        self.size = Some(size.max(8.0));
        self
    }
}

/// Start angle and sweep (radians, clockwise from 12 o'clock) of the indeterminate arc at `t`
pub fn circular_arc(t: Duration) -> (f32, f32) {
    let ms = (t.as_millis() % 6000) as f32;
    let global = ms / 6000.0 * 1080.0;
    // Four quarter turns, each eased over 300 ms at the start of a 1500 ms slot
    let slot = (ms / 1500.0).floor();
    let within = ms - slot * 1500.0;
    let extra = 90.0 * slot + 90.0 * motion::EASING_EMPHASIZED_DECELERATE_CUBIC_BEZIER.apply((within / 300.0).min(1.0));
    let std = motion::EASING_STANDARD_CUBIC_BEZIER;
    let sweep = if ms < 3000.0 { 0.1 + (0.87 - 0.1) * std.apply(ms / 3000.0) } else { 0.87 + (0.1 - 0.87) * ((ms - 3000.0) / 3000.0) };
    ((global + extra).to_radians(), sweep * TAU)
}

fn arc(c: Pt, radius: f32, start: f32, sweep: f32, amp: f32, waves: f32, phase: f32) -> Vec<Pt> {
    let steps = ((sweep.abs() * radius / 2.0).ceil() as usize).max(2);
    (0..=steps)
        .map(|i| {
            let a = start + sweep * i as f32 / steps as f32;
            let r = radius + amp * (a * waves + phase).sin();
            // Angle zero is 12 o'clock, positive is clockwise on screen
            (c.0 + r * (a - PI / 2.0).cos(), c.1 + r * (a - PI / 2.0).sin())
        })
        .collect()
}

impl RenderOnce for CircularProgress {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let style = cx.theme().style;
        let expressive = style.is_expressive();
        let wavy = self.wavy && expressive;
        let (active, track) = {
            let theme = cx.theme();
            (theme.color(pi::ACTIVE_INDICATOR_COLOR), theme.color(pi::TRACK_COLOR))
        };
        let value = self.value.map(|target| {
            let anim = window.use_keyed_state(child_id(&self.id, "value"), cx, |_, _| DualTrack::at(target));
            let spec = TimedSpec::symmetric(VALUE_TRANSITION_MS, curve::FAST_OUT_SLOW_IN);
            if anim.update(cx, |a, cx| a.advance(style, target, MotionKey::DefaultSpatial, settle::PROGRESS, spec, cx)) {
                window.request_animation_frame();
            }
            anim.read(cx).value().clamp(0.0, 1.0)
        });
        let has_wave = wavy && value.is_none_or(|v| v > 0.001);
        let (t, animated) = if value.is_none() || has_wave {
            clock::looping(&self.id, if expressive { CIRCULAR_STILL } else { DESKTOP_CIRCULAR_STILL }, window, cx)
        } else {
            (Duration::ZERO, false)
        };
        let custom_size = self.size;
        let size = custom_size.unwrap_or(if wavy { circ::LARGE_SIZE } else { circ::SIZE });
        progress::indicator(self.id, self.value, self.label).flex_none().size(px(size)).child(
            canvas(
                |_, _, _| {},
                move |bounds, _, window, _| {
                    let c = bounds.center();
                    let c = (f32::from(c.x), f32::from(c.y));
                    let thick = custom_size
                        .map_or(circ::ACTIVE_THICKNESS, |s| (circ::ACTIVE_THICKNESS * (s / circ::SIZE)).clamp(2.0, circ::ACTIVE_THICKNESS));
                    let amp = if wavy { circ::ACTIVE_WAVE_AMPLITUDE } else { 0.0 };
                    let radius = custom_size.unwrap_or(circ::SIZE) / 2.0 - thick / 2.0;
                    let waves = (TAU * radius / circ::ACTIVE_WAVE_WAVELENGTH).round();
                    let gap = (circ::TRACK_ACTIVE_SPACE + thick) / radius;
                    let (start, sweep) = match value {
                        Some(v) => (0.0, v * TAU),
                        None if expressive => circular_arc(t),
                        None => desktop::circular_arc(t),
                    };
                    // Wave travels one wavelength per second clockwise, matching `LinearProgress`
                    let phase = -(t.as_secs_f32() % 1.0) * TAU;
                    if sweep > 0.001 {
                        stroke_polyline(window, &arc(c, radius, start, sweep, amp, waves, phase), thick, active);
                    }
                    let rest = TAU - sweep - 2.0 * gap;
                    if rest > 0.01 {
                        let from = if sweep > 0.001 { start + sweep + gap } else { start };
                        stroke_polyline(window, &arc(c, radius, from, if sweep > 0.001 { rest } else { TAU }, 0.0, 0.0, 0.0), thick, track);
                    }
                    if animated {
                        window.request_animation_frame();
                    }
                },
            )
            .size_full(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn indeterminate_cycles_repeat() {
        assert_eq!(linear_lines(Duration::from_millis(100)), linear_lines(Duration::from_millis(1850)));
        let [(h, t), _] = linear_lines(Duration::from_millis(1000));
        assert!(h >= t);
        let (_, sweep) = circular_arc(Duration::ZERO);
        assert!((sweep - 0.1 * TAU).abs() < 1e-3);
        let (_, sweep) = circular_arc(Duration::from_millis(3000));
        assert!((sweep - 0.87 * TAU).abs() < 1e-2);
    }

    #[test]
    fn wavy_circular_arc_advances_with_phase() {
        let a = arc((24.0, 24.0), 18.0, 0.0, PI, 1.6, 8.0, 0.0);
        let b = arc((24.0, 24.0), 18.0, 0.0, PI, 1.6, 8.0, -PI / 2.0);
        assert_ne!(a[0], b[0]);
    }
}
