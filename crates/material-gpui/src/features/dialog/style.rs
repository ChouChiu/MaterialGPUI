//! Sizes, colors and shapes of the dialog, per variant and design style

use crate::core::motion::{Curve, TimedSpec, curve};
use crate::core::tokens::{Easing, motion};

pub const MIN_WIDTH: f32 = 280.0;
pub const MAX_WIDTH: f32 = 560.0;
pub const PADDING: f32 = 24.0;
pub const ICON_SPACE: f32 = 16.0;
pub const HEADLINE_SPACE: f32 = 16.0;
pub const ACTIONS_TOP: f32 = 24.0;
pub const ACTION_SPACE: f32 = 8.0;
/// How far a dialog rises while it fades in
pub const ENTER_RISE: f32 = 16.0;
pub const FULL_SCREEN_HEADER_HEIGHT: f32 = 56.0;
/// Space kept between a basic dialog and the window edges
pub const WINDOW_MARGIN: f32 = 48.0;
/// Space beside and between the close button, headline and action of a full-screen header: with
/// the 40 dp button's own 8 dp, its icon sits 16 dp from the edge and 16 dp before the headline, as
/// the full-screen measurements diagram shows
pub const FULL_SCREEN_HEADER_SPACE: f32 = 8.0;

pub(super) const BASIC_TIMED: TimedSpec = TimedSpec::symmetric(motion::DURATION_SHORT3, Curve::Cubic(Easing::new(0.0, 0.0, 0.58, 1.0)));
pub(super) const FULL_SCREEN_TIMED: TimedSpec =
    TimedSpec::asymmetric(motion::DURATION_MEDIUM2, motion::DURATION_SHORT4, curve::EMPHASIZED_DECELERATE, curve::EMPHASIZED_ACCELERATE);
