//! Token resolution for buttons, per variant, size and design style

use gpui::Hsla;

use super::{ButtonShape, ButtonSize, ButtonVariant};
use crate::core::style::DesignStyle;
use crate::core::theme::Theme;
use crate::core::tokens::{
    ColorRole, ShapeKey, TypeRole, baseline_button as base, button_large as lg, button_medium as md, button_small as sm,
    button_x_large as xl, button_x_small as xs, elevated_button as elevated, filled_button as filled, filled_tonal_button as tonal,
    outlined_button as outlined, text_button as text,
};

/// Geometry of one button size
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Metrics {
    pub height: f32,
    pub leading: f32,
    pub trailing: f32,
    pub icon_size: f32,
    pub icon_gap: f32,
    pub outline_width: f32,
    pub round: ShapeKey,
    pub square: ShapeKey,
    pub selected_round: ShapeKey,
    pub selected_square: ShapeKey,
    /// Shape while pressed, `None` when the style does not morph
    pub pressed: Option<ShapeKey>,
    pub label: TypeRole,
}

pub fn metrics(style: DesignStyle, size: ButtonSize) -> Metrics {
    macro_rules! size {
        ($t:ident) => {
            Metrics {
                height: $t::CONTAINER_HEIGHT,
                leading: $t::LEADING_SPACE,
                trailing: $t::TRAILING_SPACE,
                icon_size: $t::ICON_SIZE,
                icon_gap: $t::ICON_LABEL_SPACE,
                outline_width: $t::OUTLINED_OUTLINE_WIDTH,
                round: $t::CONTAINER_SHAPE_ROUND,
                square: $t::CONTAINER_SHAPE_SQUARE,
                selected_round: $t::SELECTED_CONTAINER_SHAPE_ROUND,
                selected_square: $t::SELECTED_CONTAINER_SHAPE_SQUARE,
                pressed: Some($t::PRESSED_CONTAINER_SHAPE),
                label: $t::LABEL_TEXT,
            }
        };
    }
    if !style.is_expressive() {
        // Baseline M3 has a single 40 dp size and no press morph
        return Metrics {
            height: base::CONTAINER_HEIGHT,
            leading: base::LEADING_SPACE,
            trailing: base::TRAILING_SPACE,
            icon_size: base::ICON_SIZE,
            icon_gap: base::ICON_LABEL_SPACE,
            outline_width: sm::OUTLINED_OUTLINE_WIDTH,
            round: base::CONTAINER_SHAPE_ROUND,
            square: base::CONTAINER_SHAPE_SQUARE,
            selected_round: base::CONTAINER_SHAPE_ROUND,
            selected_square: base::CONTAINER_SHAPE_SQUARE,
            pressed: None,
            label: TypeRole::LabelLarge,
        };
    }
    match size {
        ButtonSize::ExtraSmall => size!(xs),
        ButtonSize::Small => size!(sm),
        ButtonSize::Medium => size!(md),
        ButtonSize::Large => size!(lg),
        ButtonSize::ExtraLarge => size!(xl),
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

/// Resolved colors and elevations for one button in its current selection and enabled state
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Colors {
    pub container: Hsla,
    pub content: Hsla,
    pub outline: Option<Hsla>,
    pub elevation: f32,
    pub hover_elevation: f32,
    pub pressed_elevation: f32,
}

pub fn colors(theme: &Theme, variant: ButtonVariant, selected: Option<bool>, disabled: bool) -> Colors {
    let c = |r: ColorRole| theme.color(r);
    let none = gpui::transparent_black();
    macro_rules! toggled {
        ($plain:expr, $sel:expr, $unsel:expr) => {
            match selected {
                None => $plain,
                Some(true) => $sel,
                Some(false) => $unsel,
            }
        };
    }
    let mut out = match variant {
        ButtonVariant::Filled => Colors {
            container: c(toggled!(filled::CONTAINER_COLOR, filled::SELECTED_CONTAINER_COLOR, filled::UNSELECTED_CONTAINER_COLOR)),
            content: c(toggled!(filled::LABEL_TEXT_COLOR, filled::SELECTED_LABEL_TEXT_COLOR, filled::UNSELECTED_LABEL_TEXT_COLOR)),
            outline: None,
            elevation: filled::CONTAINER_ELEVATION,
            hover_elevation: filled::HOVERED_CONTAINER_ELEVATION,
            pressed_elevation: filled::PRESSED_CONTAINER_ELEVATION,
        },
        ButtonVariant::Tonal => Colors {
            container: c(toggled!(tonal::CONTAINER_COLOR, tonal::SELECTED_CONTAINER_COLOR, tonal::UNSELECTED_CONTAINER_COLOR)),
            content: c(toggled!(tonal::LABEL_TEXT_COLOR, tonal::SELECTED_LABEL_TEXT_COLOR, tonal::UNSELECTED_LABEL_TEXT_COLOR)),
            outline: None,
            elevation: tonal::CONTAINER_ELEVATION,
            hover_elevation: tonal::HOVERED_CONTAINER_ELEVATION,
            pressed_elevation: tonal::PRESSED_CONTAINER_ELEVATION,
        },
        ButtonVariant::Elevated => Colors {
            container: c(toggled!(elevated::CONTAINER_COLOR, elevated::SELECTED_CONTAINER_COLOR, elevated::UNSELECTED_CONTAINER_COLOR)),
            content: c(toggled!(elevated::LABEL_TEXT_COLOR, elevated::SELECTED_LABEL_TEXT_COLOR, elevated::UNSELECTED_LABEL_TEXT_COLOR)),
            outline: None,
            elevation: elevated::CONTAINER_ELEVATION,
            hover_elevation: elevated::HOVERED_CONTAINER_ELEVATION,
            pressed_elevation: elevated::PRESSED_CONTAINER_ELEVATION,
        },
        ButtonVariant::Outlined => Colors {
            container: if selected == Some(true) { c(outlined::SELECTED_CONTAINER_COLOR) } else { none },
            content: c(toggled!(outlined::LABEL_TEXT_COLOR, outlined::SELECTED_LABEL_TEXT_COLOR, outlined::UNSELECTED_LABEL_TEXT_COLOR)),
            outline: (selected != Some(true)).then(|| c(outlined::OUTLINE_COLOR)),
            elevation: 0.0,
            hover_elevation: 0.0,
            pressed_elevation: 0.0,
        },
        ButtonVariant::Text => Colors {
            container: none,
            content: c(text::LABEL_TEXT_COLOR),
            outline: None,
            elevation: 0.0,
            hover_elevation: 0.0,
            pressed_elevation: 0.0,
        },
    };
    if disabled {
        let (container_role, container_opacity, content_role, content_opacity) = match variant {
            ButtonVariant::Filled => (
                filled::DISABLED_CONTAINER_COLOR,
                filled::DISABLED_CONTAINER_OPACITY,
                filled::DISABLED_LABEL_TEXT_COLOR,
                filled::DISABLED_LABEL_TEXT_OPACITY,
            ),
            ButtonVariant::Tonal => (
                tonal::DISABLED_CONTAINER_COLOR,
                tonal::DISABLED_CONTAINER_OPACITY,
                tonal::DISABLED_LABEL_TEXT_COLOR,
                tonal::DISABLED_LABEL_TEXT_OPACITY,
            ),
            ButtonVariant::Elevated => (
                elevated::DISABLED_CONTAINER_COLOR,
                elevated::DISABLED_CONTAINER_OPACITY,
                elevated::DISABLED_LABEL_TEXT_COLOR,
                elevated::DISABLED_LABEL_TEXT_OPACITY,
            ),
            ButtonVariant::Outlined => (
                outlined::SELECTED_DISABLED_CONTAINER_COLOR,
                outlined::DISABLED_CONTAINER_OPACITY,
                outlined::DISABLED_LABEL_TEXT_COLOR,
                outlined::DISABLED_LABEL_TEXT_OPACITY,
            ),
            ButtonVariant::Text => {
                (text::DISABLED_CONTAINER_COLOR, 0.0, text::DISABLED_LABEL_TEXT_COLOR, text::DISABLED_LABEL_TEXT_OPACITY)
            }
        };
        let has_container = out.container.a > 0.0;
        out.container = if has_container { c(container_role).opacity(container_opacity) } else { none };
        out.content = c(content_role).opacity(content_opacity);
        out.outline = out.outline.map(|_| c(outlined::DISABLED_OUTLINE_COLOR));
        out.elevation = 0.0;
        out.hover_elevation = 0.0;
        out.pressed_elevation = 0.0;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn baseline_ignores_size_and_does_not_morph() {
        let m = metrics(DesignStyle::Md3, ButtonSize::ExtraLarge);
        assert_eq!(m.height, 40.0);
        assert_eq!(m.pressed, None);
        let e = metrics(DesignStyle::M3e, ButtonSize::ExtraLarge);
        assert_eq!(e.height, 136.0);
        assert_eq!(e.label, TypeRole::HeadlineLarge);
    }

    #[test]
    fn selected_toggle_swaps_shape_family() {
        let m = metrics(DesignStyle::M3e, ButtonSize::Small);
        assert_eq!(m.shape(ButtonShape::Round, Some(true)), m.square);
        assert_eq!(m.shape(ButtonShape::Square, Some(true)), m.round);
        assert_eq!(m.shape(ButtonShape::Round, None), m.round);
    }

    #[test]
    fn filled_uses_primary_pair() {
        let theme = Theme::default();
        let c = colors(&theme, ButtonVariant::Filled, None, false);
        assert_eq!(c.container, theme.color(ColorRole::Primary));
        assert_eq!(c.content, theme.color(ColorRole::OnPrimary));
        let d = colors(&theme, ButtonVariant::Filled, None, true);
        assert!(d.container.a < 0.2 && d.content.a < 0.5);
    }
}
