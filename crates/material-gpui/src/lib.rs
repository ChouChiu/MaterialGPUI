//! Material Design 3 and M3 Expressive components for GPUI, with dynamic color
//!
//! ## Quick start
//!
//! Call [`init`] once at application startup, install [`follow_window`] inside each window's root
//! view so light/dark appearance and system accent changes stay in sync, and wrap the window's
//! root element in [`focus_navigation`] (with a tracked focus handle) for Tab traversal:
//!
//! ```no_run
//! use gpui::{App, Context, FocusHandle, InteractiveElement, IntoElement, ParentElement, Render, Styled, Window, div};
//! use material_gpui::prelude::*;
//!
//! struct Root {
//!     focus: FocusHandle,
//! }
//!
//! impl Root {
//!     fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
//!         material_gpui::follow_window(window, cx);
//!         let focus = cx.focus_handle();
//!         focus.focus(window, cx);
//!         Self { focus }
//!     }
//! }
//!
//! impl Render for Root {
//!     fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
//!         let bg = cx.theme().color(ColorRole::Surface);
//!         material_gpui::focus_navigation(div().track_focus(&self.focus).size_full().bg(bg))
//!             .child(Button::filled("hello", "Hello Material"))
//!     }
//! }
//!
//! fn setup(cx: &mut App) {
//!     material_gpui::init(cx);
//!     // Optional runtime overrides:
//!     Theme::update(cx, |t| t.style = DesignStyle::M3e);
//!     material_gpui::set_reduce_motion_preference(cx, None);
//! }
//! ```
//!
//! ## Crate layout
//!
//! - [`core`]: design tokens (`core::tokens`), dynamic color (`core::color`), typography
//!   (`core::typography`), spacing scale (`core::spacing`), motion springs and curves
//!   (`core::motion`), design styles (`core::style`), and the global [`core::theme::Theme`]
//! - [`platform`]: operating-system accent color and reduced-motion watchers (Linux, Windows, macOS)
//! - [`shared`]: cross-component primitives (interaction surfaces, ripples, elevation shadows,
//!   overlays, presence transitions, icons, text input, and expressive shape morphing)
//! - [`features`]: Material Design component families, each re-exported from its own submodule
//!
//! ## Cargo features
//!
//! Both features are enabled by default:
//! - `embed-fonts`: bundles static Roboto Flex instances (about 290 KB) instead of relying on
//!   system fonts
//! - `embed-icons`: bundles Material Symbols Outlined (outlined and filled, about 2.8 MB) and
//!   enables icon outline shaping via HarfRust and Skrifa

pub mod core;
pub mod features;
pub mod platform;
pub mod shared;

use gpui::{App, Context, InteractiveElement, KeyBinding, Window, actions};

use crate::core::theme::{Theme, is_dark};

/// Common theme, token, and button imports for applications using this crate
///
/// Includes the core theming types ([`Theme`], [`core::theme::ActiveTheme`],
/// [`core::style::DesignStyle`], [`core::color::ColorConfig`], [`core::tokens::ColorRole`],
/// [`core::tokens::ShapeKey`], [`core::tokens::TypeRole`]), the lifecycle helpers ([`init`],
/// [`follow_window`], [`focus_navigation`]), and [`features::button::Button`] types. Import other
/// component families directly from [`features`] (for example `material_gpui::features::dialog::Dialog`)
pub mod prelude {
    pub use crate::core::color::{ColorConfig, ColorScheme, ColorSpec, Contrast, PaletteRole, SchemeVariant};
    pub use crate::core::style::DesignStyle;
    pub use crate::core::theme::{ActiveTheme, SeedSource, Theme, ThemeMode};
    pub use crate::core::tokens::{ColorRole, ShapeKey, TypeRole};
    pub use crate::features::button::{Button, ButtonShape, ButtonSize, ButtonVariant};
    pub use crate::{focus_navigation, follow_window, init};
}

actions!(
    material,
    [
        /// Move keyboard focus to the next tab stop in the window
        FocusNext,
        /// Move keyboard focus to the previous tab stop in the window
        FocusPrevious,
    ]
);

/// Bind Tab and Shift+Tab to keyboard focus navigation, see [`focus_navigation`]
pub fn bind_focus_keys(cx: &mut App) {
    cx.bind_keys([KeyBinding::new("tab", FocusNext, None), KeyBinding::new("shift-tab", FocusPrevious, None)]);
}

/// Handle focus navigation on a window's root element; GPUI has no built-in Tab traversal
///
/// Key bindings only reach elements on the focused path, so the root element must also
/// `track_focus` a handle that is focused when the window opens
pub fn focus_navigation<E: InteractiveElement>(el: E) -> E {
    el.on_action(|_: &FocusNext, window, cx| window.focus_next(cx)).on_action(|_: &FocusPrevious, window, cx| window.focus_prev(cx))
}

struct MotionPreference {
    system: bool,
    override_value: Option<bool>,
}

impl gpui::Global for MotionPreference {}

/// Follow the desktop preference with `None`, or override it for this app with `Some`
pub fn set_reduce_motion_preference(cx: &mut App, preference: Option<bool>) {
    let system = cx.reduce_motion();
    if !cx.has_global::<MotionPreference>() {
        cx.set_global(MotionPreference { system, override_value: None });
    }
    let state = cx.global_mut::<MotionPreference>();
    let changed = state.override_value != preference;
    state.override_value = preference;
    let reduced = preference.unwrap_or(state.system);
    if changed && cx.reduce_motion() == reduced {
        cx.refresh_windows();
    }
    cx.set_reduce_motion(reduced);
}

/// The explicit app override, if one is set
pub fn reduce_motion_override(cx: &App) -> Option<bool> {
    cx.try_global::<MotionPreference>().and_then(|state| state.override_value)
}

fn set_system_motion(cx: &mut App, reduced: bool) {
    let state = cx.global_mut::<MotionPreference>();
    state.system = reduced;
    let reduced = state.override_value.unwrap_or(reduced);
    cx.set_reduce_motion(reduced);
}

/// Register the embedded fonts, install the theme global, bind focus keys, and start following the system accent color and
/// appearance
pub fn init(cx: &mut App) {
    shared::fonts::register(cx);
    bind_focus_keys(cx);
    shared::text_input::bind_keys(cx);
    let mut theme = Theme::default();
    theme.resolve_system(None, Some(is_dark(cx.window_appearance())));
    cx.set_global(theme);
    if !cx.has_global::<MotionPreference>() {
        let system = cx.reduce_motion();
        cx.set_global(MotionPreference { system, override_value: None });
    }
    if let Some(reduced) = platform::reduced_motion() {
        set_system_motion(cx, reduced);
    }
    platform::watch_reduced_motion(cx, |reduced, cx| set_system_motion(cx, reduced));
    platform::watch_accent(cx, |accent, cx| {
        if cx.global_mut::<Theme>().resolve_system(Some(accent), None) {
            cx.refresh_windows();
        }
    });
}

/// Keep the theme in step with a window: light or dark appearance, and accent sources without a
/// change signal. Call once from the root view of each window
pub fn follow_window<T: 'static>(window: &mut Window, cx: &mut Context<T>) {
    cx.observe_window_appearance(window, |_, window, cx| {
        if cx.global_mut::<Theme>().resolve_system(None, Some(is_dark(window.appearance()))) {
            cx.refresh_windows();
        }
    })
    .detach();
    cx.observe_window_activation(window, |_, window, cx| {
        if window.is_window_active() {
            platform::refresh_accent(cx);
            if cx.has_global::<MotionPreference>()
                && let Some(reduced) = platform::reduced_motion()
            {
                set_system_motion(cx, reduced);
            }
        }
    })
    .detach();
}
