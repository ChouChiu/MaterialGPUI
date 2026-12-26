//! Sizes, colors and shapes of the button group, per variant and design style

use crate::core::tokens::{Corners, standard_button_group_small as standard};

/// Share of a pressed item's width it takes from its neighbours
pub const EXPANDED_RATIO: f32 = standard::PRESSED_ITEM_WIDTH_MULTIPLIER_PERCENT / 100.0;
/// A released item returns only after its press progress passes this
pub(super) const RELEASE_AFTER: f32 = 0.75;

/// Corners of item `i` of `n` in a connected group: outer sides fully round, inner sides `inner`
pub fn connected_corners(i: usize, n: usize, inner: f32) -> Corners {
    let start = if i == 0 { f32::INFINITY } else { inner };
    let end = if i + 1 == n { f32::INFINITY } else { inner };
    Corners::new(start, end, end, start)
}
