//! Sizes, colors and shapes of the time picker, per variant and design style

use crate::core::tokens::time_picker as tk;

/// Radius of the outer ring of labels: the dial's edge minus half a handle
pub const OUTER_RADIUS: f32 = tk::CLOCK_DIAL_CONTAINER_SIZE / 2.0 - tk::CLOCK_DIAL_SELECTOR_HANDLE_CONTAINER_SIZE / 2.0;
/// Radius of the inner ring of a 24 hour dial
pub const INNER_RADIUS: f32 = OUTER_RADIUS - tk::CLOCK_DIAL_SELECTOR_HANDLE_CONTAINER_SIZE + 12.0;
pub const PADDING: f32 = 24.0;
pub const HEADLINE_BOTTOM: f32 = 20.0;
pub const SELECTOR_SPACE: f32 = 12.0;
pub const DIAL_TOP: f32 = 36.0;
pub const SEPARATOR_WIDTH: f32 = 24.0;
pub const SUPPORTING_TOP: f32 = 7.0;
/// Outline of the input field being typed into
pub const FOCUS_OUTLINE: f32 = 2.0;
/// Space between the selectors and the dial of a horizontal picker
pub const HORIZONTAL_DIAL_SPACE: f32 = 52.0;
/// The row of action buttons under the dial
pub const ACTION_SPACE: f32 = 8.0;
pub const ACTIONS_SIDE_PADDING: f32 = 12.0;
pub const ACTIONS_BOTTOM: f32 = PADDING - 4.0;
/// Flutter `time_picker.dart` dial hand transition duration in ms
pub(super) const DIAL_ANIM_MS: f32 = 200.0;
/// M3 dial handle center dot diameter for non-5-minute selections
pub(super) const HANDLE_DOT_SIZE: f32 = 4.0;
