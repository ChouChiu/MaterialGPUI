//! Refresh Indicator: pull-to-refresh container with floating M3 / M3E indicator
//!
//! Spec: <https://m3.material.io/components/loading-indicator/guidelines>
//! Flutter reference: <https://github.com/flutter/flutter/blob/3.50.3/packages/flutter/lib/src/material/refresh_indicator.dart>

mod style;

use std::rc::Rc;

use gpui::{
    AnyElement, App, DispatchPhase, ElementId, InteractiveElement, IntoElement, MouseButton, MouseMoveEvent, MouseUpEvent, ParentElement,
    RenderOnce, ScrollHandle, Styled, Window, canvas, div, px,
};

use crate::core::motion::{TimedSpec, curve, settle};
use crate::core::theme::ActiveTheme;
use crate::core::tokens::MotionKey;
use crate::features::loading_indicator::LoadingIndicator;
use crate::features::progress_indicator::CircularProgress;
use crate::shared::elevation::shadows;
use crate::shared::interaction::child_id;
use crate::shared::tween::DualTrack;

use style::*;

pub type RefreshHandler = Rc<dyn Fn(&mut Window, &mut App)>;

#[derive(Default)]
struct PullState {
    pull: DualTrack,
    start_y: Option<f32>,
    dragging: bool,
}

/// Damped pull distance from raw pointer downward drag in dp (matches Flutter rubber-band feel)
pub fn damped_pull(raw_dy: f32) -> f32 {
    if raw_dy <= 0.0 {
        return 0.0;
    }
    MAX_PULL * (1.0 - (-raw_dy / MAX_PULL).exp())
}

/// Wraps a scrollable region to support downward pull-to-refresh and programmatic `refreshing` display
#[derive(IntoElement)]
pub struct RefreshIndicator {
    id: ElementId,
    refreshing: bool,
    scroll_handle: Option<ScrollHandle>,
    on_refresh: Option<RefreshHandler>,
    child: Option<AnyElement>,
}

impl RefreshIndicator {
    pub fn new(id: impl Into<ElementId>, refreshing: bool, child: impl IntoElement) -> Self {
        Self { id: id.into(), refreshing, scroll_handle: None, on_refresh: None, child: Some(child.into_any_element()) }
    }

    /// Only allow pulling when the attached scroll container is at the top (`offset.y >= -1 dp`)
    pub fn scroll_handle(mut self, handle: ScrollHandle) -> Self {
        self.scroll_handle = Some(handle);
        self
    }

    pub fn on_refresh(mut self, f: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_refresh = Some(Rc::new(f));
        self
    }
}

impl RenderOnce for RefreshIndicator {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme().clone();
        let style = theme.style;
        let state = window.use_keyed_state(child_id(&self.id, "pull"), cx, |_, _| PullState::default());
        let spec = TimedSpec::symmetric(SETTLE_MS, curve::FAST_OUT_SLOW_IN);
        let target = if self.refreshing { TRIGGER_PULL } else { 0.0 };
        let (pull, tracking, moving) = state.update(cx, |s, cx| {
            let m = s.start_y.is_none() && s.pull.advance(style, target, MotionKey::DefaultSpatial, settle::PIXELS, spec, cx);
            (s.pull.value().max(0.0), s.start_y.is_some(), m)
        });
        if moving {
            window.request_animation_frame();
        }

        let start = state.clone();
        let handle = self.scroll_handle;
        let refreshing = self.refreshing;
        let mut root = div().id(self.id.clone()).relative().size_full().min_h_0().overflow_hidden().children(self.child);
        if self.on_refresh.is_some() && !refreshing {
            root = root.capture_any_mouse_down(move |e, window, cx| {
                if e.button != MouseButton::Left {
                    return;
                }
                let at_top = handle.as_ref().is_none_or(|h| f32::from(h.offset().y) >= -1.0);
                if !at_top {
                    return;
                }
                let y = f32::from(e.position.y);
                start.update(cx, |s, _| {
                    s.start_y = Some(y);
                    s.dragging = false;
                });
                window.refresh();
            });
        }

        let progress = (pull / TRIGGER_PULL).clamp(0.0, 1.0);
        if progress > 0.01 || self.refreshing {
            let top = REST_TOP + (ACTIVE_TOP - REST_TOP) * progress + (pull - TRIGGER_PULL).max(0.0) * 0.35;
            let indicator: AnyElement = if style.is_expressive() {
                let mut loading = LoadingIndicator::new(child_id(&self.id, "loading"))
                    .contained(true)
                    .accessible_label(if self.refreshing { "Refreshing" } else { "Pull to refresh" });
                if !self.refreshing {
                    loading = loading.progress(progress);
                }
                div()
                    .rounded_full()
                    .shadow(shadows(ELEVATION, theme.colors.shadow))
                    .opacity(progress.min(1.0))
                    .child(loading)
                    .into_any_element()
            } else {
                let mut spinner = CircularProgress::new(child_id(&self.id, if self.refreshing { "spinner" } else { "pull-ring" }))
                    .size(SPINNER_SIZE)
                    .accessible_label(if self.refreshing { "Refreshing" } else { "Pull to refresh" });
                if !self.refreshing {
                    spinner = spinner.value(progress * 0.85);
                }
                div()
                    .flex()
                    .items_center()
                    .justify_center()
                    .size(px(INDICATOR_SIZE))
                    .rounded_full()
                    .bg(theme.color(CONTAINER_COLOR))
                    .shadow(shadows(ELEVATION, theme.colors.shadow))
                    .opacity(progress.min(1.0))
                    .child(spinner)
                    .into_any_element()
            };
            root = root.child(div().absolute().left_0().right_0().top(px(top)).flex().justify_center().child(indicator));
        }

        if tracking {
            let (mv, up, on_refresh) = (state.clone(), state.clone(), self.on_refresh);
            root = root.child(
                canvas(
                    |_, _, _| {},
                    move |_, _, window, _| {
                        let mv = mv.clone();
                        window.on_mouse_event(move |e: &MouseMoveEvent, phase, window, cx| {
                            if phase != DispatchPhase::Bubble {
                                return;
                            }
                            let y = f32::from(e.position.y);
                            let moved = mv.update(cx, |s, cx| {
                                if let Some(sy) = s.start_y {
                                    let dy = y - sy;
                                    if dy > DRAG_SLOP {
                                        s.dragging = true;
                                    }
                                    if s.dragging {
                                        s.pull.snap(damped_pull(dy));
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
                        let (up, on_refresh) = (up.clone(), on_refresh.clone());
                        window.on_mouse_event(move |e: &MouseUpEvent, phase, window, cx| {
                            if phase != DispatchPhase::Capture || e.button != MouseButton::Left {
                                return;
                            }
                            let (was_dragging, trigger) = up.update(cx, |s, cx| {
                                s.start_y = None;
                                let drag = s.dragging;
                                let fire = drag && s.pull.value() >= TRIGGER_PULL;
                                s.dragging = false;
                                cx.notify();
                                (drag, fire)
                            });
                            if was_dragging {
                                window.refresh();
                            }
                            if trigger && let Some(f) = &on_refresh {
                                f(window, cx);
                            }
                        });
                    },
                )
                .absolute()
                .size_0(),
            );
        }
        root
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn damped_pull_is_monotonic_and_bounded() {
        assert_eq!(damped_pull(-10.0), 0.0);
        assert_eq!(damped_pull(0.0), 0.0);
        let a = damped_pull(40.0);
        let b = damped_pull(120.0);
        assert!(a > 0.0 && b > a && b < MAX_PULL);
    }
}
