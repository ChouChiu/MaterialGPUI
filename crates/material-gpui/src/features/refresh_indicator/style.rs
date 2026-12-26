//! Sizes, colors and shapes of RefreshIndicator (Flutter `refresh_indicator.dart` parity)

use crate::core::tokens::{ColorRole, elevation};

pub(super) const CONTAINER_COLOR: ColorRole = ColorRole::SurfaceContainerLow;
pub(super) const INDICATOR_SIZE: f32 = 40.0;
pub(super) const SPINNER_SIZE: f32 = 22.0;
pub(super) const ELEVATION: f32 = elevation::LEVEL2;
pub(super) const REST_TOP: f32 = -48.0;
pub(super) const ACTIVE_TOP: f32 = 16.0;
pub(super) const MAX_PULL: f32 = 110.0;
pub(super) const TRIGGER_PULL: f32 = 64.0;
pub(super) const DRAG_SLOP: f32 = 8.0;
pub(super) const SETTLE_MS: f32 = 220.0;
