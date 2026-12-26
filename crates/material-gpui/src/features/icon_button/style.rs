//! Sizes, colors and shapes of the icon button, per variant and design style

use super::{IconButtonVariant, IconButtonWidth};
use crate::core::style::DesignStyle;
use crate::core::theme::Theme;
use crate::core::tokens::{
    ColorRole, ShapeKey, filled_icon_button as filled, filled_tonal_icon_button as tonal, icon_button_large as lg,
    icon_button_medium as md, icon_button_small as sm, icon_button_x_large as xl, icon_button_x_small as xs,
    outlined_icon_button as outlined, standard_icon_button as standard,
};
use crate::features::button::{ButtonShape, ButtonSize};
use gpui::{Hsla, transparent_black};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Metrics {
    pub height: f32,
    pub icon_size: f32,
    pub padding: f32,
    pub outline_width: f32,
    pub round: ShapeKey,
    pub square: ShapeKey,
    pub selected_round: ShapeKey,
    pub selected_square: ShapeKey,
    pub pressed: Option<ShapeKey>,
}

pub fn metrics(style: DesignStyle, size: ButtonSize, width: IconButtonWidth) -> Metrics {
    macro_rules! size {
        ($t:ident, $default:expr) => {
            Metrics {
                height: $t::CONTAINER_HEIGHT,
                icon_size: $t::ICON_SIZE,
                padding: match width {
                    IconButtonWidth::Narrow => $t::NARROW_LEADING_SPACE,
                    IconButtonWidth::Default => $default,
                    IconButtonWidth::Wide => $t::WIDE_LEADING_SPACE,
                },
                outline_width: $t::OUTLINED_OUTLINE_WIDTH,
                round: $t::CONTAINER_SHAPE_ROUND,
                square: $t::CONTAINER_SHAPE_SQUARE,
                selected_round: $t::SELECTED_CONTAINER_SHAPE_ROUND,
                selected_square: $t::SELECTED_CONTAINER_SHAPE_SQUARE,
                pressed: Some($t::PRESSED_CONTAINER_SHAPE),
            }
        };
    }
    if !style.is_expressive() {
        return Metrics {
            height: sm::CONTAINER_HEIGHT,
            icon_size: sm::ICON_SIZE,
            padding: sm::DEFAULT_LEADING_SPACE,
            outline_width: sm::OUTLINED_OUTLINE_WIDTH,
            round: ShapeKey::CornerFull,
            square: ShapeKey::CornerFull,
            selected_round: ShapeKey::CornerFull,
            selected_square: ShapeKey::CornerFull,
            pressed: None,
        };
    }
    match size {
        ButtonSize::ExtraSmall => size!(xs, xs::DEFAULT_LEADING_SPACE),
        ButtonSize::Small => size!(sm, sm::DEFAULT_LEADING_SPACE),
        ButtonSize::Medium => size!(md, md::DEFAULT_LEADING_SPACE),
        ButtonSize::Large => size!(lg, lg::DEFAULT_LEADING_SPACE),
        ButtonSize::ExtraLarge => size!(xl, xl::DEFAULT_LEADING_SPACE),
    }
}

impl Metrics {
    pub fn shape(&self, shape: ButtonShape, selected: Option<bool>) -> ShapeKey {
        match (shape, selected == Some(true)) {
            (ButtonShape::Round, false) => self.round,
            (ButtonShape::Square, false) => self.square,
            (ButtonShape::Round, true) => self.selected_round,
            (ButtonShape::Square, true) => self.selected_square,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Colors {
    pub container: Hsla,
    pub content: Hsla,
    pub outline: Option<Hsla>,
}

pub fn colors(theme: &Theme, variant: IconButtonVariant, selected: Option<bool>, disabled: bool) -> Colors {
    let c = |r: ColorRole| theme.color(r);
    let none = transparent_black();
    let pick = |plain: ColorRole, sel: ColorRole, unsel: ColorRole| match selected {
        None => plain,
        Some(true) => sel,
        Some(false) => unsel,
    };
    let mut out = match variant {
        IconButtonVariant::Standard => Colors {
            container: none,
            content: c(pick(standard::COLOR, standard::SELECTED_COLOR, standard::UNSELECTED_COLOR)),
            outline: None,
        },
        IconButtonVariant::Filled => Colors {
            container: c(pick(filled::CONTAINER_COLOR, filled::SELECTED_CONTAINER_COLOR, filled::UNSELECTED_CONTAINER_COLOR)),
            content: c(pick(filled::COLOR, filled::SELECTED_COLOR, filled::UNSELECTED_COLOR)),
            outline: None,
        },
        IconButtonVariant::Tonal => Colors {
            container: c(pick(tonal::CONTAINER_COLOR, tonal::SELECTED_CONTAINER_COLOR, tonal::UNSELECTED_CONTAINER_COLOR)),
            content: c(pick(tonal::COLOR, tonal::SELECTED_COLOR, tonal::UNSELECTED_COLOR)),
            outline: None,
        },
        IconButtonVariant::Outlined => Colors {
            container: if selected == Some(true) { c(outlined::SELECTED_CONTAINER_COLOR) } else { none },
            content: c(pick(outlined::COLOR, outlined::SELECTED_COLOR, outlined::UNSELECTED_COLOR)),
            outline: (selected != Some(true)).then(|| c(outlined::OUTLINE_COLOR)),
        },
    };
    if disabled {
        let (container_role, container_opacity, role, opacity) = match variant {
            IconButtonVariant::Standard => (ColorRole::OnSurface, 0.0, standard::DISABLED_COLOR, standard::DISABLED_OPACITY),
            IconButtonVariant::Filled => {
                (filled::DISABLED_CONTAINER_COLOR, filled::DISABLED_CONTAINER_OPACITY, filled::DISABLED_COLOR, filled::DISABLED_OPACITY)
            }
            IconButtonVariant::Tonal => {
                (tonal::DISABLED_CONTAINER_COLOR, tonal::DISABLED_CONTAINER_OPACITY, tonal::DISABLED_COLOR, tonal::DISABLED_OPACITY)
            }
            IconButtonVariant::Outlined => (
                outlined::SELECTED_DISABLED_CONTAINER_COLOR,
                outlined::SELECTED_DISABLED_CONTAINER_OPACITY,
                outlined::DISABLED_COLOR,
                outlined::DISABLED_OPACITY,
            ),
        };
        out.content = c(role).opacity(opacity);
        if out.container.a > 0.0 {
            out.container = c(container_role).opacity(container_opacity);
        }
        out.outline = out.outline.map(|_| c(outlined::DISABLED_OUTLINE_COLOR));
    }
    out
}
