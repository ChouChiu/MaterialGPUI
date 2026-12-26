//! Sizes, colors and shapes of the app bar, per variant and design style

use super::TopAppBarSize;
use crate::core::tokens::{
    TypeRole, app_bar as tk, app_bar_large as large, app_bar_large_flexible as large_flex, app_bar_medium as medium,
    app_bar_medium_flexible as medium_flex, app_bar_small as small,
};

pub const ROW_HEIGHT: f32 = small::CONTAINER_HEIGHT;
pub const TITLE_START: f32 = 16.0;
/// Space between a navigation icon slot and the title
pub const NAV_TITLE_SPACE: f32 = 4.0;
/// Width of one leading or trailing icon button slot (48 dp touch target)
pub const ACTION_SLOT_WIDTH: f32 = 48.0;
/// Horizontal padding inside a search app bar container
pub const SEARCH_TEXT_PADDING: f32 = 16.0;
pub const MEDIUM_TITLE_BOTTOM: f32 = 24.0;
pub const LARGE_TITLE_BOTTOM: f32 = 28.0;
/// Space below the title block of an expressive flexible bar
pub const FLEXIBLE_TITLE_BOTTOM: f32 = 20.0;
/// Space before the first action and after the last one on a bottom app bar, and before its FAB
pub const BOTTOM_START: f32 = 4.0;
pub const BOTTOM_END: f32 = 16.0;
/// Flutter `app_bar.dart` scrolled-under container transition duration
pub(super) const SCROLLED_UNDER_MS: f32 = 200.0;

/// Symmetric horizontal inset for a center-aligned title so it stays centered on the bar without
/// colliding with leading navigation or trailing actions
pub fn center_title_inset(has_nav: bool, action_count: usize) -> f32 {
    let leading = if has_nav { tk::LEADING_SPACE + ACTION_SLOT_WIDTH + NAV_TITLE_SPACE } else { TITLE_START };
    let trailing = if action_count > 0 {
        tk::TRAILING_SPACE + action_count as f32 * ACTION_SLOT_WIDTH + (action_count - 1) as f32 * tk::ICON_BUTTON_SPACE + NAV_TITLE_SPACE
    } else {
        TITLE_START
    };
    leading.max(trailing)
}

/// Expanded height, title role, subtitle role and title bottom space of a top app bar
pub fn metrics(size: TopAppBarSize, expressive: bool, subtitle: bool) -> (f32, TypeRole, TypeRole, f32) {
    match (size, expressive) {
        (TopAppBarSize::Small | TopAppBarSize::CenterAligned, _) => (ROW_HEIGHT, small::TITLE_FONT, small::SUBTITLE_FONT, 0.0),
        (TopAppBarSize::Search, _) => (ROW_HEIGHT, small::SEARCH_LABEL_TEXT_FONT, small::SUBTITLE_FONT, 0.0),
        (TopAppBarSize::Medium, false) => (medium::CONTAINER_HEIGHT, medium::TITLE_FONT, small::SUBTITLE_FONT, MEDIUM_TITLE_BOTTOM),
        (TopAppBarSize::Large, false) => (large::CONTAINER_HEIGHT, large::TITLE_FONT, small::SUBTITLE_FONT, LARGE_TITLE_BOTTOM),
        (TopAppBarSize::Medium, true) => (
            if subtitle { medium_flex::LARGE_CONTAINER_HEIGHT } else { medium_flex::CONTAINER_HEIGHT },
            medium_flex::TITLE_FONT,
            medium_flex::SUBTITLE_FONT,
            FLEXIBLE_TITLE_BOTTOM,
        ),
        (TopAppBarSize::Large, true) => (
            if subtitle { large_flex::LARGE_CONTAINER_HEIGHT } else { large_flex::CONTAINER_HEIGHT },
            large_flex::TITLE_FONT,
            large_flex::SUBTITLE_FONT,
            FLEXIBLE_TITLE_BOTTOM,
        ),
    }
}
