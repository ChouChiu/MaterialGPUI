//! Swipe-to-reveal list item consuming official `reveal_list` tokens (Flutter `Dismissible` parity)
//!
//! Spec: <https://m3.material.io/components/lists/specs>
//! Flutter reference: <https://github.com/flutter/flutter/blob/3.50.3/packages/flutter/lib/src/widgets/dismissible.dart>

use std::rc::Rc;

use gpui::{
    AnyElement, App, ClickEvent, DispatchPhase, ElementId, InteractiveElement, IntoElement, MouseButton, MouseMoveEvent, MouseUpEvent,
    ParentElement, RenderOnce, SharedString, StatefulInteractiveElement, Styled, Window, canvas, div, px,
};

use super::style::*;
use crate::core::motion::{TimedSpec, curve, settle};
use crate::core::theme::ActiveTheme;
use crate::core::tokens::{ColorRole, MotionKey};
use crate::shared::icon::{Icon, IconName};
use crate::shared::interaction::{ClickHandler, Surface, child_id, interactive, round};
use crate::shared::tween::DualTrack;

/// One trailing action button revealed behind a [`RevealListItem`]
pub struct RevealAction {
    id: ElementId,
    icon: IconName,
    label: SharedString,
    primary: bool,
    on_click: ClickHandler,
}

impl RevealAction {
    pub fn new(
        id: impl Into<ElementId>,
        icon: impl Into<IconName>,
        label: impl Into<SharedString>,
        on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        Self { id: id.into(), icon: icon.into(), label: label.into(), primary: false, on_click: Rc::new(on_click) }
    }

    /// Emphasized primary action using `reveal_list::ITEM_ACTION_ICON_BUTTON_CONTAINER_COLOR`
    pub fn primary(mut self, primary: bool) -> Self {
        self.primary = primary;
        self
    }
}

#[derive(Default)]
struct RevealState {
    offset: DualTrack,
    open: bool,
    start_x: Option<f32>,
    start_offset: f32,
    dragging: bool,
    swallow_click: bool,
}

/// Wraps any list item content with horizontal drag-to-reveal trailing actions
#[derive(IntoElement)]
pub struct RevealListItem {
    id: ElementId,
    segmented: bool,
    actions: Vec<RevealAction>,
    child: Option<AnyElement>,
}

impl RevealListItem {
    pub fn new(id: impl Into<ElementId>, child: impl IntoElement) -> Self {
        Self { id: id.into(), segmented: false, actions: Vec::new(), child: Some(child.into_any_element()) }
    }

    pub fn segmented(mut self, segmented: bool) -> Self {
        self.segmented = segmented;
        self
    }

    pub fn action(mut self, action: RevealAction) -> Self {
        self.actions.push(action);
        self
    }
}

impl RenderOnce for RevealListItem {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme().clone();
        let style = theme.style;
        let rc = reveal_colors(&theme);
        let n_actions = self.actions.len();
        let tray_width = if n_actions == 0 {
            0.0
        } else {
            n_actions as f32 * REVEAL_ACTION_SIZE + (n_actions.saturating_sub(1)) as f32 * REVEAL_ACTION_GAP + 2.0 * REVEAL_ACTION_PADDING
        };

        let state = window.use_keyed_state(child_id(&self.id, "reveal"), cx, |_, _| RevealState::default());
        let spec = TimedSpec::symmetric(REVEAL_TIMED_MS, curve::FAST_OUT_SLOW_IN);
        let (offset, tracking, dragging, swallow_click, moving) = state.update(cx, |s, cx| {
            let target = if s.open { tray_width } else { 0.0 };
            let m = s.start_x.is_none() && s.offset.advance(style, target, MotionKey::FastSpatial, settle::PIXELS, spec, cx);
            (s.offset.value().clamp(0.0, tray_width * 1.4), s.start_x.is_some(), s.dragging, s.swallow_click, m)
        });
        if moving {
            window.request_animation_frame();
        }

        let shape = if self.segmented { rc.segmented_shape } else { rc.container_shape };
        let corners = if style.is_expressive() || self.segmented { shape.corners() } else { crate::core::tokens::Corners::all(0.0) };

        let primary_cb = self.actions.iter().find(|a| a.primary).or_else(|| self.actions.first()).map(|a| a.on_click.clone());

        let mut tray = div()
            .absolute()
            .top_0()
            .bottom_0()
            .right_0()
            .flex()
            .items_center()
            .gap(px(REVEAL_ACTION_GAP))
            .px(px(REVEAL_ACTION_PADDING))
            .opacity((offset / tray_width.max(1.0)).clamp(0.0, 1.0));
        for action in self.actions {
            let (bg, fg, btn_shape) = if action.primary {
                (rc.primary_bg, rc.primary_fg, rc.primary_shape)
            } else {
                (rc.secondary_bg, rc.secondary_fg, rc.secondary_shape)
            };
            let st_close = state.clone();
            let cb = action.on_click;
            let btn = div()
                .id(action.id.clone())
                .role(gpui::Role::Button)
                .aria_label(action.label)
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .size(px(REVEAL_ACTION_SIZE))
                .bg(bg)
                .cursor_pointer()
                .child(Icon::new(action.icon).size(REVEAL_ACTION_ICON_SIZE).color(fg))
                .on_click(move |e, w, cx| {
                    st_close.update(cx, |s, cx| {
                        s.open = false;
                        cx.notify();
                    });
                    w.refresh();
                    cb(e, w, cx);
                });
            let surface = Surface {
                style,
                layer: fg,
                corners: btn_shape.corners(),
                pressed: None,
                height: REVEAL_ACTION_SIZE,
                disabled: offset < REVEAL_ACTION_SIZE * 0.5,
                focus_ring: Some(theme.color(ColorRole::Secondary)),
                elevation: None,
                outline: None,
            };
            tray = tray.child(interactive(btn, action.id, surface, window, cx));
        }

        let start = state.clone();
        let mut fg_wrap = div().id(child_id(&self.id, "fg")).relative().w_full().left(px(-offset)).children(self.child);
        if dragging || swallow_click {
            // Absorb pointer release over the dragged foreground so child `on_click` handlers do not fire
            let swallow = state.clone();
            fg_wrap =
                fg_wrap.child(div().id(child_id(&self.id, "drag-shield")).absolute().inset_0().occlude().on_click(move |_, _, cx| {
                    swallow.update(cx, |s, _| s.swallow_click = false);
                    cx.stop_propagation();
                }));
        }
        if tray_width > 0.0 {
            fg_wrap = fg_wrap.capture_any_mouse_down(move |e, window, cx| {
                if e.button != MouseButton::Left {
                    return;
                }
                let x = f32::from(e.position.x);
                start.update(cx, |s, _| {
                    s.start_x = Some(x);
                    s.start_offset = s.offset.value();
                    s.dragging = false;
                    s.swallow_click = false;
                });
                window.refresh();
            });
        }

        let mut outer = div().id(self.id.clone()).relative().w_full().overflow_hidden().bg(rc.container);
        if tray_width > 0.0 {
            let key_st = state.clone();
            outer = outer.on_key_down(move |e, window, cx| {
                if e.keystroke.modifiers.modified() {
                    return;
                }
                let want = match e.keystroke.key.as_str() {
                    "left" => Some(true),
                    "right" | "escape" if key_st.read(cx).open => Some(false),
                    _ => None,
                };
                if let Some(open) = want {
                    key_st.update(cx, |s, cx| {
                        s.open = open;
                        cx.notify();
                    });
                    window.refresh();
                    cx.stop_propagation();
                }
            });
        }
        if offset > 0.5 || tracking {
            outer = outer.child(tray);
        }
        outer = outer.child(fg_wrap);
        if tracking {
            let (mv, up) = (state.clone(), state.clone());
            outer = outer.child(
                canvas(
                    |_, _, _| {},
                    move |_, _, window, _| {
                        let mv = mv.clone();
                        window.on_mouse_event(move |e: &MouseMoveEvent, phase, window, cx| {
                            if phase != DispatchPhase::Bubble {
                                return;
                            }
                            let x = f32::from(e.position.x);
                            let moved = mv.update(cx, |s, cx| {
                                if let Some(sx) = s.start_x {
                                    let dx = sx - x;
                                    if dx.abs() > REVEAL_DRAG_SLOP {
                                        s.dragging = true;
                                    }
                                    if s.dragging {
                                        let next = (s.start_offset + dx).clamp(0.0, tray_width * 1.4);
                                        s.offset.snap(next);
                                        cx.notify();
                                        return true;
                                    }
                                }
                                false
                            });
                            if moved {
                                window.refresh();
                            }
                        });
                        let (up, primary_cb) = (up.clone(), primary_cb.clone());
                        window.on_mouse_event(move |e: &MouseUpEvent, phase, window, cx| {
                            if phase != DispatchPhase::Capture || e.button != MouseButton::Left {
                                return;
                            }
                            let (was_dragging, trigger_primary) = up.update(cx, |s, cx| {
                                s.start_x = None;
                                if !s.dragging {
                                    return (false, false);
                                }
                                s.dragging = false;
                                s.swallow_click = true;
                                let cur = s.offset.value();
                                if cur >= tray_width * (1.0 + REVEAL_FULL_SWIPE_FRACTION * 0.5) {
                                    s.open = false;
                                    cx.notify();
                                    return (true, true);
                                }
                                s.open = cur >= tray_width * REVEAL_OPEN_FRACTION;
                                cx.notify();
                                (true, false)
                            });
                            if was_dragging {
                                window.refresh();
                            }
                            if trigger_primary && let Some(f) = &primary_cb {
                                f(&ClickEvent::default(), window, cx);
                            }
                        });
                    },
                )
                .absolute()
                .size_0(),
            );
        }
        round(outer, corners)
    }
}
