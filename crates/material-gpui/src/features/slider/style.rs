//! Sizes, colors and shapes of the slider, per variant and design style

use crate::core::theme::Theme;
use crate::core::tokens::{ColorRole, slider as tk};
use gpui::Hsla;

/// Corner radius of the track ends next to a handle, Compose `SliderDefaults.TrackInsideCornerSize`
pub const INSIDE_CORNER: f32 = 2.0;
pub const VALUE_INDICATOR_WIDTH: f32 = 48.0;
pub const VALUE_INDICATOR_HEIGHT: f32 = 44.0;
pub const VALUE_INDICATOR_PADDING: f32 = 12.0;
/// Space between the value indicator and the handle, Compose `SliderDefaults` label offset
pub const VALUE_INDICATOR_SPACE: f32 = 4.0;
/// Stop indicator colors from the spec's color table, see the module docs
pub const STOP_ON_ACTIVE: ColorRole = tk::STOP_INDICATOR_COLOR_SELECTED;
pub const STOP_ON_INACTIVE: ColorRole = tk::STOP_INDICATOR_COLOR;
pub const INSET_ICON_COLOR_ACTIVE: ColorRole = ColorRole::OnPrimary;
/// Flutter desktop `RoundSliderOverlayShape` default radius (Md3)
pub const OVERLAY_RADIUS: f32 = 24.0;
/// Pill halo padding around the M3E vertical bar handle
pub(super) const EXPRESSIVE_HALO_PAD: f32 = 6.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Colors {
    pub(super) active: Hsla,
    pub(super) inactive: Hsla,
    pub(super) handle: Hsla,
    pub(super) stop_active: Hsla,
    pub(super) stop_inactive: Hsla,
}

pub(super) fn colors(theme: &Theme, disabled: bool) -> Colors {
    let c = |r: ColorRole| theme.color(r);
    if disabled {
        return Colors {
            active: c(tk::DISABLED_ACTIVE_TRACK_COLOR).opacity(tk::DISABLED_ACTIVE_TRACK_OPACITY),
            inactive: c(tk::DISABLED_INACTIVE_TRACK_COLOR).opacity(tk::DISABLED_INACTIVE_TRACK_OPACITY),
            handle: c(tk::DISABLED_HANDLE_COLOR).opacity(tk::DISABLED_HANDLE_OPACITY),
            stop_active: c(tk::DISABLED_ACTIVE_STOP_INDICATOR_CONTAINER_COLOR),
            stop_inactive: c(tk::DISABLED_INACTIVE_STOP_INDICATOR_CONTAINER_COLOR).opacity(tk::DISABLED_ACTIVE_TRACK_OPACITY),
        };
    }
    Colors {
        active: c(tk::ACTIVE_TRACK_COLOR),
        inactive: c(tk::INACTIVE_TRACK_COLOR),
        handle: c(tk::HANDLE_COLOR),
        stop_active: c(STOP_ON_ACTIVE),
        stop_inactive: c(STOP_ON_INACTIVE),
    }
}

/// Keyboard and accessibility bounds for the slider thumb
pub(super) const SLIDER_THUMB_TARGET: f32 = 20.0;
/// Flutter `slider.dart` overlay and value indicator animation duration
pub(super) const OVERLAY_MS: f32 = 100.0;
