//! Sizes, colors and shapes of the tooltip, per variant and design style

use std::time::Duration;

use crate::core::tokens::plain_tooltip as plain;

/// Hover time before a tooltip opens, Compose `BasicTooltipDefaults.TooltipDuration` for pointers
pub const SHOW_DELAY: Duration = Duration::from_millis(500);
/// Time a rich tooltip waits after the pointer leaves, so it can be reached
pub const HIDE_GRACE: Duration = Duration::from_millis(300);
pub const ANCHOR_SPACE: f32 = plain::GAP_TRIGGER;
pub const PLAIN_HEIGHT: f32 = plain::MIN_HEIGHT;
pub const PLAIN_PADDING: f32 = plain::PADDING_HORIZONTAL;
pub const PLAIN_MAX_WIDTH: f32 = plain::MAX_WIDTH;
pub const RICH_TOP: f32 = 12.0;
pub const RICH_BOTTOM: f32 = 8.0;
pub const RICH_SIDE: f32 = 16.0;
pub const RICH_MAX_WIDTH: f32 = 320.0;
/// Space between the subhead and the supporting text, and above the actions
pub(super) const RICH_TEXT_SPACE: f32 = 4.0;
/// Space above and below the text of a plain tooltip, which centers one line in its height
pub const PLAIN_VERTICAL_PADDING: f32 = plain::PADDING_VERTICAL;
/// Flutter `tooltip.dart` fade-in and fade-out durations
pub(super) const FADE_IN_MS: f32 = 150.0;
pub(super) const FADE_OUT_MS: f32 = 75.0;
