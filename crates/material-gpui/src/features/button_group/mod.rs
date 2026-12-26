//! Button groups: standard and connected
//!
//! Spec: <https://m3.material.io/components/button-groups/specs>
//!
//! Expressive only. A standard group spaces buttons 12 dp apart; a connected group joins them
//! 2 dp apart with small inner corners that tighten while pressed and round fully when selected.
//!
//! In a standard group a pressed button takes width from its neighbours, following Compose
//! `ButtonGroup`: it grows by 15% of its width (half from each side for a middle item), at most
//! a neighbour's trailing padding per side, on the fast spatial spring. A released button keeps
//! growing until the spring passes 0.75 so a quick tap still shows the hand-off. That hold is a
//! latch set by the press and cleared once, not a test on velocity: the expressive spring dips
//! below zero on its way back, and its rebound would otherwise read as a new press forever

mod style;

use std::cell::RefCell;
use std::rc::Rc;

use gpui::{
    App, ClickEvent, ElementId, FocusHandle, InteractiveElement, IntoElement, KeyDownEvent, MouseButton, ParentElement, RenderOnce,
    SharedString, StatefulInteractiveElement, Styled, Window, div, px,
};

use crate::core::motion::settle;
use crate::core::theme::ActiveTheme;
use crate::core::tokens::{Corners, MotionKey, connected_button_group_small as connected};
use crate::features::button::{Button, ButtonSize, ButtonVariant, metrics};
use crate::shared::icon::IconName;
use crate::shared::interaction::{ClickHandler, child_id};
use crate::shared::spring::{SteppedSpring, frame};

pub use style::*;

pub struct GroupItem {
    label: SharedString,
    icon: Option<IconName>,
    selected: Option<bool>,
    disabled: bool,
    on_click: Option<ClickHandler>,
}

impl GroupItem {
    pub fn new(label: impl Into<SharedString>) -> Self {
        Self { label: label.into(), icon: None, selected: None, disabled: false, on_click: None }
    }

    pub fn icon(mut self, icon: impl Into<IconName>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = Some(selected);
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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum GroupKind {
    Standard,
    Connected,
}

#[derive(IntoElement)]
pub struct ButtonGroup {
    id: ElementId,
    kind: GroupKind,
    variant: ButtonVariant,
    size: ButtonSize,
    items: Vec<GroupItem>,
}

impl ButtonGroup {
    pub fn standard(id: impl Into<ElementId>) -> Self {
        Self { id: id.into(), kind: GroupKind::Standard, variant: ButtonVariant::Tonal, size: ButtonSize::Small, items: Vec::new() }
    }

    /// Connected group of toggles, filled by default as in Compose `ToggleButton`
    pub fn connected(id: impl Into<ElementId>) -> Self {
        Self { id: id.into(), kind: GroupKind::Connected, variant: ButtonVariant::Filled, size: ButtonSize::Small, items: Vec::new() }
    }

    pub fn variant(mut self, variant: ButtonVariant) -> Self {
        self.variant = variant;
        self
    }

    pub fn size(mut self, size: ButtonSize) -> Self {
        self.size = size;
        self
    }

    pub fn item(mut self, item: GroupItem) -> Self {
        self.items.push(item);
        self
    }
}

/// Widths after item `i` with press progress `p[i]` takes width from its neighbours, `limit` being
/// how far one neighbour may shrink; mirrors the measure pass of Compose `ButtonGroup`
pub fn hand_off(natural: &[f32], progress: &[f32], limit: f32) -> Vec<f32> {
    let mut w = natural.to_vec();
    let n = w.len();
    if n < 2 {
        return w;
    }
    for i in 0..n {
        let p = progress[i];
        if p == 0.0 {
            continue;
        }
        let grown = if i > 0 && i + 1 < n {
            let g = p * (EXPANDED_RATIO * natural[i] / 2.0).min(limit);
            let (l, r) = (g.min(w[i - 1]), g.min(w[i + 1]));
            w[i - 1] -= l;
            w[i + 1] -= r;
            l + r
        } else {
            let j = if i == 0 { 1 } else { i - 1 };
            let g = (p * (EXPANDED_RATIO * natural[i]).min(limit)).min(w[j]);
            w[j] -= g;
            g
        };
        w[i] += grown;
    }
    w
}

/// Natural widths measured while nothing moves, which item is held, and the press springs
///
/// The group tracks presses itself: state keyed inside `Button` lives under GPUI's per-component
/// id scope and cannot be looked up from here
struct Motion {
    natural: Vec<f32>,
    pressed: Option<usize>,
    /// Items still growing after a release, until their spring passes [`RELEASE_AFTER`]
    holding: Vec<bool>,
    springs: Vec<SteppedSpring>,
}

impl Motion {
    /// Target of item `i`'s press spring, clearing its hold once it has grown far enough
    fn target(&mut self, i: usize) -> f32 {
        if self.pressed == Some(i) {
            return 1.0;
        }
        if self.holding[i] && self.springs[i].position() < RELEASE_AFTER {
            return 1.0;
        }
        self.holding[i] = false;
        0.0
    }
}

impl RenderOnce for ButtonGroup {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let gap = match self.kind {
            GroupKind::Standard => standard_gap(self.size),
            GroupKind::Connected => connected::BETWEEN_SPACE,
        };
        let (inner_corner, pressed_inner_corner) = connected_inner_corners(self.size);
        let n = self.items.len();
        let ids: Vec<ElementId> = (0..n).map(|i| child_id(&self.id, i.to_string())).collect();
        let handles: Rc<RefCell<Vec<Option<FocusHandle>>>> = Rc::new(RefCell::new(vec![None; n]));
        let (widths, motion) = if self.kind == GroupKind::Standard && n > 1 {
            let style = cx.theme().style;
            let limit = metrics(style, self.size).trailing;
            let frame = frame(style, MotionKey::FastSpatial, cx);
            let motion = window.use_keyed_state(child_id(&self.id, "motion"), cx, |_, _| Motion {
                natural: Vec::new(),
                pressed: None,
                holding: vec![false; n],
                springs: vec![SteppedSpring::default(); n],
            });
            let (progress, moving, natural) = motion.update(cx, |m, _| {
                m.springs.resize(n, SteppedSpring::default());
                m.holding.resize(n, false);
                let mut moving = false;
                for i in 0..n {
                    let target = m.target(i);
                    moving |= m.springs[i].advance(&frame, target, settle::PROGRESS);
                }
                (m.springs.iter().map(|s| s.position().max(0.0)).collect::<Vec<_>>(), moving, m.natural.clone())
            });
            if moving {
                window.request_animation_frame();
            }
            let active = progress.iter().any(|p| *p > 0.0);
            let widths = (active && natural.len() == n).then(|| hand_off(&natural, &progress, limit));
            (widths, Some((motion, !active)))
        } else {
            (None, None)
        };
        let group_id = self.id.clone();
        let buttons = self.items.into_iter().zip(ids).enumerate().map(|(i, (item, id))| {
            let disabled = item.disabled;
            let mut b = Button::new(id, item.label, self.variant).size(self.size).disabled(disabled).focus_sink(handles.clone(), i);
            if let Some(w) = widths.as_ref().map(|w| w[i]) {
                b = b.width(w);
            }
            if let Some(icon) = item.icon {
                b = b.icon(icon);
            }
            if let Some(sel) = item.selected {
                b = b.toggle(sel);
            }
            if let Some(f) = item.on_click {
                b = b.on_click(move |e, w, cx| f(e, w, cx));
            }
            if self.kind == GroupKind::Connected {
                // Selected items round fully (50% inner corners); others keep small inner corners
                let (rest, pressed) = if item.selected == Some(true) {
                    (Corners::FULL, connected_corners(i, n, pressed_inner_corner))
                } else {
                    (connected_corners(i, n, inner_corner), connected_corners(i, n, pressed_inner_corner))
                };
                b = b.corners(rest, Some(pressed));
            }
            let mut slot = div().id(child_id(&group_id, format!("slot-{i}"))).flex_none();
            if !disabled && n > 1 {
                let handles = handles.clone();
                slot = slot.on_key_down(move |e: &KeyDownEvent, w, cx| {
                    if e.keystroke.modifiers.modified() {
                        return;
                    }
                    let h = handles.borrow();
                    let target = match e.keystroke.key.as_str() {
                        "left" => (1..n).find_map(|d| h[(i + n - d) % n].clone()),
                        "right" => (1..n).find_map(|d| h[(i + d) % n].clone()),
                        "home" => h.iter().find_map(Clone::clone),
                        "end" => h.iter().rev().find_map(Clone::clone),
                        _ => return,
                    };
                    if let Some(target) = target {
                        w.focus(&target, cx);
                        cx.stop_propagation();
                    }
                });
            }
            if let Some((motion, _)) = motion.clone()
                && !disabled
            {
                let (down, up, out) = (motion.clone(), motion.clone(), motion);
                let release = |m: &mut Motion, cx: &mut gpui::Context<Motion>| {
                    if m.pressed.take().is_some() {
                        cx.notify();
                    }
                };
                slot = slot
                    .capture_any_mouse_down(move |event, window, cx| {
                        if event.button != MouseButton::Left {
                            return;
                        }
                        down.update(cx, |m, cx| {
                            m.pressed = Some(i);
                            if let Some(h) = m.holding.get_mut(i) {
                                *h = true;
                            }
                            cx.notify();
                        });
                        window.refresh();
                    })
                    .capture_any_mouse_up(move |event, _, cx| {
                        if event.button == MouseButton::Left {
                            up.update(cx, release);
                        }
                    })
                    .on_mouse_up_out(MouseButton::Left, move |_, _, cx| out.update(cx, release));
            }
            slot.child(b).into_any_element()
        });
        let mut row = div().flex().flex_none().items_center().gap(px(gap)).children(buttons);
        // Measure natural widths only at rest, so the hand-off always starts from them
        if let Some((motion, true)) = motion {
            row = row.on_children_prepainted(move |bounds, _, cx| {
                let w: Vec<f32> = bounds.iter().map(|b| f32::from(b.size.width)).collect();
                motion.update(cx, |m, _| m.natural = w);
            });
        }
        row.id(self.id).role(gpui::Role::Group)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn connected_corners_round_only_outer_sides() {
        let first = connected_corners(0, 3, 8.0);
        assert_eq!((first.top_start, first.top_end), (f32::INFINITY, 8.0));
        let mid = connected_corners(1, 3, 8.0);
        assert_eq!(mid, Corners::all(8.0));
        let single = connected_corners(0, 1, 8.0);
        assert_eq!(single, Corners::FULL);
    }

    #[test]
    fn per_size_standard_gap_and_connected_corners() {
        assert_eq!(standard_gap(ButtonSize::ExtraSmall), 18.0);
        assert_eq!(standard_gap(ButtonSize::Small), 12.0);
        assert_eq!(standard_gap(ButtonSize::Medium), 8.0);
        assert_eq!(standard_gap(ButtonSize::Large), 8.0);
        assert_eq!(standard_gap(ButtonSize::ExtraLarge), 8.0);

        assert_eq!(connected_inner_corners(ButtonSize::ExtraSmall), (4.0, 2.0));
        assert_eq!(connected_inner_corners(ButtonSize::Small), (8.0, 4.0));
        assert_eq!(connected_inner_corners(ButtonSize::Medium), (8.0, 4.0));
        assert_eq!(connected_inner_corners(ButtonSize::Large), (16.0, 8.0));
        assert_eq!(connected_inner_corners(ButtonSize::ExtraLarge), (20.0, 12.0));

        let item = GroupItem::new("Bold").disabled(true);
        assert!(item.disabled);
    }

    #[test]
    fn hand_off_moves_width_between_neighbours() {
        let natural = [100.0, 100.0, 100.0];
        // Middle item: 7.5 from each side, total width unchanged
        let w = hand_off(&natural, &[0.0, 1.0, 0.0], 16.0);
        assert_eq!(w, vec![92.5, 115.0, 92.5]);
        // Edge item takes the full 15% from its one neighbour, capped by the limit
        assert_eq!(hand_off(&natural, &[1.0, 0.0, 0.0], 16.0), vec![115.0, 85.0, 100.0]);
        assert_eq!(hand_off(&natural, &[0.0, 0.0, 1.0], 10.0), vec![100.0, 90.0, 110.0]);
        assert_eq!(hand_off(&natural, &[0.0, 0.0, 0.0], 10.0), natural.to_vec());
    }

    #[test]
    fn a_quick_tap_settles_instead_of_bouncing() {
        use std::time::{Duration, Instant};
        let config = crate::core::motion::spring(crate::core::style::DesignStyle::M3e, MotionKey::FastSpatial).config();
        let mut m = Motion { natural: Vec::new(), pressed: Some(0), holding: vec![true], springs: vec![SteppedSpring::default()] };
        let mut t = Instant::now();
        let target = m.target(0);
        m.springs[0].step(config, target, 0.002, t);
        // Released on the next frame, before the spring has grown
        m.pressed = None;
        let mut frames = 0;
        loop {
            t += Duration::from_millis(16);
            let target = m.target(0);
            if !m.springs[0].step(config, target, 0.002, t) {
                break;
            }
            frames += 1;
            assert!(frames < 200, "press spring never settled");
        }
        assert_eq!(m.springs[0].position(), 0.0);
        assert!(!m.holding[0]);
    }
}
