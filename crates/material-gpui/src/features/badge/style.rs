//! Sizes, colors and shapes of the badge, per variant and design style

/// Padding beside a large badge's label, from the spec's measurements
pub(super) const LARGE_SIDE_SPACE: f32 = 4.0;
/// Size of the icon a badge is placed on
pub(super) const ANCHOR_SIZE: f32 = 24.0;
/// A dot starts 6 dp before the anchor's end and overlaps its top by as much, Compose `BadgeOffset`
pub(super) const DOT_OVERLAP: f32 = 6.0;
/// A large badge starts 12 dp before the anchor's end, Compose `BadgeWithContentHorizontalOffset`
pub(super) const LARGE_HORIZONTAL_OFFSET: f32 = 12.0;
/// and overlaps its top by 14 dp, Compose `BadgeWithContentVerticalOffset`
pub(super) const LARGE_VERTICAL_OVERLAP: f32 = 14.0;
