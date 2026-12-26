//! KDE `kdeglobals` accent color, used when the desktop portal is unavailable

use std::path::PathBuf;

use gpui::{App, AsyncApp};
use notify::{Event, RecommendedWatcher, RecursiveMode, Watcher};

fn path() -> Option<PathBuf> {
    let base = std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).or_else(|| std::env::home_dir().map(|h| h.join(".config")))?;
    Some(base.join("kdeglobals"))
}

/// Watch the directory because KDE can replace the file atomically
pub async fn watch(cx: &AsyncApp, on_change: &impl Fn(Option<u32>, &mut App)) {
    let Some(path) = path() else {
        cx.update(|cx| on_change(None, cx));
        return;
    };
    let (tx, rx) = async_channel::bounded(1);
    let target = path.clone();
    let watcher = notify::recommended_watcher(move |event: notify::Result<Event>| {
        if let Ok(event) = event
            && !event.kind.is_access()
            && event.paths.contains(&target)
        {
            let _ = tx.try_send(());
        }
    })
    .and_then(|mut watcher: RecommendedWatcher| {
        watcher.watch(path.parent().expect("kdeglobals has a parent"), RecursiveMode::NonRecursive)?;
        Ok(watcher)
    });
    let mut last = None;
    loop {
        let accent = std::fs::read_to_string(&path).ok().and_then(|text| parse(&text));
        if last != Some(accent) {
            last = Some(accent);
            cx.update(|cx| on_change(accent, cx));
        }
        if watcher.is_err() || rx.recv().await.is_err() {
            return;
        }
    }
}

/// `[General] AccentColor`, falling back to `[Colors:View] DecorationFocus`
fn parse(text: &str) -> Option<u32> {
    let mut section = "";
    let (mut accent, mut focus) = (None, None);
    for line in text.lines().map(str::trim) {
        if line.starts_with('[') {
            section = line;
        } else if let Some((k, v)) = line.split_once('=') {
            match (section, k.trim()) {
                ("[General]", "AccentColor") => accent = rgb(v),
                ("[Colors:View]", "DecorationFocus") => focus = rgb(v),
                _ => {}
            }
        }
    }
    accent.or(focus)
}

fn rgb(v: &str) -> Option<u32> {
    let p: Vec<u8> = v.split(',').map(|x| x.trim().parse()).collect::<Result<_, _>>().ok()?;
    matches!(p.len(), 3 | 4).then(|| (u32::from(p[0]) << 16) | (u32::from(p[1]) << 8) | u32::from(p[2]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_accent_then_decoration_focus() {
        assert_eq!(parse("[General]\nAccentColor=129,95,175\n[Colors:View]\nDecorationFocus=61,174,233\n"), Some(0x815FAF));
        assert_eq!(parse("[Colors:View]\nDecorationFocus=61,174,233\n"), Some(0x3DAEE9));
        assert_eq!(parse(""), None);
    }

    #[test]
    fn malformed_channels_do_not_shift_or_override_the_fallback() {
        for value in ["oops,129,95,175", "129,,95,175", "256,95,175", "129,95", "129,95,175,255,0"] {
            assert_eq!(parse(&format!("[General]\nAccentColor={value}\n[Colors:View]\nDecorationFocus=61,174,233")), Some(0x3DAEE9));
        }
        assert_eq!(rgb("129, 95, 175, 255"), Some(0x815FAF));
    }
}
