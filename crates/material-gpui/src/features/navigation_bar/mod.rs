//! Navigation bar, and the destinations shared by the navigation rail and drawer
//!
//! Spec: <https://m3.material.io/components/navigation-bar/specs>
//!
//! Baseline (`Md3`) bars are 80 dp tall with a 64 by 32 dp pill indicator behind the icon and
//! the label 4 dp below, active labels in on surface. Expressive (`M3e`) flexible bars are 64 dp
//! tall with a 56 by 32 dp indicator and secondary active labels, and on wider windows can lay
//! each item out horizontally: icon and label side by side in a 40 dp pill with 16 dp padding.
//! The indicator grows out from its centre on the fast spatial spring when an item is selected,
//! and the active icon switches to the filled style

mod style;

use std::rc::Rc;

use gpui::{
    AnyElement, App, ElementId, Hsla, InteractiveElement, IntoElement, ParentElement, RenderOnce, SharedString, StatefulInteractiveElement,
    Styled, Window, div, prelude::FluentBuilder, px,
};

use crate::core::motion::{TimedSpec, curve, settle};
use crate::core::theme::ActiveTheme;
use crate::core::tokens::{
    ColorRole, MotionKey, navigation_bar as bar, navigation_bar_horizontal_item as hitem, navigation_bar_vertical_item as vitem,
};
use crate::features::badge::{Badge, badged};
use crate::shared::elevation::shadows;
use crate::shared::icon::{Icon, IconName};
use crate::shared::interaction::{Indicator, Surface, child_id, interactive_indicator, use_state};
use crate::shared::text::Typeset;
use crate::shared::tween::DualTrack;

pub use style::*;

/// A place a navigation component leads to
#[derive(Clone)]
pub struct Destination {
    pub icon: IconName,
    pub label: SharedString,
    pub badge: Option<Badge>,
}

impl Destination {
    pub fn new(icon: impl Into<IconName>, label: impl Into<SharedString>) -> Self {
        Self { icon: icon.into(), label: label.into(), badge: None }
    }

    pub fn badge(mut self, badge: Badge) -> Self {
        self.badge = Some(badge);
        self
    }
}

pub type SelectHandler = Rc<dyn Fn(usize, &mut Window, &mut App)>;

/// Icon with its badge, filled while active
pub fn destination_icon(d: &Destination, active: bool, color: Hsla) -> AnyElement {
    let icon = Icon::new(d.icon.clone()).size(bar::ITEM_ICON_SIZE).color(color).filled(active);
    match d.badge.clone() {
        Some(b) => badged(icon, b).into_any_element(),
        None => icon.into_any_element(),
    }
}

struct IndicatorAnim {
    scale: DualTrack,
    fade: DualTrack,
}

/// A pill indicator `size = (w, h)` that grows from its centre when `active` turns on
pub fn indicator(
    id: ElementId,
    active: bool,
    size: (f32, f32),
    color: Hsla,
    content: AnyElement,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let (w, h) = size;
    let style = cx.theme().style;
    let target = if active { 1.0 } else { 0.0 };
    let anim = window.use_keyed_state(id, cx, |_, _| IndicatorAnim { scale: DualTrack::at(target), fade: DualTrack::at(target) });
    // Flutter `navigation_bar.dart`: 500 ms emphasized scale (from 40% to 100%) + 100 ms fade
    let scale_spec = TimedSpec::symmetric(INDICATOR_SCALE_MS, curve::EMPHASIZED);
    let fade_spec = TimedSpec::symmetric(INDICATOR_FADE_MS, curve::LINEAR);
    let moving = anim.update(cx, |a, cx| {
        a.scale.advance(style, target, MotionKey::FastSpatial, settle::PROGRESS, scale_spec, cx)
            | a.fade.advance(style, target, MotionKey::FastEffects, settle::FADE, fade_spec, cx)
    });
    if moving {
        window.request_animation_frame();
    }
    let (scale_v, fade_v) = {
        let a = anim.read(cx);
        (a.scale.value(), a.fade.value().clamp(0.0, 1.0))
    };
    let frac = if style.is_expressive() {
        scale_v.clamp(0.0, 1.2)
    } else if scale_v <= 0.001 {
        0.0
    } else {
        0.4 + 0.6 * scale_v.clamp(0.0, 1.0)
    };
    let pw = w * frac;
    let pill = div().absolute().top_0().bottom_0().left(px((w - pw) / 2.0)).w(px(pw)).rounded_full().bg(color).opacity(fade_v);
    div()
        .relative()
        .flex()
        .items_center()
        .justify_center()
        .flex_none()
        .w(px(w))
        .h(px(h))
        .child(pill)
        .child(div().relative().child(content))
        .into_any_element()
}

#[derive(IntoElement)]
pub struct NavigationBar {
    id: ElementId,
    destinations: Vec<Destination>,
    selected: usize,
    horizontal_items: bool,
    on_select: Option<SelectHandler>,
}

impl NavigationBar {
    pub fn new(id: impl Into<ElementId>, selected: usize) -> Self {
        Self { id: id.into(), destinations: Vec::new(), selected, horizontal_items: false, on_select: None }
    }

    pub fn destination(mut self, d: Destination) -> Self {
        self.destinations.push(d);
        self
    }

    /// Icon and label side by side, for medium windows; expressive only
    pub fn horizontal_items(mut self, horizontal: bool) -> Self {
        self.horizontal_items = horizontal;
        self
    }

    pub fn on_select(mut self, f: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_select = Some(Rc::new(f));
        self
    }
}

impl RenderOnce for NavigationBar {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme().clone();
        let style = theme.style;
        let expressive = style.is_expressive();
        let horizontal = self.horizontal_items && expressive;
        let height = if expressive { bar::CONTAINER_HEIGHT } else { bar::TALL_CONTAINER_HEIGHT };
        let typo = &theme.typography;
        let label_font = if horizontal { hitem::LABEL_TEXT_FONT } else { vitem::LABEL_TEXT_FONT };
        let ring = theme.color(ColorRole::Secondary);
        let mut row = div()
            .id(self.id.clone())
            .role(gpui::Role::Navigation)
            .flex()
            .w_full()
            .h(px(height))
            .bg(theme.color(bar::CONTAINER_COLOR))
            .shadow(shadows(bar::CONTAINER_ELEVATION, theme.colors.shadow))
            .gap(px(bar::ITEM_BETWEEN_SPACE));
        if horizontal {
            row = row.justify_center().gap(px(HORIZONTAL_ITEM_SPACE));
        }
        let count = self.destinations.len();
        let handles: Rc<[gpui::FocusHandle]> =
            (0..count).map(|i| use_state(&child_id(&self.id, i.to_string()), window, cx).read(cx).focus.clone()).collect();
        for (i, d) in self.destinations.iter().enumerate() {
            let active = i == self.selected;
            let col = destination_colors(&theme, active);
            let id = child_id(&self.id, i.to_string());
            let label = div().text_color(col.label).typeset(label_font, typo).whitespace_nowrap().child(d.label.clone());
            let item = if horizontal {
                let large_badge = d.badge.as_ref().is_some_and(Badge::is_large);
                let target = if active { 1.0 } else { 0.0 };
                let fade = window.use_keyed_state(child_id(&id, "hpill"), cx, |_, _| DualTrack::at(target));
                let fade_spec = TimedSpec::symmetric(INDICATOR_FADE_MS, curve::LINEAR);
                if fade.update(cx, |f, cx| f.advance(style, target, MotionKey::FastEffects, settle::FADE, fade_spec, cx)) {
                    window.request_animation_frame();
                }
                let alpha = fade.read(cx).value().clamp(0.0, 1.0);
                let content = div()
                    .flex()
                    .items_center()
                    .gap(px(bar::ITEM_ACTIVE_INDICATOR_ICON_LABEL_SPACE))
                    .px(px(hitem::ACTIVE_INDICATOR_LEADING_SPACE))
                    .h(px(hitem::ACTIVE_INDICATOR_HEIGHT))
                    // A large badge overhangs the icon's end, keep it clear of the label
                    .child(div().when(large_badge, |e| e.mr(px(BADGE_OVERHANG))).child(destination_icon(d, active, col.icon)))
                    .child(label);
                // Horizontal items fill their pill completely, so the pill is the content's background
                let pill_bg = if alpha > 0.001 { col.indicator.opacity(alpha) } else { gpui::transparent_black() };
                div().flex().items_center().justify_center().child(content.rounded_full().bg(pill_bg))
            } else {
                let w = if expressive { vitem::ACTIVE_INDICATOR_WIDTH } else { BASELINE_INDICATOR_WIDTH };
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .gap(px(bar::ITEM_ACTIVE_INDICATOR_ICON_LABEL_SPACE))
                    .child(indicator(
                        child_id(&id, "pill"),
                        active,
                        (w, vitem::ACTIVE_INDICATOR_HEIGHT),
                        col.indicator,
                        destination_icon(d, active, col.icon),
                        window,
                        cx,
                    ))
                    .child(label)
            };
            let mut el = div()
                .id(id.clone())
                .role(gpui::Role::Button)
                .aria_label(d.label.clone())
                .aria_selected(active)
                .flex()
                .items_center()
                .justify_center()
                .h_full()
                .child(item);
            if !horizontal {
                el = el.flex_1().min_w_0();
            }
            if let Some(f) = self.on_select.clone() {
                let handles = handles.clone();
                el = el.cursor_pointer().on_click(move |_, w, cx| f(i, w, cx)).on_key_down(move |e, w, cx| {
                    if e.keystroke.modifiers.modified() || count <= 1 {
                        return;
                    }
                    let next = match e.keystroke.key.as_str() {
                        "left" => (i + count - 1) % count,
                        "right" => (i + 1) % count,
                        "home" => 0,
                        "end" => count - 1,
                        _ => return,
                    };
                    w.focus(&handles[next], cx);
                    cx.stop_propagation();
                });
            }
            // The whole cell takes input, states show on the indicator as the spec draws them
            let region = if horizontal {
                Indicator {
                    left: None,
                    width: None,
                    height: hitem::ACTIVE_INDICATOR_HEIGHT,
                    top: (height - hitem::ACTIVE_INDICATOR_HEIGHT) / 2.0,
                }
            } else {
                let w = if expressive { vitem::ACTIVE_INDICATOR_WIDTH } else { BASELINE_INDICATOR_WIDTH };
                let label_h = f32::from(label_font.metrics().line_height);
                let content = vitem::ACTIVE_INDICATOR_HEIGHT + bar::ITEM_ACTIVE_INDICATOR_ICON_LABEL_SPACE + label_h;
                Indicator { left: None, width: Some(w), height: vitem::ACTIVE_INDICATOR_HEIGHT, top: (height - content) / 2.0 }
            };
            let surface = Surface {
                style,
                layer: col.icon,
                corners: bar::ITEM_ACTIVE_INDICATOR_SHAPE.corners(),
                pressed: None,
                height: region.height,
                disabled: false,
                focus_ring: Some(ring),
                elevation: None,
                outline: None,
            };
            row = row.child(interactive_indicator(el, id, surface, region, window, cx));
        }
        row
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::style::DesignStyle;
    use crate::core::theme::Theme;

    #[test]
    fn baseline_and_expressive_active_labels_differ() {
        let mut theme = Theme::default();
        theme.style = DesignStyle::Md3;
        assert_eq!(destination_colors(&theme, true).label, theme.color(ColorRole::OnSurface));
        theme.style = DesignStyle::M3e;
        assert_eq!(destination_colors(&theme, true).label, theme.color(ColorRole::Secondary));
        assert_eq!(destination_colors(&theme, false).icon, theme.color(ColorRole::OnSurfaceVariant));
    }
}
