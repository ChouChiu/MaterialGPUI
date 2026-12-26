//! Sizes, colors and shapes of the list, per variant and design style

use crate::core::theme::Theme;
use crate::core::tokens::{
    ColorRole, Corners, ShapeKey, elevation, expanded_list as exp, list as tk, reorder_list as reo, reveal_list as rev,
};
use gpui::Hsla;

/// Shared motion and sizing constants for M3 list extensions (expandable, reorderable, swipe-reveal)
pub(super) const EXPAND_ICON_BUTTON_SIZE: f32 = 32.0;
pub(super) const EXPAND_ICON_SIZE: f32 = 20.0;
pub(super) const EXPAND_BODY_PADDING: f32 = 16.0;
pub(super) const EXPAND_TIMED_MS: f32 = 200.0;

pub(super) const REORDER_DRAG_SLOP: f32 = 4.0;
pub(super) const REORDER_LIFT_ELEVATION: f32 = elevation::LEVEL3;
pub(super) const REORDER_HANDLE_SIZE: f32 = 24.0;
pub(super) const REORDER_HANDLE_TARGET: f32 = 40.0;
pub(super) const REORDER_SLIDE_MS: f32 = 200.0;
pub(super) const REORDER_LIFT_MS: f32 = 150.0;
pub(super) const REORDER_DROP_OUTLINE_WIDTH: f32 = 1.5;

pub(super) const REVEAL_ACTION_SIZE: f32 = 48.0;
pub(super) const REVEAL_ACTION_GAP: f32 = 8.0;
pub(super) const REVEAL_ACTION_PADDING: f32 = 8.0;
pub(super) const REVEAL_ACTION_ICON_SIZE: f32 = 20.0;
pub(super) const REVEAL_DRAG_SLOP: f32 = 6.0;
pub(super) const REVEAL_OPEN_FRACTION: f32 = 0.4;
pub(super) const REVEAL_FULL_SWIPE_FRACTION: f32 = 0.65;
pub(super) const REVEAL_TIMED_MS: f32 = 200.0;

#[derive(Debug, Clone, Copy)]
pub struct ExpandableColors {
    pub container: Hsla,
    pub collapsed_icon_bg: Hsla,
    pub collapsed_icon_fg: Hsla,
    pub expanded_icon_bg: Hsla,
    pub expanded_icon_fg: Hsla,
    pub container_shape: ShapeKey,
    pub icon_shape: ShapeKey,
}

pub fn expandable_colors(theme: &Theme, segmented: bool) -> ExpandableColors {
    ExpandableColors {
        container: theme.color(if segmented { exp::EXPANDED_ITEM_SEGMENTED_CONTAINER_COLOR } else { exp::EXPANDED_ITEM_CONTAINER_COLOR }),
        collapsed_icon_bg: theme.color(exp::COLLAPSED_ITEM_TRAILING_ICON_CONTAINER_COLOR),
        collapsed_icon_fg: theme.color(exp::COLLAPSED_ITEM_TRAILING_ICON_ICON_COLOR),
        expanded_icon_bg: theme.color(exp::EXPANDED_ITEM_TRAILING_ICON_CONTAINER_COLOR),
        expanded_icon_fg: theme.color(exp::EXPANDED_ITEM_TRAILING_ICON_ICON_COLOR),
        container_shape: exp::CONTAINER_SHAPE,
        icon_shape: exp::TRAILING_ICON_SHAPE,
    }
}

#[derive(Debug, Clone, Copy)]
pub struct ReorderColors {
    pub lifted_container: Hsla,
    pub drop_zone: Hsla,
    pub label: Hsla,
    pub supporting: Hsla,
    pub overline: Hsla,
    pub leading: Hsla,
    pub trailing: Hsla,
    pub trailing_text: Hsla,
    pub lifted_shape: ShapeKey,
}

pub fn reorder_colors(theme: &Theme) -> ReorderColors {
    ReorderColors {
        lifted_container: theme.color(reo::ITEM_CONTAINER_COLOR),
        drop_zone: theme.color(reo::ITEM_DROP_ZONE_COLOR),
        label: theme.color(reo::ITEM_LABEL_TEXT_COLOR),
        supporting: theme.color(reo::ITEM_SUPPORTING_TEXT_COLOR),
        overline: theme.color(reo::ITEM_OVERLINE_COLOR),
        leading: theme.color(reo::ITEM_LEADING_ICON_COLOR),
        trailing: theme.color(reo::ITEM_TRAILING_ICON_COLOR),
        trailing_text: theme.color(reo::ITEM_TRAILING_SUPPORTING_TEXT_COLOR),
        lifted_shape: reo::ITEM_SHAPE,
    }
}

#[derive(Debug, Clone, Copy)]
pub struct RevealColors {
    pub container: Hsla,
    pub primary_bg: Hsla,
    pub primary_fg: Hsla,
    pub secondary_bg: Hsla,
    pub secondary_fg: Hsla,
    pub container_shape: ShapeKey,
    pub segmented_shape: ShapeKey,
    pub primary_shape: ShapeKey,
    pub secondary_shape: ShapeKey,
}

pub fn reveal_colors(theme: &Theme) -> RevealColors {
    RevealColors {
        container: theme.color(rev::ITEM_CONTAINER_COLOR),
        primary_bg: theme.color(rev::ITEM_ACTION_ICON_BUTTON_CONTAINER_COLOR),
        primary_fg: theme.color(rev::ITEM_ACTION_BUTTON_ICON_ICON_COLOR),
        secondary_bg: theme.color(rev::ITEM_ICON_BUTTON_CONTAINER_COLOR),
        secondary_fg: theme.color(rev::ITEM_BUTTON_ICON_ICON_COLOR),
        container_shape: rev::ITEM_CONTAINER_SHAPE,
        segmented_shape: rev::ITEM_SEGMENTED_CONTAINER_SHAPE,
        primary_shape: rev::ITEM_ICON_BUTTON_ACTION_CONTAINER_SHAPE,
        secondary_shape: rev::ITEM_ICON_BUTTON_CONTAINER_SHAPE,
    }
}

/// Container height of an item showing this many lines
pub fn item_height(lines: usize) -> f32 {
    match lines {
        0 | 1 => tk::ITEM_ONE_LINE_CONTAINER_HEIGHT,
        2 => tk::ITEM_TWO_LINE_CONTAINER_HEIGHT,
        _ => tk::ITEM_THREE_LINE_CONTAINER_HEIGHT,
    }
}

/// Corners of item `i` of `n` in a segmented list: outer corners of the first and last item
/// round to the container shape, every other corner is `inner`
pub fn segment_corners(i: usize, n: usize, inner: f32) -> Corners {
    let outer = tk::CONTAINER_SHAPE.corners().top_start;
    let top = if i == 0 { outer } else { inner };
    let bottom = if i + 1 == n { outer } else { inner };
    Corners::new(top, top, bottom, bottom)
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ItemColors {
    pub container: Hsla,
    pub headline: Hsla,
    pub supporting: Hsla,
    pub overline: Hsla,
    pub leading: Hsla,
    pub trailing: Hsla,
    pub trailing_text: Hsla,
}

pub fn item_colors(theme: &Theme, selected: bool, disabled: bool, segmented: bool) -> ItemColors {
    let c = |r: ColorRole| theme.color(r);
    let container = if selected {
        c(tk::ITEM_SELECTED_CONTAINER_COLOR)
    } else if segmented {
        c(tk::ITEM_SEGMENTED_CONTAINER_COLOR)
    } else {
        c(tk::ITEM_CONTAINER_COLOR)
    };
    if disabled {
        let fg = c(tk::ITEM_DISABLED_LABEL_TEXT_COLOR).opacity(tk::ITEM_DISABLED_LABEL_TEXT_OPACITY);
        let container = if selected {
            c(tk::ITEM_SELECTED_DISABLED_CONTAINER_COLOR).opacity(tk::ITEM_SELECTED_DISABLED_CONTAINER_OPACITY)
        } else {
            container
        };
        return ItemColors {
            container,
            headline: fg,
            supporting: c(tk::ITEM_DISABLED_SUPPORTING_TEXT_COLOR).opacity(tk::ITEM_DISABLED_SUPPORTING_TEXT_OPACITY),
            overline: c(tk::ITEM_DISABLED_OVERLINE_COLOR).opacity(tk::ITEM_DISABLED_OVERLINE_OPACITY),
            leading: c(tk::ITEM_DISABLED_LEADING_ICON_COLOR).opacity(tk::ITEM_DISABLED_LEADING_ICON_OPACITY),
            trailing: c(tk::ITEM_DISABLED_TRAILING_ICON_COLOR).opacity(tk::ITEM_DISABLED_TRAILING_ICON_OPACITY),
            trailing_text: fg,
        };
    }
    if selected {
        return ItemColors {
            container,
            headline: c(tk::ITEM_SELECTED_LABEL_TEXT_COLOR),
            supporting: c(tk::ITEM_SELECTED_SUPPORTING_TEXT_COLOR),
            overline: c(tk::ITEM_SELECTED_OVERLINE_COLOR),
            leading: c(tk::ITEM_SELECTED_LEADING_ICON_COLOR),
            trailing: c(tk::ITEM_SELECTED_TRAILING_ICON_COLOR),
            trailing_text: c(tk::ITEM_SELECTED_TRAILING_SUPPORTING_TEXT_COLOR),
        };
    }
    ItemColors {
        container,
        headline: c(tk::ITEM_LABEL_TEXT_COLOR),
        supporting: c(tk::ITEM_SUPPORTING_TEXT_COLOR),
        overline: c(tk::ITEM_OVERLINE_COLOR),
        leading: c(tk::ITEM_LEADING_ICON_COLOR),
        trailing: c(tk::ITEM_TRAILING_ICON_COLOR),
        trailing_text: c(tk::ITEM_TRAILING_SUPPORTING_TEXT_COLOR),
    }
}
