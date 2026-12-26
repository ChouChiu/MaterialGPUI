//! Exercise real component event dispatch, including jitter during a hold and release outside

use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use gpui::{
    AnyElement, AnyWindowHandle, App, AppContext, Bounds, Context, HeadlessAppContext, InteractiveElement, IntoElement, MouseButton,
    ParentElement, Pixels, PlatformInput, Point, Render, Styled, Window, div, point, px, size,
};
use material_gpui::features::{
    button_group::{ButtonGroup, GroupItem},
    card::{Card, CardVariant},
    carousel::{Carousel, CarouselLayout},
    checkbox::Checkbox,
    chip::Chip,
    date_picker::{Date, DatePicker, Selection},
    fab::{ExtendedFab, Fab},
    icon_button::IconButton,
    list::{List, ListItem},
    menu::{Menu, MenuItem},
    navigation_bar::{Destination, NavigationBar},
    navigation_drawer::NavigationDrawer,
    navigation_rail::NavigationRail,
    radio_button::RadioButton,
    segmented_button::{Segment, SegmentedButtons},
    split_button::SplitButton,
    switch::Switch,
    tabs::{Tab, Tabs},
    time_picker::{Time, TimePicker},
};
use material_gpui::prelude::*;

#[derive(Clone, Copy, Debug)]
enum Case {
    Button,
    Icon,
    Checkbox,
    Radio,
    Chip,
    ChipRemove,
    Card,
    NestedButton,
    Fab,
    ExtendedFab,
    Split,
    SplitMenu,
    Group,
    Connected,
    Segmented,
    List,
    Menu,
    NavigationBar,
    NavigationRail,
    Drawer,
    Tabs,
    Carousel,
    SwitchThumb,
    SwitchTrack,
    DateToggle,
    TimeHour,
    TimePeriod,
}

const CASES: &[Case] = &[
    Case::Button,
    Case::Icon,
    Case::Checkbox,
    Case::Radio,
    Case::Chip,
    Case::ChipRemove,
    Case::Card,
    Case::NestedButton,
    Case::Fab,
    Case::ExtendedFab,
    Case::Split,
    Case::SplitMenu,
    Case::Group,
    Case::Connected,
    Case::Segmented,
    Case::List,
    Case::Menu,
    Case::NavigationBar,
    Case::NavigationRail,
    Case::Drawer,
    Case::Tabs,
    Case::Carousel,
    Case::SwitchThumb,
    Case::SwitchTrack,
    Case::DateToggle,
    Case::TimeHour,
    Case::TimePeriod,
];

fn click(count: Rc<Cell<usize>>) -> impl Fn(&gpui::ClickEvent, &mut Window, &mut App) {
    move |_, _, _| count.set(count.get() + 1)
}
fn select(count: Rc<Cell<usize>>) -> impl Fn(usize, &mut Window, &mut App) {
    move |_, _, _| count.set(count.get() + 1)
}

struct Fixture {
    case: Case,
    count: Rc<Cell<usize>>,
    bounds: Rc<Cell<Option<Bounds<Pixels>>>>,
}

impl Render for Fixture {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let c = self.count.clone();
        let child: AnyElement = match self.case {
            Case::Button => Button::filled("target", "Action").on_click(click(c)).into_any_element(),
            Case::Icon => IconButton::filled("target", "add").on_click(click(c)).into_any_element(),
            Case::Checkbox => Checkbox::checked("target", false).on_click(click(c)).into_any_element(),
            Case::Radio => RadioButton::new("target", false).on_click(click(c)).into_any_element(),
            Case::Chip => Chip::filter("target", "Action", false).on_click(click(c)).into_any_element(),
            Case::ChipRemove => Chip::input("target", "Action").on_click(click(c.clone())).on_remove(click(c)).into_any_element(),
            Case::Card => {
                Card::new("target", CardVariant::Filled).child(div().h(px(72.0)).child("Action")).on_click(click(c)).into_any_element()
            }
            Case::NestedButton => Card::new("target", CardVariant::Filled)
                .child(Button::filled("nested", "Action").on_click(click(c.clone())))
                .on_click(click(c))
                .into_any_element(),
            Case::Fab => Fab::new("target", "add").on_click(click(c)).into_any_element(),
            Case::ExtendedFab => ExtendedFab::new("target", "Action").on_click(click(c)).into_any_element(),
            Case::Split => SplitButton::new("target", "Action").on_click(click(c)).into_any_element(),
            Case::SplitMenu => SplitButton::new("target", "Action").on_toggle(click(c)).into_any_element(),
            Case::Group => ButtonGroup::standard("target").item(GroupItem::new("Action").on_click(click(c))).into_any_element(),
            Case::Connected => ButtonGroup::connected("target").item(GroupItem::new("Action").on_click(click(c))).into_any_element(),
            Case::Segmented => SegmentedButtons::new("target").segment(Segment::new("Action", false).on_click(click(c))).into_any_element(),
            Case::List => List::new("target").item(ListItem::new("item", "Action").on_click(click(c))).into_any_element(),
            Case::Menu => Menu::new("target").item(MenuItem::new("item", "Action").on_click(click(c))).into_any_element(),
            Case::NavigationBar => {
                NavigationBar::new("target", 99).destination(Destination::new("home", "Home")).on_select(select(c)).into_any_element()
            }
            Case::NavigationRail => {
                NavigationRail::new("target", 99).destination(Destination::new("home", "Home")).on_select(select(c)).into_any_element()
            }
            Case::Drawer => NavigationDrawer::standard("target", 99)
                .destination(Destination::new("home", "Home"), None)
                .on_select(select(c))
                .into_any_element(),
            Case::Tabs => Tabs::primary("target", 99).tab(Tab::new("Action")).on_select(select(c)).into_any_element(),
            Case::Carousel => Carousel::new("target", CarouselLayout::Uncontained)
                .size(320.0, 100.0)
                .item(div().size_full().child("Action"))
                .on_click(select(c))
                .into_any_element(),
            Case::SwitchThumb | Case::SwitchTrack => Switch::new("target", false).on_click(click(c)).into_any_element(),
            Case::DateToggle => DatePicker::new("target", Selection::None).today(Date::new(2026, 11, 13)).into_any_element(),
            Case::TimeHour | Case::TimePeriod => {
                TimePicker::new("target", Time::new(9, 30)).on_change(move |_, _, _| c.set(c.get() + 1)).into_any_element()
            }
        };
        let bounds = self.bounds.clone();
        div().size_full().bg(cx.theme().color(ColorRole::Surface)).p(px(16.0)).child(
            div()
                .flex()
                .flex_col()
                .items_start()
                .w(px(320.0))
                .h(px(400.0))
                .child(child)
                .on_children_prepainted(move |b, _, _| bounds.set(b.first().copied())),
        )
    }
}

fn advance(cx: &mut HeadlessAppContext, window: AnyWindowHandle, frames: usize) {
    for _ in 0..frames {
        cx.advance_clock(Duration::from_millis(16));
        cx.run_until_parked();
        cx.update_window(window, |_, w, cx| {
            w.refresh();
            let _ = w.draw(cx);
        })
        .unwrap();
    }
}

fn pointer(cx: &mut HeadlessAppContext, window: AnyWindowHandle, p: Point<Pixels>, down: Option<bool>) {
    let event = match down {
        Some(true) => PlatformInput::MouseDown(gpui::MouseDownEvent {
            button: MouseButton::Left,
            position: p,
            modifiers: Default::default(),
            click_count: 1,
            first_mouse: false,
        }),
        Some(false) => PlatformInput::MouseUp(gpui::MouseUpEvent {
            button: MouseButton::Left,
            position: p,
            modifiers: Default::default(),
            click_count: 1,
        }),
        None => PlatformInput::MouseMove(gpui::MouseMoveEvent {
            position: p,
            pressed_button: Some(MouseButton::Left),
            modifiers: Default::default(),
        }),
    };
    cx.update_window(window, |_, w, cx| {
        w.dispatch_event(event, cx);
    })
    .unwrap();
}

#[test]
fn component_catalog_preserves_held_feedback_and_activates_once_on_release() {
    let text = Arc::new(gpui_wgpu::CosmicTextSystem::new("sans-serif"));
    let mut cx = HeadlessAppContext::with_platform(text, Arc::new(()), gpui_platform::current_headless_renderer);
    cx.update(|cx| {
        material_gpui::shared::fonts::register(cx);
        cx.set_global(Theme::default());
    });
    for style in DesignStyle::ALL {
        cx.update(|cx| Theme::update(cx, |t| t.style = style));
        for &case in CASES {
            let count = Rc::new(Cell::new(0));
            let bounds = Rc::new(Cell::new(None));
            let view_count = count.clone();
            let view_bounds = bounds.clone();
            let window = cx
                .open_window(size(px(400.0), px(460.0)), |_, cx| cx.new(|_| Fixture { case, count: view_count, bounds: view_bounds }))
                .unwrap();
            let window: AnyWindowHandle = window.into();
            advance(&mut cx, window, 90);
            let b = bounds.get().unwrap();
            let (x, y) = match case {
                Case::ChipRemove => (f32::from(b.size.width) - 17.0, 16.0),
                Case::SplitMenu => (f32::from(b.size.width) - 24.0, 20.0),
                Case::NavigationRail => (40.0, 60.0),
                Case::Drawer => (40.0, 40.0),
                Case::SwitchTrack => (48.0, 16.0),
                Case::SwitchThumb => (16.0, 16.0),
                Case::DateToggle => (40.0, 24.0),
                Case::TimeHour => (50.0, 90.0),
                Case::TimePeriod => (274.0, 120.0),
                _ => (20.0, 20.0),
            };
            let p = b.origin + point(px(x), px(y));
            pointer(&mut cx, window, p, None);
            advance(&mut cx, window, 60);
            let hovered = cx.capture_screenshot(window).unwrap();
            pointer(&mut cx, window, p, Some(true));
            advance(&mut cx, window, 90);
            assert_eq!(count.get(), 0, "{style:?} {case:?} activated before release");
            let before = cx.capture_screenshot(window).unwrap();
            assert_ne!(hovered.as_raw(), before.as_raw(), "{style:?} {case:?} has no held feedback");
            pointer(&mut cx, window, p + point(px(1.0), px(0.0)), None);
            advance(&mut cx, window, 90);
            let after = cx.capture_screenshot(window).unwrap();
            assert_eq!(before.as_raw(), after.as_raw(), "{style:?} {case:?} lost held feedback after jitter");
            pointer(&mut cx, window, p, Some(false));
            advance(&mut cx, window, 90);
            let activated = if matches!(case, Case::DateToggle | Case::TimeHour) { 0 } else { 1 };
            assert_eq!(count.get(), activated, "{style:?} {case:?} did not activate exactly once");
            pointer(&mut cx, window, p, Some(true));
            advance(&mut cx, window, 2);
            let outside = point(px(390.0), px(450.0));
            pointer(&mut cx, window, outside, None);
            advance(&mut cx, window, 30);
            pointer(&mut cx, window, outside, Some(false));
            advance(&mut cx, window, 90);
            let expected = if matches!(case, Case::SwitchThumb | Case::SwitchTrack) { 2 } else { activated };
            assert_eq!(count.get(), expected, "{style:?} {case:?} ended the outside gesture incorrectly");
            cx.update_window(window, |_, w, _| w.remove_window()).unwrap();
        }
    }
}

struct DragControls {
    value: f32,
    disabled: bool,
    covered: bool,
    changes: Rc<Cell<usize>>,
}

impl Render for DragControls {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        use material_gpui::features::slider::Slider;
        div()
            .size_full()
            .bg(cx.theme().color(ColorRole::Surface))
            .child(div().absolute().left(px(16.0)).top(px(16.0)).child(
                Slider::new("slider", self.value).length(240.0).disabled(self.disabled).on_change(cx.listener(|this, v: &[f32], _, cx| {
                    this.value = v[0];
                    this.changes.set(this.changes.get() + 1);
                    cx.notify();
                })),
            ))
            .children(self.covered.then(|| div().id("cover").absolute().inset_0().occlude()))
    }
}

#[test]
fn slider_drag_owns_the_left_button_and_respects_occlusion_and_disabling() {
    let text = Arc::new(gpui_wgpu::CosmicTextSystem::new("sans-serif"));
    let mut cx = HeadlessAppContext::with_platform(text, Arc::new(()), gpui_platform::current_headless_renderer);
    cx.update(|cx| cx.set_global(Theme::default()));
    let changes = Rc::new(Cell::new(0));
    let count = changes.clone();
    let w = cx
        .open_window(size(px(400.0), px(200.0)), |_, cx| {
            cx.new(|_| DragControls { value: 0.5, disabled: false, covered: true, changes: count })
        })
        .unwrap();
    advance(&mut cx, w.into(), 90);
    let p = point(px(136.0), px(38.0));
    pointer(&mut cx, w.into(), p, Some(true));
    advance(&mut cx, w.into(), 2);
    pointer(&mut cx, w.into(), point(px(240.0), px(38.0)), None);
    pointer(&mut cx, w.into(), p, Some(false));
    assert_eq!(changes.get(), 0, "covered slider received input");
    w.update(&mut cx, |this, _, cx| {
        this.covered = false;
        cx.notify();
    })
    .unwrap();
    advance(&mut cx, w.into(), 90);
    pointer(&mut cx, w.into(), p, None);
    advance(&mut cx, w.into(), 60);
    let hovered = cx.capture_screenshot(w.into()).unwrap();
    pointer(&mut cx, w.into(), p, Some(true));
    advance(&mut cx, w.into(), 90);
    let held = cx.capture_screenshot(w.into()).unwrap();
    assert_ne!(hovered.as_raw(), held.as_raw(), "slider has no held overlay");
    cx.update_window(w.into(), |_, window, cx| {
        window.dispatch_event(
            PlatformInput::MouseUp(gpui::MouseUpEvent {
                button: MouseButton::Right,
                position: p,
                modifiers: Default::default(),
                click_count: 1,
            }),
            cx,
        );
    })
    .unwrap();
    advance(&mut cx, w.into(), 2);
    pointer(&mut cx, w.into(), point(px(390.0), px(150.0)), None);
    advance(&mut cx, w.into(), 2);
    assert_eq!(w.update(&mut cx, |this, _, _| this.value).unwrap(), 1.0, "right release ended left drag");
    pointer(&mut cx, w.into(), point(px(390.0), px(150.0)), Some(false));
    advance(&mut cx, w.into(), 90);
    let released = changes.get();
    pointer(&mut cx, w.into(), p, None);
    assert_eq!(changes.get(), released, "slider kept dragging after release");
    pointer(&mut cx, w.into(), p, Some(true));
    advance(&mut cx, w.into(), 2);
    w.update(&mut cx, |this, _, cx| {
        this.disabled = true;
        cx.notify();
    })
    .unwrap();
    advance(&mut cx, w.into(), 2);
    let disabled = changes.get();
    pointer(&mut cx, w.into(), point(px(16.0), px(38.0)), None);
    assert_eq!(changes.get(), disabled, "disabled slider continued dragging");
    w.update(&mut cx, |this, _, cx| {
        this.disabled = false;
        cx.notify();
    })
    .unwrap();
    advance(&mut cx, w.into(), 2);
    pointer(&mut cx, w.into(), point(px(20.0), px(38.0)), None);
    assert_eq!(changes.get(), disabled, "re-enabled slider resumed an old drag");
}

struct FieldControl {
    field: gpui::Entity<material_gpui::features::text_field::TextField>,
}

impl Render for FieldControl {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full().p(px(16.0)).child(div().w(px(280.0)).child(self.field.clone()))
    }
}

#[test]
fn text_field_trailing_action_has_persistent_feedback_and_owns_focus() {
    use gpui::Focusable;
    use material_gpui::features::text_field::{TextField, TextFieldVariant};
    let text = Arc::new(gpui_wgpu::CosmicTextSystem::new("sans-serif"));
    let mut cx = HeadlessAppContext::with_platform(text, Arc::new(()), gpui_platform::current_headless_renderer);
    cx.update(|cx| {
        cx.set_global(Theme::default());
        material_gpui::shared::fonts::register(cx);
    });
    let clicks = Rc::new(Cell::new(0));
    let count = clicks.clone();
    let w = cx
        .open_window(size(px(400.0), px(200.0)), |window, cx| {
            let field = cx.new(|cx| {
                TextField::new("field", TextFieldVariant::Outlined, window, cx)
                    .label("Search")
                    .trailing_icon("close")
                    .on_trailing(click(count))
            });
            cx.new(|_| FieldControl { field })
        })
        .unwrap();
    advance(&mut cx, w.into(), 90);
    let p = point(px(268.0), px(44.0));
    pointer(&mut cx, w.into(), p, None);
    advance(&mut cx, w.into(), 60);
    let hovered = cx.capture_screenshot(w.into()).unwrap();
    pointer(&mut cx, w.into(), p, Some(true));
    advance(&mut cx, w.into(), 90);
    let held = cx.capture_screenshot(w.into()).unwrap();
    assert_ne!(hovered.as_raw(), held.as_raw(), "trailing action has no held ripple");
    pointer(&mut cx, w.into(), p + point(px(1.0), px(0.0)), None);
    advance(&mut cx, w.into(), 90);
    assert_eq!(held.as_raw(), cx.capture_screenshot(w.into()).unwrap().as_raw());
    pointer(&mut cx, w.into(), p, Some(false));
    advance(&mut cx, w.into(), 90);
    assert_eq!(clicks.get(), 1);
    let input_focused = w.update(&mut cx, |this, window, cx| this.field.focus_handle(cx).is_focused(window)).unwrap();
    assert!(!input_focused, "trailing action also focused the text input");
}
