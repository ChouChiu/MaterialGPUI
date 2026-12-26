//! Sizes, colors and shapes of the text field, per variant and design style

use super::TextFieldVariant;
use crate::core::theme::Theme;
use crate::core::tokens::{ColorRole, filled_text_field as filled, outlined_text_field as outlined};
use gpui::Hsla;

pub const CONTAINER_HEIGHT: f32 = 56.0;
pub const SIDE_PADDING: f32 = 16.0;
pub const ICON_SIDE_PADDING: f32 = 12.0;
pub const ICON_TEXT_SPACE: f32 = 16.0;
/// Top of a floated label in a filled field, and the space below the input
pub const FILLED_LABEL_TOP: f32 = 8.0;
pub const SUPPORTING_TOP: f32 = 4.0;
/// Space kept on both sides of a floated label in the outline
pub const OUTLINE_LABEL_GAP: f32 = 4.0;
/// Space between a prefix or suffix and the input
pub const AFFIX_SPACE: f32 = 2.0;
/// Standard icon-button target, optically centered on the unchanged trailing icon slot
pub const TRAILING_ACTION_SIZE: f32 = crate::core::tokens::icon_button_small::CONTAINER_HEIGHT;
/// Flutter `input_decorator.dart` `_kTransitionDuration`
pub(super) const LABEL_TRANSITION_MS: f32 = 167.0;
pub(super) const CTX_OPEN_MS: f32 = 150.0;
pub(super) const CTX_CLOSE_MS: f32 = 100.0;

/// Colors of a text field in one state
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Colors {
    pub container: Hsla,
    /// Active indicator of a filled field or outline of an outlined one
    pub indicator: Hsla,
    pub indicator_width: f32,
    pub label: Hsla,
    pub input: Hsla,
    pub leading: Hsla,
    pub trailing: Hsla,
    pub supporting: Hsla,
}

pub fn colors(theme: &Theme, variant: TextFieldVariant, focused: bool, hovered: bool, error: bool, disabled: bool) -> Colors {
    let c = |r: ColorRole| theme.color(r);
    let is_filled = variant == TextFieldVariant::Filled;
    let container = if is_filled { c(filled::CONTAINER_COLOR) } else { gpui::transparent_black() };
    if disabled {
        let (ind, ind_op) = if is_filled {
            (filled::DISABLED_ACTIVE_INDICATOR_COLOR, filled::DISABLED_ACTIVE_INDICATOR_OPACITY)
        } else {
            (outlined::DISABLED_OUTLINE_COLOR, outlined::DISABLED_OUTLINE_OPACITY)
        };
        let fg = c(filled::DISABLED_INPUT_COLOR).opacity(filled::DISABLED_INPUT_OPACITY);
        return Colors {
            container: if is_filled { c(filled::DISABLED_CONTAINER_COLOR).opacity(filled::DISABLED_CONTAINER_OPACITY) } else { container },
            indicator: c(ind).opacity(ind_op),
            indicator_width: filled::DISABLED_ACTIVE_INDICATOR_HEIGHT,
            label: c(filled::DISABLED_LABEL_COLOR).opacity(filled::DISABLED_LABEL_OPACITY),
            input: fg,
            leading: c(filled::DISABLED_LEADING_ICON_COLOR).opacity(filled::DISABLED_LEADING_ICON_OPACITY),
            trailing: c(filled::DISABLED_TRAILING_ICON_COLOR).opacity(filled::DISABLED_TRAILING_ICON_OPACITY),
            supporting: c(filled::DISABLED_SUPPORTING_COLOR).opacity(filled::DISABLED_SUPPORTING_OPACITY),
        };
    }
    let (rest, focus, width, focus_width) = if is_filled {
        (
            filled::ACTIVE_INDICATOR_COLOR,
            filled::FOCUS_ACTIVE_INDICATOR_COLOR,
            filled::ACTIVE_INDICATOR_HEIGHT,
            filled::FOCUS_ACTIVE_INDICATOR_HEIGHT,
        )
    } else {
        (outlined::OUTLINE_COLOR, outlined::FOCUS_OUTLINE_COLOR, outlined::OUTLINE_WIDTH, outlined::FOCUS_OUTLINE_WIDTH)
    };
    let indicator = match (error, focused, hovered) {
        (true, _, _) => c(filled::ERROR_ACTIVE_INDICATOR_COLOR),
        (false, true, _) => c(focus),
        // Hovering darkens the indicator or outline to on surface
        (false, false, true) => c(ColorRole::OnSurface),
        _ => c(rest),
    };
    let label = match (error, focused) {
        (true, _) => c(filled::ERROR_LABEL_COLOR),
        (false, true) => c(filled::FOCUS_LABEL_COLOR),
        _ => c(filled::LABEL_COLOR),
    };
    Colors {
        container,
        indicator,
        indicator_width: if focused { focus_width } else { width },
        label,
        input: c(if error { filled::ERROR_INPUT_COLOR } else { filled::INPUT_COLOR }),
        leading: c(if error { filled::ERROR_LEADING_ICON_COLOR } else { filled::LEADING_ICON_COLOR }),
        trailing: c(if error { filled::ERROR_TRAILING_ICON_COLOR } else { filled::TRAILING_ICON_COLOR }),
        supporting: c(if error { filled::ERROR_SUPPORTING_COLOR } else { filled::SUPPORTING_COLOR }),
    }
}
