//! macOS accent color from `NSColor.controlAccentColor`
//!
//! The accent can only change while another app (System Settings) is frontmost, so instead of
//! observing `NSSystemColorsDidChangeNotification` the value is re-read whenever one of our
//! windows becomes active, see [`super::refresh_accent`]

use std::rc::Rc;

use gpui::{App, Global};
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{class, msg_send};

fn read() -> Option<u32> {
    // SAFETY: AppKit class-method and property calls with their documented signatures
    unsafe {
        let accent: Option<Retained<AnyObject>> = msg_send![class!(NSColor), controlAccentColor];
        let space: Option<Retained<AnyObject>> = msg_send![class!(NSColorSpace), sRGBColorSpace];
        let srgb: Option<Retained<AnyObject>> = msg_send![&*accent?, colorUsingColorSpace: &*space?];
        let srgb = srgb?;
        let r: f64 = msg_send![&*srgb, redComponent];
        let g: f64 = msg_send![&*srgb, greenComponent];
        let b: f64 = msg_send![&*srgb, blueComponent];
        Some(super::pack(r, g, b))
    }
}

struct Listener(Rc<dyn Fn(Option<u32>, &mut App)>, Option<u32>);

impl Global for Listener {}

pub fn watch(cx: &mut App, on_change: impl Fn(Option<u32>, &mut App) + 'static) {
    let accent = read();
    cx.set_global(Listener(Rc::new(on_change), accent));
    let f = cx.global::<Listener>().0.clone();
    f(accent, cx);
}

pub fn refresh(cx: &mut App) {
    let Some(listener) = cx.try_global::<Listener>() else { return };
    let accent = read();
    if accent != listener.1 {
        let f = listener.0.clone();
        cx.global_mut::<Listener>().1 = accent;
        f(accent, cx);
    }
}

pub fn reduced_motion() -> Option<bool> {
    // SAFETY: documented NSWorkspace class and instance getters, called on GPUI's main thread
    unsafe {
        let workspace: Option<Retained<AnyObject>> = msg_send![class!(NSWorkspace), sharedWorkspace];
        let reduces: objc2::runtime::Bool = msg_send![&*workspace?, accessibilityDisplayShouldReduceMotion];
        Some(reduces.as_bool())
    }
}
