//! Sizes, colors and shapes of autocomplete / exposed dropdown menu, consuming official
//! `filled_autocomplete` and `outlined_autocomplete` token modules

use gpui::{Hsla, transparent_black};

use super::AutocompleteVariant;
use crate::core::theme::Theme;
use crate::core::tokens::{
    ColorRole, ShapeKey, TypeRole, filled_autocomplete as filled, outlined_autocomplete as outlined, segmented_menu as seg, state_layer,
};

pub(super) const MENU_MAX_HEIGHT: f32 = 240.0;
pub(super) const MENU_GAP: f32 = 4.0;
/// M3 baseline menu item height (48 dp) vs M3E segmented menu item height (44 dp)
pub(super) const BASELINE_MENU_ITEM_HEIGHT: f32 = 48.0;
pub(super) const EXPRESSIVE_MENU_ITEM_HEIGHT: f32 = seg::ITEM;
pub(super) const MENU_SIDE_PADDING: f32 = 12.0;
/// M3 baseline menu vertical padding (8 dp) vs M3E group padding (4 dp)
pub(super) const BASELINE_MENU_VERTICAL_PADDING: f32 = 8.0;
pub(super) const EXPRESSIVE_MENU_VERTICAL_PADDING: f32 = seg::GROUP_PADDING;
/// Shadow clearance around the reveal clip, matching `DropdownMenu`
pub(super) const REVEAL_SHADOW: f32 = 16.0;
pub(super) const CHEVRON_ANIM_MS: f32 = 180.0;
pub(super) const OPEN_MS: f32 = 180.0;
pub(super) const CLOSE_MS: f32 = 120.0;

#[derive(Debug, Clone, Copy)]
pub struct AutocompleteColors {
    pub menu_container: Hsla,
    pub menu_shape: ShapeKey,
    pub menu_elevation: f32,
    pub item_height: f32,
    pub vertical_padding: f32,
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
    let expressive = theme.style.is_expressive();
    let item_height = if expressive { EXPRESSIVE_MENU_ITEM_HEIGHT } else { BASELINE_MENU_ITEM_HEIGHT };
    let vertical_padding = if expressive { EXPRESSIVE_MENU_VERTICAL_PADDING } else { BASELINE_MENU_VERTICAL_PADDING };
    let highlight = c(ColorRole::OnSurface).opacity(state_layer::HOVER_OPACITY);
    let (selected_bg, selected_text) = if expressive {
        (c(ColorRole::TertiaryContainer), c(ColorRole::OnTertiaryContainer))
    } else {
        (c(ColorRole::SecondaryContainer), c(ColorRole::OnSecondaryContainer))
    };
    match variant {
        AutocompleteVariant::Filled => AutocompleteColors {
            menu_container: c(filled::MENU_CONTAINER_COLOR),
            menu_shape: if expressive { seg::CONTAINER_SHAPE } else { filled::MENU_CONTAINER_SHAPE },
            menu_elevation: filled::MENU_CONTAINER_ELEVATION,
            item_height,
            vertical_padding,
            item_text: c(filled::INPUT_TEXT_COLOR),
            item_selected_bg: selected_bg,
            item_selected_text: selected_text,
            item_highlight_bg: highlight,
            empty_text: c(filled::SUPPORTING_TEXT_COLOR),
            label_font: filled::INPUT_TEXT_FONT,
            supporting_font: filled::SUPPORTING_TEXT_FONT,
            trailing_icon_size: filled::TRAILING_ICON_SIZE,
        },
        AutocompleteVariant::Outlined => AutocompleteColors {
            menu_container: c(outlined::MENU_CONTAINER_COLOR),
            menu_shape: if expressive { seg::CONTAINER_SHAPE } else { outlined::MENU_CONTAINER_SHAPE },
            menu_elevation: outlined::MENU_CONTAINER_ELEVATION,
            item_height,
            vertical_padding,
            item_text: c(outlined::INPUT_TEXT_COLOR),
            item_selected_bg: selected_bg,
            item_selected_text: selected_text,
            item_highlight_bg: highlight,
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
