//! Material Banner: persistent inline notification bar with actions and smooth reveal
//!
//! Extended component originating from MD2 and Flutter Material (no official M3 component spec
//! page); color roles and motion follow the active theme.
//! Flutter reference: <https://github.com/flutter/flutter/blob/3.50.3/packages/flutter/lib/src/material/banner.dart>

mod style;

use std::rc::Rc;

use gpui::{
    AnyElement, App, ClickEvent, ElementId, InteractiveElement, IntoElement, ParentElement, RenderOnce, SharedString, Styled, Window, div,
    px,
};

use crate::core::motion::{TimedSpec, curve};
use crate::core::theme::ActiveTheme;
use crate::core::tokens::{MotionKey, TypeRole};
use crate::features::button::{Button, ButtonVariant};
use crate::features::divider::Divider;
use crate::shared::icon::{Icon, IconName};
use crate::shared::interaction::{ClickHandler, child_id};
use crate::shared::overlay;
use crate::shared::presence::inline_presence;
use crate::shared::text::Typeset;

use style::*;

struct BannerAction {
    label: SharedString,
    on_click: ClickHandler,
}

/// Persistent inline banner with optional leading icon and 1–2 text actions
#[derive(IntoElement)]
pub struct MaterialBanner {
    id: ElementId,
    open: bool,
    message: SharedString,
    leading: Option<IconName>,
    actions: Vec<BannerAction>,
}

impl MaterialBanner {
    pub fn new(id: impl Into<ElementId>, message: impl Into<SharedString>, open: bool) -> Self {
        Self { id: id.into(), open, message: message.into(), leading: None, actions: Vec::new() }
    }

    pub fn leading_icon(mut self, icon: impl Into<IconName>) -> Self {
        self.leading = Some(icon.into());
        self
    }

    pub fn action(mut self, label: impl Into<SharedString>, on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.actions.push(BannerAction { label: label.into(), on_click: Rc::new(on_click) });
        self
    }
}

impl RenderOnce for MaterialBanner {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let timed = TimedSpec::symmetric(TRANSITION_MS, curve::FAST_OUT_SLOW_IN);
        let Some(p) = inline_presence(&self.id, self.open, MotionKey::FastEffects, timed, window, cx) else {
            return div().into_any_element();
        };
        let p = p.clamp(0.0, 1.0);
        let theme = cx.theme().clone();
        let typo = &theme.typography;

        let tracker = overlay::tracker(&child_id(&self.id, "natural"), window, cx);
        let locked_h = window.use_keyed_state(child_id(&self.id, "natural-h"), cx, |_, _| 0.0f32);
        let measured = overlay::bounds(&tracker, cx).map(|b| f32::from(b.size.height)).unwrap_or(0.0);
        let natural = locked_h.update(cx, |h, _| {
            if measured > 1.0 && (*h <= 1.0 || p >= 0.995) {
                *h = measured;
            }
            (*h > 1.0).then_some(*h)
        });
        if natural.is_none() && p < 0.995 {
            window.request_animation_frame();
        }

        let mut lead_and_msg = div().flex().flex_1().min_w(px(MESSAGE_MIN_WIDTH)).items_center().gap(px(CONTENT_GAP));
        if let Some(icon) = self.leading {
            lead_and_msg = lead_and_msg.child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .justify_center()
                    .size(px(LEADING_SIZE))
                    .rounded_full()
                    .bg(theme.color(LEADING_BG))
                    .child(Icon::new(icon).size(LEADING_ICON_SIZE).color(theme.color(LEADING_FG))),
            );
        }
        lead_and_msg = lead_and_msg
            .child(div().flex_1().min_w_0().text_color(theme.color(MESSAGE_COLOR)).typeset(TypeRole::BodyMedium, typo).child(self.message));

        let interactive_open = self.open;
        let action_buttons: Vec<AnyElement> = self
            .actions
            .into_iter()
            .enumerate()
            .map(|(i, a)| {
                let mut btn = Button::new(child_id(&self.id, format!("act-{i}")), a.label, ButtonVariant::Text)
                    .content_color(crate::core::tokens::ColorRole::Primary);
                if interactive_open {
                    let cb = a.on_click;
                    btn = btn.on_click(move |e, w, cx| cb(e, w, cx));
                } else {
                    btn = btn.disabled(true);
                }
                btn.into_any_element()
            })
            .collect();

        // Keep actions inline on wide desktop banners and wrap them right-aligned onto a second
        // row when the banner is narrow
        let mut content = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_x(px(CONTENT_GAP))
            .gap_y(px(ACTION_GAP))
            .px(px(HORIZONTAL_PADDING))
            .py(px(VERTICAL_PADDING))
            .child(lead_and_msg);
        if !action_buttons.is_empty() {
            content =
                content.child(div().flex().flex_none().items_center().justify_end().gap(px(ACTION_GAP)).ml_auto().children(action_buttons));
        }
        let inner = div()
            .relative()
            .flex()
            .flex_none()
            .flex_col()
            .w_full()
            .bg(theme.color(CONTAINER_COLOR))
            .child(Divider::horizontal())
            .child(content)
            .child(Divider::horizontal())
            .child(overlay::probe(&tracker, cx));

        let mut clip = div().id(self.id).flex().flex_none().flex_col().w_full().overflow_hidden().opacity(p);
        if p < 0.995 {
            match natural {
                Some(h) => clip = clip.h(px(h * p)).child(inner),
                None => {
                    // Measure natural height in a zero-height flow slot so nothing below jumps on frame 1
                    clip = clip.relative().h(px(0.0)).opacity(0.0).child(div().absolute().top_0().left_0().w_full().child(inner));
                }
            }
        } else {
            clip = clip.child(inner);
        }
        clip.into_any_element()
    }
}
