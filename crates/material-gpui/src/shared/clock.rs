//! Per-element animation clock for looping animations (indeterminate progress, loading)
//!
//! Time comes from the GPUI executor clock so headless tests can advance it. With
//! `App::reduce_motion` set, looping animations hold a still frame and request no frames

use std::time::{Duration, Instant};

use gpui::{App, ElementId, Window};

use super::interaction::child_id;

struct Start(Instant);

/// Time since the element with this id was first rendered
pub fn elapsed(id: &ElementId, window: &mut Window, cx: &mut App) -> Duration {
    let start = window.use_keyed_state(child_id(id, "clock"), cx, |_, cx| Start(cx.background_executor().now()));
    cx.background_executor().now().saturating_duration_since(start.read(cx).0)
}

/// Time for a looping animation: the running clock, or `still` when the app reduces motion
pub fn looping(id: &ElementId, still: Duration, window: &mut Window, cx: &mut App) -> (Duration, bool) {
    if cx.reduce_motion() { (still, false) } else { (elapsed(id, window, cx), true) }
}
