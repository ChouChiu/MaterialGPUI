//! Enter and exit progress for surfaces that come and go: dialogs, sheets, drawers, snackbars
//!
//! A surface stays built while it animates out and is dropped once it has left. The progress
//! springs between 0 (gone) and 1 (shown); an underdamped spring may swing below 0 and back on
//! exit, so the surface is dropped the first time the progress reaches 0 while closing, and only
//! a new open brings it back. That is the FAB menu lesson in `HANDOFF.md`: visibility must not
//! follow a spring that rings

use std::time::Instant;

use gpui::{App, ElementId, Window};

use super::interaction::child_id;
use super::spring::{SteppedSpring, frame};
use crate::core::motion::{TimedSpec, settle};
use crate::core::theme::ActiveTheme;
use crate::core::tokens::MotionKey;

struct Presence {
    progress: SteppedSpring,
    shown: bool,
}

/// Progress of the surface with this id toward `open`, or `None` once it has fully left
pub fn presence(id: &ElementId, open: bool, key: MotionKey, window: &mut Window, cx: &mut App) -> Option<f32> {
    let state = window.use_keyed_state(child_id(id, "presence"), cx, |_, _| Presence { progress: SteppedSpring::at(0.0), shown: false });
    let frame = frame(cx.theme().style, key, cx);
    let (moving, out) = state.update(cx, |s, _| {
        if open {
            s.shown = true;
        }
        if !s.shown {
            return (false, None);
        }
        let moving = s.progress.advance(&frame, if open { 1.0 } else { 0.0 }, settle::PROGRESS);
        if !open && s.progress.position() <= 0.0 {
            s.shown = false;
            s.progress = SteppedSpring::at(0.0);
            return (false, None);
        }
        (moving, Some(s.progress.position()))
    });
    if moving {
        window.request_animation_frame();
    }
    out
}

/// Linear controller for effects with measured enter and exit durations. Keep the curve used at
/// the start of a trip until reaching an endpoint so reversing halfway never jumps
#[derive(Clone, Copy)]
pub(crate) struct Timeline {
    pub value: f32,
    pub entering: bool,
}

struct TimedPresence {
    value: f32,
    target: bool,
    entering: bool,
    last: Instant,
}

pub(crate) fn timed_presence(
    id: &ElementId,
    open: bool,
    enter_ms: f32,
    exit_ms: f32,
    window: &mut Window,
    cx: &mut App,
) -> Option<Timeline> {
    let now = cx.background_executor().now();
    let state = window.use_keyed_state(child_id(id, "timed-presence"), cx, |_, _| TimedPresence {
        value: 0.0,
        target: false,
        entering: false,
        last: now,
    });
    let reduce = cx.reduce_motion();
    let (timeline, moving) = state.update(cx, |s, _| {
        if !reduce {
            let dt = now.saturating_duration_since(s.last).as_secs_f32() * 1000.0;
            s.value = if s.target { (s.value + dt / enter_ms).min(1.0) } else { (s.value - dt / exit_ms).max(0.0) };
        }
        if s.target != open && (s.value == 0.0 || s.value == 1.0) {
            s.entering = open;
        }
        s.target = open;
        s.last = now;
        if reduce {
            s.value = if open { 1.0 } else { 0.0 };
            s.entering = open;
        }
        (
            (open || s.value > 0.0).then_some(Timeline { value: s.value, entering: s.entering }),
            if open { s.value < 1.0 } else { s.value > 0.0 },
        )
    });
    if moving {
        window.request_animation_frame();
    }
    timeline
}

/// Evaluate a [`TimedSpec`] against a [`Timeline`] sample
///
/// While exiting, `t.value` runs from `1.0` down to `0.0` (so elapsed exit fraction is
/// `1.0 - t.value`). Applying `exit_curve` to the elapsed exit fraction gives
/// `1.0 - exit_curve.apply(1.0 - t.value) == exit_curve.apply_flipped(t.value)`; when
/// `flip_exit` is set (matching Flutter `reverseCurve = curve.flipped`), the two flips cancel
/// and the curve evaluates directly as `exit_curve.apply(t.value)`.
fn eval_timed(timed: TimedSpec, t: Timeline) -> f32 {
    if t.entering {
        timed.enter_curve.apply(t.value)
    } else if timed.flip_exit {
        timed.exit_curve.apply(t.value)
    } else {
        timed.exit_curve.apply_flipped(t.value)
    }
}

/// Dual-track enter/exit presence: Flutter timed curve in `Md3`, M3 Expressive spring in `M3e`
///
/// Returns `None` once the surface has fully exited, with no bounce-back on close
pub fn style_presence(id: &ElementId, open: bool, key: MotionKey, timed: TimedSpec, window: &mut Window, cx: &mut App) -> Option<f32> {
    if cx.theme().style.is_expressive() {
        presence(id, open, key, window, cx)
    } else {
        timed_presence(id, open, timed.enter_ms, timed.exit_ms, window, cx).map(|t| eval_timed(timed, t))
    }
}

/// Same as [`style_presence`], except if `open` is already `true` on the very first frame it
/// starts settled at `1.0` instead of animating in on page load (for inline banners)
pub fn inline_presence(id: &ElementId, open: bool, key: MotionKey, timed: TimedSpec, window: &mut Window, cx: &mut App) -> Option<f32> {
    if cx.theme().style.is_expressive() {
        let state = window.use_keyed_state(child_id(id, "inline-presence"), cx, |_, _| Presence {
            progress: SteppedSpring::at(if open { 1.0 } else { 0.0 }),
            shown: open,
        });
        let frame = frame(cx.theme().style, key, cx);
        let (moving, out) = state.update(cx, |s, _| {
            if open {
                s.shown = true;
            }
            if !s.shown {
                return (false, None);
            }
            let moving = s.progress.advance(&frame, if open { 1.0 } else { 0.0 }, settle::PROGRESS);
            if !open && s.progress.position() <= 0.0 {
                s.shown = false;
                s.progress = SteppedSpring::at(0.0);
                return (false, None);
            }
            (moving, Some(s.progress.position()))
        });
        if moving {
            window.request_animation_frame();
        }
        out
    } else {
        let now = cx.background_executor().now();
        let state = window.use_keyed_state(child_id(id, "inline-timed-presence"), cx, |_, _| TimedPresence {
            value: if open { 1.0 } else { 0.0 },
            target: open,
            entering: open,
            last: now,
        });
        let reduce = cx.reduce_motion();
        let (timeline, moving) = state.update(cx, |s, _| {
            if !reduce {
                let dt = now.saturating_duration_since(s.last).as_secs_f32() * 1000.0;
                s.value = if s.target { (s.value + dt / timed.enter_ms).min(1.0) } else { (s.value - dt / timed.exit_ms).max(0.0) };
            }
            if s.target != open && (s.value == 0.0 || s.value == 1.0) {
                s.entering = open;
            }
            s.target = open;
            s.last = now;
            if reduce {
                s.value = if open { 1.0 } else { 0.0 };
                s.entering = open;
            }
            (
                (open || s.value > 0.0).then_some(Timeline { value: s.value, entering: s.entering }),
                if open { s.value < 1.0 } else { s.value > 0.0 },
            )
        });
        if moving {
            window.request_animation_frame();
        }
        timeline.map(|t| eval_timed(timed, t))
    }
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use super::*;
    use crate::core::motion::curve;
    use crate::shared::tween::TimedValue;

    #[test]
    fn asymmetric_enter_decelerates_and_exit_accelerates() {
        // Tooltip-style spec: fast start on enter (EASE_OUT), slow start / fast finish on exit (EASE_IN)
        let spec = TimedSpec::asymmetric(150.0, 75.0, curve::EASE_OUT, curve::EASE_IN);

        // Entering: value runs 0 -> 1; first quarter covers more than last quarter
        let enter_q1 = eval_timed(spec, Timeline { value: 0.25, entering: true });
        let enter_q3 = eval_timed(spec, Timeline { value: 0.75, entering: true });
        assert!(enter_q1 > 0.25, "enter should start fast, got {enter_q1}");
        assert!(enter_q1 > 1.0 - enter_q3, "enter should decelerate: q1={enter_q1}, q4={}", 1.0 - enter_q3);

        // Exiting: value runs 1 -> 0; first quarter (1.0 -> 0.75) drops less than last quarter (0.25 -> 0.0)
        let exit_after_q1 = eval_timed(spec, Timeline { value: 0.75, entering: false });
        let exit_after_q3 = eval_timed(spec, Timeline { value: 0.25, entering: false });
        let first_quarter_drop = 1.0 - exit_after_q1;
        let last_quarter_drop = exit_after_q3;
        assert!(
            first_quarter_drop < 0.25 && first_quarter_drop < last_quarter_drop,
            "exit should start slow and accelerate: first_drop={first_quarter_drop}, last_drop={last_quarter_drop}"
        );
    }

    #[test]
    fn symmetric_flipped_exit_reverses_enter_curve() {
        let spec = TimedSpec::symmetric(200.0, curve::LEGACY_DECELERATE);
        // Entering decelerates (fast start); flipped exit accelerates (slow start, fast finish)
        let exit_after_q1 = eval_timed(spec, Timeline { value: 0.75, entering: false });
        let exit_after_q3 = eval_timed(spec, Timeline { value: 0.25, entering: false });
        assert!(1.0 - exit_after_q1 < exit_after_q3);
    }

    #[test]
    fn eval_timed_matches_timed_value_for_both_modes() {
        let specs = [
            TimedSpec::asymmetric(200.0, 100.0, curve::LEGACY_DECELERATE, curve::LEGACY_ACCELERATE),
            TimedSpec::asymmetric(150.0, 75.0, curve::EASE_OUT, curve::EASE_IN),
            TimedSpec::symmetric(200.0, curve::LEGACY_DECELERATE),
        ];
        for spec in specs {
            let t0 = Instant::now();
            // Enter 0 -> 1
            for pct in [0.0f32, 0.25, 0.5, 0.75, 1.0] {
                let mut tv = TimedValue::at(0.0);
                tv.advance(1.0, spec, t0, false);
                tv.advance(1.0, spec, t0 + Duration::from_secs_f32(spec.enter_ms * pct / 1000.0), false);
                let got = eval_timed(spec, Timeline { value: pct, entering: true });
                assert!((got - tv.value()).abs() < 1e-4, "enter mismatch at {pct}: eval={got}, tv={}", tv.value());
            }
            // Exit 1 -> 0 (elapsed exit fraction u = 1 - value)
            for u in [0.0f32, 0.25, 0.5, 0.75, 1.0] {
                let mut tv = TimedValue::at(1.0);
                tv.advance(0.0, spec, t0, false);
                tv.advance(0.0, spec, t0 + Duration::from_secs_f32(spec.exit_ms * u / 1000.0), false);
                let got = eval_timed(spec, Timeline { value: 1.0 - u, entering: false });
                assert!((got - tv.value()).abs() < 1e-4, "exit mismatch at u={u}: eval={got}, tv={}", tv.value());
            }
        }
    }
}
