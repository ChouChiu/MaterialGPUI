//! Settings: grouped preferences
//!
//! A large top app bar over lists of switches (with icons on Wi-Fi), checkboxes and radio
//! buttons, sliders with stops and inset icons, multi-select segmented buttons, a dropdown
//! menu, dividers between groups and an outlined storage card with linear progress. Bedtime
//! opens the time picker dialog, reset asks in a dialog with an icon and help opens a standard
//! side sheet beside the content. The dark theme switch drives the real theme

use gpui::{AnyElement, App, Context, ElementId, IntoElement, ParentElement, SharedString, Styled, Window, div, px};
use material_gpui::core::motion::{TimedSpec, curve};
use material_gpui::core::tokens::MotionKey;
use material_gpui::features::app_bar::TopAppBar;
use material_gpui::features::card::{Card, CardVariant};
use material_gpui::features::checkbox::Checkbox;
use material_gpui::features::dialog::Dialog;
use material_gpui::features::divider::Divider;
use material_gpui::features::icon_button::IconButton;
use material_gpui::features::list::{ExpandableListItem, Leading, List, ListItem, Trailing};
use material_gpui::features::menu::{DropdownMenu, Menu, MenuItem};
use material_gpui::features::progress_indicator::LinearProgress;
use material_gpui::features::radio_button::RadioButton;
use material_gpui::features::segmented_button::{Segment, SegmentedButtons};
use material_gpui::features::side_sheet::SideSheet;
use material_gpui::features::slider::{Slider, SliderSize};
use material_gpui::features::switch::Switch;
use material_gpui::features::time_picker::{Time, TimePicker, TimePickerDialog};
use material_gpui::prelude::*;
use material_gpui::shared::icon::Icon;
use material_gpui::shared::presence::style_presence;

use super::space;
use super::{Demo, Inputs, Snack, layout, set, slide, text};
use crate::app::Gallery;

const LANGUAGES: [&str; 4] = ["English", "Deutsch", "日本語", "中文"];
const TEXT_SIZES: [&str; 5] = ["Smallest", "Small", "Default", "Large", "Largest"];

pub fn time_label(t: Time) -> SharedString {
    let h = match t.hour % 12 {
        0 => 12,
        h => h,
    };
    format!("{h}:{:02} {}", t.minute, if t.is_pm() { "PM" } else { "AM" }).into()
}

/// A list subheader: title small in primary, as the spec styles list section labels
fn subheader(label: &'static str, theme: &Theme) -> gpui::Div {
    text(TypeRole::TitleSmall, ColorRole::Primary, label, theme).px(px(space::MARGIN)).pt(px(16.0)).pb(px(8.0))
}

fn switch(id: &'static str, label: &'static str, bit: u32, demo: &Demo, cx: &mut Context<Gallery>) -> AnyElement {
    Switch::new(id, demo.toggles & bit != 0).accessible_label(label).on_click(set(cx, move |d| d.toggles ^= bit)).into_any_element()
}

pub fn scene(demo: &Demo, inputs: &Inputs, window: &mut Window, cx: &mut Context<Gallery>) -> AnyElement {
    let theme = cx.theme().clone();
    let expressive = theme.style.is_expressive();

    let help_open = demo.help;
    let bar = TopAppBar::large("settings-bar", "Settings")
        .subtitle("Device and account")
        .action(IconButton::standard("settings-search", "search"))
        .action(IconButton::standard("settings-help", "help").toggle(help_open).on_click(set(cx, move |d| d.help = !help_open)));

    let wifi = Switch::new("wifi", demo.toggles & 1 != 0)
        .accessible_label("Wi-Fi")
        .icons(true)
        .on_click(set(cx, |d| d.toggles ^= 1))
        .into_any_element();
    let network = List::new("network").items([
        ListItem::new("wifi-item", "Wi-Fi").supporting("Home-5G", 1).leading_icon("wifi").trailing(Trailing::Element(wifi)),
        ListItem::new("bt-item", "Bluetooth").leading_icon("bluetooth").trailing(Trailing::Element(switch("bt", "Bluetooth", 2, demo, cx))),
        ListItem::new("air-item", "Airplane mode").leading_icon("flight").trailing(Trailing::Element(switch(
            "air",
            "Airplane mode",
            4,
            demo,
            cx,
        ))),
        ListItem::new("data-item", "Mobile data").supporting("No SIM card", 1).leading_icon("signal_cellular_alt").disabled(true),
    ]);

    let dark = theme.colors.dark;
    let dark_switch = Switch::new("dark", dark)
        .accessible_label("Dark theme")
        .icons(true)
        .on_click(move |_, _, cx: &mut App| Theme::update(cx, |t| t.mode = if dark { ThemeMode::Light } else { ThemeMode::Dark }))
        .into_any_element();
    let mut brightness = Slider::new("brightness", demo.brightness)
        .accessible_label("Brightness")
        .bounds(0.0, 100.0)
        .fill(true)
        .on_change(slide(cx, |d, v| d.brightness = v[0]));
    if expressive {
        brightness = brightness.size(SliderSize::Medium).icon("light_mode");
    }
    let text_size = Slider::new("text-size", demo.text_size)
        .accessible_label("Text size")
        .bounds(0.0, 4.0)
        .steps(4)
        .value_indicator(true)
        .format(|v| TEXT_SIZES[(v.round() as usize).min(4)].into())
        .fill(true)
        .on_change(slide(cx, |d, v| d.text_size = v[0]));
    let display = div()
        .flex()
        .flex_col()
        .child(
            List::new("display").items([ListItem::new("dark-item", "Dark theme")
                .supporting("Easier on the eyes at night", 1)
                .leading_icon("dark_mode")
                .trailing(Trailing::Element(dark_switch))]),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(space::GROUP))
                .px(px(space::MARGIN))
                .py(px(12.0))
                .child(text(TypeRole::BodyLarge, ColorRole::OnSurface, "Brightness", &theme))
                .child(brightness),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(space::GROUP))
                .px(px(space::MARGIN))
                .py(px(12.0))
                .child(text(TypeRole::BodyLarge, ColorRole::OnSurface, "Text size", &theme))
                .child(text_size),
        );

    let channels = ["Messages", "Calls", "Updates"].into_iter().zip(["chat", "call", "update"]).enumerate().fold(
        SegmentedButtons::new("channels"),
        |s, (i, (label, icon))| {
            let bit = 1 << i;
            s.segment(Segment::new(label, demo.channels & bit != 0).icon(icon).on_click(set(cx, move |d| d.channels ^= bit)))
        },
    );
    let check = |id: &'static str, label: &'static str, bit: u32, cx: &mut Context<Gallery>| {
        Checkbox::checked(id, demo.toggles & bit != 0)
            .accessible_label(label)
            .on_click(set(cx, move |d| d.toggles ^= bit))
            .into_any_element()
    };
    let notifications = div().flex().flex_col().child(div().px(px(space::MARGIN)).py(px(8.0)).child(channels)).child(
        List::new("notify").items([
            ListItem::new("preview-item", "Show previews")
                .supporting("Message text on the lock screen", 1)
                .trailing(Trailing::Element(check("preview", "Show previews", 8, cx))),
            ListItem::new("sound-item", "Sound").trailing(Trailing::Element(check("sound", "Sound", 16, cx))),
            ListItem::new("vibrate-item", "Vibrate").trailing(Trailing::Element(check("vibrate", "Vibrate", 32, cx))),
        ]),
    );

    let dnd_options = [("Off", None), ("Until 7:00 AM", None), ("Scheduled", Some(time_label(demo.bedtime)))];
    let dnd_items: Vec<_> = dnd_options
        .into_iter()
        .enumerate()
        .map(|(i, (label, sub))| {
            let mut item = ListItem::new(("dnd", i), label)
                .leading(Leading::Element(
                    RadioButton::new(("dnd-radio", i), demo.dnd == i)
                        .accessible_label(label)
                        .on_click(set(cx, move |d| d.dnd = i))
                        .into_any_element(),
                ))
                .on_click(set(cx, move |d| d.dnd = i));
            if let Some(s) = sub {
                item = item.supporting(format!("Bedtime from {s}"), 1);
            }
            item
        })
        .collect();
    let mut dnd = List::new("dnd-list").items(dnd_items);
    if demo.dnd == 2 {
        dnd = dnd.item(
            ListItem::new("bedtime", "Bedtime")
                .leading_icon("bedtime")
                .trailing(Trailing::Text(time_label(demo.bedtime)))
                .on_click(set(cx, |d| d.bedtime_dialog = true)),
        );
    }

    let language_open = demo.language_menu;
    let languages = LANGUAGES.into_iter().enumerate().fold(Menu::new("language-menu"), |m, (i, l)| {
        m.item(MenuItem::new(("lang", i), l).selected(demo.language == i).on_click(set(cx, move |d| {
            d.language = i;
            d.language_menu = false;
        })))
    });
    let language = DropdownMenu::new("language", language_open)
        .trigger(
            Button::outlined("language-btn", LANGUAGES[demo.language])
                .trailing_icon("arrow_drop_down")
                .on_click(set(cx, move |d| d.language_menu = !language_open)),
        )
        .menu(languages)
        .on_dismiss(set(cx, |d| d.language_menu = false));
    let general = div()
        .flex()
        .items_center()
        .gap(px(space::GROUP))
        .px(px(space::MARGIN))
        .py(px(8.0))
        .child(Icon::new("language").size(24.0).color(theme.color(ColorRole::OnSurfaceVariant)))
        .child(div().flex_1().child(text(TypeRole::BodyLarge, ColorRole::OnSurface, "Language", &theme)))
        .child(language);

    let storage = Card::new("storage", CardVariant::Outlined).child(
        div()
            .flex()
            .flex_col()
            .gap(px(12.0))
            .p(px(16.0))
            .child(text(TypeRole::TitleMedium, ColorRole::OnSurface, "Storage", &theme))
            .child(LinearProgress::new("storage-used").accessible_label("Storage used").value(0.62))
            .child(text(TypeRole::BodyMedium, ColorRole::OnSurfaceVariant, "79 GB of 128 GB used", &theme))
            .child(div().flex().justify_end().child(Button::text("free-up", "Free up space"))),
    );
    let account_security = ExpandableListItem::new("settings-security", "Region & security")
        .supporting("Time zone and device passphrase")
        .leading_icon("security")
        .segmented(true)
        .container_color(ColorRole::SurfaceContainerLow)
        .child(
            div().flex().flex_col().gap(px(space::GROUP)).child(inputs.settings_timezone.clone()).child(inputs.settings_password.clone()),
        );
    let system = List::new("system").items([
        ListItem::new("about", "About this device").leading_icon("info").trailing_icon("chevron_right").on_click(|_, _, _| {}),
        ListItem::new("reset", "Reset settings").leading_icon("restart_alt").on_click(set(cx, |d| d.reset = true)),
    ]);

    let content = div()
        .flex()
        .flex_col()
        .flex_1()
        .min_w_0()
        .max_w(px(720.0))
        .pb(px(space::SECTION))
        .child(bar)
        .child(subheader("Network", &theme))
        .child(network)
        .child(div().py(px(8.0)).child(Divider::horizontal()))
        .child(subheader("Display", &theme))
        .child(display)
        .child(div().py(px(8.0)).child(Divider::horizontal()))
        .child(subheader("Notifications", &theme))
        .child(notifications)
        .child(subheader("Do not disturb", &theme))
        .child(dnd)
        .child(div().py(px(8.0)).child(Divider::horizontal()))
        .child(subheader("General", &theme))
        .child(general)
        .child(div().px(px(space::MARGIN)).py(px(8.0)).child(account_security))
        .child(div().px(px(space::MARGIN)).py(px(16.0)).child(storage))
        .child(system);

    // One centered column holds the large title and the list, so both share its 16 dp inset
    // however wide the window is
    let mut body = div().flex().justify_center().items_start().gap(px(space::PANE)).child(content);
    let help_id = ElementId::Name("settings-help-presence".into());
    let help_timed = TimedSpec::asymmetric(250.0, 200.0, curve::LEGACY_DECELERATE, curve::LEGACY_ACCELERATE);
    if let Some(p) = style_presence(&help_id, help_open, MotionKey::DefaultSpatial, help_timed, window, cx) {
        let p = p.clamp(0.0, 1.0);
        body = body.child(div().h(px(520.0)).w(px(320.0 * p)).overflow_hidden().opacity(p).child(
            SideSheet::standard("help-sheet", "Help").on_dismiss(set(cx, |d| d.help = false)).child(
                div().flex().flex_col().gap(px(space::GROUP)).child(text(
                    TypeRole::BodyMedium,
                    ColorRole::OnSurfaceVariant,
                    "Settings sync to every device you sign in to. Changes to display and sound apply right away",
                    &theme,
                )),
            ),
        ));
    }

    let bedtime = TimePickerDialog::new(
        "bedtime-dialog",
        demo.bedtime_dialog,
        TimePicker::new("bedtime-picker", demo.bedtime).input_mode(demo.bedtime_input).on_change({
            let l = cx.listener(|this, t: &Time, _, cx| {
                this.demo.bedtime = *t;
                cx.notify();
            });
            move |t, w, cx| l(&t, w, cx)
        }),
    )
    .on_mode(set(cx, |d| d.bedtime_input = !d.bedtime_input))
    .on_cancel(set(cx, |d| d.bedtime_dialog = false))
    .on_confirm(set(cx, |d| d.bedtime_dialog = false));
    let reset = Dialog::new("reset-dialog", demo.reset)
        .icon("restart_alt")
        .headline("Reset settings?")
        .supporting("Network, display and notification settings go back to their defaults. Your files stay as they are.")
        .width(320.0)
        .action("Cancel", set(cx, |d| d.reset = false))
        .action(
            "Reset",
            set(cx, |d| {
                let fresh = Demo::default();
                d.toggles = fresh.toggles;
                d.dnd = fresh.dnd;
                d.brightness = fresh.brightness;
                d.text_size = fresh.text_size;
                d.channels = fresh.channels;
                d.bedtime = fresh.bedtime;
                d.language = fresh.language;
                d.reset = false;
                d.snackbar = Some(Snack::Reset);
            }),
        )
        .on_dismiss(set(cx, |d| d.reset = false));

    div().size_full().child(layout("settings-scroll", div(), body)).child(bedtime).child(reset).into_any_element()
}
