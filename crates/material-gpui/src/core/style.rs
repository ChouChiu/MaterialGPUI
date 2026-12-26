//! Design style selection

/// Which generation of Material Design a component renders as
///
/// The theme holds the app-wide style and components can override it individually.
/// New generations are added as variants, which is why the enum is non-exhaustive
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum DesignStyle {
    /// Material 3 baseline
    Md3,
    /// Material 3 Expressive
    #[default]
    M3e,
}

impl DesignStyle {
    pub const ALL: [Self; 2] = [Self::Md3, Self::M3e];

    pub const fn is_expressive(self) -> bool {
        matches!(self, Self::M3e)
    }
}
