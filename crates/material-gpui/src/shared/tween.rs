//! Timed curve transitions and dual-track motion (Flutter curves in `Md3`, M3E springs in `M3e`)
//!
//! Uses GPUI's executor clock (`cx.background_executor().now()`) so tests and headless snapshots
//! stay deterministic, honours `App::reduce_motion`, and requests zero frames once settled

use std::time::Instant;

use gpui::App;

use super::spring::{Frame, SteppedSpring, frame};
use crate::core::motion::{Curve, TimedSpec};
use crate::core::style::DesignStyle;
use crate::core::tokens::MotionKey;

/// A single `f32` animated with a timed curve, supporting seamless mid-flight retargeting
#[derive(Debug, Clone, Copy)]
pub struct TimedValue {
    value: f32,
    from: f32,
    target: f32,
    start: Option<Instant>,
    duration_ms: f32,
    curve: Curve,
    flip: bool,
}

impl Default for TimedValue {
    fn default() -> Self {
        Self::at(0.0)
    }
}

impl TimedValue {
    pub fn at(value: f32) -> Self {
        Self { value, from: value, target: value, start: None, duration_ms: 0.0, curve: Curve::Linear, flip: false }
    }

    pub fn value(&self) -> f32 {
        self.value
    }

    pub fn snap(&mut self, value: f32) {
        *self = Self::at(value);
    }

    /// Advance toward `target` using `spec`, returning whether another animation frame is needed
    pub fn advance(&mut self, target: f32, spec: TimedSpec, now: Instant, reduce_motion: bool) -> bool {
        if reduce_motion {
            *self = Self::at(target);
            return false;
        }
        // First evaluate current progress up to `now`
        if let Some(start) = self.start {
            if self.duration_ms <= 0.0 {
                self.value = self.target;
                self.start = None;
            } else {
                let raw = (now.saturating_duration_since(start).as_secs_f32() * 1000.0 / self.duration_ms).clamp(0.0, 1.0);
                let eased = if self.flip { self.curve.apply_flipped(raw) } else { self.curve.apply(raw) };
                self.value = self.from + (self.target - self.from) * eased;
                if raw >= 1.0 {
                    self.value = self.target;
                    self.start = None;
                }
            }
        }
        // Start a new segment seamlessly from current value whenever target changes
        if (self.target - target).abs() > 1e-6 {
            let going_up = target >= self.value;
            self.from = self.value;
            self.target = target;
            self.duration_ms = if going_up { spec.enter_ms } else { spec.exit_ms };
            self.curve = if going_up { spec.enter_curve } else { spec.exit_curve };
            self.flip = !going_up && spec.flip_exit;
            if (self.value - target).abs() <= 1e-6 || self.duration_ms <= 0.0 {
                self.value = target;
                self.start = None;
            } else {
                self.start = Some(now);
            }
        }
        self.start.is_some()
    }
}

/// Dual-track animated value: Flutter timed curves in `Md3`, M3 Expressive springs in `M3e`
#[derive(Debug, Clone, Copy)]
pub struct DualTrack {
    spring: SteppedSpring,
    timed: TimedValue,
    expressive: Option<bool>,
}

impl Default for DualTrack {
    fn default() -> Self {
        Self::at(0.0)
    }
}

impl DualTrack {
    pub fn at(value: f32) -> Self {
        Self { spring: SteppedSpring::at(value), timed: TimedValue::at(value), expressive: None }
    }

    pub fn value(&self) -> f32 {
        match self.expressive {
            Some(false) => self.timed.value(),
            _ => self.spring.position(),
        }
    }

    pub fn snap(&mut self, value: f32) {
        self.spring = SteppedSpring::at(value);
        self.timed.snap(value);
    }

    /// Advance along the active style's track using a pre-built frame
    pub fn advance_frame(&mut self, style: DesignStyle, f: &Frame, target: f32, epsilon: f32, spec: TimedSpec) -> bool {
        let is_expressive = style.is_expressive();
        if self.expressive != Some(is_expressive) {
            let current = self.value();
            self.spring = SteppedSpring::at(current);
            self.timed.snap(current);
            self.expressive = Some(is_expressive);
        }
        if is_expressive {
            let moving = self.spring.advance(f, target, epsilon);
            self.timed.snap(self.spring.position());
            moving
        } else {
            let moving = self.timed.advance(target, spec, f.now, f.reduce_motion);
            self.spring = SteppedSpring::at(self.timed.value());
            moving
        }
    }

    /// Advance along the active style's track and report whether another frame should be requested
    pub fn advance(&mut self, style: DesignStyle, target: f32, key: MotionKey, epsilon: f32, spec: TimedSpec, cx: &App) -> bool {
        let f = frame(style, key, cx);
        self.advance_frame(style, &f, target, epsilon, spec)
    }

    /// Advance an angle in radians along the shortest arc toward `target`, wrapping into `(-PI, PI]`
    pub fn advance_angle(&mut self, style: DesignStyle, target: f32, key: MotionKey, epsilon: f32, spec: TimedSpec, cx: &App) -> bool {
        let f = frame(style, key, cx);
        self.advance_angle_frame(style, &f, target, epsilon, spec)
    }

    /// Shortest-arc radian advance using a pre-built frame
    pub fn advance_angle_frame(&mut self, style: DesignStyle, f: &Frame, target: f32, epsilon: f32, spec: TimedSpec) -> bool {
        let current = self.value();
        let unwrapped = shortest_angle_target(current, target);
        self.advance_frame(style, f, unwrapped, epsilon, spec)
    }
}

/// Unwrap `target` (radians) to the equivalent angle closest to `current`
pub fn shortest_angle_target(current: f32, target: f32) -> f32 {
    use std::f32::consts::{PI, TAU};
    let mut delta = (target - current) % TAU;
    if delta > PI {
        delta -= TAU;
    } else if delta < -PI {
        delta += TAU;
    }
    current + delta
}

#[cfg(test)]
mod tests {
    use std::f32::consts::{PI, TAU};
    use std::time::Duration;

    use super::*;
    use crate::core::motion::curve;

    #[test]
    fn shortest_angle_takes_minor_arc_across_wrap() {
        let a = shortest_angle_target(11.0 / 12.0 * TAU, 1.0 / 12.0 * TAU);
        assert!((a - 13.0 / 12.0 * TAU).abs() < 1e-4);
        let b = shortest_angle_target(0.1, TAU - 0.1);
        assert!((b - (-0.1)).abs() < 1e-4);
        assert!((shortest_angle_target(0.0, PI) - PI).abs() < 1e-4);
    }

    #[test]
    fn timed_value_retargets_midflight_without_jumping_and_settles() {
        let spec = TimedSpec::symmetric(200.0, curve::FAST_OUT_SLOW_IN);
        let t0 = Instant::now();
        let mut v = TimedValue::at(0.0);
        assert!(v.advance(1.0, spec, t0, false));
        assert_eq!(v.value(), 0.0);
        let t1 = t0 + Duration::from_millis(100);
        assert!(v.advance(1.0, spec, t1, false));
        let mid = v.value();
        assert!(mid > 0.4 && mid < 1.0);
        // Reverse mid-flight: must start from `mid`, not jump
        assert!(v.advance(0.0, spec, t1, false));
        assert!((v.value() - mid).abs() < 1e-5);
        let t2 = t1 + Duration::from_millis(200);
        assert!(!v.advance(0.0, spec, t2, false));
        assert_eq!(v.value(), 0.0);
    }

    #[test]
    fn timed_value_snaps_under_reduce_motion() {
        let spec = TimedSpec::symmetric(200.0, curve::EASE);
        let mut v = TimedValue::at(0.0);
        assert!(!v.advance(1.0, spec, Instant::now(), true));
        assert_eq!(v.value(), 1.0);
    }
}
