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

/// Dual-track enter/exit presence: Flutter timed curve in `Md3`, M3 Expressive spring in `M3e`
///
/// Returns `None` once the surface has fully exited, with no bounce-back on close
pub fn style_presence(id: &ElementId, open: bool, key: MotionKey, timed: TimedSpec, window: &mut Window, cx: &mut App) -> Option<f32> {
    if cx.theme().style.is_expressive() {
        presence(id, open, key, window, cx)
    } else {
        timed_presence(id, open, timed.enter_ms, timed.exit_ms, window, cx).map(|t| {
            if t.entering {
                timed.enter_curve.apply(t.value)
            } else if timed.flip_exit {
                timed.exit_curve.apply_flipped(t.value)
            } else {
                timed.exit_curve.apply(t.value)
            }
        })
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
        timeline.map(|t| {
            if t.entering {
                timed.enter_curve.apply(t.value)
            } else if timed.flip_exit {
                timed.exit_curve.apply_flipped(t.value)
            } else {
                timed.exit_curve.apply(t.value)
            }
        })
    }
}
