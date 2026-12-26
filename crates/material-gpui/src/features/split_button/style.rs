//! Sizes, colors and shapes of the split button, per variant and design style

use crate::core::tokens::{
    split_button_large as lg, split_button_medium as md, split_button_small as sm, split_button_x_large as xl, split_button_x_small as xs,
};
use crate::features::button::ButtonSize;

/// Selected menu keeps the button colors and applies the specified 10 percent state layer
pub const SELECTED_LAYER: f32 = crate::core::tokens::state_layer::PRESSED_OPACITY;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Metrics {
    pub gap: f32,
    pub inner: f32,
    pub inner_pressed: f32,
    pub inner_hovered: f32,
    pub leading: (f32, f32),
    pub trailing: (f32, f32),
    pub trailing_icon: f32,
}

pub fn metrics(size: ButtonSize) -> Metrics {
    macro_rules! size {
        ($t:ident) => {
            Metrics {
                gap: $t::BETWEEN_SPACE,
                inner: $t::INNER_CORNER_CORNER_SIZE,
                inner_pressed: $t::INNER_PRESSED_CORNER_CORNER_SIZE,
                inner_hovered: $t::INNER_HOVERED_CORNER_CORNER_SIZE,
                leading: ($t::LEADING_BUTTON_LEADING_SPACE, $t::LEADING_BUTTON_TRAILING_SPACE),
                trailing: ($t::TRAILING_BUTTON_LEADING_SPACE, $t::TRAILING_BUTTON_TRAILING_SPACE),
                trailing_icon: $t::TRAILING_ICON_SIZE,
            }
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
