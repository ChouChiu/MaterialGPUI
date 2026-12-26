//! Floating action buttons: FAB, extended FAB and FAB menu
//!
//! Specs:
//! - <https://m3.material.io/components/floating-action-button/specs>
//! - <https://m3.material.io/components/extended-fab/specs>
//! - <https://m3.material.io/components/fab-menu/specs>
//!
//! Baseline (`Md3`) has small, regular and large FABs and a 56 dp extended FAB. Expressive
//! (`M3e`) replaces small with medium, adds small, medium and large extended FABs, the solid
//! color styles and the FAB menu

mod style;

use std::rc::Rc;

use gpui::{App, ClickEvent, ElementId, Hsla, IntoElement, ParentElement, RenderOnce, SharedString, Styled, Window, div, prelude::*, px};

use crate::core::color::mix;
use crate::core::motion::{TimedSpec, curve, settle};
use crate::core::style::DesignStyle;
use crate::core::theme::{ActiveTheme, Theme};
use crate::core::tokens::{ColorRole, MotionKey, ShapeKey, fab_menu_baseline as menu};
use crate::shared::elevation::{self, Elevation};
use crate::shared::geometry::lerp_corners;
use crate::shared::icon::{Icon, IconName, symbol};
use crate::shared::interaction::{ClickHandler, Surface, child_id, interactive, use_state};
use crate::shared::text::Typeset;
use crate::shared::tween::DualTrack;

pub use style::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum FabSize {
    /// Baseline only, removed in Expressive (renders as regular there)
    Small,
    #[default]
    Regular,
    /// Expressive only (renders as regular in baseline)
    Medium,
    Large,
}

impl FabSize {
    pub const ALL: [Self; 4] = [Self::Small, Self::Regular, Self::Medium, Self::Large];

    /// Sizes that exist in `style`, smallest first; the others fall back to regular there
    pub fn available(style: DesignStyle) -> &'static [Self] {
        if style.is_expressive() { &[Self::Regular, Self::Medium, Self::Large] } else { &[Self::Small, Self::Regular, Self::Large] }
    }
}

/// Container color style; the solid styles are expressive additions
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum FabColor {
    #[default]
    PrimaryContainer,
    SecondaryContainer,
    TertiaryContainer,
    Primary,
    Secondary,
    Tertiary,
}

impl FabColor {
    pub const ALL: [Self; 6] =
        [Self::PrimaryContainer, Self::SecondaryContainer, Self::TertiaryContainer, Self::Primary, Self::Secondary, Self::Tertiary];

    fn roles(self) -> (ColorRole, ColorRole) {
        fab_color_roles(self)
    }

    pub fn colors(self, theme: &Theme) -> (Hsla, Hsla) {
        let (bg, fg) = self.roles();
        (theme.color(bg), theme.color(fg))
    }

    pub fn extended_colors(self, theme: &Theme) -> (Hsla, Hsla) {
        let (bg, fg) = extended_fab_color_roles(self);
        (theme.color(bg), theme.color(fg))
    }
}

struct Common {
    id: ElementId,
    color: FabColor,
    lowered: bool,
    style: Option<DesignStyle>,
    accessible_label: Option<SharedString>,
    on_click: Option<ClickHandler>,
}

impl Common {
    fn new(id: ElementId) -> Self {
        Self { id, color: FabColor::default(), lowered: false, style: None, accessible_label: None, on_click: None }
    }

    /// Container, content, elevation, click and interaction shared by FAB and extended FAB
    #[allow(clippy::too_many_arguments)]
    fn render(
        self,
        el: gpui::Stateful<gpui::Div>,
        label: SharedString,
        size: f32,
        shape: ShapeKey,
        extended: bool,
        window: &mut Window,
        cx: &mut App,
    ) -> gpui::AnyElement {
        let theme = cx.theme();
        let style = self.style.unwrap_or(theme.style);
        let (bg, fg) = if extended { self.color.extended_colors(theme) } else { self.color.colors(theme) };
        let shadow = theme.colors.shadow;
        let ring = theme.color(ColorRole::Secondary);
        let (rest, hover, press) = elevations(self.lowered);
        let mut el = el.bg(bg).text_color(fg).role(gpui::Role::Button).aria_label(label);
        let disabled = self.on_click.is_none();
        if let Some(f) = self.on_click {
            el = el.cursor_pointer().on_click(move |e, w, cx| f(e, w, cx));
        }
        let surface = Surface {
            style,
            layer: fg,
            corners: shape.corners(),
            pressed: None,
            height: size,
            disabled,
            focus_ring: Some(ring),
            elevation: Some(Elevation::new(rest, hover, press, shadow)),
            outline: None,
        };
        interactive(el, self.id, surface, window, cx)
    }
}

macro_rules! common_builders {
    () => {
        pub fn color(mut self, color: FabColor) -> Self {
            self.common.color = color;
            self
        }

        /// Lower elevation, for FABs placed on top of other elevated surfaces
        pub fn lowered(mut self, lowered: bool) -> Self {
            self.common.lowered = lowered;
            self
        }

        pub fn style(mut self, style: DesignStyle) -> Self {
            self.common.style = Some(style);
            self
        }

        /// Override the accessible name, especially for an icon-only action
        pub fn accessible_label(mut self, label: impl Into<SharedString>) -> Self {
            self.common.accessible_label = Some(label.into());
            self
        }

        pub fn on_click(mut self, f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
            self.common.on_click = Some(Rc::new(f));
            self
        }
    };
}

#[derive(IntoElement)]
pub struct Fab {
    common: Common,
    icon: IconName,
    size: FabSize,
}

impl Fab {
    pub fn new(id: impl Into<ElementId>, icon: impl Into<IconName>) -> Self {
        Self { common: Common::new(id.into()), icon: icon.into(), size: FabSize::default() }
    }

    pub fn size(mut self, size: FabSize) -> Self {
        self.size = size;
        self
    }

    common_builders!();
}

impl RenderOnce for Fab {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let style = self.common.style.unwrap_or(cx.theme().style);
        let (side, icon, shape) = fab_metrics(style, self.size);
        let label = self.common.accessible_label.as_ref().cloned().unwrap_or_else(|| self.icon.0.replace('_', " ").into());
        let el = div()
            .id(self.common.id.clone())
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .size(px(side))
            .child(Icon::new(self.icon).size(icon));
        self.common.render(el, label, side, shape, false, window, cx)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum ExtendedFabSize {
    #[default]
    Small,
    Medium,
    Large,
}

impl ExtendedFabSize {
    pub const ALL: [Self; 3] = [Self::Small, Self::Medium, Self::Large];

    /// Sizes that exist in `style`; baseline has a single 56 dp extended FAB
    pub fn available(style: DesignStyle) -> &'static [Self] {
        if style.is_expressive() { &Self::ALL } else { &[Self::Small] }
    }
}

#[derive(IntoElement)]
pub struct ExtendedFab {
    common: Common,
    label: SharedString,
    icon: Option<IconName>,
    size: ExtendedFabSize,
}

impl ExtendedFab {
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self { common: Common::new(id.into()), label: label.into(), icon: None, size: ExtendedFabSize::default() }
    }

    pub fn icon(mut self, icon: impl Into<IconName>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    pub fn size(mut self, size: ExtendedFabSize) -> Self {
        self.size = size;
        self
    }

    common_builders!();
}

impl RenderOnce for ExtendedFab {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let style = self.common.style.unwrap_or(theme.style);
        let (height, icon, gap, padding, shape, label) = extended_metrics(style, self.size);
        let mut el = div()
            .id(self.common.id.clone())
            .flex()
            .flex_none()
            .items_center()
            .gap(px(gap))
            .h(px(height))
            .px(px(padding))
            .typeset(label, &theme.typography);
        if let Some(i) = self.icon {
            el = el.child(Icon::new(i).size(icon));
        }
        let el = el.child(self.label.clone());
        let name = self.common.accessible_label.clone().unwrap_or(self.label);
        self.common.render(el, name, height, shape, true, window, cx)
    }
}

/// One action in a [`FabMenu`]
pub struct FabMenuItem {
    pub icon: IconName,
    pub label: SharedString,
    pub on_click: ClickHandler,
}

impl FabMenuItem {
    pub fn new(
        icon: impl Into<IconName>,
        label: impl Into<SharedString>,
        on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        Self { icon: icon.into(), label: label.into(), on_click: Rc::new(on_click) }
    }
}

/// A FAB that opens a stack of related actions, expressive only
///
/// The parent owns `open` and flips it in `on_toggle`. Opening morphs the FAB into the close
/// button in place, as the spec anchors both at the same corner, while the items rise in one
/// after another from the button; closing runs the same motion backwards
#[derive(IntoElement)]
pub struct FabMenu {
    id: ElementId,
    icon: IconName,
    open: bool,
    color: FabColor,
    items: Vec<FabMenuItem>,
    on_toggle: Option<ClickHandler>,
    accessible_label: Option<SharedString>,
}

impl FabMenu {
    pub fn new(id: impl Into<ElementId>, icon: impl Into<IconName>, open: bool) -> Self {
        Self {
            id: id.into(),
            icon: icon.into(),
            open,
            color: FabColor::PrimaryContainer,
            items: Vec::new(),
            on_toggle: None,
            accessible_label: None,
        }
    }

    /// Color of the closed FAB; the open close button and items use the matching solid and container roles
    pub fn color(mut self, color: FabColor) -> Self {
        self.color = color;
        self
    }

    pub fn item(mut self, item: FabMenuItem) -> Self {
        self.items.push(item);
        self
    }

    /// Accessible name of the menu toggle in either state
    pub fn accessible_label(mut self, label: impl Into<SharedString>) -> Self {
        self.accessible_label = Some(label.into());
        self
    }

    pub fn on_toggle(mut self, f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_toggle = Some(Rc::new(f));
        self
    }
}

/// Progress of item `i` of `n` at menu progress `p`: items nearest the button lead on the way in
/// and trail on the way out
pub fn item_progress(i: usize, n: usize, p: f32) -> f32 {
    if i >= n {
        return 0.0;
    }
    let lead = (n - 1) as f32 * ITEM_STAGGER;
    (p * (1.0 + lead) - (n - 1 - i) as f32 * ITEM_STAGGER).clamp(0.0, 1.0)
}

/// The menu's dual-track progress, and how much of the menu shows
struct MenuMotion {
    track: DualTrack,
    shown: f32,
}

/// How much of the menu shows at spring position `p`, given how much showed last frame
///
/// The expressive spring rings around its target. The corners follow it, but what is visible only
/// moves toward the target: a closed menu must not come back for a frame when the spring swings
/// past zero and returns, and its items must not be laid out again
pub fn shown(previous: f32, p: f32, open: bool) -> f32 {
    let p = p.clamp(0.0, 1.0);
    if open { previous.max(p) } else { previous.min(p) }
}

impl RenderOnce for FabMenu {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let style = cx.theme().style;
        // One spring runs 0 (FAB) to 1 (open menu) and drives the button morph and the items, so
        // closing replays opening in reverse and the items stay until they have left. `p` is the
        // spring itself, `t` the part of the menu that shows, see `shown`
        let target = if self.open { 1.0 } else { 0.0 };
        let motion =
            window.use_keyed_state(child_id(&self.id, "motion"), cx, |_, _| MenuMotion { track: DualTrack::at(target), shown: target });
        let timed = TimedSpec::symmetric(MENU_TIMED_MS, curve::EMPHASIZED);
        let (p, t, moving) = motion.update(cx, |m, cx| {
            let moving = m.track.advance(style, target, MotionKey::FastSpatial, settle::PROGRESS, timed, cx);
            m.shown = shown(m.shown, m.track.value(), self.open);
            (m.track.value(), m.shown, moving)
        });
        if moving {
            window.request_animation_frame();
        }

        let theme = cx.theme();
        let close_color = match self.color {
            FabColor::SecondaryContainer | FabColor::Secondary => FabColor::Secondary,
            FabColor::TertiaryContainer | FabColor::Tertiary => FabColor::Tertiary,
            _ => FabColor::Primary,
        };
        let (item_bg_role, item_fg_role, item_hover_elev, item_press_elev) = fab_menu_item_roles(self.color);
        let (item_bg, item_fg) = (theme.color(item_bg_role), theme.color(item_fg_role));
        let (close_bg, close_fg) = close_color.colors(theme);
        let (fab_bg, fab_fg) = self.color.colors(theme);
        let shadow = theme.colors.shadow;
        let ring = theme.color(ColorRole::Secondary);
        let typography = theme.typography.clone();

        let group_id = child_id(&self.id, "focus-group");
        let mut col = div().id(group_id.clone()).tab_group().flex().flex_col().items_end().gap(px(menu::ITEM_BETWEEN_SPACE));
        if let Some(dismiss) = self.on_toggle.clone() {
            let group = window.use_keyed_state(group_id, cx, |_, cx| cx.focus_handle()).read(cx).clone();
            if !self.open && group.contains_focused(window, cx) {
                let trigger = use_state(&self.id, window, cx).read(cx).focus.clone();
                window.focus(&trigger, cx);
            }
            col = col.track_focus(&group);
            if self.open {
                col = col.on_key_down(move |e, window, cx| {
                    if e.keystroke.key == "escape" && !e.keystroke.modifiers.modified() {
                        cx.stop_propagation();
                        if !e.is_held {
                            dismiss(&ClickEvent::default(), window, cx);
                        }
                    }
                });
            }
        }
        if t > 0.001 {
            let n = self.items.len();
            for (i, item) in self.items.into_iter().enumerate() {
                let item_id = child_id(&self.id, i.to_string());
                let v = item_progress(i, n, t);
                let label = item.label.clone();
                let mut el = div()
                    .id(item_id.clone())
                    .flex()
                    .items_center()
                    .gap(px(menu::ITEM_ICON_LABEL_SPACE))
                    .h(px(menu::ITEM_CONTAINER_HEIGHT))
                    .pl(px(menu::ITEM_LEADING_SPACE))
                    .pr(px(menu::ITEM_TRAILING_SPACE))
                    .bg(item_bg)
                    .text_color(item_fg)
                    .typeset(menu::ITEM_LABEL_TEXT, &typography)
                    .shadow(elevation::shadows(menu::ITEM_CONTAINER_ELEVATION, shadow))
                    .child(Icon::new(item.icon).size(menu::ITEM_ICON_SIZE))
                    .child(item.label);
                // Items on their way out are no longer actions
                if self.open {
                    use_state(&item_id, window, cx).update(cx, |s, _| {
                        s.focus = s.focus.clone().tab_index(i as isize + 1);
                    });
                    let f = item.on_click;
                    el = el.role(gpui::Role::Button).aria_label(label).cursor_pointer().on_click(move |e, w, cx| f(e, w, cx));
                }
                let surface = Surface {
                    style,
                    layer: item_fg,
                    corners: menu::ITEM_CONTAINER_SHAPE.corners(),
                    pressed: None,
                    height: menu::ITEM_CONTAINER_HEIGHT,
                    disabled: !self.open,
                    focus_ring: Some(ring),
                    elevation: Some(Elevation::new(menu::ITEM_CONTAINER_ELEVATION, item_hover_elev, item_press_elev, shadow)),
                    outline: None,
                };
                col = col.child(div().opacity(v).mt(px((1.0 - v) * ITEM_RISE)).child(interactive(el, item_id, surface, window, cx)));
            }
        }

        // The FAB and the close button are one surface: color, corners, elevation and icon cross over
        let (fab_side, fab_icon, fab_shape) = fab_metrics(style, FabSize::Regular);
        let close_side = menu::CLOSE_BUTTON_CONTAINER_HEIGHT;
        let lerp = |a: f32, b: f32, t: f32| a + (b - a) * t;
        let side = lerp(fab_side, close_side, t);
        let fg = mix(fab_fg, close_fg, t);
        let corners = lerp_corners(
            fab_shape.corners().resolve(fab_side, fab_side),
            menu::CLOSE_BUTTON_CONTAINER_SHAPE.corners().resolve(close_side, close_side),
            p.max(0.0),
        );
        let (rest, hover, press) = elevations(false);
        let close_elevation = menu::CLOSE_BUTTON_CONTAINER_ELEVATION;
        let layer = |icon: Icon, alpha: f32| {
            (alpha > 0.001).then(|| {
                div().absolute().top_0().left_0().size_full().flex().items_center().justify_center().child(icon.color(fg.opacity(alpha)))
            })
        };
        let label = self.accessible_label.unwrap_or_else(|| self.icon.0.replace('_', " ").into());
        let icons = div()
            .relative()
            .size(px(fab_icon.max(menu::CLOSE_BUTTON_ICON_SIZE)))
            .children(layer(Icon::new(self.icon).size(fab_icon), 1.0 - t))
            .children(layer(Icon::new(symbol::CLOSE).size(menu::CLOSE_BUTTON_ICON_SIZE), t));
        let mut el = div()
            .id(self.id.clone())
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .size(px(side))
            .bg(mix(fab_bg, close_bg, t))
            .role(gpui::Role::Button)
            .aria_label(label)
            .aria_expanded(self.open)
            .child(icons);
        let disabled = self.on_toggle.is_none();
        if let Some(f) = self.on_toggle {
            el = el.cursor_pointer().on_click(move |e, w, cx| f(e, w, cx));
        }
        let surface = Surface {
            style,
            layer: fg,
            corners,
            pressed: None,
            height: side,
            disabled,
            focus_ring: Some(ring),
            elevation: Some(Elevation::new(
                lerp(rest, close_elevation, t),
                lerp(hover, close_elevation, t),
                lerp(press, close_elevation, t),
                shadow,
            )),
            outline: None,
        };
        let button = interactive(el, self.id, surface, window, cx);
        col.child(div().pt(px(menu::CLOSE_BUTTON_BETWEEN_SPACE * t)).child(button))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::tokens::TypeRole;

    #[test]
    fn sizes_map_per_style() {
        assert_eq!(fab_metrics(DesignStyle::Md3, FabSize::Small).0, 40.0);
        assert_eq!(fab_metrics(DesignStyle::M3e, FabSize::Small).0, 56.0);
        assert_eq!(fab_metrics(DesignStyle::M3e, FabSize::Medium), (80.0, 28.0, ShapeKey::CornerLargeIncreased));
        assert_eq!(fab_metrics(DesignStyle::Md3, FabSize::Medium).0, 56.0);
        assert_eq!(extended_metrics(DesignStyle::M3e, ExtendedFabSize::Large).5, TypeRole::HeadlineSmall);
        assert_eq!(extended_metrics(DesignStyle::Md3, ExtendedFabSize::Large).0, 56.0);
    }

    #[test]
    fn closing_menu_does_not_come_back_when_the_spring_rings() {
        // Positions of an underdamped spring closing: through zero, below it, and back above
        let mut t = 1.0;
        let seen: Vec<f32> = [0.6, 0.1, -0.09, -0.02, 0.009, 0.004, 0.0]
            .into_iter()
            .map(|p| {
                t = shown(t, p, false);
                t
            })
            .collect();
        assert_eq!(seen, vec![0.6, 0.1, 0.0, 0.0, 0.0, 0.0, 0.0]);
        // Reopening midway picks up from what shows and only grows
        assert_eq!(shown(0.3, 0.5, true), 0.5);
        assert_eq!(shown(1.0, 0.97, true), 1.0);
    }

    #[test]
    fn menu_items_stagger_from_the_button() {
        // Closed and open are the same for every item
        for i in 0..3 {
            assert_eq!(item_progress(i, 3, 0.0), 0.0);
            assert!((item_progress(i, 3, 1.0) - 1.0).abs() < 1e-5);
        }
        // Midway the item next to the button (the last) leads
        let mid: Vec<f32> = (0..3).map(|i| item_progress(i, 3, 0.5)).collect();
        assert!(mid[2] > mid[1] && mid[1] > mid[0], "{mid:?}");
        assert_eq!(item_progress(0, 1, 0.5), 0.5);
    }
}
