//! Windows accent color from `UISettings`, updated on `ColorValuesChanged`

use gpui::App;
use windows::Foundation::TypedEventHandler;
use windows::UI::ViewManagement::{UIColorType, UISettings};

fn read(settings: &UISettings) -> Option<u32> {
    let c = settings.GetColorValue(UIColorType::Accent).ok()?;
    Some(((c.R as u32) << 16) | ((c.G as u32) << 8) | c.B as u32)
}

pub fn watch(cx: &mut App, on_change: impl Fn(Option<u32>, &mut App) + 'static) {
    let Ok(settings) = UISettings::new() else { return };
    on_change(read(&settings), cx);
    let (tx, rx) = futures_channel::mpsc::unbounded::<()>();
    let token = settings.ColorValuesChanged(&TypedEventHandler::new(move |_, _| {
        let _ = tx.unbounded_send(());
        Ok(())
    }));
    if token.is_err() {
        return;
    }
    cx.spawn(async move |cx| {
        use futures_util::StreamExt;
        let mut rx = rx;
        // `settings` must outlive the subscription, so it moves into the task
        while rx.next().await.is_some() {
            let accent = read(&settings);
            cx.update(|cx| on_change(accent, cx));
        }
    })
    .detach();
}

pub fn watch_reduced_motion(cx: &mut App, on_change: impl Fn(bool, &mut App) + 'static) {
    let Ok(settings) = UISettings::new() else { return };
    let (tx, mut rx) = futures_channel::mpsc::unbounded::<()>();
    let token = settings.AnimationsEnabledChanged(&TypedEventHandler::new(move |_, _| {
        let _ = tx.unbounded_send(());
        Ok(())
    }));
    if let Ok(enabled) = settings.AnimationsEnabled() {
        on_change(!enabled, cx);
    }
    let Ok(token) = token else { return };
    cx.spawn(async move |cx| {
        use futures_util::StreamExt;
        struct Registration(UISettings, i64);
        impl Drop for Registration {
            fn drop(&mut self) {
                let _ = self.0.RemoveAnimationsEnabledChanged(self.1);
            }
        }
        let registration = Registration(settings, token);
        while rx.next().await.is_some() {
            if let Ok(enabled) = registration.0.AnimationsEnabled() {
                cx.update(|cx| on_change(!enabled, cx));
            }
        }
    })
    .detach();
}
