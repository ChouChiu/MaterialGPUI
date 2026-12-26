//! The app-wide theme, stored as a GPUI global

use gpui::{App, Global, Hsla, WindowAppearance};

use super::color::{ColorConfig, ColorScheme, ColorSpec};
use super::style::DesignStyle;
use super::tokens::ColorRole;
use super::typography::Typography;

/// Light, dark, or follow the window appearance
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum ThemeMode {
    /// Always use the light color scheme
    Light,
    /// Always use the dark color scheme
    Dark,
    /// Follow the operating system and window appearance
    #[default]
    System,
}

/// Where the seed color comes from
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SeedSource {
    /// A fixed `0xRRGGBB` seed
    Manual(u32),
    /// The operating system accent color, falling back to the given seed when unavailable
    System {
        /// `0xRRGGBB` seed used when the platform does not report an accent color
        fallback: u32,
    },
}

impl Default for SeedSource {
    fn default() -> Self {
        Self::System { fallback: ColorConfig::BASELINE_SEED }
    }
}

/// Active Material Design theme stored as a GPUI global
#[derive(Debug, Clone)]
pub struct Theme {
    /// Active Material design style (`Md3` baseline or `M3e` expressive)
    pub style: DesignStyle,
    /// Light, dark, or system-following brightness mode
    pub mode: ThemeMode,
    /// Whether the seed color is fixed or tracks the platform accent
    pub seed: SeedSource,
    /// Color spec revision, `None` follows the design style (see [`ColorSpec::for_style`])
    pub spec: Option<ColorSpec>,
    /// Inputs of the current scheme, `config.seed`, `config.dark` and `config.spec` are resolved
    /// from `seed`, `mode` and `spec`; edit `config.variant` and `config.contrast` in place
    pub config: ColorConfig,
    /// Resolved semantic color roles and tonal palettes
    pub colors: ColorScheme,
    /// Active font families for brand and plain type roles
    pub typography: Typography,
    /// Last accent color reported by the platform, if any
    system_accent: Option<u32>,
    /// Last light or dark appearance reported by the platform
    system_dark: bool,
    /// The config `colors` was generated from; callers may edit `config` in place (variant,
    /// contrast), so it cannot be compared against itself
    built: ColorConfig,
}

impl Global for Theme {}

impl Default for Theme {
    fn default() -> Self {
        let style = DesignStyle::default();
        let config = ColorConfig { spec: ColorSpec::for_style(style), ..ColorConfig::default() };
        Self {
            style,
            mode: ThemeMode::default(),
            seed: SeedSource::default(),
            spec: None,
            config,
            colors: ColorScheme::new(config),
            typography: Typography::default(),
            system_accent: None,
            system_dark: false,
            built: config,
        }
    }
}

impl Theme {
    /// Read the global [`Theme`] installed by [`crate::init`]
    pub fn global(cx: &App) -> &Self {
        cx.global::<Self>()
    }

    /// Last accent color reported by the operating system as `0xRRGGBB`, if any
    pub fn system_accent(&self) -> Option<u32> {
        self.system_accent
    }

    /// Look up the resolved [`Hsla`] for a semantic [`ColorRole`]
    pub fn color(&self, role: ColorRole) -> Hsla {
        self.colors[role]
    }

    /// Change the theme through `f`, regenerate colors if any input changed, and repaint
    pub fn update(cx: &mut App, f: impl FnOnce(&mut Self)) {
        let theme = cx.global_mut::<Self>();
        f(theme);
        theme.resolve_system(None, None);
        cx.refresh_windows();
    }

    /// Record new system state if given, then recompute `config` and `colors` from mode and seed
    ///
    /// Returns whether the colors changed, so platform signals that repeat the current state
    /// (portal echoes, window activation) do not repaint every window
    pub fn resolve_system(&mut self, accent: Option<Option<u32>>, dark: Option<bool>) -> bool {
        if let Some(accent) = accent {
            self.system_accent = accent;
        }
        if let Some(dark) = dark {
            self.system_dark = dark;
        }
        let seed = match self.seed {
            SeedSource::Manual(seed) => seed,
            SeedSource::System { fallback } => self.system_accent.unwrap_or(fallback),
        };
        let dark = match self.mode {
            ThemeMode::Light => false,
            ThemeMode::Dark => true,
            ThemeMode::System => self.system_dark,
        };
        let spec = self.spec.unwrap_or(ColorSpec::for_style(self.style));
        self.config = ColorConfig { seed, dark, spec, ..self.config };
        if self.config != self.built {
            self.built = self.config;
            self.colors = ColorScheme::new(self.config);
            return true;
        }
        false
    }
}

/// Whether a GPUI [`WindowAppearance`] represents a dark appearance
pub fn is_dark(appearance: WindowAppearance) -> bool {
    matches!(appearance, WindowAppearance::Dark | WindowAppearance::VibrantDark)
}

/// Shorthand for reading the theme from any context that derefs to [`App`]
pub trait ActiveTheme {
    /// Borrow the active global [`Theme`]
    fn theme(&self) -> &Theme;
}

impl ActiveTheme for App {
    fn theme(&self) -> &Theme {
        Theme::global(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::color::{Contrast, SchemeVariant};

    #[test]
    fn editing_config_in_place_regenerates_colors() {
        let mut theme = Theme { seed: SeedSource::Manual(ColorConfig::BASELINE_SEED), ..Theme::default() };
        theme.resolve_system(None, None);
        let before = theme.color(ColorRole::Primary);
        theme.config.variant = SchemeVariant::Monochrome;
        assert!(theme.resolve_system(None, None));
        assert_ne!(theme.color(ColorRole::Primary), before);
        theme.config.contrast = Contrast::High;
        assert!(theme.resolve_system(None, None));
        // Nothing changed since the last build
        assert!(!theme.resolve_system(None, None));
    }

    #[test]
    fn color_spec_follows_the_design_style_unless_overridden() {
        let mut theme = Theme { seed: SeedSource::Manual(ColorConfig::BASELINE_SEED), ..Theme::default() };
        theme.resolve_system(None, None);
        assert_eq!(theme.config.spec, ColorSpec::Spec2025);
        let expressive = theme.color(ColorRole::InverseSurface);
        theme.style = DesignStyle::Md3;
        assert!(theme.resolve_system(None, None));
        assert_eq!(theme.config.spec, ColorSpec::Spec2021);
        assert_ne!(theme.color(ColorRole::InverseSurface), expressive);
        theme.spec = Some(ColorSpec::Spec2025);
        assert!(theme.resolve_system(None, None));
        assert_eq!(theme.color(ColorRole::InverseSurface), expressive);
    }
}
