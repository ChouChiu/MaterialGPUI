//! Wheel and keyboard input, spring position, and focus while the target is offscreen

use std::{cell::Cell, rc::Rc};

use gpui::{App, ElementId, Entity, FocusHandle, KeyDownEvent, ScrollDelta, ScrollEvent, Window};

use crate::core::{
    motion::{TimedSpec, curve, settle},
    style::DesignStyle,
    tokens::MotionKey,
};
use crate::shared::interaction::{child_id, use_state};
use crate::shared::tween::DualTrack;

use super::{
    layout::Slot,
    style::{LINE, SCROLL_ANIM_MS},
};

pub(super) struct Scroll {
    position: DualTrack,
    target: f32,
    wheel_travel: f32,
    pending_focus: Option<usize>,
    pub focus: FocusHandle,
    pub measured: Rc<Cell<f32>>,
}

impl Scroll {
    pub fn for_carousel(id: &ElementId, window: &mut Window, cx: &mut App) -> Entity<Self> {
        window.use_keyed_state(child_id(id, "scroll"), cx, |_, cx| Self {
            position: DualTrack::at(0.0),
            target: 0.0,
            wheel_travel: 0.0,
            pending_focus: None,
            focus: cx.focus_handle(),
            measured: Rc::default(),
        })
    }

    pub fn advance(state: &Entity<Self>, style: DesignStyle, max: f32, window: &mut Window, cx: &mut App) -> (f32, bool) {
        let spec = TimedSpec::symmetric(SCROLL_ANIM_MS, curve::EASE_OUT);
        let (offset, moving) = state.update(cx, |s, cx| {
            s.target = s.target.clamp(0.0, max);
            let moving = s.position.advance(style, s.target, MotionKey::DefaultSpatial, settle::PROGRESS, spec, cx);
            (s.position.value(), moving)
        });
        if moving {
            window.request_animation_frame();
        }
        (offset, moving)
    }

    pub fn wheel(state: Entity<Self>, step: f32, max: f32, snaps: bool) -> impl Fn(&ScrollEvent, &mut Window, &mut App) + 'static {
        fn dominant(x: f32, y: f32) -> f32 {
            if x.abs() > y.abs() { x } else { y }
        }

        move |event, _, cx| {
            let is_pixels = matches!(event.delta, ScrollDelta::Pixels(_));
            let delta = match event.delta {
                ScrollDelta::Pixels(p) => dominant(f32::from(p.x), f32::from(p.y)),
                ScrollDelta::Lines(p) => dominant(p.x, p.y) * LINE,
            };
            if max == 0.0 || !delta.is_finite() || delta == 0.0 {
                return;
            }
            cx.stop_propagation();
            state.update(cx, |s, cx| {
                if snaps {
                    s.wheel_travel -= delta;
                    if s.wheel_travel.abs() >= step / 4.0 {
                        s.target = (s.target.round() + s.wheel_travel.signum()).clamp(0.0, max);
                        s.wheel_travel = 0.0;
                    }
                } else {
                    s.target = (s.target - delta / step).clamp(0.0, max);
                    // Trackpad pixel scrolls follow fingers immediately without restarting a slow curve every frame
                    if is_pixels {
                        s.position.snap(s.target);
                    }
                }
                cx.notify();
            });
        }
    }

    pub fn keyboard(state: Entity<Self>, index: usize, last: usize, max: f32) -> impl Fn(&KeyDownEvent, &mut Window, &mut App) + 'static {
        move |event, window, cx| {
            if event.keystroke.modifiers.modified() {
                return;
            }
            let next = match event.keystroke.key.as_str() {
                "left" => index.saturating_sub(1),
                "right" => (index + 1).min(last),
                "home" => 0,
                "end" => last,
                _ => return,
            };
            if next != index {
                // The current item may disappear before the destination gets built
                let focus = state.update(cx, |s, cx| {
                    s.target = (next as f32).min(max);
                    s.wheel_travel = 0.0;
                    s.pending_focus = Some(next);
                    cx.notify();
                    s.focus.clone()
                });
                window.focus(&focus, cx);
            }
            cx.stop_propagation();
        }
    }

    pub fn focus_target(state: &Entity<Self>, width: f32, moving: bool, window: &Window, cx: &App) -> Option<FocusTarget> {
        let s = state.read(cx);
        let index = s.pending_focus?;
        s.focus.is_focused(window).then_some(FocusTarget { index, width, moving })
    }
}

pub(super) struct FocusTarget {
    index: usize,
    width: f32,
    moving: bool,
}

impl FocusTarget {
    pub fn handoff(&self, slot: &Slot, id: &ElementId, state: &Entity<Scroll>, window: &mut Window, cx: &mut App) {
        if self.index == slot.index && (!self.moving || (slot.left >= 0.0 && slot.left + slot.width <= self.width)) {
            let focus = use_state(id, window, cx).read(cx).focus.clone();
            window.focus(&focus, cx);
            state.update(cx, |s, _| s.pending_focus = None);
        }
    }
}
