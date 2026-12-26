//! Navigation rail: collapsed and, in M3 Expressive, expanded
//!
//! Spec: <https://m3.material.io/components/navigation-rail/specs>
//!
//! A collapsed rail is 96 dp wide (80 dp in baseline) with destinations stacked 4 dp apart
//! below a header slot for a menu button or FAB, 44 dp from the top and at least 40 dp above them; each shows a 56 by 32 dp indicator behind its
//! icon and its label 4 dp below. An expanded rail is 220 to 360 dp wide and lays destinations
//! out as 56 dp rows, icon and label 8 dp apart in a full-width pill. The icon stays at the same
//! place in both, 36 dp from the start in the 96 dp M3e rail (28 dp in the 80 dp Md3 baseline
//! rail), so expanding moves no icon: on the default
//! spatial spring the rail and the indicator grow, the label below the icon fades out over the
//! first half and the label beside it fades in over the second. A modal expanded rail
//! floats over the content on a surface container with large corners and a scrim

mod style;

use std::rc::Rc;

use gpui::{
    AnyElement, App, ClickEvent, ElementId, InteractiveElement, IntoElement, ParentElement, RenderOnce, StatefulInteractiveElement, Styled,
    Window, div, px,
};

use crate::core::motion::{TimedSpec, curve, settle};
use crate::core::theme::ActiveTheme;
use crate::core::tokens::{
    ColorRole, MotionKey, ShapeKey, navigation_rail_baseline_item as baseline_item, navigation_rail_collapsed as collapsed,
    navigation_rail_color as color, navigation_rail_expanded as expanded, navigation_rail_horizontal_item as hitem,
    navigation_rail_vertical_item as vitem, scrim,
};
use crate::features::navigation_bar::{Destination, SelectHandler, destination_icon, indicator};
use crate::shared::elevation::shadows;
use crate::shared::interaction::{ClickHandler, Indicator, Surface, child_id, interactive_indicator, use_state};
use crate::shared::overlay;
use crate::shared::text::Typeset;
use crate::shared::tween::DualTrack;

pub use style::*;

#[derive(IntoElement)]
pub struct NavigationRail {
    id: ElementId,
    destinations: Vec<Destination>,
    selected: usize,
    expanded: bool,
    modal: bool,
    width: f32,
    header: Option<AnyElement>,
    on_select: Option<SelectHandler>,
    on_dismiss: Option<ClickHandler>,
}

impl NavigationRail {
    pub fn new(id: impl Into<ElementId>, selected: usize) -> Self {
        Self {
            id: id.into(),
            destinations: Vec::new(),
            selected,
            expanded: false,
            modal: false,
            width: expanded::CONTAINER_WIDTH_MINIMUM,
            header: None,
            on_select: None,
            on_dismiss: None,
        }
    }

    pub fn destination(mut self, d: Destination) -> Self {
        self.destinations.push(d);
        self
    }

    /// Show labels beside the icons in a wider rail; expressive only
    pub fn expanded(mut self, expanded: bool) -> Self {
        self.expanded = expanded;
        self
    }

    /// Float the expanded rail over the content
    pub fn modal(mut self, modal: bool) -> Self {
        self.modal = modal;
        self
    }

    /// Expanded width, clamped to 220 to 360 dp
    pub fn expanded_width(mut self, width: f32) -> Self {
        self.width = width.clamp(expanded::CONTAINER_WIDTH_MINIMUM, expanded::CONTAINER_WIDTH_MAXIMUM);
        self
    }

    /// Menu button or FAB above the destinations
    pub fn header(mut self, header: impl IntoElement) -> Self {
        self.header = Some(header.into_any_element());
        self
    }

    pub fn on_select(mut self, f: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_select = Some(Rc::new(f));
        self
    }

    /// Called when the scrim is clicked or Escape is pressed on a modal expanded rail
    pub fn on_dismiss(mut self, f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_dismiss = Some(Rc::new(f));
        self
    }
}

impl RenderOnce for NavigationRail {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme().clone();
        let style = theme.style;
        let expressive = style.is_expressive();
        let narrow = if expressive { collapsed::CONTAINER_WIDTH } else { collapsed::NARROW_CONTAINER_WIDTH };
        let inset = (narrow - vitem::ACTIVE_INDICATOR_WIDTH) / 2.0;
        let target = if self.expanded && expressive { 1.0 } else { 0.0 };
        let progress = window.use_keyed_state(child_id(&self.id, "expand"), cx, move |_, _| DualTrack::at(target));
        let expand_spec = TimedSpec::symmetric(EXPAND_MS, curve::EASE_IN_OUT);
        if progress.update(cx, |s, cx| s.advance(style, target, MotionKey::DefaultSpatial, settle::PROGRESS, expand_spec, cx)) {
            window.request_animation_frame();
        }
        let p = progress.read(cx).value();
        let width = narrow + (self.width - narrow) * p.max(0.0);
        let wide = p > 0.5;
        let modal_open = self.modal && expressive && p > 0.001;
        let focus = self.modal.then(|| overlay::trap_focus(&self.id, modal_open, window, cx));
        let typo = &theme.typography;
        let ring = theme.color(ColorRole::Secondary);

        let mut rail = div()
            .id(self.id.clone())
            .role(if modal_open { gpui::Role::Dialog } else { gpui::Role::Navigation })
            .flex()
            .flex_col()
            .flex_none()
            .h_full()
            .w(px(width))
            .overflow_hidden()
            .bg(theme.color(if modal_open { expanded::MODAL_CONTAINER_COLOR } else { collapsed::CONTAINER_COLOR }));
        if modal_open {
            let r = expanded::MODAL_CONTAINER_SHAPE.corners().top_start;
            rail = rail
                .rounded_tr(px(r))
                .rounded_br(px(r))
                .shadow(shadows(expanded::MODAL_CONTAINER_ELEVATION, theme.colors.shadow))
                .occlude();
        }
        rail = rail.pt(px(collapsed::TOP_SPACE));
        if let Some(h) = self.header {
            // The header lines up with the indicators and keeps the minimum space above them
            rail = rail.child(div().flex().flex_none().pl(px(inset)).pb(px(baseline_item::HEADER_SPACE_MINIMUM)).child(h));
        }

        let count = self.destinations.len();
        let handles: Rc<[gpui::FocusHandle]> =
            (0..count).map(|i| use_state(&child_id(&self.id, i.to_string()), window, cx).read(cx).focus.clone()).collect();
        let mut items = div().flex().flex_col().gap(px(collapsed::ITEM_VERTICAL_SPACE)).w_full();
        for (i, d) in self.destinations.iter().enumerate() {
            let active = i == self.selected;
            let c = |r: ColorRole| theme.color(r);
            let icon_color = c(if active { color::ITEM_ACTIVE_ICON } else { color::ITEM_INACTIVE_ICON });
            let label_color = match (active, expressive) {
                (false, _) => c(color::ITEM_INACTIVE_LABEL_TEXT),
                (true, true) => c(color::ITEM_ACTIVE_LABEL_TEXT),
                (true, false) => c(BASELINE_ACTIVE_LABEL),
            };
            let pill_color = c(color::ITEM_ACTIVE_INDICATOR);
            let id = child_id(&self.id, i.to_string());
            let icon = destination_icon(d, active, icon_color);
            // Between the two layouts the indicator grows from the pill behind the icon into the
            // full row; nothing jumps, the two labels cross-fade in place
            let t = p.clamp(0.0, 1.0);
            let lerp = |a: f32, b: f32| a + (b - a) * t;
            let row_width = (width - 2.0 * inset).max(vitem::ACTIVE_INDICATOR_WIDTH);
            let label_line = f32::from(vitem::LABEL_TEXT_FONT.metrics().line_height);
            let row_line = f32::from(hitem::LABEL_TEXT_FONT.metrics().line_height);
            let stacked = 2.0 * ITEM_VERTICAL_PADDING + vitem::ACTIVE_INDICATOR_HEIGHT + vitem::ICON_LABEL_SPACE + label_line;
            let pill_top = lerp(ITEM_VERTICAL_PADDING, 0.0);
            let pill_h = lerp(vitem::ACTIVE_INDICATOR_HEIGHT, hitem::ACTIVE_INDICATOR_HEIGHT);
            let pill_w = lerp(vitem::ACTIVE_INDICATOR_WIDTH, row_width);
            let morphing = t > 0.0 && t < 1.0;
            let item = if morphing {
                let icon_x = inset + hitem::FULL_WIDTH_LEADING_SPACE;
                div()
                    .relative()
                    .w_full()
                    .h(px(lerp(stacked, hitem::ACTIVE_INDICATOR_HEIGHT)))
                    .child(div().absolute().left(px(inset)).top(px(pill_top)).w(px(pill_w)).h(px(pill_h)).rounded_full().bg(if active {
                        pill_color
                    } else {
                        gpui::transparent_black()
                    }))
                    .child(div().absolute().left(px(icon_x)).top(px(pill_top + (pill_h - baseline_item::ICON_SIZE) / 2.0)).child(icon))
                    .child(
                        div()
                            .absolute()
                            .left_0()
                            .top(px(pill_top + pill_h + vitem::ICON_LABEL_SPACE))
                            .w(px(narrow))
                            .flex()
                            .justify_center()
                            .opacity((1.0 - 2.0 * t).max(0.0))
                            .text_color(label_color)
                            .typeset(vitem::LABEL_TEXT_FONT, typo)
                            .whitespace_nowrap()
                            .child(d.label.clone()),
                    )
                    .child(
                        div()
                            .absolute()
                            .left(px(icon_x + baseline_item::ICON_SIZE + hitem::ICON_LABEL_SPACE))
                            .top(px(pill_top + (pill_h - row_line) / 2.0))
                            .opacity((2.0 * t - 1.0).max(0.0))
                            .text_color(label_color)
                            .typeset(hitem::LABEL_TEXT_FONT, typo)
                            .whitespace_nowrap()
                            .child(d.label.clone()),
                    )
            } else if wide {
                let pill_target = if active { 1.0 } else { 0.0 };
                let pill_anim = window.use_keyed_state(child_id(&id, "wide-pill"), cx, |_, _| DualTrack::at(pill_target));
                let pill_spec = TimedSpec::symmetric(PILL_FADE_MS, curve::LINEAR);
                if pill_anim.update(cx, |a, cx| a.advance(style, pill_target, MotionKey::FastEffects, settle::FADE, pill_spec, cx)) {
                    window.request_animation_frame();
                }
                let pill_alpha = pill_anim.read(cx).value().clamp(0.0, 1.0);
                let pill_bg = if pill_alpha > 0.001 { pill_color.opacity(pill_alpha) } else { gpui::transparent_black() };
                div()
                    .flex()
                    .items_center()
                    .gap(px(hitem::ICON_LABEL_SPACE))
                    .h(px(hitem::ACTIVE_INDICATOR_HEIGHT))
                    .ml(px(inset))
                    .mr(px(inset))
                    .pl(px(hitem::FULL_WIDTH_LEADING_SPACE))
                    .pr(px(hitem::FULL_WIDTH_TRAILING_SPACE))
                    .rounded_full()
                    .bg(pill_bg)
                    .child(icon)
                    .child(div().text_color(label_color).typeset(hitem::LABEL_TEXT_FONT, typo).whitespace_nowrap().child(d.label.clone()))
            } else {
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .w(px(narrow))
                    .gap(px(vitem::ICON_LABEL_SPACE))
                    .py(px(ITEM_VERTICAL_PADDING))
                    .child(indicator(
                        child_id(&id, "pill"),
                        active,
                        (vitem::ACTIVE_INDICATOR_WIDTH, vitem::ACTIVE_INDICATOR_HEIGHT),
                        pill_color,
                        icon,
                        window,
                        cx,
                    ))
                    .child(div().text_color(label_color).typeset(vitem::LABEL_TEXT_FONT, typo).whitespace_nowrap().child(d.label.clone()))
            };
            let mut el =
                div().id(id.clone()).role(gpui::Role::Button).aria_label(d.label.clone()).aria_selected(active).w_full().child(item);
            if let Some(f) = self.on_select.clone() {
                let handles = handles.clone();
                el = el.cursor_pointer().on_click(move |_, w, cx| f(i, w, cx)).on_key_down(move |e, w, cx| {
                    if e.keystroke.modifiers.modified() || count <= 1 {
                        return;
                    }
                    let next = match e.keystroke.key.as_str() {
                        "up" => (i + count - 1) % count,
                        "down" => (i + 1) % count,
                        "home" => 0,
                        "end" => count - 1,
                        _ => return,
                    };
                    w.focus(&handles[next], cx);
                    cx.stop_propagation();
                });
            }
            // The whole row takes input, states show on the indicator, whose focus ring then fits inside the rail
            let region = if morphing {
                Indicator { left: None, width: Some(pill_w), height: pill_h, top: pill_top }
            } else if wide {
                Indicator { left: None, width: Some(width - 2.0 * inset), height: hitem::ACTIVE_INDICATOR_HEIGHT, top: 0.0 }
            } else {
                Indicator {
                    left: None,
                    width: Some(vitem::ACTIVE_INDICATOR_WIDTH),
                    height: vitem::ACTIVE_INDICATOR_HEIGHT,
                    top: ITEM_VERTICAL_PADDING,
                }
            };
            let surface = Surface {
                style,
                layer: icon_color,
                corners: ShapeKey::CornerFull.corners(),
                pressed: None,
                height: region.height,
                disabled: false,
                focus_ring: Some(ring),
                elevation: None,
                outline: None,
            };
            items = items.child(interactive_indicator(el, id, surface, region, window, cx));
        }
        let rail = rail.child(items);
        if modal_open && let Some(focus) = focus {
            let dismiss = self.on_dismiss.filter(|_| self.expanded);
            let scrim_color = theme.color(scrim::CONTAINER_COLOR).opacity(scrim::CONTAINER_OPACITY * p.clamp(0.0, 1.0));
            let rail = overlay::focus_scope(rail, &focus, dismiss.clone());
            let mut layer: Vec<AnyElement> = Vec::new();
            let mut catcher = div().id(child_id(&self.id, "scrim")).absolute().top_0().left_0().size_full();
            if let Some(f) = dismiss {
                catcher = catcher.on_click(move |e, w, cx| f(e, w, cx));
            }
            layer.push(catcher.into_any_element());
            layer.push(div().absolute().top_0().bottom_0().left_0().child(rail).into_any_element());
            return div()
                .flex_none()
                .w(px(narrow))
                .h_full()
                .child(overlay::modal(child_id(&self.id, "layer"), Some(scrim_color), layer, window))
                .into_any_element();
        }
        rail.into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn modal_rail_builder_clamps_width_and_stores_dismiss() {
        let rail = NavigationRail::new("rail", 0).expanded(true).modal(true).expanded_width(500.0).on_dismiss(|_, _, _| {});
        assert!(rail.modal);
        assert!(rail.expanded);
        assert!(rail.on_dismiss.is_some());
        assert_eq!(rail.width, expanded::CONTAINER_WIDTH_MAXIMUM);

        let narrow = NavigationRail::new("rail-min", 0).expanded_width(100.0);
        assert_eq!(narrow.width, expanded::CONTAINER_WIDTH_MINIMUM);
    }
}
