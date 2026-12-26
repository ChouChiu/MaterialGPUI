//! Text styling from type scale roles
//!
//! Spec: <https://m3.material.io/styles/typography/applying-type>

use gpui::Styled;

use crate::core::tokens::TypeRole;
use crate::core::typography::Typography;

pub trait Typeset: Styled + Sized {
    /// Set this element's text in a type scale role: family, size, line height and weight
    ///
    /// GPUI has no letter spacing, so the role's tracking is not applied
    fn typeset(self, role: TypeRole, typography: &Typography) -> Self {
        let t = role.metrics();
        self.font_family(typography.family(role)).text_size(t.size).line_height(t.line_height).font_weight(t.weight)
    }
}

impl<E: Styled> Typeset for E {}
