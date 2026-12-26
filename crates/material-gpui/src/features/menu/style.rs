//! Sizes, colors and shapes of the menu, per variant and design style

use super::MenuColors;
use crate::core::motion::{Curve, TimedSpec};
use crate::core::theme::Theme;
use crate::core::tokens::{
    ColorRole, Corners, Easing, ShapeKey, menu as base, motion, segmented_menu as seg, standard_menu as std_menu, vibrant_menu as vib,
};
use gpui::Hsla;

/// Baseline measurements from the spec table, which the baseline token set does not carry
pub const MIN_WIDTH: f32 = 112.0;
pub const MAX_WIDTH: f32 = 280.0;
pub const BASELINE_ITEM_HEIGHT: f32 = 48.0;
pub const BASELINE_SIDE_PADDING: f32 = 12.0;
pub const BASELINE_ICON_SIZE: f32 = 24.0;
pub const BASELINE_ITEM_GAP: f32 = 12.0;
/// Space above and below the item list and around dividers
pub const BASELINE_VERTICAL_PADDING: f32 = 8.0;
/// MenuBar desktop metrics aligned with Flutter `menu_anchor.dart`
pub(super) const MENUBAR_HEIGHT: f32 = 40.0;
pub(super) const MENUBAR_PADDING: f32 = 4.0;
pub(super) const MENUBAR_ITEM_HEIGHT: f32 = 32.0;
pub(super) const MENUBAR_ITEM_PADDING: f32 = 12.0;
pub(super) const MENUBAR_ITEM_GAP: f32 = 2.0;
pub(super) const MENUBAR_CONTAINER_COLOR: ColorRole = ColorRole::SurfaceContainerLow;
pub(super) const MENUBAR_SHAPE: ShapeKey = ShapeKey::CornerSmall;
pub(super) const SUBMENU_OFFSET: f32 = 4.0;
/// How far the opening clip of a dropdown menu reaches past the menu, enough for its level 2 shadow
pub(super) const REVEAL_SHADOW: f32 = 16.0;
// Flutter's animated MenuAnchor timed spec (Md3) paired with M3e FastSpatial spring via `style_presence`
pub(super) const OPEN_MS: f32 = motion::DURATION_LONG2;
pub(super) const CLOSE_MS: f32 = motion::DURATION_SHORT3;
const OPEN_HEIGHT: Easing = Easing::new(0.3, 0.0, 0.0, 1.0);
const CLOSED_HEIGHT: f32 = 0.35;

pub(super) const MENU_TIMED: TimedSpec =
    TimedSpec::asymmetric(OPEN_MS, CLOSE_MS, Curve::Cubic(OPEN_HEIGHT), Curve::Cubic(motion::EASING_EMPHASIZED_ACCELERATE_CUBIC_BEZIER));

pub(super) fn panel_motion(progress: f32, entering: bool) -> (f32, f32) {
    let p = progress.clamp(0.0, 1.0);
    let height = if entering { p } else { CLOSED_HEIGHT + (1.0 - CLOSED_HEIGHT) * p };
    let opacity = (p * 2.0).min(1.0);
    (height, opacity)
}

/// Each entry fades progressively across the menu's open/close progress
pub(super) fn entry_opacity(progress: f32, entering: bool, index: usize, count: usize) -> f32 {
    let p = progress.clamp(0.0, 1.0);
    let fraction = index as f32 / count.saturating_sub(1).max(1) as f32;
    let span = if entering { 0.5 } else { 1.0 / 3.0 };
    ((p - fraction * span) / span).clamp(0.0, 1.0)
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ItemColors {
    pub container: Hsla,
    pub label: Hsla,
    pub supporting: Hsla,
    pub leading: Hsla,
    pub trailing: Hsla,
}

/// Container color and item colors of a menu
pub fn colors(theme: &Theme, expressive: bool, scheme: MenuColors, selected: bool, disabled: bool) -> (Hsla, ItemColors) {
    let c = |r: ColorRole| theme.color(r);
    let none = gpui::transparent_black();
    let (container, mut item) = match (expressive, scheme) {
        (false, _) => (
            c(base::CONTAINER_COLOR),
            if selected {
                ItemColors {
                    container: c(ColorRole::SecondaryContainer),
                    label: c(ColorRole::OnSecondaryContainer),
                    supporting: c(ColorRole::OnSecondaryContainer),
                    leading: c(ColorRole::OnSecondaryContainer),
                    trailing: c(ColorRole::OnSecondaryContainer),
                }
            } else {
                ItemColors {
                    container: none,
                    label: c(std_menu::ITEM_LABEL_TEXT_COLOR),
                    supporting: c(std_menu::ITEM_SUPPORTING_TEXT_COLOR),
                    leading: c(std_menu::ITEM_LEADING_ICON_COLOR),
                    trailing: c(std_menu::ITEM_TRAILING_ICON_COLOR),
                }
            },
        ),
        (true, MenuColors::Standard) => (
            c(std_menu::CONTAINER_COLOR),
            if selected {
                ItemColors {
                    container: c(std_menu::ITEM_SELECTED_CONTAINER_COLOR),
                    label: c(std_menu::ITEM_SELECTED_LABEL_TEXT_COLOR),
                    supporting: c(std_menu::ITEM_SELECTED_SUPPORTING_TEXT_COLOR),
                    leading: c(std_menu::ITEM_SELECTED_LEADING_ICON_COLOR),
                    trailing: c(std_menu::ITEM_SELECTED_TRAILING_ICON_COLOR),
                }
            } else {
                ItemColors {
                    container: none,
                    label: c(std_menu::ITEM_LABEL_TEXT_COLOR),
                    supporting: c(std_menu::ITEM_SUPPORTING_TEXT_COLOR),
                    leading: c(std_menu::ITEM_LEADING_ICON_COLOR),
                    trailing: c(std_menu::ITEM_TRAILING_ICON_COLOR),
                }
            },
        ),
        (true, MenuColors::Vibrant) => (
            c(vib::CONTAINER_COLOR),
            if selected {
                ItemColors {
                    container: c(vib::ITEM_SELECTED_CONTAINER_COLOR),
                    label: c(vib::ITEM_SELECTED_LABEL_TEXT_COLOR),
                    supporting: c(vib::ITEM_SELECTED_SUPPORTING_TEXT_COLOR),
                    leading: c(vib::ITEM_SELECTED_LEADING_ICON_COLOR),
                    trailing: c(vib::ITEM_SELECTED_TRAILING_ICON_COLOR),
                }
            } else {
                ItemColors {
                    container: none,
                    label: c(vib::ITEM_LABEL_TEXT_COLOR),
                    supporting: c(vib::ITEM_SUPPORTING_TEXT_COLOR),
                    leading: c(vib::ITEM_LEADING_ICON_COLOR),
                    trailing: c(vib::ITEM_TRAILING_ICON_COLOR),
                }
            },
        ),
    };
    if disabled {
        let (role, opacity) = match (expressive, scheme) {
            (true, MenuColors::Vibrant) => (vib::ITEM_DISABLED_LABEL_TEXT_COLOR, vib::ITEM_DISABLED_LABEL_TEXT_OPACITY),
            _ => (std_menu::ITEM_DISABLED_LABEL_TEXT_COLOR, std_menu::ITEM_DISABLED_LABEL_TEXT_OPACITY),
        };
        let fg = c(role).opacity(opacity);
        item = ItemColors {
            container: item.container.opacity(item.container.a * opacity),
            label: fg,
            supporting: fg,
            leading: fg,
            trailing: fg,
        };
    }
    (container, item)
}

/// Corners of item `i` of `n` in one group of a vertical menu
pub fn item_corners(i: usize, n: usize, selected: bool) -> Corners {
    if selected {
        return seg::ITEM_SELECTED_SHAPE.corners();
    }
    let inner = seg::ITEM_SHAPE.corners().top_start;
    let first = seg::ITEM_FIRST_CHILD_SHAPE.corners().top_start;
    let last = seg::ITEM_LAST_CHILD_SHAPE.corners().top_start;
    let top = if i == 0 { first } else { inner };
    let bottom = if i + 1 == n { last } else { inner };
    Corners::new(top, top, bottom, bottom)
}

/// Corners of group `g` of `n` groups: the container shape outside, small corners at the gaps
pub fn group_corners(g: usize, n: usize) -> Corners {
    let outer = seg::CONTAINER_SHAPE.corners().top_start;
    let inner = seg::INACTIVE_CONTAINER_SHAPE.corners().top_start;
    let top = if g == 0 { outer } else { inner };
    let bottom = if g + 1 == n { outer } else { inner };
    Corners::new(top, top, bottom, bottom)
}
