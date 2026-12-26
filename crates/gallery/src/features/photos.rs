//! Photos: a library with memories, a photo grid and albums
//!
//! A medium top app bar that turns into a contextual bar while photos are selected, a hero
//! carousel of memories, a connected button group (segmented buttons in baseline) to switch
//! the grid's period, a backup card with progress, a grid of cards, an uncontained carousel of
//! albums and the FAB menu (a FAB in baseline). Selecting photos brings up a floating toolbar
//! (a bottom app bar in baseline), sharing opens a modal bottom sheet and details a modal side
//! sheet

use gpui::{AnyElement, Context, IntoElement, ParentElement, Styled, Window, div, px};
use material_gpui::features::app_bar::{BottomAppBar, TopAppBar};
use material_gpui::features::bottom_sheet::BottomSheet;
use material_gpui::features::button_group::{ButtonGroup, GroupItem};
use material_gpui::features::card::{Card, CardVariant};
use material_gpui::features::carousel::{self, Carousel, CarouselLayout, ITEM_RADIUS};
use material_gpui::features::fab::{Fab, FabMenu, FabMenuItem};
use material_gpui::features::icon_button::IconButton;
use material_gpui::features::list::{ExpandableListItem, List, ListItem};
use material_gpui::features::loading_indicator::LoadingIndicator;
use material_gpui::features::progress_indicator::{CircularProgress, LinearProgress};
use material_gpui::features::segmented_button::{Segment, SegmentedButtons};
use material_gpui::features::side_sheet::SideSheet;
use material_gpui::features::toolbar::{Toolbar, ToolbarColors, ToolbarNavItem, vibrant_content};
use material_gpui::features::tooltip::Tooltip;
use material_gpui::prelude::*;
use material_gpui::shared::icon::Icon;
use material_gpui::shared::text::Typeset;

use super::images::{caption, picture};
use super::space;
use super::{Demo, Snack, art, avatar, scroll_linked_layout, set, text};
use crate::app::Gallery;

/// Title, placeholder icon and image of each memory
const MEMORIES: [(&str, &str, &str); 8] = [
    ("Spring in Kyoto", "temple_buddhist", "memory-kyoto"),
    ("Coast road", "beach_access", "memory-coast"),
    ("Lake Annecy", "water", "memory-lake"),
    ("Golden Gate", "directions_car", "memory-bridge"),
    ("Mountain weekend", "landscape", "memory-mountain"),
    ("City lights", "location_city", "memory-city"),
    ("Forest walk", "forest", "memory-forest"),
    ("First snow", "ac_unit", "memory-snow"),
];
/// Placeholder icon and image of each photo
const PHOTOS: [(&str, &str); 16] = [
    ("landscape", "photo-landscape"),
    ("pets", "photo-fox"),
    ("terrain", "photo-glacier"),
    ("forest", "photo-autumn"),
    ("waves", "photo-ocean"),
    ("local_florist", "photo-flower"),
    ("pets", "photo-pet"),
    ("restaurant", "photo-food"),
    ("directions_bike", "photo-bike"),
    ("sailing", "photo-sailing"),
    ("park", "photo-park"),
    ("sunny", "photo-sunset"),
    ("nightlight", "photo-night"),
    ("hiking", "photo-hiking"),
    ("cake", "photo-cake"),
    ("music_note", "photo-music"),
];
/// Title, placeholder icon and cover photo of each album; screenshots keep the icon
const ALBUMS: [(&str, &str, Option<&str>); 6] = [
    ("Favorites", "favorite", Some("photo-flower")),
    ("Travel", "flight", Some("memory-coast")),
    ("Family", "family_restroom", Some("photo-park")),
    ("Food", "ramen_dining", Some("photo-food")),
    ("Pets", "pets", Some("photo-pet")),
    ("Screenshots", "screenshot", None),
];
const PERIODS: [&str; 3] = ["Day", "Month", "Year"];
/// The photo grid's columns, whose square tiles share the width
const GRID_COLUMNS: u16 = 6;
/// Width of the carousels before their first layout
const CAROUSEL_WIDTH: f32 = 1040.0;

pub fn scene(demo: &Demo, window: &mut Window, cx: &mut Context<Gallery>) -> AnyElement {
    let theme = cx.theme().clone();
    let expressive = theme.style.is_expressive();
    let selected = demo.photo_selected.count_ones();

    let bar = if selected > 0 {
        let mut bar = TopAppBar::small("photos-select-bar", format!("{selected} selected"))
            .navigation(IconButton::standard("photos-clear", "close").on_click(set(cx, |d| d.photo_selected = 0)))
            .action(IconButton::standard("photos-share", "share").on_click(set(cx, |d| d.share = true)))
            .scrolled(true);
        if selected == 1 {
            bar = bar.action(
                IconButton::standard("photos-info", "info")
                    .on_click(set(cx, |d| d.photo_info = Some(d.photo_selected.trailing_zeros() as usize))),
            );
        }
        bar
    } else {
        TopAppBar::medium("photos-bar", "Photos")
            .subtitle("1,290 items")
            .action(Tooltip::plain("tip-upload", "Back up now").child(IconButton::standard("photos-upload", "cloud_upload")))
            .action(avatar("A", 32.0, &theme))
    };

    let memories = MEMORIES.iter().enumerate().fold(
        Carousel::new("memories", CarouselLayout::MultiBrowse).size(CAROUSEL_WIDTH, 220.0).item_width(360.0).fill(true),
        |c, (i, &(title, icon, image))| {
            let theme = theme.clone();
            c.item_with(move |expanded| {
                div()
                    .relative()
                    .size_full()
                    .rounded(px(ITEM_RADIUS))
                    .overflow_hidden()
                    // Keep the image's intrinsic aspect ratio from growing its layout past the slot
                    .child(picture(image, i, icon, 64.0, &theme).absolute().inset_0().rounded(px(ITEM_RADIUS)))
                    // The title stays through the medium size and fades over the last quarter toward small
                    .child(
                        caption(title, TypeRole::TitleMedium, ITEM_RADIUS, space::GROUP, &theme).opacity((expanded * 4.0).clamp(0.0, 1.0)),
                    )
            })
            .item_accessible_label(title)
        },
    );
    let memories = memories.on_click(|_, _, _| {});

    let period = if expressive {
        PERIODS
            .into_iter()
            .enumerate()
            .fold(ButtonGroup::connected("photo-period"), |g, (i, l)| {
                g.item(GroupItem::new(l).selected(demo.photo_view == i).on_click(set(cx, move |d| d.photo_view = i)))
            })
            .into_any_element()
    } else {
        div()
            .w(px(320.0))
            .child(PERIODS.into_iter().enumerate().fold(SegmentedButtons::new("photo-period"), |s, (i, l)| {
                s.segment(Segment::new(l, demo.photo_view == i).on_click(set(cx, move |d| d.photo_view = i)))
            }))
            .into_any_element()
    };
    let spinner = if expressive {
        LoadingIndicator::new("backup-loading").accessible_label("Photo backup").contained(true).into_any_element()
    } else {
        CircularProgress::new("backup-loading").accessible_label("Photo backup").into_any_element()
    };
    let backup = Card::new("backup", CardVariant::Filled).child(
        div().flex().items_center().gap(px(space::GROUP)).p(px(16.0)).child(spinner).child(
            div()
                .flex()
                .flex_col()
                .gap(px(space::ITEM))
                .w(px(220.0))
                .child(text(TypeRole::TitleSmall, ColorRole::OnSurface, "Backing up", &theme))
                .child(LinearProgress::new("backup-progress").accessible_label("Photos uploaded").value(0.42).wavy(expressive))
                .child(text(TypeRole::BodySmall, ColorRole::OnSurfaceVariant, "5 of 12 photos", &theme)),
        ),
    );

    let tile = |i: usize, cx: &mut Context<Gallery>| {
        let on = demo.photo_selected & (1 << i) != 0;
        let r = ShapeKey::CornerMedium.corners().top_start;
        let mut content = {
            let (icon, image) = PHOTOS[i];
            div().relative().w_full().aspect_ratio(1.0).child(picture(image, i + 2, icon, 40.0, &theme).rounded(px(r)))
        };
        if on {
            content = content.child(
                div()
                    .absolute()
                    .top(px(8.0))
                    .left(px(8.0))
                    .size(px(24.0))
                    .rounded_full()
                    .bg(theme.color(ColorRole::Primary))
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(Icon::new("check").size(18.0).color(theme.color(ColorRole::OnPrimary))),
            );
        }
        Card::new(("photo", i), CardVariant::Filled).on_click(set(cx, move |d| d.photo_selected ^= 1 << i)).child(content)
    };
    let mut grid = div().flex().flex_col().gap(px(space::GROUP));
    for (group, range) in [("Today", 0..GRID_COLUMNS as usize), ("Last week", GRID_COLUMNS as usize..12), ("Earlier", 12..PHOTOS.len())] {
        let tiles: Vec<_> = range.map(|i| tile(i, cx)).collect();
        grid = grid
            .child(text(TypeRole::TitleMedium, ColorRole::OnSurface, group, &theme))
            .child(div().grid().grid_cols(GRID_COLUMNS).gap(px(space::ITEM)).children(tiles));
    }

    let albums = ALBUMS.iter().enumerate().fold(
        Carousel::new("albums", CarouselLayout::Uncontained)
            .size(CAROUSEL_WIDTH, 196.0)
            .item_width(180.0)
            .fill(true)
            .on_click(|_, _, _| {}),
        |c, (i, &(title, icon, image))| {
            // A photo cover takes a scrim behind its title, the icon placeholder keeps a plain label
            let (cover, label) = match image {
                Some(image) => (
                    picture(image, i + 3, icon, 48.0, &theme).absolute().inset_0().rounded(px(ITEM_RADIUS)).into_any_element(),
                    caption(title, TypeRole::LabelLarge, ITEM_RADIUS, space::GROUP, &theme),
                ),
                None => (
                    art(i + 3, icon, 48.0, &theme).rounded(px(ITEM_RADIUS)).into_any_element(),
                    div()
                        .absolute()
                        .left(px(space::GROUP))
                        .right(px(space::GROUP))
                        .bottom(px(space::GROUP))
                        .child(text(TypeRole::LabelLarge, super::TONES[(i + 3) % super::TONES.len()].1, title, &theme).truncate()),
                ),
            };
            c.item(div().relative().size_full().rounded(px(ITEM_RADIUS)).overflow_hidden().child(cover).child(label))
                .item_accessible_label(title)
        },
    );

    let summary = ExpandableListItem::new("photos-library-details", "Library details")
        .supporting("Original quality · 31 CC0 & public domain works")
        .leading_icon("collections")
        .segmented(true)
        .container_color(ColorRole::SurfaceContainerLow)
        .child(text(
            TypeRole::BodyMedium,
            ColorRole::OnSurfaceVariant,
            "All gallery photos and album covers are built reproducibly via xtask/art.lock from Wikimedia Commons CC0 and public domain archives.",
            &theme,
        ));
    let body = div()
        .flex()
        .flex_col()
        .gap(px(space::PANE))
        .px(px(space::MARGIN))
        .pb(px(120.0))
        // The carousels bring their own side padding, so they line up with the grid at the body's edge
        .child(div().mx(px(-carousel::SIDE_PADDING)).child(memories))
        .child(div().flex().flex_wrap().items_center().justify_between().gap(px(space::GROUP)).child(period).child(backup))
        .child(grid)
        .child(text(TypeRole::TitleMedium, ColorRole::OnSurface, "Albums", &theme))
        .child(div().mx(px(-carousel::SIDE_PADDING)).child(albums))
        .child(summary);

    let corner: AnyElement = if selected > 0 {
        if expressive {
            let colors = ToolbarColors::Vibrant;
            let icon = |id: &'static str, name: &'static str| {
                let b = IconButton::standard(id, name);
                match vibrant_content(colors) {
                    Some(role) => b.content_color(role),
                    None => b,
                }
            };
            let toolbar = Toolbar::floating("photo-tools")
                .colors(colors)
                .item(icon("pt-share", "share").on_click(set(cx, |d| d.share = true)))
                .item(icon("pt-fav", "favorite"))
                .item(icon("pt-album", "add_to_photos"))
                .item(icon("pt-delete", "delete").on_click(set(cx, |d| d.photo_selected = 0)));
            div().absolute().left_0().right_0().bottom(px(16.0)).flex().justify_center().child(toolbar).into_any_element()
        } else {
            let bar = BottomAppBar::new("photo-bottom")
                .action(IconButton::standard("pb-fav", "favorite"))
                .action(IconButton::standard("pb-album", "add_to_photos"))
                .action(IconButton::standard("pb-delete", "delete").on_click(set(cx, |d| d.photo_selected = 0)))
                .fab(Fab::new("pb-share", "share").on_click(set(cx, |d| d.share = true)));
            div().absolute().left_0().right_0().bottom_0().child(bar).into_any_element()
        }
    } else if expressive {
        let nav_select = cx.listener(|this, i: &usize, _, cx| {
            this.demo.photo_nav = *i;
            cx.notify();
        });
        let nav_expanded = demo.photo_nav_expanded;
        let nav_bar = Toolbar::floating("photo-nav")
            .expanded(nav_expanded)
            .selected(demo.photo_nav)
            .nav_item(ToolbarNavItem::new("photo_library", "Library"))
            .nav_item(ToolbarNavItem::new("auto_awesome", "Memories"))
            .nav_item(ToolbarNavItem::new("photo_album", "Albums"))
            .on_select(move |i, w, cx| nav_select(&i, w, cx))
            .fab(
                IconButton::tonal("photo-nav-expand", if nav_expanded { "unfold_less" } else { "unfold_more" })
                    .accessible_label(if nav_expanded { "Collapse toolbar labels" } else { "Expand toolbar labels" })
                    .on_click(set(cx, move |d| d.photo_nav_expanded = !nav_expanded)),
            );
        let menu = [("photo_album", "Album"), ("dashboard", "Collage"), ("animation", "Animation")].into_iter().fold(
            FabMenu::new("photo-fab", "add", demo.photo_fab)
                .accessible_label("Add photos")
                .on_toggle(set(cx, |d| d.photo_fab = !d.photo_fab)),
            |m, (icon, label)| m.item(FabMenuItem::new(icon, label, |_, _, _| {})),
        );
        div()
            .absolute()
            .left_0()
            .right_0()
            .bottom(px(16.0))
            .flex()
            .justify_center()
            .child(nav_bar)
            .child(div().absolute().right(px(16.0)).bottom_0().child(menu))
            .into_any_element()
    } else {
        div()
            .absolute()
            .right(px(16.0))
            .bottom(px(16.0))
            .child(Fab::new("photo-fab", "add").accessible_label("Add photos"))
            .into_any_element()
    };

    let people =
        div().flex().gap(px(space::PANE)).px(px(24.0)).pb(px(16.0)).children(["Ali", "Sandra", "Trevor", "Britta"].into_iter().map(
            |name| {
                div().flex().flex_col().items_center().gap(px(space::ITEM)).child(avatar(name[..1].to_string(), 56.0, &theme)).child(
                    div().text_color(theme.color(ColorRole::OnSurface)).typeset(TypeRole::LabelMedium, &theme.typography).child(name),
                )
            },
        ));
    let share_actions = [("link", "Copy link"), ("add_to_photos", "Add to shared album"), ("print", "Print"), ("download", "Download")];
    let rows: Vec<_> = share_actions
        .into_iter()
        .enumerate()
        .map(|(i, (icon, label))| {
            ListItem::new(("share-item", i), label).leading_icon(icon).transparent().on_click(set(cx, |d| {
                d.share = false;
                d.photo_selected = 0;
                d.snackbar = Some(Snack::Shared);
            }))
        })
        .collect();
    let share = BottomSheet::modal("share-sheet", demo.share)
        .on_dismiss(set(cx, |d| d.share = false))
        .child(div().pb(px(24.0)).child(people).child(List::new("share-list").items(rows).segmented(false)));

    let info_open = demo.photo_info.is_some();
    let shown = demo.photo_info.unwrap_or(0);
    let details = [
        ("calendar_today", "November 9, 2026", "Sunday, 4:12 PM"),
        ("photo_camera", "Pixel camera", "f/1.7 · 1/240 · ISO 50"),
        ("location_on", "Arashiyama", "Kyoto, Japan"),
    ];
    let detail_items: Vec<_> = details
        .into_iter()
        .enumerate()
        .map(|(i, (icon, h, s))| ListItem::new(("detail", i), h).supporting(s, 1).leading_icon(icon).transparent())
        .collect();
    let info = SideSheet::modal("photo-info-sheet", "Details", info_open)
        .on_dismiss(set(cx, |d| d.photo_info = None))
        .action(Button::filled("info-done", "Done").on_click(set(cx, |d| d.photo_info = None)))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(space::GROUP))
                .child(div().h(px(200.0)).child({
                    let (icon, image) = PHOTOS[shown % PHOTOS.len()];
                    picture(image, shown + 2, icon, 48.0, &theme).rounded(px(ITEM_RADIUS))
                }))
                .child(List::new("details").items(detail_items).segmented(false)),
        );

    div()
        .relative()
        .size_full()
        .child(scroll_linked_layout("photos-scroll", bar, body, window, cx))
        .child(corner)
        .child(share)
        .child(info)
        .into_any_element()
}
