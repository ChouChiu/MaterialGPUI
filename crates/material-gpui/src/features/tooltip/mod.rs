//! Tooltips: plain and rich
//!
//! Spec: <https://m3.material.io/components/tooltips/specs>
//!
//! A tooltip wraps its trigger and opens above it after the pointer rests on it, flipping below
//! when there is no room. Plain tooltips are a single line or two of inverse surface text and
//! close as soon as the pointer leaves. Rich tooltips add a subhead and actions; they stay open
//! while the pointer moves onto them, and a persistent one opens on click and closes on a click
//! outside. Measurements follow the spec and Compose `TooltipDefaults`: plain 24 dp tall with
//! 8 dp side padding and 200 dp wide at most, rich 12 dp top, 8 dp bottom and 16 dp side padding
//! and 320 dp wide at most, 4 dp from the anchor. Escape dismisses open tooltips before
//! the focused control sees it, as in Flutter 3.50: <https://github.com/flutter/flutter/pull/193192>

mod style;

use std::{collections::HashMap, time::Duration};

use gpui::{
    Anchor, AnyElement, App, ClickEvent, ElementId, Entity, InteractiveElement, IntoElement, ParentElement, RenderOnce, Role, SharedString,
    StatefulInteractiveElement, Styled, Task, WeakEntity, Window, WindowId, div, point, px,
};

use crate::core::motion::{TimedSpec, curve};
use crate::core::theme::ActiveTheme;
use crate::core::tokens::{MotionKey, plain_tooltip as plain, rich_tooltip as rich};
use crate::features::button::{self, Button, ButtonSize, ButtonVariant};
use crate::shared::elevation::shadows;
use crate::shared::interaction::{ClickHandler, child_id};
use crate::shared::overlay;
use crate::shared::presence::style_presence;
use crate::shared::text::Typeset;

pub use style::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TooltipKind {
    Plain,
    Rich,
}

struct Action {
    label: SharedString,
    on_click: Option<ClickHandler>,
}

#[derive(IntoElement)]
pub struct Tooltip {
    id: ElementId,
    kind: TooltipKind,
    subhead: Option<SharedString>,
    text: SharedString,
    actions: Vec<Action>,
    persistent: bool,
    wait_duration: Duration,
    exit_duration: Duration,
    trigger: Vec<AnyElement>,
}

impl Tooltip {
    pub fn plain(id: impl Into<ElementId>, text: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            kind: TooltipKind::Plain,
            subhead: None,
            text: text.into(),
            actions: Vec::new(),
            persistent: false,
            wait_duration: SHOW_DELAY,
            exit_duration: HIDE_GRACE,
            trigger: Vec::new(),
        }
    }

    pub fn rich(id: impl Into<ElementId>, text: impl Into<SharedString>) -> Self {
        Self { kind: TooltipKind::Rich, ..Self::plain(id, text) }
    }

    /// Title above the supporting text of a rich tooltip
    pub fn subhead(mut self, subhead: impl Into<SharedString>) -> Self {
        self.subhead = Some(subhead.into());
        self
    }

    /// A text button at the end of a rich tooltip, at most two are shown
    pub fn action(mut self, label: impl Into<SharedString>, f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        if self.actions.len() < 2 {
            self.actions.push(Action { label: label.into(), on_click: Some(std::rc::Rc::new(f)) });
        }
        self
    }

    /// Open on click instead of hover and stay until a click outside, for rich tooltips
    pub fn persistent(mut self, persistent: bool) -> Self {
        self.persistent = persistent && self.kind == TooltipKind::Rich;
        self
    }

    /// Hover delay before the tooltip appears, matching Flutter `Tooltip.waitDuration`
    pub fn wait_duration(mut self, duration: Duration) -> Self {
        self.wait_duration = duration;
        self
    }

    /// Grace delay after pointer exit before a rich tooltip closes, matching Flutter `Tooltip.exitDuration`
    pub fn exit_duration(mut self, duration: Duration) -> Self {
        self.exit_duration = duration;
        self
    }
}

impl ParentElement for Tooltip {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.trigger.extend(elements);
    }
}

#[derive(Default)]
struct TipState {
    on_trigger: bool,
    on_tip: bool,
    open: bool,
    dismissed: bool,
    registered: bool,
    present: bool,
    timer: Option<Task<()>>,
}

#[derive(Default)]
struct OpenTips(HashMap<WindowId, Vec<WeakEntity<TipState>>>);

impl gpui::Global for OpenTips {}

fn register_open_tip(state: &Entity<TipState>, window: &Window, cx: &mut App) {
    if !cx.has_global::<OpenTips>() {
        cx.set_global(OpenTips::default());
        cx.intercept_keystrokes(|e, window, cx| {
            if e.keystroke.key != "escape" || e.keystroke.modifiers.modified() {
                return;
            }
            let tips = cx.global_mut::<OpenTips>().0.remove(&window.window_handle().window_id()).unwrap_or_default();
            let mut dismissed = false;
            for tip in tips.into_iter().filter_map(|tip| tip.upgrade()) {
                dismissed |= tip.update(cx, |s, cx| {
                    s.registered = false;
                    if !s.open {
                        return false;
                    }
                    s.open = false;
                    s.dismissed = true;
                    s.timer = None;
                    cx.notify();
                    true
                });
            }
            if dismissed {
                cx.stop_propagation();
            }
        })
        .detach();
    }
    let list = cx.global_mut::<OpenTips>().0.entry(window.window_handle().window_id()).or_default();
    list.retain(|tip| tip.upgrade().is_some_and(|tip| tip != *state));
    list.push(state.downgrade());
}

/// Open or close after `delay` unless the pointer changes its mind first
fn schedule(state: &Entity<TipState>, delay: Duration, window: &mut Window, cx: &mut App) {
    let weak = state.downgrade();
    let task = window.spawn(cx, async move |cx| {
        cx.background_executor().timer(delay).await;
        weak.update(cx, |s, cx| {
            let open = (s.on_trigger || s.on_tip) && !s.dismissed;
            if s.open != open {
                s.open = open;
                cx.notify();
            }
            s.timer = None;
        })
        .ok();
    });
    state.update(cx, |s, _| s.timer = Some(task));
}

impl RenderOnce for Tooltip {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let state = window.use_keyed_state(child_id(&self.id, "tip"), cx, |_, _| TipState::default());
        let open = state.read(cx).open;
        let kind = self.kind;
        let persistent = self.persistent;
        let wait_duration = self.wait_duration;
        let exit_duration = self.exit_duration;

        let mut el = div().id(self.id.clone()).relative().flex_none().children(self.trigger);
        if persistent {
            let st = state.clone();
            el = el.on_click(move |_, _, cx| {
                st.update(cx, |s, cx| {
                    s.open = !s.open;
                    s.dismissed = false;
                    cx.notify();
                })
            });
        } else {
            let st = state.clone();
            el = el.on_hover(move |hovered, window, cx| {
                let suppressed = st.update(cx, |s, _| {
                    if *hovered && !s.on_trigger {
                        s.dismissed = false;
                    }
                    s.on_trigger = *hovered;
                    s.dismissed
                });
                if suppressed {
                    return;
                }
                match (*hovered, kind) {
                    (true, _) if wait_duration.is_zero() => st.update(cx, |s, cx| {
                        s.timer = None;
                        s.open = true;
                        cx.notify();
                    }),
                    (true, _) => schedule(&st, wait_duration, window, cx),
                    (false, TooltipKind::Rich) => schedule(&st, exit_duration, window, cx),
                    (false, TooltipKind::Plain) => st.update(cx, |s, cx| {
                        s.timer = None;
                        s.open = false;
                        cx.notify();
                    }),
                }
            });
        }
        // Closed tooltips need only their trigger and timer state, not a geometry probe or a
        // presence spring for every item in a palette, list or toolbar
        if !open && !state.read(cx).present {
            return el;
        }
        if open && !state.read(cx).registered {
            register_open_tip(&state, window, cx);
            state.update(cx, |s, _| s.registered = true);
        }
        let tracker = overlay::tracker(&self.id, window, cx);
        el = el.child(overlay::probe(&tracker, cx));
        // Baseline uses Flutter tooltip timing (150 ms in / 75 ms out); expressive uses fast effects spring
        let timed = TimedSpec::asymmetric(FADE_IN_MS, FADE_OUT_MS, curve::EASE_OUT, curve::EASE_IN);
        let shown = style_presence(&self.id, open, MotionKey::FastEffects, timed, window, cx);
        state.update(cx, |s, _| s.present = shown.is_some());
        if open && overlay::bounds(&tracker, cx).is_none() {
            window.request_animation_frame();
        }
        if let (Some(p), Some(target)) = (shown, overlay::bounds(&tracker, cx)) {
            let description = self.text.clone();
            let content = match kind {
                TooltipKind::Plain => plain_surface(self.text, cx),
                TooltipKind::Rich => rich_surface(&self.id, self.subhead, self.text, self.actions, cx),
            };
            let mut tip = div().id(child_id(&self.id, "surface")).opacity(p.clamp(0.0, 1.0)).child(content);
            if open {
                tip = tip.role(Role::Tooltip).aria_label(description);
            }
            if kind == TooltipKind::Rich && open {
                // A rich tooltip takes hover and clicks itself, so the page below must not
                tip = tip.occlude();
                let st = state.clone();
                tip = tip.on_hover(move |hovered, window, cx| {
                    st.update(cx, |s, _| s.on_tip = *hovered);
                    if !*hovered && !persistent {
                        schedule(&st, exit_duration, window, cx);
                    }
                });
                if persistent {
                    let st = state.clone();
                    tip = tip.on_mouse_down_out(move |_, _, cx| {
                        st.update(cx, |s, cx| {
                            s.open = false;
                            cx.notify();
                        })
                    });
                }
            }
            el = el.child(overlay::popup(target, Anchor::TopCenter, Anchor::BottomCenter, point(px(0.0), px(-ANCHOR_SPACE)), tip));
        }
        el
    }
}

fn plain_surface(text: SharedString, cx: &App) -> AnyElement {
    let theme = cx.theme();
    // A block, not a flex row, so long text wraps at the maximum width
    div()
        .min_h(px(PLAIN_HEIGHT))
        .max_w(px(PLAIN_MAX_WIDTH))
        .px(px(PLAIN_PADDING))
        .py(px(PLAIN_VERTICAL_PADDING))
        .rounded(px(plain::CONTAINER_SHAPE.corners().top_start))
        .bg(theme.color(plain::CONTAINER_COLOR))
        .text_color(theme.color(plain::SUPPORTING_TEXT_COLOR))
        .typeset(plain::SUPPORTING_TEXT_TYPE, &theme.typography)
        .child(text)
        .into_any_element()
}

fn rich_surface(id: &ElementId, subhead: Option<SharedString>, text: SharedString, actions: Vec<Action>, cx: &App) -> AnyElement {
    let theme = cx.theme();
    let typo = &theme.typography;
    let has_actions = !actions.is_empty();
    let mut col = div()
        .flex()
        .flex_col()
        .gap(px(RICH_TEXT_SPACE))
        .max_w(px(RICH_MAX_WIDTH))
        .pt(px(RICH_TOP))
        .pb(px(if has_actions { RICH_BOTTOM } else { RICH_TOP }))
        .px(px(RICH_SIDE))
        .rounded(px(rich::CONTAINER_SHAPE.corners().top_start))
        .bg(theme.color(rich::CONTAINER_COLOR))
        .shadow(shadows(rich::CONTAINER_ELEVATION, theme.colors.shadow));
    if let Some(s) = subhead {
        col = col.child(div().text_color(theme.color(rich::SUBHEAD_COLOR)).typeset(rich::SUBHEAD_FONT, typo).child(s));
    }
    col = col.child(div().text_color(theme.color(rich::SUPPORTING_TEXT_COLOR)).typeset(rich::SUPPORTING_TEXT_FONT, typo).child(text));
    if has_actions {
        // Text buttons sit flush with the text, their own padding overhangs into the side space
        let buttons = actions.into_iter().enumerate().map(|(i, a)| {
            let mut b =
                Button::new(child_id(id, format!("action{i}")), a.label, ButtonVariant::Text).content_color(rich::ACTION_LABEL_TEXT_COLOR);
            if let Some(f) = a.on_click {
                b = b.on_click(move |e, w, cx| f(e, w, cx));
            }
            b
        });
        let leading = button::metrics(theme.style, ButtonSize::Small).leading;
        col = col.child(div().flex().ml(px(-leading)).pt(px(RICH_TEXT_SPACE)).children(buttons));
    }
    col.into_any_element()
}
