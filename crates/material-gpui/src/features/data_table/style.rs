//! Sizes, colors and shapes of DataTable (Flutter `data_table.dart` parity)

use crate::core::tokens::{ColorRole, ShapeKey};

pub(super) const CONTAINER_COLOR: ColorRole = ColorRole::Surface;
pub(super) const HEADER_TEXT_COLOR: ColorRole = ColorRole::OnSurface;
pub(super) const CELL_TEXT_COLOR: ColorRole = ColorRole::OnSurface;
pub(super) const SECONDARY_TEXT_COLOR: ColorRole = ColorRole::OnSurfaceVariant;
pub(super) const SELECTED_ROW_COLOR: ColorRole = ColorRole::SecondaryContainer;
pub(super) const SELECTED_ROW_OPACITY: f32 = 0.45;
pub(super) const BORDER_COLOR: ColorRole = ColorRole::OutlineVariant;
pub(super) const CONTAINER_SHAPE: ShapeKey = ShapeKey::CornerMedium;

pub(super) const HEADER_HEIGHT: f32 = 56.0;
pub(super) const ROW_HEIGHT: f32 = 52.0;
pub(super) const FOOTER_HEIGHT: f32 = 56.0;
pub(super) const CELL_HORIZONTAL_PADDING: f32 = 16.0;
pub(super) const CHECKBOX_COL_WIDTH: f32 = 56.0;
pub(super) const DEFAULT_COL_MIN_WIDTH: f32 = 120.0;
pub(super) const SORT_ICON_SIZE: f32 = 16.0;
pub(super) const SORT_ICON_GAP: f32 = 4.0;
pub(super) const SORT_ANIM_MS: f32 = 180.0;
pub(super) const OUTLINE_WIDTH: f32 = 1.0;
pub(super) const FOOTER_GAP: f32 = 12.0;
