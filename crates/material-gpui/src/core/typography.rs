//! Type scale: 15 baseline roles plus 15 emphasized roles
//!
//! Spec: <https://m3.material.io/styles/typography/type-scale-tokens>

use gpui::{FontWeight, Pixels, SharedString, px};

use super::tokens::{FontRole, TypeRole, TypeStyle};

/// Family name of the embedded Roboto Flex, see `shared::fonts`
pub const ROBOTO_FLEX: &str = "Roboto Flex";

/// Font families for the brand and plain roles
#[derive(Debug, Clone, PartialEq)]
pub struct Typography {
    pub brand: SharedString,
    pub plain: SharedString,
}

impl Typography {
    /// Embedded Roboto Flex when the `embed-fonts` feature is on, otherwise the system UI font
    pub fn new() -> Self {
        let family: SharedString = if cfg!(feature = "embed-fonts") { ROBOTO_FLEX.into() } else { ".SystemUIFont".into() };
        Self { brand: family.clone(), plain: family }
    }

    pub fn family(&self, role: TypeRole) -> SharedString {
        match role.style().font {
            FontRole::Brand => self.brand.clone(),
            FontRole::Plain => self.plain.clone(),
        }
    }
}

impl Default for Typography {
    fn default() -> Self {
        Self::new()
    }
}

/// Pixel metrics of a role, ready for GPUI text styling
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TextMetrics {
    pub size: Pixels,
    pub line_height: Pixels,
    pub weight: FontWeight,
    pub tracking: Pixels,
}

impl From<TypeStyle> for TextMetrics {
    fn from(s: TypeStyle) -> Self {
        Self { size: px(s.size), line_height: px(s.line_height), weight: FontWeight(s.weight as f32), tracking: px(s.tracking) }
    }
}

impl TypeRole {
    pub fn metrics(self) -> TextMetrics {
        self.style().into()
    }
}
