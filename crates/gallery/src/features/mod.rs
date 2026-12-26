//! Demo scenes, each a small app built only from material-gpui components
//!
//! Every component family appears in at least one scene, used the way the spec intends:
//! mail shows lists, search, tabs, menus, dialogs and snackbars; photos shows carousels,
//! cards, button groups, progress and the FAB menu; music shows icon buttons, sliders and
//! loading indicators; settings shows switches, radio buttons, checkboxes and pickers; trips
//! shows text fields, chips, the date picker and buttons; theme shows the color roles

mod components;
mod images;
pub mod inputs;
mod mail;
mod music;
mod photos;
mod settings;
mod theme;
mod trips;

use gpui::{AnyElement, App, ClickEvent, Context, Div, ElementId, Hsla, IntoElement, ParentElement, ScrollHandle, Styled, Window, div, px};
use material_gpui::features::app_bar::TopAppBar;
use material_gpui::features::date_picker::{Date, Selection};
use material_gpui::features::time_picker::Time;
use material_gpui::prelude::*;
use material_gpui::shared::icon::Icon;
use material_gpui::shared::text::Typeset;

pub use inputs::Inputs;

use crate::app::Gallery;

/// Spacing of the scene layouts, on the layout spec's 4 dp grid
///
/// Spec: <https://m3.material.io/foundations/layout/understanding-layout/spacing>
pub mod space {
    /// Side margin of a scene's body, which lines it up with the app bar title
    pub const MARGIN: f32 = 16.0;
    /// Between panes, and the margin of a centered multi-pane body
    pub const PANE: f32 = 24.0;
    /// Between the sections of a pane
    pub const SECTION: f32 = 32.0;
    /// Between related blocks inside a section
    pub const GROUP: f32 = 16.0;
    /// Between items of a row or wrap, such as chips and buttons
    pub const ITEM: f32 = 8.0;
}

/// A fixed today keeps snapshots stable
pub const TODAY: Date = Date::new(2026, 11, 10);

/// State the scenes keep between frames
#[derive(Debug, Clone)]
pub struct Demo {
    pub rail_expanded: bool,
    pub theme_tab: usize,
    pub snackbar: Option<Snack>,

    // Mail
    pub mail_tab: usize,
    pub mail_open: usize,
    pub mail_detail: bool,
    /// Filter chips: unread, starred, attachments
    pub mail_filters: u32,
    pub mail_starred: u32,
    pub mail_read: u32,
    pub mail_archived: u32,
    pub mail_menu: bool,
    pub mail_delete: bool,
    pub compose: bool,
    pub folders: bool,
    pub folder: usize,
    pub mail_banner: bool,
    pub mail_refreshing: bool,

    // Photos
    pub photo_view: usize,
    pub photo_nav: usize,
    pub photo_nav_expanded: bool,
    pub photo_selected: u32,
    pub photo_fab: bool,
    pub share: bool,
    pub photo_info: Option<usize>,

    // Music
    pub playing: bool,
    pub shuffle: bool,
    pub repeat: bool,
    pub liked: bool,
    pub seek: f32,
    pub volume: f32,
    pub eq: [f32; 5],
    pub track: usize,
    pub track_order: Vec<usize>,
    pub music_tab: usize,

    // Settings
    /// Switches: wifi, bluetooth, airplane, previews, sound, vibrate
    pub toggles: u32,
    pub dnd: usize,
    pub brightness: f32,
    pub text_size: f32,
    /// Notification channels, by bit
    pub channels: u32,
    pub bedtime: Time,
    pub bedtime_dialog: bool,
    pub bedtime_input: bool,
    pub language_menu: bool,
    pub language: usize,
    pub reset: bool,
    pub help: bool,

    // Trips
    pub stay: Selection,
    pub flight: Selection,
    pub flight_dialog: bool,
    pub flight_input: bool,
    pub travelers_removed: u32,
    pub amenities: u32,
    pub room: usize,
    pub budget: (f32, f32),
    pub arrival: Time,
    pub arrival_dialog: bool,
    pub arrival_input: bool,
    pub trip_rooms: usize,
    pub trip_step: usize,
    pub flight_sort_col: Option<usize>,
    pub flight_sort_asc: bool,
    pub flight_selected: u32,
    pub flight_page: usize,
    pub terms: bool,
    pub trip_saved: bool,
    pub book_menu: bool,

    // Components catalog sandbox
    pub comp_tab: usize,
    pub comp_nav: usize,
    pub comp_toggle: bool,
    pub comp_btn_group: usize,
    pub comp_badge_visible: bool,
    pub comp_banner_open: bool,
    pub comp_refreshing: bool,
    pub comp_step: usize,
    pub comp_table_sort: Option<usize>,
    pub comp_table_asc: bool,
    pub comp_table_selected: u32,
    pub comp_reorder: Vec<usize>,
    pub comp_split_open: bool,
    pub comp_slider: f32,
    pub comp_switch: bool,
    pub comp_checked: bool,
    pub comp_radio: usize,
    pub comp_scroll_val: usize,
}

/// Snackbar messages, one at a time across the app
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Snack {
    Archived(usize),
    Deleted(usize),
    Sent,
    Shared,
    Booked,
    Reset,
}

impl Default for Demo {
    fn default() -> Self {
        Self {
            rail_expanded: false,
            theme_tab: 0,
            snackbar: None,
            mail_tab: 0,
            mail_open: 0,
            mail_detail: false,
            mail_filters: 0,
            mail_starred: 0b0101,
            mail_read: 0b1,
            mail_archived: 0,
            mail_menu: false,
            mail_delete: false,
            compose: false,
            folders: false,
            folder: 0,
            mail_banner: true,
            mail_refreshing: false,
            photo_view: 0,
            photo_nav: 0,
            photo_nav_expanded: true,
            photo_selected: 0,
            photo_fab: false,
            share: false,
            photo_info: None,
            playing: true,
            shuffle: false,
            repeat: true,
            liked: true,
            seek: 74.0,
            volume: 60.0,
            eq: [40.0, 55.0, 70.0, 50.0, 35.0],
            track: 0,
            track_order: (0..7).collect(),
            music_tab: 0,
            toggles: 0b011011,
            dnd: 2,
            brightness: 70.0,
            text_size: 2.0,
            channels: 0b011,
            bedtime: Time::new(22, 30),
            bedtime_dialog: false,
            bedtime_input: false,
            language_menu: false,
            language: 0,
            reset: false,
            help: false,
            stay: Selection::Range(Date::new(2026, 11, 20), Some(Date::new(2026, 11, 24))),
            flight: Selection::Single(Date::new(2026, 11, 20)),
            flight_dialog: false,
            flight_input: false,
            travelers_removed: 0,
            amenities: 0b0011,
            room: 1,
            budget: (120.0, 280.0),
            arrival: Time::new(15, 0),
            arrival_dialog: false,
            arrival_input: false,
            trip_rooms: 2,
            trip_step: 0,
            flight_sort_col: Some(3),
            flight_sort_asc: true,
            flight_selected: 0b0001,
            flight_page: 0,
            terms: false,
            trip_saved: false,
            book_menu: false,
            comp_tab: 0,
            comp_nav: 0,
            comp_toggle: true,
            comp_btn_group: 1,
            comp_badge_visible: true,
            comp_banner_open: true,
            comp_refreshing: false,
            comp_step: 0,
            comp_table_sort: Some(2),
            comp_table_asc: true,
            comp_table_selected: 0b0010,
            comp_reorder: vec![0, 1, 2, 3],
            comp_split_open: false,
            comp_slider: 64.0,
            comp_switch: true,
            comp_checked: true,
            comp_radio: 0,
            comp_scroll_val: 2,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Mail,
    Photos,
    Music,
    Settings,
    Trips,
    Theme,
    Components,
}

impl Page {
    pub const ALL: [Self; 7] = [Self::Mail, Self::Photos, Self::Music, Self::Settings, Self::Trips, Self::Theme, Self::Components];

    pub fn find(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|p| p.name().eq_ignore_ascii_case(name))
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Mail => "Mail",
            Self::Photos => "Photos",
            Self::Music => "Music",
            Self::Settings => "Settings",
            Self::Trips => "Trips",
            Self::Theme => "Theme",
            Self::Components => "Components",
        }
    }

    pub fn icon(self) -> &'static str {
        match self {
            Self::Mail => "mail",
            Self::Photos => "photo_library",
            Self::Music => "library_music",
            Self::Settings => "settings",
            Self::Trips => "luggage",
            Self::Theme => "palette",
            Self::Components => "widgets",
        }
    }

    pub fn render(self, demo: &Demo, inputs: &Inputs, window: &mut Window, cx: &mut Context<Gallery>) -> AnyElement {
        match self {
            Self::Mail => mail::scene(demo, inputs, window, cx),
            Self::Photos => photos::scene(demo, window, cx),
            Self::Music => music::scene(demo, window, cx),
            Self::Settings => settings::scene(demo, inputs, window, cx),
            Self::Trips => trips::scene(demo, inputs, window, cx),
            Self::Theme => theme::scene(demo, window, cx),
            Self::Components => components::scene(demo, inputs, window, cx),
        }
    }
}

/// Unread mail in the inbox, shown as the rail badge
pub fn unread(demo: &Demo) -> u32 {
    mail::unread(demo)
}

/// A click handler that edits the demo state and repaints
fn set(cx: &mut Context<Gallery>, f: impl Fn(&mut Demo) + 'static) -> impl Fn(&ClickEvent, &mut Window, &mut App) + 'static {
    cx.listener(move |this, _, _, cx| {
        f(&mut this.demo);
        cx.notify();
    })
}

/// An index handler (tabs, destinations, carousels) that edits the demo state and repaints
fn pick(cx: &mut Context<Gallery>, f: impl Fn(&mut Demo, usize) + 'static) -> impl Fn(usize, &mut Window, &mut App) + 'static {
    let l = cx.listener(move |this, i: &usize, _, cx| {
        f(&mut this.demo, *i);
        cx.notify();
    });
    move |i, w, cx| l(&i, w, cx)
}

/// A slider handler that edits the demo state with the new values and repaints
fn slide(cx: &mut Context<Gallery>, f: impl Fn(&mut Demo, &[f32]) + 'static) -> impl Fn(&[f32], &mut Window, &mut App) + 'static {
    cx.listener(move |this, v: &[f32], _, cx| {
        f(&mut this.demo, v);
        cx.notify();
    })
}

/// Text in one type role and color role
fn text(role: TypeRole, color: ColorRole, content: impl Into<gpui::SharedString>, theme: &Theme) -> Div {
    div().text_color(theme.color(color)).typeset(role, &theme.typography).child(content.into())
}

/// A scene's top bar above a scrolling body, both on the surface
fn layout(id: impl Into<ElementId>, bar: impl IntoElement, body: impl IntoElement) -> AnyElement {
    div()
        .size_full()
        .flex()
        .flex_col()
        .min_w_0()
        .child(bar)
        .child(div().flex_1().min_h_0().child(material_gpui::shared::scroll::SmoothScroll::vertical(id).child(body)))
        .into_any_element()
}

/// Same as [`layout`], linking a [`TopAppBar`] to the body's `ScrollHandle` for automatic scrolled-under & collapse
fn scroll_linked_layout(id: impl Into<ElementId>, bar: TopAppBar, body: impl IntoElement, window: &mut Window, cx: &mut App) -> AnyElement {
    let id = id.into();
    let handle = window
        .use_keyed_state(material_gpui::shared::interaction::child_id(&id, "handle"), cx, |_, _| ScrollHandle::new())
        .read(cx)
        .clone();
    div()
        .size_full()
        .flex()
        .flex_col()
        .min_w_0()
        .child(bar.scroll_handle(handle.clone()))
        .child(div().flex_1().min_h_0().child(material_gpui::shared::scroll::SmoothScroll::vertical(id).handle(handle).child(body)))
        .into_any_element()
}

/// A pane of a list-detail or supporting-pane layout: a rounded surface container
fn pane(theme: &Theme) -> Div {
    div().rounded(px(ShapeKey::CornerExtraLarge.corners().top_start)).bg(theme.color(ColorRole::SurfaceContainerLow))
}

/// Placeholder artwork: a fixed accent tone with a large symbol, so the scenes need no images
///
/// Only fixed roles: they keep their tone in light and dark schemes, while the container roles
/// are light for some accents and dark for others in a dark scheme, which made a row of tiles
/// look like one of them was disabled
const TONES: [(ColorRole, ColorRole); 6] = [
    (ColorRole::PrimaryFixed, ColorRole::OnPrimaryFixedVariant),
    (ColorRole::TertiaryFixed, ColorRole::OnTertiaryFixedVariant),
    (ColorRole::SecondaryFixed, ColorRole::OnSecondaryFixedVariant),
    (ColorRole::PrimaryFixedDim, ColorRole::OnPrimaryFixedVariant),
    (ColorRole::TertiaryFixedDim, ColorRole::OnTertiaryFixedVariant),
    (ColorRole::SecondaryFixedDim, ColorRole::OnSecondaryFixedVariant),
];

fn art(i: usize, icon: &'static str, icon_size: f32, theme: &Theme) -> Div {
    let (bg, fg) = TONES[i % TONES.len()];
    art_in(theme.color(bg), theme.color(fg), icon, icon_size)
}

fn art_in(bg: Hsla, fg: Hsla, icon: &'static str, icon_size: f32) -> Div {
    div().size_full().flex().items_center().justify_center().bg(bg).child(Icon::new(icon).size(icon_size).color(fg))
}

/// Initials in a primary container circle, the avatar style the spec uses in lists
fn avatar(initials: impl Into<gpui::SharedString>, size: f32, theme: &Theme) -> Div {
    div()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(px(size))
        .rounded_full()
        .bg(theme.color(ColorRole::PrimaryContainer))
        .text_color(theme.color(ColorRole::OnPrimaryContainer))
        .typeset(TypeRole::TitleMedium, &theme.typography)
        .child(initials.into())
}
