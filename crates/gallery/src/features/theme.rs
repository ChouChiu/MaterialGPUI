//! Theme: the controls that build the color scheme, and every role it resolves to
//!
//! Filter chips choose the design style, brightness, source color, scheme variant and
//! contrast; the roles below are laid out like the role diagram in the spec
//!
//! Spec: <https://m3.material.io/styles/color/roles>

use gpui::{AnyElement, App, Context, Div, Hsla, ParentElement, Styled, Window, div, px};
use material_gpui::core::color::{contrast_ratio, to_rgb};
use material_gpui::features::app_bar::TopAppBar;
use material_gpui::features::chip::Chip;
use material_gpui::features::tabs::{Tab, Tabs};
use material_gpui::features::tooltip::Tooltip;
use material_gpui::prelude::*;
use material_gpui::shared::text::Typeset;

use super::text;
use crate::app::Gallery;

use super::space;
use ColorRole as R;

/// A role, its name, and the role its label is set in
type Swatch = (R, &'static str, R);

/// Accent groups: the role, its on role, its container and the container's on role
const ACCENTS: [[Swatch; 4]; 4] = [
    [
        (R::Primary, "Primary", R::OnPrimary),
        (R::OnPrimary, "On primary", R::Primary),
        (R::PrimaryContainer, "Primary container", R::OnPrimaryContainer),
        (R::OnPrimaryContainer, "On primary container", R::PrimaryContainer),
    ],
    [
        (R::Secondary, "Secondary", R::OnSecondary),
        (R::OnSecondary, "On secondary", R::Secondary),
        (R::SecondaryContainer, "Secondary container", R::OnSecondaryContainer),
        (R::OnSecondaryContainer, "On secondary container", R::SecondaryContainer),
    ],
    [
        (R::Tertiary, "Tertiary", R::OnTertiary),
        (R::OnTertiary, "On tertiary", R::Tertiary),
        (R::TertiaryContainer, "Tertiary container", R::OnTertiaryContainer),
        (R::OnTertiaryContainer, "On tertiary container", R::TertiaryContainer),
    ],
    [
        (R::Error, "Error", R::OnError),
        (R::OnError, "On error", R::Error),
        (R::ErrorContainer, "Error container", R::OnErrorContainer),
        (R::OnErrorContainer, "On error container", R::ErrorContainer),
    ],
];

/// Fixed accents keep their tone in light and dark schemes
const FIXED: [[Swatch; 4]; 3] = [
    [
        (R::PrimaryFixed, "Primary fixed", R::OnPrimaryFixed),
        (R::PrimaryFixedDim, "Primary fixed dim", R::OnPrimaryFixedVariant),
        (R::OnPrimaryFixed, "On primary fixed", R::PrimaryFixed),
        (R::OnPrimaryFixedVariant, "On primary fixed variant", R::PrimaryFixed),
    ],
    [
        (R::SecondaryFixed, "Secondary fixed", R::OnSecondaryFixed),
        (R::SecondaryFixedDim, "Secondary fixed dim", R::OnSecondaryFixedVariant),
        (R::OnSecondaryFixed, "On secondary fixed", R::SecondaryFixed),
        (R::OnSecondaryFixedVariant, "On secondary fixed variant", R::SecondaryFixed),
    ],
    [
        (R::TertiaryFixed, "Tertiary fixed", R::OnTertiaryFixed),
        (R::TertiaryFixedDim, "Tertiary fixed dim", R::OnTertiaryFixedVariant),
        (R::OnTertiaryFixed, "On tertiary fixed", R::TertiaryFixed),
        (R::OnTertiaryFixedVariant, "On tertiary fixed variant", R::TertiaryFixed),
    ],
];

const SURFACES: [Swatch; 3] = [
    (R::SurfaceDim, "Surface dim", R::OnSurface),
    (R::Surface, "Surface", R::OnSurface),
    (R::SurfaceBright, "Surface bright", R::OnSurface),
];

const CONTAINERS: [Swatch; 5] = [
    (R::SurfaceContainerLowest, "Container lowest", R::OnSurface),
    (R::SurfaceContainerLow, "Container low", R::OnSurface),
    (R::SurfaceContainer, "Container", R::OnSurface),
    (R::SurfaceContainerHigh, "Container high", R::OnSurface),
    (R::SurfaceContainerHighest, "Container highest", R::OnSurface),
];

const ON_SURFACE: [Swatch; 4] = [
    (R::OnSurface, "On surface", R::Surface),
    (R::OnSurfaceVariant, "On surface variant", R::Surface),
    (R::Outline, "Outline", R::Surface),
    (R::OutlineVariant, "Outline variant", R::OnSurface),
];

const INVERSE: [Swatch; 3] = [
    (R::InverseSurface, "Inverse surface", R::InverseOnSurface),
    (R::InverseOnSurface, "Inverse on surface", R::InverseSurface),
    (R::InversePrimary, "Inverse primary", R::InverseSurface),
];

const GAP: f32 = 8.0;
const TALL: f32 = 72.0;
const SHORT: f32 = 44.0;

fn tile(bg: Hsla, fg: Hsla, label: &'static str, height: f32, theme: &Theme) -> Div {
    // Outline and inverse accent samples are diagrams, not normal text surfaces: keep the
    // actual role color while choosing a readable label when its nominal pair is too close
    let fg = if contrast_ratio(bg, fg) >= 4.5 {
        fg
    } else {
        [theme.colors.tone(PaletteRole::Neutral, 0), theme.colors.tone(PaletteRole::Neutral, 100)]
            .into_iter()
            .max_by(|a, b| contrast_ratio(bg, *a).total_cmp(&contrast_ratio(bg, *b)))
            .unwrap()
    };
    let detail = format!("{label}  #{:06X}  {:.2}:1", to_rgb(bg), contrast_ratio(bg, fg));
    div()
        .flex_1()
        .min_w_0()
        .h(px(height))
        .p(px(10.0))
        .bg(bg)
        .text_color(fg)
        .typeset(TypeRole::LabelMedium, &theme.typography)
        .child(Tooltip::plain(format!("swatch-{label}"), detail).child(div().child(label)))
}

fn swatch((bg, label, fg): Swatch, height: f32, theme: &Theme) -> Div {
    tile(theme.color(bg), theme.color(fg), label, height, theme)
}

/// Tiles joined into one block with a hairline around it, so near-surface tones stay visible
///
/// Square like the spec's diagram: GPUI clips to rectangles, so tiles would poke out of round corners
fn block(theme: &Theme) -> Div {
    div().flex_1().min_w_0().border_1().border_color(theme.color(R::OutlineVariant))
}

fn strip(swatches: &[Swatch], height: f32, width: f32, theme: &Theme) -> Div {
    block(theme).grid().grid_cols(column_count(width, 150.0, swatches.len())).children(swatches.iter().map(|&s| swatch(s, height, theme)))
}

fn column_count(width: f32, minimum: f32, maximum: usize) -> u16 {
    (((width + GAP) / (minimum + GAP)).floor() as usize).clamp(1, maximum) as u16
}

fn columns(children: impl IntoIterator<Item = Div>, count: u16) -> Div {
    div().grid().grid_cols(count).gap(px(GAP)).children(children)
}

const SEEDS: [(&str, u32); 5] = [("Baseline", 0x6750A4), ("Blue", 0x3DAEE9), ("Green", 0x386A20), ("Orange", 0xE07814), ("Rose", 0xC2185B)];

/// One choice in a control group; filter chips keep their size in both design styles
fn chip(id: impl Into<gpui::ElementId>, label: &'static str, selected: bool, f: impl Fn(&mut Theme) + 'static) -> Chip {
    Chip::filter(id, label, selected).on_click(move |_, _, cx| Theme::update(cx, &f))
}

fn group(label: &'static str, chips: impl IntoIterator<Item = Chip>, theme: &Theme) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(space::ITEM))
        .child(text(TypeRole::TitleSmall, ColorRole::OnSurfaceVariant, label, theme))
        .child(div().flex().flex_wrap().gap(px(space::ITEM)).children(chips))
}

fn variant_name(v: SchemeVariant) -> &'static str {
    match v {
        SchemeVariant::TonalSpot => "Tonal spot",
        SchemeVariant::Neutral => "Neutral",
        SchemeVariant::Vibrant => "Vibrant",
        SchemeVariant::Expressive => "Expressive",
        SchemeVariant::Fidelity => "Fidelity",
        SchemeVariant::Content => "Content",
        SchemeVariant::Rainbow => "Rainbow",
        SchemeVariant::FruitSalad => "Fruit salad",
        SchemeVariant::Monochrome => "Monochrome",
    }
}

fn controls(theme: &Theme, cx: &App) -> Div {
    let (style, mode, seed, variant, contrast) = (theme.style, theme.mode, theme.seed, theme.config.variant, theme.config.contrast);
    let styles = DesignStyle::ALL.map(|s| {
        let label = if s.is_expressive() { "M3 Expressive" } else { "M3" };
        chip(("style", s as usize), label, style == s, move |t| t.style = s)
    });
    let modes = [("Light", ThemeMode::Light), ("Dark", ThemeMode::Dark), ("System", ThemeMode::System)]
        .map(|(label, m)| chip(("mode", m as usize), label, mode == m, move |t| t.mode = m));
    let system = chip("seed-system", "System accent", matches!(seed, SeedSource::System { .. }), |t| {
        t.seed = SeedSource::System { fallback: ColorConfig::BASELINE_SEED }
    });
    let seeds = SEEDS.map(|(label, hex)| {
        chip(("seed", hex as usize), label, seed == SeedSource::Manual(hex), move |t| t.seed = SeedSource::Manual(hex))
    });
    let variants = SchemeVariant::ALL.map(|v| chip(("variant", v as usize), variant_name(v), variant == v, move |t| t.config.variant = v));
    let contrasts = [("Standard", Contrast::Standard), ("Medium", Contrast::Medium), ("High", Contrast::High)]
        .map(|(label, c)| chip(("contrast", c as usize), label, contrast == c, move |t| t.config.contrast = c));
    let motion = [("System", None), ("Full", Some(false)), ("Reduced", Some(true))].map(|(label, preference)| {
        Chip::filter(format!("motion-{label}"), label, material_gpui::reduce_motion_override(cx) == preference).on_click(move |_, _, cx| {
            material_gpui::set_reduce_motion_preference(cx, preference);
        })
    });
    div()
        .flex()
        .flex_wrap()
        .gap_x(px(40.0))
        .gap_y(px(20.0))
        .child(group("Style", styles, theme))
        .child(group("Brightness", modes, theme))
        .child(group("Contrast", contrasts, theme))
        .child(group("Motion", motion, theme))
        .child(group("Source color", std::iter::once(system).chain(seeds), theme))
        .child(group("Scheme", variants, theme))
}

/// The standard HCT tone stops, kept separate from semantic role colors
const TONES: [(u8, &str); 13] = [
    (0, "0"),
    (10, "10"),
    (20, "20"),
    (30, "30"),
    (40, "40"),
    (50, "50"),
    (60, "60"),
    (70, "70"),
    (80, "80"),
    (90, "90"),
    (95, "95"),
    (99, "99"),
    (100, "100"),
];

struct PaletteCache {
    config: ColorConfig,
    colors: [[Hsla; TONES.len()]; PaletteRole::ALL.len()],
}

impl PaletteCache {
    fn new(theme: &Theme) -> Self {
        Self { config: theme.config, colors: PaletteRole::ALL.map(|p| TONES.map(|(tone, _)| theme.colors.tone(p, tone))) }
    }
}

fn palettes(theme: &Theme, width: f32, colors: &[[Hsla; TONES.len()]; PaletteRole::ALL.len()]) -> Div {
    let rows = [
        (PaletteRole::Primary, "Primary"),
        (PaletteRole::Secondary, "Secondary"),
        (PaletteRole::Tertiary, "Tertiary"),
        (PaletteRole::Neutral, "Neutral"),
        (PaletteRole::NeutralVariant, "Neutral variant"),
        (PaletteRole::Error, "Error"),
    ]
    .map(|(palette, name)| {
        let tones = TONES.into_iter().enumerate().map(|(i, (tone, label))| {
            let bg = colors[palette as usize][i];
            let fg = colors[PaletteRole::Neutral as usize][if tone < 50 { TONES.len() - 1 } else { 0 }];
            let detail = format!("{name} {tone}  #{:06X}", to_rgb(bg));
            div()
                .min_w_0()
                .h(px(SHORT))
                .bg(bg)
                .text_color(fg)
                .typeset(TypeRole::LabelMedium, &theme.typography)
                .child(Tooltip::plain(format!("tone-{name}-{tone}"), detail).child(div().p(px(space::ITEM)).child(label)))
        });
        div()
            .flex()
            .flex_col()
            .gap(px(space::ITEM))
            .child(text(TypeRole::TitleSmall, R::OnSurfaceVariant, name, theme))
            .child(block(theme).grid().grid_cols(column_count(width, 48.0, TONES.len())).children(tones))
    });
    div().flex().flex_col().gap(px(space::GROUP)).children(rows)
}

fn roles(theme: &Theme, width: f32) -> Div {
    let accents = ACCENTS.map(|[role, on, container, on_container]| {
        block(theme)
            .flex()
            .flex_col()
            .child(swatch(role, TALL, theme).flex_none())
            .child(swatch(on, SHORT, theme).flex_none())
            .child(swatch(container, TALL, theme).flex_none())
            .child(swatch(on_container, SHORT, theme).flex_none())
    });
    let fixed = FIXED.map(|[role, dim, on, on_variant]| {
        block(theme)
            .flex()
            .flex_col()
            .child(div().flex().child(swatch(role, TALL, theme)).child(swatch(dim, TALL, theme)))
            .child(swatch(on, SHORT, theme).flex_none())
            .child(swatch(on_variant, SHORT, theme).flex_none())
    });
    // Scrim and shadow are near black in both schemes, so their labels take the fixed light tone
    let on_dark = theme.color(if theme.colors.dark { R::OnSurface } else { R::InverseOnSurface });
    let overlays = block(theme).flex().child(tile(theme.color(R::Scrim), on_dark, "Scrim", SHORT, theme)).child(tile(
        theme.colors.shadow,
        on_dark,
        "Shadow",
        SHORT,
        theme,
    ));
    div()
        .flex()
        .flex_col()
        .gap(px(GAP))
        .child(columns(accents, column_count(width, 220.0, ACCENTS.len())))
        .child(columns(fixed, column_count(width, 300.0, FIXED.len())))
        .child(strip(&SURFACES, TALL, width, theme))
        .child(strip(&CONTAINERS, TALL, width, theme))
        .child(strip(&ON_SURFACE, SHORT, width, theme))
        .child(columns([strip(&INVERSE, SHORT, width / 2.0, theme), overlays], column_count(width, 380.0, 2)))
}

pub fn scene(demo: &super::Demo, window: &mut Window, cx: &mut Context<Gallery>) -> AnyElement {
    let theme = cx.theme().clone();
    use material_gpui::core::tokens::{navigation_rail_collapsed as rail, navigation_rail_expanded as expanded};
    let rail_width = if theme.style.is_expressive() {
        if demo.rail_expanded { expanded::CONTAINER_WIDTH_MINIMUM } else { rail::CONTAINER_WIDTH }
    } else {
        rail::NARROW_CONTAINER_WIDTH
    };
    let width = f32::from(window.viewport_size().width) - rail_width - 2.0 * space::MARGIN;
    let tabs = Tabs::secondary("theme-tabs", demo.theme_tab)
        .tab(Tab::new("Color roles"))
        .tab(Tab::new("Tonal palettes"))
        .tab(Tab::new("Shape & motion"))
        .on_select(super::pick(cx, |d, i| d.theme_tab = i));
    let samples = if demo.theme_tab == 0 {
        roles(&theme, width)
    } else if demo.theme_tab == 1 {
        let cached = window.use_keyed_state("theme-palettes", cx, |_, _| PaletteCache::new(&theme));
        let colors = cached.update(cx, |c, _| {
            if c.config != theme.config {
                *c = PaletteCache::new(&theme);
            }
            c.colors
        });
        palettes(&theme, width, &colors)
    } else {
        shape_and_motion(&theme)
    };
    let bar = TopAppBar::small("theme-bar", "Theme");
    let body = div()
        .flex()
        .flex_col()
        .gap(px(space::SECTION))
        .px(px(space::MARGIN))
        .pb(px(space::SECTION))
        .child(controls(&theme, cx))
        .child(tabs)
        .child(samples);
    super::scroll_linked_layout("theme-scroll", bar, body, window, cx)
}

fn shape_and_motion(theme: &Theme) -> Div {
    let shapes = [
        ("None", ShapeKey::CornerNone),
        ("Extra small", ShapeKey::CornerExtraSmall),
        ("Small", ShapeKey::CornerSmall),
        ("Medium", ShapeKey::CornerMedium),
        ("Large", ShapeKey::CornerLarge),
        ("Extra large", ShapeKey::CornerExtraLarge),
        ("Full", ShapeKey::CornerFull),
    ];
    let shape_tiles = shapes.into_iter().map(|(name, key)| {
        let r = key.corners().resolve(112.0, 72.0).top_start;
        div()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .w(px(120.0))
            .h(px(72.0))
            .rounded(px(r))
            .bg(theme.color(R::SecondaryContainer))
            .text_color(theme.color(R::OnSecondaryContainer))
            .typeset(TypeRole::LabelMedium, &theme.typography)
            .child(name)
            .child(text(TypeRole::LabelSmall, R::OnSecondaryContainer, format!("{r:.0} dp"), theme))
    });
    let mode_summary = if theme.style.is_expressive() {
        "M3 Expressive · physics springs (damping 0.6–0.8, expressive spatial & effects)"
    } else {
        "M3 Baseline · Flutter 3.50.3 timed curves (emphasized, standard, legacy cubic)"
    };
    div()
        .flex()
        .flex_col()
        .gap(px(space::GROUP))
        .child(text(TypeRole::TitleSmall, R::OnSurfaceVariant, "Shape scale", theme))
        .child(div().flex().flex_wrap().gap(px(12.0)).children(shape_tiles))
        .child(text(TypeRole::TitleSmall, R::OnSurfaceVariant, "Active motion scheme", theme))
        .child(
            div().p(px(16.0)).rounded(px(ShapeKey::CornerMedium.corners().top_start)).bg(theme.color(R::SurfaceContainerLow)).child(text(
                TypeRole::BodyMedium,
                R::OnSurface,
                mode_summary,
                theme,
            )),
        )
}
