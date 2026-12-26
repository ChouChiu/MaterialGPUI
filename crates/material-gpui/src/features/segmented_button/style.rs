//! Sizes, colors and shapes of the segmented button, per variant and design style

use gpui::{Hsla, transparent_black};

use crate::core::theme::Theme;
use crate::core::tokens::{ColorRole, outlined_segmented_button as seg};

/// Layout from the spec's measurements, which the token set does not carry
pub(super) const SIDE_SPACE: f32 = 12.0;
pub(super) const ICON_LABEL_SPACE: f32 = 8.0;
/// Flutter selection transition duration
pub(super) const SELECT_MS: f32 = 200.0;
/// Disabled selected segment container fill (OnSurface @ 12%)
pub(super) const DISABLED_SELECTED_CONTAINER_COLOR: ColorRole = ColorRole::OnSurface;
pub(super) const DISABLED_SELECTED_CONTAINER_OPACITY: f32 = seg::DISABLED_OUTLINE_OPACITY;

/// Container background color for a segment at selection progress `t` in `0.0..=1.0`
pub(super) fn segment_background(theme: &Theme, disabled: bool, t: f32) -> Hsla {
    if t <= 0.001 {
        return transparent_black();
    }
    let fill = if disabled {
        theme.color(DISABLED_SELECTED_CONTAINER_COLOR).opacity(DISABLED_SELECTED_CONTAINER_OPACITY)
    } else {
        theme.color(seg::SELECTED_CONTAINER_COLOR)
    };
    fill.opacity(t)
}
