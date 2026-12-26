//! Flutter Material progress indicator timelines for the baseline style
//!
//! <https://github.com/flutter/flutter/blob/3.50.0/packages/flutter/lib/src/material/progress_indicator.dart>

use std::f32::consts::{FRAC_PI_2, PI, TAU};
use std::time::Duration;

use crate::core::tokens::Easing;

use super::segment;

pub(super) fn linear_lines(t: Duration) -> [(f32, f32); 2] {
    let ms = (t.as_micros() % 1_800_000) as f32 / 1000.0;
    [
        (segment(ms, 0.0, 750.0, Easing::new(0.2, 0.0, 0.8, 1.0)), segment(ms, 333.0, 750.0, Easing::new(0.4, 0.0, 1.0, 1.0))),
        (segment(ms, 1000.0, 567.0, Easing::new(0.0, 0.0, 0.65, 1.0)), segment(ms, 1267.0, 533.0, Easing::new(0.10, 0.0, 0.45, 1.0))),
    ]
}

pub(super) fn circular_arc(t: Duration) -> (f32, f32) {
    // The quarter-turn offset and the tail's 270 degrees reset together
    let phase = (t.as_micros() % 1_333_000) as f32 / 1_333_000.0;
    let rotation = (t.as_micros() % 2_222_000) as f32 / 2_222_000.0;
    let ease = Easing::new(0.4, 0.0, 0.2, 1.0);
    let head = segment(phase, 0.0, 0.5, ease);
    let tail = segment(phase, 0.5, 0.5, ease);
    let sweep = (head - tail) * 1.5 * PI;
    (tail * 1.5 * PI + rotation * TAU + phase * FRAC_PI_2, sweep.max(0.001))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn linear_head_and_tail_respect_flutter_intervals() {
        let ms = Duration::from_millis;
        assert_eq!(linear_lines(ms(333))[0].1, 0.0);
        assert_eq!(linear_lines(ms(750))[0].0, 1.0);
        assert_eq!(linear_lines(ms(1000))[1].0, 0.0);
        assert_eq!(linear_lines(ms(1567))[1].0, 1.0);
        assert_eq!(linear_lines(ms(350)), linear_lines(ms(2150)));
    }

    #[test]
    fn circular_rotation_stays_continuous_across_path_boundaries() {
        let ms = Duration::from_millis;
        for boundary in [1333, 2666, 3999, 5332] {
            let (before, _) = circular_arc(ms(boundary - 1));
            let (after, _) = circular_arc(ms(boundary));
            assert!((before - after).sin().abs() < 0.01, "{boundary}: {before}, {after}");
            assert!((before - after).cos() > 0.99);
        }
        assert!((circular_arc(ms(666)).1 - 1.5 * PI).abs() < 0.001);
    }
}
