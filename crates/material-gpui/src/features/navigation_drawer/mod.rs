//! Navigation drawer: standard and modal
//!
//! Spec: <https://m3.material.io/components/navigation-drawer/specs>
//!
//! A 360 dp column of 56 dp destinations with 12 dp side padding, each a fully rounded 336 dp
//! indicator holding the icon 16 dp in, the label 12 dp after it and an optional trailing badge
//! label, grouped under title small headlines and dividers. A standard drawer sits on the
//! surface beside the content; a modal drawer slides in over a scrim on a low surface container
//! with large end corners and closes on a click on the scrim. M3 Expressive recommends the
//! expanded navigation rail instead, but the drawer stays available in both styles

mod style;

use std::rc::Rc;
use std::time::Instant;

use gpui::{
    AnyElement, App, ClickEvent, DispatchPhase, ElementId, InteractiveElement, IntoElement, MouseButton, MouseMoveEvent, MouseUpEvent,
    ParentElement, RenderOnce, SharedString, StatefulInteractiveElement, Styled, Window, canvas, div, px,
};

use crate::core::motion::{TimedSpec, curve, settle};
use crate::core::theme::ActiveTheme;
use crate::core::tokens::{ColorRole, MotionKey, navigation_drawer as tk, scrim};
use crate::features::divider::Divider;
use crate::features::navigation_bar::{Destination, SelectHandler, destination_icon};
use crate::shared::elevation::shadows;
use crate::shared::interaction::{ClickHandler, Surface, child_id, interactive, use_state};
use crate::shared::overlay;
use crate::shared::presence::style_presence;
use crate::shared::text::Typeset;
use crate::shared::tween::DualTrack;

pub use style::*;

#[derive(Default)]
struct DrawerDrag {
    offset: DualTrack,
    start_x: Option<f32>,
    last_sample: Option<(Instant, f32)>,
    velocity: f32,
    dragging: bool,
    away: bool,
    /// A drag just ended; the click GPUI sends for that release must not select a destination
    swallow_click: bool,
}

enum Entry {
    Item(Destination, Option<SharedString>),
    Headline(SharedString),
    Divider,
}

#[derive(IntoElement)]
pub struct NavigationDrawer {
    id: ElementId,
    entries: Vec<Entry>,
    selected: usize,
    modal: Option<bool>,
    on_select: Option<SelectHandler>,
    on_dismiss: Option<ClickHandler>,
}

impl NavigationDrawer {
    pub fn standard(id: impl Into<ElementId>, selected: usize) -> Self {
        Self { id: id.into(), entries: Vec::new(), selected, modal: None, on_select: None, on_dismiss: None }
    }

    /// A drawer over a scrim, shown while `open`
    pub fn modal(id: impl Into<ElementId>, selected: usize, open: bool) -> Self {
        Self { modal: Some(open), ..Self::standard(id, selected) }
    }

    /// A destination, with an optional trailing label such as an unread count
    pub fn destination(mut self, d: Destination, trailing: Option<SharedString>) -> Self {
        self.entries.push(Entry::Item(d, trailing));
        self
    }

    pub fn headline(mut self, text: impl Into<SharedString>) -> Self {
        self.entries.push(Entry::Headline(text.into()));
        self
    }

    pub fn divider(mut self) -> Self {
        self.entries.push(Entry::Divider);
        self
    }

    /// Called with the index among destinations, headlines and dividers not counted
    pub fn on_select(mut self, f: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_select = Some(Rc::new(f));
        self
    }

    /// Called on a click on the scrim of a modal drawer
    pub fn on_dismiss(mut self, f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_dismiss = Some(Rc::new(f));
        self
    }

    fn sheet(self, modal: bool, drag: Option<gpui::Entity<DrawerDrag>>, window: &mut Window, cx: &mut App) -> gpui::Stateful<gpui::Div> {
        let theme = cx.theme().clone();
        let style = theme.style;
        let typo = &theme.typography;
        let ring = theme.color(ColorRole::Secondary);
        let mut col = div()
            .id(child_id(&self.id, "sheet"))
            .role(if modal { gpui::Role::Dialog } else { gpui::Role::Navigation })
            .flex()
            .flex_col()
            .flex_none()
            .w(px(tk::CONTAINER_WIDTH))
            .h_full()
            .overflow_y_scroll()
            .px(px(SIDE_PADDING))
            .py(px(SIDE_PADDING))
            .bg(theme.color(if modal { tk::MODAL_CONTAINER_COLOR } else { tk::STANDARD_CONTAINER_COLOR }));
        if modal {
            let c = tk::CONTAINER_SHAPE.corners();
            col = col
                .rounded_tr(px(c.top_end))
                .rounded_br(px(c.bottom_end))
                .shadow(shadows(tk::MODAL_CONTAINER_ELEVATION, theme.colors.shadow))
                .occlude();
        }
        let item_count = self.entries.iter().filter(|e| matches!(e, Entry::Item(..))).count();
        let handles: Rc<[gpui::FocusHandle]> =
            (0..item_count).map(|i| use_state(&child_id(&self.id, i.to_string()), window, cx).read(cx).focus.clone()).collect();
        let mut index = 0;
        for e in self.entries {
            match e {
                Entry::Headline(t) => {
                    col = col.child(
                        div()
                            .flex()
                            .flex_none()
                            .items_center()
                            .h(px(HEADLINE_HEIGHT))
                            .pl(px(HEADLINE_START))
                            .text_color(theme.color(tk::HEADLINE_COLOR))
                            .typeset(tk::HEADLINE_FONT, typo)
                            .child(t),
                    )
                }
                Entry::Divider => {
                    col = col.child(div().flex_none().px(px(ITEM_START)).py(px(DIVIDER_VERTICAL_SPACE)).child(Divider::horizontal()))
                }
                Entry::Item(d, trailing) => {
                    let i = index;
                    index += 1;
                    let active = i == self.selected;
                    let c = |r| theme.color(r);
                    let icon_color = c(if active { tk::ACTIVE_ICON_COLOR } else { tk::INACTIVE_ICON_COLOR });
                    let label_color = c(if active { tk::ACTIVE_LABEL_TEXT_COLOR } else { tk::INACTIVE_LABEL_TEXT_COLOR });
                    let id = child_id(&self.id, i.to_string());
                    let mut row = div()
                        .id(id.clone())
                        .role(gpui::Role::Button)
                        .aria_label(d.label.clone())
                        .aria_selected(active)
                        .flex()
                        .flex_none()
                        .items_center()
                        .w_full()
                        .h(px(tk::ACTIVE_INDICATOR_HEIGHT))
                        .pl(px(ITEM_START))
                        .pr(px(ITEM_END))
                        .gap(px(ICON_LABEL_SPACE))
                        .bg(if active { c(tk::ACTIVE_INDICATOR_COLOR) } else { gpui::transparent_black() })
                        .child(destination_icon(&d, active, icon_color))
                        .child(
                            div().flex_1().min_w_0().text_color(label_color).typeset(tk::LABEL_TEXT_FONT, typo).truncate().child(d.label),
                        );
                    if let Some(t) = trailing {
                        row = row.child(
                            div().flex_none().text_color(c(tk::LARGE_BADGE_LABEL_COLOR)).typeset(tk::LARGE_BADGE_LABEL_FONT, typo).child(t),
                        );
                    }
                    if let Some(f) = self.on_select.clone() {
                        let handles = handles.clone();
                        let drag = drag.clone();
                        row = row
                            .cursor_pointer()
                            .on_click(move |_, w, cx| {
                                if let Some(d) = &drag
                                    && d.update(cx, |d, _| std::mem::take(&mut d.swallow_click))
                                {
                                    return;
                                }
                                f(i, w, cx);
                            })
                            .on_key_down(move |e, w, cx| {
                                if e.keystroke.modifiers.modified() || handles.len() <= 1 {
                                    return;
                                }
                                let next = match e.keystroke.key.as_str() {
                                    "up" => (i + handles.len() - 1) % handles.len(),
                                    "down" => (i + 1) % handles.len(),
                                    "home" => 0,
                                    "end" => handles.len() - 1,
                                    _ => return,
                                };
                                w.focus(&handles[next], cx);
                                cx.stop_propagation();
                            });
                    }
                    let surface = Surface {
                        style,
                        layer: label_color,
                        corners: tk::ACTIVE_INDICATOR_SHAPE.corners(),
                        pressed: None,
                        height: tk::ACTIVE_INDICATOR_HEIGHT,
                        disabled: false,
                        focus_ring: Some(ring),
                        elevation: None,
                        outline: None,
                    };
                    col = col.child(interactive(row, id, surface, window, cx));
                }
            }
        }
        col
    }
}

impl RenderOnce for NavigationDrawer {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let Some(open) = self.modal else { return self.sheet(false, None, window, cx).into_any_element() };
        let drag = window.use_keyed_state(child_id(&self.id, "drag"), cx, |_, _| DrawerDrag::default());
        let timed = TimedSpec::symmetric(SETTLE_MS, curve::FAST_OUT_SLOW_IN);
        let progress = style_presence(&self.id, open, MotionKey::DefaultSpatial, timed, window, cx);
        let focus = overlay::trap_focus(&self.id, progress.is_some(), window, cx);
        let Some(p) = progress else {
            drag.update(cx, |d, _| *d = DrawerDrag::default());
            return div().into_any_element();
        };
        let id = self.id.clone();
        let dismiss = self.on_dismiss.clone().filter(|_| open);
        let width = tk::CONTAINER_WIDTH;
        let style = cx.theme().style;
        let (drag_offset, tracking, moving) = drag.update(cx, |d, cx| {
            let moving =
                d.start_x.is_none() && !d.away && d.offset.advance(style, 0.0, MotionKey::DefaultSpatial, settle::PIXELS, timed, cx);
            (d.offset.value().max(0.0), d.start_x.is_some(), moving)
        });
        if moving {
            window.request_animation_frame();
        }
        let drag_fade = (1.0 - drag_offset / width).clamp(0.0, 1.0);
        let scrim_color = cx.theme().color(scrim::CONTAINER_COLOR).opacity(scrim::CONTAINER_OPACITY * p.clamp(0.0, 1.0) * drag_fade);
        let mut sheet_el = self.sheet(true, Some(drag.clone()), window, cx);
        if open {
            let start = drag.clone();
            sheet_el = sheet_el.capture_any_mouse_down(move |e, _, cx| {
                if e.button != MouseButton::Left {
                    return;
                }
                let now = cx.background_executor().now();
                let x = f32::from(e.position.x);
                start.update(cx, |d, _| {
                    d.start_x = Some(x);
                    d.last_sample = Some((now, x));
                    d.velocity = 0.0;
                    d.dragging = false;
                    d.away = false;
                    d.swallow_click = false;
                });
            });
        }
        let sheet = overlay::focus_scope(sheet_el, &focus, dismiss.clone());
        let shift = width * (1.0 - p.min(1.0)) + drag_offset;
        let mut sheet = div().absolute().top_0().bottom_0().left(px(-shift)).child(sheet);
        if tracking {
            let (mv, up, dismiss) = (drag.clone(), drag.clone(), dismiss.clone());
            sheet = sheet.child(
                canvas(
                    |_, _, _| {},
                    move |_, _, window, _| {
                        let mv = mv.clone();
                        window.on_mouse_event(move |e: &MouseMoveEvent, phase, _, cx| {
                            if phase != DispatchPhase::Bubble {
                                return;
                            }
                            let now = cx.background_executor().now();
                            let x = f32::from(e.position.x);
                            mv.update(cx, |d, cx| {
                                if let Some(start_x) = d.start_x {
                                    let delta = start_x - x;
                                    if delta > DRAG_SLOP {
                                        d.dragging = true;
                                    }
                                    if d.dragging {
                                        if let Some((prev_t, prev_x)) = d.last_sample {
                                            let dt = now.saturating_duration_since(prev_t).as_secs_f32();
                                            if dt > 1e-4 {
                                                d.velocity = (prev_x - x) / dt;
                                            }
                                        }
                                        d.last_sample = Some((now, x));
                                        d.offset.snap(delta.clamp(0.0, width));
                                        cx.notify();
                                    }
                                }
                            });
                        });
                        let (up, dismiss) = (up.clone(), dismiss.clone());
                        window.on_mouse_event(move |e: &MouseUpEvent, phase, window, cx| {
                            if phase != DispatchPhase::Capture || e.button != MouseButton::Left {
                                return;
                            }
                            let away = up.update(cx, |d, cx| {
                                d.start_x = None;
                                d.last_sample = None;
                                let was_dragging = d.dragging;
                                let away =
                                    was_dragging && (d.offset.value() > width * DISMISS_FRACTION || d.velocity >= MIN_FLING_VELOCITY);
                                d.dragging = false;
                                d.away = away;
                                if was_dragging {
                                    d.swallow_click = true;
                                }
                                cx.notify();
                                away
                            });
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
        let mut layer: Vec<AnyElement> = Vec::new();
        let mut catcher = div().id(child_id(&id, "scrim")).absolute().top_0().left_0().size_full();
        if let Some(f) = dismiss {
            catcher = catcher.on_click(move |e, w, cx| f(e, w, cx));
        }
        layer.push(catcher.into_any_element());
        layer.push(sheet.into_any_element());
        overlay::modal(child_id(&id, "layer"), Some(scrim_color), layer, window).into_any_element()
    }
}
