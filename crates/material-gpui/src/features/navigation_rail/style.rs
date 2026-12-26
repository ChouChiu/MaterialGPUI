//! Sizes, colors and shapes of the navigation rail, per variant and design style

use crate::core::tokens::ColorRole;

/// Space above and below a collapsed destination
pub const ITEM_VERTICAL_PADDING: f32 = 4.0;
/// Active label color of the baseline rail
pub const BASELINE_ACTIVE_LABEL: ColorRole = ColorRole::OnSurface;
/// Flutter `navigation_rail.dart` `kThemeAnimationDuration`
pub(super) const EXPAND_MS: f32 = 200.0;
