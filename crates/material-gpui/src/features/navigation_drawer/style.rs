//! Sizes, colors and shapes of the navigation drawer, per variant and design style

pub const SIDE_PADDING: f32 = 12.0;
pub const ITEM_START: f32 = 16.0;
pub const ITEM_END: f32 = 24.0;
pub const ICON_LABEL_SPACE: f32 = 12.0;
pub const HEADLINE_HEIGHT: f32 = 56.0;
pub const HEADLINE_START: f32 = 16.0;
/// Space above and below a divider between groups of destinations
pub const DIVIDER_VERTICAL_SPACE: f32 = 4.0;
/// Flutter `drawer.dart` `_kBaseSettleDuration`
pub(super) const SETTLE_MS: f32 = 246.0;
/// Flutter `drawer.dart` `_kMinFlingVelocity` in dp/s
pub(super) const MIN_FLING_VELOCITY: f32 = 365.0;
/// Drag distance threshold before a horizontal drag takes over from a tap
pub(super) const DRAG_SLOP: f32 = 6.0;
/// Share of the drawer width a drag must pass to dismiss without a fling
pub(super) const DISMISS_FRACTION: f32 = 0.5;
