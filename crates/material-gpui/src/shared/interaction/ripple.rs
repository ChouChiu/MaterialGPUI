//! Flutter desktop ink ripple timing and painting

use std::time::{Duration, Instant};

use gpui::{App, Bounds, Hsla, Pixels, Point, Window};

use super::InteractionState;
use crate::core::tokens::{Corners, Easing, state_layer};
use crate::shared::feedback_clip;
use crate::shared::geometry::{circle, clip_convex, fill_polygon, rect, rounded_rect};

const FADE_IN: Duration = Duration::from_millis(75);
const HELD_RADIUS: Duration = Duration::from_secs(1);
const RADIUS: Duration = Duration::from_millis(225);
const FADE_OUT: Duration = Duration::from_millis(150);
const CANCEL: Duration = Duration::from_millis(75);
/// Flutter `Curves.ease`, shared by the radius and center animations
const RIPPLE_EASE: Easing = Easing::new(0.25, 0.1, 0.25, 1.0);

pub(super) struct Ripple {
    /// Press position in window coordinates
    pub(super) origin: Point<Pixels>,
    pub(super) start: Instant,
    pub(super) end: Option<RippleEnd>,
}

#[derive(Clone, Copy)]
pub(super) enum RippleEnd {
    Released(Instant),
    Cancelled(Instant),
}

/// Growth progress (linear, `0..=1`) and opacity of a ripple at `now`
fn ripple_frame(r: &Ripple, now: Instant) -> (f32, f32) {
    let age = now.saturating_duration_since(r.start).as_secs_f32();
    let progress = match r.end {
        Some(RippleEnd::Released(at)) => {
            let before = at.saturating_duration_since(r.start).as_secs_f32() / HELD_RADIUS.as_secs_f32();
            before + now.saturating_duration_since(at).as_secs_f32() / RADIUS.as_secs_f32()
        }
        _ => age / HELD_RADIUS.as_secs_f32(),
    }
    .min(1.0);
    if ripple_finished(r, now) {
        return (progress, 0.0);
    }
    let fade_in = (age / FADE_IN.as_secs_f32()).min(1.0);
    let alpha = match r.end {
        Some(RippleEnd::Cancelled(at)) => {
            // Flutter stops fade-in and starts its fade-out controller at 1 - fade-in value
            let visible = (at.saturating_duration_since(r.start).as_secs_f32() / FADE_IN.as_secs_f32()).min(1.0);
            let t = (now.saturating_duration_since(at).as_secs_f32() / CANCEL.as_secs_f32()).min(1.0);
            let controller = 1.0 - visible + visible * t;
            1.0 - ((controller - 0.6) / 0.4).clamp(0.0, 1.0)
        }
        Some(RippleEnd::Released(at)) if age >= FADE_IN.as_secs_f32() => {
            let elapsed = now.saturating_duration_since(at).as_secs_f32();
            1.0 - ((elapsed - RADIUS.as_secs_f32()) / FADE_OUT.as_secs_f32()).clamp(0.0, 1.0)
        }
        _ => fade_in,
    };
    (progress, state_layer::PRESSED_OPACITY * alpha)
}

fn ripple_finished(r: &Ripple, now: Instant) -> bool {
    match r.end {
        Some(RippleEnd::Released(at)) => now.saturating_duration_since(at) >= RADIUS + FADE_OUT,
        Some(RippleEnd::Cancelled(at)) => at == r.start || now.saturating_duration_since(at) >= CANCEL,
        None => false,
    }
}

pub(super) fn paint_ripples(
    st: &gpui::Entity<InteractionState>,
    bounds: Bounds<Pixels>,
    corners: Corners,
    color: Hsla,
    window: &mut Window,
    cx: &mut App,
) {
    if st.read(cx).ripples.is_empty() {
        return;
    }
    if cx.reduce_motion() {
        st.update(cx, |s, _| s.ripples.clear());
        return;
    }
    let (x, y, w, h) = rect(bounds);
    let now = cx.background_executor().now();
    let target_radius = (w * w + h * h).sqrt() / 2.0;
    let start_radius = target_radius * 0.3;
    let end_radius = target_radius + 5.0;
    let mut clip = rounded_rect(x, y, w, h, corners, 6);
    if feedback_clip::active() {
        clip = feedback_clip::polygon(&clip);
    }
    let center = (x + w / 2.0, y + h / 2.0);
    let mut active = false;
    st.update(cx, |s, _| {
        s.ripples.retain(|r| !ripple_finished(r, now));
        for r in &s.ripples {
            let (progress, alpha) = ripple_frame(r, now);
            let grow = RIPPLE_EASE.apply(progress);
            // Flutter uses the same eased radius-controller value for the center drift
            let (ox, oy) = (f32::from(r.origin.x), f32::from(r.origin.y));
            let c = (ox + (center.0 - ox) * grow, oy + (center.1 - oy) * grow);
            let radius = start_radius + (end_radius - start_radius) * grow;
            if alpha > 0.0 {
                fill_polygon(window, &clip_convex(&circle(c, radius, 48), &clip), color.opacity(alpha));
            }
            active |= progress < 1.0 || r.end.is_some();
        }
    });
    if active {
        window.request_animation_frame();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ripple(start: Instant, released: Option<Duration>) -> Ripple {
        Ripple { origin: Point::default(), start, end: released.map(|d| RippleEnd::Released(start + d)) }
    }

    #[test]
    fn held_ripple_expands_for_one_second_and_does_not_fade_while_held() {
        let t0 = Instant::now();
        let ms = Duration::from_millis;
        let full = state_layer::PRESSED_OPACITY;
        let held = ripple(t0, None);
        assert_eq!(ripple_frame(&held, t0 + ms(225)), (0.225, full));
        assert_eq!(ripple_frame(&held, t0 + ms(1000)), (1.0, full));
        assert_eq!(ripple_frame(&held, t0 + ms(5000)), (1.0, full));
        assert!(!ripple_finished(&held, t0 + ms(5000)));
    }

    #[test]
    fn release_accelerates_from_current_progress_without_a_jump() {
        let t0 = Instant::now();
        let ms = Duration::from_millis;
        let released = ripple(t0, Some(ms(100)));
        assert_eq!(ripple_frame(&released, t0 + ms(100)).0, 0.1);
        assert!((ripple_frame(&released, t0 + ms(145)).0 - 0.3).abs() < 1e-4);
        assert_eq!(ripple_frame(&released, t0 + ms(303)).0, 1.0);
    }

    #[test]
    fn quick_tap_finishes_fading_in_and_delays_fade_out_from_release() {
        let t0 = Instant::now();
        let ms = Duration::from_millis;
        let full = state_layer::PRESSED_OPACITY;
        let tap = ripple(t0, Some(ms(20)));
        assert!((ripple_frame(&tap, t0 + ms(30)).1 - full * 0.4).abs() < 1e-4);
        assert_eq!(ripple_frame(&tap, t0 + ms(245)), (1.0, full));
        assert!((ripple_frame(&tap, t0 + ms(320)).1 - full * 0.5).abs() < 1e-4);
        assert_eq!(ripple_frame(&tap, t0 + ms(395)).1, 0.0);
        let held = ripple(t0, Some(ms(1200)));
        assert_eq!(ripple_frame(&held, t0 + ms(1425)).1, full);
        assert!(!ripple_finished(&held, t0 + ms(1574)));
        assert!(ripple_finished(&held, t0 + ms(1575)));
    }

    #[test]
    fn cancellation_uses_the_short_fade_without_confirming_the_gesture() {
        let t0 = Instant::now();
        let ms = Duration::from_millis;
        let cancelled = Ripple { end: Some(RippleEnd::Cancelled(t0 + ms(500))), ..ripple(t0, None) };
        assert!((ripple_frame(&cancelled, t0 + ms(550)).1 / state_layer::PRESSED_OPACITY - 5.0 / 6.0).abs() < 1e-4);
        assert!(ripple_finished(&cancelled, t0 + ms(575)));
        assert_eq!(ripple_frame(&cancelled, t0 + ms(575)).1, 0.0);
        assert_eq!(ripple_frame(&cancelled, t0 + ms(550)).0, 0.55);
    }
}
