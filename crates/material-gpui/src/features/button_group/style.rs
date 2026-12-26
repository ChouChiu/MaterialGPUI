//! Sizes, colors and shapes of the button group, per variant and design style

use crate::core::tokens::{Corners, connected_button_group_small as connected, standard_button_group_small as standard};
use crate::features::button::ButtonSize;

/// Share of a pressed item's width it takes from its neighbours
pub const EXPANDED_RATIO: f32 = standard::PRESSED_ITEM_WIDTH_MULTIPLIER_PERCENT / 100.0;
/// A released item returns only after its press progress passes this
pub(super) const RELEASE_AFTER: f32 = 0.75;

/// Space between items in a standard button group per size (M3 Expressive spec: XS 18 / S 12 / M-XL 8 dp)
pub fn standard_gap(size: ButtonSize) -> f32 {
    match size {
        ButtonSize::ExtraSmall => 18.0,
        ButtonSize::Small => standard::BETWEEN_SPACE,
        ButtonSize::Medium | ButtonSize::Large | ButtonSize::ExtraLarge => 8.0,
    }
}

/// Resting and pressed inner corner radius in dp for a connected button group per size
pub fn connected_inner_corners(size: ButtonSize) -> (f32, f32) {
    match size {
        ButtonSize::ExtraSmall => (4.0, 2.0),
        ButtonSize::Small => (connected::INNER_CORNER_CORNER_SIZE, connected::PRESSED_INNER_CORNER_CORNER_SIZE),
        ButtonSize::Medium => (8.0, 4.0),
        ButtonSize::Large => (16.0, 8.0),
        ButtonSize::ExtraLarge => (20.0, 12.0),
    }
}

/// Corners of item `i` of `n` in a connected group: outer sides fully round, inner sides `inner`
pub fn connected_corners(i: usize, n: usize, inner: f32) -> Corners {
    let start = if i == 0 { f32::INFINITY } else { inner };
    let end = if i + 1 == n { f32::INFINITY } else { inner };
    Corners::new(start, end, end, start)
}
