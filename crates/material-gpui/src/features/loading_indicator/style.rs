//! Sizes, colors and shapes of the loading indicator, per variant and design style

use crate::core::motion::Spring;
use std::time::Duration;

pub(super) const MORPH_INTERVAL: Duration = Duration::from_millis(650);
pub(super) const GLOBAL_ROTATION: Duration = Duration::from_millis(4666);
/// Compose `LoadingIndicator` morphs on its own spring, not one of the motion scheme
pub(super) const MORPH_SPRING: Spring = Spring { damping_ratio: 0.6, stiffness: 200.0 };
