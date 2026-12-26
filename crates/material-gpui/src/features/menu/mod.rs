//! Menus: the baseline menu and M3 Expressive vertical menus, standard or vibrant, plain or grouped
//!
//! Spec: <https://m3.material.io/components/menus/specs>
//!
//! Baseline (`Md3`) menus are 112 to 280 dp wide on a surface container with 4 dp corners and
//! 48 dp items, 12 dp side padding and 8 dp around dividers. Expressive (`M3e`) vertical menus
//! round to 16 dp, use 44 dp items whose corners morph from 4 dp toward 12 dp when selected,
//! and come in standard (surface) and vibrant (tertiary) colors. A gap splits a vertical menu
//! into groups, each its own container, with small corners where the groups meet; in baseline a
//! gap is drawn as a divider. [`DropdownMenu`] attaches a menu below its trigger in a popup that
//! closes on a click outside, and expands from the trigger's edge as it opens, as the menus
//! guidelines ask: <https://m3.material.io/components/menus/guidelines>
//! [`MenuBar`] provides a horizontal desktop menu bar with hover-switching while open, and
//! [`MenuItem::submenu`] attaches cascading submenus. Open/close motion uses the M3 Expressive
//! `FastSpatial` spring in `M3e` and Flutter's timed `MenuAnchor` curves in `Md3`:
//! <https://github.com/flutter/flutter/blob/stable/packages/flutter/lib/src/material/menu_anchor.dart>

mod menubar;
mod style;

use std::rc::Rc;

use gpui::{
    Anchor, AnyElement, App, ClickEvent, ElementId, InteractiveElement, IntoElement, MouseButton, ParentElement, RenderOnce, SharedString,
    StatefulInteractiveElement, Styled, Window, div, point, px,
};

use crate::core::theme::ActiveTheme;
use crate::core::tokens::{MotionKey, ShapeKey, menu as base, segmented_menu as seg};
use crate::features::divider::Divider;
use crate::shared::elevation::shadows;
use crate::shared::icon::{Icon, IconName};
use crate::shared::interaction::{ClickHandler, Surface, a11y_disabled, child_id, interactive, round, use_state};
use crate::shared::overlay;
use crate::shared::presence::style_presence;
use crate::shared::text::Typeset;

pub use menubar::{MenuBar, MenuBarItem};
pub use style::*;

/// Surface-based or tertiary-based colors of an expressive vertical menu
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum MenuColors {
    #[default]
    Standard,
    Vibrant,
}

pub struct MenuItem {
    id: ElementId,
    label: SharedString,
    supporting: Option<SharedString>,
    leading: Option<IconName>,
    trailing: Option<IconName>,
    trailing_text: Option<SharedString>,
    selected: bool,
    disabled: bool,
    on_click: Option<ClickHandler>,
    submenu: Option<Box<Menu>>,
}

impl MenuItem {
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            supporting: None,
            leading: None,
            trailing: None,
            trailing_text: None,
            selected: false,
            disabled: false,
            on_click: None,
            submenu: None,
        }
    }

    pub fn leading_icon(mut self, icon: impl Into<IconName>) -> Self {
        self.leading = Some(icon.into());
        self
    }

    pub fn trailing_icon(mut self, icon: impl Into<IconName>) -> Self {
        self.trailing = Some(icon.into());
        self
    }

    /// Text at the end, such as a keyboard shortcut
    pub fn trailing_text(mut self, text: impl Into<SharedString>) -> Self {
        self.trailing_text = Some(text.into());
        self
    }

    /// Second line below the label, vertical menus only
    pub fn supporting(mut self, text: impl Into<SharedString>) -> Self {
        self.supporting = Some(text.into());
        self
    }

    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn on_click(mut self, f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_click = Some(Rc::new(f));
        self
    }

    /// Attach a cascading submenu opened on hover, click or Right arrow (Flutter `SubmenuButton` parity)
    pub fn submenu(mut self, menu: Menu) -> Self {
        if self.trailing.is_none() {
            self.trailing = Some("arrow_right".into());
        }
        self.submenu = Some(Box::new(menu));
        self
    }
}

enum Entry {
    Item(MenuItem),
    Divider,
    Gap,
}

#[derive(IntoElement)]
pub struct Menu {
    id: ElementId,
    entries: Vec<Entry>,
    colors: MenuColors,
    width: Option<f32>,
    pub(super) interactive: bool,
    pub(super) progress: Option<f32>,
    depth: usize,
}

impl Menu {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self { id: id.into(), entries: Vec::new(), colors: MenuColors::Standard, width: None, interactive: true, progress: None, depth: 0 }
    }

    pub fn item(mut self, item: MenuItem) -> Self {
        self.entries.push(Entry::Item(item));
        self
    }

    pub fn divider(mut self) -> Self {
        self.entries.push(Entry::Divider);
        self
    }

    /// Start a new group; a divider in baseline
    pub fn gap(mut self) -> Self {
        self.entries.push(Entry::Gap);
        self
    }

    /// Vibrant tertiary colors, expressive only
    pub fn colors(mut self, colors: MenuColors) -> Self {
        self.colors = colors;
        self
    }

    /// Fixed width, clamped to the 112 to 280 dp range
    pub fn width(mut self, width: f32) -> Self {
        self.width = Some(width.clamp(MIN_WIDTH, MAX_WIDTH));
        self
    }
}

fn menu_focus_targets(items: &[(ElementId, SharedString)], window: &mut Window, cx: &mut App) -> Rc<[(gpui::FocusHandle, SharedString)]> {
    items.iter().map(|(id, label)| (use_state(id, window, cx).read(cx).focus.clone(), label.clone())).collect()
}

#[derive(Default)]
struct SubmenuState {
    open: Option<usize>,
}

#[allow(clippy::too_many_arguments)]
fn item_element(
    item: MenuItem,
    index: (usize, usize),
    ordinal: usize,
    (expressive, interactive_items, opacity, depth): (bool, bool, f32, usize),
    scheme: MenuColors,
    sub_state: &gpui::Entity<SubmenuState>,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let theme = cx.theme();
    let style = theme.style;
    let typo = &theme.typography;
    let has_submenu = item.submenu.is_some();
    let sub_open = has_submenu && sub_state.read(cx).open == Some(ordinal);
    let (_, col) = colors(theme, expressive, scheme, item.selected || sub_open, item.disabled);
    let (height, side, gap, icon) = if expressive {
        (seg::ITEM, seg::ITEM_LEADING_SPACE, seg::ITEM_BETWEEN_SPACE, seg::ITEM_LEADING_ICON_SIZE)
    } else {
        (BASELINE_ITEM_HEIGHT, BASELINE_SIDE_PADDING, BASELINE_ITEM_GAP, BASELINE_ICON_SIZE)
    };
    let label_font = if expressive { seg::ITEM_LABEL_TEXT_FONT } else { crate::core::tokens::TypeRole::LabelLarge };
    let label = item.label.clone();
    let mut text = div().flex().flex_col().flex_1().min_w_0();
    text = text.child(div().text_color(col.label).typeset(label_font, typo).truncate().child(item.label));
    if let Some(s) = item.supporting.filter(|_| expressive) {
        text = text.child(div().text_color(col.supporting).typeset(seg::ITEM_SUPPORTING_TEXT_FONT, typo).child(s));
    }
    let mut row = div()
        .id(item.id.clone())
        .flex()
        .items_center()
        .w_full()
        .gap(px(gap))
        .min_h(px(height))
        .px(px(side))
        .opacity(opacity)
        .bg(col.container);
    if interactive_items {
        row = row.role(gpui::Role::MenuItem).aria_label(label).aria_selected(item.selected);
        if has_submenu {
            row = row.aria_expanded(sub_open);
        }
    }
    if expressive {
        row = row.py(px(seg::ITEM_TOP_SPACE));
    }
    if let Some(i) = item.leading {
        row = row.child(Icon::new(i).size(icon).color(col.leading).filled(item.selected));
    }
    row = row.child(text);
    if let Some(t) = item.trailing_text {
        let font = if expressive { seg::ITEM_TRAILING_SUPPORTING_TEXT_FONT } else { crate::core::tokens::TypeRole::LabelLarge };
        row = row.child(div().flex_none().text_color(col.trailing).typeset(font, typo).child(t));
    }
    if let Some(i) = item.trailing {
        let size = if expressive { seg::ITEM_TRAILING_ICON_SIZE } else { BASELINE_ICON_SIZE };
        row = row.child(Icon::new(i).size(size).color(col.trailing));
    }
    let corners = if expressive { item_corners(index.0, index.1, item.selected || sub_open) } else { ShapeKey::CornerNone.corners() };
    let pressed = expressive.then(|| seg::ITEM_SELECTED_SHAPE.corners());
    if item.disabled || !interactive_items {
        if item.disabled && interactive_items {
            row = a11y_disabled(row);
        }
        return round(row, corners).into_any_element();
    }
    if has_submenu {
        let st_click = sub_state.clone();
        let st_key = sub_state.clone();
        row = row
            .cursor_pointer()
            .on_click(move |_, window, cx| {
                st_click.update(cx, |s, cx| {
                    s.open = if s.open == Some(ordinal) { None } else { Some(ordinal) };
                    cx.notify();
                });
                window.refresh();
            })
            .on_key_down(move |e, window, cx| {
                if !e.keystroke.modifiers.modified() {
                    match e.keystroke.key.as_str() {
                        "right" => {
                            st_key.update(cx, |s, cx| {
                                s.open = Some(ordinal);
                                cx.notify();
                            });
                            window.refresh();
                            cx.stop_propagation();
                        }
                        "left" | "escape" if st_key.read(cx).open == Some(ordinal) => {
                            st_key.update(cx, |s, cx| {
                                s.open = None;
                                cx.notify();
                            });
                            window.refresh();
                            cx.stop_propagation();
                        }
                        _ => {}
                    }
                }
            });
    } else if let Some(f) = item.on_click {
        row = row.cursor_pointer().on_click(move |e, w, cx| f(e, w, cx));
    }
    let surface = Surface {
        style,
        layer: col.label,
        corners,
        pressed,
        height,
        disabled: false,
        focus_ring: Some(theme.color(seg::ITEM_FOCUS_INDICATOR_COLOR)),
        elevation: None,
        outline: None,
    };
    let item_id = item.id.clone();
    let row_el = interactive(row, item.id, surface, window, cx);
    let st_hover = sub_state.clone();
    let hover_wrap = div().id(child_id(&item_id, "hover")).relative().w_full().on_hover(move |hovered, window, cx| {
        if *hovered {
            let changed = st_hover.update(cx, |s, cx| {
                let want = has_submenu.then_some(ordinal);
                if s.open != want {
                    s.open = want;
                    cx.notify();
                    true
                } else {
                    false
                }
            });
            if changed {
                window.refresh();
            }
        }
    });
    let Some(mut sub) = item.submenu else {
        return hover_wrap.child(row_el).into_any_element();
    };
    let tracker = overlay::tracker(&child_id(&item_id, "sub-anchor"), window, cx);
    let anchor_bounds = overlay::bounds(&tracker, cx);
    if sub_open && anchor_bounds.is_none() {
        window.request_animation_frame();
    }
    let mut wrap = hover_wrap.child(row_el).child(overlay::probe(&tracker, cx));
    let sub_focus = overlay::trap_focus(&child_id(&item_id, "sub-focus"), sub_open && anchor_bounds.is_some(), window, cx);
    let sub_shown = style_presence(&child_id(&item_id, "sub-presence"), sub_open, MotionKey::FastSpatial, MENU_TIMED, window, cx);
    if let (Some(p), Some(bounds)) = (sub_shown, anchor_bounds) {
        let (_, sub_opacity) = panel_motion(p, sub_open);
        sub.depth = depth + 1;
        sub.interactive = sub_open;
        sub.progress = Some(p);
        let open_left = f32::from(bounds.right()) + MAX_WIDTH > f32::from(window.viewport_size().width);
        let (corner, anchor, dx) = if open_left {
            (Anchor::TopLeft, Anchor::TopRight, -SUBMENU_OFFSET)
        } else {
            (Anchor::TopRight, Anchor::TopLeft, SUBMENU_OFFSET)
        };
        let st_close = sub_state.clone();
        let dismiss_sub: ClickHandler = Rc::new(move |_, window, cx| {
            st_close.update(cx, |s, cx| {
                s.open = None;
                cx.notify();
            });
            window.refresh();
        });
        let mut sub_popup = div().id(child_id(&item_id, "sub-popup")).opacity(sub_opacity).child(*sub);
        if sub_open {
            let scope = sub_focus.clone();
            let st_left = sub_state.clone();
            sub_popup = overlay::focus_scope(sub_popup.occlude(), &sub_focus, Some(dismiss_sub)).on_key_down(move |e, window, cx| {
                if !e.keystroke.modifiers.modified() {
                    match e.keystroke.key.as_str() {
                        "up" => overlay::step_focus(&scope, false, window, cx),
                        "down" => overlay::step_focus(&scope, true, window, cx),
                        "left" => {
                            st_left.update(cx, |s, cx| {
                                s.open = None;
                                cx.notify();
                            });
                            window.refresh();
                        }
                        _ => return,
                    }
                    cx.stop_propagation();
                }
            });
        }
        wrap = wrap.child(overlay::popup_with_priority(
            bounds,
            corner,
            anchor,
            point(px(dx), px(0.0)),
            overlay::priority::POPUP + depth + 1,
            sub_popup,
        ));
    }
    wrap.into_any_element()
}

impl RenderOnce for Menu {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let expressive = theme.style.is_expressive();
        let shadow = theme.colors.shadow;
        let (container, _) = colors(theme, expressive, self.colors, false, false);
        let divider_space = BASELINE_VERTICAL_PADDING;

        // Split into groups at gaps; baseline draws a gap as a divider instead
        let mut groups: Vec<Vec<Entry>> = vec![Vec::new()];
        for e in self.entries {
            match e {
                Entry::Gap if expressive => groups.push(Vec::new()),
                Entry::Gap => groups.last_mut().expect("one group").push(Entry::Divider),
                e => groups.last_mut().expect("one group").push(e),
            }
        }
        let n_groups = groups.len();
        let total = groups.iter().map(Vec::len).sum();
        let sub_state = window.use_keyed_state(child_id(&self.id, "sub-state"), cx, |_, _| SubmenuState::default());
        if !self.interactive && sub_state.read(cx).open.is_some() {
            sub_state.update(cx, |s, _| s.open = None);
        }
        let mut ordinal = 0;
        let mut outer = div().id(self.id.clone()).flex().flex_col().min_w(px(MIN_WIDTH)).max_w(px(MAX_WIDTH));
        if self.interactive {
            outer = outer.role(gpui::Role::Menu);
        }
        outer = match self.width {
            Some(w) => outer.w(px(w)),
            None => outer,
        };
        if expressive {
            outer = outer.gap(px(seg::SEGMENTED_GAP));
        }
        for (g, group) in groups.into_iter().enumerate() {
            let count = group.iter().filter(|e| matches!(e, Entry::Item(_))).count();
            let mut box_ = div().flex().flex_col().w_full().bg(container);
            if expressive {
                box_ = round(box_, group_corners(g, n_groups))
                    .p(px(seg::GROUP_PADDING))
                    .gap(px(seg::SEGMENTED_GAP))
                    .shadow(shadows(seg::CONTAINER_ELEVATION, shadow));
            } else {
                box_ = box_
                    .rounded(px(base::CONTAINER_SHAPE.corners().top_start))
                    .py(px(BASELINE_VERTICAL_PADDING))
                    .shadow(shadows(base::CONTAINER_ELEVATION, shadow));
            }
            let mut i = 0;
            for e in group {
                let opacity = self.progress.map_or(1.0, |p| entry_opacity(p, self.interactive, ordinal, total));
                ordinal += 1;
                match e {
                    Entry::Item(item) => {
                        box_ = box_.child(item_element(
                            item,
                            (i, count),
                            ordinal,
                            (expressive, self.interactive, opacity, self.depth),
                            self.colors,
                            &sub_state,
                            window,
                            cx,
                        ));
                        i += 1;
                    }
                    Entry::Divider => {
                        let space = if expressive { seg::ITEM_TOP_SPACE / 2.0 } else { divider_space };
                        box_ = box_.child(div().py(px(space)).opacity(opacity).child(Divider::horizontal()));
                    }
                    Entry::Gap => {}
                }
            }
            outer = outer.child(box_);
        }
        outer
    }
}

/// A trigger with a menu that opens below it, at least as wide as the trigger
#[derive(IntoElement)]
pub struct DropdownMenu {
    id: ElementId,
    open: bool,
    trigger: Option<AnyElement>,
    menu: Option<Menu>,
    on_dismiss: Option<ClickHandler>,
}

impl DropdownMenu {
    pub fn new(id: impl Into<ElementId>, open: bool) -> Self {
        Self { id: id.into(), open, trigger: None, menu: None, on_dismiss: None }
    }

    pub fn trigger(mut self, trigger: impl IntoElement) -> Self {
        self.trigger = Some(trigger.into_any_element());
        self
    }

    pub fn menu(mut self, menu: Menu) -> Self {
        self.menu = Some(menu);
        self
    }

    /// Called on Escape or a primary click outside the open menu
    pub fn on_dismiss(mut self, f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_dismiss = Some(Rc::new(f));
        self
    }
}

impl RenderOnce for DropdownMenu {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let tracker = overlay::tracker(&self.id, window, cx);
        let mut el = div().id(self.id.clone()).relative().flex_none().children(self.trigger).child(overlay::probe(&tracker, cx));
        let target = overlay::bounds(&tracker, cx);
        if self.open && self.menu.is_some() && target.is_none() {
            window.request_animation_frame();
        }
        let focus = overlay::trap_focus(&self.id, self.open && self.menu.is_some() && target.is_some(), window, cx);
        let shown = style_presence(&self.id, self.open, MotionKey::FastSpatial, MENU_TIMED, window, cx);
        if let (Some(p), Some(mut menu), Some(target)) = (shown, self.menu, target) {
            let (height, opacity) = panel_motion(p, self.open);
            let menu_entries_meta: Vec<(ElementId, SharedString)> = menu
                .entries
                .iter()
                .filter_map(|e| match e {
                    Entry::Item(item) if !item.disabled => Some((item.id.clone(), item.label.clone())),
                    _ => None,
                })
                .collect();
            menu.interactive = self.open;
            menu.progress = Some(p);
            // A menu on its way out is already dismissed
            let dismiss = self.on_dismiss.filter(|_| self.open);
            // The menu keeps its natural height, measured last frame on the unclipped content, and
            // is revealed by a clip that grows from the trigger's edge. The fade is short so the
            // menu never sits half transparent over the page, as the transitions spec asks
            let measured = overlay::tracker(&child_id(&self.id, "natural"), window, cx);
            let natural = overlay::bounds(&measured, cx).map(|b| f32::from(b.size.height));
            if natural.is_none() {
                // Reduced motion does not invalidate the window after the initial measurement
                window.request_animation_frame();
            }
            let below = f32::from(window.viewport_size().height) - f32::from(target.bottom()) - overlay::WINDOW_MARGIN;
            let upward = natural.is_some_and(|h| h > below && f32::from(target.top()) > below);
            let mut body = div().relative().flex_none().child(menu).child(overlay::probe(&measured, cx));
            if self.open {
                body = body.occlude();
            }
            // The clip reaches past the menu by the shadow's extent on every side, so it cuts the
            // menu and not its shadow
            let mut reveal = div().flex().flex_col().overflow_hidden().m(px(-REVEAL_SHADOW)).p(px(REVEAL_SHADOW));
            reveal = match natural {
                Some(h) => reveal.h(px(h * height + 2.0 * REVEAL_SHADOW)).opacity(opacity),
                None => reveal.opacity(0.0),
            };
            if upward {
                reveal = reveal.justify_end();
            }
            // Never narrower than the trigger, so the menu of a wide trigger lines up with both its edges
            let mut popup = div().id(child_id(&self.id, "popup")).flex().flex_col().min_w(target.size.width);
            if let Some(h) = natural {
                // Placed at full size, so the popup does not flip sides while it grows
                popup = popup.h(px(h));
            }
            if upward {
                popup = popup.justify_end();
            }
            let mut reveal = reveal.id(child_id(&self.id, "reveal")).child(body);
            if self.open {
                let scope = focus.clone();
                let item_targets: Rc<[(gpui::FocusHandle, SharedString)]> = menu_focus_targets(&menu_entries_meta, window, cx);
                popup = overlay::focus_scope(popup, &focus, dismiss.clone()).on_key_down(move |e, w, cx| {
                    if !e.keystroke.modifiers.modified() {
                        match e.keystroke.key.as_str() {
                            "up" => overlay::step_focus(&scope, false, w, cx),
                            "down" => overlay::step_focus(&scope, true, w, cx),
                            "home" => {
                                if let Some((first, _)) = item_targets.first() {
                                    w.focus(first, cx);
                                }
                            }
                            "end" => {
                                if let Some((last, _)) = item_targets.last() {
                                    w.focus(last, cx);
                                }
                            }
                            key if key.chars().count() == 1 && key.chars().all(|c| c.is_alphanumeric()) => {
                                let needle = key.to_lowercase();
                                let cur = item_targets.iter().position(|(h, _)| h.is_focused(w));
                                let n = item_targets.len();
                                if n > 0 {
                                    let start = cur.map_or(0, |i| (i + 1) % n);
                                    for step in 0..n {
                                        let idx = (start + step) % n;
                                        if item_targets[idx].1.to_lowercase().starts_with(&needle) {
                                            w.focus(&item_targets[idx].0, cx);
                                            break;
                                        }
                                    }
                                }
                            }
                            _ => return,
                        }
                        cx.stop_propagation();
                    }
                });
                reveal = reveal.on_mouse_down_out(move |e, w, cx| {
                    // The trigger owns its own toggle. An outside click can still activate
                    // the control it landed on, as with Flutter's default MenuAnchor policy
                    if e.button == MouseButton::Left
                        && !target.contains(&e.position)
                        && let Some(f) = &dismiss
                    {
                        let click = ClickEvent::Mouse(gpui::MouseClickEvent {
                            down: e.clone(),
                            up: gpui::MouseUpEvent { button: e.button, position: e.position, modifiers: e.modifiers, click_count: 1 },
                        });
                        f(&click, w, cx)
                    }
                });
            }
            let popup = popup.child(reveal);
            // Open toward the side of the window with more room: a trigger in the trailing half
            // lines the menu up with its end edge instead of letting it hang past it
            let trailing = target.center().x > window.viewport_size().width / 2.0;
            let (corner, anchor) = if trailing { (Anchor::BottomRight, Anchor::TopRight) } else { (Anchor::BottomLeft, Anchor::TopLeft) };
            el = el.child(overlay::popup(target, corner, anchor, point(px(0.0), px(0.0)), popup));
        }
        el
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::theme::Theme;
    use crate::core::tokens::ColorRole;
    use crate::core::tokens::Corners;

    #[test]
    fn vertical_menu_items_round_at_the_group_ends() {
        assert_eq!(item_corners(0, 3, false), Corners::new(12.0, 12.0, 4.0, 4.0));
        assert_eq!(item_corners(1, 3, false), Corners::all(4.0));
        assert_eq!(item_corners(1, 3, true), Corners::all(12.0));
        assert_eq!(group_corners(0, 2), Corners::new(16.0, 16.0, 8.0, 8.0));
        assert_eq!(group_corners(0, 1), Corners::all(16.0));
    }

    #[test]
    fn baseline_and_expressive_menus_use_their_own_selection_colors() {
        let theme = Theme::default();
        let (_, base) = colors(&theme, false, MenuColors::Standard, true, false);
        assert_eq!(base.container, theme.color(ColorRole::SecondaryContainer));
        let (_, ex) = colors(&theme, true, MenuColors::Standard, true, false);
        assert_eq!(ex.container, theme.color(ColorRole::TertiaryContainer));
        let (container, vib) = colors(&theme, true, MenuColors::Vibrant, true, false);
        assert_eq!((container, vib.container), (theme.color(ColorRole::TertiaryContainer), theme.color(ColorRole::Tertiary)));
    }

    #[test]
    fn menu_panel_and_entry_motion_stay_bounded() {
        let (h0, o0) = panel_motion(0.0, true);
        let (h1, o1) = panel_motion(1.0, true);
        assert_eq!((h0, o0), (0.0, 0.0));
        assert_eq!((h1, o1), (1.0, 1.0));
        let (he0, oe0) = panel_motion(0.0, false);
        assert!(he0 > 0.0 && he0 < 1.0);
        assert_eq!(oe0, 0.0);
        assert_eq!(entry_opacity(0.0, true, 0, 3), 0.0);
        assert_eq!(entry_opacity(1.0, true, 2, 3), 1.0);
    }
}
