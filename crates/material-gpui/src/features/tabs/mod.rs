//! Tabs: primary and secondary, fixed or scrollable
//!
//! Spec: <https://m3.material.io/components/tabs/specs>
//!
//! Primary tabs mark the active tab with a 3 dp primary indicator as wide as its content (at
//! least 24 dp) with rounded top corners; secondary tabs use a 2 dp indicator across the whole
//! tab. Tabs are 48 dp tall, 64 dp when a primary tab stacks an icon over its label, and a 1 dp
//! divider runs below the row. Fixed tabs share the width equally; scrollable tabs size to their
//! labels with 16 dp padding, at least 90 dp wide, starting 52 dp in. The indicator slides to the
//! new tab and resizes on the default spatial spring. Both styles share these tokens

mod style;

use std::cell::RefCell;
use std::rc::Rc;

use gpui::{
    App, Bounds, ElementId, InteractiveElement, IntoElement, ParentElement, Pixels, RenderOnce, SharedString, StatefulInteractiveElement,
    Styled, Window, canvas, div, px,
};

use crate::core::motion::{TimedSpec, curve, settle};
use crate::core::theme::ActiveTheme;
use crate::core::tokens::{
    ColorRole, Corners, MotionKey, divider, primary_navigation_tab as primary, secondary_navigation_tab as secondary,
};
use crate::features::badge::{Badge, badged};
use crate::shared::icon::{Icon, IconName};
use crate::shared::interaction::{Surface, child_id, interactive, tab_stop, use_state};
use crate::shared::text::Typeset;
use crate::shared::tween::DualTrack;

pub use style::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum TabsVariant {
    #[default]
    Primary,
    Secondary,
}

pub struct Tab {
    label: SharedString,
    icon: Option<IconName>,
    badge: Option<Badge>,
}

impl Tab {
    pub fn new(label: impl Into<SharedString>) -> Self {
        Self { label: label.into(), icon: None, badge: None }
    }

    pub fn icon(mut self, icon: impl Into<IconName>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    pub fn badge(mut self, badge: Badge) -> Self {
        self.badge = Some(badge);
        self
    }
}

pub type SelectHandler = Rc<dyn Fn(usize, &mut Window, &mut App)>;

#[derive(IntoElement)]
pub struct Tabs {
    id: ElementId,
    variant: TabsVariant,
    tabs: Vec<Tab>,
    selected: usize,
    scrollable: bool,
    on_select: Option<SelectHandler>,
}

impl Tabs {
    pub fn new(id: impl Into<ElementId>, variant: TabsVariant, selected: usize) -> Self {
        Self { id: id.into(), variant, tabs: Vec::new(), selected, scrollable: false, on_select: None }
    }

    pub fn primary(id: impl Into<ElementId>, selected: usize) -> Self {
        Self::new(id, TabsVariant::Primary, selected)
    }

    pub fn secondary(id: impl Into<ElementId>, selected: usize) -> Self {
        Self::new(id, TabsVariant::Secondary, selected)
    }

    pub fn tab(mut self, tab: Tab) -> Self {
        self.tabs.push(tab);
        self
    }

    pub fn scrollable(mut self, scrollable: bool) -> Self {
        self.scrollable = scrollable;
        self
    }

    pub fn on_select(mut self, f: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_select = Some(Rc::new(f));
        self
    }
}

/// Tab spans relative to the row and content widths measured last frame, and the indicator springs
struct Motion {
    tabs: Vec<(f32, f32)>,
    content: Rc<RefCell<Vec<f32>>>,
    x: DualTrack,
    w: DualTrack,
    placed: bool,
    scroll: gpui::ScrollHandle,
}

/// Indicator span for the selected tab: the content width (at least 24 dp) centred in a primary
/// tab, the whole tab for a secondary one
pub fn indicator_span(primary: bool, tab: (f32, f32), content: f32) -> (f32, f32) {
    if primary {
        let w = content.max(MIN_INDICATOR_WIDTH).min(tab.1);
        (tab.0 + (tab.1 - w) / 2.0, w)
    } else {
        tab
    }
}

impl RenderOnce for Tabs {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme().clone();
        let style = theme.style;
        let typo = &theme.typography;
        let is_primary = self.variant == TabsVariant::Primary;
        let stacked = is_primary && self.tabs.iter().any(|t| t.icon.is_some());
        let height = if stacked { primary::LARGE_CONTAINER_HEIGHT } else { primary::CONTAINER_HEIGHT };
        let n = self.tabs.len();
        let selected = self.selected.min(n.saturating_sub(1));
        let (active, inactive) = if is_primary {
            (theme.color(primary::ACTIVE_LABEL_TEXT_COLOR), theme.color(primary::INACTIVE_LABEL_TEXT_COLOR))
        } else {
            (theme.color(secondary::ACTIVE_LABEL_TEXT_COLOR), theme.color(secondary::INACTIVE_LABEL_TEXT_COLOR))
        };
        let font = if is_primary { primary::LABEL_TEXT_FONT } else { secondary::LABEL_TEXT_FONT };
        let ring = theme.color(ColorRole::Secondary);
        let indicator_color = theme.color(primary::ACTIVE_INDICATOR_COLOR);
        let divider_color = theme.color(divider::COLOR);

        let motion = window.use_keyed_state(child_id(&self.id, "indicator"), cx, |_, _| Motion {
            tabs: Vec::new(),
            content: Rc::new(RefCell::new(Vec::new())),
            x: DualTrack::at(0.0),
            w: DualTrack::at(0.0),
            placed: false,
            scroll: gpui::ScrollHandle::new(),
        });
        // Target of the indicator from the bounds measured last frame
        let (x, w, ready) = motion.update(cx, |m, _| {
            let Some(&tab) = m.tabs.get(selected) else { return (0.0, 0.0, false) };
            let content = m.content.borrow().get(selected).copied().unwrap_or(tab.1);
            let (tx, tw) = indicator_span(is_primary, tab, content);
            if !m.placed {
                m.x.snap(tx);
                m.w.snap(tw);
                m.placed = true;
            }
            (tx, tw, true)
        });
        if ready {
            let spec = TimedSpec::symmetric(INDICATOR_MS, curve::FAST_OUT_SLOW_IN);
            let moving = motion.update(cx, |m, cx| {
                m.x.advance(style, x, MotionKey::DefaultSpatial, settle::PIXELS, spec, cx)
                    | m.w.advance(style, w, MotionKey::DefaultSpatial, settle::PIXELS, spec, cx)
            });
            if moving {
                window.request_animation_frame();
            }
        }
        let (ix, iw) = {
            let m = motion.read(cx);
            (m.x.value(), m.w.value())
        };

        let content_widths = motion.read(cx).content.clone();
        content_widths.borrow_mut().resize(n, 0.0);
        let pad = if self.scrollable { SCROLLABLE_EDGE_PADDING } else { 0.0 };
        // Scrollable rows size to their tabs so the container can scroll them
        let can_select = self.on_select.is_some();
        let handles: Rc<[gpui::FocusHandle]> = if can_select {
            (0..n)
                .map(|i| {
                    let id = child_id(&self.id, i.to_string());
                    tab_stop(&id, i == selected, window, cx);
                    use_state(&id, window, cx).read(cx).focus.clone()
                })
                .collect()
        } else {
            Rc::default()
        };
        let mut row = div().flex().h(px(height)).pl(px(pad));
        row = if self.scrollable { row.flex_none().pr(px(pad)) } else { row.w_full() };
        for (i, tab) in self.tabs.into_iter().enumerate() {
            let on = i == selected;
            let color = if on { active } else { inactive };
            let id = child_id(&self.id, i.to_string());
            let mut content = div().flex().items_center().justify_center().text_color(color).typeset(font, typo);
            content = if stacked { content.flex_col().gap(px(STACKED_ICON_SPACE)) } else { content.gap(px(INLINE_ICON_SPACE)) };
            // A badge overlaps a stacked icon, otherwise it follows the label
            let mut badge = tab.badge;
            if let Some(icon) = tab.icon {
                let icon = Icon::new(icon).size(primary::ICON_SIZE).color(color).filled(on);
                content = match badge.take() {
                    Some(b) if stacked => content.child(badged(icon, b)),
                    b => {
                        badge = b;
                        content.child(icon)
                    }
                };
            }
            let name = tab.label.clone();
            let label = div().whitespace_nowrap().child(tab.label);
            content = match badge {
                Some(b) => content.child(div().flex().items_center().gap(px(INLINE_BADGE_SPACE)).child(label).child(b)),
                None => content.child(label),
            };
            let widths = content_widths.clone();
            content = content.relative().child(
                canvas(
                    move |b, _, _| {
                        if let Some(w) = widths.borrow_mut().get_mut(i) {
                            *w = f32::from(b.size.width);
                        }
                    },
                    |_, _, _, _| {},
                )
                .absolute()
                .top_0()
                .left_0()
                .size_full(),
            );
            let mut el = div()
                .id(id.clone())
                .role(gpui::Role::Tab)
                .aria_label(name)
                .aria_selected(on)
                .aria_position_in_set(i + 1)
                .aria_size_of_set(n)
                .flex()
                .items_center()
                .justify_center()
                .h_full()
                .px(px(TAB_PADDING))
                .child(content);
            el = if self.scrollable { el.flex_none().min_w(px(SCROLLABLE_MIN_WIDTH)) } else { el.flex_1().min_w_0() };
            if let Some(f) = self.on_select.clone() {
                let handles = handles.clone();
                let scroll = self.scrollable.then(|| motion.clone());
                el = el.cursor_pointer().on_click(move |_, w, cx| f(i, w, cx)).on_key_down(move |e, w, cx| {
                    if e.keystroke.modifiers.modified() {
                        return;
                    }
                    let next = match e.keystroke.key.as_str() {
                        "left" => (i + n - 1) % n,
                        "right" => (i + 1) % n,
                        "home" => 0,
                        "end" => n - 1,
                        _ => return,
                    };
                    w.focus(&handles[next], cx);
                    if let Some(motion) = &scroll {
                        let m = motion.read(cx);
                        if let Some(&(x, width)) = m.tabs.get(next) {
                            let offset = m.scroll.offset();
                            let viewport = m.scroll.bounds().size.width;
                            let left = px(x) + offset.x;
                            let right = left + px(width);
                            let delta = if left < px(0.0) { -left } else { (viewport - right).min(px(0.0)) };
                            m.scroll.set_offset(gpui::point(offset.x + delta, offset.y));
                        }
                    }
                    cx.stop_propagation();
                });
            }
            let surface = Surface {
                style,
                layer: color,
                corners: Corners::all(0.0),
                pressed: None,
                height,
                disabled: !can_select,
                focus_ring: Some(ring),
                elevation: None,
                outline: None,
            };
            row = row.child(interactive(el, id, surface, window, cx));
        }
        let m = motion.clone();
        let row = row.on_children_prepainted(move |bounds: Vec<Bounds<Pixels>>, _, cx| {
            let Some(first) = bounds.first() else { return };
            // The first tab starts after the row's leading padding
            let left = f32::from(first.origin.x) - pad;
            m.update(cx, |m, _| {
                m.tabs = bounds.iter().map(|b| (f32::from(b.origin.x) - left, f32::from(b.size.width))).collect();
            });
        });
        let indicator_h = if is_primary { primary::ACTIVE_INDICATOR_HEIGHT } else { secondary::ACTIVE_INDICATOR_HEIGHT };
        let r = primary::ACTIVE_INDICATOR_SHAPE.top_start;
        let mut indicator = div().absolute().bottom_0().left(px(ix)).w(px(iw.max(0.0))).h(px(indicator_h)).bg(indicator_color);
        if is_primary {
            indicator = indicator.rounded_tl(px(r)).rounded_tr(px(r));
        }
        let mut outer = div()
            .id(self.id.clone())
            .role(gpui::Role::TabList)
            .relative()
            .flex()
            .flex_col()
            .w_full()
            .bg(theme.color(primary::CONTAINER_COLOR))
            .child(div().relative().flex_none().min_w_full().child(row).child(indicator))
            .child(div().w_full().h(px(divider::THICKNESS)).bg(divider_color));
        if self.scrollable {
            outer = outer.overflow_x_scroll().min_w_0().track_scroll(&motion.read(cx).scroll);
        }
        outer
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn primary_indicator_hugs_the_content() {
        assert_eq!(indicator_span(true, (100.0, 120.0), 40.0), (140.0, 40.0));
        assert_eq!(indicator_span(true, (0.0, 120.0), 10.0), (48.0, 24.0));
        assert_eq!(indicator_span(false, (100.0, 120.0), 40.0), (100.0, 120.0));
    }
}
