//! Motion: physics springs for M3 Expressive, Flutter timed curves for baseline transitions
//!
//! Spec: <https://m3.material.io/styles/motion/overview/how-it-works>
//! Flutter curves: <https://github.com/flutter/flutter/blob/3.50.3/packages/flutter/lib/src/animation/curves.dart>

use gpui::SpringConfig;

use super::style::DesignStyle;
use super::tokens::{Easing, MotionKey, expressive_motion as ex, standard_motion as st};

/// Damping ratio and stiffness of one motion-scheme spring, mass is always 1
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Spring {
    /// Dimensionless damping ratio (`1.0` is critically damped, `< 1.0` underdamped)
    pub damping_ratio: f32,
    /// Spring stiffness constant `k`
    pub stiffness: f32,
}

impl Spring {
    /// GPUI spring with the same dynamics; GPUI takes the damping coefficient, not the ratio
    pub fn config(self) -> SpringConfig {
        SpringConfig::new(self.stiffness, self.damping_ratio * 2.0 * self.stiffness.sqrt(), 1.0)
    }
}

/// Timing curve used for baseline (`Md3`) and Flutter-aligned timed transitions
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Curve {
    /// Constant velocity (`f(t) = t`)
    Linear,
    /// Single cubic Bézier easing segment
    Cubic(Easing),
    /// Flutter `Curves.easeInOutCubicEmphasized` (two-segment cubic through `(0.166666, 0.4)`)
    Emphasized,
}

impl Curve {
    /// Evaluate the curve at `t` in `0..=1`
    pub fn apply(self, t: f32) -> f32 {
        let t = t.clamp(0.0, 1.0);
        if t <= 0.0 {
            return 0.0;
        }
        if t >= 1.0 {
            return 1.0;
        }
        match self {
            Self::Linear => t,
            Self::Cubic(e) => e.apply(t),
            Self::Emphasized => {
                const MX: f32 = 0.166_666;
                const MY: f32 = 0.4;
                if t < MX {
                    let sx = MX;
                    let sy = MY;
                    Easing::new(0.05 / sx, 0.0, 0.133_333 / sx, 0.06 / sy).apply(t / sx) * sy
                } else {
                    let sx = 1.0 - MX;
                    let sy = 1.0 - MY;
                    Easing::new((0.208_333 - MX) / sx, (0.82 - MY) / sy, (0.25 - MX) / sx, (1.0 - MY) / sy).apply((t - MX) / sx) * sy + MY
                }
            }
        }
    }

    /// Evaluate the flipped curve `1.0 - self.apply(1.0 - t)`, matching Flutter `Curve.flipped`
    pub fn apply_flipped(self, t: f32) -> f32 {
        1.0 - self.apply(1.0 - t.clamp(0.0, 1.0))
    }
}

/// Evaluate `curve` over the sub-interval `[begin, end]` of `t`, matching Flutter `Interval`
pub fn interval(t: f32, begin: f32, end: f32, curve: Curve) -> f32 {
    if end <= begin {
        return if t >= end { 1.0 } else { 0.0 };
    }
    curve.apply(((t - begin) / (end - begin)).clamp(0.0, 1.0))
}

/// Standard Flutter 3.50.3 and Material 3 curve constants
pub mod curve {
    use super::{Curve, Easing};

    /// Linear interpolation (`Curves.linear`)
    pub const LINEAR: Curve = Curve::Linear;
    /// General-purpose ease (`Curves.ease`, cubic `(0.25, 0.1, 0.25, 1.0)`)
    pub const EASE: Curve = Curve::Cubic(Easing::new(0.25, 0.1, 0.25, 1.0));
    /// Accelerating ease-in (`Curves.easeIn`, cubic `(0.42, 0.0, 1.0, 1.0)`)
    pub const EASE_IN: Curve = Curve::Cubic(Easing::new(0.42, 0.0, 1.0, 1.0));
    /// Decelerating ease-out (`Curves.easeOut`, cubic `(0.0, 0.0, 0.58, 1.0)`)
    pub const EASE_OUT: Curve = Curve::Cubic(Easing::new(0.0, 0.0, 0.58, 1.0));
    /// Symmetric ease-in-out (`Curves.easeInOut`, cubic `(0.42, 0.0, 0.58, 1.0)`)
    pub const EASE_IN_OUT: Curve = Curve::Cubic(Easing::new(0.42, 0.0, 0.58, 1.0));
    /// Material standard fast-out slow-in (`Curves.fastOutSlowIn`, cubic `(0.4, 0.0, 0.2, 1.0)`)
    pub const FAST_OUT_SLOW_IN: Curve = Curve::Cubic(Easing::new(0.4, 0.0, 0.2, 1.0));
    /// Slight overshoot ease-out (`Curves.easeOutBack`, cubic `(0.175, 0.885, 0.32, 1.275)`)
    pub const EASE_OUT_BACK: Curve = Curve::Cubic(Easing::new(0.175, 0.885, 0.32, 1.275));
    /// Circular ease-in (`Curves.easeInCirc`, cubic `(0.6, 0.04, 0.98, 0.335)`)
    pub const EASE_IN_CIRC: Curve = Curve::Cubic(Easing::new(0.6, 0.04, 0.98, 0.335));
    /// Quartic ease-in-out (`Curves.easeInOutQuart`, cubic `(0.77, 0.0, 0.175, 1.0)`)
    pub const EASE_IN_OUT_QUART: Curve = Curve::Cubic(Easing::new(0.77, 0.0, 0.175, 1.0));
    /// Two-segment M3 emphasized curve (`Curves.easeInOutCubicEmphasized`)
    pub const EMPHASIZED: Curve = Curve::Emphasized;
    /// M3 emphasized decelerate for entering elements (`(0.05, 0.7, 0.1, 1.0)`)
    pub const EMPHASIZED_DECELERATE: Curve = Curve::Cubic(Easing::new(0.05, 0.7, 0.1, 1.0));
    /// M3 emphasized accelerate for exiting elements (`(0.3, 0.0, 0.8, 0.15)`)
    pub const EMPHASIZED_ACCELERATE: Curve = Curve::Cubic(Easing::new(0.3, 0.0, 0.8, 0.15));
    /// M3 standard easing (`(0.2, 0.0, 0.0, 1.0)`)
    pub const STANDARD: Curve = Curve::Cubic(Easing::new(0.2, 0.0, 0.0, 1.0));
    /// M3 standard decelerate (`(0.0, 0.0, 0.0, 1.0)`)
    pub const STANDARD_DECELERATE: Curve = Curve::Cubic(Easing::new(0.0, 0.0, 0.0, 1.0));
    /// M3 standard accelerate (`(0.3, 0.0, 1.0, 1.0)`)
    pub const STANDARD_ACCELERATE: Curve = Curve::Cubic(Easing::new(0.3, 0.0, 1.0, 1.0));
    /// M3 legacy decelerate (`(0.0, 0.0, 0.2, 1.0)`)
    pub const LEGACY_DECELERATE: Curve = Curve::Cubic(Easing::new(0.0, 0.0, 0.2, 1.0));
    /// M3 legacy accelerate (`(0.4, 0.0, 1.0, 1.0)`)
    pub const LEGACY_ACCELERATE: Curve = Curve::Cubic(Easing::new(0.4, 0.0, 1.0, 1.0));
}

/// Duration and curve specification for a timed transition
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TimedSpec {
    /// Enter (forward) duration in milliseconds
    pub enter_ms: f32,
    /// Exit (reverse) duration in milliseconds
    pub exit_ms: f32,
    /// Easing curve applied when entering (`0.0 -> 1.0`)
    pub enter_curve: Curve,
    /// Easing curve applied when exiting (`1.0 -> 0.0`)
    pub exit_curve: Curve,
    /// Use `exit_curve.apply_flipped` when moving down/closing (matches Flutter `reverseCurve = curve.flipped`)
    pub flip_exit: bool,
}

impl TimedSpec {
    /// Symmetric duration and curve, with flipped reverse curve
    pub const fn symmetric(duration_ms: f32, curve: Curve) -> Self {
        Self { enter_ms: duration_ms, exit_ms: duration_ms, enter_curve: curve, exit_curve: curve, flip_exit: true }
    }

    /// Separate enter and exit durations and curves
    pub const fn asymmetric(enter_ms: f32, exit_ms: f32, enter_curve: Curve, exit_curve: Curve) -> Self {
        Self { enter_ms, exit_ms, enter_curve, exit_curve, flip_exit: false }
    }
}

/// How close to its target a spring counts as settled, by what the value drives
///
/// Every animation picks one of these instead of its own number, so equal kinds of motion stop
/// at the same visual precision and none keeps requesting frames for changes nobody can see
pub mod settle {
    /// A `0..=1` progress that drives position, size or shape
    pub const PROGRESS: f32 = 0.002;
    /// A value in dp, for example an indicator's position or width
    pub const PIXELS: f32 = 0.1;
    /// An opacity fade over the full `0..=1` range, or an elevation in dp
    pub const FADE: f32 = 0.01;
    /// A state layer, whose whole range is about a tenth of full opacity
    pub const STATE_LAYER: f32 = 0.001;
}

/// Motion scheme springs: expressive overshoots on spatial motion, standard does not
pub const fn spring(style: DesignStyle, key: MotionKey) -> Spring {
    let expressive = style.is_expressive();
    let (damping_ratio, stiffness) = match key {
        MotionKey::FastSpatial if expressive => (ex::SPRING_FAST_SPATIAL_DAMPING, ex::SPRING_FAST_SPATIAL_STIFFNESS),
        MotionKey::DefaultSpatial if expressive => (ex::SPRING_DEFAULT_SPATIAL_DAMPING, ex::SPRING_DEFAULT_SPATIAL_STIFFNESS),
        MotionKey::SlowSpatial if expressive => (ex::SPRING_SLOW_SPATIAL_DAMPING, ex::SPRING_SLOW_SPATIAL_STIFFNESS),
        MotionKey::FastEffects if expressive => (ex::SPRING_FAST_EFFECTS_DAMPING, ex::SPRING_FAST_EFFECTS_STIFFNESS),
        MotionKey::DefaultEffects if expressive => (ex::SPRING_DEFAULT_EFFECTS_DAMPING, ex::SPRING_DEFAULT_EFFECTS_STIFFNESS),
        MotionKey::SlowEffects if expressive => (ex::SPRING_SLOW_EFFECTS_DAMPING, ex::SPRING_SLOW_EFFECTS_STIFFNESS),
        MotionKey::FastSpatial => (st::SPRING_FAST_SPATIAL_DAMPING, st::SPRING_FAST_SPATIAL_STIFFNESS),
        MotionKey::DefaultSpatial => (st::SPRING_DEFAULT_SPATIAL_DAMPING, st::SPRING_DEFAULT_SPATIAL_STIFFNESS),
        MotionKey::SlowSpatial => (st::SPRING_SLOW_SPATIAL_DAMPING, st::SPRING_SLOW_SPATIAL_STIFFNESS),
        MotionKey::FastEffects => (st::SPRING_FAST_EFFECTS_DAMPING, st::SPRING_FAST_EFFECTS_STIFFNESS),
        MotionKey::DefaultEffects => (st::SPRING_DEFAULT_EFFECTS_DAMPING, st::SPRING_DEFAULT_EFFECTS_STIFFNESS),
        MotionKey::SlowEffects => (st::SPRING_SLOW_EFFECTS_DAMPING, st::SPRING_SLOW_EFFECTS_STIFFNESS),
    };
    Spring { damping_ratio, stiffness }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn expressive_spatial_springs_are_bouncier() {
        let e = spring(DesignStyle::M3e, MotionKey::FastSpatial);
        let s = spring(DesignStyle::Md3, MotionKey::FastSpatial);
        assert!(e.damping_ratio < s.damping_ratio);
        let (_, ratio) = e.config().canonical();
        assert!((ratio - e.damping_ratio).abs() < 1e-4);
    }

    #[test]
    fn flutter_emphasized_curve_hits_midpoint_and_endpoints() {
        assert_eq!(curve::EMPHASIZED.apply(0.0), 0.0);
        assert!((curve::EMPHASIZED.apply(0.166_666) - 0.4).abs() < 1e-3);
        assert_eq!(curve::EMPHASIZED.apply(1.0), 1.0);
        assert!(curve::EASE_OUT_BACK.apply(0.6) > 1.0);
        assert_eq!(interval(0.4, 0.4, 0.6, curve::EASE_IN_CIRC), 0.0);
        assert_eq!(interval(0.6, 0.4, 0.6, curve::EASE_IN_CIRC), 1.0);
    }
}
