//! Sizes, colors and shapes of the progress indicator, per variant and design style

use std::time::Duration;

/// Frames shown instead of the indeterminate loops when the app reduces motion, both with a long
/// visible active segment
pub(super) const LINEAR_STILL: Duration = Duration::from_millis(600);
pub(super) const CIRCULAR_STILL: Duration = Duration::from_millis(2900);
pub(super) const DESKTOP_CIRCULAR_STILL: Duration = Duration::from_millis(550);
/// Determinate value change duration in baseline style
pub(super) const VALUE_TRANSITION_MS: f32 = 200.0;
