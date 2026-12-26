//! Time pickers: the dial and time input, vertical or horizontal, 12 or 24 hour
//!
//! Spec: <https://m3.material.io/components/time-pickers/specs>
//!
//! The dial picker shows the hour and minute in 96 by 80 dp display large selectors, the one
//! being set on the primary container, an AM and PM period selector (52 by 80 dp stacked, or
//! 216 by 38 dp side by side in the horizontal layout) on the tertiary container when selected,
//! and a 256 dp clock dial whose 48 dp primary handle sits on a 2 dp track from an 8 dp centre.
//! 24 hour dials hold the hours past noon on an inner ring. Clicking or dragging on the dial sets
//! the value, and letting go of the hour moves on to the minutes. The input picker replaces the
//! dial with 96 by 72 dp fields that take digits from the keyboard, with supporting labels below,
//! and [`TimePicker::scroll_mode`] offers the M3 Expressive looping [`ScrollField`] wheels.
//! [`TimePickerDialog`] places either in a modal with Cancel and OK and a button that switches
//! between them. The time is the app's; the picker keeps which part is being set

mod style;

use std::f32::consts::TAU;
use std::rc::Rc;

use gpui::{
    AnyElement, App, Bounds, ClickEvent, DispatchPhase, ElementId, FocusHandle, InteractiveElement, IntoElement, KeyDownEvent, MouseButton,
    MouseDownEvent, MouseMoveEvent, MouseUpEvent, ParentElement, Pixels, Point, RenderOnce, SharedString, StatefulInteractiveElement,
    Styled, Window, canvas, div, px,
};

use crate::core::motion::{TimedSpec, curve, settle};
use crate::core::theme::ActiveTheme;
use crate::core::tokens::{ColorRole, Corners, MotionKey, time_input as input, time_picker as tk};
use crate::features::button::{Button, ButtonVariant};
use crate::features::dialog::Dialog;
use crate::features::icon_button::IconButton;
use crate::features::scroll_field::{ScrollField, ScrollFieldMode, ScrollFieldSize};
use crate::shared::geometry::{circle, fill_polygon, rounded_outline, stroke_closed, stroke_polyline};
use crate::shared::interaction::{ClickHandler, Outline, Surface, child_id, interactive, outline_layer, use_state};
use crate::shared::text::Typeset;
use crate::shared::tween::DualTrack;

pub use style::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Time {
    /// 0 to 23
    pub hour: u32,
    /// 0 to 59
    pub minute: u32,
}

impl Time {
    pub const fn new(hour: u32, minute: u32) -> Self {
        Self { hour: hour % 24, minute: minute % 60 }
    }

    pub fn is_pm(self) -> bool {
        self.hour >= 12
    }

    /// Hour on a 12 hour clock, 1 to 12
    pub fn hour12(self) -> u32 {
        match self.hour % 12 {
            0 => 12,
            h => h,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Part {
    #[default]
    Hour,
    Minute,
}

/// Angle in radians, clockwise from twelve o'clock, of position `i` of `n` around the dial
pub fn angle(i: u32, n: u32) -> f32 {
    i as f32 / n as f32 * TAU
}

/// The value under a point `(dx, dy)` from the dial centre: the hour (24 hour dials use the inner
/// ring for 12 to 23 and 0) or the minute
pub fn value_at(dx: f32, dy: f32, part: Part, h24: bool) -> u32 {
    // atan2 measured clockwise from twelve o'clock
    let a = (dx.atan2(-dy) + TAU) % TAU;
    match part {
        Part::Minute => ((a / TAU * 60.0).round() as u32) % 60,
        Part::Hour => {
            let pos = ((a / TAU * 12.0).round() as u32) % 12;
            let inner = h24 && (dx * dx + dy * dy).sqrt() < (OUTER_RADIUS + INNER_RADIUS) / 2.0;
            match (h24, inner) {
                (true, true) => {
                    if pos == 0 {
                        0
                    } else {
                        pos + 12
                    }
                }
                (true, false) => {
                    if pos == 0 {
                        12
                    } else {
                        pos
                    }
                }
                (false, _) => pos,
            }
        }
    }
}

pub type ChangeHandler = Rc<dyn Fn(Time, &mut Window, &mut App)>;

/// The part being set, whether the dial is held/dragged, animated hand geometry, and digits typed into an input field
struct PickerState {
    part: Part,
    held: bool,
    dragging: bool,
    typed: String,
    hour_focus: FocusHandle,
    minute_focus: FocusHandle,
    dial_angle: DualTrack,
    dial_radius: DualTrack,
}

#[derive(IntoElement)]
pub struct TimePicker {
    id: ElementId,
    time: Time,
    h24: bool,
    horizontal: bool,
    input_mode: bool,
    scroll_mode: bool,
    on_change: Option<ChangeHandler>,
}

impl TimePicker {
    pub fn new(id: impl Into<ElementId>, time: Time) -> Self {
        Self { id: id.into(), time, h24: false, horizontal: false, input_mode: false, scroll_mode: false, on_change: None }
    }

    pub fn h24(mut self, h24: bool) -> Self {
        self.h24 = h24;
        self
    }

    /// Selectors beside the dial, for landscape windows
    pub fn horizontal(mut self, horizontal: bool) -> Self {
        self.horizontal = horizontal;
        self
    }

    /// Keyboard fields instead of the dial
    pub fn input_mode(mut self, input: bool) -> Self {
        self.input_mode = input;
        self
    }

    /// M3 Expressive scroll time picker using looping [`ScrollField`] wheels
    pub fn scroll_mode(mut self, scroll: bool) -> Self {
        self.scroll_mode = scroll;
        self
    }

    pub fn on_change(mut self, f: impl Fn(Time, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(f));
        self
    }
}

impl Part {
    fn step(self, time: Time, h24: bool, delta: i32) -> Time {
        match self {
            Self::Hour if h24 => Time::new((time.hour as i32 + delta).rem_euclid(24) as u32, time.minute),
            Self::Hour => {
                let period = if time.is_pm() { 12 } else { 0 };
                Time::new(period + (time.hour as i32 + delta).rem_euclid(12) as u32, time.minute)
            }
            Self::Minute => Time::new(time.hour, (time.minute as i32 + delta).rem_euclid(60) as u32),
        }
    }
}

fn emit(f: &Option<ChangeHandler>, t: Time, window: &mut Window, cx: &mut App) {
    if let Some(f) = f {
        f(t, window, cx)
    }
}

impl RenderOnce for TimePicker {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let init_t = Time::new(self.time.hour, self.time.minute);
        let init_a = angle(init_t.hour % 12, 12);
        let init_r = if self.h24 && (init_t.hour == 0 || init_t.hour > 12) { INNER_RADIUS } else { OUTER_RADIUS };
        let state = window.use_keyed_state(child_id(&self.id, "state"), cx, |_, cx| PickerState {
            part: Part::Hour,
            held: false,
            dragging: false,
            typed: String::new(),
            hour_focus: cx.focus_handle().tab_stop(true),
            minute_focus: cx.focus_handle().tab_stop(true),
            dial_angle: DualTrack::at(init_a),
            dial_radius: DualTrack::at(init_r),
        });
        let (mut part, held, dragging, hour_focus, minute_focus) = {
            let s = state.read(cx);
            (s.part, s.held, s.dragging, s.hour_focus.clone(), s.minute_focus.clone())
        };
        if self.input_mode {
            let focused_part = if minute_focus.is_focused(window) {
                Some(Part::Minute)
            } else if hour_focus.is_focused(window) {
                Some(Part::Hour)
            } else {
                None
            };
            if let Some(fp) = focused_part
                && fp != part
            {
                part = fp;
                state.update(cx, |s, _| {
                    s.part = fp;
                    s.typed.clear();
                });
            }
        }
        let theme = cx.theme().clone();
        let typo = &theme.typography;
        let t = Time::new(self.time.hour, self.time.minute);
        let h24 = self.h24;
        let on_change = self.on_change.clone();
        let c = |r: ColorRole| theme.color(r);

        let headline = div()
            .pb(px(HEADLINE_BOTTOM))
            .text_color(c(tk::HEADLINE_COLOR))
            .typeset(tk::HEADLINE_FONT, typo)
            .child(if self.input_mode { "Enter time" } else { "Select time" });

        if self.scroll_mode && !self.input_mode {
            let (hour_lo, hour_hi, cur_hour_val) = if h24 { (0, 23, t.hour as i32) } else { (1, 12, t.hour12() as i32) };
            let hour_change = on_change.clone();
            let hour_field = ScrollField::range(child_id(&self.id, "scroll-hour"), hour_lo, hour_hi, 2, cur_hour_val)
                .size(ScrollFieldSize::Small)
                .mode(ScrollFieldMode::Scroll)
                .mode_toggle(false)
                .looping(true)
                .label("Hour")
                .accessible_label("Hour")
                .on_change(move |idx, w, cx| {
                    let h = if h24 {
                        idx as u32
                    } else {
                        let v = (idx as u32 + 1) % 12;
                        v + if t.is_pm() { 12 } else { 0 }
                    };
                    emit(&hour_change, Time::new(h, t.minute), w, cx);
                });
            let minute_change = on_change.clone();
            let minute_field = ScrollField::range(child_id(&self.id, "scroll-minute"), 0, 59, 2, t.minute as i32)
                .size(ScrollFieldSize::Small)
                .mode(ScrollFieldMode::Scroll)
                .mode_toggle(false)
                .looping(true)
                .label("Minute")
                .accessible_label("Minute")
                .on_change(move |idx, w, cx| {
                    emit(&minute_change, Time::new(t.hour, idx as u32), w, cx);
                });
            let sep = div()
                .flex()
                .items_center()
                .justify_center()
                .w(px(SEPARATOR_WIDTH))
                .text_color(c(tk::TIME_SELECTOR_SEPARATOR_COLOR))
                .typeset(tk::TIME_SELECTOR_SEPARATOR_FONT, typo)
                .child(":");
            let mut row = div().flex().items_center().child(hour_field).child(sep).child(minute_field);
            if !h24 {
                let period_change = on_change.clone();
                let period_field = ScrollField::new(child_id(&self.id, "scroll-period"), ["AM", "PM"], usize::from(t.is_pm()))
                    .size(ScrollFieldSize::Small)
                    .mode(ScrollFieldMode::Scroll)
                    .mode_toggle(false)
                    .label("Period")
                    .accessible_label("Period")
                    .on_change(move |idx, w, cx| {
                        let want_pm = idx == 1;
                        if want_pm != t.is_pm() {
                            emit(&period_change, Time::new((t.hour + 12) % 24, t.minute), w, cx);
                        }
                    });
                row = row.gap(px(SELECTOR_SPACE)).child(period_field);
            }
            return div().id(self.id).flex().flex_col().p(px(PADDING)).child(headline).child(row);
        }

        // Hour and minute selectors, or input fields
        let mut selector = |which: Part, text: String, focus: &FocusHandle| -> AnyElement {
            let active = part == which;
            let (label, value, min, max) = match which {
                Part::Minute => ("Minute", t.minute, 0, 59),
                Part::Hour if h24 => ("Hour", t.hour, 0, 23),
                Part::Hour => ("Hour", t.hour12(), 1, 12),
            };
            let (w, h) = if self.input_mode {
                (input::TIME_FIELD_CONTAINER_WIDTH, input::TIME_FIELD_CONTAINER_HEIGHT)
            } else if h24 && self.horizontal {
                (tk::TIME_SELECTOR24_H_VERTICAL_CONTAINER_WIDTH, tk::TIME_SELECTOR_CONTAINER_HEIGHT)
            } else {
                (tk::TIME_SELECTOR_CONTAINER_WIDTH, tk::TIME_SELECTOR_CONTAINER_HEIGHT)
            };
            let (bg, fg) = match (self.input_mode, active) {
                (true, true) => (c(input::TIME_FIELD_CONTAINER_COLOR), c(tk::TIME_SELECTOR_SELECTED_LABEL_TEXT_COLOR)),
                (true, false) => (c(input::TIME_FIELD_CONTAINER_COLOR), c(input::TIME_FIELD_LABEL_TEXT_COLOR)),
                (false, true) => (c(tk::TIME_SELECTOR_SELECTED_CONTAINER_COLOR), c(tk::TIME_SELECTOR_SELECTED_LABEL_TEXT_COLOR)),
                (false, false) => (c(tk::TIME_SELECTOR_UNSELECTED_CONTAINER_COLOR), c(tk::TIME_SELECTOR_UNSELECTED_LABEL_TEXT_COLOR)),
            };
            let font = if self.input_mode { input::TIME_FIELD_LABEL_TEXT_FONT } else { tk::TIME_SELECTOR_LABEL_TEXT_FONT };
            let st = state.clone();
            let id = child_id(&self.id, if which == Part::Hour { "hour" } else { "minute" });
            let mut el = div()
                .id(id.clone())
                .role(gpui::Role::SpinButton)
                .aria_label(label)
                .aria_numeric_value(f64::from(value))
                .aria_min_numeric_value(f64::from(min))
                .aria_max_numeric_value(f64::from(max))
                .aria_numeric_value_step(1.0)
                .aria_selected(active)
                .flex()
                .items_center()
                .justify_center()
                .w(px(w))
                .h(px(h))
                .rounded(px(tk::TIME_SELECTOR_CONTAINER_SHAPE.corners().top_start))
                .bg(bg)
                .text_color(fg)
                .typeset(font, typo)
                .cursor_pointer()
                .track_focus(focus)
                .child(text)
                .on_click(move |_, _, cx| {
                    st.update(cx, |s, cx| {
                        s.part = which;
                        s.typed.clear();
                        cx.notify();
                    })
                });
            if let Some(change) = on_change.clone() {
                use gpui::accesskit::Action;
                let inc = change.clone();
                let dec = change.clone();
                el = el
                    .on_a11y_action(Action::Increment, move |_, w, cx| inc(which.step(t, h24, 1), w, cx))
                    .on_a11y_action(Action::Decrement, move |_, w, cx| dec(which.step(t, h24, -1), w, cx))
                    .on_key_down(move |e, w, cx| {
                        if e.keystroke.modifiers.modified() {
                            return;
                        }
                        let delta = match e.keystroke.key.as_str() {
                            "up" => 1,
                            "down" => -1,
                            _ => return,
                        };
                        change(which.step(t, h24, delta), w, cx);
                        cx.stop_propagation();
                    });
            }
            if self.input_mode {
                // A focused field shows a 2 dp primary outline
                if focus.is_focused(window) {
                    el = el.relative().child(outline_layer(
                        tk::TIME_SELECTOR_CONTAINER_SHAPE.corners(),
                        Outline::new(c(ColorRole::Primary), FOCUS_OUTLINE),
                    ));
                }
                let (st, f) = (state.clone(), on_change.clone());
                el = el.on_key_down(move |e: &KeyDownEvent, w, cx| {
                    if e.keystroke.modifiers.modified() {
                        return;
                    }
                    let key = e.keystroke.key.as_str();
                    let digit = key.len() == 1 && key.as_bytes()[0].is_ascii_digit();
                    if !digit && key != "backspace" {
                        return;
                    }
                    cx.stop_propagation();
                    let typed = st.update(cx, |s, cx| {
                        if s.part != which {
                            s.part = which;
                            s.typed.clear();
                        }
                        if digit {
                            if s.typed.len() >= 2 {
                                s.typed.clear();
                            }
                            s.typed.push_str(key);
                        } else {
                            s.typed.pop();
                        }
                        cx.notify();
                        s.typed.clone()
                    });
                    let Ok(n) = typed.parse::<u32>() else { return };
                    let next = match which {
                        Part::Minute if n < 60 => Time::new(t.hour, n),
                        Part::Hour if h24 && n < 24 => Time::new(n, t.minute),
                        Part::Hour if !h24 && (1..=12).contains(&n) => Time::new(n % 12 + if t.is_pm() { 12 } else { 0 }, t.minute),
                        _ => return,
                    };
                    emit(&f, next, w, cx);
                });
                return div()
                    .flex()
                    .flex_col()
                    .child(el)
                    .child(
                        div()
                            .pt(px(SUPPORTING_TOP))
                            .text_color(c(input::TIME_FIELD_SUPPORTING_TEXT_COLOR))
                            .typeset(input::TIME_FIELD_SUPPORTING_TEXT_FONT, typo)
                            .child(label),
                    )
                    .into_any_element();
            }
            // Keep the selector's existing keyboard focus and shared feedback on the same handle
            use_state(&id, window, cx).update(cx, |s, _| s.focus = focus.clone());
            interactive(
                el,
                id,
                Surface {
                    style: theme.style,
                    layer: fg,
                    corners: tk::TIME_SELECTOR_CONTAINER_SHAPE.corners(),
                    pressed: None,
                    height: h,
                    disabled: false,
                    focus_ring: Some(c(ColorRole::Secondary)),
                    elevation: None,
                    outline: None,
                },
                window,
                cx,
            )
        };
        let hour_text = if h24 { format!("{:02}", t.hour) } else { format!("{}", t.hour12()) };
        let hour = selector(Part::Hour, hour_text, &hour_focus);
        let minute = selector(Part::Minute, format!("{:02}", t.minute), &minute_focus);
        let sep = div()
            .flex()
            .justify_center()
            .w(px(SEPARATOR_WIDTH))
            .text_color(c(tk::TIME_SELECTOR_SEPARATOR_COLOR))
            .typeset(tk::TIME_SELECTOR_SEPARATOR_FONT, typo)
            .child(":");
        let mut selectors = div().flex().items_start().child(hour).child(sep).child(minute);

        // AM and PM
        if !h24 {
            let stacked = !self.horizontal || self.input_mode;
            let (w, h) = if stacked {
                (tk::PERIOD_SELECTOR_VERTICAL_CONTAINER_WIDTH, tk::PERIOD_SELECTOR_VERTICAL_CONTAINER_HEIGHT)
            } else {
                (tk::PERIOD_SELECTOR_HORIZONTAL_CONTAINER_WIDTH, tk::PERIOD_SELECTOR_HORIZONTAL_CONTAINER_HEIGHT)
            };
            let mut half = |pm: bool| {
                let on = t.is_pm() == pm;
                let f = on_change.clone();
                let id = child_id(&self.id, if pm { "pm" } else { "am" });
                let fg =
                    c(if on { tk::PERIOD_SELECTOR_SELECTED_LABEL_TEXT_COLOR } else { tk::PERIOD_SELECTOR_UNSELECTED_LABEL_TEXT_COLOR });
                let mut el = div()
                    .id(id.clone())
                    .role(gpui::Role::RadioButton)
                    .aria_label(if pm { "PM" } else { "AM" })
                    .aria_toggled(if on { gpui::accesskit::Toggled::True } else { gpui::accesskit::Toggled::False })
                    .flex()
                    .flex_1()
                    .items_center()
                    .justify_center()
                    .cursor_pointer()
                    .text_color(fg)
                    .typeset(tk::PERIOD_SELECTOR_LABEL_TEXT_FONT, typo)
                    .child(if pm { "PM" } else { "AM" })
                    .on_click(move |_, w, cx| {
                        if !on {
                            emit(&f, Time::new((t.hour + 12) % 24, t.minute), w, cx)
                        }
                    });
                if on {
                    el = el.bg(c(tk::PERIOD_SELECTOR_SELECTED_CONTAINER_COLOR));
                }
                // Each half rounds its own outer corners: clipping is rectangular, so the
                // container's rounding would not keep a filled half inside the outline
                let r = tk::PERIOD_SELECTOR_CONTAINER_SHAPE.corners().top_start;
                let corners = match (stacked, pm) {
                    (true, false) => Corners::new(r, r, 0.0, 0.0),
                    (true, true) => Corners::new(0.0, 0.0, r, r),
                    (false, false) => Corners::new(r, 0.0, 0.0, r),
                    (false, true) => Corners::new(0.0, r, r, 0.0),
                };
                interactive(
                    el,
                    id,
                    Surface {
                        style: theme.style,
                        layer: fg,
                        corners,
                        pressed: None,
                        height: if stacked { (h - tk::PERIOD_SELECTOR_OUTLINE_WIDTH) / 2.0 } else { h },
                        disabled: false,
                        focus_ring: Some(c(ColorRole::Secondary)),
                        elevation: None,
                        outline: None,
                    },
                    window,
                    cx,
                )
            };
            let outline = c(tk::PERIOD_SELECTOR_OUTLINE_COLOR);
            let (radius, width) = (tk::PERIOD_SELECTOR_CONTAINER_SHAPE.corners().top_start, tk::PERIOD_SELECTOR_OUTLINE_WIDTH);
            // The outline is a stroked path painted over the halves, see `geometry::stroke_closed`
            let frame = canvas(
                |_, _, _| {},
                move |b, _, window, _| stroke_closed(window, &rounded_outline(b, width, Corners::all(radius)), width, outline),
            )
            .absolute()
            .top_0()
            .left_0()
            .size_full();
            let mut period = div().relative().flex().w(px(w)).h(px(h)).child(half(false));
            period = if stacked {
                period.flex_col().child(div().h(px(tk::PERIOD_SELECTOR_OUTLINE_WIDTH)).w_full().bg(outline))
            } else {
                period.child(div().w(px(tk::PERIOD_SELECTOR_OUTLINE_WIDTH)).h_full().bg(outline))
            };
            period = period.child(half(true)).child(frame);
            selectors = if stacked {
                selectors.child(div().pl(px(SELECTOR_SPACE)).child(period))
            } else {
                div().flex().flex_col().gap(px(SELECTOR_SPACE)).child(selectors).child(period)
            };
        }

        let mut col = div().id(self.id.clone()).flex().flex_col().p(px(PADDING)).child(headline);
        if self.input_mode {
            return col.child(selectors);
        }
        let dial = dial(&self.id, t, part, held, dragging, h24, state.clone(), on_change, window, cx);
        if self.horizontal {
            col = col.child(div().flex().gap(px(HORIZONTAL_DIAL_SPACE)).items_center().child(selectors).child(dial));
        } else {
            col = col.child(selectors).child(div().flex().justify_center().pt(px(DIAL_TOP)).child(dial));
        }
        col
    }
}

#[allow(clippy::too_many_arguments)]
fn dial(
    id: &ElementId,
    t: Time,
    part: Part,
    held: bool,
    dragging: bool,
    h24: bool,
    state: gpui::Entity<PickerState>,
    on_change: Option<ChangeHandler>,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let style = cx.theme().style;
    let (target_a, target_r) = match part {
        Part::Minute => (angle(t.minute, 60), OUTER_RADIUS),
        Part::Hour => (angle(t.hour % 12, 12), if h24 && (t.hour == 0 || t.hour > 12) { INNER_RADIUS } else { OUTER_RADIUS }),
    };
    let dial_spec = TimedSpec::symmetric(DIAL_ANIM_MS, curve::EASE);
    let (a, r, moving) = state.update(cx, |s, cx| {
        if dragging {
            s.dial_angle.snap(target_a);
            s.dial_radius.snap(target_r);
            (target_a, target_r, false)
        } else {
            let mut m = s.dial_angle.advance_angle(style, target_a, MotionKey::FastSpatial, settle::PROGRESS, dial_spec, cx);
            m |= s.dial_radius.advance(style, target_r, MotionKey::FastSpatial, settle::PIXELS, dial_spec, cx);
            (s.dial_angle.value(), s.dial_radius.value(), m)
        }
    });
    if moving {
        window.request_animation_frame();
    }
    let theme = cx.theme();
    let typo = &theme.typography;
    let size = tk::CLOCK_DIAL_CONTAINER_SIZE;
    let handle = tk::CLOCK_DIAL_SELECTOR_HANDLE_CONTAINER_SIZE;
    let c = |r: ColorRole| theme.color(r);
    let centre = size / 2.0;
    let at = |a: f32, r: f32| (centre + r * a.sin(), centre - r * a.cos());
    let (hx, hy) = at(a, r);
    let (track, primary, on_primary) = (
        c(tk::CLOCK_DIAL_SELECTOR_TRACK_CONTAINER_COLOR),
        c(tk::CLOCK_DIAL_SELECTOR_HANDLE_CONTAINER_COLOR),
        c(tk::CLOCK_DIAL_SELECTED_LABEL_TEXT_COLOR),
    );
    let show_handle_dot = part == Part::Minute && !t.minute.is_multiple_of(5);
    let painter = canvas(
        |b, window, _| window.insert_hitbox(b, gpui::HitboxBehavior::Normal),
        move |b: Bounds<Pixels>, hitbox, window, _| {
            let (ox, oy) = (f32::from(b.origin.x), f32::from(b.origin.y));
            stroke_polyline(
                window,
                &[(ox + centre, oy + centre), (ox + hx, oy + hy)],
                tk::CLOCK_DIAL_SELECTOR_TRACK_CONTAINER_WIDTH,
                track,
            );
            fill_polygon(window, &circle((ox + centre, oy + centre), tk::CLOCK_DIAL_SELECTOR_CENTER_CONTAINER_SIZE / 2.0, 24), primary);
            fill_polygon(window, &circle((ox + hx, oy + hy), handle / 2.0, 48), primary);
            if show_handle_dot {
                fill_polygon(window, &circle((ox + hx, oy + hy), HANDLE_DOT_SIZE / 2.0, 16), on_primary);
            }
            // Pointer input over the whole dial; a drag continues anywhere in the window
            let pick = {
                let f = on_change.clone();
                move |p: Point<Pixels>, window: &mut Window, cx: &mut App| {
                    let (dx, dy) = (f32::from(p.x) - ox - centre, f32::from(p.y) - oy - centre);
                    let v = value_at(dx, dy, part, h24);
                    let next = match part {
                        Part::Minute => Time::new(t.hour, v),
                        Part::Hour if h24 => Time::new(v, t.minute),
                        Part::Hour => Time::new(v + if t.is_pm() { 12 } else { 0 }, t.minute),
                    };
                    if next != t {
                        emit(&f, next, window, cx);
                    }
                }
            };
            let (down_state, down_pick) = (state.clone(), pick.clone());
            window.on_mouse_event(move |e: &MouseDownEvent, phase, window, cx| {
                if phase == DispatchPhase::Bubble && e.button == MouseButton::Left && hitbox.is_hovered(window) && b.contains(&e.position) {
                    down_state.update(cx, |s, cx| {
                        s.held = true;
                        s.dragging = false;
                        cx.notify();
                    });
                    down_pick(e.position, window, cx);
                    window.refresh();
                    cx.stop_propagation();
                }
            });
            if held {
                let mv_state = state.clone();
                window.on_mouse_event(move |e: &MouseMoveEvent, phase, window, cx| {
                    if phase == DispatchPhase::Bubble && e.dragging() {
                        mv_state.update(cx, |s, _| s.dragging = true);
                        pick(e.position, window, cx);
                        window.refresh();
                    }
                });
                let up = state.clone();
                window.on_mouse_event(move |e: &MouseUpEvent, phase, window, cx| {
                    if phase == DispatchPhase::Capture && e.button == MouseButton::Left {
                        up.update(cx, |s, cx| {
                            s.held = false;
                            s.dragging = false;
                            if s.part == Part::Hour {
                                s.part = Part::Minute;
                            }
                            cx.notify();
                        });
                        window.refresh();
                    }
                });
            }
        },
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full();

    let mut face = div()
        .id(child_id(id, "dial"))
        .relative()
        .flex_none()
        .size(px(size))
        .rounded_full()
        .bg(c(tk::CLOCK_DIAL_COLOR))
        .cursor_pointer()
        .child(painter);
    // Labels: twelve around the outer ring, and twelve more inside on 24 hour dials
    let mut labels: Vec<(String, f32, f32, bool)> = Vec::new();
    match part {
        Part::Minute => {
            for i in 0..12 {
                labels.push((format!("{:02}", i * 5), angle(i, 12), OUTER_RADIUS, t.minute == i * 5));
            }
        }
        Part::Hour => {
            for i in 0..12 {
                let h = if i == 0 { 12 } else { i };
                let on = if h24 { t.hour == h } else { t.hour12() == h };
                labels.push((h.to_string(), angle(i, 12), OUTER_RADIUS, on));
                if h24 {
                    let inner = if i == 0 { 0 } else { i + 12 };
                    labels.push((format!("{inner:02}"), angle(i, 12), INNER_RADIUS, t.hour == inner));
                }
            }
        }
    }
    for (text, a, r, on) in labels {
        let (x, y) = at(a, r);
        face = face.child(
            div()
                .absolute()
                .left(px(x - handle / 2.0))
                .top(px(y - handle / 2.0))
                .size(px(handle))
                .flex()
                .items_center()
                .justify_center()
                .text_color(c(if on { tk::CLOCK_DIAL_SELECTED_LABEL_TEXT_COLOR } else { tk::CLOCK_DIAL_UNSELECTED_LABEL_TEXT_COLOR }))
                .typeset(tk::CLOCK_DIAL_LABEL_TEXT_FONT, typo)
                .child(text),
        );
    }
    face.into_any_element()
}

/// The modal time picker
#[derive(IntoElement)]
pub struct TimePickerDialog {
    id: ElementId,
    open: bool,
    picker: TimePicker,
    on_mode: Option<ClickHandler>,
    on_cancel: Option<ClickHandler>,
    on_confirm: Option<ClickHandler>,
}

impl TimePickerDialog {
    pub fn new(id: impl Into<ElementId>, open: bool, picker: TimePicker) -> Self {
        Self { id: id.into(), open, picker, on_mode: None, on_cancel: None, on_confirm: None }
    }

    /// Called by the button that switches between the dial and the keyboard fields
    pub fn on_mode(mut self, f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_mode = Some(Rc::new(f));
        self
    }

    pub fn on_cancel(mut self, f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_cancel = Some(Rc::new(f));
        self
    }

    pub fn on_confirm(mut self, f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_confirm = Some(Rc::new(f));
        self
    }
}

impl RenderOnce for TimePickerDialog {
    fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
        let input_mode = self.picker.input_mode;
        let mut mode = IconButton::standard(child_id(&self.id, "mode"), if input_mode { "schedule" } else { "keyboard" })
            .accessible_label(if input_mode { "Switch to clock" } else { "Switch to text input" });
        if let Some(f) = self.on_mode.clone() {
            mode = mode.on_click(move |e, w, cx| f(e, w, cx));
        }
        let button = |id: &str, label: &'static str, f: Option<ClickHandler>| {
            let mut b =
                Button::new(child_id(&self.id, id), SharedString::from(label), ButtonVariant::Text).content_color(ColorRole::Primary);
            if let Some(f) = f {
                b = b.on_click(move |e, w, cx| f(e, w, cx));
            }
            b
        };
        let actions = div()
            .flex()
            .items_center()
            .gap(px(ACTION_SPACE))
            .px(px(ACTIONS_SIDE_PADDING))
            .pb(px(ACTIONS_BOTTOM))
            .child(mode)
            .child(div().flex_1())
            .child(button("cancel", "Cancel", self.on_cancel.clone()))
            .child(button("ok", "OK", self.on_confirm.clone()));
        let mut dialog = Dialog::new(self.id.clone(), self.open).bare().child(div().flex().flex_col().child(self.picker).child(actions));
        if let Some(f) = self.on_cancel {
            dialog = dialog.on_dismiss(move |e, w, cx| f(e, w, cx));
        }
        dialog
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dial_points_map_to_values() {
        // Straight up is twelve, to the right is three
        assert_eq!(value_at(0.0, -OUTER_RADIUS, Part::Hour, false), 0);
        assert_eq!(value_at(OUTER_RADIUS, 0.0, Part::Hour, false), 3);
        assert_eq!(value_at(0.0, OUTER_RADIUS, Part::Minute, false), 30);
        // 24 hour: the outer ring is 1 to 12, the inner ring 13 to 23 and 00
        assert_eq!(value_at(0.0, -OUTER_RADIUS, Part::Hour, true), 12);
        assert_eq!(value_at(0.0, -INNER_RADIUS, Part::Hour, true), 0);
        assert_eq!(value_at(INNER_RADIUS, 0.0, Part::Hour, true), 15);
    }

    #[test]
    fn twelve_hour_clock() {
        assert_eq!(Time::new(0, 5).hour12(), 12);
        assert_eq!(Time::new(13, 5).hour12(), 1);
        assert!(Time::new(12, 0).is_pm());
    }
}
