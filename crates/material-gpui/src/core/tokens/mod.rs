//! Design tokens
//!
//! Everything in `generated` comes from `cargo xtask tokens gen`; this module only defines the
//! value types the generated constants use. Lengths are in dp and are converted to GPUI pixels
//! one-to-one, GPUI already applies the display scale factor

mod generated;

pub use generated::*;

/// Font family role: brand for display and headline text, plain for everything else
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FontRole {
    Brand,
    Plain,
}

/// One type scale entry, sizes in sp
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TypeStyle {
    pub font: FontRole,
    pub weight: u16,
    pub size: f32,
    pub line_height: f32,
    pub tracking: f32,
}

/// Corner radii in start-top, end-top, end-bottom, start-bottom order
///
/// `f32::INFINITY` means fully rounded and is clamped to half the shorter side when drawn
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Corners {
    pub top_start: f32,
    pub top_end: f32,
    pub bottom_end: f32,
    pub bottom_start: f32,
}

impl Corners {
    pub const FULL: Self = Self::all(f32::INFINITY);

    pub const fn new(top_start: f32, top_end: f32, bottom_end: f32, bottom_start: f32) -> Self {
        Self { top_start, top_end, bottom_end, bottom_start }
    }

    pub const fn all(r: f32) -> Self {
        Self::new(r, r, r, r)
    }

    /// Clamp every radius to half of `min(width, height)`
    pub fn resolve(self, width: f32, height: f32) -> Self {
        let max = width.min(height) / 2.0;
        Self::new(self.top_start.min(max), self.top_end.min(max), self.bottom_end.min(max), self.bottom_start.min(max))
    }
}

/// Cubic bezier easing curve `(x1, y1, x2, y2)`
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Easing {
    pub x1: f32,
    pub y1: f32,
    pub x2: f32,
    pub y2: f32,
}

impl Easing {
    pub const fn new(x1: f32, y1: f32, x2: f32, y2: f32) -> Self {
        Self { x1, y1, x2, y2 }
    }

    /// Progress at time fraction `t` in `0..=1`, solved with Newton iterations then bisection
    pub fn apply(&self, t: f32) -> f32 {
        if t <= 0.0 {
            return 0.0;
        }
        if t >= 1.0 {
            return 1.0;
        }
        let bezier = |a: f32, b: f32, s: f32| {
            let u = 1.0 - s;
            3.0 * u * u * s * a + 3.0 * u * s * s * b + s * s * s
        };
        let slope = |a: f32, b: f32, s: f32| {
            let u = 1.0 - s;
            3.0 * u * u * a + 6.0 * u * s * (b - a) + 3.0 * s * s * (1.0 - b)
        };
        let mut s = t;
        for _ in 0..8 {
            let err = bezier(self.x1, self.x2, s) - t;
            if err.abs() < 1e-5 {
                return bezier(self.y1, self.y2, s);
            }
            let d = slope(self.x1, self.x2, s);
            if d.abs() < 1e-6 {
                break;
            }
            s -= err / d;
        }
        let (mut lo, mut hi) = (0.0f32, 1.0f32);
        s = t;
        for _ in 0..32 {
            let x = bezier(self.x1, self.x2, s);
            if (x - t).abs() < 1e-5 {
                break;
            }
            if x < t {
                lo = s
            } else {
                hi = s
            }
            s = (lo + hi) / 2.0;
        }
        bezier(self.y1, self.y2, s)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn easing_hits_endpoints_and_is_monotonic() {
        let e = motion::EASING_EMPHASIZED_DECELERATE_CUBIC_BEZIER;
        assert_eq!(e.apply(0.0), 0.0);
        assert_eq!(e.apply(1.0), 1.0);
        let samples: Vec<f32> = (0..=20).map(|i| e.apply(i as f32 / 20.0)).collect();
        assert!(samples.windows(2).all(|w| w[1] >= w[0] - 1e-4));
        let linear = Easing::new(0.0, 0.0, 1.0, 1.0);
        assert!((linear.apply(0.3) - 0.3).abs() < 1e-3);
    }

    #[test]
    fn full_corners_clamp_to_half_height() {
        assert_eq!(Corners::FULL.resolve(120.0, 40.0), Corners::all(20.0));
        assert_eq!(ShapeKey::CornerMedium.corners(), Corners::all(12.0));
    }

    #[test]
    fn tokens_match_published_spec_values() {
        assert_eq!(button_small::CONTAINER_HEIGHT, 40.0);
        assert_eq!(state_layer::HOVER_OPACITY, 0.08);
        assert_eq!(TypeRole::BodyLarge.style().size, 16.0);
        assert_eq!(expressive_motion::SPRING_FAST_SPATIAL_DAMPING, 0.6);
    }
}
