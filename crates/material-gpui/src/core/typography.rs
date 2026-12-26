//! Type scale: 15 baseline roles plus 15 emphasized roles
//!
//! Spec: <https://m3.material.io/styles/typography/type-scale-tokens>
//!
//! When the `embed-fonts` feature is enabled, static Roboto Flex instances are bundled for the
//! weights used by the type scale (400, 500, and 700; add 600 in `xtask/fonts/build.py` if a
//! future token adopts `WeightSemibold`).

use gpui::{FontWeight, Pixels, SharedString, px};

use super::tokens::{FontRole, TypeRole, TypeStyle};

/// Family name of the embedded Roboto Flex, see `shared::fonts`
pub const ROBOTO_FLEX: &str = "Roboto Flex";

/// Font families for the brand and plain roles
#[derive(Debug, Clone, PartialEq)]
pub struct Typography {
    /// Font family used for display, headline, and title roles
    pub brand: SharedString,
    /// Font family used for body and label roles
    pub plain: SharedString,
}

impl Typography {
    /// Embedded Roboto Flex when the `embed-fonts` feature is on, otherwise the system UI font
    pub fn new() -> Self {
        let family: SharedString = if cfg!(feature = "embed-fonts") { ROBOTO_FLEX.into() } else { ".SystemUIFont".into() };
        Self { brand: family.clone(), plain: family }
    }

    /// Resolve the font family for a given [`TypeRole`]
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
    /// Font size in logical pixels
    pub size: Pixels,
    /// Line height in logical pixels
    pub line_height: Pixels,
    /// Numeric font weight (e.g. 400, 500, 700)
    pub weight: FontWeight,
    /// Letter spacing (tracking) in logical pixels
    pub tracking: Pixels,
}

impl From<TypeStyle> for TextMetrics {
    fn from(s: TypeStyle) -> Self {
        Self { size: px(s.size), line_height: px(s.line_height), weight: FontWeight(s.weight as f32), tracking: px(s.tracking) }
    }
}

impl TypeRole {
    /// Pixel metrics for this type scale role
    pub fn metrics(self) -> TextMetrics {
        self.style().into()
    }
}
