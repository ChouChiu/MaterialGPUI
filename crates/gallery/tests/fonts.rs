//! The embedded fonts register, resolve per weight, and turn symbol names into single glyphs

use std::sync::Arc;

use gpui::{
    AnyWindowHandle, AppContext, Context, FontWeight, HeadlessAppContext, IntoElement, Render, TextRun, Window, div, font, hsla, px, size,
};
use material_gpui::shared::fonts::{ROBOTO_FLEX, SYMBOLS_FILLED, SYMBOLS_OUTLINED, register};

fn app() -> HeadlessAppContext {
    let text = Arc::new(gpui_wgpu::CosmicTextSystem::new("sans-serif"));
    let mut cx = HeadlessAppContext::with_platform(text, Arc::new(()), gpui_platform::current_headless_renderer);
    cx.update(register);
    cx
}

struct Blank;

impl Render for Blank {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
    }
}

fn glyphs(cx: &mut HeadlessAppContext, window: AnyWindowHandle, family: &str, text: &str) -> usize {
    cx.update_window(window, |_, window, _| {
        let run = TextRun { len: text.len(), font: font(family.to_string()), color: hsla(0., 0., 0., 1.), ..Default::default() };
        let layout = window.text_system().layout_line(text, px(24.0), &[run], None);
        layout.runs.iter().map(|r| r.glyphs.len()).sum()
    })
    .expect("window")
}

#[test]
fn roboto_flex_has_a_face_per_weight() {
    let mut cx = app();
    let ids = cx.update(|cx| {
        [FontWeight::NORMAL, FontWeight::MEDIUM, FontWeight::BOLD]
            .map(|w| cx.text_system().resolve_font(&gpui::Font { weight: w, ..font(ROBOTO_FLEX) }))
    });
    assert_ne!(ids[0], ids[1]);
    assert_ne!(ids[1], ids[2]);
    // A missing family falls back to the default stack, so the faces must not be that fallback
    let missing = cx.update(|cx| cx.text_system().resolve_font(&font("No Such Family")));
    assert!(!ids.contains(&missing));
}

#[test]
fn symbol_names_shape_to_one_glyph() {
    let mut cx = app();
    let window = cx.open_window(size(px(100.0), px(100.0)), |_, cx| cx.new(|_| Blank)).expect("window").into();
    for family in [SYMBOLS_OUTLINED, SYMBOLS_FILLED] {
        for name in ["favorite", "arrow_drop_down", "keyboard_arrow_down", "check", "close", "add"] {
            assert_eq!(glyphs(&mut cx, window, family, name), 1, "{family}: {name}");
        }
    }
    // Plain text in Roboto Flex is not ligated
    assert_eq!(glyphs(&mut cx, window, ROBOTO_FLEX, "favorite"), 8);
}

#[test]
fn cjk_falls_back_to_a_system_face() {
    let mut cx = app();
    let window = cx.open_window(size(px(100.0), px(100.0)), |_, cx| cx.new(|_| Blank)).expect("window").into();
    let roboto = cx.update(|cx| cx.text_system().resolve_font(&font(ROBOTO_FLEX)));
    let fonts: Vec<_> = cx
        .update_window(window, |_, window, _| {
            let text = "Ab 中文";
            let run = TextRun { len: text.len(), font: font(ROBOTO_FLEX), color: hsla(0., 0., 0., 1.), ..Default::default() };
            window.text_system().layout_line(text, px(16.0), &[run], None).runs.iter().map(|r| r.font_id).collect()
        })
        .expect("window");
    assert_eq!(fonts.first(), Some(&roboto));
    assert!(fonts.iter().any(|f| *f != roboto), "CJK should come from a fallback face: {fonts:?}");
}
