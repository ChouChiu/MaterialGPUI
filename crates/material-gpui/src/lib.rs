//! Material Design components for GPUI
//!
//! Call [`init`] once at startup, then build UI from [`features`]. The theme lives in
//! [`core::theme::Theme`] and can be changed at runtime with [`core::theme::Theme::update`]

pub mod core;
pub mod features;
pub mod platform;
pub mod shared;

use gpui::{App, Context, InteractiveElement, KeyBinding, Window, actions};

use crate::core::theme::{Theme, is_dark};

/// Common imports for apps using this crate
pub mod prelude {
    pub use crate::core::color::{ColorConfig, ColorScheme, ColorSpec, Contrast, PaletteRole, SchemeVariant};
    pub use crate::core::style::DesignStyle;
    pub use crate::core::theme::{ActiveTheme, SeedSource, Theme, ThemeMode};
    pub use crate::core::tokens::{ColorRole, ShapeKey, TypeRole};
    pub use crate::features::button::{Button, ButtonShape, ButtonSize, ButtonVariant};
}

actions!(material, [FocusNext, FocusPrevious]);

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
