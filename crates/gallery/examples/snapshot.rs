//! Render a gallery page offscreen to a PNG, optionally while hovering or pressing a point
//!
//! ```text
//! cargo run -p gallery --example snapshot -- <page> <out.png> [--style m3|m3e] [--dark]
//!     [--seed RRGGBB] [--size WxH] [[--settle MS] --click X,Y]... [--hover X,Y] [--press X,Y] [--hold MS] [--focus-tab N]
//!     [--reduce-motion] [--drag X1,Y1:X2,Y2 [--release]] [--scroll X,Y:D]
//! ```
//!
//! Coordinates are logical pixels inside the window. `--hold` is how long the press lasts before
//! the capture, in simulated milliseconds, so ripples and springs can be inspected mid-animation.
//! `--settle` is how long the page runs after each click that follows it (480 by default); a short
//! one before the last click, with `--hold 16`, captures a transition midway. `--drag` presses at
//! the first point and moves to the second in 8 steps; the capture shows it still held unless
//! `--release` lets go first. `--scroll` turns the wheel at a point by `D` pixels (positive
//! scrolls toward the end) in 40 pixel steps, one frame apart, before the capture

use std::sync::Arc;
use std::time::Duration;

use gallery::app::Gallery;
use gallery::features::Page;
use gpui::{
    AppContext, HeadlessAppContext, KeyDownEvent, Keystroke, Modifiers, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent,
    PlatformInput, Point, ScrollDelta, ScrollEvent, point, px, size,
};
use material_gpui::prelude::*;

struct Args {
    page: Page,
    out: String,
    style: DesignStyle,
    dark: bool,
    seed: u32,
    size: (f32, f32),
    hover: Option<Point<gpui::Pixels>>,
    press: Option<Point<gpui::Pixels>>,
    /// Click positions with how long the page settles after each, in simulated milliseconds
    clicks: Vec<(Point<gpui::Pixels>, u64)>,
    hold: u64,
    tabs: usize,
    reduce_motion: bool,
    drag: Option<(Point<gpui::Pixels>, Point<gpui::Pixels>)>,
    release: bool,
    /// Wheel position and travel in pixels
    scroll: Option<(Point<gpui::Pixels>, f32)>,
}

fn parse_point(s: &str) -> Point<gpui::Pixels> {
    let (x, y) = s.split_once(',').expect("point as X,Y");
    point(px(x.parse().expect("x")), px(y.parse().expect("y")))
}

fn args() -> Args {
    let mut it = std::env::args().skip(1);
    let page = it.next().and_then(|p| Page::find(&p)).expect("first argument is a page name");
    let out = it.next().expect("second argument is the output png");
    let mut a = Args {
        page,
        out,
        style: DesignStyle::M3e,
        dark: false,
        seed: ColorConfig::BASELINE_SEED,
        size: (1280.0, 860.0),
        hover: None,
        press: None,
        clicks: Vec::new(),
        hold: 120,
        tabs: 0,
        reduce_motion: false,
        drag: None,
        release: false,
        scroll: None,
    };
    let mut settle = 480;
    while let Some(flag) = it.next() {
        match flag.as_str() {
            "--style" => a.style = if it.next().as_deref() == Some("m3") { DesignStyle::Md3 } else { DesignStyle::M3e },
            "--dark" => a.dark = true,
            "--seed" => a.seed = u32::from_str_radix(&it.next().expect("seed"), 16).expect("hex seed"),
            "--size" => {
                let v = it.next().expect("WxH");
                let (w, h) = v.split_once('x').expect("WxH");
                a.size = (w.parse().expect("w"), h.parse().expect("h"));
            }
            "--hover" => a.hover = Some(parse_point(&it.next().expect("X,Y"))),
            "--click" => a.clicks.push((parse_point(&it.next().expect("X,Y")), settle)),
            "--settle" => settle = it.next().expect("ms").parse().expect("ms"),
            "--press" => a.press = Some(parse_point(&it.next().expect("X,Y"))),
            "--hold" => a.hold = it.next().expect("ms").parse().expect("ms"),
            "--focus-tab" => a.tabs = it.next().expect("count").parse().expect("count"),
            "--reduce-motion" => a.reduce_motion = true,
            "--drag" => {
                let v = it.next().expect("X1,Y1:X2,Y2");
                let (from, to) = v.split_once(':').expect("X1,Y1:X2,Y2");
                a.drag = Some((parse_point(from), parse_point(to)));
            }
            "--release" => a.release = true,
            "--scroll" => {
                let v = it.next().expect("X,Y:D");
                let (p, d) = v.split_once(':').expect("X,Y:D");
                a.scroll = Some((parse_point(p), d.parse().expect("D")));
            }
            other => panic!("unknown flag {other}"),
        }
    }
    a
}

fn main() -> anyhow::Result<()> {
    let a = args();
    let text = Arc::new(gpui_wgpu::CosmicTextSystem::new("sans-serif"));
    let mut cx = HeadlessAppContext::with_platform(text, Arc::new(()), gpui_platform::current_headless_renderer);
    cx.update(|cx| {
        material_gpui::shared::fonts::register(cx);
        material_gpui::bind_focus_keys(cx);
        cx.set_reduce_motion(a.reduce_motion);
        let mut theme = Theme::default();
        theme.style = a.style;
        theme.mode = if a.dark { ThemeMode::Dark } else { ThemeMode::Light };
        theme.seed = SeedSource::Manual(a.seed);
        theme.resolve_system(None, None);
        cx.set_global(theme);
    });
    let page = a.page;
    let window = cx.open_window(size(px(a.size.0), px(a.size.1)), |_, cx| cx.new(|cx| Gallery::with_page(page, cx)))?;
    let handle = window.into();
    let frame = |cx: &mut HeadlessAppContext| {
        cx.update_window(handle, |_, window, cx| {
            window.refresh();
            let _ = window.draw(cx);
        })
    };
    let dispatch = |cx: &mut HeadlessAppContext, input: PlatformInput| {
        cx.update_window(handle, |_, window, cx| {
            window.dispatch_event(input, cx);
        })
    };
    window.update(&mut cx, |gallery, window, cx| window.focus(gallery.focus_handle(), cx))?;
    frame(&mut cx)?;
    for _ in 0..a.tabs {
        dispatch(
            &mut cx,
            PlatformInput::KeyDown(KeyDownEvent { keystroke: Keystroke::parse("tab")?, is_held: false, prefer_character_input: false }),
        )?;
        frame(&mut cx)?;
    }
    for (p, settle) in a.clicks.clone() {
        let down =
            MouseDownEvent { button: MouseButton::Left, position: p, modifiers: Modifiers::default(), click_count: 1, first_mouse: false };
        dispatch(&mut cx, PlatformInput::MouseMove(MouseMoveEvent { position: p, pressed_button: None, modifiers: Modifiers::default() }))?;
        frame(&mut cx)?;
        dispatch(&mut cx, PlatformInput::MouseDown(down))?;
        frame(&mut cx)?;
        dispatch(
            &mut cx,
            PlatformInput::MouseUp(MouseUpEvent {
                button: MouseButton::Left,
                position: p,
                modifiers: Modifiers::default(),
                click_count: 1,
            }),
        )?;
        for _ in 0..settle / 16 {
            cx.advance_clock(Duration::from_millis(16));
            cx.run_until_parked();
            frame(&mut cx)?;
        }
    }
    if let Some((from, to)) = a.drag {
        let moved = |p: Point<gpui::Pixels>, pressed| {
            PlatformInput::MouseMove(MouseMoveEvent { position: p, pressed_button: pressed, modifiers: Modifiers::default() })
        };
        dispatch(&mut cx, moved(from, None))?;
        frame(&mut cx)?;
        let down = MouseDownEvent {
            button: MouseButton::Left,
            position: from,
            modifiers: Modifiers::default(),
            click_count: 1,
            first_mouse: false,
        };
        dispatch(&mut cx, PlatformInput::MouseDown(down))?;
        frame(&mut cx)?;
        for i in 1..=8 {
            let t = i as f32 / 8.0;
            let p = point(from.x + (to.x - from.x) * t, from.y + (to.y - from.y) * t);
            dispatch(&mut cx, moved(p, Some(MouseButton::Left)))?;
            cx.advance_clock(Duration::from_millis(16));
            cx.run_until_parked();
            frame(&mut cx)?;
        }
        if a.release {
            let up = MouseUpEvent { button: MouseButton::Left, position: to, modifiers: Modifiers::default(), click_count: 1 };
            dispatch(&mut cx, PlatformInput::MouseUp(up))?;
            frame(&mut cx)?;
        }
    }
    if let Some((p, travel)) = a.scroll {
        dispatch(&mut cx, PlatformInput::MouseMove(MouseMoveEvent { position: p, pressed_button: None, modifiers: Modifiers::default() }))?;
        let steps = (travel.abs() / 40.0).ceil().max(1.0) as usize;
        for _ in 0..steps {
            // Wheel deltas are negative toward the end, as on the platforms
            let delta = ScrollDelta::Pixels(point(px(0.0), px(-travel.signum() * 40.0)));
            let wheel = ScrollEvent {
                position: p,
                delta,
                modifiers: Modifiers::default(),
                touch_phase: Default::default(),
                source: Default::default(),
            };
            dispatch(&mut cx, PlatformInput::Scroll(wheel))?;
            cx.advance_clock(Duration::from_millis(16));
            cx.run_until_parked();
            frame(&mut cx)?;
        }
    }
    if let Some(p) = a.hover.or(a.press) {
        dispatch(&mut cx, PlatformInput::MouseMove(MouseMoveEvent { position: p, pressed_button: None, modifiers: Modifiers::default() }))?;
        frame(&mut cx)?;
    }
    if let Some(p) = a.press {
        dispatch(
            &mut cx,
            PlatformInput::MouseDown(MouseDownEvent {
                button: MouseButton::Left,
                position: p,
                modifiers: Modifiers::default(),
                click_count: 1,
                first_mouse: false,
            }),
        )?;
    }
    // Advance the executor clock one 16 ms frame at a time; springs and ripples read this clock
    let frames = (a.hold / 16).max(1);
    for _ in 0..frames {
        cx.advance_clock(Duration::from_millis(16));
        cx.run_until_parked();
        frame(&mut cx)?;
    }
    let image = cx.capture_screenshot(handle)?;
    image.save(&a.out)?;
    println!("wrote {}", a.out);
    Ok(())
}
