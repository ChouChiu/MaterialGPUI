//! Dynamic color: build a full Material color scheme from one seed color
//!
//! Wraps material-colors (a port of Google's material-color-utilities). Spec:
//! <https://m3.material.io/styles/color/dynamic/choosing-a-source>

use gpui::{Hsla, Rgba};
use material_colors::color::Rgb;
use material_colors::dynamic_color::{DynamicScheme, Platform, SpecVersion, Variant};
use material_colors::palette::TonalPalette;
use material_colors::scheme::Scheme;

use super::style::DesignStyle;
use super::tokens::ColorRole;

/// Scheme variant, how far palettes drift from the seed's hue and chroma
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum SchemeVariant {
    /// Default Material You palette with muted secondary and shifted tertiary hues
    #[default]
    TonalSpot,
    /// Low-chroma palette close to grayscale
    Neutral,
    /// Higher-chroma primary and secondary palettes
    Vibrant,
    /// Detached, playful tertiary and secondary hues for expressive themes
    Expressive,
    /// Preserves the exact source color as primary container regardless of chroma
    Fidelity,
    /// Preserves the source color while keeping secondary and tertiary harmonious
    Content,
    /// Playful scheme pairing chromatic accents with neutral surfaces
    Rainbow,
    /// Playful scheme with a distinct shifted primary and secondary pairing
    FruitSalad,
    /// Pure grayscale scheme with zero chroma
    Monochrome,
}

impl SchemeVariant {
    /// All nine scheme variants in display order
    pub const ALL: [Self; 9] = [
        Self::TonalSpot,
        Self::Neutral,
        Self::Vibrant,
        Self::Expressive,
        Self::Fidelity,
        Self::Content,
        Self::Rainbow,
        Self::FruitSalad,
        Self::Monochrome,
    ];

    fn upstream(self) -> Variant {
        match self {
            Self::TonalSpot => Variant::TonalSpot,
            Self::Neutral => Variant::Neutral,
            Self::Vibrant => Variant::Vibrant,
            Self::Expressive => Variant::Expressive,
            Self::Fidelity => Variant::Fidelity,
            Self::Content => Variant::Content,
            Self::Rainbow => Variant::Rainbow,
            Self::FruitSalad => Variant::FruitSalad,
            Self::Monochrome => Variant::Monochrome,
        }
    }
}

/// Color spec revision, 2025 and later are the M3 Expressive color rules
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum ColorSpec {
    /// Original Material 3 (2021) dynamic color rules
    Spec2021,
    /// Material 3 Expressive (2025) dynamic color rules
    #[default]
    Spec2025,
    /// Material 3 (2026) dynamic color rules
    Spec2026,
}

impl ColorSpec {
    /// All supported color spec revisions in chronological order
    pub const ALL: [Self; 3] = [Self::Spec2021, Self::Spec2025, Self::Spec2026];

    /// The revision a design style is specified against: baseline M3 keeps the 2021 rules,
    /// M3 Expressive uses the 2025 ones
    pub const fn for_style(style: DesignStyle) -> Self {
        if style.is_expressive() { Self::Spec2025 } else { Self::Spec2021 }
    }

    fn upstream(self) -> SpecVersion {
        match self {
            Self::Spec2021 => SpecVersion::Spec2021,
            Self::Spec2025 => SpecVersion::Spec2025,
            Self::Spec2026 => SpecVersion::Spec2026,
        }
    }
}

/// The three user-selectable contrast levels
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Contrast {
    /// Default WCAG AA contrast (`0.0`)
    #[default]
    Standard,
    /// Elevated contrast (`0.5`)
    Medium,
    /// Maximum WCAG AAA-oriented contrast (`1.0`)
    High,
}

impl Contrast {
    /// All three contrast levels from lowest to highest
    pub const ALL: [Self; 3] = [Self::Standard, Self::Medium, Self::High];

    /// Upstream numeric contrast level (`0.0`, `0.5`, or `1.0`)
    pub const fn level(self) -> f64 {
        match self {
            Self::Standard => 0.0,
            Self::Medium => 0.5,
            Self::High => 1.0,
        }
    }
}

/// Inputs that fully determine a color scheme
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ColorConfig {
    /// Seed as `0xRRGGBB`
    pub seed: u32,
    /// Palette generation algorithm
    pub variant: SchemeVariant,
    /// Material dynamic color specification revision
    pub spec: ColorSpec,
    /// Requested contrast tier
    pub contrast: Contrast,
    /// Whether to generate the dark theme (`true`) or light theme (`false`)
    pub dark: bool,
}

impl ColorConfig {
    /// Google's baseline purple
    pub const BASELINE_SEED: u32 = 0x6750A4;

    /// Build a light, standard-contrast `TonalSpot` config using [`ColorSpec::Spec2025`]
    pub const fn new(seed: u32) -> Self {
        Self { seed, variant: SchemeVariant::TonalSpot, spec: ColorSpec::Spec2025, contrast: Contrast::Standard, dark: false }
    }
}

impl Default for ColorConfig {
    fn default() -> Self {
        Self::new(Self::BASELINE_SEED)
    }
}

/// Resolved color roles
#[derive(Debug, Clone, PartialEq)]
pub struct ColorScheme {
    roles: [Hsla; ColorRole::ALL.len()],
    /// Elevation shadow color for this scheme
    pub shadow: Hsla,
    /// Whether this scheme is dark (`true`) or light (`false`)
    pub dark: bool,
    palettes: [TonalPalette; PaletteRole::ALL.len()],
}

/// The six HCT tonal palettes underlying a Material color scheme
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PaletteRole {
    /// Key accent palette
    Primary,
    /// Supporting accent palette
    Secondary,
    /// Complementary accent palette
    Tertiary,
    /// Surfaces and high-emphasis text palette
    Neutral,
    /// Outlines, surface variants and medium-emphasis text palette
    NeutralVariant,
    /// Semantic error palette
    Error,
}

impl PaletteRole {
    /// All six tonal palettes in Material spec order
    pub const ALL: [Self; 6] = [Self::Primary, Self::Secondary, Self::Tertiary, Self::Neutral, Self::NeutralVariant, Self::Error];
}

/// Convert an opaque `0xRRGGBB` color into GPUI [`Hsla`]
pub fn hsla(rgb: u32) -> Hsla {
    Rgba { r: ((rgb >> 16) & 0xFF) as f32 / 255.0, g: ((rgb >> 8) & 0xFF) as f32 / 255.0, b: (rgb & 0xFF) as f32 / 255.0, a: 1.0 }.into()
}

/// Blend from `a` to `b` in premultiplied sRGB with `t` clamped to `0..=1`
///
/// Premultiplied blending matches CSS / Flutter `Color.lerp` and prevents light colors fading
/// to or from `transparent_black()` from passing through muddy dark gray
pub fn mix(a: Hsla, b: Hsla, t: f32) -> Hsla {
    let (a, b, t) = (Rgba::from(a), Rgba::from(b), t.clamp(0.0, 1.0));
    let l = |x: f32, y: f32| x + (y - x) * t;
    let out_a = l(a.a, b.a);
    if out_a <= 1e-5 {
        return Rgba { r: 0.0, g: 0.0, b: 0.0, a: 0.0 }.into();
    }
    if a.a <= 1e-5 {
        return Rgba { r: b.r, g: b.g, b: b.b, a: out_a }.into();
    }
    if b.a <= 1e-5 {
        return Rgba { r: a.r, g: a.g, b: a.b, a: out_a }.into();
    }
    let r = l(a.r * a.a, b.r * b.a) / out_a;
    let g = l(a.g * a.a, b.g * b.a) / out_a;
    let b_ch = l(a.b * a.a, b.b * b.a) / out_a;
    Rgba { r: r.clamp(0.0, 1.0), g: g.clamp(0.0, 1.0), b: b_ch.clamp(0.0, 1.0), a: out_a }.into()
}

/// WCAG relative luminance of an opaque sRGB color
pub fn luminance(c: Hsla) -> f32 {
    let c = Rgba::from(c);
    let lin = |v: f32| if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) };
    0.2126 * lin(c.r) + 0.7152 * lin(c.g) + 0.0722 * lin(c.b)
}

/// WCAG contrast ratio of two opaque colors, from 1 (identical) to 21 (black and white)
pub fn contrast_ratio(a: Hsla, b: Hsla) -> f32 {
    let (x, y) = (luminance(a), luminance(b));
    (x.max(y) + 0.05) / (x.min(y) + 0.05)
}

/// Round an sRGB color to its `0xRRGGBB` representation, ignoring alpha
pub fn to_rgb(c: Hsla) -> u32 {
    let c = Rgba::from(c);
    let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u32;
    (byte(c.r) << 16) | (byte(c.g) << 8) | byte(c.b)
}

fn from_rgb(c: Rgb) -> Hsla {
    hsla(((c.red as u32) << 16) | ((c.green as u32) << 8) | c.blue as u32)
}

fn pick(s: &Scheme, role: ColorRole) -> Rgb {
    use ColorRole as R;
    match role {
        R::Background => s.background,
        R::Error => s.error,
        R::ErrorContainer => s.error_container,
        R::InverseOnSurface => s.inverse_on_surface,
        R::InversePrimary => s.inverse_primary,
        R::InverseSurface => s.inverse_surface,
        R::OnBackground => s.on_background,
        R::OnError => s.on_error,
        R::OnErrorContainer => s.on_error_container,
        R::OnPrimary => s.on_primary,
        R::OnPrimaryContainer => s.on_primary_container,
        R::OnPrimaryFixed => s.on_primary_fixed,
        R::OnPrimaryFixedVariant => s.on_primary_fixed_variant,
        R::OnSecondary => s.on_secondary,
        R::OnSecondaryContainer => s.on_secondary_container,
        R::OnSecondaryFixed => s.on_secondary_fixed,
        R::OnSecondaryFixedVariant => s.on_secondary_fixed_variant,
        R::OnSurface => s.on_surface,
        R::OnSurfaceVariant => s.on_surface_variant,
        R::OnTertiary => s.on_tertiary,
        R::OnTertiaryContainer => s.on_tertiary_container,
        R::OnTertiaryFixed => s.on_tertiary_fixed,
        R::OnTertiaryFixedVariant => s.on_tertiary_fixed_variant,
        R::Outline => s.outline,
        R::OutlineVariant => s.outline_variant,
        R::Primary => s.primary,
        R::PrimaryContainer => s.primary_container,
        R::PrimaryFixed => s.primary_fixed,
        R::PrimaryFixedDim => s.primary_fixed_dim,
        R::Scrim => s.scrim,
        R::Secondary => s.secondary,
        R::SecondaryContainer => s.secondary_container,
        R::SecondaryFixed => s.secondary_fixed,
        R::SecondaryFixedDim => s.secondary_fixed_dim,
        R::Surface => s.surface,
        R::SurfaceBright => s.surface_bright,
        R::SurfaceContainer => s.surface_container,
        R::SurfaceContainerHigh => s.surface_container_high,
        R::SurfaceContainerHighest => s.surface_container_highest,
        R::SurfaceContainerLow => s.surface_container_low,
        R::SurfaceContainerLowest => s.surface_container_lowest,
        R::SurfaceDim => s.surface_dim,
        R::SurfaceTint => s.surface_tint,
        R::SurfaceVariant => s.surface_variant,
        R::Tertiary => s.tertiary,
        R::TertiaryContainer => s.tertiary_container,
        R::TertiaryFixed => s.tertiary_fixed,
        R::TertiaryFixedDim => s.tertiary_fixed_dim,
    }
}

impl ColorScheme {
    /// Resolve all semantic [`ColorRole`]s and tonal palettes for `config`
    pub fn new(config: ColorConfig) -> Self {
        let source = Rgb::from_u32(config.seed);
        // Resolve only the requested brightness, and retain the very same palettes the roles
        // use; ThemeBuilder's deprecated CorePalette does not follow variant or color spec
        let dynamic = DynamicScheme::from_spec(
            source.into(),
            config.variant.upstream(),
            config.dark,
            Some(config.contrast.level()),
            Platform::Phone,
            config.spec.upstream(),
        );
        let palettes = [
            dynamic.primary_palette,
            dynamic.secondary_palette,
            dynamic.tertiary_palette,
            dynamic.neutral_palette,
            dynamic.neutral_variant_palette,
            dynamic.error_palette,
        ];
        let scheme = Scheme::from(dynamic);
        Self { roles: ColorRole::ALL.map(|r| from_rgb(pick(&scheme, r))), shadow: from_rgb(scheme.shadow), dark: config.dark, palettes }
    }

    /// A tone from black (0) to white (100), clamped to that range
    ///
    /// Use semantic roles for component colors; palette tones are for color tools and artwork
    pub fn tone(&self, palette: PaletteRole, tone: u8) -> Hsla {
        from_rgb(self.palettes[palette as usize].tone(i32::from(tone.min(100))))
    }
}

impl std::ops::Index<ColorRole> for ColorScheme {
    type Output = Hsla;

    fn index(&self, role: ColorRole) -> &Hsla {
        &self.roles[role as usize]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn baseline_seed_matches_published_2021_scheme() {
        // Material Theme Builder output for #6750A4, spec 2021, tonal spot
        let light = ColorScheme::new(ColorConfig { spec: ColorSpec::Spec2021, ..ColorConfig::default() });
        assert_eq!(to_rgb(light[ColorRole::Primary]), 0x65558F);
        assert_eq!(to_rgb(light[ColorRole::OnPrimary]), 0xFFFFFF);
    }

    #[test]
    fn on_pairs_meet_wcag_aa_for_every_variant() {
        use ColorRole as R;
        let pairs = [
            (R::OnPrimary, R::Primary),
            (R::OnSecondary, R::Secondary),
            (R::OnTertiary, R::Tertiary),
            (R::OnError, R::Error),
            (R::OnPrimaryContainer, R::PrimaryContainer),
            (R::OnSecondaryContainer, R::SecondaryContainer),
            (R::OnTertiaryContainer, R::TertiaryContainer),
            (R::OnErrorContainer, R::ErrorContainer),
            (R::OnSurface, R::Surface),
            (R::OnSurfaceVariant, R::SurfaceContainerHighest),
            (R::InverseOnSurface, R::InverseSurface),
            (R::OnPrimaryFixed, R::PrimaryFixed),
            (R::OnSecondaryFixed, R::SecondaryFixed),
            (R::OnTertiaryFixed, R::TertiaryFixed),
        ];
        for style in DesignStyle::ALL {
            for contrast in Contrast::ALL {
                for variant in SchemeVariant::ALL {
                    for dark in [false, true] {
                        for seed in [ColorConfig::BASELINE_SEED, 0x3DAEE9, 0xE07814, 0x815FAF] {
                            let s = ColorScheme::new(ColorConfig { seed, variant, dark, contrast, spec: ColorSpec::for_style(style) });
                            for (fg, bg) in pairs {
                                let ratio = contrast_ratio(s[fg], s[bg]);
                                assert!(
                                    ratio >= 4.5,
                                    "{fg:?} on {bg:?} {style:?} {contrast:?} {variant:?} dark={dark} seed={seed:06X}: {ratio}"
                                );
                            }
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn palette_endpoints_and_rgb_roundtrips() {
        let s = ColorScheme::new(ColorConfig::default());
        for palette in PaletteRole::ALL {
            assert_eq!(to_rgb(s.tone(palette, 0)), 0x000000);
            assert_eq!(to_rgb(s.tone(palette, 100)), 0xFFFFFF);
            assert_eq!(s.tone(palette, 255), s.tone(palette, 100));
        }
        for rgb in [0, 0xFFFFFF, 0x123456, ColorConfig::BASELINE_SEED] {
            assert_eq!(to_rgb(hsla(rgb)), rgb);
        }
        assert!((contrast_ratio(hsla(0), hsla(0xFFFFFF)) - 21.0).abs() < 0.0001);
    }

    #[test]
    fn mix_blends_in_rgb_and_clamps() {
        let (red, blue) = (hsla(0xFF0000), hsla(0x0000FF));
        assert_eq!(to_rgb(mix(red, blue, 0.5)), 0x800080);
        assert_eq!(to_rgb(mix(red, blue, -1.0)), 0xFF0000);
        assert_eq!(to_rgb(mix(red, blue, 2.0)), 0x0000FF);
        // Mixing with transparent black must keep the opaque color's RGB instead of darkening
        let white = hsla(0xFFFFFF);
        let mid = Rgba::from(mix(gpui::transparent_black(), white, 0.5));
        assert!((mid.r - 1.0).abs() < 1e-3 && (mid.g - 1.0).abs() < 1e-3 && (mid.b - 1.0).abs() < 1e-3);
        assert!((mid.a - 0.5).abs() < 1e-3);
    }

    #[test]
    fn high_contrast_increases_contrast() {
        let base = ColorScheme::new(ColorConfig::default());
        let high = ColorScheme::new(ColorConfig { contrast: Contrast::High, ..ColorConfig::default() });
        let r = |s: &ColorScheme| contrast_ratio(s[ColorRole::OnSurfaceVariant], s[ColorRole::Surface]);
        assert!(r(&high) > r(&base));
    }

    #[test]
    fn spec_2026_meets_wcag_aa_and_differs_from_2021() {
        use ColorRole as R;
        assert_eq!(ColorSpec::for_style(DesignStyle::Md3), ColorSpec::Spec2021);
        assert_eq!(ColorSpec::for_style(DesignStyle::M3e), ColorSpec::Spec2025);
        assert_eq!(ColorSpec::ALL, [ColorSpec::Spec2021, ColorSpec::Spec2025, ColorSpec::Spec2026]);

        let pairs = [
            (R::OnPrimary, R::Primary),
            (R::OnSecondary, R::Secondary),
            (R::OnTertiary, R::Tertiary),
            (R::OnError, R::Error),
            (R::OnPrimaryContainer, R::PrimaryContainer),
            (R::OnSecondaryContainer, R::SecondaryContainer),
            (R::OnTertiaryContainer, R::TertiaryContainer),
            (R::OnErrorContainer, R::ErrorContainer),
            (R::OnSurface, R::Surface),
            (R::OnSurfaceVariant, R::SurfaceContainerHighest),
            (R::InverseOnSurface, R::InverseSurface),
            (R::OnPrimaryFixed, R::PrimaryFixed),
            (R::OnSecondaryFixed, R::SecondaryFixed),
            (R::OnTertiaryFixed, R::TertiaryFixed),
        ];
        for contrast in Contrast::ALL {
            for variant in SchemeVariant::ALL {
                for dark in [false, true] {
                    for seed in [ColorConfig::BASELINE_SEED, 0x3DAEE9] {
                        let s = ColorScheme::new(ColorConfig { seed, variant, dark, contrast, spec: ColorSpec::Spec2026 });
                        for (fg, bg) in pairs {
                            let ratio = contrast_ratio(s[fg], s[bg]);
                            assert!(
                                ratio >= 4.5,
                                "Spec2026 {fg:?} on {bg:?} {contrast:?} {variant:?} dark={dark} seed={seed:06X}: {ratio}"
                            );
                        }
                    }
                }
            }
        }
        let s2021 = ColorScheme::new(ColorConfig { spec: ColorSpec::Spec2021, ..ColorConfig::default() });
        let s2026 = ColorScheme::new(ColorConfig { spec: ColorSpec::Spec2026, ..ColorConfig::default() });
        assert_ne!(to_rgb(s2021[R::InverseSurface]), to_rgb(s2026[R::InverseSurface]));
    }
}
