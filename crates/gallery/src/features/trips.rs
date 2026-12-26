//! Trips: plan and book a stay
//!
//! The form uses outlined and filled text fields with icons, affixes, a counter, an error and a
//! disabled field, input chips for travelers, radio buttons for the stay type, filter and
//! suggestion chips, and a range slider for the budget. The summary pane holds a docked range
//! date picker, an elevated card with the date and time picker dialogs behind its rows, a
//! checkbox with a persistent rich tooltip, and a split button (a filled button in baseline)
//! beside an outlined toggle button

use gpui::{
    AnyElement, App, Context, InteractiveElement, IntoElement, ParentElement, SharedString, StatefulInteractiveElement, Styled, Window,
    div, px,
};
use material_gpui::core::tokens::date_picker_modal;
use material_gpui::features::app_bar::TopAppBar;
use material_gpui::features::card::{Card, CardVariant};
use material_gpui::features::checkbox::Checkbox;
use material_gpui::features::chip::Chip;
use material_gpui::features::data_table::{DataColumn, DataRow, DataTable, Pagination};
use material_gpui::features::date_picker::{Date, DatePicker, DatePickerDialog, MONTHS, Selection, parse_date};
use material_gpui::features::divider::Divider;
use material_gpui::features::icon_button::IconButton;
use material_gpui::features::list::{Leading, List, ListItem, Trailing};
use material_gpui::features::menu::{DropdownMenu, Menu, MenuItem};
use material_gpui::features::radio_button::RadioButton;
use material_gpui::features::scroll_field::{ScrollField, ScrollFieldSize};
use material_gpui::features::slider::Slider;
use material_gpui::features::split_button::SplitButton;
use material_gpui::features::stepper::{Step, StepState, Stepper, StepperOrientation};
use material_gpui::features::time_picker::{Time, TimePicker, TimePickerDialog};
use material_gpui::features::tooltip::Tooltip;
use material_gpui::prelude::*;

use super::images::{caption, picture};
use super::settings::time_label;
use super::space;
use super::{Demo, Inputs, Snack, TODAY, scroll_linked_layout, set, slide, text};
use crate::app::Gallery;

const TRAVELERS: [&str; 3] = ["Ada", "Grace", "Linus"];
const STAYS: [(&str, &str, f32); 3] = [
    ("Hotel room", "Private room with breakfast", 180.0),
    ("Entire home", "Machiya townhouse, sleeps 4", 240.0),
    ("Ryokan", "Tatami room with onsen", 310.0),
];
const AMENITIES: [&str; 5] = ["Wi-Fi", "Breakfast", "Kitchen", "Parking", "Pet friendly"];
const IDEAS: [&str; 3] = ["Temples", "Food tours", "Day trip to Nara"];
const FLIGHTS: [(&str, &str, &str, u32); 6] = [
    ("ANA NH105", "09:15", "11h 10m", 780),
    ("JAL JL061", "11:40", "11h 35m", 820),
    ("United UA837", "13:20", "11h 25m", 740),
    ("ZIPAIR ZG25", "15:05", "11h 50m", 590),
    ("Singapore SQ11", "17:30", "11h 15m", 890),
    ("Delta DL167", "21:10", "11h 45m", 760),
];

fn short(d: Date) -> String {
    format!("{} {}", &MONTHS[(d.month - 1) as usize][..3], d.day)
}

fn section(label: &'static str, theme: &Theme) -> gpui::Div {
    text(TypeRole::TitleMedium, ColorRole::OnSurface, label, theme).pt(px(8.0))
}

fn on_selection(
    cx: &mut Context<Gallery>,
    f: impl Fn(&mut Demo, Selection) + 'static,
) -> impl Fn(Selection, &mut Window, &mut App) + 'static {
    let l = cx.listener(move |this, s: &Selection, _, cx| {
        f(&mut this.demo, *s);
        cx.notify();
    });
    move |s, w, cx| l(&s, w, cx)
}

fn on_time(cx: &mut Context<Gallery>, f: impl Fn(&mut Demo, Time) + 'static) -> impl Fn(Time, &mut Window, &mut App) + 'static {
    let l = cx.listener(move |this, t: &Time, _, cx| {
        f(&mut this.demo, *t);
        cx.notify();
    });
    move |t, w, cx| l(&t, w, cx)
}

pub fn scene(demo: &Demo, inputs: &Inputs, window: &mut Window, cx: &mut Context<Gallery>) -> AnyElement {
    let theme = cx.theme().clone();
    let expressive = theme.style.is_expressive();
    let saved = demo.trip_saved;

    let bar = TopAppBar::center_aligned("trips-bar", "Plan a trip")
        .navigation(IconButton::standard("trips-back", "arrow_back"))
        .action(IconButton::standard("trips-fav", "favorite").toggle(saved).on_click(set(cx, move |d| d.trip_saved = !saved)))
        .action(IconButton::standard("trips-share", "share"));

    let travelers = TRAVELERS
        .into_iter()
        .enumerate()
        .filter(|(i, _)| demo.travelers_removed & (1 << i) == 0)
        .map(|(i, name)| {
            Chip::input(("traveler", i), name)
                .selected(i == 0)
                .on_remove(set(cx, move |d| d.travelers_removed |= 1 << i))
                .into_any_element()
        })
        .collect::<Vec<_>>();
    let add = Button::text("traveler-add", "Add").icon("person_add").on_click(set(cx, |d| d.travelers_removed = 0)).into_any_element();
    let stays: Vec<_> = STAYS
        .into_iter()
        .enumerate()
        .map(|(i, (h, s, price))| {
            ListItem::new(("stay", i), h)
                .supporting(s, 1)
                .leading(Leading::Element(
                    RadioButton::new(("stay-radio", i), demo.room == i)
                        .accessible_label(h)
                        .on_click(set(cx, move |d| d.room = i))
                        .into_any_element(),
                ))
                .trailing(Trailing::Text(format!("${price:.0}").into()))
                .on_click(set(cx, move |d| d.room = i))
                .selected(demo.room == i)
        })
        .collect();
    let amenities = AMENITIES
        .into_iter()
        .enumerate()
        .map(|(i, a)| Chip::filter(("amenity", i), a, demo.amenities & (1 << i) != 0).on_click(set(cx, move |d| d.amenities ^= 1 << i)))
        .collect::<Vec<_>>();
    let ideas = IDEAS.into_iter().enumerate().map(|(i, a)| Chip::suggestion(("idea", i), a).elevated(true).on_click(|_, _, _| {}));
    let budget = Slider::range("budget", demo.budget.0, demo.budget.1)
        .accessible_label("Budget")
        .bounds(50.0, 400.0)
        .value_indicator(true)
        .format(|v| SharedString::from(format!("${v:.0}")))
        .fill(true)
        .on_change(slide(cx, |d, v| d.budget = (v[0], v[1])));

    let rooms_change = cx.listener(|this, idx: &usize, _, cx| {
        this.demo.trip_rooms = idx + 1;
        cx.notify();
    });
    let rooms_scroll = ScrollField::range("trip-rooms", 1, 6, 0, demo.trip_rooms as i32)
        .size(ScrollFieldSize::Small)
        .label("Rooms")
        .accessible_label("Rooms")
        .on_change(move |idx, w, cx| rooms_change(&idx, w, cx));
    let step_state = |i: usize| {
        if i < demo.trip_step {
            StepState::Complete
        } else if i == demo.trip_step {
            StepState::Editing
        } else {
            StepState::Indexed
        }
    };
    let trip_stepper = Stepper::new("trip-stepper", demo.trip_step)
        .orientation(StepperOrientation::Horizontal)
        .step(Step::new("Details").subtitle("Stay & dates").state(step_state(0)).content(text(
            TypeRole::BodySmall,
            ColorRole::OnSurfaceVariant,
            "Choose travelers, room type, and nightly budget below.",
            &theme,
        )))
        .step(Step::new("Flights").subtitle("Compare fares").state(step_state(1)).content(text(
            TypeRole::BodySmall,
            ColorRole::OnSurfaceVariant,
            "Sort fares by airline or price and select your preferred itinerary.",
            &theme,
        )))
        .step(Step::new("Confirm").subtitle("Review total").state(step_state(2)).content(text(
            TypeRole::BodySmall,
            ColorRole::OnSurfaceVariant,
            "Accept the cancellation policy in the summary card to complete booking.",
            &theme,
        )))
        .on_step_tapped(super::pick(cx, |d, i| d.trip_step = i))
        .on_step_continue(set(cx, |d| d.trip_step = (d.trip_step + 1).min(2)))
        .on_step_cancel(set(cx, |d| d.trip_step = d.trip_step.saturating_sub(1)));

    let mut flight_order: Vec<usize> = (0..FLIGHTS.len()).collect();
    if let Some(col) = demo.flight_sort_col {
        flight_order.sort_by(|&a, &b| {
            let ord = match col {
                0 => FLIGHTS[a].0.cmp(FLIGHTS[b].0),
                1 => FLIGHTS[a].1.cmp(FLIGHTS[b].1),
                2 => FLIGHTS[a].2.cmp(FLIGHTS[b].2),
                _ => FLIGHTS[a].3.cmp(&FLIGHTS[b].3),
            };
            if demo.flight_sort_asc { ord } else { ord.reverse() }
        });
    }
    let page_size = 3usize;
    let start = (demo.flight_page * page_size).min(flight_order.len());
    let visible_flights: Vec<usize> = flight_order.iter().copied().skip(start).take(page_size).collect();
    let visible_for_select = visible_flights.clone();
    let visible_for_all = visible_flights.clone();
    let flight_table = DataTable::new("trip-flights-table")
        .selectable(true)
        .sort(demo.flight_sort_col, demo.flight_sort_asc)
        .columns([
            DataColumn::new("Airline").sortable(true).min_width(130.0),
            DataColumn::new("Depart").sortable(true).min_width(90.0),
            DataColumn::new("Duration").sortable(true).min_width(96.0),
            DataColumn::new("Fare").numeric(true).sortable(true).min_width(84.0),
        ])
        .rows(visible_flights.iter().map(|&idx| {
            let (airline, dep, dur, fare) = FLIGHTS[idx];
            DataRow::new([airline.to_string(), dep.to_string(), dur.to_string(), format!("${fare}")])
                .selected(demo.flight_selected & (1 << idx) != 0)
        }))
        .pagination(Pagination::new(demo.flight_page, page_size, FLIGHTS.len()))
        .on_sort({
            let l = cx.listener(|this, (col, asc): &(usize, bool), _, cx| {
                this.demo.flight_sort_col = Some(*col);
                this.demo.flight_sort_asc = *asc;
                cx.notify();
            });
            move |c, a, w, cx| l(&(c, a), w, cx)
        })
        .on_row_select({
            let l = cx.listener(move |this, (row_i, on): &(usize, bool), _, cx| {
                if let Some(&orig) = visible_for_select.get(*row_i) {
                    if *on {
                        this.demo.flight_selected |= 1 << orig;
                    } else {
                        this.demo.flight_selected &= !(1 << orig);
                    }
                    cx.notify();
                }
            });
            move |r, on, w, cx| l(&(r, on), w, cx)
        })
        .on_select_all({
            let l = cx.listener(move |this, on: &bool, _, cx| {
                for &orig in &visible_for_all {
                    if *on {
                        this.demo.flight_selected |= 1 << orig;
                    } else {
                        this.demo.flight_selected &= !(1 << orig);
                    }
                }
                cx.notify();
            });
            move |on, w, cx| l(&on, w, cx)
        })
        .on_page_change(super::pick(cx, |d, p| d.flight_page = p));

    let hero_r = ShapeKey::CornerLarge.corners().top_start;
    let destination_preview = div()
        .relative()
        .w_full()
        .h(px(136.0))
        .rounded(px(hero_r))
        .overflow_hidden()
        .child(picture("memory-lake", 2, "water", 48.0, &theme).absolute().inset_0().rounded(px(hero_r)))
        .child(caption("Featured · Kyoto & Lake Annecy", TypeRole::TitleSmall, hero_r, space::GROUP, &theme));

    let form = div()
        .flex()
        .flex_col()
        .gap(px(space::GROUP))
        .w_full()
        .max_w(px(520.0))
        .flex_none()
        .child(trip_stepper)
        .child(destination_preview)
        .child(inputs.destination.clone())
        .child(
            div()
                .flex()
                .gap(px(space::GROUP))
                .child(div().flex_1().min_w_0().max_w(px(180.0)).child(inputs.guests.clone()))
                .child(div().flex_1().min_w_0().child(inputs.budget.clone())),
        )
        .child(section("Travelers", &theme))
        .child(div().flex().flex_wrap().items_center().gap(px(space::ITEM)).children(travelers).child(add))
        .child(section("Stay", &theme))
        .child(
            div()
                .flex()
                .items_start()
                .gap(px(space::GROUP))
                .child(div().flex_1().min_w_0().child(List::new("stays").items(stays)))
                .child(rooms_scroll),
        )
        .child(section("Flights", &theme))
        .child(flight_table)
        .child(section("Amenities", &theme))
        .child(div().flex().flex_wrap().gap(px(space::ITEM)).children(amenities))
        .child(div().flex().flex_wrap().gap(px(space::ITEM)).children(ideas))
        .child(section("Price per night", &theme))
        .child(div().pt(px(24.0)).child(budget))
        .child(section("Details", &theme))
        .child(inputs.notes.clone())
        .child(
            div()
                .flex()
                .gap(px(space::GROUP))
                .child(div().flex_1().child(inputs.promo.clone()))
                .child(div().flex_1().child(inputs.loyalty.clone())),
        );

    let dates = DatePicker::new("stay-dates", demo.stay).range(true).today(TODAY).on_select(on_selection(cx, |d, s| d.stay = s));
    let (nights, stay_label) = match demo.stay {
        Selection::Range(a, Some(b)) => ((b.days() - a.days()).max(0) as u32, format!("{} – {}", short(a), short(b))),
        Selection::Range(a, None) | Selection::Single(a) => (0, format!("From {}", short(a))),
        Selection::None => (0, "Pick dates".into()),
    };
    let rate = STAYS[demo.room].2;
    let flight = match demo.flight {
        Selection::Single(d) | Selection::Range(d, _) => short(d),
        Selection::None => "Not set".into(),
    };
    let row = |label: &'static str, value: AnyElement, theme: &Theme| {
        div()
            .flex()
            .items_center()
            .justify_between()
            .gap(px(space::GROUP))
            .child(text(TypeRole::BodyLarge, ColorRole::OnSurfaceVariant, label, theme))
            .child(value)
    };
    let terms_tip = Tooltip::rich("terms-tip", "Free cancellation until 48 hours before check-in, then the first night is charged")
        .subhead("Cancellation policy")
        .action("Got it", |_, _, _| {})
        .persistent(true)
        .child(IconButton::standard("terms-info", "info"));
    let terms = div()
        .flex()
        .items_center()
        .gap(px(4.0))
        .child(Checkbox::checked("terms", demo.terms).accessible_label("Accept booking terms").on_click(set(cx, |d| d.terms = !d.terms)))
        .child(div().flex_1().child(text(TypeRole::BodyMedium, ColorRole::OnSurface, "I accept the cancellation policy", &theme)))
        .child(terms_tip);
    let book = set(cx, |d| {
        if d.terms {
            d.snackbar = Some(Snack::Booked);
        }
    });
    let book_open = demo.book_menu;
    let primary: AnyElement = if expressive {
        let split = SplitButton::new("book", "Book now")
            .size(ButtonSize::Medium)
            .disabled(!demo.terms)
            .open(book_open)
            .on_click(book)
            .on_toggle(set(cx, move |d| d.book_menu = !book_open));
        let menu = Menu::new("book-menu")
            .item(MenuItem::new("book-later", "Book, pay later").leading_icon("schedule").on_click(set(cx, |d| {
                d.book_menu = false;
                d.snackbar = Some(Snack::Booked);
            })))
            .item(MenuItem::new("book-hold", "Hold for 24 hours").leading_icon("bookmark").on_click(set(cx, |d| d.book_menu = false)));
        DropdownMenu::new("book-dropdown", book_open)
            .trigger(split)
            .menu(menu)
            .on_dismiss(set(cx, |d| d.book_menu = false))
            .into_any_element()
    } else {
        Button::filled("book", "Book now").icon("check").disabled(!demo.terms).on_click(book).into_any_element()
    };
    // No icon: beside the medium split button it would not fit the 360 dp column, and the label
    // and toggle shape already show the state
    let mut save = Button::outlined("save-trip", if saved { "Saved" } else { "Save" }).on_click(set(cx, move |d| d.trip_saved = !saved));
    if expressive {
        save = save.toggle(saved).size(ButtonSize::Medium);
    }
    let summary = Card::new("summary", CardVariant::Elevated).child(
        div()
            .flex()
            .flex_col()
            .gap(px(12.0))
            .p(px(16.0))
            .child(text(TypeRole::TitleLarge, ColorRole::OnSurface, inputs.destination.read(cx).text(cx).to_string(), &theme))
            .child(row("Stay", text(TypeRole::LabelLarge, ColorRole::OnSurface, stay_label, &theme).into_any_element(), &theme))
            .child(row(
                "Flight",
                Button::text("flight-change", flight)
                    .icon("flight_takeoff")
                    .on_click(set(cx, |d| d.flight_dialog = true))
                    .into_any_element(),
                &theme,
            ))
            .child(row(
                "Arrival",
                Button::text("arrival-change", time_label(demo.arrival))
                    .icon("schedule")
                    .on_click(set(cx, |d| d.arrival_dialog = true))
                    .into_any_element(),
                &theme,
            ))
            .child(Divider::horizontal())
            .child(row(
                "Total",
                text(TypeRole::TitleMedium, ColorRole::OnSurface, format!("${:.0}", rate * nights as f32), &theme).into_any_element(),
                &theme,
            ))
            .child(text(TypeRole::BodySmall, ColorRole::OnSurfaceVariant, format!("{nights} nights at ${rate:.0}"), &theme))
            .child(terms)
            .child(div().flex().flex_wrap().items_center().gap(px(space::ITEM)).child(primary).child(save)),
    );
    let side = div()
        .flex()
        .flex_col()
        .gap(px(space::GROUP))
        .w_full()
        .max_w(px(date_picker_modal::CONTAINER_WIDTH))
        .flex_none()
        .child(div().id("trips-calendar-scroll").w_full().overflow_x_scroll().child(dates))
        .child(summary);

    let body = div()
        .flex()
        .flex_wrap()
        .justify_center()
        .items_start()
        .gap(px(space::SECTION))
        .px(px(space::PANE))
        .pt(px(space::ITEM))
        .pb(px(space::SECTION))
        .child(form)
        .child(side);

    let field = inputs.flight_date.clone();
    let confirm = cx.listener(move |this, _, _, cx| {
        if this.demo.flight_input
            && let Some(d) = parse_date(field.read(cx).text(cx))
        {
            this.demo.flight = Selection::Single(d);
        }
        this.demo.flight_dialog = false;
        cx.notify();
    });
    let mut flight_dialog = DatePickerDialog::new("flight-dialog", demo.flight_dialog, demo.flight)
        .today(TODAY)
        .on_select(on_selection(cx, |d, s| d.flight = s))
        .on_mode(set(cx, |d| d.flight_input = !d.flight_input))
        .on_cancel(set(cx, |d| d.flight_dialog = false))
        .on_confirm(confirm);
    if demo.flight_input {
        flight_dialog = flight_dialog.input(inputs.flight_date.clone());
    }
    let arrival = TimePickerDialog::new(
        "arrival-dialog",
        demo.arrival_dialog,
        TimePicker::new("arrival-picker", demo.arrival)
            .input_mode(demo.arrival_input)
            .scroll_mode(expressive && !demo.arrival_input)
            .h24(true)
            .on_change(on_time(cx, |d, t| d.arrival = t)),
    )
    .on_mode(set(cx, |d| d.arrival_input = !d.arrival_input))
    .on_cancel(set(cx, |d| d.arrival_dialog = false))
    .on_confirm(set(cx, |d| d.arrival_dialog = false));

    div()
        .size_full()
        .child(scroll_linked_layout("trips-scroll", bar, body, window, cx))
        .child(flight_dialog)
        .child(arrival)
        .into_any_element()
}
