//! Gallery of every material-gpui component and variant

use gpui::{App, AppContext, Bounds, TitlebarOptions, WindowBounds, WindowOptions, px, size};

fn main() {
    gpui_platform::application().run(|cx: &mut App| {
        material_gpui::init(cx);
        let bounds = Bounds::centered(None, size(px(1280.0), px(860.0)), cx);
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            titlebar: Some(TitlebarOptions { title: Some("Material GPUI".into()), ..Default::default() }),
            app_id: Some("material-gpui-gallery".into()),
            ..Default::default()
        };
        let task = cx.open_window(options, |window, cx| cx.new(|cx| gallery::app::Gallery::new(window, cx)));
        cx.spawn(async move |_| {
            task.await.expect("open gallery window");
        })
        .detach();
        cx.activate(true);
    });
}
