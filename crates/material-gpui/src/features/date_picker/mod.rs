//! Date pickers: the docked calendar, the modal date picker and modal date input
//!
//! Spec: <https://m3.material.io/components/date-pickers/specs>
//!
//! [`DatePicker`] is the calendar: a month header with a year menu toggle and previous and
//! next month buttons, single letter weekday labels and a 7 column grid of 40 dp round dates in
//! 48 dp cells. Today has a 1 dp primary outline, the selection is filled with primary, and a
//! range fills the days between its ends with a secondary container band. The year menu lists
//! years as 72 by 36 dp pills in three columns. Docked, the calendar sits on the high surface
//! container with large corners wherever the app shows it, usually below a text field.
//! [`DatePickerDialog`] puts it in a 360 dp modal with extra large corners, a header with the
//! supporting text and the selected date as headline large, and Cancel and OK. In input mode the
//! dialog holds a text field the app owns instead of the calendar; [`parse_date`] reads the
//! `MM/DD/YYYY` text. The range picker uses the same grid rather than the spec's full-screen
//! scrolling months, which needs a scroll-driven list
//!
//! The displayed month and the year menu are kept by the picker; the app owns the selection

mod date;
mod style;

use std::rc::Rc;

use gpui::{
    AnyElement, App, ClickEvent, ElementId, Entity, InteractiveElement, IntoElement, ParentElement, RenderOnce, SharedString,
    StatefulInteractiveElement, Styled, Window, canvas, div, px,
};

use crate::core::motion::{TimedSpec, curve, settle};
use crate::core::theme::ActiveTheme;
use crate::core::tokens::{ColorRole, Corners, MotionKey, date_input_modal as input, date_picker_modal as tk};
use crate::features::button::{Button, ButtonVariant};
use crate::features::dialog::Dialog;
use crate::features::divider::Divider;
use crate::features::icon_button::IconButton;
use crate::shared::elevation::shadows;
use crate::shared::geometry::{pill_outline, stroke_closed};
use crate::shared::icon::Icon;
use crate::shared::interaction::{ClickHandler, Surface, child_id, interactive, tab_stop, use_state};
use crate::shared::text::Typeset;
use crate::shared::tween::DualTrack;

pub use style::*;

pub use date::{Date, MONTHS, Selection, add_months, days_in_month, parse_date};

const WEEKDAYS: [&str; 7] = ["S", "M", "T", "W", "T", "F", "S"];

pub type SelectHandler = Rc<dyn Fn(Selection, &mut Window, &mut App)>;

/// Displayed month, year menu toggle, and transition tracks
struct View {
    year: i32,
    month: u32,
    years: bool,
    focused_day: Option<Date>,
    pending_day: Option<Date>,
    year_focus: Option<i32>,
    pending_year: bool,
    year_scroll: gpui::ScrollHandle,
    month_anim: DualTrack,
    month_dir: f32,
    years_anim: DualTrack,
}

#[derive(IntoElement)]
pub struct DatePicker {
    id: ElementId,
    selection: Selection,
    range: bool,
    today: Option<Date>,
    years: (i32, i32),
    docked: bool,
    on_select: Option<SelectHandler>,
}

impl DatePicker {
    pub fn new(id: impl Into<ElementId>, selection: Selection) -> Self {
        let range = matches!(selection, Selection::Range(..));
        Self { id: id.into(), selection, range, today: None, years: (1900, 2100), docked: true, on_select: None }
    }

    /// Pick a start and an end instead of one date
    pub fn range(mut self, range: bool) -> Self {
        self.range = range;
        self
    }

    /// The date marked as today, the system date by default
    pub fn today(mut self, today: Date) -> Self {
        self.today = Some(today);
        self
    }

    /// First and last year offered in the year menu
    pub fn years(mut self, first: i32, last: i32) -> Self {
        self.years = (first, last.max(first));
        self
    }

    /// Draw without the docked container, for use inside [`DatePickerDialog`]
    pub fn bare(mut self) -> Self {
        self.docked = false;
        self
    }

    pub fn on_select(mut self, f: impl Fn(Selection, &mut Window, &mut App) + 'static) -> Self {
        self.on_select = Some(Rc::new(f));
        self
    }
}

/// Shared presentation for the day and year buttons
struct CalendarCell {
    id: ElementId,
    label: SharedString,
    accessible_name: Option<SharedString>,
    selected: bool,
    size: (f32, f32),
    fill: Option<ColorRole>,
    today_outline: bool,
    text: ColorRole,
    on_select: Option<ClickHandler>,
}

impl CalendarCell {
    fn render(
        self,
        on_arrow: impl Fn(&gpui::KeyDownEvent, &mut Window, &mut App) + 'static,
        window: &mut Window,
        cx: &mut App,
    ) -> AnyElement {
        let Self { id, label, accessible_name, selected, size: (w, h), fill, today_outline, text, on_select } = self;
        let theme = cx.theme();
        let color = theme.color(text);
        let mut el = div()
            .id(id.clone())
            .role(gpui::Role::Button)
            .aria_selected(selected)
            .flex()
            .items_center()
            .justify_center()
            .w(px(w))
            .h(px(h))
            .text_color(color)
            .typeset(tk::DATE_LABEL_TEXT_FONT, &theme.typography)
            .child(label);
        if let Some(name) = accessible_name {
            el = el.aria_label(name);
        }
        if let Some(f) = fill {
            el = el.bg(theme.color(f));
        }
        if today_outline {
            // Painted as a path: a 1 dp quad border looks uneven on a circle at fractional scales
            let ring = theme.color(tk::DATE_TODAY_CONTAINER_OUTLINE_COLOR);
            let width = tk::DATE_TODAY_CONTAINER_OUTLINE_WIDTH;
            el = el.relative().child(
                canvas(|_, _, _| {}, move |b, _, window, _| stroke_closed(window, &pill_outline(b, width), width, ring))
                    .absolute()
                    .top_0()
                    .left_0()
                    .size_full(),
            );
        }
        let surface = Surface {
            style: theme.style,
            layer: color,
            corners: Corners::FULL,
            pressed: None,
            height: h,
            disabled: on_select.is_none(),
            focus_ring: Some(theme.color(ColorRole::Secondary)),
            elevation: None,
            outline: None,
        };
        if let Some(f) = on_select {
            el = el.cursor_pointer().on_click(move |e, w, cx| f(e, w, cx)).on_key_down(on_arrow);
        }
        interactive(el, id, surface, window, cx)
    }
}

fn arrow_step(event: &gpui::KeyDownEvent, columns: i32) -> Option<i32> {
    if event.keystroke.modifiers.modified() {
        return None;
    }
    match event.keystroke.key.as_str() {
        "left" => Some(-1),
        "right" => Some(1),
        "up" => Some(-columns),
        "down" => Some(columns),
        _ => None,
    }
}

impl RenderOnce for DatePicker {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let today = self.today.filter(|date| date.is_valid()).unwrap_or_else(Date::today);
        let start = self.selection.anchor().filter(|date| date.is_valid()).unwrap_or(today);
        let view = window.use_keyed_state(child_id(&self.id, "view"), cx, move |_, _| View {
            year: start.year,
            month: start.month,
            years: false,
            focused_day: None,
            pending_day: None,
            year_focus: None,
            pending_year: false,
            year_scroll: gpui::ScrollHandle::new(),
            month_anim: DualTrack::at(1.0),
            month_dir: 0.0,
            years_anim: DualTrack::at(0.0),
        });
        let style = cx.theme().style;
        let trans_spec = TimedSpec::symmetric(TRANSITION_MS, curve::FAST_OUT_SLOW_IN);
        let (year, month, years, focused_day, pending_day, month_t, month_dir, years_t, moving) = view.update(cx, |v, cx| {
            let mut m = v.month_anim.advance(style, 1.0, MotionKey::FastSpatial, settle::PROGRESS, trans_spec, cx);
            let y_target = if v.years { 1.0 } else { 0.0 };
            m |= v.years_anim.advance(style, y_target, MotionKey::FastSpatial, settle::PROGRESS, trans_spec, cx);
            (
                v.year,
                v.month,
                v.years,
                v.focused_day,
                v.pending_day,
                v.month_anim.value().clamp(0.0, 1.0),
                v.month_dir,
                v.years_anim.value().clamp(0.0, 1.0),
                m,
            )
        });
        if moving {
            window.request_animation_frame();
        }
        let a11y = window.is_a11y_active();
        let theme = cx.theme().clone();
        let typo = &theme.typography;
        let on_variant = theme.color(ColorRole::OnSurfaceVariant);

        // Month header: the year menu toggle, then previous and next
        let toggle_id = child_id(&self.id, "toggle");
        let toggle_focus = use_state(&toggle_id, window, cx).read(cx).focus.clone();
        let toggle = {
            let v = view.clone();
            let (first, last) = self.years;
            div()
                .id(toggle_id.clone())
                .role(gpui::Role::Button)
                .aria_label(format!("{} {}", MONTHS[month as usize - 1], year))
                .aria_expanded(years)
                .flex()
                .items_center()
                .gap(px(TOGGLE_ICON_SPACE))
                .px(px(TOGGLE_PADDING))
                .h(px(TOGGLE_HEIGHT))
                .rounded_full()
                .cursor_pointer()
                .text_color(on_variant)
                .typeset(crate::core::tokens::TypeRole::LabelLarge, typo)
                .child(format!("{} {}", MONTHS[month as usize - 1], year))
                .child(Icon::new("arrow_drop_down").size(18.0).color(on_variant).rotation(std::f32::consts::PI * years_t))
                .on_click(move |_, window, cx| {
                    v.update(cx, |v, cx| {
                        v.years = !v.years;
                        v.month_dir = 0.0;
                        v.month_anim.snap(0.0);
                        if v.years {
                            let focused = v.year.clamp(first, last);
                            v.year_focus = Some(focused);
                            v.year_scroll.scroll_to_item((i64::from(focused) - i64::from(first)) as usize);
                        }
                        cx.notify();
                    });
                    window.refresh();
                })
        };
        let toggle = interactive(
            toggle,
            toggle_id,
            Surface {
                style: theme.style,
                layer: on_variant,
                corners: Corners::FULL,
                pressed: None,
                height: TOGGLE_HEIGHT,
                disabled: false,
                focus_ring: Some(theme.color(ColorRole::Secondary)),
                elevation: None,
                outline: None,
            },
            window,
            cx,
        );
        let step = |delta: i32| {
            let v = view.clone();
            move |_: &ClickEvent, window: &mut Window, cx: &mut App| {
                v.update(cx, |v, cx| {
                    (v.year, v.month) = add_months(v.year, v.month, delta);
                    v.month_dir = delta.signum() as f32;
                    v.month_anim.snap(0.0);
                    cx.notify();
                });
                window.refresh();
            }
        };
        let mut nav = div().flex().items_center().h(px(NAV_HEIGHT)).px(px(SIDE_PADDING - 4.0)).child(toggle).child(div().flex_1());
        if !years {
            nav = nav
                .child(
                    IconButton::standard(child_id(&self.id, "prev"), "chevron_left").accessible_label("Previous month").on_click(step(-1)),
                )
                .child(IconButton::standard(child_id(&self.id, "next"), "chevron_right").accessible_label("Next month").on_click(step(1)));
        }

        let mut body = div().flex().flex_col().px(px(SIDE_PADDING)).overflow_hidden();
        if years {
            body = body.opacity(month_t.max(0.2));
            let (first, last) = self.years;
            let (year_stop, pending, scroll) = {
                let v = view.read(cx);
                (v.year_focus.unwrap_or(year.clamp(first, last)), v.pending_year, v.year_scroll.clone())
            };
            let mut grid =
                div().id(child_id(&self.id, "years-grid")).role(gpui::Role::Group).aria_label("Years").flex().flex_wrap().justify_center();
            for y in first..=last {
                let id = child_id(&self.id, format!("y{y}"));
                tab_stop(&id, y == year_stop, window, cx);
                if pending && y == year_stop {
                    let focus = use_state(&id, window, cx).read(cx).focus.clone();
                    window.focus(&focus, cx);
                    view.update(cx, |v, _| v.pending_year = false);
                }
                let v = view.clone();
                let year_keys = move |e: &gpui::KeyDownEvent, _: &mut Window, cx: &mut App| {
                    let Some(delta) = arrow_step(e, 3) else { return };
                    let next = y.saturating_add(delta).clamp(first, last);
                    v.update(cx, |v, cx| {
                        v.year_focus = Some(next);
                        v.pending_year = true;
                        v.year_scroll.scroll_to_item((i64::from(next) - i64::from(first)) as usize);
                        cx.notify();
                    });
                    cx.stop_propagation();
                };
                let selected = y == year;
                let v = view.clone();
                let toggle_focus = toggle_focus.clone();
                let pick: ClickHandler = Rc::new(move |_, window, cx| {
                    window.focus(&toggle_focus, cx);
                    v.update(cx, |v, cx| {
                        v.year = y;
                        v.years = false;
                        cx.notify();
                    })
                });
                let (fill, text) = if selected {
                    (Some(tk::YEAR_SELECTED_CONTAINER_COLOR), tk::YEAR_SELECTED_LABEL_TEXT_COLOR)
                } else {
                    let slide_x = (1.0 - month_t) * MONTH_SLIDE_DP * month_dir;
                    body = body.opacity(month_t.max(0.25)).ml(px(slide_x));
                    (None, tk::YEAR_UNSELECTED_LABEL_TEXT_COLOR)
                };
                let label: SharedString = y.to_string().into();
                let cell = CalendarCell {
                    id,
                    accessible_name: a11y.then(|| label.clone()),
                    label,
                    selected,
                    size: (tk::YEAR_CONTAINER_WIDTH, tk::YEAR_CONTAINER_HEIGHT),
                    fill,
                    today_outline: y == today.year && !selected,
                    text,
                    on_select: Some(pick),
                };
                grid = grid.child(
                    div()
                        .flex()
                        .justify_center()
                        .w(px(YEAR_COLUMN_WIDTH))
                        .py(px(YEAR_VERTICAL_PADDING))
                        .child(cell.render(year_keys, window, cx)),
                );
            }
            body = body.child(
                div()
                    .h(px(YEAR_GRID_HEIGHT))
                    .child(crate::shared::scroll::SmoothScroll::vertical(child_id(&self.id, "years")).handle(scroll).child(grid)),
            );
        } else {
            let slide_x = (1.0 - month_t) * MONTH_SLIDE_DP * month_dir;
            body = body.relative().left(px(slide_x)).opacity(month_t.max(0.2));
            let weekdays = WEEKDAYS.iter().map(|d| {
                div()
                    .flex()
                    .items_center()
                    .justify_center()
                    .w(px(CELL))
                    .h(px(CELL))
                    .text_color(theme.color(tk::WEEKDAYS_LABEL_TEXT_COLOR))
                    .typeset(tk::WEEKDAYS_LABEL_TEXT_FONT, typo)
                    .child(*d)
            });
            body = body.child(div().flex().children(weekdays));
            let first = Date::new(year, month, 1);
            let lead = first.weekday();
            let len = days_in_month(year, month);
            let day_tab = focused_day
                .filter(|d| (d.year, d.month) == (year, month))
                .or_else(|| ((start.year, start.month) == (year, month)).then_some(start))
                .unwrap_or(first);
            let band = theme.color(tk::RANGE_SELECTION_ACTIVE_INDICATOR_CONTAINER_COLOR);
            let mut row = div().flex();
            for cell in 0..(lead + len as usize).div_ceil(7) * 7 {
                if cell < lead || cell >= lead + len as usize {
                    row = row.child(div().w(px(CELL)).h(px(CELL)));
                } else {
                    let slide_x = (1.0 - month_t) * MONTH_SLIDE_DP * month_dir;
                    body = body.opacity(month_t.max(0.25)).ml(px(slide_x));
                    let d = Date::new(year, month, (cell - lead + 1) as u32);
                    let (selected, in_range, band_side) = match self.selection {
                        Selection::Single(s) => (s == d, false, None),
                        Selection::Range(a, b) => {
                            let end = b.unwrap_or(a);
                            let ends = d == a || d == end;
                            let inside = b.is_some() && d > a && d < end;
                            // The band runs from the middle of one end to the middle of the other
                            let side = match (b.is_some() && a != end, d == a, d == end) {
                                (true, true, false) => Some(true),
                                (true, false, true) => Some(false),
                                _ => None,
                            };
                            (ends, inside, side)
                        }
                        Selection::None => (false, false, None),
                    };
                    let (fill, text) = if selected {
                        (Some(tk::DATE_SELECTED_CONTAINER_COLOR), tk::DATE_SELECTED_LABEL_TEXT_COLOR)
                    } else if in_range {
                        (None, tk::SELECTION_DATE_IN_RANGE_RANGE_LABEL_TEXT_COLOR)
                    } else if d == today {
                        (None, tk::DATE_TODAY_LABEL_TEXT_COLOR)
                    } else {
                        let slide_x = (1.0 - month_t) * MONTH_SLIDE_DP * month_dir;
                        body = body.opacity(month_t.max(0.25)).ml(px(slide_x));
                        (None, tk::DATE_UNSELECTED_LABEL_TEXT_COLOR)
                    };
                    let day_id = child_id(&self.id, format!("{year}-{month}-{}", d.day));
                    let pick = self.on_select.clone().map(|f| {
                        tab_stop(&day_id, d == day_tab, window, cx);
                        if pending_day == Some(d) {
                            let focus = use_state(&day_id, window, cx).read(cx).focus.clone();
                            window.focus(&focus, cx);
                            view.update(cx, |v, _| v.pending_day = None);
                        }
                        let (sel, range) = (self.selection, self.range);
                        let view = view.clone();
                        Rc::new(move |_: &ClickEvent, w: &mut Window, cx: &mut App| {
                            view.update(cx, |v, cx| {
                                v.focused_day = Some(d);
                                cx.notify();
                            });
                            f(sel.pick(d, range), w, cx);
                        }) as ClickHandler
                    });
                    let view = view.clone();
                    let day_keys = move |event: &gpui::KeyDownEvent, _: &mut Window, cx: &mut App| {
                        let Some(delta) = arrow_step(event, 7) else { return };
                        let next = Date::from_days(d.days() + i64::from(delta));
                        view.update(cx, |v, cx| {
                            (v.year, v.month) = (next.year, next.month);
                            v.focused_day = Some(next);
                            v.pending_day = Some(next);
                            cx.notify();
                        });
                        cx.stop_propagation();
                    };
                    let mut wrap = div().relative().flex().items_center().justify_center().w(px(CELL)).h(px(CELL));
                    let bh = tk::RANGE_SELECTION_ACTIVE_INDICATOR_CONTAINER_HEIGHT;
                    let top = (CELL - bh) / 2.0;
                    if in_range {
                        wrap = wrap.child(div().absolute().left_0().right_0().top(px(top)).h(px(bh)).bg(band));
                    }
                    match band_side {
                        Some(true) => wrap = wrap.child(div().absolute().left(px(CELL / 2.0)).right_0().top(px(top)).h(px(bh)).bg(band)),
                        Some(false) => wrap = wrap.child(div().absolute().left_0().right(px(CELL / 2.0)).top(px(top)).h(px(bh)).bg(band)),
                        None => {}
                    }
                    let cell = CalendarCell {
                        id: day_id,
                        label: d.day.to_string().into(),
                        accessible_name: a11y.then(|| d.accessible_name().into()),
                        selected: selected || in_range,
                        size: (tk::DATE_CONTAINER_WIDTH, tk::DATE_CONTAINER_HEIGHT),
                        fill,
                        today_outline: d == today && !selected,
                        text,
                        on_select: pick,
                    };
                    row = row.child(wrap.child(div().relative().child(cell.render(day_keys, window, cx))));
                }
                if cell % 7 == 6 {
                    body = body.child(row);
                    row = div().flex();
                }
            }
        }
        let mut el = div().id(self.id.clone()).flex().flex_col().w(px(tk::CONTAINER_WIDTH)).pb(px(SIDE_PADDING)).child(nav).child(body);
        if self.docked {
            el = el
                .rounded(px(DOCKED_SHAPE.corners().top_start))
                .bg(theme.color(tk::CONTAINER_COLOR))
                .shadow(shadows(tk::CONTAINER_ELEVATION, theme.colors.shadow));
        }
        el
    }
}

/// The modal date picker, in calendar or input mode
#[derive(IntoElement)]
pub struct DatePickerDialog {
    id: ElementId,
    open: bool,
    selection: Selection,
    range: bool,
    today: Option<Date>,
    input: Option<AnyElement>,
    on_mode: Option<ClickHandler>,
    on_select: Option<SelectHandler>,
    on_cancel: Option<ClickHandler>,
    on_confirm: Option<ClickHandler>,
}

impl DatePickerDialog {
    pub fn new(id: impl Into<ElementId>, open: bool, selection: Selection) -> Self {
        Self {
            id: id.into(),
            open,
            selection,
            range: matches!(selection, Selection::Range(..)),
            today: None,
            input: None,
            on_mode: None,
            on_select: None,
            on_cancel: None,
            on_confirm: None,
        }
    }

    pub fn range(mut self, range: bool) -> Self {
        self.range = range;
        self
    }

    pub fn today(mut self, today: Date) -> Self {
        self.today = Some(today);
        self
    }

    /// Input mode: show this text field (an app-owned `TextField` entity) instead of the calendar
    pub fn input<T: 'static>(mut self, field: Entity<T>) -> Self
    where
        Entity<T>: IntoElement,
    {
        self.input = Some(field.into_any_element());
        self
    }

    /// Called by the header button that switches between calendar and input
    pub fn on_mode(mut self, f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_mode = Some(Rc::new(f));
        self
    }

    pub fn on_select(mut self, f: impl Fn(Selection, &mut Window, &mut App) + 'static) -> Self {
        self.on_select = Some(Rc::new(f));
        self
    }

    /// Cancel, a click on the scrim, or Escape
    pub fn on_cancel(mut self, f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_cancel = Some(Rc::new(f));
        self
    }

    pub fn on_confirm(mut self, f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_confirm = Some(Rc::new(f));
        self
    }
}

impl RenderOnce for DatePickerDialog {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme().clone();
        let typo = &theme.typography;
        let inputting = self.input.is_some();
        let headline = match self.selection {
            Selection::None => {
                if self.range {
                    "Start – End".to_string()
                } else {
                    "Select date".to_string()
                }
            }
            Selection::Single(d) => d.headline(),
            Selection::Range(a, b) => format!("{} – {}", a.headline(), b.map_or("End".to_string(), |b| b.headline())),
        };
        let supporting = if self.range {
            "Select dates"
        } else if inputting {
            "Enter date"
        } else {
            "Select date"
        };
        let mut mode = IconButton::standard(child_id(&self.id, "mode"), if inputting { "calendar_today" } else { "edit" });
        if let Some(f) = self.on_mode.clone() {
            mode = mode.on_click(move |e, w, cx| f(e, w, cx));
        }
        let header = div()
            .flex()
            .flex_col()
            .justify_between()
            .h(px(tk::HEADER_CONTAINER_HEIGHT))
            .pl(px(HEADER_START))
            .pr(px(SIDE_PADDING))
            .pt(px(HEADER_TOP))
            .pb(px(HEADER_BOTTOM))
            .child(
                div()
                    .text_color(theme.color(tk::HEADER_SUPPORTING_TEXT_COLOR))
                    .typeset(tk::HEADER_SUPPORTING_TEXT_FONT, typo)
                    .child(supporting),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .child(
                        div()
                            .flex_1()
                            .text_color(theme.color(tk::HEADER_HEADLINE_COLOR))
                            .typeset(if self.range { tk::RANGE_SELECTION_HEADER_HEADLINE_FONT } else { tk::HEADER_HEADLINE_FONT }, typo)
                            .child(headline),
                    )
                    .child(mode),
            );
        let body: AnyElement = match self.input {
            Some(field) => div().px(px(HEADER_START)).pt(px(INPUT_TOP)).pb(px(INPUT_BOTTOM)).child(field).into_any_element(),
            None => {
                let mut picker = DatePicker::new(child_id(&self.id, "calendar"), self.selection).range(self.range).bare();
                if let Some(t) = self.today {
                    picker = picker.today(t);
                }
                if let Some(f) = self.on_select.clone() {
                    picker = picker.on_select(move |s, w, cx| f(s, w, cx));
                }
                picker.into_any_element()
            }
        };
        let width = if inputting { input::CONTAINER_WIDTH } else { tk::CONTAINER_WIDTH };
        let actions = {
            let mut cancel = Button::new(child_id(&self.id, "cancel"), "Cancel", ButtonVariant::Text).content_color(ColorRole::Primary);
            if let Some(f) = self.on_cancel.clone() {
                cancel = cancel.on_click(move |e, w, cx| f(e, w, cx));
            }
            let mut ok = Button::new(child_id(&self.id, "ok"), "OK", ButtonVariant::Text).content_color(ColorRole::Primary);
            if let Some(f) = self.on_confirm.clone() {
                ok = ok.on_click(move |e, w, cx| f(e, w, cx));
            }
            div().flex().justify_end().gap(px(ACTION_SPACE)).px(px(SIDE_PADDING)).pb(px(SIDE_PADDING)).child(cancel).child(ok)
        };
        let content = div().flex().flex_col().w(px(width)).child(header).child(Divider::horizontal()).child(body).child(actions);
        let mut dialog = Dialog::new(self.id.clone(), self.open).bare().child(content);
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
    fn civil_days_round_trip_and_weekdays() {
        assert_eq!(Date::new(1970, 1, 1).days(), 0);
        assert_eq!(Date::new(2000, 3, 1).days(), 11017);
        for d in [-1000i64, 0, 11016, 20000, 739000] {
            assert_eq!(Date::from_days(d).days(), d);
        }
        // 2026-11-10 is a Tuesday
        assert_eq!(Date::new(2026, 11, 10).weekday(), 2);
        assert_eq!(Date::new(2026, 11, 10).headline(), "Tue, Nov 10");
    }

    #[test]
    fn months_and_parsing() {
        assert_eq!(days_in_month(2024, 2), 29);
        assert_eq!(days_in_month(1900, 2), 28);
        assert_eq!(add_months(2026, 12, 1), (2027, 1));
        assert_eq!(add_months(2026, 1, -1), (2025, 12));
        assert_eq!(parse_date("02/29/2024"), Some(Date::new(2024, 2, 29)));
        assert_eq!(parse_date("02/30/2024"), None);
        assert_eq!(parse_date("13/01/2024"), None);
    }

    #[test]
    fn range_picks_start_then_end() {
        let a = Date::new(2026, 11, 3);
        let b = Date::new(2026, 11, 9);
        let s = Selection::None.pick(a, true);
        assert_eq!(s, Selection::Range(a, None));
        assert_eq!(s.pick(b, true), Selection::Range(a, Some(b)));
        // An earlier date restarts the range
        assert_eq!(Selection::Range(b, None).pick(a, true), Selection::Range(a, None));
        assert_eq!(Selection::Range(a, Some(b)).pick(b, true), Selection::Range(b, None));
    }
}
