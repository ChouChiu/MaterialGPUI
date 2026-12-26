//! Sizes, colors and shapes of MaterialBanner (Flutter `banner.dart` parity)

use crate::core::tokens::ColorRole;

pub(super) const CONTAINER_COLOR: ColorRole = ColorRole::SurfaceContainerHigh;
pub(super) const MESSAGE_COLOR: ColorRole = ColorRole::OnSurface;
pub(super) const LEADING_BG: ColorRole = ColorRole::PrimaryContainer;
pub(super) const LEADING_FG: ColorRole = ColorRole::OnPrimaryContainer;

pub(super) const HORIZONTAL_PADDING: f32 = 16.0;
pub(super) const VERTICAL_PADDING: f32 = 12.0;
pub(super) const CONTENT_GAP: f32 = 16.0;
pub(super) const ACTION_GAP: f32 = 8.0;
pub(super) const MESSAGE_MIN_WIDTH: f32 = 220.0;
pub(super) const LEADING_SIZE: f32 = 40.0;
pub(super) const LEADING_ICON_SIZE: f32 = 24.0;
pub(super) const TRANSITION_MS: f32 = 200.0;
