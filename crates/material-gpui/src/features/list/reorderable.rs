//! Reorderable list consuming official `reorder_list` tokens (Flutter `ReorderableListView` parity)
//!
//! Spec: <https://m3.material.io/components/lists/specs>
//! Flutter reference: <https://github.com/flutter/flutter/blob/3.50.3/packages/flutter/lib/src/material/reorderable_list.dart>

use std::cell::RefCell;
use std::rc::Rc;

use gpui::{
    AnyElement, App, ClickEvent, DispatchPhase, ElementId, InteractiveElement, IntoElement, KeyDownEvent, MouseButton, MouseMoveEvent,
    MouseUpEvent, ParentElement, RenderOnce, SharedString, StatefulInteractiveElement, Styled, Window, canvas, div, px,
};

use super::style::*;
use super::{Leading, Trailing};
use crate::core::color::mix;
use crate::core::motion::{TimedSpec, curve, settle};
use crate::core::theme::ActiveTheme;
use crate::core::tokens::{ColorRole, MotionKey, list as tk};
use crate::shared::elevation::shadows;
use crate::shared::geometry::lerp_corners;
use crate::shared::icon::{Icon, IconName};
use crate::shared::interaction::{ClickHandler, Outline, Surface, child_id, interactive, outline_layer, round};
use crate::shared::text::Typeset;
use crate::shared::tween::DualTrack;

/// Callback invoked when an item is moved from `from_index` to `to_index`
pub type ReorderHandler = Rc<dyn Fn(usize, usize, &mut Window, &mut App)>;

/// One item inside a [`ReorderableList`]
pub struct ReorderableItem {
    id: ElementId,
    headline: SharedString,
    supporting: Option<SharedString>,
    leading: Option<Leading>,
    trailing: Option<Trailing>,
    selected: bool,
    container: Option<ColorRole>,
    on_click: Option<ClickHandler>,
}

impl ReorderableItem {
    pub fn new(id: impl Into<ElementId>, headline: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            headline: headline.into(),
            supporting: None,
            leading: None,
            trailing: None,
            selected: false,
            container: None,
            on_click: None,
        }
    }

    pub fn supporting(mut self, text: impl Into<SharedString>) -> Self {
        self.supporting = Some(text.into());
        self
    }

    pub fn leading(mut self, leading: Leading) -> Self {
        self.leading = Some(leading);
        self
    }

    pub fn leading_icon(self, icon: impl Into<IconName>) -> Self {
        self.leading(Leading::Icon(icon.into()))
    }

    pub fn trailing(mut self, trailing: Trailing) -> Self {
        self.trailing = Some(trailing);
        self
    }

    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    /// Container role for unselected items; selection and lifted drag keep their own tokens
    pub fn container_color(mut self, role: ColorRole) -> Self {
        self.container = Some(role);
        self
    }

    pub fn on_click(mut self, f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_click = Some(Rc::new(f));
        self
    }
}

struct DragState {
    dragging: Option<usize>,
    target: Option<usize>,
    start_y: f32,
    offset_y: f32,
    active: bool,
    /// Post-release index currently gliding from its release Y into its destination slot
    dropping: Option<usize>,
    /// Animated Y offset of the dropping item (`release_y - target_slot_y` -> `0.0`)
    drop_y: DualTrack,
    /// Measured `(top_relative_to_list, height)` per item index from last prepaint
    measured: Rc<RefCell<Vec<(f32, f32)>>>,
    /// Snapshot of item `(top, height)` taken when drag starts so slot math never jitters mid-drag
    origin_slots: Vec<(f32, f32)>,
    /// Last visual slot index per item, used to trigger smooth sibling slide offsets on swap
    last_visual: Vec<usize>,
    /// Animated Y displacement per item so displaced neighbors glide smoothly into place
    slide_y: Vec<DualTrack>,
    /// Animated 0..1 lift progress for the dragged/dropping item (color, corners, elevation)
    lift: DualTrack,
}

impl Default for DragState {
    fn default() -> Self {
        Self {
            dragging: None,
            target: None,
            start_y: 0.0,
            offset_y: 0.0,
            active: false,
            dropping: None,
            drop_y: DualTrack::at(0.0),
            measured: Rc::new(RefCell::new(Vec::new())),
            origin_slots: Vec::new(),
            last_visual: Vec::new(),
            slide_y: Vec::new(),
            lift: DualTrack::at(0.0),
        }
    }
}

/// Compute target slot from dragged item center Y against measured resting slot midpoints
pub fn target_from_slots(from: usize, offset_y: f32, slots: &[(f32, f32)], count: usize) -> usize {
    if count <= 1 {
        return from;
    }
    let Some(&(orig_top, orig_h)) = slots.get(from) else {
        return from;
    };
    let center = orig_top + orig_h / 2.0 + offset_y;
    let mut best = from;
    let mut best_dist = f32::INFINITY;
    for (i, &(top, h)) in slots.iter().take(count).enumerate() {
        let dist = (center - (top + h / 2.0)).abs();
        if dist < best_dist {
            best_dist = dist;
            best = i;
        }
    }
    best
}

/// A vertically reorderable list supporting pointer drag handles, smooth sibling slide animation,
/// and `Alt+Up`/`Alt+Down` keyboard reordering
#[derive(IntoElement)]
pub struct ReorderableList {
    id: ElementId,
    items: Vec<ReorderableItem>,
    segmented: Option<bool>,
    on_reorder: Option<ReorderHandler>,
}

impl ReorderableList {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self { id: id.into(), items: Vec::new(), segmented: None, on_reorder: None }
    }

    pub fn item(mut self, item: ReorderableItem) -> Self {
        self.items.push(item);
        self
    }

    pub fn items(mut self, items: impl IntoIterator<Item = ReorderableItem>) -> Self {
        self.items.extend(items);
        self
    }

    pub fn segmented(mut self, segmented: bool) -> Self {
        self.segmented = Some(segmented);
        self
    }

    pub fn on_reorder(mut self, f: impl Fn(usize, usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_reorder = Some(Rc::new(f));
        self
    }
}

impl RenderOnce for ReorderableList {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme().clone();
        let style = theme.style;
        let typo = &theme.typography;
        let segmented = self.segmented.unwrap_or(style.is_expressive());
        let gap = if segmented { tk::SEGMENTED_GAP } else { 0.0 };
        let rc = reorder_colors(&theme);
        let n = self.items.len();
        let drag = window.use_keyed_state(child_id(&self.id, "drag"), cx, |_, _| DragState::default());

        // Preview order while dragging so displaced siblings move live
        let (dragging_idx, target_idx, offset_y, is_active, origin_slots, measured_ref) = {
            let d = drag.read(cx);
            (d.dragging, d.target, d.offset_y, d.active, d.origin_slots.clone(), d.measured.clone())
        };
        let mut order: Vec<usize> = (0..n).collect();
        if is_active
            && let (Some(from), Some(to)) = (dragging_idx, target_idx)
            && from < n
            && to < n
            && from != to
        {
            let moved = order.remove(from);
            order.insert(to, moved);
        }

        // Advance smooth sibling slide tracks, drop settle offset, and lift transition
        let slide_spec = TimedSpec::symmetric(REORDER_SLIDE_MS, curve::EASE_IN_OUT);
        let lift_spec = TimedSpec::symmetric(REORDER_LIFT_MS, curve::FAST_OUT_SLOW_IN);
        let drop_spec = TimedSpec::symmetric(REORDER_SLIDE_MS, curve::EASE_OUT);
        let (slide_offsets, lift_t, drop_offset, dropping_idx, moving) = drag.update(cx, |d, cx| {
            if d.slide_y.len() != n {
                d.slide_y = vec![DualTrack::at(0.0); n];
                d.last_visual = (0..n).collect();
            }
            // Detect slot changes for non-dragged items and inject smooth offset from old slot to new slot
            let mut cur_visual = vec![0usize; n];
            for (vpos, &orig) in order.iter().enumerate() {
                cur_visual[orig] = vpos;
            }
            if d.active {
                for orig in 0..n {
                    if Some(orig) == d.dragging {
                        d.slide_y[orig].snap(0.0);
                        d.last_visual[orig] = cur_visual[orig];
                        continue;
                    }
                    let prev_v = d.last_visual[orig];
                    let next_v = cur_visual[orig];
                    if prev_v != next_v {
                        let old_y = d.origin_slots.get(prev_v).map_or(prev_v as f32 * 64.0, |s| s.0);
                        let new_y = d.origin_slots.get(next_v).map_or(next_v as f32 * 64.0, |s| s.0);
                        let cur_off = d.slide_y[orig].value();
                        d.slide_y[orig].snap(cur_off + (old_y - new_y));
                        d.last_visual[orig] = next_v;
                    }
                }
            } else {
                for (orig, slot) in d.last_visual.iter_mut().enumerate().take(n) {
                    *slot = orig;
                }
            }
            let mut moving = false;
            let mut offsets = Vec::with_capacity(n);
            for track in d.slide_y.iter_mut().take(n) {
                moving |= track.advance(style, 0.0, MotionKey::FastSpatial, settle::PIXELS, slide_spec, cx);
                offsets.push(track.value());
            }
            let lift_target = if d.active { 1.0 } else { 0.0 };
            let lift_moving = d.lift.advance(style, lift_target, MotionKey::FastEffects, settle::PROGRESS, lift_spec, cx);
            let drop_moving = if d.dropping.is_some() {
                d.drop_y.advance(style, 0.0, MotionKey::FastEffects, settle::PIXELS, drop_spec, cx)
            } else {
                false
            };
            moving |= lift_moving | drop_moving;
            if d.dropping.is_some() && !drop_moving && !lift_moving {
                d.dropping = None;
                d.drop_y.snap(0.0);
            }
            (offsets, d.lift.value().clamp(0.0, 1.0), d.drop_y.value(), d.dropping, moving)
        });
        if moving {
            window.request_animation_frame();
        }
        let in_motion = is_active || dropping_idx.is_some();

        // Capture list top so each row probe records its exact relative Y & height
        let list_top = Rc::new(std::cell::Cell::new(0.0f32));
        measured_ref.borrow_mut().resize(n, (0.0, 0.0));

        let mut col = div().id(self.id.clone()).relative().role(gpui::Role::List).flex().flex_col().w_full();
        if segmented {
            col = col.gap(px(gap));
        }
        if !in_motion {
            let lt = list_top.clone();
            col = col.child(canvas(move |b, _, _| lt.set(f32::from(b.origin.y)), |_, _, _, _| {}).absolute().top_0().left_0().size_0());
        }

        let mut items: Vec<Option<ReorderableItem>> = self.items.into_iter().map(Some).collect();
        let mut floating_row: Option<(f32, AnyElement)> = None;
        for (visual_pos, orig_idx) in order.into_iter().enumerate() {
            let item = items[orig_idx].take().expect("unique index");
            let lifted = is_active && dragging_idx == Some(orig_idx);
            let dropping = !is_active && dropping_idx == Some(orig_idx);
            let floating = lifted || dropping;
            let lines = if item.supporting.is_some() { 2 } else { 1 };
            let min_h = item_height(lines);
            let mut ic = item_colors(&theme, item.selected, false, segmented);
            if !item.selected
                && let Some(role) = item.container
            {
                ic.container = theme.color(role);
            }
            let rest_corners = if segmented {
                segment_corners(visual_pos, n, tk::ITEM_CONTAINER_EXPRESSIVE_SHAPE.corners().top_start)
            } else {
                tk::ITEM_CONTAINER_SHAPE.corners()
            };
            let (bg, fg_head, fg_sub, fg_lead, fg_trail, fg_trail_text, corners, elev) = if floating {
                (
                    mix(ic.container, rc.lifted_container, lift_t),
                    mix(ic.headline, rc.label, lift_t),
                    mix(ic.supporting, rc.supporting, lift_t),
                    mix(ic.leading, rc.leading, lift_t),
                    mix(ic.trailing, rc.trailing, lift_t),
                    mix(ic.trailing_text, rc.trailing_text, lift_t),
                    lerp_corners(rest_corners, rc.lifted_shape.corners(), lift_t),
                    REORDER_LIFT_ELEVATION * lift_t,
                )
            } else {
                (ic.container, ic.headline, ic.supporting, ic.leading, ic.trailing, ic.trailing_text, rest_corners, 0.0)
            };

            let mut text = div()
                .flex()
                .flex_col()
                .flex_1()
                .min_w_0()
                .child(div().text_color(fg_head).typeset(tk::ITEM_LABEL_TEXT_FONT, typo).truncate().child(item.headline.clone()));
            if let Some(s) = item.supporting {
                text = text.child(div().text_color(fg_sub).typeset(tk::ITEM_SUPPORTING_TEXT_FONT, typo).truncate().child(s));
            }

            let drag_start = drag.clone();
            let handle_id = child_id(&item.id, "handle");
            let mut handle = div()
                .id(handle_id)
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .size(px(REORDER_HANDLE_TARGET))
                .rounded_full()
                .child(Icon::new("drag_indicator").size(REORDER_HANDLE_SIZE).color(fg_trail))
                .on_mouse_down(MouseButton::Left, move |e, window, cx| {
                    let y = f32::from(e.position.y);
                    drag_start.update(cx, |d, cx| {
                        d.dragging = Some(orig_idx);
                        d.target = Some(orig_idx);
                        d.start_y = y;
                        d.offset_y = 0.0;
                        d.active = false;
                        d.dropping = None;
                        d.drop_y.snap(0.0);
                        let snap = d.measured.borrow().clone();
                        d.origin_slots = if snap.len() == n && snap.iter().all(|s| s.1 > 1.0) {
                            snap
                        } else {
                            let step = min_h + gap;
                            (0..n).map(|i| (i as f32 * step, min_h)).collect()
                        };
                        d.last_visual = (0..n).collect();
                        d.slide_y = vec![DualTrack::at(0.0); n];
                        d.lift.snap(0.0);
                        cx.notify();
                    });
                    window.refresh();
                    cx.stop_propagation();
                });
            handle = if lifted { handle.cursor_grabbing() } else { handle.cursor_grab() };

            let mut row = div()
                .id(item.id.clone())
                .role(gpui::Role::ListItem)
                .aria_label(item.headline)
                .aria_selected(item.selected)
                .flex()
                .items_center()
                .w_full()
                .min_h(px(min_h))
                .gap(px(tk::ITEM_BETWEEN_SPACE))
                .pl(px(tk::ITEM_LEADING_SPACE))
                .pr(px(tk::ITEM_TRAILING_SPACE))
                .pt(px(tk::ITEM_TOP_SPACE))
                .pb(px(tk::ITEM_BOTTOM_SPACE))
                .bg(bg);
            if elev > 0.05 {
                row = row.shadow(shadows(elev, theme.colors.shadow));
            }
            if let Some(leading) = item.leading {
                let icon_size = if style.is_expressive() { tk::ITEM_LEADING_ICON_EXPRESSIVE_SIZE } else { tk::ITEM_LEADING_ICON_SIZE };
                let lead_el = match leading {
                    Leading::Icon(i) => Icon::new(i).size(icon_size).color(fg_lead).into_any_element(),
                    Leading::Avatar(a) => div()
                        .flex()
                        .flex_none()
                        .items_center()
                        .justify_center()
                        .size(px(tk::ITEM_LEADING_AVATAR_SIZE))
                        .rounded_full()
                        .bg(theme.color(tk::ITEM_LEADING_AVATAR_COLOR))
                        .text_color(theme.color(tk::ITEM_LEADING_AVATAR_LABEL_COLOR))
                        .typeset(tk::ITEM_LEADING_AVATAR_LABEL_FONT, typo)
                        .child(a)
                        .into_any_element(),
                    Leading::Element(e) => div().flex_none().child(e).into_any_element(),
                };
                row = row.child(lead_el);
            }
            row = row.child(text);
            if let Some(trailing) = item.trailing {
                let trailing_size =
                    if style.is_expressive() { tk::ITEM_TRAILING_ICON_EXPRESSIVE_SIZE } else { tk::ITEM_TRAILING_ICON_SIZE };
                row = row.child(match trailing {
                    Trailing::Icon(i) => Icon::new(i).size(trailing_size).color(fg_trail).into_any_element(),
                    Trailing::Text(s) => div()
                        .flex_none()
                        .text_color(fg_trail_text)
                        .typeset(tk::ITEM_TRAILING_SUPPORTING_TEXT_FONT, typo)
                        .child(s)
                        .into_any_element(),
                    Trailing::Element(e) => div().flex_none().child(e).into_any_element(),
                });
            }
            row = row.child(handle);
            if let Some(cb) = self.on_reorder.clone() {
                row = row.on_key_down(move |e: &KeyDownEvent, w, cx| {
                    if !e.keystroke.modifiers.alt {
                        return;
                    }
                    let next = match e.keystroke.key.as_str() {
                        "up" if orig_idx > 0 => Some(orig_idx - 1),
                        "down" if orig_idx + 1 < n => Some(orig_idx + 1),
                        _ => None,
                    };
                    if let Some(to) = next {
                        cb(orig_idx, to, w, cx);
                        cx.stop_propagation();
                    }
                });
            }

            let row_el: AnyElement = if !floating && !in_motion {
                let has_click = item.on_click.is_some();
                if let Some(f) = item.on_click {
                    row = row.cursor_pointer().on_click(move |e, w, cx| f(e, w, cx));
                }
                if has_click || self.on_reorder.is_some() {
                    let surface = Surface {
                        style,
                        layer: fg_head,
                        corners,
                        pressed: None,
                        height: min_h,
                        disabled: false,
                        focus_ring: Some(theme.color(tk::FOCUS_INDICATOR_COLOR)),
                        elevation: None,
                        outline: None,
                    };
                    interactive(row, item.id, surface, window, cx)
                } else {
                    round(row, corners).into_any_element()
                }
            } else {
                round(row, corners).into_any_element()
            };

            if floating {
                // Leave a drop-zone slot matching the exact measured row height, fading smoothly as the item lands
                let (slot_top, slot_h) = origin_slots.get(orig_idx).copied().unwrap_or((orig_idx as f32 * (min_h + gap), min_h));
                let max_top = origin_slots
                    .last()
                    .map_or((n.saturating_sub(1)) as f32 * (min_h + gap), |&(last_top, last_h)| (last_top + last_h - slot_h).max(0.0));
                let slot_alpha = if lifted { 1.0 } else { lift_t };
                let slot =
                    div().relative().w_full().h(px(slot_h)).bg(rc.drop_zone.opacity(rc.drop_zone.a * slot_alpha)).child(outline_layer(
                        rc.lifted_shape.corners(),
                        Outline::new(theme.color(ColorRole::OutlineVariant).opacity(slot_alpha), REORDER_DROP_OUTLINE_WIDTH),
                    ));
                col = col.child(round(slot, rc.lifted_shape.corners()));
                let float_top = if lifted { (slot_top + offset_y).clamp(0.0, max_top) } else { slot_top + drop_offset };
                floating_row = Some((float_top, row_el));
            } else {
                let slide = slide_offsets.get(orig_idx).copied().unwrap_or(0.0);
                let mut wrap = div().relative().w_full().child(row_el);
                if slide.abs() > 0.05 {
                    wrap = wrap.top(px(slide));
                }
                if !in_motion {
                    let m = measured_ref.clone();
                    let lt = list_top.clone();
                    wrap = wrap.child(
                        canvas(
                            move |b, _, _| {
                                if let Some(slot) = m.borrow_mut().get_mut(orig_idx) {
                                    *slot = (f32::from(b.origin.y) - lt.get(), f32::from(b.size.height));
                                }
                            },
                            |_, _, _, _| {},
                        )
                        .absolute()
                        .top_0()
                        .left_0()
                        .size_full(),
                    );
                }
                col = col.child(wrap);
            }
        }
        if let Some((float_top, el)) = floating_row {
            col = col.child(div().absolute().left_0().right_0().top(px(float_top)).child(el));
        }

        if dragging_idx.is_some() {
            let (mv, up, cb) = (drag.clone(), drag.clone(), self.on_reorder);
            let tracker_canvas: AnyElement = canvas(
                |_, _, _| {},
                move |_, _, window, _| {
                    let mv = mv.clone();
                    window.on_mouse_event(move |e: &MouseMoveEvent, phase, window, cx| {
                        if phase != DispatchPhase::Bubble {
                            return;
                        }
                        let y = f32::from(e.position.y);
                        let moved = mv.update(cx, |d, cx| {
                            if let Some(from) = d.dragging {
                                let dy = y - d.start_y;
                                if dy.abs() > REORDER_DRAG_SLOP {
                                    d.active = true;
                                }
                                if d.active {
                                    d.offset_y = dy;
                                    d.target = Some(target_from_slots(from, dy, &d.origin_slots, n));
                                    cx.notify();
                                    return true;
                                }
                            }
                            false
                        });
                        if moved {
                            window.refresh();
                        }
                    });
                    let (up, cb) = (up.clone(), cb.clone());
                    window.on_mouse_event(move |e: &MouseUpEvent, phase, window, cx| {
                        if phase != DispatchPhase::Capture || e.button != MouseButton::Left {
                            return;
                        }
                        let has_cb = cb.is_some();
                        let commit = up.update(cx, |d, cx| {
                            let from_to = if d.active { d.dragging.zip(d.target) } else { None };
                            if let Some((from, to)) = from_to {
                                let landing = if has_cb { to } else { from };
                                let (orig_top, slot_h) = d.origin_slots.get(from).copied().unwrap_or((0.0, 56.0));
                                let max_top = d.origin_slots.last().map_or(orig_top, |&(lt, lh)| (lt + lh - slot_h).max(0.0));
                                let release_y = (orig_top + d.offset_y).clamp(0.0, max_top);
                                let target_top = d.origin_slots.get(landing).map_or(orig_top, |s| s.0);
                                // Remap any still-sliding sibling offsets into the post-commit index order
                                if has_cb && from != to && d.slide_y.len() == n {
                                    let moved = d.slide_y.remove(from);
                                    d.slide_y.insert(to, moved);
                                    d.slide_y[to].snap(0.0);
                                }
                                d.dropping = Some(landing);
                                d.drop_y.snap(release_y - target_top);
                            } else {
                                d.dropping = None;
                                d.drop_y.snap(0.0);
                                d.lift.snap(0.0);
                            }
                            d.dragging = None;
                            d.target = None;
                            d.offset_y = 0.0;
                            d.active = false;
                            cx.notify();
                            from_to.filter(|(a, b)| a != b)
                        });
                        window.refresh();
                        if let (Some((from, to)), Some(f)) = (commit, &cb) {
                            f(from, to, window, cx);
                        }
                    });
                },
            )
            .absolute()
            .size_0()
            .into_any_element();
            col = col.child(tracker_canvas);
        }
        col
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn target_from_slots_handles_variable_row_heights() {
        let slots = [(0.0, 76.0), (78.0, 76.0), (156.0, 76.0), (234.0, 76.0)];
        assert_eq!(target_from_slots(0, 10.0, &slots, 4), 0);
        assert_eq!(target_from_slots(0, 78.0, &slots, 4), 1);
        assert_eq!(target_from_slots(0, 160.0, &slots, 4), 2);
        assert_eq!(target_from_slots(3, -160.0, &slots, 4), 1);
    }
}
