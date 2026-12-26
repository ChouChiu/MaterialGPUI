//! Snackbars
//!
//! Spec: <https://m3.material.io/components/snackbar/specs>
//!
//! A snackbar is an inverse surface strip with 4 dp corners and level 3 elevation, 48 dp tall
//! for one line and 68 dp for two, 344 to 672 dp wide, with body medium text 16 dp from the
//! start, an optional inverse primary text action and an optional close button. A long action
//! moves to its own line under the text. It appears 16 dp above the window's bottom edge (or an
//! offset the app gives, such as above a navigation bar), fading in and growing on the fast
//! effects spring in `M3e` or Flutter's 250 ms timed curve in `Md3`. Open snackbars support
//! horizontal swipe-to-dismiss, auto-dismiss timeouts that pause while hovered, and FIFO
//! sequencing through [`SnackbarQueue`]

mod style;

use std::collections::VecDeque;
use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui::{
    App, ClickEvent, DispatchPhase, ElementId, InteractiveElement, IntoElement, MouseButton, MouseMoveEvent, MouseUpEvent, ParentElement,
    RenderOnce, SharedString, StatefulInteractiveElement, Styled, Task, Window, canvas, deferred, div, px,
};

use crate::core::motion::{TimedSpec, curve, interval, settle};
use crate::core::theme::ActiveTheme;
use crate::core::tokens::{MotionKey, motion, snackbar as tk};
use crate::features::button::{Button, ButtonVariant};
use crate::features::icon_button::IconButton;
use crate::shared::elevation::shadows;
use crate::shared::interaction::{ClickHandler, child_id};
use crate::shared::overlay;
use crate::shared::presence::{presence, timed_presence};
use crate::shared::text::Typeset;
use crate::shared::tween::DualTrack;

pub use style::*;

#[derive(IntoElement)]
pub struct Snackbar {
    id: ElementId,
    open: bool,
    message: SharedString,
    action: Option<(SharedString, ClickHandler)>,
    long_action: bool,
    close: bool,
    timeout: Option<Duration>,
    bottom: f32,
    on_dismiss: Option<ClickHandler>,
}

impl Snackbar {
    pub fn new(id: impl Into<ElementId>, message: impl Into<SharedString>, open: bool) -> Self {
        Self {
            id: id.into(),
            open,
            message: message.into(),
            action: None,
            long_action: false,
            close: false,
            timeout: None,
            bottom: BOTTOM_MARGIN,
            on_dismiss: None,
        }
    }

    pub fn action(mut self, label: impl Into<SharedString>, f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.action = Some((label.into(), Rc::new(f)));
        self
    }

    /// Put the action on its own line under the message
    pub fn long_action(mut self, long: bool) -> Self {
        self.long_action = long;
        self
    }

    /// Show a close button, which calls [`Snackbar::on_dismiss`]
    pub fn close_button(mut self, close: bool) -> Self {
        self.close = close;
        self
    }

    /// Dismiss after this long, such as [`SHORT`] or [`LONG`]; hovering pauses the countdown
    pub fn timeout(mut self, timeout: Duration) -> Self {
        self.timeout = Some(timeout);
        self
    }

    /// Distance from the window's bottom edge
    pub fn bottom(mut self, bottom: f32) -> Self {
        self.bottom = bottom;
        self
    }

    pub fn on_dismiss(mut self, f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_dismiss = Some(Rc::new(f));
        self
    }
}

/// Sequential snackbar queue matching Flutter `ScaffoldMessenger`'s FIFO snackbar queue
#[derive(Debug, Clone)]
pub struct SnackbarQueue<T> {
    items: VecDeque<T>,
}

impl<T> Default for SnackbarQueue<T> {
    fn default() -> Self {
        Self { items: VecDeque::new() }
    }
}

impl<T> SnackbarQueue<T> {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn push(&mut self, item: T) {
        self.items.push_back(item);
    }

    pub fn current(&self) -> Option<&T> {
        self.items.front()
    }

    pub fn dismiss_current(&mut self) -> Option<T> {
        self.items.pop_front()
    }

    pub fn clear(&mut self) {
        self.items.clear();
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }
}

/// Horizontal swipe-to-dismiss state on an open snackbar
#[derive(Default)]
struct SwipeState {
    offset: DualTrack,
    start_x: Option<f32>,
    last_sample: Option<(Instant, f32)>,
    velocity: f32,
    dragging: bool,
    away: bool,
}

/// Auto-dismiss timer state with hover pause/resume
#[derive(Default)]
struct Timer {
    task: Option<Task<()>>,
    started: Option<Instant>,
    remaining: Option<Duration>,
    hovered: bool,
}

impl RenderOnce for Snackbar {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let timer = window.use_keyed_state(child_id(&self.id, "timer"), cx, |_, _| Timer::default());
        let now = cx.background_executor().now();
        match (self.open, self.timeout, self.on_dismiss.clone()) {
            (true, Some(t), Some(f)) => {
                let should_arm = timer.update(cx, |s, _| {
                    if s.hovered {
                        return None;
                    }
                    if s.task.is_some() {
                        return None;
                    }
                    let wait = *s.remaining.get_or_insert(t);
                    s.started = Some(now);
                    Some(wait)
                });
                if let Some(wait) = should_arm {
                    let task = window.spawn(cx, async move |cx| {
                        cx.background_executor().timer(wait).await;
                        cx.update(|window, cx| f(&ClickEvent::default(), window, cx)).ok();
                    });
                    timer.update(cx, |s, _| s.task = Some(task));
                }
            }
            (false, _, _) => {
                timer.update(cx, |s, _| {
                    s.task = None;
                    s.started = None;
                    s.remaining = None;
                    s.hovered = false;
                });
            }
            _ => {}
        }
        let swipe = window.use_keyed_state(child_id(&self.id, "swipe"), cx, |_, _| SwipeState::default());
        let style = cx.theme().style;
        let expressive = style.is_expressive();
        let (scale_p, fade) = if expressive {
            let Some(p) = presence(&self.id, self.open, MotionKey::FastEffects, window, cx) else {
                swipe.update(cx, |s, _| *s = SwipeState::default());
                return div().into_any_element();
            };
            let f = p.clamp(0.0, 1.0);
            (f, f)
        } else {
            // Flutter `snack_bar.dart`: 250 ms, M3 height curve easeInOutQuart, fade-in 0.4..0.6 easeInCirc, fade-out 0.72..1.0 fastOutSlowIn
            let Some(t) = timed_presence(&self.id, self.open, TRANSITION_MS, TRANSITION_MS, window, cx) else {
                swipe.update(cx, |s, _| *s = SwipeState::default());
                return div().into_any_element();
            };
            let height_p = curve::EASE_IN_OUT_QUART.apply(t.value);
            let opacity = if t.entering {
                interval(t.value, 0.4, 0.6, curve::EASE_IN_CIRC)
            } else {
                interval(t.value, 0.72, 1.0, curve::FAST_OUT_SLOW_IN)
            };
            (height_p, opacity.clamp(0.0, 1.0))
        };
        let snap_spec = TimedSpec::symmetric(motion::DURATION_SHORT4, curve::FAST_OUT_SLOW_IN);
        let (drag_x, tracking, swipe_moving) = swipe.update(cx, |s, cx| {
            let moving =
                s.start_x.is_none() && !s.away && s.offset.advance(style, 0.0, MotionKey::FastSpatial, settle::PIXELS, snap_spec, cx);
            (s.offset.value(), s.start_x.is_some(), moving)
        });
        if swipe_moving {
            window.request_animation_frame();
        }
        let swipe_fade = (1.0 - (drag_x.abs() / MIN_WIDTH).min(1.0) * 0.85).clamp(0.0, 1.0);
        let theme = cx.theme().clone();
        let typo = &theme.typography;
        let two_lines = self.long_action;
        let has_close = self.close && self.on_dismiss.is_some();
        let dismiss = self.on_dismiss.filter(|_| self.open);
        let mut bar = div()
            .id(child_id(&self.id, "bar"))
            .role(gpui::Role::Status)
            .occlude()
            .flex()
            .min_w(px(MIN_WIDTH * (0.8 + 0.2 * scale_p)))
            .max_w(px(MAX_WIDTH))
            .min_h(px(if two_lines { tk::LARGE_CONTAINER_HEIGHT } else { tk::CONTAINER_HEIGHT }))
            .pl(px(START_PADDING))
            .pr(px(if has_close { END_PADDING_WITH_CLOSE } else { END_PADDING }))
            .rounded(px(tk::CONTAINER_SHAPE.corners().top_start))
            .bg(theme.color(tk::CONTAINER_COLOR))
            .shadow(shadows(tk::CONTAINER_ELEVATION, theme.colors.shadow))
            .relative()
            .left(px(drag_x))
            .opacity(fade * swipe_fade);
        if self.open && dismiss.is_some() {
            let start = swipe.clone();
            bar = bar.capture_any_mouse_down(move |e, window, cx| {
                if e.button != MouseButton::Left {
                    return;
                }
                let now = cx.background_executor().now();
                let x = f32::from(e.position.x);
                start.update(cx, |s, _| {
                    s.start_x = Some(x);
                    s.last_sample = Some((now, x));
                    s.velocity = 0.0;
                    s.dragging = false;
                    s.away = false;
                });
                window.refresh();
            });
        }
        if self.open
            && let Some(timeout) = self.timeout
        {
            let timer_hover = timer.clone();
            bar = bar.on_hover(move |hovered, window, cx| {
                let now = cx.background_executor().now();
                timer_hover.update(cx, |s, cx| {
                    s.hovered = *hovered;
                    if *hovered {
                        if let Some(started) = s.started.take() {
                            let elapsed = now.saturating_duration_since(started);
                            let rem = s.remaining.unwrap_or(timeout).saturating_sub(elapsed);
                            s.remaining = Some(rem.max(Duration::from_millis(500)));
                        }
                        s.task = None;
                    } else {
                        cx.notify();
                    }
                });
                if !*hovered {
                    window.refresh();
                }
            });
        }
        let message = div()
            .flex_1()
            .min_w_0()
            .py(px(MESSAGE_VERTICAL_PADDING))
            .text_color(theme.color(tk::SUPPORTING_TEXT_COLOR))
            .typeset(tk::SUPPORTING_TEXT_FONT, typo)
            .child(self.message);
        let action = self.action.map(|(label, f)| {
            let mut b = Button::new(child_id(&self.id, "action"), label, ButtonVariant::Text)
                .content_color(tk::ACTION_LABEL_TEXT_COLOR)
                .disabled(!self.open);
            if self.open {
                b = b.on_click(move |e, w, cx| f(e, w, cx));
            }
            b
        });
        let close = has_close.then(|| {
            let mut b = IconButton::standard(child_id(&self.id, "close"), "close")
                .accessible_label("Dismiss")
                .content_color(tk::ICON_COLOR)
                .disabled(!self.open);
            if let Some(f) = dismiss.clone() {
                b = b.on_click(move |e, w, cx| f(e, w, cx));
            }
            b
        });
        if two_lines {
            bar = bar
                .flex_col()
                .child(message)
                .child(div().flex().justify_end().items_center().pb(px(ACTION_SPACE)).children(action).children(close));
        } else {
            bar = bar.items_center().gap(px(ACTION_SPACE)).child(message).children(action).children(close);
        }
        let viewport = window.viewport_size();
        let mut place = div()
            .relative()
            .w(viewport.width)
            .h(viewport.height)
            .child(div().absolute().left_0().right_0().bottom(px(self.bottom)).flex().justify_center().child(bar));
        if tracking {
            let (mv, up, on_dismiss) = (swipe.clone(), swipe.clone(), dismiss.clone());
            place = place.child(
                canvas(
                    |_, _, _| {},
                    move |_, _, window, _| {
                        let mv = mv.clone();
                        window.on_mouse_event(move |e: &MouseMoveEvent, phase, window, cx| {
                            if phase != DispatchPhase::Bubble {
                                return;
                            }
                            let now = cx.background_executor().now();
                            let x = f32::from(e.position.x);
                            let moved = mv.update(cx, |s, cx| {
                                if let Some(start_x) = s.start_x {
                                    let delta = x - start_x;
                                    if delta.abs() > SWIPE_SLOP {
                                        s.dragging = true;
                                    }
                                    if s.dragging {
                                        if let Some((prev_t, prev_x)) = s.last_sample {
                                            let dt = now.saturating_duration_since(prev_t).as_secs_f32();
                                            if dt > 1e-4 {
                                                s.velocity = (x - prev_x) / dt;
                                            }
                                        }
                                        s.last_sample = Some((now, x));
                                        s.offset.snap(delta);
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
                        let (up, on_dismiss) = (up.clone(), on_dismiss.clone());
                        window.on_mouse_event(move |e: &MouseUpEvent, phase, window, cx| {
                            if phase != DispatchPhase::Capture || e.button != MouseButton::Left {
                                return;
                            }
                            let away = up.update(cx, |s, cx| {
                                s.start_x = None;
                                s.last_sample = None;
                                let away = s.dragging
                                    && (s.offset.value().abs() > MIN_WIDTH * SWIPE_DISMISS_FRACTION
                                        || s.velocity.abs() >= SWIPE_MIN_FLING_VELOCITY);
                                s.dragging = false;
                                s.away = away;
                                cx.notify();
                                away
                            });
                            window.refresh();
                            if away && let Some(f) = &on_dismiss {
                                f(&ClickEvent::default(), window, cx);
                            }
                        });
                    },
                )
                .absolute()
                .size_0(),
            );
        }
        deferred(gpui::anchored().position_mode(gpui::AnchoredPositionMode::Window).position(gpui::point(px(0.0), px(0.0))).child(place))
            .priority(overlay::priority::TOOLTIP)
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn snackbar_queue_preserves_fifo_order() {
        let mut q = SnackbarQueue::new();
        assert!(q.is_empty());
        q.push("first");
        q.push("second");
        assert_eq!(q.len(), 2);
        assert_eq!(q.current(), Some(&"first"));
        assert_eq!(q.dismiss_current(), Some("first"));
        assert_eq!(q.current(), Some(&"second"));
        q.clear();
        assert!(q.is_empty());
    }
}
