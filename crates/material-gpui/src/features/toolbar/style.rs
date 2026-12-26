//! Sizes, colors and shapes of the toolbar, per variant and design style

use super::ToolbarColors;
use crate::core::theme::Theme;
use crate::core::tokens::{ColorRole, TypeRole, floating_toolbar_fab as fab, standard_toolbar as standard, vibrant_toolbar as vibrant};
use gpui::Hsla;

/// Space between a floating toolbar and its FAB
pub const FAB_SPACE: f32 = fab::BETWEEN_SPACE;
/// Width assumed per docked item when capping the spacing: a 48 dp icon button target
pub const MAX_ITEM_WIDTH: f32 = 48.0;
/// Height of a navigation/tab pill item inside a floating toolbar
pub const NAV_ITEM_HEIGHT: f32 = 48.0;
/// Horizontal padding of an icon-only or labelled nav item
pub const NAV_ITEM_MIN_WIDTH: f32 = 48.0;
pub const NAV_ITEM_SIDE_PADDING: f32 = 16.0;
pub const NAV_ICON_SIZE: f32 = 24.0;
pub const NAV_ICON_LABEL_SPACE: f32 = 8.0;
pub const NAV_LABEL_FONT: TypeRole = TypeRole::LabelLarge;
/// Baseline transition duration for floating toolbar selection and expand/collapse
pub(super) const TRANSITION_MS: f32 = 200.0;

/// Icon color role for buttons on a toolbar with these colors, for `IconButton::content_color`
pub fn vibrant_content(colors: ToolbarColors) -> Option<ColorRole> {
    match colors {
        ToolbarColors::Standard => None,
        ToolbarColors::Vibrant => Some(vibrant::ICON_COLOR),
    }
}

pub(super) fn container(theme: &Theme, colors: ToolbarColors) -> Hsla {
    theme.color(match colors {
        ToolbarColors::Standard => standard::CONTAINER_COLOR,
        ToolbarColors::Vibrant => vibrant::CONTAINER_COLOR,
    })
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct NavColors {
    pub selected_bg: Hsla,
    pub selected_icon: Hsla,
    pub selected_label: Hsla,
    pub icon: Hsla,
    pub label: Hsla,
}

pub(super) fn nav_colors(theme: &Theme, colors: ToolbarColors) -> NavColors {
    let c = |r: ColorRole| theme.color(r);
    match colors {
        ToolbarColors::Standard => NavColors {
            selected_bg: c(standard::SELECTED_BUTTON_CONTAINER_COLOR),
            selected_icon: c(standard::SELECTED_ICON_COLOR),
            selected_label: c(standard::SELECTED_LABEL_TEXT_COLOR),
            icon: c(standard::ICON_COLOR),
            label: c(standard::LABEL_TEXT_COLOR),
        },
        ToolbarColors::Vibrant => NavColors {
            selected_bg: c(vibrant::SELECTED_BUTTON_CONTAINER_COLOR),
            selected_icon: c(vibrant::SELECTED_ICON_COLOR),
            selected_label: c(vibrant::SELECTED_LABEL_TEXT_COLOR),
            icon: c(vibrant::ICON_COLOR),
            label: c(vibrant::LABEL_TEXT_COLOR),
        },
    }
}
