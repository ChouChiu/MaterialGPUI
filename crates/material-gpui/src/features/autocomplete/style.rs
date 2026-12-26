//! Sizes, colors and shapes of autocomplete / exposed dropdown menu, consuming official
//! `filled_autocomplete` and `outlined_autocomplete` token modules

use gpui::{Hsla, transparent_black};

use super::AutocompleteVariant;
use crate::core::theme::Theme;
use crate::core::tokens::{ColorRole, ShapeKey, TypeRole, filled_autocomplete as filled, outlined_autocomplete as outlined};

pub(super) const MENU_MAX_HEIGHT: f32 = 240.0;
pub(super) const MENU_GAP: f32 = 4.0;
pub(super) const MENU_ITEM_HEIGHT: f32 = 44.0;
pub(super) const MENU_SIDE_PADDING: f32 = 12.0;
pub(super) const MENU_VERTICAL_PADDING: f32 = 6.0;
pub(super) const CHEVRON_ANIM_MS: f32 = 180.0;
pub(super) const OPEN_MS: f32 = 180.0;
pub(super) const CLOSE_MS: f32 = 120.0;

#[derive(Debug, Clone, Copy)]
pub struct AutocompleteColors {
    pub menu_container: Hsla,
    pub menu_shape: ShapeKey,
    pub menu_elevation: f32,
    pub item_text: Hsla,
    pub item_selected_bg: Hsla,
    pub item_selected_text: Hsla,
    pub item_highlight_bg: Hsla,
    pub empty_text: Hsla,
    pub label_font: TypeRole,
    pub supporting_font: TypeRole,
    pub trailing_icon_size: f32,
}

pub fn colors(theme: &Theme, variant: AutocompleteVariant) -> AutocompleteColors {
    let c = |r: ColorRole| theme.color(r);
    match variant {
        AutocompleteVariant::Filled => AutocompleteColors {
            menu_container: c(filled::MENU_CONTAINER_COLOR),
            menu_shape: filled::MENU_CONTAINER_SHAPE,
            menu_elevation: filled::MENU_CONTAINER_ELEVATION,
            item_text: c(filled::INPUT_TEXT_COLOR),
            item_selected_bg: c(ColorRole::SecondaryContainer),
            item_selected_text: c(ColorRole::OnSecondaryContainer),
            item_highlight_bg: c(ColorRole::OnSurface).opacity(0.08),
            empty_text: c(filled::SUPPORTING_TEXT_COLOR),
            label_font: filled::INPUT_TEXT_FONT,
            supporting_font: filled::SUPPORTING_TEXT_FONT,
            trailing_icon_size: filled::TRAILING_ICON_SIZE,
        },
        AutocompleteVariant::Outlined => AutocompleteColors {
            menu_container: c(outlined::MENU_CONTAINER_COLOR),
            menu_shape: outlined::MENU_CONTAINER_SHAPE,
            menu_elevation: outlined::MENU_CONTAINER_ELEVATION,
            item_text: c(outlined::INPUT_TEXT_COLOR),
            item_selected_bg: c(ColorRole::SecondaryContainer),
            item_selected_text: c(ColorRole::OnSecondaryContainer),
            item_highlight_bg: c(ColorRole::OnSurface).opacity(0.08),
            empty_text: c(outlined::SUPPORTING_TEXT_COLOR),
            label_font: outlined::INPUT_TEXT_FONT,
            supporting_font: outlined::SUPPORTING_TEXT_FONT,
            trailing_icon_size: outlined::TRAILING_ICON_SIZE,
        },
    }
}

pub(super) fn menu_item_bg(selected: bool, highlighted: bool, col: &AutocompleteColors) -> Hsla {
    if selected {
        col.item_selected_bg
    } else if highlighted {
        col.item_highlight_bg
    } else {
        transparent_black()
    }
}
