//! Switch, with optional handle icons
//!
//! Spec: <https://m3.material.io/components/switch/specs>
//!
//! The handle grows from 16 dp to 24 dp when selected (24 dp at rest when it shows an icon) and
//! to 28 dp while pressed; its position and size follow the style's spatial spring. The state
//! layer and ripple are a 40 dp circle around the handle
//!
//! The handle can also be dragged along the track. It follows the pointer while held and, on
//! release, settles on the nearer end; ending on the other side reports a click, the same as
//! tapping. While dragged, the switch is drawn in the state of the side the handle is on. A drag
//! swallows the click GPUI delivers on that release, so it never toggles twice

mod style;

use std::rc::Rc;

use gpui::{
    App, ClickEvent, DispatchPhase, ElementId, IntoElement, MouseButton, MouseClickEvent, MouseDownEvent, MouseMoveEvent, MouseUpEvent,
    ParentElement, RenderOnce, Styled, Window, canvas, div, prelude::*, px,
};

use crate::core::motion::{TimedSpec, curve, settle};
use crate::core::theme::ActiveTheme;
use crate::core::tokens::{ColorRole, Corners, MotionKey, switch as sw};
use crate::shared::icon::{Icon, symbol};
use crate::shared::interaction::{ClickHandler, Indicator, Outline, Surface, child_id, interactive_indicator, outline_layer, use_state};
use crate::shared::tween::DualTrack;

pub use style::*;

/// Handle position from 0 (off) to 1 (on) and the drag in progress, if any
struct Handle {
    pos: DualTrack,
    drag: Option<Drag>,
    /// A drag just ended; the click GPUI sends for that release must not toggle again
    swallow_click: bool,
}

struct Drag {
    down: MouseDownEvent,
    /// Handle position when the press started
    from: f32,
    at: f32,
    moved: bool,
}

/// Handle position for a pointer `dx` dp from where a drag started at `from`, on a `travel` dp track
pub fn drag_position(from: f32, dx: f32, travel: f32) -> f32 {
    (from + dx / travel).clamp(0.0, 1.0)
}

/// Whether a drag released at `at` lands on the other side from `selected`
pub fn drag_toggles(selected: bool, at: f32) -> bool {
    (at >= 0.5) != selected
}

#[derive(IntoElement)]
pub struct Switch {
    id: ElementId,
    accessible_label: Option<gpui::SharedString>,
    selected: bool,
    icons: bool,
    disabled: bool,
    on_click: Option<ClickHandler>,
}

impl Switch {
    pub fn new(id: impl Into<ElementId>, selected: bool) -> Self {
        Self { id: id.into(), accessible_label: None, selected, icons: false, disabled: false, on_click: None }
    }

    /// Show a check icon when selected and a close icon when not
    pub fn icons(mut self, icons: bool) -> Self {
        self.icons = icons;
        self
    }

    /// Name announced by assistive technology for this control
    pub fn accessible_label(mut self, label: impl Into<gpui::SharedString>) -> Self {
        self.accessible_label = Some(label.into());
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn on_click(mut self, f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_click = Some(Rc::new(f));
        self
    }
}

impl RenderOnce for Switch {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let handle_id = child_id(&self.id, "handle");
        let on = self.selected;
        let handle = window.use_keyed_state(child_id(&self.id, "drag"), cx, |_, _| Handle {
            pos: DualTrack::at(if on { 1.0 } else { 0.0 }),
            drag: None,
            swallow_click: false,
        });
        if self.disabled {
            handle.update(cx, |h, _| {
                h.drag = None;
                h.swallow_click = false;
            });
        }
        // Held while dragging even after the pointer leaves the handle's hit area
        let (hovered, focused, state_pressed) = {
            let st = use_state(&handle_id, window, cx);
            let st = st.read(cx);
            (st.hovered(), crate::shared::interaction::shows_focus(&st.focus, window), st.pressed())
        };
        let pressed = !self.disabled && (state_pressed || handle.read(cx).drag.is_some());
        let hovered = !self.disabled && hovered;
        let focused = !self.disabled && focused;
        // While dragged, colors, handle size and icon show the side the handle is on
        let shown = match &handle.read(cx).drag {
            Some(d) if d.moved && !self.disabled => d.at >= 0.5,
            _ => on,
        };
        let theme = cx.theme();
        let style = theme.style;
        let c = |r: ColorRole| theme.color(r);
        let (track, outline, handle_color, icon) = match (self.disabled, shown) {
            (true, true) => (
                c(sw::DISABLED_SELECTED_TRACK_COLOR).opacity(sw::DISABLED_TRACK_OPACITY),
                None,
                c(sw::DISABLED_SELECTED_HANDLE_COLOR).opacity(sw::DISABLED_SELECTED_HANDLE_OPACITY),
                c(sw::DISABLED_SELECTED_ICON_COLOR).opacity(sw::DISABLED_SELECTED_ICON_OPACITY),
            ),
            (true, false) => (
                c(sw::DISABLED_UNSELECTED_TRACK_COLOR).opacity(sw::DISABLED_TRACK_OPACITY),
                Some(c(sw::DISABLED_UNSELECTED_TRACK_OUTLINE_COLOR).opacity(sw::DISABLED_TRACK_OPACITY)),
                c(sw::DISABLED_UNSELECTED_HANDLE_COLOR).opacity(sw::DISABLED_UNSELECTED_HANDLE_OPACITY),
                c(sw::DISABLED_UNSELECTED_ICON_COLOR).opacity(sw::DISABLED_UNSELECTED_ICON_OPACITY),
            ),
            (false, true) => (
                c(sw::SELECTED_TRACK_COLOR),
                None,
                c(if pressed {
                    sw::SELECTED_PRESSED_HANDLE_COLOR
                } else if hovered {
                    sw::SELECTED_HOVER_HANDLE_COLOR
                } else if focused {
                    sw::SELECTED_FOCUS_HANDLE_COLOR
                } else {
                    sw::SELECTED_HANDLE_COLOR
                }),
                c(if pressed {
                    sw::SELECTED_PRESSED_ICON_COLOR
                } else if hovered {
                    sw::SELECTED_HOVER_ICON_COLOR
                } else if focused {
                    sw::SELECTED_FOCUS_ICON_COLOR
                } else {
                    sw::SELECTED_ICON_COLOR
                }),
            ),
            (false, false) => (
                c(sw::UNSELECTED_TRACK_COLOR),
                Some(c(sw::UNSELECTED_TRACK_OUTLINE_COLOR)),
                c(if pressed {
                    sw::UNSELECTED_PRESSED_HANDLE_COLOR
                } else if hovered {
                    sw::UNSELECTED_HOVER_HANDLE_COLOR
                } else if focused {
                    sw::UNSELECTED_FOCUS_HANDLE_COLOR
                } else {
                    sw::UNSELECTED_HANDLE_COLOR
                }),
                c(if pressed {
                    sw::UNSELECTED_PRESSED_ICON_COLOR
                } else if hovered {
                    sw::UNSELECTED_HOVER_ICON_COLOR
                } else if focused {
                    sw::UNSELECTED_FOCUS_ICON_COLOR
                } else {
                    sw::UNSELECTED_ICON_COLOR
                }),
            ),
        };
        let layer = if shown { c(sw::SELECTED_TRACK_COLOR) } else { c(ColorRole::OnSurface) };
        let ring = c(ColorRole::Secondary);
        let (tw, th) = (sw::TRACK_WIDTH, sw::TRACK_HEIGHT);
        let target = sw::STATE_LAYER_SIZE;
        let handle_size = if pressed {
            sw::PRESSED_HANDLE_WIDTH
        } else if shown {
            sw::SELECTED_HANDLE_WIDTH
        } else if self.icons {
            sw::HANDLE_WIDTH
        } else {
            sw::UNSELECTED_HANDLE_WIDTH
        };
        let size_state = window.use_keyed_state(child_id(&self.id, "size"), cx, |_, _| DualTrack::at(handle_size));
        let size_spec = TimedSpec::asymmetric(TOGGLE_MS, TOGGLE_MS, curve::EASE_OUT, curve::EASE_IN);
        if size_state.update(cx, |s, cx| s.advance(style, handle_size, MotionKey::FastSpatial, settle::PIXELS, size_spec, cx)) {
            window.request_animation_frame();
        }
        let knob_size = size_state.read(cx).value().max(0.0);
        let handle_icon =
            self.icons.then(|| Icon::new(if shown { symbol::CHECK } else { symbol::CLOSE }).size(sw::SELECTED_ICON_SIZE).color(icon));
        let knob = div().flex().items_center().justify_center().size(px(knob_size)).rounded_full().bg(handle_color).children(handle_icon);

        // The handle's 40 dp hit area travels between the track ends
        let hit = div().flex().items_center().justify_center().size(px(target)).child(knob);
        let surface = Surface {
            style,
            layer,
            corners: Corners::FULL,
            pressed: None,
            height: target,
            disabled: self.disabled,
            focus_ring: Some(ring),
            elevation: None,
            outline: None,
        };
        // The outline is painted, not a layout border, so it never shifts the handle's origin
        let inset = (th - target) / 2.0;
        let travel = tw - th;
        // Flutter `switch.dart`: M3 uses Curves.easeOutBack / flipped on 200 ms toggle
        let pos_spec = TimedSpec::symmetric(TOGGLE_MS, curve::EASE_OUT_BACK);
        let (pos, moving, held) = handle.update(cx, |h, cx| match &h.drag {
            Some(d) if d.moved => {
                h.pos.snap(d.at);
                (d.at, false, true)
            }
            d => {
                let held = d.is_some();
                let moving = h.pos.advance(style, if on { 1.0 } else { 0.0 }, MotionKey::DefaultSpatial, settle::PROGRESS, pos_spec, cx);
                (h.pos.value(), moving, held)
            }
        });
        if moving {
            window.request_animation_frame();
        }
        let mut slider = div().absolute().top(px(inset)).left(px(inset + travel * pos)).child(hit);
        if held {
            slider = slider.child(drag_listener(handle.clone(), travel, on, self.on_click.clone()));
        }

        let mut track_el = div().id(self.id).relative().flex_none().w(px(tw)).h(px(th)).rounded_full().bg(track);
        if let Some(o) = outline {
            track_el = track_el.child(outline_layer(Corners::FULL, Outline::new(o, sw::TRACK_OUTLINE_WIDTH)));
        }
        let mut track_el = track_el.child(slider).role(gpui::Role::Switch).aria_toggled(if self.selected {
            gpui::Toggled::True
        } else {
            gpui::Toggled::False
        });
        if let Some(label) = self.accessible_label {
            track_el = track_el.aria_label(label);
        }
        if !self.disabled {
            let start = handle.clone();
            track_el = track_el.cursor_pointer().capture_any_mouse_down(move |e, _, cx| {
                if e.button != MouseButton::Left {
                    return;
                }
                start.update(cx, |h, cx| {
                    let from = h.pos.value().clamp(0.0, 1.0);
                    h.drag = Some(Drag { down: e.clone(), from, at: from, moved: false });
                    h.swallow_click = false;
                    cx.notify();
                });
            });
            let f = self.on_click;
            track_el = track_el.on_click(move |e, w, cx| {
                cx.stop_propagation();
                if !take_swallow(&handle, cx)
                    && let Some(f) = &f
                {
                    f(e, w, cx);
                }
            });
        }
        let region = Indicator { width: Some(target), height: target, top: inset, left: Some(inset + travel * pos) };
        // The entire switch is the input target; feedback follows the thumb
        let track = interactive_indicator(track_el, handle_id, surface, region, window, cx);
        div().child(track)
    }
}

fn take_swallow(handle: &gpui::Entity<Handle>, cx: &mut App) -> bool {
    handle.update(cx, |h, _| std::mem::take(&mut h.swallow_click))
}

/// Window-wide pointer listeners while the handle is held, so the drag continues outside it
fn drag_listener(handle: gpui::Entity<Handle>, travel: f32, selected: bool, on_click: Option<ClickHandler>) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |_, _, window, _| {
            let mv = handle.clone();
            window.on_mouse_event(move |e: &MouseMoveEvent, phase, _, cx| {
                if phase != DispatchPhase::Bubble {
                    return;
                }
                mv.update(cx, |h, cx| {
                    if let Some(d) = h.drag.as_mut() {
                        let dx = f32::from(e.position.x - d.down.position.x);
                        d.moved |= dx.abs() > DRAG_SLOP;
                        if d.moved {
                            d.at = drag_position(d.from, dx, travel);
                            cx.notify();
                        }
                    }
                })
            });
            let up = handle.clone();
            let on_click = on_click.clone();
            window.on_mouse_event(move |e: &MouseUpEvent, phase, window, cx| {
                if phase != DispatchPhase::Capture || e.button != MouseButton::Left {
                    return;
                }
                let Some(d) = up.update(cx, |h, cx| {
                    let d = h.drag.take()?;
                    cx.notify();
                    // The handle keeps going from where it was let go
                    if d.moved {
                        h.pos.snap(d.at);
                        h.swallow_click = true;
                    }
                    Some(d)
                }) else {
                    return;
                };
                if d.moved
                    && drag_toggles(selected, d.at)
                    && let Some(f) = &on_click
                {
                    f(&ClickEvent::Mouse(MouseClickEvent { down: d.down, up: e.clone() }), window, cx);
                }
            });
        },
    )
    .absolute()
    .size_0()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drag_follows_pointer_and_toggles_past_the_middle() {
        let travel = sw::TRACK_WIDTH - sw::TRACK_HEIGHT;
        assert_eq!(drag_position(0.0, travel / 2.0, travel), 0.5);
        assert_eq!(drag_position(0.0, -10.0, travel), 0.0);
        assert_eq!(drag_position(1.0, 100.0, travel), 1.0);
        assert!(drag_toggles(false, 0.6));
        assert!(!drag_toggles(false, 0.4));
        assert!(drag_toggles(true, 0.4));
        assert!(!drag_toggles(true, 0.9));
    }
}
