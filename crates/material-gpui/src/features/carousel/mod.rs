//! Carousel: multi-browse, hero, center-aligned hero, uncontained and full-screen layouts
//!
//! Spec: <https://m3.material.io/components/carousel/specs>
//!
//! Items are laid out against keylines, the sizes slots take across the container, following
//! Compose's `KeylineList`: multi-browse uses large slots, one medium and one small (40 to 56 dp)
//! slot; hero a large slot and a small one; center-aligned hero a small, a large and a small
//! slot; uncontained only large slots; full screen one slot as wide as the container. As the
//! carousel scrolls, an item takes the size of the slot it passes through, so it shrinks to
//! small while it leaves at the start. At the end of a multi-browse or hero carousel the small
//! and medium slots move to the start, so the last item can be large too. Padding is 16 dp at the sides (none for full screen), 8 dp
//! between items (16 dp full screen) and 8 dp above and below, with 28 dp item corners. The wheel
//! scrolls on the default spatial spring in `M3e` or a 300 ms ease-out curve in `Md3`; hero and
//! full-screen layouts snap one item per step.
//!
//! A small item has no room for text (<https://m3.material.io/components/carousel/guidelines>):
//! build items with [`Carousel::item_with`] to fade labels out as an item shrinks.
//!
//! GPUI clips to rectangles, so item content is not clipped to the rounded corners; give images
//! their own rounding, see `HANDOFF.md`

mod layout;
mod scroll;
mod style;

use std::rc::Rc;

use gpui::{
    AnyElement, App, ElementId, InteractiveElement, IntoElement, ParentElement, RenderOnce, SharedString, StatefulInteractiveElement,
    Styled, Window, canvas, div, px,
};

use crate::core::theme::ActiveTheme;
use crate::core::tokens::{ColorRole, Corners};
use crate::shared::interaction::{Surface, child_id, interactive};
use layout::Track;
use scroll::Scroll;

pub use style::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum CarouselLayout {
    #[default]
    MultiBrowse,
    Hero,
    CenterHero,
    Uncontained,
    FullScreen,
}

impl CarouselLayout {
    pub const ALL: [Self; 5] = [Self::MultiBrowse, Self::Hero, Self::CenterHero, Self::Uncontained, Self::FullScreen];

    fn snaps(self) -> bool {
        matches!(self, Self::Hero | Self::CenterHero | Self::FullScreen)
    }
}

pub use layout::{end_keylines, keylines, size_at, slot_start};

/// An item's content, fixed or built for the size the item currently has
enum ItemContent {
    Fixed(AnyElement),
    Sized(Box<dyn FnOnce(f32) -> AnyElement>),
}

struct Item {
    content: ItemContent,
    label: Option<SharedString>,
}

pub type SelectHandler = Rc<dyn Fn(usize, &mut Window, &mut App)>;

#[derive(IntoElement)]
pub struct Carousel {
    id: ElementId,
    layout: CarouselLayout,
    items: Vec<Item>,
    width: f32,
    height: f32,
    large: f32,
    fill: bool,
    on_click: Option<SelectHandler>,
}

impl Carousel {
    pub fn new(id: impl Into<ElementId>, layout: CarouselLayout) -> Self {
        Self { id: id.into(), layout, items: Vec::new(), width: 600.0, height: 220.0, large: 186.0, fill: false, on_click: None }
    }

    pub fn item(mut self, el: impl IntoElement) -> Self {
        self.items.push(Item { content: ItemContent::Fixed(el.into_any_element()), label: None });
        self
    }

    /// An item built for its current size: `f` gets how far the item is expanded, 0 at the small
    /// size and 1 at the large one. Text does not fit a small item, so fade it out with this
    /// value before the item gets there
    pub fn item_with<E: IntoElement>(mut self, f: impl FnOnce(f32) -> E + 'static) -> Self {
        self.items.push(Item { content: ItemContent::Sized(Box::new(move |expanded| f(expanded).into_any_element())), label: None });
        self
    }

    /// Label the most recently added item, including when its visual caption is hidden
    pub fn item_accessible_label(mut self, label: impl Into<SharedString>) -> Self {
        if let Some(item) = self.items.last_mut() {
            item.label = Some(label.into());
        }
        self
    }

    /// Container size in dp
    pub fn size(mut self, width: f32, height: f32) -> Self {
        if width.is_finite() && width > 0.0 {
            self.width = width;
        }
        if height.is_finite() && height > 0.0 {
            self.height = height;
        }
        self
    }

    /// Take the container's width instead of the `size` width, measured in the previous frame
    pub fn fill(mut self, fill: bool) -> Self {
        self.fill = fill;
        self
    }

    /// Preferred width of large items, which the multi-browse and uncontained layouts start from
    pub fn item_width(mut self, width: f32) -> Self {
        if width.is_finite() && width > 0.0 {
            self.large = width;
        }
        self
    }

    pub fn on_click(mut self, f: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_click = Some(Rc::new(f));
        self
    }
}

impl RenderOnce for Carousel {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let scroll = Scroll::for_carousel(&self.id, window, cx);
        let measured = scroll.read(cx).measured.clone();
        let width = if self.fill && measured.get() > 0.0 { measured.get() } else { self.width };
        let count = self.items.len();
        let geometry = Track::new(self.layout, width, self.height, self.large, count);
        let theme = cx.theme().clone();
        let (offset, moving) = Scroll::advance(&scroll, theme.style, geometry.max_offset, window, cx);
        let placement = geometry.place(offset);
        let pending_focus = Scroll::focus_target(&scroll, width, moving, window, cx);

        let track = div().relative().size_full().overflow_hidden().children(placement.visible(self.items).map(|(slot, item)| {
            let id = child_id(&self.id, slot.index.to_string());
            let content = match item.content {
                ItemContent::Fixed(el) => el,
                ItemContent::Sized(build) => build(slot.expansion),
            };
            let mut el = div().id(id.clone()).size_full().overflow_hidden().bg(theme.color(ITEM_CONTAINER)).child(content);
            let child = if let Some(select) = self.on_click.clone() {
                let index = slot.index;
                el = el
                    .role(gpui::Role::Button)
                    .aria_position_in_set(index + 1)
                    .aria_size_of_set(count)
                    .cursor_pointer()
                    .on_click(move |_, w, cx| select(index, w, cx))
                    .on_key_down(Scroll::keyboard(scroll.clone(), index, count - 1, geometry.max_offset));
                if let Some(label) = item.label {
                    el = el.aria_label(label);
                }
                if let Some(focus) = &pending_focus {
                    focus.handoff(&slot, &id, &scroll, window, cx);
                }
                let surface = Surface {
                    style: theme.style,
                    layer: theme.color(ColorRole::OnSurface),
                    corners: Corners::all(ITEM_RADIUS),
                    pressed: None,
                    height: geometry.item_height,
                    disabled: false,
                    focus_ring: Some(theme.color(ColorRole::Secondary)),
                    elevation: None,
                    outline: None,
                };
                interactive(el, id, surface, window, cx)
            } else {
                el.rounded(px(ITEM_RADIUS)).into_any_element()
            };
            // The interactive surface is relative, so the wrapper owns absolute positioning
            div().absolute().left(px(slot.left)).top(px(geometry.top)).w(px(slot.width)).h(px(geometry.item_height)).child(child)
        }));

        let root = div().id(self.id).flex_none().h(px(self.height));
        let root = if self.on_click.is_some() { root.role(gpui::Role::Group).track_focus(&scroll.read(cx).focus) } else { root };
        let root = if self.fill {
            // Record the laid out width and lay out again when it changes
            let probe = canvas(
                move |bounds, window, _| {
                    let width = f32::from(bounds.size.width);
                    if (width - measured.get()).abs() > 0.5 {
                        measured.set(width);
                        window.refresh();
                    }
                },
                |_, _, _, _| {},
            )
            .absolute()
            .top_0()
            .left_0()
            .size_full();
            root.relative().w_full().child(probe)
        } else {
            root.w(px(width))
        };
        root.child(track).on_scroll(Scroll::wheel(scroll, placement.scroll_step(), geometry.max_offset, self.layout.snaps()))
    }
}
