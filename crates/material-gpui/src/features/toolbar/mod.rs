//! Toolbars: docked and floating, standard or vibrant, horizontal or vertical, and floating pill navigation (M3 Expressive)
//!
//! Spec: <https://m3.material.io/components/toolbars/specs>
//! Guidelines: <https://m3.material.io/components/toolbars/guidelines>
//!
//! A docked toolbar spans its container's width at 64 dp on the surface container, its items
//! spread evenly between 16 dp side padding at least 4 dp apart; past the 32 dp maximum spacing
//! the items stay together in the middle. A floating toolbar is a fully rounded 64 dp pill with
//! 8 dp end padding and items 4 dp apart, raised to level 3, kept 16 dp from the window edge by
//! its placement; it may run vertically and may carry a FAB beside it.
//!
//! M3 Expressive also uses floating toolbars as compact floating pill navigation / tab bars
//! ([`Toolbar::nav_item`], [`Toolbar::selected`], [`Toolbar::on_select`], [`Toolbar::expanded`]):
//! active destinations highlight in a rounded pill using `StandardToolbarTokens` or
//! `VibrantToolbarTokens`, labels smoothly expand/collapse with `expanded`, and keyboard arrow
//! navigation traverses items cleanly

mod style;

use std::rc::Rc;

use gpui::{
    AnyElement, App, ElementId, InteractiveElement, IntoElement, ParentElement, RenderOnce, SharedString, StatefulInteractiveElement,
    Styled, Window, div, px, transparent_black,
};

use crate::core::color::mix;
use crate::core::motion::{TimedSpec, curve, settle};
use crate::core::theme::ActiveTheme;
use crate::core::tokens::{
    ColorRole, Corners, MotionKey, docked_toolbar as docked, floating_toolbar as floating, standard_toolbar as standard,
};
use crate::features::badge::{Badge, badged};
use crate::shared::elevation::shadows;
use crate::shared::icon::{Icon, IconName};
use crate::shared::interaction::{Surface, child_id, interactive, use_state};
use crate::shared::text::Typeset;
use crate::shared::tween::DualTrack;

pub use style::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum ToolbarColors {
    #[default]
    Standard,
    Vibrant,
}

/// A selectable navigation or tab item inside a floating [`Toolbar`]
#[derive(Clone)]
pub struct ToolbarNavItem {
    pub icon: IconName,
    pub label: Option<SharedString>,
    pub badge: Option<Badge>,
}

impl ToolbarNavItem {
    pub fn new(icon: impl Into<IconName>, label: impl Into<SharedString>) -> Self {
        Self { icon: icon.into(), label: Some(label.into()), badge: None }
    }

    pub fn icon_only(icon: impl Into<IconName>) -> Self {
        Self { icon: icon.into(), label: None, badge: None }
    }

    pub fn badge(mut self, badge: Badge) -> Self {
        self.badge = Some(badge);
        self
    }
}

pub type SelectHandler = Rc<dyn Fn(usize, &mut Window, &mut App)>;

#[derive(IntoElement)]
pub struct Toolbar {
    id: ElementId,
    floating: bool,
    colors: ToolbarColors,
    vertical: bool,
    expanded: bool,
    items: Vec<AnyElement>,
    nav_items: Vec<ToolbarNavItem>,
    selected: usize,
    on_select: Option<SelectHandler>,
    fab: Option<AnyElement>,
}

impl Toolbar {
    pub fn docked(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            floating: false,
            colors: ToolbarColors::Standard,
            vertical: false,
            expanded: true,
            items: Vec::new(),
            nav_items: Vec::new(),
            selected: 0,
            on_select: None,
            fab: None,
        }
    }

    pub fn floating(id: impl Into<ElementId>) -> Self {
        Self { floating: true, ..Self::docked(id) }
    }

    pub fn colors(mut self, colors: ToolbarColors) -> Self {
        self.colors = colors;
        self
    }

    /// Run a floating toolbar top to bottom
    pub fn vertical(mut self, vertical: bool) -> Self {
        self.vertical = vertical && self.floating;
        self
    }

    /// Expand or collapse floating toolbar navigation labels smoothly (e.g. while scrolling)
    pub fn expanded(mut self, expanded: bool) -> Self {
        self.expanded = expanded;
        self
    }

    pub fn item(mut self, el: impl IntoElement) -> Self {
        self.items.push(el.into_any_element());
        self
    }

    /// Add a selectable navigation / tab item to a floating toolbar
    pub fn nav_item(mut self, item: ToolbarNavItem) -> Self {
        self.nav_items.push(item);
        self
    }

    /// Active index among [`Toolbar::nav_item`] entries
    pub fn selected(mut self, selected: usize) -> Self {
        self.selected = selected;
        self
    }

    /// Called when a [`Toolbar::nav_item`] is activated
    pub fn on_select(mut self, f: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_select = Some(Rc::new(f));
        self
    }

    /// FAB beside a floating toolbar, after it in reading order
    pub fn fab(mut self, el: impl IntoElement) -> Self {
        self.fab = Some(el.into_any_element());
        self
    }
}

impl RenderOnce for Toolbar {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme().clone();
        let style = theme.style;
        let bg = if self.floating { container(&theme, self.colors) } else { theme.color(standard::CONTAINER_COLOR) };
        if !self.floating {
            // Items spread out until they are the maximum spacing apart, then stay centred: the
            // inner row is as wide as the items with that spacing at most
            let n = self.items.len().max(1) as f32;
            let max_w = n * MAX_ITEM_WIDTH + (n - 1.0) * docked::CONTAINER_MAX_SPACING;
            return div()
                .id(self.id)
                .flex()
                .justify_center()
                .w_full()
                .h(px(docked::CONTAINER_HEIGHT))
                .px(px(docked::CONTAINER_LEADING_SPACE))
                .bg(bg)
                .child(
                    div()
                        .flex()
                        .flex_1()
                        .max_w(px(max_w))
                        .items_center()
                        .justify_between()
                        .gap(px(docked::CONTAINER_MIN_SPACING))
                        .children(self.items),
                )
                .into_any_element();
        }

        let mut bar_items = self.items;
        let has_nav = !self.nav_items.is_empty();
        if has_nav {
            let expand_anim =
                window.use_keyed_state(child_id(&self.id, "expand"), cx, |_, _| DualTrack::at(if self.expanded { 1.0 } else { 0.0 }));
            let spec = TimedSpec::symmetric(TRANSITION_MS, curve::FAST_OUT_SLOW_IN);
            if expand_anim.update(cx, |a, cx| {
                a.advance(style, if self.expanded { 1.0 } else { 0.0 }, MotionKey::DefaultSpatial, settle::PROGRESS, spec, cx)
            }) {
                window.request_animation_frame();
            }
            let expand_t = expand_anim.read(cx).value().clamp(0.0, 1.0);
            let nav_col = nav_colors(&theme, self.colors);
            let ring = theme.color(ColorRole::Secondary);
            let n = self.nav_items.len();
            let vertical = self.vertical;
            let handles: Rc<[gpui::FocusHandle]> =
                (0..n).map(|i| use_state(&child_id(&self.id, format!("nav-{i}")), window, cx).read(cx).focus.clone()).collect();

            for (i, item) in self.nav_items.into_iter().enumerate() {
                let active = i == self.selected;
                let id = child_id(&self.id, format!("nav-{i}"));
                let sel_anim = window.use_keyed_state(child_id(&id, "sel"), cx, |_, _| DualTrack::at(if active { 1.0 } else { 0.0 }));
                if sel_anim.update(cx, |a, cx| {
                    a.advance(style, if active { 1.0 } else { 0.0 }, MotionKey::FastSpatial, settle::PROGRESS, spec, cx)
                }) {
                    window.request_animation_frame();
                }
                let sel_t = sel_anim.read(cx).value().clamp(0.0, 1.0);
                let icon_color = mix(nav_col.icon, nav_col.selected_icon, sel_t);
                let label_color = mix(nav_col.label, nav_col.selected_label, sel_t);
                let pill_bg = if sel_t > 0.001 { nav_col.selected_bg.opacity(nav_col.selected_bg.a * sel_t) } else { transparent_black() };

                let icon = Icon::new(item.icon.clone()).size(NAV_ICON_SIZE).color(icon_color).filled(active);
                let icon_el = match item.badge {
                    Some(b) => badged(icon, b),
                    None => icon.into_any_element(),
                };
                let show_label = !vertical && item.label.is_some() && expand_t > 0.05;
                let a11y_label = item.label.clone().unwrap_or_else(|| item.icon.0.clone());
                let mut tab = div()
                    .id(id.clone())
                    .role(gpui::Role::Tab)
                    .aria_label(a11y_label)
                    .aria_selected(active)
                    .aria_position_in_set(i + 1)
                    .aria_size_of_set(n)
                    .flex()
                    .flex_none()
                    .items_center()
                    .justify_center()
                    .h(px(NAV_ITEM_HEIGHT))
                    .min_w(px(NAV_ITEM_MIN_WIDTH))
                    .bg(pill_bg)
                    .child(icon_el);
                if show_label && let Some(label) = item.label {
                    tab = tab.px(px(NAV_ITEM_SIDE_PADDING * expand_t)).gap(px(NAV_ICON_LABEL_SPACE * expand_t)).child(
                        div()
                            .opacity(expand_t)
                            .text_color(label_color)
                            .typeset(NAV_LABEL_FONT, &theme.typography)
                            .whitespace_nowrap()
                            .child(label),
                    );
                }
                if let Some(f) = self.on_select.clone() {
                    let handles = handles.clone();
                    tab = tab.cursor_pointer().on_click(move |_, w, cx| f(i, w, cx)).on_key_down(move |e, w, cx| {
                        if e.keystroke.modifiers.modified() || n <= 1 {
                            return;
                        }
                        let next = match (vertical, e.keystroke.key.as_str()) {
                            (false, "left") | (true, "up") => (i + n - 1) % n,
                            (false, "right") | (true, "down") => (i + 1) % n,
                            (_, "home") => 0,
                            (_, "end") => n - 1,
                            _ => return,
                        };
                        w.focus(&handles[next], cx);
                        cx.stop_propagation();
                    });
                }
                let surface = Surface {
                    style,
                    layer: icon_color,
                    corners: Corners::FULL,
                    pressed: None,
                    height: NAV_ITEM_HEIGHT,
                    disabled: false,
                    focus_ring: Some(ring),
                    elevation: None,
                    outline: None,
                };
                bar_items.push(interactive(tab, id, surface, window, cx));
            }
        }

        let mut bar = div()
            .id(child_id(&self.id, "pill"))
            .flex()
            .flex_none()
            .items_center()
            .gap(px(floating::CONTAINER_BETWEEN_SPACE))
            .rounded_full()
            .bg(bg)
            .shadow(shadows(floating::CONTAINER_ELEVATION, theme.colors.shadow))
            .children(bar_items);
        if has_nav {
            bar = bar.role(gpui::Role::TabList);
        }
        bar = if self.vertical {
            bar.flex_col().w(px(floating::VERTICAL_CONTAINER_WIDTH)).py(px(floating::CONTAINER_LEADING_SPACE))
        } else {
            bar.h(px(floating::HORIZONTAL_CONTAINER_HEIGHT))
                .pl(px(floating::CONTAINER_LEADING_SPACE))
                .pr(px(floating::CONTAINER_TRAILING_SPACE))
        };
        let mut outer = div().id(self.id).flex().flex_none().items_center().gap(px(FAB_SPACE)).child(bar);
        if self.vertical {
            outer = outer.flex_col();
        }
        outer.children(self.fab).into_any_element()
    }
}
