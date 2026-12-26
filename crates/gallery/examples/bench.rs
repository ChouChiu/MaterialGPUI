//! Measure the CPU cost of building and painting each gallery page offscreen
//!
//! ```text
//! cargo run --release -p gallery --example bench -- [--frames N] [--style m3|m3e] [--reduce-motion] [page]...
//! ```
//!
//! Each frame forces a full rebuild (`window.refresh`) and advances the executor clock 16 ms, so
//! springs and looping indicators keep animating. Reported times are layout plus paint into the
//! scene, without GPU work. `idle` is the share of frames the page asks for by itself once nothing
//! is interacting with it; only looping indicators should keep it above zero

use std::sync::Arc;
use std::time::{Duration, Instant};

use gallery::app::Gallery;
use gallery::features::Page;
use gpui::{AppContext, HeadlessAppContext, px, size};
use material_gpui::prelude::*;

fn main() -> anyhow::Result<()> {
    let mut frames = 300usize;
    let mut style = DesignStyle::M3e;
    let mut reduce_motion = false;
    let mut pages = Vec::new();
    let mut it = std::env::args().skip(1);
    while let Some(a) = it.next() {
        match a.as_str() {
            "--frames" => frames = it.next().expect("count").parse()?,
            "--style" => style = if it.next().as_deref() == Some("m3") { DesignStyle::Md3 } else { DesignStyle::M3e },
            "--reduce-motion" => reduce_motion = true,
            name => pages.push(Page::find(name).unwrap_or_else(|| panic!("unknown page {name}"))),
        }
    }
    anyhow::ensure!(frames > 0 && frames <= u32::MAX as usize, "--frames must be a positive 32-bit count");
    if pages.is_empty() {
        pages = Page::ALL.to_vec();
    }

    let text = Arc::new(gpui_wgpu::CosmicTextSystem::new("sans-serif"));
    let mut cx = HeadlessAppContext::with_platform(text, Arc::new(()), gpui_platform::current_headless_renderer);
    cx.update(|cx| {
        material_gpui::shared::fonts::register(cx);
        material_gpui::bind_focus_keys(cx);
        cx.set_reduce_motion(reduce_motion);
        let mut theme = Theme::default();
        theme.style = style;
        theme.seed = SeedSource::Manual(ColorConfig::BASELINE_SEED);
        theme.resolve_system(None, None);
        cx.set_global(theme);
    });

    println!("{:<12} {:>9} {:>9} {:>9} {:>6}", "page", "mean us", "p50 us", "p99 us", "idle");
    for page in pages {
        let window = cx.open_window(size(px(1280.0), px(860.0)), |_, cx| cx.new(|cx| Gallery::with_page(page, cx)))?;
        let handle = window.into();
        let mut times = Vec::with_capacity(frames);
        for i in 0..frames + 30 {
            cx.advance_clock(Duration::from_millis(16));
            cx.run_until_parked();
            let t = Instant::now();
            cx.update_window(handle, |_, window, cx| {
                window.refresh();
                let _ = window.draw(cx);
            })?;
            // The first frames create keyed state and shape text, keep them out of the steady state
            if i >= 30 {
                times.push(t.elapsed());
            }
        }
        // Drain the invalidation left by the last forced rebuild before counting idle requests
        cx.advance_clock(Duration::from_millis(16));
        cx.run_until_parked();
        cx.update_window(handle, |_, window, cx| {
            if window.simulate_next_frame(cx) > 0 {
                let _ = window.draw(cx);
            }
        })?;
        // Idle: draw only the frames the page requests through `request_animation_frame`
        let mut requested = 0;
        for _ in 0..frames {
            cx.advance_clock(Duration::from_millis(16));
            cx.run_until_parked();
            cx.update_window(handle, |_, window, cx| {
                if window.simulate_next_frame(cx) > 0 {
                    requested += 1;
                    let _ = window.draw(cx);
                }
            })?;
        }
        times.sort();
        let mean = times.iter().sum::<Duration>() / times.len() as u32;
        let pct = |p: f32| times[((times.len() - 1) as f32 * p) as usize];
        let idle = format!("{}%", requested * 100 / frames);
        println!("{:<12} {:>9} {:>9} {:>9} {:>6}", page.name(), mean.as_micros(), pct(0.5).as_micros(), pct(0.99).as_micros(), idle);
        cx.update_window(handle, |_, window, _| window.remove_window())?;
    }
    Ok(())
}
