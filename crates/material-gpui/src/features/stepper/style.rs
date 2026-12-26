//! Sizes, colors and shapes of Stepper (Flutter `stepper.dart` parity)

use crate::core::tokens::{ColorRole, Corners};

pub(super) const CIRCLE_SIZE: f32 = 24.0;
pub(super) const CIRCLE_ICON_SIZE: f32 = 16.0;
pub(super) const HEADER_HEIGHT: f32 = 48.0;
pub(super) const HEADER_GAP: f32 = 12.0;
pub(super) const HEADER_PADDING: f32 = 12.0;
pub(super) const HEADER_CORNERS: Corners = Corners::all(8.0);
pub(super) const DISABLED_OPACITY: f32 = 0.38;
pub(super) const CONNECTOR_THICKNESS: f32 = 1.0;
pub(super) const VERTICAL_CONNECTOR_INSET: f32 = HEADER_PADDING + CIRCLE_SIZE / 2.0;
pub(super) const BODY_INDENT: f32 = HEADER_PADDING + CIRCLE_SIZE + HEADER_GAP;
pub(super) const BODY_BOTTOM_PADDING: f32 = 16.0;
pub(super) const CONTROLS_TOP_SPACE: f32 = 12.0;
pub(super) const CONTROLS_GAP: f32 = 8.0;
pub(super) const HORIZONTAL_HEADER_GAP: f32 = 8.0;
pub(super) const TRANSITION_MS: f32 = 200.0;

pub(super) const ACTIVE_BG: ColorRole = ColorRole::Primary;
pub(super) const ACTIVE_FG: ColorRole = ColorRole::OnPrimary;
pub(super) const INACTIVE_BG: ColorRole = ColorRole::SurfaceContainerHighest;
pub(super) const INACTIVE_FG: ColorRole = ColorRole::OnSurfaceVariant;
pub(super) const ERROR_BG: ColorRole = ColorRole::Error;
pub(super) const ERROR_FG: ColorRole = ColorRole::OnError;
pub(super) const TITLE_COLOR: ColorRole = ColorRole::OnSurface;
pub(super) const SUBTITLE_COLOR: ColorRole = ColorRole::OnSurfaceVariant;
pub(super) const CONNECTOR_COLOR: ColorRole = ColorRole::OutlineVariant;
