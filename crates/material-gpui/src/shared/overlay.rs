//! Floating layers: popups attached to a trigger element, and full-window modal layers
//!
//! GPUI paints `deferred` elements after the rest of the window, so popups (menus, tooltips) and
//! modal surfaces (dialogs, sheets) draw on top of the page without leaving its layout. A popup
//! is attached to the window bounds of its trigger, which [`probe`] records each frame, and flips
//! to the other side when it would leave the window. Modal layers cover the whole window and
//! occlude the page below, so nothing under the scrim reacts to the pointer

use std::cell::Cell;
use std::rc::Rc;

use gpui::{
    Anchor, AnchoredPositionMode, AnyElement, App, Bounds, Deferred, ElementId, Entity, FocusHandle, Hsla, InteractiveElement, IntoElement,
    ParentElement, Pixels, Point, Styled, Window, anchored, canvas, deferred, div, point, px,
};

use super::interaction::ClickHandler;
use super::interaction::child_id;
use crate::{FocusNext, FocusPrevious};

/// Margin kept between a popup and the window edges
pub const WINDOW_MARGIN: f32 = 8.0;

/// Paint order of the layers, higher draws later
pub mod priority {
    pub const MODAL: usize = 1;
    pub const POPUP: usize = 2;
    pub const TOOLTIP: usize = 3;
}

/// Window bounds of an element as of its last paint
pub struct Tracked(Rc<Cell<Option<Bounds<Pixels>>>>);

/// Bounds tracker for the element with this id; read the bounds with [`bounds`] and record them
/// by adding [`probe`] as a child of that element
pub fn tracker(id: &ElementId, window: &mut Window, cx: &mut App) -> Entity<Tracked> {
    window.use_keyed_state(child_id(id, "bounds"), cx, |_, _| Tracked(Rc::new(Cell::new(None))))
}

pub fn bounds(tracker: &Entity<Tracked>, cx: &App) -> Option<Bounds<Pixels>> {
    tracker.read(cx).0.get()
}

/// A child covering its parent that records the parent's window bounds while it is laid out
///
/// The parent must be `relative`. Bounds are read one frame later, which is the frame a popup
/// opens in: its trigger has been painted at least once by then
pub fn probe(tracker: &Entity<Tracked>, cx: &App) -> impl IntoElement + use<> {
    let cell = tracker.read(cx).0.clone();
    canvas(move |b, _, _| cell.set(Some(b)), |_, _, _, _| {}).absolute().top_0().left_0().size_full()
}

/// A popup attached to `target`: the popup's `anchor` point sits on the target's `corner`,
/// shifted by `offset`, flipped along an axis when it would leave the window
///
/// Deferred drawing puts the popup on top, but hit testing still reaches the page below unless
/// the content `occlude`s: every popup the pointer can interact with (menus, search views, rich
/// tooltips) must, or the page under it shows hover and takes clicks
pub fn popup(target: Bounds<Pixels>, corner: Anchor, anchor: Anchor, offset: Point<Pixels>, content: impl IntoElement) -> Deferred {
    popup_with_priority(target, corner, anchor, offset, priority::POPUP, content)
}

/// Same as [`popup`] with an explicit paint priority, e.g. for cascading submenus above their parent
pub fn popup_with_priority(
    target: Bounds<Pixels>,
    corner: Anchor,
    anchor: Anchor,
    offset: Point<Pixels>,
    layer_priority: usize,
    content: impl IntoElement,
) -> Deferred {
    deferred(anchored().attach(target, corner).anchor(anchor).offset(offset).snap_to_window_with_margin(px(WINDOW_MARGIN)).child(content))
        .priority(layer_priority)
}

/// A popup positioned at a window coordinate (such as a pointer right-click), clamped inside the window
pub fn popup_at(position: Point<Pixels>, anchor: Anchor, content: impl IntoElement) -> Deferred {
    deferred(
        anchored()
            .position(position)
            .position_mode(AnchoredPositionMode::Window)
            .anchor(anchor)
            .snap_to_window_with_margin(px(WINDOW_MARGIN))
            .child(content),
    )
    .priority(priority::POPUP)
}

/// A layer covering the window, its content laid out in a window-sized box; the box occludes
/// everything below, and `scrim` tints it
pub fn modal(id: impl Into<ElementId>, scrim: Option<Hsla>, children: impl IntoIterator<Item = AnyElement>, window: &Window) -> Deferred {
    let size = window.viewport_size();
    let mut layer = div().id(id.into()).occlude().w(size.width).h(size.height).relative();
    if let Some(s) = scrim {
        layer = layer.bg(s);
    }
    deferred(anchored().position(point(px(0.0), px(0.0))).position_mode(AnchoredPositionMode::Window).child(layer.children(children)))
        .priority(priority::MODAL)
}

/// Focus inside the dialog while it is open, and the focus to give back when it closes
struct Focus {
    handle: FocusHandle,
    previous: Option<Option<FocusHandle>>,
}

/// Move focus into a modal surface when it opens and back where it was when it closes, so
/// Escape reaches the surface and Tab keeps working afterwards
pub fn trap_focus(id: &ElementId, open: bool, window: &mut Window, cx: &mut App) -> FocusHandle {
    let state = window.use_keyed_state(child_id(id, "focus"), cx, |_, cx| Focus { handle: cx.focus_handle(), previous: None });
    let (handle, previous) = {
        let s = state.read(cx);
        (s.handle.clone(), s.previous.clone())
    };
    match (open, previous) {
        (true, None) => {
            let before = window.focused(cx);
            state.update(cx, |s, _| s.previous = Some(before));
            window.focus(&handle, cx);
        }
        (false, Some(before)) => {
            state.update(cx, |s, _| s.previous = None);
            // An outside click may already have moved focus to its own control
            if let Some(f) = before
                && (handle.contains_focused(window, cx) || window.focused(cx).is_none())
            {
                window.focus(&f, cx);
            }
        }
        _ => {}
    }
    handle
}

/// Keep Tab traversal within a surface, including controls supplied by its caller
pub(crate) fn focus_scope<E: InteractiveElement>(el: E, focus: &FocusHandle, dismiss: Option<ClickHandler>) -> E {
    let next = focus.clone();
    let prev = focus.clone();
    el.tab_group()
        .track_focus(focus)
        .on_action(move |_: &FocusNext, window, cx| step_focus(&next, true, window, cx))
        .on_action(move |_: &FocusPrevious, window, cx| step_focus(&prev, false, window, cx))
        .on_key_down(move |e, window, cx| {
            if e.keystroke.key == "escape" && !e.keystroke.modifiers.modified() {
                cx.stop_propagation();
                if !e.is_held
                    && let Some(f) = &dismiss
                {
                    f(&gpui::ClickEvent::default(), window, cx);
                }
            }
        })
}

/// GPUI exposes window-wide traversal only. Skip outside stops in the same dispatch,
/// before GPUI paints or reports a change of focus. Stop after one lap if the scope is empty
pub(crate) fn step_focus(scope: &FocusHandle, forward: bool, window: &mut Window, cx: &mut App) {
    let mut first = None;
    loop {
        if forward {
            window.focus_next(cx);
        } else {
            window.focus_prev(cx);
        }
        let Some(current) = window.focused(cx) else { break };
        if scope.contains_focused(window, cx) {
            return;
        }
        if first.as_ref() == Some(&current) {
            break;
        }
        first.get_or_insert(current);
    }
    window.focus(scope, cx);
}
