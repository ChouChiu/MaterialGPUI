//! Keyline geometry independent of rendering, scroll input and focus

use super::{CarouselLayout, style::*};

/// Slot sizes across a container `width` dp wide for a layout with this preferred large size
pub fn keylines(layout: CarouselLayout, width: f32, large: f32) -> Vec<f32> {
    let pad = if layout == CarouselLayout::FullScreen { 0.0 } else { SIDE_PADDING };
    let avail = (width - 2.0 * pad).max(0.0);
    let small = SMALL_MAX.min((avail * 0.1).max(SMALL_MIN));
    match layout {
        CarouselLayout::FullScreen => vec![width],
        CarouselLayout::Uncontained => {
            let n = ((avail + ITEM_SPACE) / (large + ITEM_SPACE)).ceil().max(1.0) as usize;
            vec![large; n + 1]
        }
        CarouselLayout::Hero => vec![(avail - small - ITEM_SPACE).max(small), small],
        CarouselLayout::CenterHero => vec![small, (avail - 2.0 * small - 2.0 * ITEM_SPACE).max(small), small],
        CarouselLayout::MultiBrowse => {
            let medium = (large + small) / 2.0;
            let rest = avail - medium - small - 2.0 * ITEM_SPACE;
            let n = ((rest + ITEM_SPACE) / (large + ITEM_SPACE)).floor().max(1.0);
            // Large items grow or shrink so the slots fill the container exactly
            let l = ((rest - (n - 1.0) * ITEM_SPACE) / n).max(medium);
            let mut v = vec![l; n as usize];
            v.extend([medium, small]);
            v
        }
    }
}

/// Size of an item at fractional slot `k`: between the slots it straddles, shrinking to `small`
/// while it leaves before the first slot
pub fn size_at(keys: &[f32], k: f32, small: f32) -> f32 {
    if keys.is_empty() {
        return 0.0;
    }
    if k < 0.0 {
        return small + (keys[0] - small) * (1.0 + k).clamp(0.0, 1.0);
    }
    let i = k.floor() as usize;
    let i = i.min(keys.len() - 1);
    let a = keys[i];
    let b = keys[(i + 1).min(keys.len() - 1)];
    a + (b - a) * k.fract()
}

/// Number of slots after the large ones, which move to the start as a carousel reaches its end
pub(super) fn end_steps(keys: &[f32]) -> usize {
    let first = keys.first().copied().unwrap_or(0.0);
    keys.len() - keys.iter().take_while(|&&w| w == first).count()
}

/// Keylines `e` steps into the end of a carousel, `0..=end_steps`
///
/// Step `j` moves the last `j` of the slots after the large ones, nearest first, to the start:
/// `[L, L, M, S]` becomes `[S, L, L, M]` and then `[S, M, L, L]`, so the last item ends in a
/// large slot as Compose's end keyline steps do. Between steps the widths blend; every step is
/// a permutation of the same widths, so the row keeps its total width
pub fn end_keylines(keys: &[f32], e: f32) -> Vec<f32> {
    let tail = end_steps(keys);
    let lead = keys.len() - tail;
    let state = |j: usize| -> Vec<f32> {
        let j = j.min(tail);
        let moved = keys[keys.len() - j..].iter().rev();
        moved.chain(&keys[..lead]).chain(&keys[lead..keys.len() - j]).copied().collect()
    };
    let e = e.clamp(0.0, tail as f32);
    let (a, b) = (state(e.floor() as usize), state(e.ceil() as usize));
    a.iter().zip(&b).map(|(x, y)| x + (y - x) * e.fract()).collect()
}

/// Distance from the first slot's start to fractional slot `k`
pub fn slot_start(keys: &[f32], k: f32, gap: f32) -> f32 {
    let i = k.floor().max(0.0) as usize;
    let full: f32 = keys.iter().take(i).map(|w| w + gap).sum();
    let next = keys.get(i).or(keys.last()).copied().unwrap_or(0.0);
    full + k.fract() * (next + gap)
}

/// Geometry that stays fixed while the spring advances within this render
pub(super) struct Track {
    layout: CarouselLayout,
    keys: Vec<f32>,
    width: f32,
    small: f32,
    large: f32,
    base: f32,
    tail: usize,
    gap: f32,
    pub max_offset: f32,
    pub top: f32,
    pub item_height: f32,
}

impl Track {
    pub fn new(layout: CarouselLayout, width: f32, height: f32, preferred_width: f32, count: usize) -> Self {
        let keys = keylines(layout, width, preferred_width);
        let small = *keys.last().expect("each layout has at least one slot");
        let large = keys.iter().copied().fold(small, f32::max);
        let full = layout == CarouselLayout::FullScreen;
        let gap = if full { FULL_SCREEN_ITEM_SPACE } else { ITEM_SPACE };
        let top = if full { 0.0 } else { VERTICAL_PADDING };
        let base = count.saturating_sub(keys.len()) as f32;
        // After the last item reaches the last slot, move the small slots to the start
        let tail = match layout {
            CarouselLayout::MultiBrowse | CarouselLayout::Hero if count >= keys.len() => end_steps(&keys),
            _ => 0,
        };
        let max_offset = match layout {
            CarouselLayout::FullScreen => count.saturating_sub(1) as f32,
            CarouselLayout::CenterHero if count > 1 => base + 1.0,
            CarouselLayout::Uncontained => {
                let full_slots = ((width - 2.0 * SIDE_PADDING + gap) / (preferred_width + gap)).floor().max(1.0) as usize;
                count.saturating_sub(full_slots) as f32
            }
            _ => base + tail as f32,
        };
        Self { layout, keys, width, small, large, base, tail, gap, max_offset, top, item_height: (height - 2.0 * top).max(0.0) }
    }

    pub fn place(&self, offset: f32) -> Placement<'_> {
        let (keys, offset) = if self.tail > 0 && offset > self.base {
            (std::borrow::Cow::Owned(end_keylines(&self.keys, offset - self.base)), self.base)
        } else {
            (std::borrow::Cow::Borrowed(self.keys.as_slice()), offset)
        };
        Placement { track: self, keys, offset }
    }
}

pub(super) struct Placement<'a> {
    track: &'a Track,
    keys: std::borrow::Cow<'a, [f32]>,
    offset: f32,
}

pub(super) struct Slot {
    pub index: usize,
    pub left: f32,
    pub width: f32,
    pub expansion: f32,
}

impl Placement<'_> {
    pub fn scroll_step(&self) -> f32 {
        self.keys[0] + self.track.gap
    }

    /// Pair item content with visible geometry, without allocating another list
    pub fn visible<T>(&self, items: impl IntoIterator<Item = T>) -> impl Iterator<Item = (Slot, T)> {
        let Track { layout, width, small, large, gap, .. } = *self.track;
        let pad = if layout == CarouselLayout::FullScreen { 0.0 } else { SIDE_PADDING };
        // A center-aligned hero starts with its first item in the large slot
        let lead = if layout == CarouselLayout::CenterHero { 1.0 } else { 0.0 };
        let mut x = None;
        items
            .into_iter()
            .enumerate()
            .map(move |(i, item)| (i, item, i as f32 - self.offset + lead))
            .skip_while(|(_, _, k)| *k <= -1.0)
            .map_while(move |(index, item, k)| {
                if k >= self.keys.len() as f32 && layout != CarouselLayout::Uncontained {
                    return None;
                }
                let left = *x.get_or_insert_with(|| if k < 0.0 { pad + k * (small + gap) } else { pad + slot_start(&self.keys, k, gap) });
                if left > width {
                    return None;
                }
                let width = size_at(&self.keys, k, small);
                x = Some(left + (width + gap));
                let expansion = if large - small <= f32::EPSILON { 1.0 } else { ((width - small) / (large - small)).clamp(0.0, 1.0) };
                Some((Slot { index, left, width, expansion }, item))
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keylines_fill_the_container() {
        let keys = keylines(CarouselLayout::MultiBrowse, 600.0, 186.0);
        let total: f32 = keys.iter().sum::<f32>() + ITEM_SPACE * (keys.len() - 1) as f32;
        assert!((total - (600.0 - 2.0 * SIDE_PADDING)).abs() < 0.01);
        assert_eq!(*keys.last().unwrap(), SMALL_MAX);
        let hero = keylines(CarouselLayout::Hero, 600.0, 186.0);
        assert_eq!(hero.len(), 2);
        assert_eq!(keylines(CarouselLayout::FullScreen, 600.0, 186.0), vec![600.0]);
    }

    #[test]
    fn items_shrink_through_the_slots() {
        let keys = [200.0, 120.0, 50.0];
        assert_eq!(size_at(&keys, 0.0, 50.0), 200.0);
        assert_eq!(size_at(&keys, 0.5, 50.0), 160.0);
        assert_eq!(size_at(&keys, -0.5, 50.0), 125.0);
        assert_eq!(size_at(&keys, 5.0, 50.0), 50.0);
        assert_eq!(slot_start(&keys, 1.0, 8.0), 208.0);
        assert_eq!(slot_start(&keys, 1.5, 8.0), 272.0);
    }

    #[test]
    fn the_end_moves_small_slots_to_the_start() {
        let keys = [200.0, 200.0, 120.0, 40.0];
        assert_eq!(end_steps(&keys), 2);
        assert_eq!(end_keylines(&keys, 0.0), keys.to_vec());
        assert_eq!(end_keylines(&keys, 1.0), vec![40.0, 200.0, 200.0, 120.0]);
        assert_eq!(end_keylines(&keys, 2.0), vec![40.0, 120.0, 200.0, 200.0]);
        let half = end_keylines(&keys, 0.5);
        assert_eq!(half, vec![120.0, 200.0, 160.0, 80.0]);
        assert_eq!(half.iter().sum::<f32>(), keys.iter().sum::<f32>());
        assert_eq!(end_keylines(&[300.0, 50.0], 1.0), vec![50.0, 300.0]);
    }
}
