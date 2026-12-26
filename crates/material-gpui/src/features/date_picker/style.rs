//! Sizes, colors and shapes of the date picker, per variant and design style

use crate::core::tokens::ShapeKey;

pub const CELL: f32 = 48.0;
pub const SIDE_PADDING: f32 = 12.0;
pub const NAV_HEIGHT: f32 = 48.0;
pub const YEAR_GRID_HEIGHT: f32 = 288.0;
pub const DOCKED_SHAPE: ShapeKey = ShapeKey::CornerLarge;
pub const HEADER_START: f32 = 24.0;
/// The month and year toggle above the grid: a 40 dp pill with the label and a drop-down arrow
pub const TOGGLE_HEIGHT: f32 = 40.0;
pub const TOGGLE_PADDING: f32 = 12.0;
pub const TOGGLE_ICON_SPACE: f32 = 4.0;
/// The year menu lays years out in three columns across the seven day columns
pub const YEAR_COLUMN_WIDTH: f32 = 7.0 * CELL / 3.0;
pub const YEAR_VERTICAL_PADDING: f32 = 8.0;
/// Space above and below the content of a modal picker's header
pub const HEADER_TOP: f32 = 16.0;
pub const HEADER_BOTTOM: f32 = 12.0;
/// Space above and below the text field of a date input
pub const INPUT_TOP: f32 = 16.0;
pub const INPUT_BOTTOM: f32 = 24.0;
/// Space between the action buttons
pub const ACTION_SPACE: f32 = 8.0;
/// Flutter `calendar_date_picker.dart` month slide and year-toggle animation parameters
pub(super) const MONTH_SLIDE_DP: f32 = 20.0;
pub(super) const TRANSITION_MS: f32 = 200.0;
