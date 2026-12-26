//! System accent color sources
//!
//! | Platform | Source | Change signal |
//! | --- | --- | --- |
//! | Linux | XDG desktop portal `org.freedesktop.appearance accent-color`, then KDE `kdeglobals` | portal `SettingChanged` or KDE config file changes |
//! | Windows | `UISettings::GetColorValue(Accent)` | `UISettings::ColorValuesChanged` |
//! | macOS | `NSColor.controlAccentColor` | re-read when a window is activated |

#[cfg(target_os = "linux")]
mod kde;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "linux")]
mod portal;
#[cfg(windows)]
mod windows;

use gpui::App;

/// Pack 0..=1 float channels into `0xRRGGBB`
#[cfg_attr(not(any(target_os = "linux", target_os = "macos")), allow(dead_code))]
pub(crate) fn pack(r: f64, g: f64, b: f64) -> u32 {
    let c = |v: f64| (v.clamp(0.0, 1.0) * 255.0).round() as u32;
    (c(r) << 16) | (c(g) << 8) | c(b)
}

/// Start delivering accent color changes to `on_change`, which also receives the initial value
///
/// Sources that do not exist on this machine are skipped silently, `on_change` then never runs
pub fn watch_accent(cx: &mut App, on_change: impl Fn(Option<u32>, &mut App) + 'static) {
    #[cfg(target_os = "linux")]
    portal::watch(cx, on_change);
    #[cfg(windows)]
    windows::watch(cx, on_change);
    #[cfg(target_os = "macos")]
    macos::watch(cx, on_change);
    #[cfg(not(any(target_os = "linux", windows, target_os = "macos")))]
    let _ = (cx, on_change);
}

/// Re-read sources that have no change signal, call when a window is activated
pub fn refresh_accent(cx: &mut App) {
    #[cfg(target_os = "macos")]
    macos::refresh(cx);
    #[cfg(not(target_os = "macos"))]
    let _ = cx;
}

pub(crate) fn watch_reduced_motion(cx: &mut App, on_change: impl Fn(bool, &mut App) + 'static) {
    #[cfg(target_os = "linux")]
    portal::watch_reduced_motion(cx, on_change);
    #[cfg(windows)]
    windows::watch_reduced_motion(cx, on_change);
    #[cfg(not(any(target_os = "linux", windows)))]
    let _ = (cx, on_change);
}

pub(crate) fn reduced_motion() -> Option<bool> {
    #[cfg(target_os = "macos")]
    return macos::reduced_motion();
    #[cfg(not(target_os = "macos"))]
    None
}

#[cfg(test)]
mod tests {
    #[test]
    fn packs_channels() {
        assert_eq!(super::pack(1.0, 0.5, 0.0), 0xFF8000);
        assert_eq!(super::pack(2.0, -1.0, 0.0), 0xFF0000);
    }
}
