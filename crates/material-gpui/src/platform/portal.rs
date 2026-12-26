//! XDG desktop portal accent color with live updates

use ashpd::desktop::settings::Settings;
use futures_util::{StreamExt, future};
use gpui::App;

use super::{kde, pack};

pub fn watch(cx: &mut App, on_change: impl Fn(Option<u32>, &mut App) + 'static) {
    cx.spawn(async move |cx| {
        let Ok(settings) = Settings::new().await else {
            kde::watch(cx, &on_change).await;
            return;
        };
        let changes = settings.receive_accent_color_changed().await;
        let initial = settings.accent_color().await.ok();
        let Ok(mut changes) = changes else {
            if let Some(c) = initial {
                cx.update(|cx| on_change(Some(pack(c.red(), c.green(), c.blue())), cx));
            } else {
                kde::watch(cx, &on_change).await;
            }
            return;
        };
        let first = if initial.is_some() {
            initial
        } else {
            // Follow KDE until the portal actually supplies a color
            match future::select(changes.next(), Box::pin(kde::watch(cx, &on_change))).await {
                future::Either::Left((color, _)) => color,
                future::Either::Right(((), pending_color)) => pending_color.await,
            }
        };
        if let Some(c) = first {
            cx.update(|cx| on_change(Some(pack(c.red(), c.green(), c.blue())), cx));
        }
        while let Some(c) = changes.next().await {
            let accent = Some(pack(c.red(), c.green(), c.blue()));
            cx.update(|cx| on_change(accent, cx));
        }
        kde::watch(cx, &on_change).await;
    })
    .detach();
}

pub fn watch_reduced_motion(cx: &mut App, on_change: impl Fn(bool, &mut App) + 'static) {
    use ashpd::desktop::settings::ReducedMotion;
    cx.spawn(async move |cx| {
        let Ok(settings) = Settings::new().await else { return };
        let changes = settings.receive_reduced_motion_changed().await;
        if let Ok(value) = settings.reduced_motion().await {
            cx.update(|cx| on_change(value == ReducedMotion::ReducedMotion, cx));
        }
        let Ok(mut changes) = changes else { return };
        while let Some(value) = changes.next().await {
            cx.update(|cx| on_change(value == ReducedMotion::ReducedMotion, cx));
        }
    })
    .detach();
}
