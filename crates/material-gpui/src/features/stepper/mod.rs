//! Stepper: vertical and horizontal multi-step flow with animated body reveal
//!
//! Extended component originating from MD1/MD2 and Flutter Material (no official M3 component spec
//! page); color roles and motion follow the active theme.
//! Flutter reference: <https://github.com/flutter/flutter/blob/3.50.3/packages/flutter/lib/src/material/stepper.dart>

mod style;

use std::rc::Rc;

use gpui::{
    AnyElement, App, ClickEvent, ElementId, InteractiveElement, IntoElement, ParentElement, RenderOnce, SharedString,
    StatefulInteractiveElement, Styled, Window, div, px,
};

use crate::core::motion::{TimedSpec, curve, settle};
use crate::core::theme::ActiveTheme;
use crate::core::tokens::{ColorRole, Corners, MotionKey, TypeRole};
use crate::features::button::Button;
use crate::shared::icon::Icon;
use crate::shared::interaction::{ClickHandler, Surface, a11y_disabled, child_id, interactive};
use crate::shared::overlay;
use crate::shared::text::Typeset;
use crate::shared::tween::DualTrack;

use style::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum StepperOrientation {
    #[default]
    Vertical,
    Horizontal,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum StepState {
    #[default]
    Indexed,
    Editing,
    Complete,
    Error,
    Disabled,
}

pub type StepTapHandler = Rc<dyn Fn(usize, &mut Window, &mut App)>;

/// One step inside a [`Stepper`]
pub struct Step {
    pub title: SharedString,
    pub subtitle: Option<SharedString>,
    pub state: StepState,
    pub content: Option<AnyElement>,
}

impl Step {
    pub fn new(title: impl Into<SharedString>) -> Self {
        Self { title: title.into(), subtitle: None, state: StepState::Indexed, content: None }
    }

    pub fn subtitle(mut self, subtitle: impl Into<SharedString>) -> Self {
        self.subtitle = Some(subtitle.into());
        self
    }

    pub fn state(mut self, state: StepState) -> Self {
        self.state = state;
        self
    }

    pub fn content(mut self, content: impl IntoElement) -> Self {
        self.content = Some(content.into_any_element());
        self
    }
}

/// Multi-step progress component aligned with Flutter `Stepper`
#[derive(IntoElement)]
pub struct Stepper {
    id: ElementId,
    current_step: usize,
    orientation: StepperOrientation,
    steps: Vec<Step>,
    continue_label: SharedString,
    cancel_label: SharedString,
    on_step_tapped: Option<StepTapHandler>,
    on_step_continue: Option<ClickHandler>,
    on_step_cancel: Option<ClickHandler>,
}

impl Stepper {
    pub fn new(id: impl Into<ElementId>, current_step: usize) -> Self {
        Self {
            id: id.into(),
            current_step,
            orientation: StepperOrientation::Vertical,
            steps: Vec::new(),
            continue_label: "Continue".into(),
            cancel_label: "Back".into(),
            on_step_tapped: None,
            on_step_continue: None,
            on_step_cancel: None,
        }
    }

    pub fn orientation(mut self, orientation: StepperOrientation) -> Self {
        self.orientation = orientation;
        self
    }

    pub fn step(mut self, step: Step) -> Self {
        self.steps.push(step);
        self
    }

    pub fn steps(mut self, steps: impl IntoIterator<Item = Step>) -> Self {
        self.steps.extend(steps);
        self
    }

    pub fn continue_label(mut self, label: impl Into<SharedString>) -> Self {
        self.continue_label = label.into();
        self
    }

    pub fn cancel_label(mut self, label: impl Into<SharedString>) -> Self {
        self.cancel_label = label.into();
        self
    }

    pub fn on_step_tapped(mut self, f: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_step_tapped = Some(Rc::new(f));
        self
    }

    pub fn on_step_continue(mut self, f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_step_continue = Some(Rc::new(f));
        self
    }

    pub fn on_step_cancel(mut self, f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_step_cancel = Some(Rc::new(f));
        self
    }
}

fn circle_badge(index: usize, active: bool, state: StepState, theme: &crate::core::theme::Theme) -> AnyElement {
    let (bg, fg) = match state {
        StepState::Error => (theme.color(ERROR_BG), theme.color(ERROR_FG)),
        StepState::Disabled => (theme.color(INACTIVE_BG), theme.color(INACTIVE_FG).opacity(DISABLED_OPACITY)),
        _ if active || state == StepState::Complete => (theme.color(ACTIVE_BG), theme.color(ACTIVE_FG)),
        _ => (theme.color(INACTIVE_BG), theme.color(INACTIVE_FG)),
    };
    let inner: AnyElement = match state {
        StepState::Complete => Icon::new("check").size(CIRCLE_ICON_SIZE).color(fg).into_any_element(),
        StepState::Editing => Icon::new("edit").size(CIRCLE_ICON_SIZE).color(fg).into_any_element(),
        StepState::Error => Icon::new("priority_high").size(CIRCLE_ICON_SIZE).color(fg).into_any_element(),
        _ => div().text_color(fg).typeset(TypeRole::LabelSmall, &theme.typography).child(format!("{}", index + 1)).into_any_element(),
    };
    div().flex().flex_none().items_center().justify_center().size(px(CIRCLE_SIZE)).rounded_full().bg(bg).child(inner).into_any_element()
}

fn controls_row(
    id: &ElementId,
    step_suffix: Option<usize>,
    continue_label: &SharedString,
    cancel_label: &SharedString,
    on_continue: &Option<ClickHandler>,
    on_cancel: &Option<ClickHandler>,
) -> Option<AnyElement> {
    if on_continue.is_none() && on_cancel.is_none() {
        return None;
    }
    let cont_id = match step_suffix {
        Some(i) => child_id(id, format!("cont-{i}")),
        None => child_id(id, "continue"),
    };
    let cancel_id = match step_suffix {
        Some(i) => child_id(id, format!("cancel-{i}")),
        None => child_id(id, "cancel"),
    };
    let mut row = div().flex().items_center().gap(px(CONTROLS_GAP)).pt(px(CONTROLS_TOP_SPACE));
    if let Some(f) = on_continue.clone() {
        row = row.child(Button::filled(cont_id, continue_label.clone()).on_click(move |e, w, cx| f(e, w, cx)));
    }
    if let Some(f) = on_cancel.clone() {
        row = row.child(Button::text(cancel_id, cancel_label.clone()).on_click(move |e, w, cx| f(e, w, cx)));
    }
    Some(row.into_any_element())
}

impl RenderOnce for Stepper {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme().clone();
        let style = theme.style;
        let typo = &theme.typography;
        let count = self.steps.len();
        let current = self.current_step.min(count.saturating_sub(1));
        let spec = TimedSpec::symmetric(TRANSITION_MS, curve::FAST_OUT_SLOW_IN);

        match self.orientation {
            StepperOrientation::Horizontal => {
                struct HorizontalAnim {
                    last_step: usize,
                    fade: DualTrack,
                }
                let h_anim = window.use_keyed_state(child_id(&self.id, "h-body-anim"), cx, |_, _| HorizontalAnim {
                    last_step: current,
                    fade: DualTrack::at(1.0),
                });
                let (body_t, moving) = h_anim.update(cx, |s, cx| {
                    if s.last_step != current {
                        s.last_step = current;
                        s.fade.snap(0.0);
                    }
                    let m = s.fade.advance(style, 1.0, MotionKey::FastEffects, settle::FADE, spec, cx);
                    (s.fade.value().clamp(0.0, 1.0), m)
                });
                if moving {
                    window.request_animation_frame();
                }

                let mut bar = div().flex().items_center().w_full().min_w_0().gap(px(HORIZONTAL_HEADER_GAP));
                let mut active_content: Option<AnyElement> = None;
                for (i, step) in self.steps.into_iter().enumerate() {
                    let active = i == current;
                    let disabled = step.state == StepState::Disabled;
                    let is_error = step.state == StepState::Error;
                    if active {
                        active_content = step.content;
                    }
                    let title_color = if is_error {
                        theme.color(ERROR_BG)
                    } else if disabled {
                        theme.color(TITLE_COLOR).opacity(DISABLED_OPACITY)
                    } else {
                        theme.color(TITLE_COLOR)
                    };
                    let subtitle_color = if is_error {
                        theme.color(ERROR_BG)
                    } else if disabled {
                        theme.color(SUBTITLE_COLOR).opacity(DISABLED_OPACITY)
                    } else {
                        theme.color(SUBTITLE_COLOR)
                    };
                    let head_id = child_id(&self.id, format!("hstep-{i}"));
                    let title_label = step.title.clone();
                    let mut text_col = div().flex().flex_col().min_w_0().child(
                        div()
                            .text_color(title_color)
                            .typeset(if active { TypeRole::TitleSmall } else { TypeRole::BodyMedium }, typo)
                            .whitespace_nowrap()
                            .truncate()
                            .child(step.title),
                    );
                    if let Some(sub) = step.subtitle {
                        text_col = text_col.child(
                            div().text_color(subtitle_color).typeset(TypeRole::BodySmall, typo).whitespace_nowrap().truncate().child(sub),
                        );
                    }
                    let mut head = div()
                        .id(head_id.clone())
                        .role(gpui::Role::Button)
                        .aria_label(title_label)
                        .flex()
                        .items_center()
                        .min_w_0()
                        .gap(px(HEADER_GAP))
                        .h(px(HEADER_HEIGHT))
                        .px(px(HEADER_PADDING))
                        .child(circle_badge(i, active, step.state, &theme))
                        .child(text_col);
                    if !disabled && let Some(cb) = self.on_step_tapped.clone() {
                        head = head.cursor_pointer().on_click(move |_, w, cx| cb(i, w, cx));
                        let surface = Surface {
                            style,
                            layer: theme.color(TITLE_COLOR),
                            corners: Corners::FULL,
                            pressed: None,
                            height: HEADER_HEIGHT,
                            disabled: false,
                            focus_ring: Some(theme.color(ColorRole::Secondary)),
                            elevation: None,
                            outline: None,
                        };
                        bar = bar.child(interactive(head, head_id, surface, window, cx));
                    } else {
                        if disabled {
                            head = a11y_disabled(head);
                        }
                        bar = bar.child(head);
                    }
                    if i + 1 < count {
                        bar = bar.child(div().flex_1().h(px(CONNECTOR_THICKNESS)).bg(theme.color(CONNECTOR_COLOR)));
                    }
                }
                let controls =
                    controls_row(&self.id, None, &self.continue_label, &self.cancel_label, &self.on_step_continue, &self.on_step_cancel);
                div()
                    .id(self.id)
                    .flex()
                    .flex_col()
                    .w_full()
                    .gap(px(HEADER_GAP))
                    .child(bar)
                    .child(div().px(px(HEADER_PADDING)).opacity(body_t).children(active_content).children(controls))
            }
            StepperOrientation::Vertical => {
                let mut col = div().id(self.id.clone()).flex().flex_col().w_full();
                for (i, step) in self.steps.into_iter().enumerate() {
                    let active = i == current;
                    let disabled = step.state == StepState::Disabled;
                    let is_error = step.state == StepState::Error;
                    let anim = window.use_keyed_state(child_id(&self.id, format!("vstep-anim-{i}")), cx, |_, _| {
                        DualTrack::at(if active { 1.0 } else { 0.0 })
                    });
                    if anim.update(cx, |s, cx| {
                        s.advance(style, if active { 1.0 } else { 0.0 }, MotionKey::DefaultSpatial, settle::PROGRESS, spec, cx)
                    }) {
                        window.request_animation_frame();
                    }
                    let t = anim.read(cx).value().clamp(0.0, 1.0);

                    let title_color = if is_error {
                        theme.color(ERROR_BG)
                    } else if disabled {
                        theme.color(TITLE_COLOR).opacity(DISABLED_OPACITY)
                    } else {
                        theme.color(TITLE_COLOR)
                    };
                    let subtitle_color = if is_error {
                        theme.color(ERROR_BG)
                    } else if disabled {
                        theme.color(SUBTITLE_COLOR).opacity(DISABLED_OPACITY)
                    } else {
                        theme.color(SUBTITLE_COLOR)
                    };
                    let head_id = child_id(&self.id, format!("vstep-{i}"));
                    let title_label = step.title.clone();
                    let mut title_col = div().flex().flex_col().min_w_0().child(
                        div()
                            .text_color(title_color)
                            .typeset(if active { TypeRole::TitleSmall } else { TypeRole::BodyMedium }, typo)
                            .child(step.title),
                    );
                    if let Some(sub) = step.subtitle {
                        title_col = title_col.child(div().text_color(subtitle_color).typeset(TypeRole::BodySmall, typo).child(sub));
                    }
                    let mut head = div()
                        .id(head_id.clone())
                        .role(gpui::Role::Button)
                        .aria_label(title_label)
                        .flex()
                        .items_center()
                        .gap(px(HEADER_GAP))
                        .min_h(px(HEADER_HEIGHT))
                        .px(px(HEADER_PADDING))
                        .child(circle_badge(i, active, step.state, &theme))
                        .child(title_col);
                    if !disabled && let Some(cb) = self.on_step_tapped.clone() {
                        head = head.cursor_pointer().on_click(move |_, w, cx| cb(i, w, cx));
                        let surface = Surface {
                            style,
                            layer: theme.color(TITLE_COLOR),
                            corners: HEADER_CORNERS,
                            pressed: None,
                            height: HEADER_HEIGHT,
                            disabled: false,
                            focus_ring: Some(theme.color(ColorRole::Secondary)),
                            elevation: None,
                            outline: None,
                        };
                        col = col.child(interactive(head, head_id, surface, window, cx));
                    } else {
                        if disabled {
                            head = a11y_disabled(head);
                        }
                        col = col.child(head);
                    }

                    let has_next = i + 1 < count;
                    if t > 0.005 || active {
                        let tracker = overlay::tracker(&child_id(&self.id, format!("body-{i}")), window, cx);
                        let locked = window.use_keyed_state(child_id(&self.id, format!("body-h-{i}")), cx, |_, _| 0.0f32);
                        let measured = overlay::bounds(&tracker, cx).map(|b| f32::from(b.size.height)).unwrap_or(0.0);
                        let natural = locked.update(cx, |h, _| {
                            if measured > 1.0 && (*h <= 1.0 || t >= 0.995) {
                                *h = measured;
                            }
                            (*h > 1.0).then_some(*h)
                        });
                        if natural.is_none() && t < 0.995 {
                            window.request_animation_frame();
                        }
                        let controls = if active {
                            controls_row(
                                &self.id,
                                Some(i),
                                &self.continue_label,
                                &self.cancel_label,
                                &self.on_step_continue,
                                &self.on_step_cancel,
                            )
                        } else {
                            None
                        };
                        let mut body = div()
                            .relative()
                            .flex_none()
                            .w_full()
                            .pl(px(BODY_INDENT))
                            .pr(px(HEADER_PADDING))
                            .pb(px(BODY_BOTTOM_PADDING))
                            .children(step.content)
                            .children(controls)
                            .child(overlay::probe(&tracker, cx));
                        if has_next {
                            body = body.child(
                                div()
                                    .absolute()
                                    .left(px(VERTICAL_CONNECTOR_INSET))
                                    .top_0()
                                    .bottom_0()
                                    .w(px(CONNECTOR_THICKNESS))
                                    .bg(theme.color(CONNECTOR_COLOR)),
                            );
                        }
                        let mut reveal = div().flex().flex_none().flex_col().w_full().overflow_hidden().opacity(t);
                        if t < 0.995 {
                            match natural {
                                Some(h) => reveal = reveal.h(px(h * t)).child(body),
                                None => {
                                    reveal = reveal
                                        .relative()
                                        .h(px(0.0))
                                        .opacity(0.0)
                                        .child(div().absolute().top_0().left_0().w_full().child(body));
                                }
                            }
                        } else {
                            reveal = reveal.child(body);
                        }
                        col = col.child(reveal);
                    } else if has_next {
                        col = col.child(
                            div()
                                .ml(px(VERTICAL_CONNECTOR_INSET))
                                .w(px(CONNECTOR_THICKNESS))
                                .h(px(HEADER_GAP))
                                .bg(theme.color(CONNECTOR_COLOR)),
                        );
                    }
                }
                col
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stepper_style_constants_are_defined_in_style_module() {
        assert_eq!(DISABLED_OPACITY, 0.38);
        assert_eq!(HEADER_CORNERS, Corners::all(8.0));
        assert_eq!(ERROR_BG, ColorRole::Error);
    }
}
