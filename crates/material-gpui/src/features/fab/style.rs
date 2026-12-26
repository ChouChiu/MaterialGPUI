//! Sizes, colors and shapes of the fab, per variant and design style

use super::{ExtendedFabSize, FabColor, FabSize};
use crate::core::style::DesignStyle;
use crate::core::tokens::{
    ColorRole, ShapeKey, TypeRole, elevation, extended_fab_large as efl, extended_fab_medium as efm, extended_fab_primary as ef_primary,
    extended_fab_primary_container as ef_pc, extended_fab_secondary_container as ef_sc, extended_fab_small as efs, fab_baseline as base,
    fab_large as lg, fab_medium as md, fab_menu_primary_container as fm_pc, fab_menu_secondary_container as fm_sc,
    fab_menu_tertiary_container as fm_tc, fab_primary as fp, fab_primary_container as pc, fab_secondary as fs,
    fab_secondary_container as sc, fab_small as sm, fab_tertiary as ft,
};

/// Container and icon/label color roles for a FAB, resolved from official token modules
pub fn fab_color_roles(color: FabColor) -> (ColorRole, ColorRole) {
    match color {
        FabColor::PrimaryContainer => (pc::CONTAINER_COLOR, pc::ICON_COLOR),
        FabColor::SecondaryContainer => (sc::CONTAINER_COLOR, sc::ICON_COLOR),
        FabColor::TertiaryContainer => (ColorRole::TertiaryContainer, ColorRole::OnTertiaryContainer),
        FabColor::Primary => (fp::CONTAINER_COLOR, fp::ICON_COLOR),
        FabColor::Secondary => (fs::CONTAINER_COLOR, fs::ICON_COLOR),
        FabColor::Tertiary => (ft::CONTAINER_COLOR, ft::ICON_COLOR),
    }
}

/// Container and label color roles for an extended FAB, resolved from official token modules
pub fn extended_fab_color_roles(color: FabColor) -> (ColorRole, ColorRole) {
    match color {
        FabColor::PrimaryContainer => (ef_pc::CONTAINER_COLOR, ef_pc::LABEL_TEXT_COLOR),
        FabColor::SecondaryContainer => (ef_sc::CONTAINER_COLOR, ef_sc::LABEL_TEXT_COLOR),
        FabColor::TertiaryContainer => (ColorRole::TertiaryContainer, ColorRole::OnTertiaryContainer),
        FabColor::Primary => (ef_primary::CONTAINER_COLOR, ef_primary::LABEL_TEXT_COLOR),
        FabColor::Secondary => (fs::CONTAINER_COLOR, fs::ICON_COLOR),
        FabColor::Tertiary => (ft::CONTAINER_COLOR, ft::ICON_COLOR),
    }
}

/// Container, icon/label and hovered/pressed elevation of FAB menu items for each color family
pub fn fab_menu_item_roles(color: FabColor) -> (ColorRole, ColorRole, f32, f32) {
    match color {
        FabColor::SecondaryContainer | FabColor::Secondary => (
            fm_sc::LIST_ITEM_CONTAINER_COLOR,
            fm_sc::LIST_ITEM_LABEL_TEXT_COLOR,
            fm_sc::LIST_ITEM_HOVERED_CONTAINER_ELEVATION,
            fm_sc::LIST_ITEM_PRESSED_CONTAINER_ELEVATION,
        ),
        FabColor::TertiaryContainer | FabColor::Tertiary => (
            fm_tc::LIST_ITEM_CONTAINER_COLOR,
            fm_tc::LIST_ITEM_LABEL_TEXT_COLOR,
            fm_tc::LIST_ITEM_HOVERED_CONTAINER_ELEVATION,
            fm_tc::LIST_ITEM_PRESSED_CONTAINER_ELEVATION,
        ),
        _ => (
            fm_pc::LIST_ITEM_CONTAINER_COLOR,
            fm_pc::LIST_ITEM_LABEL_TEXT_COLOR,
            fm_pc::LIST_ITEM_HOVERED_CONTAINER_ELEVATION,
            fm_pc::LIST_ITEM_PRESSED_CONTAINER_ELEVATION,
        ),
    }
}

/// Resting, hovered and pressed elevation in dp; lowered FABs sit on busy surfaces
pub(super) fn elevations(lowered: bool) -> (f32, f32, f32) {
    if lowered {
        (elevation::LEVEL1, elevation::LEVEL2, elevation::LEVEL1)
    } else {
        (pc::CONTAINER_ELEVATION, pc::HOVERED_CONTAINER_ELEVATION, pc::PRESSED_CONTAINER_ELEVATION)
    }
}

/// Side length, icon size and shape of a FAB
pub fn fab_metrics(style: DesignStyle, size: FabSize) -> (f32, f32, ShapeKey) {
    match (size, style.is_expressive()) {
        (FabSize::Small, false) => (sm::CONTAINER_HEIGHT, sm::ICON_SIZE, sm::CONTAINER_SHAPE),
        (FabSize::Medium, true) => (md::CONTAINER_HEIGHT, md::ICON_SIZE, md::CONTAINER_SHAPE),
        (FabSize::Large, _) => (lg::CONTAINER_HEIGHT, lg::ICON_SIZE, lg::CONTAINER_SHAPE),
        _ => (base::CONTAINER_HEIGHT, base::ICON_SIZE, base::CONTAINER_SHAPE),
    }
}

/// Height, icon size, icon gap, horizontal padding, shape and label role of an extended FAB
pub fn extended_metrics(style: DesignStyle, size: ExtendedFabSize) -> (f32, f32, f32, f32, ShapeKey, TypeRole) {
    if !style.is_expressive() {
        return (efs::CONTAINER_HEIGHT, efs::ICON_SIZE, efs::ICON_LABEL_SPACE, efs::LEADING_SPACE, efs::CONTAINER_SHAPE, efs::LABEL_TEXT);
    }
    match size {
        ExtendedFabSize::Small => {
            (efs::CONTAINER_HEIGHT, efs::ICON_SIZE, efs::ICON_LABEL_SPACE, efs::LEADING_SPACE, efs::CONTAINER_SHAPE, efs::LABEL_TEXT)
        }
        ExtendedFabSize::Medium => {
            (efm::CONTAINER_HEIGHT, efm::ICON_SIZE, efm::ICON_LABEL_SPACE, efm::LEADING_SPACE, efm::CONTAINER_SHAPE, efm::LABEL_TEXT)
        }
        ExtendedFabSize::Large => {
            (efl::CONTAINER_HEIGHT, efl::ICON_SIZE, efl::ICON_LABEL_SPACE, efl::LEADING_SPACE, efl::CONTAINER_SHAPE, efl::LABEL_TEXT)
        }
    }
}

/// Share of the open progress by which each item trails the one below it
pub(super) const ITEM_STAGGER: f32 = 0.15;
/// How far an item rises into place, in dp
pub(super) const ITEM_RISE: f32 = 16.0;
/// Baseline (`Md3`) FAB menu transition duration in ms
pub(super) const MENU_TIMED_MS: f32 = 200.0;
