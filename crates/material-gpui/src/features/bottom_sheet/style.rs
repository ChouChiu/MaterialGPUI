//! Sizes, colors and shapes of the bottom sheet, per variant and design style

pub const MAX_WIDTH: f32 = 640.0;
pub const HANDLE_TARGET: f32 = 48.0;
/// Share of the sheet's height a drag must pass to dismiss it
pub const DISMISS_FRACTION: f32 = 0.25;
/// Downward fling velocity threshold in dp/s matching Flutter `bottom_sheet.dart` `_minFlingVelocity`
pub const MIN_FLING_VELOCITY: f32 = 700.0;
/// Space above a modal sheet at its tallest
pub const TOP_MARGIN: f32 = 72.0;
/// Top and side margins once the window is wider than [`MAX_WIDTH`]
pub const WIDE_MARGIN: f32 = 56.0;

/// Space above a modal sheet at its tallest in a window this wide
pub fn top_margin(window_width: f32) -> f32 {
    if window_width > MAX_WIDTH { WIDE_MARGIN } else { TOP_MARGIN }
}

/// Widest a sheet may be in a window this wide: full width up to 640 dp, then 56 dp side margins
pub fn max_width(window_width: f32) -> f32 {
    if window_width > MAX_WIDTH { MAX_WIDTH.min(window_width - 2.0 * WIDE_MARGIN) } else { MAX_WIDTH }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wide_windows_keep_56_dp_margins() {
        assert_eq!((top_margin(400.0), max_width(400.0)), (72.0, 640.0));
        assert_eq!((top_margin(700.0), max_width(700.0)), (56.0, 588.0));
        assert_eq!((top_margin(1280.0), max_width(1280.0)), (56.0, 640.0));
    }
}
