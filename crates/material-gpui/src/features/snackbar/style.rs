//! Sizes, colors and shapes of the snackbar, per variant and design style

use std::time::Duration;

pub const MIN_WIDTH: f32 = 344.0;
pub const MAX_WIDTH: f32 = 672.0;
pub const START_PADDING: f32 = 16.0;
pub const END_PADDING: f32 = 8.0;
/// End padding with a close button: its 24 dp icon sits 12 dp from the end, as the measurements
/// diagram shows, and the 40 dp button already keeps 8 dp around its icon
pub const END_PADDING_WITH_CLOSE: f32 = 4.0;
pub const BOTTOM_MARGIN: f32 = 16.0;
/// Space above and below the message: a 20 dp line centred in the 48 dp container
pub const MESSAGE_VERTICAL_PADDING: f32 = 14.0;
/// Durations of Flutter `SnackBar` / Compose `SnackbarDuration`
pub const SHORT: Duration = Duration::from_millis(4000);
pub const LONG: Duration = Duration::from_millis(10000);
/// Space between the message and the action, and below the action of a two-line snackbar
pub const ACTION_SPACE: f32 = 4.0;
/// Flutter `snack_bar.dart` `_snackBarTransitionDuration`
pub(super) const TRANSITION_MS: f32 = 250.0;
/// Horizontal swipe distance fraction and fling velocity (dp/s) to dismiss (Flutter `Dismissible`)
pub(super) const SWIPE_DISMISS_FRACTION: f32 = 0.35;
pub(super) const SWIPE_MIN_FLING_VELOCITY: f32 = 500.0;
pub(super) const SWIPE_SLOP: f32 = 6.0;
