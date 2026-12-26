//! Sizes, colors and shapes of the carousel, per variant and design style

use crate::core::tokens::ColorRole;

pub const SIDE_PADDING: f32 = 16.0;
pub const VERTICAL_PADDING: f32 = 8.0;
pub const ITEM_SPACE: f32 = 8.0;
pub const FULL_SCREEN_ITEM_SPACE: f32 = 16.0;
pub const ITEM_RADIUS: f32 = 28.0;
pub const SMALL_MIN: f32 = 40.0;
pub const SMALL_MAX: f32 = 56.0;
pub const ITEM_CONTAINER: ColorRole = ColorRole::SurfaceContainer;
/// Pixels one line of wheel scrolling moves
pub(super) const LINE: f32 = 40.0;
/// Md3 timed scroll settle duration in ms
pub(super) const SCROLL_ANIM_MS: f32 = 300.0;
