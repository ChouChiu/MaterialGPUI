//! Sizes, colors and shapes of the chip, per variant and design style

use super::ChipKind;
use crate::core::theme::Theme;
use crate::core::tokens::{
    ColorRole, ShapeKey, assist_chip as assist, chips as ex, filter_chip as filter, input_chip as input, suggestion_chip as suggestion,
};
use gpui::{Hsla, transparent_black};

/// Space between icon or avatar and label
pub(super) const ICON_LABEL_SPACE: f32 = 8.0;
/// Flutter `chip.dart` `_kSelectDuration`
pub(super) const SELECT_MS: f32 = 195.0;

/// Leading and trailing horizontal padding in dp for a chip
pub fn padding(kind: ChipKind, has_avatar: bool, has_leading_icon: bool, has_trailing: bool) -> (f32, f32) {
    let leading = if has_avatar {
        ex::PADDING_LEADING_WITH_AVATAR
    } else if has_leading_icon {
        ex::PADDING_LEADING_WITH_LEADING_ICON
    } else if kind == ChipKind::Input {
        ex::INPUT_PADDING_LEADING
    } else {
        ex::FILTER_PADDING_LEADING
    };
    let trailing = if has_trailing {
        ex::PADDING_TRAILING
    } else if kind == ChipKind::Input {
        ex::INPUT_PADDING_TRAILING
    } else {
        ex::FILTER_PADDING_TRAILING
    };
    (leading, trailing)
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Colors {
    pub container: Hsla,
    pub label: Hsla,
    pub icon: Hsla,
    pub trailing: Hsla,
    pub outline: Option<Hsla>,
    /// Resting, hovered and pressed elevation in dp
    pub elevation: (f32, f32, f32),
}

pub fn colors(theme: &Theme, kind: ChipKind, selected: bool, elevated: bool, disabled: bool) -> Colors {
    let c = |r: ColorRole| theme.color(r);
    let none = transparent_black();
    let selectable = matches!(kind, ChipKind::Filter | ChipKind::Input) && selected;
    let mut out = match kind {
        ChipKind::Assist => Colors {
            container: if elevated { c(assist::ELEVATED_CONTAINER_COLOR) } else { none },
            label: c(assist::LABEL_TEXT_COLOR),
            icon: c(assist::ICON_COLOR),
            trailing: c(assist::ICON_COLOR),
            outline: (!elevated).then(|| c(assist::FLAT_OUTLINE_COLOR)),
            elevation: if elevated {
                (
                    assist::ELEVATED_CONTAINER_ELEVATION,
                    assist::ELEVATED_HOVER_CONTAINER_ELEVATION,
                    assist::ELEVATED_PRESSED_CONTAINER_ELEVATION,
                )
            } else {
                (0.0, 0.0, 0.0)
            },
        },
        ChipKind::Suggestion => Colors {
            container: if elevated { c(suggestion::ELEVATED_CONTAINER_COLOR) } else { none },
            label: c(suggestion::LABEL_TEXT_COLOR),
            icon: c(suggestion::LEADING_ICON_COLOR),
            trailing: c(suggestion::LEADING_ICON_COLOR),
            outline: (!elevated).then(|| c(suggestion::FLAT_OUTLINE_COLOR)),
            elevation: if elevated {
                (
                    suggestion::ELEVATED_CONTAINER_ELEVATION,
                    suggestion::ELEVATED_HOVER_CONTAINER_ELEVATION,
                    suggestion::ELEVATED_PRESSED_CONTAINER_ELEVATION,
                )
            } else {
                (0.0, 0.0, 0.0)
            },
        },
        ChipKind::Filter => Colors {
            container: match (selectable, elevated) {
                (true, true) => c(filter::ELEVATED_SELECTED_CONTAINER_COLOR),
                (false, true) => c(filter::ELEVATED_UNSELECTED_CONTAINER_COLOR),
                (true, false) => c(filter::FLAT_SELECTED_CONTAINER_COLOR),
                (false, false) => none,
            },
            label: c(if selectable { filter::SELECTED_LABEL_TEXT_COLOR } else { filter::UNSELECTED_LABEL_TEXT_COLOR }),
            icon: c(if selectable { filter::SELECTED_LEADING_ICON_COLOR } else { filter::UNSELECTED_LEADING_ICON_COLOR }),
            trailing: c(if selectable { filter::SELECTED_TRAILING_ICON_COLOR } else { filter::UNSELECTED_TRAILING_ICON_COLOR }),
            outline: (!elevated && !selectable).then(|| c(filter::FLAT_UNSELECTED_OUTLINE_COLOR)),
            elevation: if elevated {
                (
                    filter::ELEVATED_CONTAINER_ELEVATION,
                    filter::ELEVATED_HOVER_CONTAINER_ELEVATION,
                    filter::ELEVATED_PRESSED_CONTAINER_ELEVATION,
                )
            } else {
                (0.0, 0.0, 0.0)
            },
        },
        ChipKind::Input => Colors {
            container: if selectable { c(input::SELECTED_CONTAINER_COLOR) } else { none },
            label: c(if selectable { input::SELECTED_LABEL_TEXT_COLOR } else { input::UNSELECTED_LABEL_TEXT_COLOR }),
            icon: c(if selectable { input::SELECTED_LEADING_ICON_COLOR } else { input::UNSELECTED_LEADING_ICON_COLOR }),
            trailing: c(if selectable { input::SELECTED_TRAILING_ICON_COLOR } else { input::UNSELECTED_TRAILING_ICON_COLOR }),
            outline: (!selectable).then(|| c(input::UNSELECTED_OUTLINE_COLOR)),
            elevation: (0.0, 0.0, 0.0),
        },
    };
    if disabled {
        let fg = c(ColorRole::OnSurface).opacity(assist::DISABLED_LABEL_TEXT_OPACITY);
        out.label = fg;
        out.icon = fg;
        out.trailing = fg;
        out.outline = out.outline.map(|_| c(assist::FLAT_DISABLED_OUTLINE_COLOR).opacity(assist::FLAT_DISABLED_OUTLINE_OPACITY));
        if out.container.a > 0.0 {
            out.container = c(assist::ELEVATED_DISABLED_CONTAINER_COLOR).opacity(assist::ELEVATED_DISABLED_CONTAINER_OPACITY);
        }
        out.elevation = (0.0, 0.0, 0.0);
    }
    out
}

/// Resting, selected and pressed shapes
pub fn shapes(expressive: bool) -> (ShapeKey, ShapeKey, Option<ShapeKey>) {
    if expressive {
        (ex::UNSELECTED_SHAPE, ex::SELECTED_SHAPE, Some(ex::PRESSED_SHAPE))
    } else {
        (assist::CONTAINER_SHAPE, assist::CONTAINER_SHAPE, None)
    }
}
