//! Lists: baseline and expressive (segmented) list items with leading and trailing slots
//!
//! Spec: <https://m3.material.io/components/lists/specs>
//!
//! Baseline (`Md3`) items are square and run edge to edge, optionally separated by inset
//! dividers. Expressive (`M3e`) lists are segmented: items sit 2 dp apart with 4 dp inner and
//! 16 dp outer corners, round to 16 dp when selected, and morph toward the selected shape while
//! hovered (12 dp) and pressed (16 dp). Item heights grow with the lines shown, 56, 72 and 88 dp,
//! and three-line items align their slots to the top. Interactive variants include
//! [`ExpandableListItem`], [`ReorderableList`] and [`RevealListItem`]

mod expandable;
mod reorderable;
mod reveal;
mod style;

pub use expandable::ExpandableListItem;
pub use reorderable::{ReorderHandler, ReorderableItem, ReorderableList};
pub use reveal::{RevealAction, RevealListItem};

use std::rc::Rc;

use gpui::{
    AnyElement, App, ClickEvent, ElementId, IntoElement, ParentElement, RenderOnce, SharedString, Styled, Window, div, prelude::*, px,
};

use crate::core::color::mix;
use crate::core::motion::{TimedSpec, curve, settle};
use crate::core::theme::ActiveTheme;
use crate::core::tokens::{ColorRole, MotionKey, list as tk, motion};
use crate::features::divider::Divider;
use crate::shared::geometry::lerp_corners;
use crate::shared::icon::{Icon, IconName};
use crate::shared::interaction::{ClickHandler, Surface, a11y_disabled, child_id, interactive, use_state};
use crate::shared::text::Typeset;
use crate::shared::tween::DualTrack;

pub use style::*;

/// Leading slot of a list item
pub enum Leading {
    Icon(IconName),
    /// A 40 dp circle holding a letter or two
    Avatar(SharedString),
    /// Any element: an image, a checkbox, a radio button
    Element(AnyElement),
}

/// Trailing slot of a list item
pub enum Trailing {
    Icon(IconName),
    /// Short text such as a count or a time
    Text(SharedString),
    /// Any element: a switch, a checkbox, an icon button
    Element(AnyElement),
}

#[derive(IntoElement)]
pub struct ListItem {
    id: ElementId,
    headline: SharedString,
    overline: Option<SharedString>,
    supporting: Option<SharedString>,
    supporting_lines: usize,
    leading: Option<Leading>,
    trailing: Option<Trailing>,
    selected: bool,
    disabled: bool,
    transparent: bool,
    container: Option<ColorRole>,
    center_leading: bool,
    on_click: Option<ClickHandler>,
    /// Index and count within a segmented list, set by [`List`]
    segment: Option<(usize, usize)>,
}

impl ListItem {
    pub fn new(id: impl Into<ElementId>, headline: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            headline: headline.into(),
            overline: None,
            supporting: None,
            supporting_lines: 1,
            leading: None,
            trailing: None,
            selected: false,
            disabled: false,
            transparent: false,
            container: None,
            center_leading: false,
            on_click: None,
            segment: None,
        }
    }

    pub fn overline(mut self, text: impl Into<SharedString>) -> Self {
        self.overline = Some(text.into());
        self
    }

    /// Supporting text below the headline; `lines` is 1 or 2 and sets the item height
    pub fn supporting(mut self, text: impl Into<SharedString>, lines: usize) -> Self {
        self.supporting = Some(text.into());
        self.supporting_lines = lines.clamp(1, 2);
        self
    }

    pub fn leading(mut self, leading: Leading) -> Self {
        self.leading = Some(leading);
        self
    }

    pub fn leading_icon(self, icon: impl Into<IconName>) -> Self {
        self.leading(Leading::Icon(icon.into()))
    }

    pub fn trailing(mut self, trailing: Trailing) -> Self {
        self.trailing = Some(trailing);
        self
    }

    pub fn trailing_icon(self, icon: impl Into<IconName>) -> Self {
        self.trailing(Trailing::Icon(icon.into()))
    }

    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Draw no container while unselected, for items on another surface such as a search view,
    /// a sheet or a dialog
    pub fn transparent(mut self) -> Self {
        self.transparent = true;
        self
    }

    /// Container role for unselected items on a grouped surface, selection keeps its own tokens
    pub fn container_color(mut self, role: ColorRole) -> Self {
        self.container = Some(role);
        self
    }

    /// Center the leading slot vertically while text and trailing metadata retain their alignment
    pub fn center_leading(mut self, centered: bool) -> Self {
        self.center_leading = centered;
        self
    }

    pub fn on_click(mut self, f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_click = Some(Rc::new(f));
        self
    }

    /// Lines of text the item shows, which sets its height
    pub fn lines(&self) -> usize {
        let extra = if self.overline.is_some() { 1 } else { 0 };
        let supporting = if self.supporting.is_some() { self.supporting_lines } else { 0 };
        (1 + extra + supporting).min(3)
    }
}

impl RenderOnce for ListItem {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let lines = self.lines();
        let theme = cx.theme().clone();
        let style = theme.style;
        let segmented = self.segment.is_some();
        let sel_target = if self.selected { 1.0 } else { 0.0 };
        let sel_anim = window.use_keyed_state(child_id(&self.id, "select"), cx, |_, _| DualTrack::at(sel_target));
        let sel_spec = TimedSpec::symmetric(motion::DURATION_SHORT4, curve::FAST_OUT_SLOW_IN);
        if sel_anim.update(cx, |s, cx| s.advance(style, sel_target, MotionKey::FastEffects, settle::FADE, sel_spec, cx)) {
            window.request_animation_frame();
        }
        let sel_t = sel_anim.read(cx).value().clamp(0.0, 1.0);
        let mut unsel_col = item_colors(&theme, false, self.disabled, segmented);
        let sel_col = item_colors(&theme, true, self.disabled, segmented);
        if let Some(role) = self.container {
            unsel_col.container = theme.color(role);
        }
        if self.transparent {
            unsel_col.container = gpui::transparent_black();
        }
        let col = ItemColors {
            container: mix(unsel_col.container, sel_col.container, sel_t),
            headline: mix(unsel_col.headline, sel_col.headline, sel_t),
            supporting: mix(unsel_col.supporting, sel_col.supporting, sel_t),
            overline: mix(unsel_col.overline, sel_col.overline, sel_t),
            leading: mix(unsel_col.leading, sel_col.leading, sel_t),
            trailing: mix(unsel_col.trailing, sel_col.trailing, sel_t),
            trailing_text: mix(unsel_col.trailing_text, sel_col.trailing_text, sel_t),
        };
        let typo = &theme.typography;
        let expressive = style.is_expressive();
        let icon_size = if expressive { tk::ITEM_LEADING_ICON_EXPRESSIVE_SIZE } else { tk::ITEM_LEADING_ICON_SIZE };
        let trailing_size = if expressive { tk::ITEM_TRAILING_ICON_EXPRESSIVE_SIZE } else { tk::ITEM_TRAILING_ICON_SIZE };
        let h = item_height(lines);

        let name = self.headline.clone();
        let description = self.supporting.clone();
        let mut text = div().flex().flex_col().flex_1().min_w_0();
        if let Some(o) = self.overline {
            text = text.child(div().text_color(col.overline).typeset(tk::ITEM_OVERLINE_FONT, typo).child(o));
        }
        text = text.child(div().text_color(col.headline).typeset(tk::ITEM_LABEL_TEXT_FONT, typo).truncate().child(self.headline));
        if let Some(s) = self.supporting {
            let mut s = div().text_color(col.supporting).typeset(tk::ITEM_SUPPORTING_TEXT_FONT, typo).child(s);
            s = if self.supporting_lines == 1 { s.truncate() } else { s.line_clamp(2).text_ellipsis() };
            text = text.child(s);
        }

        let mut row = div()
            .id(self.id.clone())
            .flex()
            .w_full()
            .gap(px(tk::ITEM_BETWEEN_SPACE))
            .min_h(px(h))
            .pl(px(tk::ITEM_LEADING_SPACE))
            .pr(px(tk::ITEM_TRAILING_SPACE))
            .pt(px(tk::ITEM_TOP_SPACE))
            .pb(px(tk::ITEM_BOTTOM_SPACE))
            .bg(col.container);
        row = row.role(gpui::Role::ListItem).aria_label(name);
        if self.selected {
            row = row.aria_selected(true);
        }
        if let Some(description) = description {
            row = row.aria_description(description);
        }
        row = if lines >= 3 { row.items_start() } else { row.items_center() };
        if let Some(l) = self.leading {
            let leading = match l {
                Leading::Icon(i) => Icon::new(i).size(icon_size).color(col.leading).into_any_element(),
                Leading::Avatar(t) => {
                    let mut av = div()
                        .flex()
                        .flex_none()
                        .items_center()
                        .justify_center()
                        .size(px(tk::ITEM_LEADING_AVATAR_SIZE))
                        .rounded_full()
                        .bg(theme.color(tk::ITEM_LEADING_AVATAR_COLOR))
                        .text_color(theme.color(tk::ITEM_LEADING_AVATAR_LABEL_COLOR))
                        .typeset(tk::ITEM_LEADING_AVATAR_LABEL_FONT, typo)
                        .child(t);
                    if self.disabled {
                        av = av.opacity(tk::ITEM_DISABLED_LEADING_ICON_OPACITY);
                    }
                    av.into_any_element()
                }
                Leading::Element(e) => div().flex_none().child(e).into_any_element(),
            };
            row = if self.center_leading { row.child(div().flex_none().self_center().child(leading)) } else { row.child(leading) };
        }
        row = row.child(text);
        if let Some(t) = self.trailing {
            row = row.child(match t {
                Trailing::Icon(i) => Icon::new(i).size(trailing_size).color(col.trailing).into_any_element(),
                Trailing::Text(s) => div()
                    .flex_none()
                    .text_color(col.trailing_text)
                    .typeset(tk::ITEM_TRAILING_SUPPORTING_TEXT_FONT, typo)
                    .child(s)
                    .into_any_element(),
                Trailing::Element(e) => div().flex_none().child(e).into_any_element(),
            });
        }

        // Shapes: square in baseline; segmented items smoothly morph toward 16 dp when hovered, pressed or selected
        let corners = match self.segment {
            None => tk::ITEM_CONTAINER_SHAPE.corners(),
            Some((i, n)) => {
                let hovered = self.on_click.is_some() && !self.disabled && use_state(&self.id, window, cx).read(cx).hovered();
                let hover_anim = window.use_keyed_state(child_id(&self.id, "hover-shape"), cx, |_, _| DualTrack::at(0.0));
                let hover_spec = TimedSpec::symmetric(motion::DURATION_SHORT3, curve::FAST_OUT_SLOW_IN);
                if hover_anim.update(cx, |s, cx| {
                    s.advance(style, if hovered { 1.0 } else { 0.0 }, MotionKey::FastSpatial, settle::PROGRESS, hover_spec, cx)
                }) {
                    window.request_animation_frame();
                }
                let hover_t = hover_anim.read(cx).value().clamp(0.0, 1.0);
                let rest_inner = tk::ITEM_CONTAINER_EXPRESSIVE_SHAPE.corners().top_start;
                let hov_inner = tk::ITEM_HOVERED_CONTAINER_EXPRESSIVE_SHAPE.corners().top_start;
                let base_corners = segment_corners(i, n, rest_inner + (hov_inner - rest_inner) * hover_t);
                lerp_corners(base_corners, tk::ITEM_SELECTED_CONTAINER_EXPRESSIVE_SHAPE.corners(), sel_t)
            }
        };
        let pressed = self.segment.map(|_| tk::ITEM_PRESSED_CONTAINER_EXPRESSIVE_SHAPE.corners());
        match self.on_click {
            Some(f) if !self.disabled => {
                let theme = cx.theme();
                let surface = Surface {
                    style,
                    layer: col.headline,
                    corners,
                    pressed,
                    height: h,
                    disabled: false,
                    focus_ring: Some(theme.color(tk::FOCUS_INDICATOR_COLOR)),
                    elevation: None,
                    outline: None,
                };
                let row = row.cursor_pointer().on_click(move |e, w, cx| f(e, w, cx));
                interactive(row, self.id, surface, window, cx)
            }
            _ => {
                let row = if self.disabled { a11y_disabled(row) } else { row };
                row.rounded_tl(px(corners.top_start))
                    .rounded_tr(px(corners.top_end))
                    .rounded_br(px(corners.bottom_end))
                    .rounded_bl(px(corners.bottom_start))
                    .into_any_element()
            }
        }
    }
}

/// A list of items; segmented in M3 Expressive, edge to edge in baseline
#[derive(IntoElement)]
pub struct List {
    id: ElementId,
    items: Vec<ListItem>,
    dividers: bool,
    segmented: Option<bool>,
}

impl List {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self { id: id.into(), items: Vec::new(), dividers: false, segmented: None }
    }

    pub fn item(mut self, item: ListItem) -> Self {
        self.items.push(item);
        self
    }

    pub fn items(mut self, items: impl IntoIterator<Item = ListItem>) -> Self {
        self.items.extend(items);
        self
    }

    /// Inset dividers between items of a standard list
    pub fn dividers(mut self, dividers: bool) -> Self {
        self.dividers = dividers;
        self
    }

    /// Segmented or standard; defaults to segmented in M3 Expressive and standard in baseline
    pub fn segmented(mut self, segmented: bool) -> Self {
        self.segmented = Some(segmented);
        self
    }
}

impl RenderOnce for List {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let segmented = self.segmented.unwrap_or(cx.theme().style.is_expressive());
        let n = self.items.len();
        let mut col = div().id(self.id.clone()).role(gpui::Role::List).flex().flex_col().w_full();
        if segmented {
            col = col.gap(px(tk::SEGMENTED_GAP));
        }
        for (i, mut item) in self.items.into_iter().enumerate() {
            if segmented {
                item.segment = Some((i, n));
            }
            col = col.child(item);
            if self.dividers && !segmented && i + 1 < n {
                col = col.child(
                    div()
                        .id(child_id(&self.id, format!("divider{i}")))
                        .pt(px(tk::DIVIDER_TOP_SPACE))
                        .pb(px(tk::DIVIDER_BOTTOM_SPACE))
                        .child(Divider::horizontal().inset(tk::DIVIDER_LEADING_SPACE, tk::DIVIDER_TRAILING_SPACE)),
                );
            }
        }
        col
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::tokens::Corners;

    #[test]
    fn height_follows_lines() {
        assert_eq!(ListItem::new("a", "One").lines(), 1);
        assert_eq!(ListItem::new("a", "Two").supporting("s", 1).lines(), 2);
        assert_eq!(ListItem::new("a", "Three").supporting("s", 2).lines(), 3);
        assert_eq!(ListItem::new("a", "Three").overline("o").supporting("s", 2).lines(), 3);
        assert_eq!((item_height(1), item_height(2), item_height(3)), (56.0, 72.0, 88.0));
    }

    #[test]
    fn segments_round_only_the_outer_corners() {
        assert_eq!(segment_corners(0, 3, 4.0), Corners::new(16.0, 16.0, 4.0, 4.0));
        assert_eq!(segment_corners(1, 3, 4.0), Corners::all(4.0));
        assert_eq!(segment_corners(2, 3, 4.0), Corners::new(4.0, 4.0, 16.0, 16.0));
        assert_eq!(segment_corners(0, 1, 4.0), Corners::all(16.0));
    }
}
