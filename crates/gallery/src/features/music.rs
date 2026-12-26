//! Music: a now playing pane beside the queue
//!
//! The player shows icon buttons as toggles (shuffle, repeat, like) and in M3 Expressive sizes
//! and shapes (the play button morphs from round to square while playing), a seek slider with
//! a value indicator, a volume slider with an inset icon and wavy progress while a track
//! downloads. The supporting pane has secondary tabs over the queue, the equalizer's vertical
//! sliders and a loading indicator for more tracks

use gpui::{AnyElement, Context, IntoElement, ParentElement, SharedString, Styled, Window, div, px};
use material_gpui::features::app_bar::TopAppBar;
use material_gpui::features::icon_button::{IconButton, IconButtonWidth};
use material_gpui::features::list::{Leading, ReorderableItem, ReorderableList, Trailing};
use material_gpui::features::loading_indicator::LoadingIndicator;
use material_gpui::features::progress_indicator::{CircularProgress, LinearProgress};
use material_gpui::features::slider::{Slider, SliderSize};
use material_gpui::features::tabs::{Tab, Tabs};
use material_gpui::features::tooltip::Tooltip;
use material_gpui::prelude::*;

use super::images::picture;
use super::space;
use super::{Demo, pane, pick, scroll_linked_layout, set, slide, text};
use crate::app::Gallery;

const TRACKS: [(&str, &str, &str, u32); 7] = [
    ("Midnight Signals", "Aurora Lane", "graphic_eq", 214),
    ("Paper Boats", "The Low Tides", "sailing", 187),
    ("Glasshouse", "Mira Soto", "local_florist", 242),
    ("Northbound", "Aurora Lane", "train", 201),
    ("Slow Orbit", "Kites & Comets", "public", 276),
    ("Cinder", "Mira Soto", "local_fire_department", 165),
    ("Lanterns", "The Low Tides", "light", 230),
];
/// Album cover of each track, public domain paintings in `assets/art`
const COVERS: [&str; 7] = ["cover-1", "cover-2", "cover-3", "cover-4", "cover-5", "cover-6", "cover-7"];

fn cover(track: usize) -> &'static str {
    COVERS[track % COVERS.len()]
}

const BANDS: [&str; 5] = ["60", "230", "910", "3.6k", "14k"];

fn clock(seconds: f32) -> SharedString {
    let s = seconds.max(0.0).round() as u32;
    format!("{}:{:02}", s / 60, s % 60).into()
}

pub fn scene(demo: &Demo, window: &mut Window, cx: &mut Context<Gallery>) -> AnyElement {
    let theme = cx.theme().clone();
    let expressive = theme.style.is_expressive();
    let (title, artist, icon, length) = TRACKS[demo.track];
    let length = length as f32;

    let bar = TopAppBar::center_aligned("music-bar", "Now playing")
        .action(Tooltip::plain("tip-cast", "Cast").child(IconButton::standard("music-cast", "cast")))
        .action(IconButton::standard("music-more", "more_vert"));

    let seek = Slider::new("seek", demo.seek)
        .accessible_label("Playback position")
        .bounds(0.0, length)
        .value_indicator(true)
        .format(clock)
        .length(440.0)
        .on_change(slide(cx, |d, v| d.seek = v[0]));
    let times = div()
        .flex()
        .justify_between()
        .w(px(440.0))
        .child(text(TypeRole::LabelMedium, ColorRole::OnSurfaceVariant, clock(demo.seek), &theme))
        .child(text(TypeRole::LabelMedium, ColorRole::OnSurfaceVariant, clock(length), &theme));

    let toggle = |id: &'static str, icon: &'static str, on: bool, f: fn(&mut Demo), cx: &mut Context<Gallery>| {
        IconButton::standard(id, icon).toggle(on).on_click(set(cx, f))
    };
    let prev = set(cx, |d| {
        d.track = (d.track + TRACKS.len() - 1) % TRACKS.len();
        d.seek = 0.0;
    });
    let next = set(cx, |d| {
        d.track = (d.track + 1) % TRACKS.len();
        d.seek = 0.0;
    });
    let play_icon = if demo.playing { "pause" } else { "play_arrow" };
    let play = set(cx, |d| d.playing = !d.playing);
    let controls = if expressive {
        div()
            .flex()
            .items_center()
            .gap(px(space::ITEM))
            .child(toggle("shuffle", "shuffle", demo.shuffle, |d| d.shuffle = !d.shuffle, cx))
            .child(IconButton::tonal("prev", "skip_previous").size(ButtonSize::Large).width(IconButtonWidth::Narrow).on_click(prev))
            .child(
                IconButton::filled("play", play_icon)
                    .size(ButtonSize::ExtraLarge)
                    .width(IconButtonWidth::Wide)
                    .toggle(demo.playing)
                    .on_click(play),
            )
            .child(IconButton::tonal("next", "skip_next").size(ButtonSize::Large).width(IconButtonWidth::Narrow).on_click(next))
            .child(toggle("repeat", "repeat", demo.repeat, |d| d.repeat = !d.repeat, cx))
    } else {
        div()
            .flex()
            .items_center()
            .gap(px(space::GROUP))
            .child(toggle("shuffle", "shuffle", demo.shuffle, |d| d.shuffle = !d.shuffle, cx))
            .child(IconButton::standard("prev", "skip_previous").on_click(prev))
            .child(IconButton::filled("play", play_icon).on_click(play))
            .child(IconButton::standard("next", "skip_next").on_click(next))
            .child(toggle("repeat", "repeat", demo.repeat, |d| d.repeat = !d.repeat, cx))
    };
    let mut volume = Slider::new("volume", demo.volume)
        .accessible_label("Volume")
        .bounds(0.0, 100.0)
        .length(440.0)
        .on_change(slide(cx, |d, v| d.volume = v[0]));
    if expressive {
        volume = volume.size(SliderSize::Medium).icon("volume_up");
    }
    let download = div()
        .flex()
        .items_center()
        .gap(px(12.0))
        .w(px(440.0))
        .child(CircularProgress::new("download-ring").accessible_label("Download").value(0.65).wavy(expressive))
        .child(
            div()
                .flex_1()
                .flex()
                .flex_col()
                .gap(px(6.0))
                .child(text(TypeRole::LabelLarge, ColorRole::OnSurface, "Downloading album", &theme))
                .child(LinearProgress::new("download-bar").accessible_label("Download").value(0.65).wavy(expressive)),
        );
    let player =
        div()
            .flex()
            .flex_col()
            .items_center()
            .gap(px(20.0))
            .p(px(24.0))
            .child(div().size(px(320.0)).child(
                picture(cover(demo.track), demo.track, icon, 96.0, &theme).rounded(px(ShapeKey::CornerExtraLarge.corners().top_start)),
            ))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(space::ITEM))
                    .w(px(440.0))
                    .child(
                        div()
                            .flex_1()
                            .flex()
                            .flex_col()
                            .child(text(TypeRole::HeadlineSmall, ColorRole::OnSurface, title, &theme))
                            .child(text(TypeRole::BodyLarge, ColorRole::OnSurfaceVariant, artist, &theme)),
                    )
                    .child(toggle("like", "favorite", demo.liked, |d| d.liked = !d.liked, cx)),
            )
            .child(div().flex().flex_col().gap(px(4.0)).child(seek).child(times))
            .child(controls)
            .child(volume)
            .child(download);

    let tabs = Tabs::secondary("music-tabs", demo.music_tab)
        .tab(Tab::new("Up next"))
        .tab(Tab::new("Equalizer"))
        .on_select(pick(cx, |d, i| d.music_tab = i));
    let side = if demo.music_tab == 0 {
        let items: Vec<_> = demo
            .track_order
            .iter()
            .copied()
            .map(|i| {
                let (t, a, icon, len) = TRACKS[i];
                ReorderableItem::new(("track", i), t)
                    .supporting(a)
                    .leading(Leading::Element(
                        div()
                            .size(px(56.0))
                            .child(picture(cover(i), i, icon, 24.0, &theme).rounded(px(ShapeKey::CornerSmall.corners().top_start)))
                            .into_any_element(),
                    ))
                    .trailing(Trailing::Text(clock(len as f32)))
                    .selected(demo.track == i)
                    .on_click(set(cx, move |d| {
                        d.track = i;
                        d.seek = 0.0;
                    }))
            })
            .collect();
        let reorder = cx.listener(|this, (from, to): &(usize, usize), _, cx| {
            if *from < this.demo.track_order.len() && *to < this.demo.track_order.len() {
                let moved = this.demo.track_order.remove(*from);
                this.demo.track_order.insert(*to, moved);
                cx.notify();
            }
        });
        let more = if expressive {
            LoadingIndicator::new("queue-loading").accessible_label("Loading queue").into_any_element()
        } else {
            CircularProgress::new("queue-loading").accessible_label("Loading queue").into_any_element()
        };
        div()
            .flex()
            .flex_col()
            .gap(px(space::ITEM))
            .child(ReorderableList::new("queue").items(items).on_reorder(move |from, to, w, cx| reorder(&(from, to), w, cx)))
            .child(div().flex().justify_center().py(px(8.0)).child(more))
            .into_any_element()
    } else {
        let bands = BANDS.iter().enumerate().map(|(i, &label)| {
            let mut s = Slider::new(("eq", i), demo.eq[i])
                .bounds(0.0, 100.0)
                .vertical(true)
                .length(240.0)
                .on_change(slide(cx, move |d, v| d.eq[i] = v[0]));
            if expressive {
                s = s.size(SliderSize::Small);
            }
            div().flex().flex_col().items_center().gap(px(12.0)).child(s).child(text(
                TypeRole::LabelMedium,
                ColorRole::OnSurfaceVariant,
                label,
                &theme,
            ))
        });
        div().flex().justify_around().pt(px(24.0)).children(bands).into_any_element()
    };
    let supporting =
        pane(&theme).w(px(400.0)).flex_none().flex().flex_col().overflow_hidden().child(tabs).child(div().p(px(8.0)).child(side));

    let body = div()
        .flex()
        .flex_wrap()
        .justify_center()
        .items_start()
        .gap(px(space::PANE))
        .px(px(space::MARGIN))
        .pb(px(24.0))
        .child(player)
        .child(supporting);
    scroll_linked_layout("music-scroll", bar, body, window, cx)
}
