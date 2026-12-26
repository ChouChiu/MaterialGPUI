//! Interaction state layers
//!
//! Spec: <https://m3.material.io/foundations/interaction/states/state-layers>

use crate::core::tokens::state_layer;

/// Interaction state a component is drawn in
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Interaction {
    #[default]
    Enabled,
    Hovered,
    Focused,
    Pressed,
    Dragged,
}

impl Interaction {
    /// Opacity of the state layer drawn with the content color over the container
    pub const fn layer_opacity(self) -> f32 {
        match self {
            Self::Enabled => 0.0,
            Self::Hovered => state_layer::HOVER_OPACITY,
            Self::Focused => state_layer::FOCUS_OPACITY,
            Self::Pressed => state_layer::PRESSED_OPACITY,
            Self::Dragged => state_layer::DRAGGED_OPACITY,
        }
    }
}
