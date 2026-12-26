//! Sizes, colors and shapes of the scroll field, per size and design style
//!
//! Spec: <https://m3.material.io/components/scroll-fields/specs>
//! Accessibility: <https://m3.material.io/components/scroll-fields/accessibility>

use crate::core::theme::Theme;
use crate::core::tokens::{ColorRole, ShapeKey, TypeRole, state_layer};
use gpui::Hsla;

use super::ScrollFieldSize;

/// Minimum width per recommended size from the spec measurement diagram:
/// small (1-2 digits): 100 dp, medium (3 digits): 120 dp, large (4 digits): 186 dp
pub const SMALL_MIN_WIDTH: f32 = 100.0;
pub const MEDIUM_MIN_WIDTH: f32 = 120.0;
pub const LARGE_MIN_WIDTH: f32 = 186.0;
/// Minimum container height shared by scroll and input modes (120 dp per spec diagram)
pub const CONTAINER_HEIGHT: f32 = 120.0;
/// Horizontal padding inside small/medium (16 dp) and large (24 dp) fields
pub const SIDE_PADDING: f32 = 16.0;
pub const LARGE_SIDE_PADDING: f32 = 24.0;
/// Touch target height for inactive values above and below the active value (48 dp per accessibility spec)
pub const INACTIVE_TARGET_HEIGHT: f32 = 48.0;
/// Vertical center-to-center distance between adjacent values so neighbors crop cleanly at the 120 dp container edges
pub const ITEM_STEP_HEIGHT: f32 = 52.0;
/// Gap between field and optional label / mode toggle
pub const LABEL_SPACE: f32 = 6.0;
pub const MODE_TOGGLE_SIZE: f32 = 32.0;
pub const MODE_TOGGLE_ICON_SIZE: f32 = 18.0;
/// Outline width for input mode (2 dp Primary) and disabled input outline (1 dp)
pub const INPUT_OUTLINE_WIDTH: f32 = 2.0;
pub const DISABLED_OUTLINE_WIDTH: f32 = 1.0;
/// Caret dimensions in input mode
pub const CARET_WIDTH: f32 = 2.0;
pub const CARET_HEIGHT: f32 = 44.0;
pub const CARET_GAP: f32 = 2.0;
/// Lines per physical mouse wheel detent in `gpui_platform_linux` (`SCROLL_LINES = 3.0`)
pub(super) const LINES_PER_DETENT: f32 = 3.0;
/// Pixel delta threshold above which a single scroll event is a Wayland mouse wheel detent (45 dp)
/// rather than continuous touchpad movement
pub(super) const WHEEL_DETENT_PIXELS: f32 = 28.0;
/// Idle wait after smooth pixel-wheel input before snapping to nearest integer
pub(super) const WHEEL_SNAP_DELAY_MS: u64 = 90;
/// Drag slop before vertical drag starts scrolling
pub const DRAG_SLOP: f32 = 4.0;
/// Velocity projection factor on drag release (seconds) for natural fling inertia
pub(super) const FLING_PROJECTION_SECS: f32 = 0.14;
/// Maximum items a single drag fling can coast across
pub(super) const MAX_FLING_ITEMS: f32 = 12.0;
/// Rubber-band resistance factor past ends when non-looping
pub(super) const OVERSCROLL_RESISTANCE: f32 = 0.32;
/// Baseline snap settle duration
pub(super) const SNAP_MS: f32 = 220.0;

pub const CONTAINER_SHAPE: ShapeKey = ShapeKey::CornerLarge;
/// Active value uses DisplayMedium (45 sp) and cropped adjacent values use HeadlineLarge (32 sp)
pub const ACTIVE_FONT: TypeRole = TypeRole::DisplayMedium;
pub const INACTIVE_FONT: TypeRole = TypeRole::HeadlineLarge;
pub const LABEL_FONT: TypeRole = TypeRole::BodySmall;

pub const fn min_width(size: ScrollFieldSize) -> f32 {
    match size {
        ScrollFieldSize::Small => SMALL_MIN_WIDTH,
        ScrollFieldSize::Medium => MEDIUM_MIN_WIDTH,
        ScrollFieldSize::Large => LARGE_MIN_WIDTH,
    }
}

pub const fn side_padding(size: ScrollFieldSize) -> f32 {
    match size {
        ScrollFieldSize::Large => LARGE_SIDE_PADDING,
        ScrollFieldSize::Small | ScrollFieldSize::Medium => SIDE_PADDING,
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Colors {
    pub container: Hsla,
    pub active_text: Hsla,
    pub inactive_text: Hsla,
    pub input_text: Hsla,
    pub input_outline: Hsla,
    pub caret: Hsla,
    pub label: Hsla,
}

/// Color roles from the official light/dark spec diagram:
/// 1: SurfaceContainerLowest, 2: Outline, 3: OnSurface, 4-6: Primary
pub fn colors(theme: &Theme, disabled: bool) -> Colors {
    let c = |r: ColorRole| theme.color(r);
    if disabled {
        let fg = c(ColorRole::OnSurface).opacity(state_layer::DISABLED_OPACITY);
        return Colors {
            container: c(ColorRole::SurfaceContainerLowest),
            active_text: fg,
            inactive_text: c(ColorRole::Outline).opacity(state_layer::DISABLED_OPACITY),
            input_text: fg,
            input_outline: c(ColorRole::Outline).opacity(state_layer::DISABLED_OPACITY),
            caret: gpui::transparent_black(),
            label: fg,
        };
    }
    Colors {
        container: c(ColorRole::SurfaceContainerLowest),
        active_text: c(ColorRole::OnSurface),
        inactive_text: c(ColorRole::Outline),
        input_text: c(ColorRole::Primary),
        input_outline: c(ColorRole::Primary),
        caret: c(ColorRole::Primary),
        label: c(ColorRole::OnSurfaceVariant),
    }
}
