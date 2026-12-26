//! Sizes, colors and shapes of the search, per variant and design style

use crate::core::tokens::{Easing, ShapeKey, divider, motion};
pub const SIDE_PADDING: f32 = 16.0;
pub const ICON_TEXT_SPACE: f32 = 16.0;
/// Width of the bar and of a docked view, the spec's 360 dp minimum
pub const MIN_WIDTH: f32 = 360.0;
/// Space below the last suggestion of a docked view
pub const VIEW_BOTTOM: f32 = 8.0;
/// Space beside and between icon buttons, whose 48 dp targets carry their own margin
pub const ICON_BUTTON_SPACE: f32 = 4.0;
/// Touch target around the trailing avatar
pub const AVATAR_TARGET: f32 = 48.0;
/// Height of the line between the search view's header and its results
pub const DIVIDER_THICKNESS: f32 = divider::THICKNESS;
/// Height limits of a docked view, from the spec's measurements table and Compose
/// `DockedExpandedTableMinHeight`, `DockedExpandedTableMaxHeightScreenRatio` and
/// `DockedExpandedWithGapTableMaxHeightScreenRatio`
pub const DOCKED_MIN_HEIGHT: f32 = 240.0;
pub const DOCKED_MAX_HEIGHT_RATIO: f32 = 2.0 / 3.0;
pub const DOCKED_CONTAINED_MAX_HEIGHT_RATIO: f32 = 0.5;
/// Gap between the bar and the results box of the contained style, Compose `dockedDropdownGapSize`
pub const DOCKED_DROPDOWN_GAP: f32 = 2.0;
/// Corners of the results box of the contained style, Compose `dockedDropdownShape` (12 dp)
pub const DOCKED_DROPDOWN_SHAPE: ShapeKey = ShapeKey::CornerMedium;
/// How far the opening clip of the contained dropdown reaches past it, enough for its level 3 shadow
pub(super) const DOCKED_DROPDOWN_SHADOW: f32 = 24.0;

// Flutter SearchAnchor runs a 600 ms controller with a two-part emphasized curve
pub(super) const TRANSITION_MS: f32 = motion::DURATION_LONG4;

pub(super) fn emphasized(t: f32) -> f32 {
    const X: f32 = 0.166666;
    const Y: f32 = 0.4;
    if t < X {
        Y * Easing::new(0.05 / X, 0.0, 0.133333 / X, 0.06 / Y).apply(t / X)
    } else {
        Y + (1.0 - Y)
            * Easing::new((0.208333 - X) / (1.0 - X), (0.82 - Y) / (1.0 - Y), (0.25 - X) / (1.0 - X), 1.0).apply((t - X) / (1.0 - X))
    }
}

pub(super) fn reveal(t: f32, start: f32, end: f32) -> f32 {
    ((t * TRANSITION_MS - start) / (end - start)).clamp(0.0, 1.0)
}
