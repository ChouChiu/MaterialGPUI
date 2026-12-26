//! Elevation shadows
//!
//! M3 conveys depth mainly with tonal surface roles, shadows add separation. The two-layer
//! values match the M3 design kit elevation styles (key and ambient shadow), given as CSS box
//! shadows. CSS blur is twice the Gaussian sigma, while GPUI's `blur_radius` is the sigma
//! itself (its shader samples out to three times it), so blur is halved here.
//!
//! Between the token levels (0, 1, 3, 6, 8, 12 dp) the shadow parameters are interpolated, so
//! an elevation can animate continuously

use gpui::{BoxShadow, Hsla, point, px};

/// Elevation of an interactive surface in dp per state, animated by `shared::interaction`
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Elevation {
    pub rest: f32,
    pub hovered: f32,
    pub pressed: f32,
    /// Shadow color, the scheme's `shadow` role
    pub color: Hsla,
}

impl Elevation {
    pub fn new(rest: f32, hovered: f32, pressed: f32, color: Hsla) -> Self {
        Self { rest, hovered, pressed, color }
    }

    /// True when no state casts a shadow, so nothing needs animating
    pub fn is_flat(&self) -> bool {
        self.rest <= 0.0 && self.hovered <= 0.0 && self.pressed <= 0.0
    }
}

/// `(elevation dp, key y, key blur, ambient y, ambient blur, ambient spread)` per M3 kit level
const LEVELS: [[f32; 6]; 6] = [
    [0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
    [1.0, 1.0, 2.0, 1.0, 3.0, 1.0],
    [3.0, 1.0, 2.0, 2.0, 6.0, 2.0],
    [6.0, 1.0, 3.0, 4.0, 8.0, 3.0],
    [8.0, 2.0, 3.0, 6.0, 10.0, 4.0],
    [12.0, 4.0, 4.0, 8.0, 12.0, 6.0],
];
const KEY_ALPHA: f32 = 0.3;
const AMBIENT_ALPHA: f32 = 0.15;

/// Shadows for an elevation in dp; exact at the token levels, interpolated between them
pub fn shadows(elevation: f32, shadow: Hsla) -> Vec<BoxShadow> {
    if elevation <= 0.001 {
        return Vec::new();
    }
    let e = elevation.min(LEVELS[LEVELS.len() - 1][0]);
    let hi = LEVELS.iter().position(|l| l[0] >= e).unwrap_or(LEVELS.len() - 1).max(1);
    let (a, b) = (LEVELS[hi - 1], LEVELS[hi]);
    let t = (e - a[0]) / (b[0] - a[0]);
    let lerp = |i: usize| a[i] + (b[i] - a[i]) * t;
    // Below level 1 the shadow fades in instead of shrinking to nothing
    let fade = if hi == 1 { t } else { 1.0 };
    let (key_y, key_blur, amb_y, amb_blur, amb_spread) =
        if hi == 1 { (b[1], b[2], b[3], b[4], b[5]) } else { (lerp(1), lerp(2), lerp(3), lerp(4), lerp(5)) };
    let shadow = |y: f32, blur: f32, spread: f32, alpha: f32| BoxShadow {
        color: shadow.opacity(alpha * fade),
        offset: point(px(0.0), px(y)),
        blur_radius: px(blur / 2.0),
        spread_radius: px(spread),
        inset: false,
    };
    vec![shadow(key_y, key_blur, 0.0, KEY_ALPHA), shadow(amb_y, amb_blur, amb_spread, AMBIENT_ALPHA)]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn levels_are_exact_and_between_is_continuous() {
        let black = gpui::black();
        assert!(shadows(0.0, black).is_empty());
        let l1 = shadows(1.0, black);
        assert_eq!(l1[1].blur_radius, px(1.5));
        assert_eq!(l1[0].color.a, KEY_ALPHA);
        let half = shadows(0.5, black);
        assert!((half[0].color.a - KEY_ALPHA / 2.0).abs() < 1e-6);
        let mid = shadows(2.0, black);
        assert_eq!(mid[1].offset.y, px(1.5));
        assert_eq!(shadows(20.0, black), shadows(12.0, black));
    }
}
