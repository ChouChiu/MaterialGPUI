//! Sizes, colors and shapes of the side sheet, per variant and design style

use crate::core::tokens::divider;
use crate::core::tokens::{ColorRole, ShapeKey, TypeRole, elevation};

pub const MAX_WIDTH: f32 = 400.0;
pub const SIDE_PADDING: f32 = 24.0;
pub const ICON_SIDE_PADDING: f32 = 16.0;
pub const TOP_SPACE: f32 = 12.0;
pub const HEADER_HEIGHT: f32 = 72.0;
pub const ACTIONS_HEIGHT: f32 = 72.0;
pub const ACTIONS_TOP: f32 = 16.0;
pub const ACTIONS_BOTTOM: f32 = 24.0;
pub const DETACHED_MARGIN: f32 = 16.0;
pub const STANDARD_CONTAINER: ColorRole = ColorRole::Surface;
pub const MODAL_CONTAINER: ColorRole = ColorRole::SurfaceContainerLow;
pub const HEADLINE_COLOR: ColorRole = ColorRole::OnSurfaceVariant;
pub const ICON_COLOR: ColorRole = ColorRole::OnSurfaceVariant;
pub const DIVIDER_COLOR: ColorRole = ColorRole::OutlineVariant;
pub const HEADLINE_FONT: TypeRole = TypeRole::TitleLarge;
pub const MODAL_SHAPE: ShapeKey = ShapeKey::CornerLarge;
pub const MODAL_ELEVATION: f32 = elevation::LEVEL1;
/// Space between the action buttons
pub const ACTION_SPACE: f32 = 8.0;
/// Width of the line between a standard sheet and the page
pub const DIVIDER_THICKNESS: f32 = divider::THICKNESS;
/// Baseline enter/exit durations matching modal sheets
pub(super) const ENTER_MS: f32 = 250.0;
pub(super) const EXIT_MS: f32 = 200.0;
pub(super) const MIN_FLING_VELOCITY: f32 = 365.0;
pub(super) const DRAG_SLOP: f32 = 6.0;
pub(super) const DISMISS_FRACTION: f32 = 0.25;
