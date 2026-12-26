//! Expandable list item consuming official `expanded_list` tokens (Flutter `ExpansionTile` parity)
//!
//! Spec: <https://m3.material.io/components/lists/specs>
//! Flutter reference: <https://github.com/flutter/flutter/blob/3.50.3/packages/flutter/lib/src/material/expansion_tile.dart>

use std::rc::Rc;

use gpui::{
    AnyElement, App, ClickEvent, ElementId, InteractiveElement, IntoElement, ParentElement, RenderOnce, SharedString,
    StatefulInteractiveElement, Styled, Window, div, px,
};

use super::Leading;
use super::style::*;
use crate::core::color::mix;
use crate::core::motion::{TimedSpec, curve, settle};
use crate::core::theme::ActiveTheme;
use crate::core::tokens::{ColorRole, Corners, MotionKey, list as tk};
use crate::shared::icon::{Icon, IconName, symbol};
use crate::shared::interaction::{ClickHandler, Surface, a11y_disabled, child_id, interactive, round};
use crate::shared::overlay;
use crate::shared::text::Typeset;
use crate::shared::tween::DualTrack;

/// Callback invoked when an expandable item toggles open or closed
pub type ExpandToggleHandler = Rc<dyn Fn(bool, &mut Window, &mut App)>;

struct ExpandState {
    open: bool,
    progress: DualTrack,
    natural_h: f32,
}

/// An expandable list row with a rotating trailing chevron and smoothly revealed body content
#[derive(IntoElement)]
pub struct ExpandableListItem {
    id: ElementId,
    headline: SharedString,
    supporting: Option<SharedString>,
    leading: Option<Leading>,
    expanded: Option<bool>,
    default_expanded: bool,
    disabled: bool,
    segmented: bool,
    segment: Option<(usize, usize)>,
    container: Option<ColorRole>,
    on_toggle: Option<ExpandToggleHandler>,
    children: Vec<AnyElement>,
}

impl ExpandableListItem {
    pub fn new(id: impl Into<ElementId>, headline: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            headline: headline.into(),
            supporting: None,
            leading: None,
            expanded: None,
            default_expanded: false,
            disabled: false,
            segmented: false,
            segment: None,
            container: None,
            on_toggle: None,
            children: Vec::new(),
        }
    }

    pub fn supporting(mut self, text: impl Into<SharedString>) -> Self {
        self.supporting = Some(text.into());
        self
    }

    pub fn leading(mut self, leading: Leading) -> Self {
        self.leading = Some(leading);
        self
    }

    pub fn leading_icon(self, icon: impl Into<IconName>) -> Self {
        self.leading(Leading::Icon(icon.into()))
    }

    /// Control the expanded state externally
    pub fn expanded(mut self, expanded: bool) -> Self {
        self.expanded = Some(expanded);
        self
    }

    /// Initial expanded state when uncontrolled
    pub fn default_expanded(mut self, expanded: bool) -> Self {
        self.default_expanded = expanded;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn segmented(mut self, segmented: bool) -> Self {
        self.segmented = segmented;
        self
    }

    /// Position (`index` of `count`) within a segmented group for first/middle/last corners
    pub fn segment(mut self, index: usize, count: usize) -> Self {
        self.segmented = true;
        self.segment = Some((index, count));
        self
    }

    pub fn container_color(mut self, role: ColorRole) -> Self {
        self.container = Some(role);
        self
    }

    pub fn on_toggle(mut self, f: impl Fn(bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_toggle = Some(Rc::new(f));
        self
    }
}

impl ParentElement for ExpandableListItem {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for ExpandableListItem {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let initial = self.expanded.unwrap_or(self.default_expanded);
        let state = window.use_keyed_state(child_id(&self.id, "expand"), cx, |_, _| ExpandState {
            open: initial,
            progress: DualTrack::at(if initial { 1.0 } else { 0.0 }),
            natural_h: 0.0,
        });
        let open = match self.expanded {
            Some(ext) => {
                state.update(cx, |s, _| s.open = ext);
                ext
            }
            None => state.read(cx).open,
        };
        let style = cx.theme().style;
        let spec = TimedSpec::symmetric(EXPAND_TIMED_MS, curve::FAST_OUT_SLOW_IN);
        let (t, moving) = state.update(cx, |s, cx| {
            let target = if open { 1.0 } else { 0.0 };
            let m = s.progress.advance(style, target, MotionKey::DefaultSpatial, settle::PROGRESS, spec, cx);
            (s.progress.value().clamp(0.0, 1.0), m)
        });
        if moving {
            window.request_animation_frame();
        }

        let theme = cx.theme().clone();
        let typo = &theme.typography;
        let ec = expandable_colors(&theme, self.segmented);
        let ic = item_colors(&theme, false, self.disabled, self.segmented);
        let container_bg = self.container.map_or(ec.container, |r| theme.color(r));
        let icon_bg = mix(ec.collapsed_icon_bg, ec.expanded_icon_bg, t);
        let icon_fg = mix(ec.collapsed_icon_fg, ec.expanded_icon_fg, t);
        let lines = if self.supporting.is_some() { 2 } else { 1 };
        let header_h = item_height(lines);

        let mut text = div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .child(div().text_color(ic.headline).typeset(tk::ITEM_LABEL_TEXT_FONT, typo).truncate().child(self.headline.clone()));
        if let Some(s) = self.supporting {
            text = text.child(div().text_color(ic.supporting).typeset(tk::ITEM_SUPPORTING_TEXT_FONT, typo).truncate().child(s));
        }

        let mut chevron = div()
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .size(px(EXPAND_ICON_BUTTON_SIZE))
            .bg(icon_bg)
            .child(Icon::new(symbol::EXPAND).size(EXPAND_ICON_SIZE).color(icon_fg).rotation(-std::f32::consts::PI * t));
        if self.disabled {
            chevron = chevron.opacity(tk::ITEM_DISABLED_TRAILING_ICON_OPACITY);
        }
        let chevron = round(chevron, ec.icon_shape.corners().resolve(EXPAND_ICON_BUTTON_SIZE, EXPAND_ICON_BUTTON_SIZE));

        let header_id = child_id(&self.id, "header");
        let mut header = div()
            .id(header_id.clone())
            .role(gpui::Role::Button)
            .aria_label(self.headline)
            .aria_expanded(open)
            .flex()
            .items_center()
            .w_full()
            .min_h(px(header_h))
            .gap(px(tk::ITEM_BETWEEN_SPACE))
            .pl(px(tk::ITEM_LEADING_SPACE))
            .pr(px(tk::ITEM_TRAILING_SPACE))
            .pt(px(tk::ITEM_TOP_SPACE))
            .pb(px(tk::ITEM_BOTTOM_SPACE));

        if let Some(leading) = self.leading {
            let icon_size = if style.is_expressive() { tk::ITEM_LEADING_ICON_EXPRESSIVE_SIZE } else { tk::ITEM_LEADING_ICON_SIZE };
            let lead_el = match leading {
                Leading::Icon(i) => Icon::new(i).size(icon_size).color(ic.leading).into_any_element(),
                Leading::Avatar(a) => {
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
                        .child(a);
                    if self.disabled {
                        av = av.opacity(tk::ITEM_DISABLED_LEADING_ICON_OPACITY);
                    }
                    av.into_any_element()
                }
                Leading::Element(e) => div().flex_none().child(e).into_any_element(),
            };
            header = header.child(lead_el);
        }
        header = header.child(text).child(chevron);

        let container_corners = match self.segment {
            Some((i, n)) => segment_corners(i, n, tk::ITEM_CONTAINER_EXPRESSIVE_SHAPE.corners().top_start),
            None if style.is_expressive() || self.segmented => ec.container_shape.corners(),
            None => Corners::all(0.0),
        };
        let header_el = if self.disabled {
            round(a11y_disabled(header), container_corners).into_any_element()
        } else {
            let st = state.clone();
            let controlled = self.expanded.is_some();
            let cb = self.on_toggle;
            let click: ClickHandler = Rc::new(move |_: &ClickEvent, window: &mut Window, cx: &mut App| {
                let next = !open;
                if !controlled {
                    st.update(cx, |s, cx| {
                        s.open = next;
                        cx.notify();
                    });
                    window.refresh();
                }
                if let Some(f) = &cb {
                    f(next, window, cx);
                }
            });
            let header = header.cursor_pointer().on_click(move |e, w, cx| click(e, w, cx));
            let surface = Surface {
                style,
                layer: ic.headline,
                corners: container_corners,
                pressed: None,
                height: header_h,
                disabled: false,
                focus_ring: Some(theme.color(tk::FOCUS_INDICATOR_COLOR)),
                elevation: None,
                outline: None,
            };
            interactive(header, header_id, surface, window, cx)
        };

        let mut outer = div().id(self.id.clone()).flex().flex_col().w_full().bg(container_bg).child(header_el);
        outer = round(outer, container_corners);

        if t > 0.005 || open {
            let tracker = overlay::tracker(&child_id(&self.id, "body-natural"), window, cx);
            let measured = overlay::bounds(&tracker, cx).map(|b| f32::from(b.size.height)).unwrap_or(0.0);
            let natural = state.update(cx, |s, _| {
                if measured > 1.0 && (s.natural_h <= 1.0 || t >= 0.995) {
                    s.natural_h = measured;
                }
                (s.natural_h > 1.0).then_some(s.natural_h)
            });
            if natural.is_none() && t < 0.995 {
                window.request_animation_frame();
            }
            let body = div()
                .relative()
                .flex_none()
                .w_full()
                .px(px(EXPAND_BODY_PADDING))
                .pb(px(EXPAND_BODY_PADDING))
                .children(self.children)
                .child(overlay::probe(&tracker, cx));
            let mut reveal = div().flex().flex_none().flex_col().w_full().overflow_hidden().opacity(t);
            if t < 0.995 {
                match natural {
                    Some(h) => reveal = reveal.h(px(h * t)).child(body),
                    None => {
                        // Zero-height probe on frame 1 prevents sibling content below from jumping
                        reveal = reveal.relative().h(px(0.0)).opacity(0.0).child(div().absolute().top_0().left_0().w_full().child(body));
                    }
                }
            } else {
                reveal = reveal.child(body);
            }
            outer = outer.child(reveal);
        }
        outer
    }
}
