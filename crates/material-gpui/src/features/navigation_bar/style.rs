//! Sizes, colors and shapes of the navigation bar, per variant and design style

use crate::core::theme::Theme;
use crate::core::tokens::{ColorRole, navigation_bar as bar};
use gpui::Hsla;

/// Baseline bar measurements from the spec, the token set carries the expressive ones
pub const BASELINE_HEIGHT: f32 = 80.0;
pub const BASELINE_INDICATOR_WIDTH: f32 = 64.0;
pub const BASELINE_ACTIVE_LABEL: ColorRole = ColorRole::OnSurface;
/// How far a large badge reaches past the icon's end in a horizontal item
pub const BADGE_OVERHANG: f32 = 8.0;
/// Space between horizontal items, which hug their indicators
pub const HORIZONTAL_ITEM_SPACE: f32 = 8.0;
/// Flutter `navigation_bar.dart` indicator expand and fade durations
pub(super) const INDICATOR_SCALE_MS: f32 = 500.0;
pub(super) const INDICATOR_FADE_MS: f32 = 100.0;

/// Colors of a destination
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DestinationColors {
    pub indicator: Hsla,
    pub icon: Hsla,
    pub label: Hsla,
}

pub fn destination_colors(theme: &Theme, active: bool) -> DestinationColors {
    let c = |r: ColorRole| theme.color(r);
    let label = if !active {
        c(bar::ITEM_INACTIVE_LABEL_TEXT_COLOR)
    } else if theme.style.is_expressive() {
        c(bar::ITEM_ACTIVE_LABEL_TEXT_COLOR)
    } else {
        c(BASELINE_ACTIVE_LABEL)
    };
    DestinationColors {
        indicator: c(bar::ITEM_ACTIVE_INDICATOR_COLOR),
        icon: c(if active { bar::ITEM_ACTIVE_ICON_COLOR } else { bar::ITEM_INACTIVE_ICON_COLOR }),
        label,
    }
}
