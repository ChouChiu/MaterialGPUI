//! Side sheets: standard and modal
//!
//! Spec: <https://m3.material.io/components/side-sheets/specs>
//!
//! A side sheet is at most 400 dp wide with 24 dp side padding (16 dp before a back button) and
//! 12 dp between its top elements: an optional back button, a title large headline and a close
//! button. Optional actions sit at the bottom in a 72 dp row with 16 dp above and 24 dp below,
//! aligned to the start, under an optional divider. A standard sheet sits beside the content on
//! the surface with an outline variant divider at its start edge. A modal sheet slides in from
//! the end over a scrim on the low surface container with large start corners, or detached
//! 16 dp from the window edges with large corners all round. The spec publishes no token set, so
//! the roles come from its color tables

mod style;

use std::rc::Rc;
use std::time::Instant;

use gpui::{
    AnyElement, App, ClickEvent, DispatchPhase, ElementId, InteractiveElement, IntoElement, MouseButton, MouseMoveEvent, MouseUpEvent,
    ParentElement, RenderOnce, Role, SharedString, StatefulInteractiveElement, Styled, Window, canvas, div, px,
};

use crate::core::motion::{TimedSpec, curve, settle};
use crate::core::theme::ActiveTheme;
use crate::core::tokens::{MotionKey, scrim};
use crate::features::divider::Divider;
use crate::features::icon_button::IconButton;
use crate::shared::elevation::shadows;
use crate::shared::interaction::{ClickHandler, child_id};
use crate::shared::overlay;
use crate::shared::presence::style_presence;
use crate::shared::text::Typeset;
use crate::shared::tween::DualTrack;

pub use style::*;

#[derive(Default)]
struct SheetDrag {
    offset: DualTrack,
    start_x: Option<f32>,
    last_sample: Option<(Instant, f32)>,
    velocity: f32,
    dragging: bool,
    away: bool,
}

#[derive(IntoElement)]
pub struct SideSheet {
    id: ElementId,
    modal: Option<bool>,
    detached: bool,
    headline: SharedString,
    back: Option<ClickHandler>,
    on_dismiss: Option<ClickHandler>,
    content: Vec<AnyElement>,
    actions: Vec<AnyElement>,
    actions_divider: bool,
    width: f32,
}

impl SideSheet {
    pub fn standard(id: impl Into<ElementId>, headline: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            modal: None,
            detached: false,
            headline: headline.into(),
            back: None,
            on_dismiss: None,
            content: Vec::new(),
            actions: Vec::new(),
            actions_divider: true,
            width: 320.0,
        }
    }

    pub fn modal(id: impl Into<ElementId>, headline: impl Into<SharedString>, open: bool) -> Self {
        Self { modal: Some(open), ..Self::standard(id, headline) }
    }

    /// Float 16 dp from the window edges with every corner rounded, modal only
    pub fn detached(mut self, detached: bool) -> Self {
        self.detached = detached;
        self
    }

    pub fn width(mut self, width: f32) -> Self {
        self.width = width.min(MAX_WIDTH);
        self
    }

    /// Show a back button before the headline
    pub fn on_back(mut self, f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.back = Some(Rc::new(f));
        self
    }

    /// Called by the close button, a click on the scrim and Escape
    pub fn on_dismiss(mut self, f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_dismiss = Some(Rc::new(f));
        self
    }

    /// A button in the bottom action row
    pub fn action(mut self, el: impl IntoElement) -> Self {
        self.actions.push(el.into_any_element());
        self
    }

    pub fn actions_divider(mut self, divider: bool) -> Self {
        self.actions_divider = divider;
        self
    }
}

impl gpui::ParentElement for SideSheet {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.content.extend(elements);
    }
}

impl RenderOnce for SideSheet {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme().clone();
        let typo = &theme.typography;
        let modal = self.modal;
        let mut header = div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(TOP_SPACE))
            .h(px(HEADER_HEIGHT))
            .pl(px(if self.back.is_some() { ICON_SIDE_PADDING } else { SIDE_PADDING }))
            .pr(px(ICON_SIDE_PADDING));
        let label = self.headline.clone();
        if let Some(f) = self.back {
            header = header.child(
                IconButton::standard(child_id(&self.id, "back"), "arrow_back")
                    .accessible_label("Back")
                    .content_color(ICON_COLOR)
                    .on_click(move |e, w, cx| f(e, w, cx)),
            );
        }
        header = header.child(
            div().flex_1().min_w_0().text_color(theme.color(HEADLINE_COLOR)).typeset(HEADLINE_FONT, typo).truncate().child(self.headline),
        );
        if let Some(f) = self.on_dismiss.clone() {
            header = header.child(
                IconButton::standard(child_id(&self.id, "close"), "close")
                    .accessible_label("Close")
                    .content_color(ICON_COLOR)
                    .on_click(move |e, w, cx| f(e, w, cx)),
            );
        }
        let mut sheet = div()
            .id(child_id(&self.id, "sheet"))
            .role(Role::Dialog)
            .aria_label(label)
            .flex()
            .flex_col()
            .flex_none()
            .w(px(self.width))
            .h_full()
            .bg(theme.color(if modal.is_some() { MODAL_CONTAINER } else { STANDARD_CONTAINER }))
            .child(header)
            .child(
                div().flex_1().min_h_0().child(
                    crate::shared::scroll::SmoothScroll::vertical(child_id(&self.id, "body"))
                        .child(div().px(px(SIDE_PADDING)).children(self.content)),
                ),
            );
        if !self.actions.is_empty() {
            if self.actions_divider {
                sheet = sheet.child(Divider::horizontal());
            }
            sheet = sheet.child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap(px(ACTION_SPACE))
                    .h(px(ACTIONS_HEIGHT))
                    .pt(px(ACTIONS_TOP))
                    .pb(px(ACTIONS_BOTTOM))
                    .px(px(SIDE_PADDING))
                    .children(self.actions),
            );
        }
        let Some(open) = modal else {
            return div()
                .flex()
                .h_full()
                .child(div().w(px(DIVIDER_THICKNESS)).h_full().bg(theme.color(DIVIDER_COLOR)))
                .child(sheet)
                .into_any_element();
        };
        let drag = window.use_keyed_state(child_id(&self.id, "drag"), cx, |_, _| SheetDrag::default());
        let timed = TimedSpec::asymmetric(ENTER_MS, EXIT_MS, curve::LEGACY_DECELERATE, curve::LEGACY_ACCELERATE);
        let progress = style_presence(&self.id, open, MotionKey::DefaultSpatial, timed, window, cx);
        let focus = overlay::trap_focus(&self.id, progress.is_some(), window, cx);
        let Some(p) = progress else {
            drag.update(cx, |d, _| *d = SheetDrag::default());
            return div().into_any_element();
        };
        let r = MODAL_SHAPE.corners().top_start;
        let dismiss = self.on_dismiss.filter(|_| open);
        let margin = if self.detached { DETACHED_MARGIN } else { 0.0 };
        let hidden = self.width + margin;
        let snap_spec = TimedSpec::symmetric(EXIT_MS, curve::LEGACY_DECELERATE);
        let (drag_offset, tracking, moving) = drag.update(cx, |d, cx| {
            let moving = d.start_x.is_none()
                && !d.away
                && d.offset.advance(theme.style, 0.0, MotionKey::DefaultSpatial, settle::PIXELS, snap_spec, cx);
            (d.offset.value().max(0.0), d.start_x.is_some(), moving)
        });
        if moving {
            window.request_animation_frame();
        }
        if open {
            let start = drag.clone();
            sheet = sheet.capture_any_mouse_down(move |e, window, cx| {
                if e.button != MouseButton::Left {
                    return;
                }
                let now = cx.background_executor().now();
                let x = f32::from(e.position.x);
                start.update(cx, |d, cx| {
                    d.start_x = Some(x);
                    d.last_sample = Some((now, x));
                    d.velocity = 0.0;
                    d.dragging = false;
                    d.away = false;
                    cx.notify();
                });
                window.refresh();
            });
        }
        sheet = overlay::focus_scope(sheet.occlude().shadow(shadows(MODAL_ELEVATION, theme.colors.shadow)), &focus, dismiss.clone());
        sheet = if self.detached { sheet.rounded(px(r)) } else { sheet.rounded_tl(px(r)).rounded_bl(px(r)) };
        let mut place =
            div().absolute().top(px(margin)).bottom(px(margin)).right(px(margin - hidden * (1.0 - p.min(1.0)) - drag_offset)).child(sheet);
        if tracking {
            let (mv, up, dismiss) = (drag.clone(), drag.clone(), dismiss.clone());
            let width = self.width;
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
                            let moved = mv.update(cx, |d, cx| {
                                if let Some(start_x) = d.start_x {
                                    let delta = x - start_x;
                                    if delta > DRAG_SLOP {
                                        d.dragging = true;
                                    }
                                    if d.dragging {
                                        if let Some((prev_t, prev_x)) = d.last_sample {
                                            let dt = now.saturating_duration_since(prev_t).as_secs_f32();
                                            if dt > 1e-4 {
                                                d.velocity = (x - prev_x) / dt;
                                            }
                                        }
                                        d.last_sample = Some((now, x));
                                        d.offset.snap(delta.clamp(0.0, hidden));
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
                        let (up, dismiss) = (up.clone(), dismiss.clone());
                        window.on_mouse_event(move |e: &MouseUpEvent, phase, window, cx| {
                            if phase != DispatchPhase::Capture || e.button != MouseButton::Left {
                                return;
                            }
                            let away = up.update(cx, |d, cx| {
                                d.start_x = None;
                                d.last_sample = None;
                                let away = d.dragging && (d.offset.value() > width * DISMISS_FRACTION || d.velocity >= MIN_FLING_VELOCITY);
                                d.dragging = false;
                                d.away = away;
                                cx.notify();
                                away
                            });
                            window.refresh();
                            if away && let Some(f) = &dismiss {
                                f(&ClickEvent::default(), window, cx);
                            }
                        });
                    },
                )
                .absolute()
                .size_0(),
            );
        }
        let mut catcher = div().id(child_id(&self.id, "scrim")).absolute().top_0().left_0().size_full();
        if let Some(f) = dismiss {
            catcher = catcher.on_click(move |e, w, cx| f(e, w, cx));
        }
        let drag_fade = if hidden > 0.0 { (1.0 - drag_offset / hidden).clamp(0.0, 1.0) } else { 1.0 };
        let scrim_color = theme.color(scrim::CONTAINER_COLOR).opacity(scrim::CONTAINER_OPACITY * p.clamp(0.0, 1.0) * drag_fade);
        overlay::modal(child_id(&self.id, "layer"), Some(scrim_color), [catcher.into_any_element(), place.into_any_element()], window)
            .into_any_element()
    }
}
