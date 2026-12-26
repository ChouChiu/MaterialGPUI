//! Interaction regressions tested through GPUI's real layout and event dispatch

use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use gpui::{
    AnyWindowHandle, AppContext, Context, HeadlessAppContext, InteractiveElement, IntoElement, KeyDownEvent, KeyUpEvent, Keystroke,
    Modifiers, MouseButton, MouseDownEvent, MouseUpEvent, ParentElement, PlatformInput, Render, Styled, Window, div, point, px, size,
};
use material_gpui::features::split_button::SplitButton;
use material_gpui::prelude::*;

struct Controls {
    disabled: bool,
    open: bool,
    clicks: Rc<Cell<usize>>,
}

impl Render for Controls {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let clicks = self.clicks.clone();
        div()
            .size_full()
            .flex()
            .flex_col()
            .child(Button::filled("button", "Action").disabled(self.disabled).on_click(move |_, _, _| clicks.set(clicks.get() + 1)))
            .child(SplitButton::new("split", "Save").open(self.open).on_toggle(cx.listener(|this, _, _, cx| {
                this.open = !this.open;
                cx.notify();
            })))
    }
}

fn app(reduce: bool) -> (HeadlessAppContext, gpui::WindowHandle<Controls>, Rc<Cell<usize>>) {
    let text = Arc::new(gpui_wgpu::CosmicTextSystem::new("sans-serif"));
    let mut cx = HeadlessAppContext::with_platform(text, Arc::new(()), gpui_platform::current_headless_renderer);
    cx.update(|cx| {
        material_gpui::shared::fonts::register(cx);
        cx.set_global(Theme::default());
        cx.set_reduce_motion(reduce);
    });
    let clicks = Rc::new(Cell::new(0));
    let count = clicks.clone();
    let window =
        cx.open_window(size(px(400.0), px(200.0)), |_, cx| cx.new(|_| Controls { disabled: false, open: false, clicks: count })).unwrap();
    settle(&mut cx, window.into());
    (cx, window, clicks)
}

fn settle(cx: &mut HeadlessAppContext, handle: AnyWindowHandle) {
    for _ in 0..90 {
        cx.advance_clock(Duration::from_millis(16));
        cx.run_until_parked();
        cx.update_window(handle, |_, w, cx| {
            w.refresh();
            let _ = w.draw(cx);
        })
        .unwrap();
    }
}

fn pointer(cx: &mut HeadlessAppContext, window: AnyWindowHandle, down: bool) {
    let position = point(px(24.0), px(20.0));
    let event = if down {
        PlatformInput::MouseDown(MouseDownEvent {
            button: MouseButton::Left,
            position,
            modifiers: Modifiers::default(),
            click_count: 1,
            first_mouse: false,
        })
    } else {
        PlatformInput::MouseUp(MouseUpEvent { button: MouseButton::Left, position, modifiers: Modifiers::default(), click_count: 1 })
    };
    cx.update_window(window, |_, w, cx| {
        w.dispatch_event(event, cx);
    })
    .unwrap();
}

fn click_at(cx: &mut HeadlessAppContext, window: AnyWindowHandle, x: f32, y: f32) {
    let position = point(px(x), px(y));
    let button = MouseButton::Left;
    let modifiers = Modifiers::default();
    cx.update_window(window, |_, w, cx| {
        w.dispatch_event(PlatformInput::MouseDown(MouseDownEvent { button, position, modifiers, click_count: 1, first_mouse: false }), cx);
        let _ = w.draw(cx);
        w.dispatch_event(PlatformInput::MouseUp(MouseUpEvent { button, position, modifiers, click_count: 1 }), cx);
    })
    .unwrap();
    settle(cx, window);
}

#[test]
fn mail_undo_restores_the_original_conversation_after_selection_changes() {
    use gallery::app::Gallery;
    use gallery::features::{Page, Snack};

    for delete in [false, true] {
        let text = Arc::new(gpui_wgpu::CosmicTextSystem::new("sans-serif"));
        let mut cx = HeadlessAppContext::with_platform(text, Arc::new(()), gpui_platform::current_headless_renderer);
        cx.update(|cx| {
            material_gpui::shared::fonts::register(cx);
            cx.set_global(Theme::default());
            cx.set_reduce_motion(true);
        });
        let window = cx.open_window(size(px(1280.0), px(860.0)), |_, cx| cx.new(|cx| Gallery::with_page(Page::Mail, cx))).unwrap();
        let handle = window.into();
        settle(&mut cx, handle);
        if delete {
            click_at(&mut cx, handle, 620.0, 36.0);
            click_at(&mut cx, handle, 783.0, 497.0);
        } else {
            click_at(&mut cx, handle, 576.0, 36.0);
        }
        let expected = if delete { Snack::Deleted(0) } else { Snack::Archived(0) };
        assert_eq!(window.read_with(&cx, |v, _| (v.demo.mail_archived, v.demo.snackbar)).unwrap(), (1, Some(expected)));
        click_at(&mut cx, handle, 270.0, 315.0);
        let selected = window.read_with(&cx, |v, _| v.demo.mail_open).unwrap();
        assert_ne!(selected, 0);
        click_at(&mut cx, handle, 770.0, 820.0);
        assert_eq!(window.read_with(&cx, |v, _| (v.demo.mail_archived, v.demo.mail_open, v.demo.snackbar)).unwrap(), (0, selected, None));
    }
}

fn idle_frames(cx: &mut HeadlessAppContext, window: AnyWindowHandle) -> usize {
    let mut frames = 0;
    for i in 0..21 {
        cx.advance_clock(Duration::from_millis(16));
        cx.run_until_parked();
        cx.update_window(window, |_, w, cx| {
            if w.simulate_next_frame(cx) > 0 {
                // Drain the invalidation left by the final forced refresh before measuring
                frames += usize::from(i > 0);
                let _ = w.draw(cx);
            }
        })
        .unwrap();
    }
    frames
}

#[test]
fn held_press_and_release_stop_requesting_frames_in_both_motion_modes() {
    for reduce in [false, true] {
        let (mut cx, window, clicks) = app(reduce);
        pointer(&mut cx, window.into(), true);
        settle(&mut cx, window.into());
        assert_eq!(idle_frames(&mut cx, window.into()), 0, "held press, reduced={reduce}");
        pointer(&mut cx, window.into(), false);
        settle(&mut cx, window.into());
        assert_eq!(clicks.get(), 1);
        assert_eq!(idle_frames(&mut cx, window.into()), 0, "released, reduced={reduce}");
    }
}

#[test]
fn disabling_a_held_surface_does_not_resurrect_its_ripple() {
    let (mut cx, window, clicks) = app(false);
    pointer(&mut cx, window.into(), true);
    window
        .update(&mut cx, |v, _, cx| {
            v.disabled = true;
            cx.notify();
        })
        .unwrap();
    settle(&mut cx, window.into());
    pointer(&mut cx, window.into(), false);
    assert_eq!(clicks.get(), 0);
    window
        .update(&mut cx, |v, _, cx| {
            v.disabled = false;
            cx.notify();
        })
        .unwrap();
    settle(&mut cx, window.into());
    assert_eq!(idle_frames(&mut cx, window.into()), 0);
    pointer(&mut cx, window.into(), true);
    pointer(&mut cx, window.into(), false);
    assert_eq!(clicks.get(), 1);
}

#[test]
fn split_button_reversals_settle_without_idle_animation() {
    let (mut cx, window, _) = app(false);
    for open in [true, false, true, false] {
        window
            .update(&mut cx, |v, _, cx| {
                v.open = open;
                cx.notify();
            })
            .unwrap();
        cx.advance_clock(Duration::from_millis(32));
        cx.update_window(window.into(), |_, w, cx| {
            w.refresh();
            let _ = w.draw(cx);
        })
        .unwrap();
    }
    settle(&mut cx, window.into());
    assert_eq!(idle_frames(&mut cx, window.into()), 0);
}

#[test]
fn keyboard_activation_and_cancelled_focus_leave_no_pressed_animation() {
    let (mut cx, window, clicks) = app(false);
    cx.update_window(window.into(), |_, w, cx| w.focus_next(cx)).unwrap();
    settle(&mut cx, window.into());
    let key = Keystroke::parse("space").unwrap();
    for cancelled in [false, true] {
        cx.update_window(window.into(), |_, w, cx| {
            w.dispatch_event(
                PlatformInput::KeyDown(KeyDownEvent { keystroke: key.clone(), is_held: false, prefer_character_input: false }),
                cx,
            );
        })
        .unwrap();
        settle(&mut cx, window.into());
        assert_eq!(idle_frames(&mut cx, window.into()), 0);
        if cancelled {
            cx.update_window(window.into(), |_, w, cx| w.focus_next(cx)).unwrap();
        }
        settle(&mut cx, window.into());
        cx.update_window(window.into(), |_, w, cx| {
            w.dispatch_event(PlatformInput::KeyUp(KeyUpEvent { keystroke: key.clone() }), cx);
        })
        .unwrap();
        settle(&mut cx, window.into());
        assert_eq!(clicks.get(), 1);
        assert_eq!(idle_frames(&mut cx, window.into()), 0);
    }
}

struct FocusVisibility(Rc<Cell<usize>>);

impl Render for FocusVisibility {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let clicks = self.0.clone();
        div()
            .size_full()
            .bg(cx.theme().color(ColorRole::Surface))
            .p(px(20.0))
            .child(Button::filled("focus-visible", "Test focus visibility").on_click(move |_, _, _| clicks.set(clicks.get() + 1)))
    }
}

#[test]
fn mouse_click_keeps_focus_but_only_keyboard_input_shows_its_ring() {
    let (mut cx, _, _) = app(false);
    let clicks = Rc::new(Cell::new(0));
    let window = cx.open_window(size(px(240.0), px(100.0)), |_, cx| cx.new(|_| FocusVisibility(clicks.clone()))).unwrap();
    let handle = window.into();
    settle(&mut cx, handle);
    let baseline = cx.capture_screenshot(handle).unwrap();
    let scale = baseline.width() / 240;
    // The button starts at y = 20 dp, the ring paints outside it
    let (ring_x, ring_y) = (90 * scale, 16 * scale);
    let ring_background = baseline.get_pixel(ring_x, ring_y);
    let dispatch_mouse = |cx: &mut HeadlessAppContext, event| {
        cx.update_window(handle, |_, window, cx| window.dispatch_event(event, cx)).unwrap();
    };
    let position = point(px(90.0), px(40.0));
    dispatch_mouse(
        &mut cx,
        PlatformInput::MouseDown(MouseDownEvent {
            button: MouseButton::Left,
            position,
            modifiers: Modifiers::default(),
            click_count: 1,
            first_mouse: false,
        }),
    );
    settle(&mut cx, handle);
    let held = cx.capture_screenshot(handle).unwrap();
    assert_eq!(held.get_pixel(ring_x, ring_y), ring_background);
    assert_ne!(held.get_pixel(30 * scale, 40 * scale), baseline.get_pixel(30 * scale, 40 * scale), "pointer still paints a ripple");

    dispatch_mouse(
        &mut cx,
        PlatformInput::MouseUp(MouseUpEvent { button: MouseButton::Left, position, modifiers: Modifiers::default(), click_count: 1 }),
    );
    let focus = cx.update_window(handle, |_, w, cx| w.focused(cx)).unwrap().expect("mouse click transfers focus");
    assert_eq!(clicks.get(), 1);

    keys(&mut cx, handle, &["enter"]);
    settle(&mut cx, handle);
    let keyboard = cx.capture_screenshot(handle).unwrap();
    assert_ne!(keyboard.get_pixel(ring_x, ring_y), ring_background, "keyboard input paints the focus ring");
    assert_eq!(clicks.get(), 2, "keyboard activates the same button");

    dispatch_mouse(
        &mut cx,
        PlatformInput::MouseMove(gpui::MouseMoveEvent {
            position: point(px(210.0), px(80.0)),
            pressed_button: None,
            modifiers: Modifiers::default(),
        }),
    );
    settle(&mut cx, handle);
    let mouse = cx.capture_screenshot(handle).unwrap();
    assert_eq!(mouse.get_pixel(ring_x, ring_y), ring_background);
    assert_eq!(cx.update_window(handle, |_, w, cx| w.focused(cx)).unwrap(), Some(focus));
}

struct RoundedResults;

impl Render for RoundedResults {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        use material_gpui::features::list::ListItem;
        use material_gpui::shared::feedback_clip;
        let theme = cx.theme();
        div().size_full().bg(theme.color(ColorRole::Surface)).child(
            div().m(px(20.0)).w(px(160.0)).rounded(px(12.0)).bg(theme.color(ColorRole::SurfaceContainerHigh)).child(
                feedback_clip::rounded(
                    material_gpui::core::tokens::Corners::all(12.0),
                    div()
                        .flex()
                        .flex_col()
                        .child(ListItem::new("first", "First").transparent().on_click(|_, _, _| {}))
                        .child(ListItem::new("last", "Last").transparent().on_click(|_, _, _| {})),
                ),
            ),
        )
    }
}

#[test]
fn hover_and_held_ripple_do_not_paint_outside_rounded_results() {
    let (mut cx, _, _) = app(false);
    let window = cx.open_window(size(px(220.0), px(180.0)), |_, cx| cx.new(|_| RoundedResults)).unwrap();
    settle(&mut cx, window.into());
    let baseline = cx.capture_screenshot(window.into()).unwrap();
    for (y, held) in [(30.0, false), (120.0, true)] {
        let position = point(px(150.0), px(y));
        cx.update_window(window.into(), |_, w, cx| {
            w.dispatch_event(
                PlatformInput::MouseMove(gpui::MouseMoveEvent { position, pressed_button: None, modifiers: Modifiers::default() }),
                cx,
            );
            if held {
                w.dispatch_event(
                    PlatformInput::MouseDown(MouseDownEvent {
                        button: MouseButton::Left,
                        position,
                        modifiers: Modifiers::default(),
                        click_count: 1,
                        first_mouse: false,
                    }),
                    cx,
                );
            }
        })
        .unwrap();
        settle(&mut cx, window.into());
        let shown = cx.capture_screenshot(window.into()).unwrap();
        let scale = shown.width() / 220;
        for (x, y) in [(20, 20), (179, 20), (20, 131), (179, 131)] {
            assert_eq!(
                shown.get_pixel(x * scale, y * scale),
                baseline.get_pixel(x * scale, y * scale),
                "feedback leaked at {x},{y}, held={held}"
            );
        }
        let (x, y) = (150 * scale, y as u32 * scale);
        assert_ne!(shown.get_pixel(x, y), baseline.get_pixel(x, y), "feedback must still show inside the result");
    }
}

#[test]
fn tiny_pointer_movements_during_a_hold_preserve_the_ripple_until_actual_exit() {
    let (mut cx, _, _) = app(false);
    let window = cx.open_window(size(px(220.0), px(180.0)), |_, cx| cx.new(|_| RoundedResults)).unwrap();
    settle(&mut cx, window.into());
    let baseline = cx.capture_screenshot(window.into()).unwrap();
    let position = point(px(150.0), px(120.0));
    let move_to = |cx: &mut HeadlessAppContext, position, pressed_button| {
        cx.update_window(window.into(), |_, w, cx| {
            w.dispatch_event(
                PlatformInput::MouseMove(gpui::MouseMoveEvent { position, pressed_button, modifiers: Modifiers::default() }),
                cx,
            );
        })
        .unwrap();
    };
    move_to(&mut cx, position, None);
    settle(&mut cx, window.into());
    let hovered = cx.capture_screenshot(window.into()).unwrap();
    cx.update_window(window.into(), |_, w, cx| {
        w.dispatch_event(
            PlatformInput::MouseDown(MouseDownEvent {
                button: MouseButton::Left,
                position,
                modifiers: Modifiers::default(),
                click_count: 1,
                first_mouse: false,
            }),
            cx,
        );
        w.refresh();
        let _ = w.draw(cx);
    })
    .unwrap();
    for x in [151.0, 150.0, 152.0] {
        move_to(&mut cx, point(px(x), position.y), Some(MouseButton::Left));
        cx.advance_clock(Duration::from_millis(32));
        cx.run_until_parked();
        cx.update_window(window.into(), |_, w, cx| {
            let _ = w.draw(cx);
        })
        .unwrap();
    }
    settle(&mut cx, window.into());
    let held = cx.capture_screenshot(window.into()).unwrap();
    let scale = held.width() / 220;
    let (x, y) = (150 * scale, 120 * scale);
    let base = baseline.get_pixel(x, y).0;
    let distance = |pixel: [u8; 4]| (0..3).map(|i| i32::from(pixel[i]).abs_diff(i32::from(base[i]))).sum::<u32>();
    assert!(distance(held.get_pixel(x, y).0) > distance(hovered.get_pixel(x, y).0), "the held ripple vanished after pointer jitter");
    move_to(&mut cx, point(px(210.0), px(160.0)), Some(MouseButton::Left));
    settle(&mut cx, window.into());
    let exited = cx.capture_screenshot(window.into()).unwrap();
    cx.update_window(window.into(), |_, w, cx| {
        w.dispatch_event(
            PlatformInput::MouseUp(MouseUpEvent {
                button: MouseButton::Left,
                position: point(px(210.0), px(160.0)),
                modifiers: Modifiers::default(),
                click_count: 1,
            }),
            cx,
        );
    })
    .unwrap();
    settle(&mut cx, window.into());
    let released = cx.capture_screenshot(window.into()).unwrap();
    assert_eq!(exited.get_pixel(x, y), released.get_pixel(x, y), "pointer exit must cancel the ripple before release");
    assert_eq!(exited.get_pixel(x, y).0, base, "pointer focus must not leave a focus highlight");
    assert!(distance(held.get_pixel(x, y).0) > distance(exited.get_pixel(x, y).0));
}

struct DesktopOverlay {
    focus: gpui::FocusHandle,
    open: bool,
    menu: bool,
    activations: Vec<&'static str>,
}

impl Render for DesktopOverlay {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        use material_gpui::features::dialog::Dialog;
        use material_gpui::features::menu::{DropdownMenu, Menu, MenuItem};
        let trigger = Button::filled("open", "Open").on_click(cx.listener(|this, _, _, cx| {
            this.open = !this.open;
            cx.notify();
        }));
        let dismiss = cx.listener(|this, _, _, cx| {
            this.open = false;
            this.activations.push("dismiss");
            cx.notify();
        });
        let action = |label| cx.listener(move |this, _, _, _| this.activations.push(label));
        let mut root =
            material_gpui::focus_navigation(div().id("root").track_focus(&self.focus)).size_full().flex().flex_col().items_start();
        if self.menu {
            root = root.child(
                DropdownMenu::new("test-menu", self.open).trigger(trigger).on_dismiss(dismiss).menu(
                    Menu::new("items")
                        .item(MenuItem::new("first", "First").on_click(action("first")))
                        .item(MenuItem::new("disabled", "Disabled").disabled(true))
                        .item(MenuItem::new("last", "Last").on_click(action("last"))),
                ),
            );
        } else {
            root = root.child(trigger).child(
                Dialog::new("dialog", self.open)
                    .headline("Keyboard test")
                    .action("First", action("first"))
                    .action("Last", action("last"))
                    .on_dismiss(dismiss),
            );
        }
        root.child(div().absolute().left(px(280.0)).top(px(60.0)).child(Button::filled("outside", "Outside").on_click(action("outside"))))
    }
}

fn desktop_overlay(menu: bool, reduce_motion: bool) -> (HeadlessAppContext, gpui::WindowHandle<DesktopOverlay>) {
    let (mut cx, _, _) = app(reduce_motion);
    cx.update(material_gpui::bind_focus_keys);
    let window = cx
        .open_window(size(px(400.0), px(260.0)), |w, cx| {
            cx.new(|cx| {
                let focus = cx.focus_handle();
                w.focus(&focus, cx);
                DesktopOverlay { focus, open: false, menu, activations: Vec::new() }
            })
        })
        .unwrap();
    settle(&mut cx, window.into());
    (cx, window)
}

fn keys(cx: &mut HeadlessAppContext, handle: AnyWindowHandle, keys: &[&'static str]) {
    for key in keys {
        cx.update_window(handle, |_, w, cx| {
            let keystroke = Keystroke::parse(key).unwrap();
            w.dispatch_event(
                PlatformInput::KeyDown(KeyDownEvent { keystroke: keystroke.clone(), is_held: false, prefer_character_input: false }),
                cx,
            );
            w.dispatch_event(PlatformInput::KeyUp(KeyUpEvent { keystroke }), cx);
            let _ = w.draw(cx);
        })
        .unwrap();
        cx.run_until_parked();
    }
}

#[test]
fn menu_arrows_skip_disabled_rows_and_escape_returns_to_the_trigger() {
    let (mut cx, window) = desktop_overlay(true, false);
    keys(&mut cx, window.into(), &["tab", "enter"]);
    settle(&mut cx, window.into());
    keys(&mut cx, window.into(), &["down", "space", "down", "enter", "escape"]);
    settle(&mut cx, window.into());
    assert_eq!(window.read_with(&cx, |v, _| v.activations.clone()).unwrap(), ["first", "last", "dismiss"]);
    keys(&mut cx, window.into(), &["enter"]);
    assert!(window.read_with(&cx, |v, _| v.open).unwrap(), "Escape must restore the trigger, not the page root");
}

#[test]
fn modal_tab_traversal_wraps_and_escape_restores_the_trigger() {
    let (mut cx, window) = desktop_overlay(false, true);
    keys(&mut cx, window.into(), &["tab", "enter"]);
    settle(&mut cx, window.into());
    keys(&mut cx, window.into(), &["tab", "enter", "tab", "enter", "tab", "enter", "shift-tab", "enter", "escape"]);
    assert_eq!(window.read_with(&cx, |v, _| v.activations.clone()).unwrap(), ["first", "last", "first", "last", "dismiss"]);
    keys(&mut cx, window.into(), &["enter"]);
    assert!(window.read_with(&cx, |v, _| v.open).unwrap());
}

#[test]
fn outside_menu_click_dismisses_and_keeps_the_new_controls_focus() {
    let (mut cx, window) = desktop_overlay(true, false);
    keys(&mut cx, window.into(), &["tab", "enter"]);
    settle(&mut cx, window.into());
    let position = point(px(300.0), px(80.0));
    cx.update_window(window.into(), |_, w, cx| {
        let modifiers = Modifiers::default();
        w.dispatch_event(
            PlatformInput::MouseDown(MouseDownEvent { position, modifiers, button: MouseButton::Left, click_count: 1, first_mouse: false }),
            cx,
        );
        let _ = w.draw(cx);
        w.dispatch_event(PlatformInput::MouseUp(MouseUpEvent { position, modifiers, button: MouseButton::Left, click_count: 1 }), cx);
    })
    .unwrap();
    settle(&mut cx, window.into());
    keys(&mut cx, window.into(), &["enter"]);
    assert_eq!(window.read_with(&cx, |v, _| v.activations.clone()).unwrap(), ["dismiss", "outside", "outside"]);
    settle(&mut cx, window.into());
    assert_eq!(idle_frames(&mut cx, window.into()), 0);
}

struct DesktopSearch {
    focus: gpui::FocusHandle,
    search: gpui::Entity<material_gpui::features::search::SearchBar>,
}

impl Render for DesktopSearch {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        material_gpui::focus_navigation(div().id("search-root").track_focus(&self.focus))
            .size_full()
            .flex()
            .flex_col()
            .child(self.search.clone())
            .child(Button::filled("page-action", "Outside"))
    }
}

#[test]
fn search_escape_from_a_suggestion_restores_the_bar_without_reopening() {
    use material_gpui::features::search::{SearchBar, SearchViewMode};
    for mode in [SearchViewMode::Docked, SearchViewMode::FullScreen] {
        let (mut cx, _, _) = app(false);
        cx.update(material_gpui::bind_focus_keys);
        let suggestion = Rc::new(Cell::new(0));
        let pressed = suggestion.clone();
        let window = cx
            .open_window(size(px(520.0), px(450.0)), move |w, cx| {
                cx.new(|cx| {
                    let focus = cx.focus_handle();
                    w.focus(&focus, cx);
                    let search = cx.new(|cx| {
                        SearchBar::new("search", w, cx).mode(mode).suggestions(move |_, _, _| {
                            let pressed = pressed.clone();
                            vec![
                                Button::filled("result", "Suggestion")
                                    .on_click(move |_, _, _| pressed.set(pressed.get() + 1))
                                    .into_any_element(),
                            ]
                        })
                    });
                    DesktopSearch { focus, search }
                })
            })
            .unwrap();
        cx.update_window(window.into(), |_, w, _| w.activate_window()).unwrap();
        settle(&mut cx, window.into());
        keys(&mut cx, window.into(), &["tab"]);
        settle(&mut cx, window.into());
        let search = window.read_with(&cx, |v, _| v.search.clone()).unwrap();
        assert!(cx.update(|cx| search.read(cx).is_active()));
        keys(&mut cx, window.into(), &["tab", "enter", "escape"]);
        assert_eq!(suggestion.get(), 1);
        settle(&mut cx, window.into());
        assert!(!cx.update(|cx| search.read(cx).is_active()));
    }
}

struct KeyboardControls {
    focus: gpui::FocusHandle,
    range: [f32; 2],
    tab: usize,
    events: Vec<&'static str>,
}

impl Render for KeyboardControls {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        use material_gpui::features::{
            slider::Slider,
            tabs::{Tab, Tabs},
            tooltip::Tooltip,
        };
        let record = |event| cx.listener(move |this, _, _, _| this.events.push(event));
        material_gpui::focus_navigation(div().id("keyboard-controls").track_focus(&self.focus))
            .size_full()
            .flex()
            .flex_col()
            .items_start()
            .on_key_down(cx.listener(|this, e: &KeyDownEvent, _, _| {
                if e.keystroke.key == "escape" {
                    this.events.push("ancestor escape");
                }
            }))
            .child(Tooltip::plain("tip", "Helpful text").child(Button::filled("trigger", "Help").on_click(record("help"))))
            .child(Button::filled("skip", "Skip").skip_traversal(true).on_click(record("skipped")))
            .child(Slider::range("range", self.range[0], self.range[1]).steps(10).on_change(cx.listener(|this, values: &[f32], _, cx| {
                this.range.copy_from_slice(values);
                cx.notify();
            })))
            .child(Tabs::primary("tabs", self.tab).tab(Tab::new("First")).tab(Tab::new("Last")).on_select(move_tab(cx)))
            .child(Button::filled("after", "After").on_click(record("after")))
    }
}

fn move_tab(cx: &Context<KeyboardControls>) -> impl Fn(usize, &mut Window, &mut gpui::App) + use<> {
    let entity = cx.entity().downgrade();
    move |selected, _, cx| {
        entity
            .update(cx, |this, cx| {
                this.tab = selected;
                cx.notify();
            })
            .ok();
    }
}

fn keyboard_controls() -> (HeadlessAppContext, gpui::WindowHandle<KeyboardControls>) {
    let (mut cx, _, _) = app(false);
    cx.update(material_gpui::bind_focus_keys);
    let window = cx
        .open_window(size(px(480.0), px(320.0)), |w, cx| {
            cx.new(|cx| {
                let focus = cx.focus_handle();
                w.focus(&focus, cx);
                KeyboardControls { focus, range: [0.3, 0.7], tab: 0, events: Vec::new() }
            })
        })
        .unwrap();
    settle(&mut cx, window.into());
    (cx, window)
}

#[test]
fn range_thumbs_traverse_in_both_directions_and_tabs_use_arrows() {
    let (mut cx, window) = keyboard_controls();
    keys(&mut cx, window.into(), &["tab", "tab", "right", "tab", "right", "shift-tab", "home"]);
    assert_eq!(window.read_with(&cx, |v, _| v.range).unwrap(), [0.0, 0.8]);
    keys(&mut cx, window.into(), &["tab", "tab", "right", "enter", "tab", "enter"]);
    assert_eq!(window.read_with(&cx, |v, _| v.tab).unwrap(), 1);
    assert_eq!(window.read_with(&cx, |v, _| v.events.clone()).unwrap(), ["after"]);
}

#[test]
fn escape_closes_hovered_tooltip_without_moving_focus_or_dismissing_parent() {
    let (mut cx, window) = keyboard_controls();
    let handle = window.into();
    keys(&mut cx, handle, &["tab"]);
    let initial_focus = cx.update_window(handle, |_, w, cx| w.focused(cx)).unwrap();
    let position = point(px(24.0), px(20.0));
    cx.update_window(handle, |_, w, cx| {
        w.dispatch_event(
            PlatformInput::MouseMove(gpui::MouseMoveEvent { position, pressed_button: None, modifiers: Modifiers::default() }),
            cx,
        );
        let _ = w.draw(cx);
    })
    .unwrap();
    settle(&mut cx, handle);
    keys(&mut cx, handle, &["escape"]);
    settle(&mut cx, handle);
    assert_eq!(window.read_with(&cx, |v, _| v.events.clone()).unwrap(), [] as [&str; 0]);
    assert_eq!(cx.update_window(handle, |_, w, cx| w.focused(cx)).unwrap(), initial_focus);
    keys(&mut cx, handle, &["escape", "enter"]);
    assert_eq!(window.read_with(&cx, |v, _| v.events.clone()).unwrap(), ["ancestor escape", "help"]);
}

struct CompositeControls {
    focus: gpui::FocusHandle,
    date: material_gpui::features::date_picker::Selection,
    time: material_gpui::features::time_picker::Time,
    item: Option<usize>,
}

impl Render for CompositeControls {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        use material_gpui::features::{
            carousel::{Carousel, CarouselLayout},
            date_picker::DatePicker,
            time_picker::TimePicker,
        };
        let entity = cx.entity().downgrade();
        let carousel = (0..6).fold(Carousel::new("carousel", CarouselLayout::MultiBrowse).size(320.0, 100.0).item_width(130.0), |c, i| {
            c.item(div().child(format!("Photo {i}")))
        });
        material_gpui::focus_navigation(div().id("composites").track_focus(&self.focus))
            .flex()
            .flex_col()
            .items_start()
            .child(carousel.on_click({
                let entity = entity.clone();
                move |idx, _, cx| entity.update(cx, |this, _| this.item = Some(idx)).unwrap()
            }))
            .child(DatePicker::new("calendar", self.date).on_select({
                let entity = entity.clone();
                move |date, _, cx| {
                    entity
                        .update(cx, |this, cx| {
                            this.date = date;
                            cx.notify();
                        })
                        .unwrap()
                }
            }))
            .child(TimePicker::new("clock", self.time).on_change(move |time, _, cx| {
                entity
                    .update(cx, |this, cx| {
                        this.time = time;
                        cx.notify();
                    })
                    .unwrap()
            }))
    }
}

fn composite_controls(reduce_motion: bool) -> (HeadlessAppContext, gpui::WindowHandle<CompositeControls>) {
    use material_gpui::features::{
        date_picker::{Date, Selection},
        time_picker::Time,
    };
    let (mut cx, _, _) = app(reduce_motion);
    cx.update(material_gpui::bind_focus_keys);
    let window = cx
        .open_window(size(px(540.0), px(860.0)), |w, cx| {
            cx.new(|cx| {
                let focus = cx.focus_handle();
                w.focus(&focus, cx);
                CompositeControls { focus, date: Selection::Single(Date::new(2026, 1, 31)), time: Time::new(23, 59), item: None }
            })
        })
        .unwrap();
    settle(&mut cx, window.into());
    (cx, window)
}

#[test]
fn carousel_keyboard_reaches_the_virtualized_last_item_with_or_without_motion() {
    for reduce in [false, true] {
        let (mut cx, window) = composite_controls(reduce);
        let handle = window.into();
        for (key, idx) in [("end", 5), ("home", 0)] {
            if key == "end" {
                keys(&mut cx, handle, &["tab"]);
            }
            keys(&mut cx, handle, &[key]);
            settle(&mut cx, handle);
            keys(&mut cx, handle, &["enter"]);
            assert_eq!(window.read_with(&cx, |v, _| v.item).unwrap(), Some(idx));
        }
    }
}

#[test]
fn calendar_arrows_cross_month_boundary_and_tab_moves_to_time_picker() {
    use material_gpui::features::{
        date_picker::{Date, Selection},
        time_picker::Time,
    };
    let (mut cx, window) = composite_controls(true);
    let handle = window.into();
    // Three carousel items, followed by the month toggle and previous/next buttons
    keys(&mut cx, handle, &["tab", "tab", "tab", "tab", "tab", "tab", "tab", "right", "enter"]);
    assert_eq!(window.read_with(&cx, |v, _| v.date).unwrap(), Selection::Single(Date::new(2026, 2, 1)));
    keys(&mut cx, handle, &["tab", "up", "tab", "up"]);
    // Like Flutter, the 12-hour dial wraps within the current period, and minutes wrap independently
    assert_eq!(window.read_with(&cx, |v, _| v.time).unwrap(), Time::new(12, 0));
}

#[test]
fn calendar_year_grid_navigates_from_the_current_year_and_restores_focus() {
    use material_gpui::features::date_picker::{Date, Selection};
    let (mut cx, window) = composite_controls(true);
    let handle = window.into();
    keys(&mut cx, handle, &["tab", "tab", "tab", "tab", "enter", "tab", "down", "enter"]);
    // Picking a year closes the grid and restores the month toggle. Reenter the day grid.
    keys(&mut cx, handle, &["tab", "tab", "tab", "enter"]);
    assert_eq!(window.read_with(&cx, |v, _| v.date).unwrap(), Selection::Single(Date::new(2029, 1, 1)));
}

struct FabKeyboard {
    focus: gpui::FocusHandle,
    open: bool,
    activated: Option<usize>,
}

impl Render for FabKeyboard {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        use material_gpui::features::fab::{FabMenu, FabMenuItem};
        let menu = (0..3).fold(FabMenu::new("fab-menu", "add", self.open), |menu, i| {
            menu.item(FabMenuItem::new(
                "add",
                format!("Action {i}"),
                cx.listener(move |this, _, _, cx| {
                    this.activated = Some(i);
                    cx.notify();
                }),
            ))
        });
        material_gpui::focus_navigation(div().id("fab-root").track_focus(&self.focus)).child(menu.on_toggle(cx.listener(
            |this, _, _, cx| {
                this.open = !this.open;
                cx.notify();
            },
        )))
    }
}

#[test]
fn fab_menu_tabs_from_close_to_first_action_and_escape_restores_the_toggle() {
    let (mut cx, _, _) = app(true);
    cx.update(material_gpui::bind_focus_keys);
    let window = cx
        .open_window(size(px(480.0), px(420.0)), |w, cx| {
            cx.new(|cx| {
                let focus = cx.focus_handle();
                w.focus(&focus, cx);
                FabKeyboard { focus, open: false, activated: None }
            })
        })
        .unwrap();
    let handle = window.into();
    settle(&mut cx, handle);
    keys(&mut cx, handle, &["tab", "enter", "tab", "space"]);
    assert_eq!(window.read_with(&cx, |v, _| v.activated).unwrap(), Some(0));
    keys(&mut cx, handle, &["escape"]);
    assert!(!window.read_with(&cx, |v, _| v.open).unwrap());
    keys(&mut cx, handle, &["enter"]);
    assert!(window.read_with(&cx, |v, _| v.open).unwrap());
}

struct ScrollAndToolbarDemo {
    focus: gpui::FocusHandle,
    value: usize,
    nav: usize,
    expanded: bool,
    checked: bool,
    on: bool,
    tab: usize,
}

impl Render for ScrollAndToolbarDemo {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        use material_gpui::features::{
            checkbox::Checkbox,
            scroll_field::{ScrollField, ScrollFieldSize},
            switch::Switch,
            tabs::{Tab, Tabs},
            toolbar::{Toolbar, ToolbarNavItem},
        };
        let on_scroll_change = cx.listener(|this, idx: &usize, _, cx| {
            this.value = *idx;
            cx.notify();
        });
        let on_nav = cx.listener(|this, idx: &usize, _, cx| {
            this.nav = *idx;
            cx.notify();
        });
        let on_tab = cx.listener(|this, idx: &usize, _, cx| {
            this.tab = *idx;
            cx.notify();
        });
        material_gpui::focus_navigation(div().id("modern-root").track_focus(&self.focus).flex().flex_col().gap(px(12.0)))
            .child(
                ScrollField::range("sf", 0, 10, 2, self.value as i32)
                    .size(ScrollFieldSize::Small)
                    .looping(true)
                    .on_change(move |idx, w, cx| on_scroll_change(&idx, w, cx)),
            )
            .child(
                Toolbar::floating("ft")
                    .expanded(self.expanded)
                    .selected(self.nav)
                    .nav_item(ToolbarNavItem::new("home", "Home"))
                    .nav_item(ToolbarNavItem::new("search", "Search"))
                    .nav_item(ToolbarNavItem::new("person", "Profile"))
                    .on_select(move |idx, w, cx| on_nav(&idx, w, cx)),
            )
            .child(Checkbox::checked("cb", self.checked).on_click(cx.listener(|this, _, _, cx| {
                this.checked = !this.checked;
                cx.notify();
            })))
            .child(Switch::new("sw", self.on).on_click(cx.listener(|this, _, _, cx| {
                this.on = !this.on;
                cx.notify();
            })))
            .child(Tabs::primary("tb", self.tab).tab(Tab::new("One")).tab(Tab::new("Two")).on_select(move |idx, w, cx| on_tab(&idx, w, cx)))
    }
}

#[test]
fn scroll_field_floating_toolbar_and_dual_track_controls_settle_in_both_styles() {
    for style in [DesignStyle::Md3, DesignStyle::M3e] {
        let text = Arc::new(gpui_wgpu::CosmicTextSystem::new("sans-serif"));
        let mut cx = HeadlessAppContext::with_platform(text, Arc::new(()), gpui_platform::current_headless_renderer);
        cx.update(|cx| {
            material_gpui::shared::fonts::register(cx);
            material_gpui::bind_focus_keys(cx);
            let mut theme = Theme::default();
            theme.style = style;
            theme.resolve_system(None, None);
            cx.set_global(theme);
        });
        let window = cx
            .open_window(size(px(640.0), px(520.0)), |w, cx| {
                cx.new(|cx| {
                    let focus = cx.focus_handle();
                    w.focus(&focus, cx);
                    ScrollAndToolbarDemo { focus, value: 2, nav: 0, expanded: true, checked: false, on: false, tab: 0 }
                })
            })
            .unwrap();
        let handle = window.into();
        settle(&mut cx, handle);
        assert_eq!(idle_frames(&mut cx, handle), 0, "initial idle in {style:?}");

        // Tab to ScrollField, step down and page down, verify wrap
        keys(&mut cx, handle, &["tab", "down", "pagedown"]);
        assert_eq!(window.read_with(&cx, |v, _| v.value).unwrap(), 8);
        // Tab past ScrollField mode toggle to floating Toolbar nav, arrow right and activate
        keys(&mut cx, handle, &["tab", "tab", "right", "enter"]);
        assert_eq!(window.read_with(&cx, |v, _| v.nav).unwrap(), 1);
        // Toggle expanded state, checkbox, switch, and tabs and verify everything settles to 0 idle frames
        window
            .update(&mut cx, |v, _, cx| {
                v.expanded = false;
                v.checked = true;
                v.on = true;
                v.tab = 1;
                cx.notify();
            })
            .unwrap();
        settle(&mut cx, handle);
        assert_eq!(idle_frames(&mut cx, handle), 0, "after transitions in {style:?}");
    }
}

struct TimedSnackbar {
    open: bool,
    dismissed: usize,
}

impl Render for TimedSnackbar {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        use material_gpui::features::snackbar::Snackbar;
        div().size_full().child(Snackbar::new("timed-snack", "Saved", self.open).timeout(Duration::from_millis(500)).on_dismiss(
            cx.listener(|this, _, _, cx| {
                this.open = false;
                this.dismissed += 1;
                cx.notify();
            }),
        ))
    }
}

#[test]
fn snackbar_auto_dismisses_and_settles_with_zero_idle_frames_in_both_styles() {
    for style in [DesignStyle::Md3, DesignStyle::M3e] {
        let text = Arc::new(gpui_wgpu::CosmicTextSystem::new("sans-serif"));
        let mut cx = HeadlessAppContext::with_platform(text, Arc::new(()), gpui_platform::current_headless_renderer);
        cx.update(|cx| {
            material_gpui::shared::fonts::register(cx);
            let mut theme = Theme::default();
            theme.style = style;
            theme.resolve_system(None, None);
            cx.set_global(theme);
        });
        let window = cx.open_window(size(px(800.0), px(400.0)), |_, cx| cx.new(|_| TimedSnackbar { open: true, dismissed: 0 })).unwrap();
        let handle = window.into();
        // Run 20 frames (320 ms): still open before 500 ms timeout
        for _ in 0..20 {
            cx.advance_clock(Duration::from_millis(16));
            cx.run_until_parked();
            cx.update_window(handle, |_, w, cx| {
                w.refresh();
                let _ = w.draw(cx);
            })
            .unwrap();
        }
        assert!(window.read_with(&cx, |v, _| v.open).unwrap(), "should remain open before timeout in {style:?}");
        // Advance past timeout + exit animation
        settle(&mut cx, handle);
        assert_eq!(window.read_with(&cx, |v, _| (v.open, v.dismissed)).unwrap(), (false, 1));
        assert_eq!(idle_frames(&mut cx, handle), 0, "closed snackbar must not request frames in {style:?}");
    }
}

struct SmoothScrollFixture {
    handle: gpui::ScrollHandle,
}

impl Render for SmoothScrollFixture {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full().child(
            material_gpui::shared::scroll::SmoothScroll::vertical("page-scroll")
                .handle(self.handle.clone())
                .child(div().w_full().h(px(2000.0))),
        )
    }
}

#[test]
fn smooth_scroll_glides_on_wheel_detent_and_settles_with_zero_idle_frames() {
    let text = Arc::new(gpui_wgpu::CosmicTextSystem::new("sans-serif"));
    let mut cx = HeadlessAppContext::with_platform(text, Arc::new(()), gpui_platform::current_headless_renderer);
    cx.update(|cx| {
        material_gpui::shared::fonts::register(cx);
        cx.set_global(Theme::default());
    });
    let scroll_handle = gpui::ScrollHandle::new();
    let cloned = scroll_handle.clone();
    let window = cx.open_window(size(px(400.0), px(400.0)), |_, cx| cx.new(|_| SmoothScrollFixture { handle: cloned })).unwrap();
    let handle = window.into();
    settle(&mut cx, handle);
    assert_eq!(idle_frames(&mut cx, handle), 0);

    // Dispatch a single Wayland mouse wheel detent (-45 px)
    cx.update_window(handle, |_, w, cx| {
        w.dispatch_event(
            PlatformInput::Scroll(gpui::ScrollEvent {
                position: point(px(100.0), px(100.0)),
                delta: gpui::ScrollDelta::Pixels(point(px(0.0), px(-45.0))),
                modifiers: Modifiers::default(),
                touch_phase: gpui::TouchPhase::Moved,
                source: gpui::ScrollSource::Pointer,
            }),
            cx,
        );
    })
    .unwrap();
    // After 2 frames (32 ms), scroll must be partway through its glide (not teleported to -90 immediately)
    for _ in 0..2 {
        cx.advance_clock(Duration::from_millis(16));
        cx.run_until_parked();
        cx.update_window(handle, |_, w, cx| {
            let _ = w.draw(cx);
        })
        .unwrap();
    }
    let mid_y = f32::from(scroll_handle.offset().y);
    assert!(mid_y < -2.0 && mid_y > -85.0, "expected smooth mid-glide offset, got {mid_y}");
    // After settling, offset reaches -90 dp and idle frame rate returns to 0
    settle(&mut cx, handle);
    let end_y = f32::from(scroll_handle.offset().y);
    assert!((end_y - (-90.0)).abs() < 1.0, "expected settled offset -90, got {end_y}");
    assert_eq!(idle_frames(&mut cx, handle), 0);
}

#[test]
fn components_catalog_tabs_and_new_widgets_settle_with_zero_idle_frames_in_both_styles() {
    use gallery::app::Gallery;
    use gallery::features::Page;

    for style in [DesignStyle::Md3, DesignStyle::M3e] {
        let text = Arc::new(gpui_wgpu::CosmicTextSystem::new("sans-serif"));
        let mut cx = HeadlessAppContext::with_platform(text, Arc::new(()), gpui_platform::current_headless_renderer);
        cx.update(|cx| {
            material_gpui::shared::fonts::register(cx);
            let mut theme = Theme::default();
            theme.style = style;
            theme.resolve_system(None, None);
            cx.set_global(theme);
        });
        let window = cx.open_window(size(px(1280.0), px(860.0)), |_, cx| cx.new(|cx| Gallery::with_page(Page::Components, cx))).unwrap();
        let handle = window.into();
        for tab in 0..5 {
            window
                .update(&mut cx, |view, _, cx| {
                    view.demo.comp_tab = tab;
                    view.demo.comp_toggle = tab % 2 == 0;
                    view.demo.comp_badge_visible = tab % 2 == 1;
                    view.demo.comp_banner_open = tab == 4;
                    view.demo.comp_step = tab % 3;
                    cx.notify();
                })
                .unwrap();
            settle(&mut cx, handle);
            assert_eq!(idle_frames(&mut cx, handle), 0, "Components tab {tab} leaked idle frames in {style:?}");
        }
    }
}

#[test]
fn upgraded_scenes_settle_with_zero_idle_frames_in_both_styles() {
    use gallery::app::Gallery;
    use gallery::features::Page;

    for style in [DesignStyle::Md3, DesignStyle::M3e] {
        let text = Arc::new(gpui_wgpu::CosmicTextSystem::new("sans-serif"));
        let mut cx = HeadlessAppContext::with_platform(text, Arc::new(()), gpui_platform::current_headless_renderer);
        cx.update(|cx| {
            material_gpui::shared::fonts::register(cx);
            let mut theme = Theme::default();
            theme.style = style;
            theme.resolve_system(None, None);
            cx.set_global(theme);
        });
        for page in [Page::Mail, Page::Settings, Page::Trips, Page::Theme] {
            let window = cx.open_window(size(px(1280.0), px(860.0)), |_, cx| cx.new(|cx| Gallery::with_page(page, cx))).unwrap();
            let handle = window.into();
            settle(&mut cx, handle);
            assert_eq!(idle_frames(&mut cx, handle), 0, "page {page:?} leaked idle frames in {style:?}");
            cx.update_window(handle, |_, w, _| w.remove_window()).unwrap();
        }
    }
}

#[test]
fn real_frame_loop_drives_new_animations_without_manual_refresh() {
    use gallery::app::Gallery;
    use gallery::features::Page;

    for style in [DesignStyle::Md3, DesignStyle::M3e] {
        let text = Arc::new(gpui_wgpu::CosmicTextSystem::new("sans-serif"));
        let mut cx = HeadlessAppContext::with_platform(text, Arc::new(()), gpui_platform::current_headless_renderer);
        cx.update(|cx| {
            material_gpui::shared::fonts::register(cx);
            let mut theme = Theme::default();
            theme.style = style;
            theme.resolve_system(None, None);
            cx.set_global(theme);
        });
        let window = cx.open_window(size(px(1280.0), px(860.0)), |_, cx| cx.new(|cx| Gallery::with_page(Page::Components, cx))).unwrap();
        let handle = window.into();
        settle(&mut cx, handle);
        // Flip toggle state and verify the animation drives itself via `request_animation_frame` alone
        window
            .update(&mut cx, |view, _, cx| {
                view.demo.comp_toggle = !view.demo.comp_toggle;
                view.demo.comp_badge_visible = !view.demo.comp_badge_visible;
                cx.notify();
            })
            .unwrap();
        cx.update_window(handle, |_, w, cx| {
            let _ = w.draw(cx);
        })
        .unwrap();
        let mut animated_frames = 0usize;
        for _ in 0..80 {
            cx.advance_clock(Duration::from_millis(16));
            cx.run_until_parked();
            let ran = cx
                .update_window(handle, |_, w, cx| {
                    let n = w.simulate_next_frame(cx);
                    if n > 0 {
                        let _ = w.draw(cx);
                    }
                    n
                })
                .unwrap();
            if ran > 0 {
                animated_frames += 1;
            }
        }
        assert!(animated_frames >= 3, "expected multi-frame self-driven animation in {style:?}, got {animated_frames}");
        assert_eq!(idle_frames(&mut cx, handle), 0, "must stop requesting frames once settled in {style:?}");
    }
}
