//! Scroll fields: expressive wheel and keyboard input for units, numbers and ordered choices
//!
//! Specs:
//! - <https://m3.material.io/components/scroll-fields/overview>
//! - <https://m3.material.io/components/scroll-fields/specs>
//! - <https://m3.material.io/components/scroll-fields/accessibility>
//!
//! Scroll fields provide two modes — `Scroll` (smooth mouse wheel, vertical drag with fling
//! inertia, clickable 48 dp adjacent targets and keyboard arrows/PageUp/PageDown/Home/End) and
//! `Input` (direct keyboard digit or prefix entry with Primary text, caret and outline) — sharing
//! the same 120 dp `SurfaceContainerLowest` rounded container across three recommended widths:
//! small (1–2 digits, 100 dp), medium (3 digits, 120 dp) and large (4 digits, 186 dp). Snapping
//! uses the dual-track motion system: a 220 ms ease-out curve in `Md3` and the default spatial
//! spring in `M3e`

mod style;

use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui::{
    App, ClickEvent, DispatchPhase, ElementId, FocusHandle, InteractiveElement, IntoElement, KeyDownEvent, MouseButton, MouseMoveEvent,
    MouseUpEvent, ParentElement, RenderOnce, ScrollDelta, ScrollEvent, SharedString, StatefulInteractiveElement, Styled, Task, Window,
    canvas, div, px,
};

use crate::core::color::mix;
use crate::core::motion::{TimedSpec, curve, settle};
use crate::core::theme::ActiveTheme;
use crate::core::tokens::{ColorRole, Corners, MotionKey, state_layer};
use crate::shared::icon::Icon;
use crate::shared::interaction::{
    FOCUS_RING_OFFSET, FOCUS_RING_THICKNESS, Outline, Surface, child_id, interactive, outline_layer, shows_focus,
};
use crate::shared::text::Typeset;
use crate::shared::tween::DualTrack;

pub use style::*;

/// Recommended width presets for 1–2, 3, or 4 digit values
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum ScrollFieldSize {
    #[default]
    Small,
    Medium,
    Large,
}

impl ScrollFieldSize {
    pub const ALL: [Self; 3] = [Self::Small, Self::Medium, Self::Large];
}

/// Interaction mode of a [`ScrollField`]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum ScrollFieldMode {
    #[default]
    Scroll,
    Input,
}

pub type ChangeHandler = Rc<dyn Fn(usize, &mut Window, &mut App)>;

/// Step index `current` by `delta` among `len` items, wrapping when `looping`
pub fn step_index(current: usize, delta: isize, len: usize, looping: bool) -> usize {
    if len == 0 {
        return 0;
    }
    if looping {
        (current as isize + delta).rem_euclid(len as isize) as usize
    } else {
        (current as isize + delta).clamp(0, len as isize - 1) as usize
    }
}

/// Map a continuous signed index into `0..len`
fn resolve_option(idx: isize, len: usize, looping: bool) -> Option<usize> {
    if len == 0 {
        return None;
    }
    if looping {
        Some(idx.rem_euclid(len as isize) as usize)
    } else if idx >= 0 && (idx as usize) < len {
        Some(idx as usize)
    } else {
        None
    }
}

/// Convert GPUI `ScrollDelta::Lines` (3.0 lines per detent on Linux) into discrete 1-item steps
fn accumulate_line_detents(accum: &mut f32, delta_lines: f32) -> isize {
    if delta_lines.signum() != 0.0 && *accum != 0.0 && delta_lines.signum() == accum.signum() {
        *accum = 0.0;
    }
    *accum -= delta_lines / LINES_PER_DETENT;
    let steps = accum.trunc() as isize;
    *accum -= steps as f32;
    steps
}

/// Apply soft rubber-band resistance outside `0..=(len - 1)` when non-looping
fn apply_bounds(raw: f32, len: usize, looping: bool) -> f32 {
    if looping || len <= 1 {
        return raw;
    }
    let max = (len - 1) as f32;
    if raw < 0.0 {
        raw * OVERSCROLL_RESISTANCE
    } else if raw > max {
        max + (raw - max) * OVERSCROLL_RESISTANCE
    } else {
        raw
    }
}

/// Match typed keyboard buffer against option labels (exact match first, then prefix match)
pub fn match_typed(options: &[SharedString], typed: &str) -> Option<usize> {
    let needle = typed.trim().to_lowercase();
    if needle.is_empty() {
        return None;
    }
    if let Some(i) = options.iter().position(|o| o.trim().to_lowercase() == needle) {
        return Some(i);
    }
    if let Ok(n) = needle.parse::<i64>()
        && let Some(i) = options.iter().position(|o| o.trim().parse::<i64>().ok() == Some(n))
    {
        return Some(i);
    }
    options.iter().position(|o| o.trim().to_lowercase().starts_with(&needle))
}

struct FieldState {
    focus: FocusHandle,
    visual_index: DualTrack,
    /// Continuous target while wheel-gliding; `None` means track `selected` directly
    glide_target: Option<f32>,
    /// Fractional wheel detent accumulator for high-resolution `Lines` events
    line_accum: f32,
    /// Delayed snap task fired after smooth pixel-wheel events pause
    wheel_snap: Option<Task<()>>,
    /// Last `selected` value observed from props, to detect external updates
    last_selected: usize,
    drag_start_y: Option<f32>,
    drag_start_index: f32,
    last_drag_sample: Option<(Instant, f32)>,
    drag_velocity: f32,
    dragging: bool,
    swallow_click: bool,
    hovered: bool,
    mode: ScrollFieldMode,
    typed: String,
}

#[derive(IntoElement)]
pub struct ScrollField {
    id: ElementId,
    options: Vec<SharedString>,
    selected: usize,
    size: ScrollFieldSize,
    mode: Option<ScrollFieldMode>,
    allow_mode_toggle: bool,
    looping: bool,
    fill: bool,
    disabled: bool,
    label: Option<SharedString>,
    accessible_label: Option<SharedString>,
    on_change: Option<ChangeHandler>,
}

impl ScrollField {
    pub fn new(id: impl Into<ElementId>, options: impl IntoIterator<Item = impl Into<SharedString>>, selected: usize) -> Self {
        let options: Vec<SharedString> = options.into_iter().map(Into::into).collect();
        let selected = if options.is_empty() { 0 } else { selected.min(options.len() - 1) };
        Self {
            id: id.into(),
            options,
            selected,
            size: ScrollFieldSize::default(),
            mode: None,
            allow_mode_toggle: true,
            looping: false,
            fill: false,
            disabled: false,
            label: None,
            accessible_label: None,
            on_change: None,
        }
    }

    /// Build a numeric scroll field for inclusive integer range `start..=end`, optionally zero-padded
    pub fn range(id: impl Into<ElementId>, start: i32, end: i32, pad: usize, selected_value: i32) -> Self {
        let (lo, hi) = if start <= end { (start, end) } else { (end, start) };
        let options: Vec<SharedString> =
            (lo..=hi).map(|v| if pad > 0 { format!("{v:0pad$}").into() } else { v.to_string().into() }).collect();
        let selected = (selected_value.clamp(lo, hi) - lo) as usize;
        Self::new(id, options, selected)
    }

    pub fn size(mut self, size: ScrollFieldSize) -> Self {
        self.size = size;
        self
    }

    /// Force a specific mode (`Scroll` or `Input`); when unset, the field manages toggling itself
    pub fn mode(mut self, mode: ScrollFieldMode) -> Self {
        self.mode = Some(mode);
        self
    }

    /// Show or hide the built-in scroll/keyboard mode switch button
    pub fn mode_toggle(mut self, show: bool) -> Self {
        self.allow_mode_toggle = show;
        self
    }

    /// Wrap around at the ends of the option list
    pub fn looping(mut self, looping: bool) -> Self {
        self.looping = looping;
        self
    }

    /// Stretch horizontally to fill the available container width
    pub fn fill(mut self, fill: bool) -> Self {
        self.fill = fill;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Supporting label shown below the field, such as `"Hours"` or `"Minutes"`
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Name announced by assistive technology
    pub fn accessible_label(mut self, label: impl Into<SharedString>) -> Self {
        self.accessible_label = Some(label.into());
        self
    }

    pub fn on_change(mut self, f: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(f));
        self
    }
}

impl RenderOnce for ScrollField {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let len = self.options.len();
        let selected = if len == 0 { 0 } else { self.selected.min(len - 1) };
        let initial_mode = self.mode.unwrap_or(ScrollFieldMode::Scroll);
        let state = window.use_keyed_state(child_id(&self.id, "state"), cx, |_, cx| FieldState {
            focus: cx.focus_handle().tab_stop(true),
            visual_index: DualTrack::at(selected as f32),
            glide_target: None,
            line_accum: 0.0,
            wheel_snap: None,
            last_selected: selected,
            drag_start_y: None,
            drag_start_index: selected as f32,
            last_drag_sample: None,
            drag_velocity: 0.0,
            dragging: false,
            swallow_click: false,
            hovered: false,
            mode: initial_mode,
            typed: String::new(),
        });
        let mode = self.mode.unwrap_or_else(|| state.read(cx).mode);
        let (focus, hovered) = {
            let s = state.read(cx);
            (s.focus.clone(), s.hovered)
        };
        if state.read(cx).focus.tab_stop == self.disabled {
            state.update(cx, |s, _| {
                s.focus = s.focus.clone().tab_stop(!self.disabled);
                if self.disabled {
                    s.drag_start_y = None;
                    s.dragging = false;
                    s.glide_target = None;
                    s.wheel_snap = None;
                    s.hovered = false;
                }
            });
        }
        let theme = cx.theme().clone();
        let style = theme.style;
        let focus_visible = !self.disabled && shows_focus(&focus, window);
        let col = colors(&theme, self.disabled);
        let ring = theme.color(ColorRole::Secondary);
        let container_bg = if hovered && !self.disabled {
            mix(col.container, theme.color(ColorRole::OnSurface), state_layer::HOVER_OPACITY)
        } else {
            col.container
        };

        let snap_spec = TimedSpec::symmetric(SNAP_MS, curve::EASE_OUT);
        let (visual, tracking_drag, moving) = state.update(cx, |s, cx| {
            // If `selected` changed from outside (keyboard, click, parent), align continuous state along shortest path
            if s.last_selected != selected {
                s.last_selected = selected;
                if !s.dragging && s.glide_target.is_none() && self.looping && len > 1 {
                    let cur = s.visual_index.value();
                    let target = selected as f32;
                    let diff = target - cur;
                    if diff > len as f32 / 2.0 {
                        s.visual_index.snap(cur + len as f32);
                    } else if diff < -(len as f32) / 2.0 {
                        s.visual_index.snap(cur - len as f32);
                    }
                }
            }
            if s.dragging {
                (s.visual_index.value(), true, false)
            } else {
                let target = s.glide_target.unwrap_or_else(|| {
                    if self.looping && len > 1 {
                        // Keep target in the same wrap period as visual_index so continuous multi-wrap scrolling never jumps
                        let cur = s.visual_index.value();
                        let n = len as f32;
                        let base = (cur / n).floor() * n + selected as f32;
                        let candidates = [base - n, base, base + n];
                        candidates.into_iter().min_by(|a, b| (a - cur).abs().total_cmp(&(b - cur).abs())).unwrap_or(selected as f32)
                    } else {
                        selected as f32
                    }
                });
                let moving = s.visual_index.advance(style, target, MotionKey::DefaultSpatial, settle::PROGRESS, snap_spec, cx);
                if !moving && s.wheel_snap.is_none() {
                    // Normalize wrapped coordinate once settled so floats never grow unbounded
                    if self.looping && len > 0 {
                        let norm = (s.visual_index.value().round() as isize).rem_euclid(len as isize) as f32;
                        s.visual_index.snap(norm);
                    }
                    s.glide_target = None;
                }
                (s.visual_index.value(), s.drag_start_y.is_some(), moving)
            }
        });
        if moving {
            window.request_animation_frame();
        }

        let current_text: SharedString = self.options.get(selected).cloned().unwrap_or_default();
        let a11y_name = self.accessible_label.clone().or_else(|| self.label.clone()).unwrap_or_else(|| "Scroll field".into());
        let width = min_width(self.size);
        let pad_x = side_padding(self.size);
        let options_rc: Rc<[SharedString]> = self.options.into();
        let looping = self.looping;

        let commit_step = {
            let on_change = self.on_change.clone();
            let st = state.clone();
            move |next: usize, window: &mut Window, cx: &mut App| {
                st.update(cx, |s, _| {
                    s.glide_target = None;
                    s.wheel_snap = None;
                });
                if next != selected
                    && let Some(f) = &on_change
                {
                    f(next, window, cx);
                }
            }
        };

        let corners = CONTAINER_SHAPE.corners();
        let active_style = ACTIVE_FONT.style();
        let inactive_style = INACTIVE_FONT.style();
        let center_y = CONTAINER_HEIGHT / 2.0;

        let body: gpui::AnyElement = match mode {
            ScrollFieldMode::Scroll => {
                let prev_idx = (len > 1 && (looping || selected > 0)).then(|| step_index(selected, -1, len, looping));
                let next_idx = (len > 1 && (looping || selected + 1 < len)).then(|| step_index(selected, 1, len, looping));

                // Render a continuous 5-item virtual window around `visual` inside fixed-height
                // centered slots so glyphs never jitter vertically during transitions
                let center_slot = visual.round() as isize;
                let mut strip = div().absolute().inset_0();
                for offset in -2..=2 {
                    let slot = center_slot + offset;
                    let Some(opt_idx) = resolve_option(slot, len, looping) else { continue };
                    let label = options_rc[opt_idx].clone();
                    let delta = slot as f32 - visual;
                    let d = delta.abs().min(1.0);
                    let font_size = (active_style.size + (inactive_style.size - active_style.size) * d).round();
                    let text_color = mix(col.active_text, col.inactive_text, d);
                    let top = center_y + delta * ITEM_STEP_HEIGHT - ITEM_STEP_HEIGHT / 2.0;
                    strip = strip.child(
                        div()
                            .absolute()
                            .left_0()
                            .right_0()
                            .top(px(top))
                            .h(px(ITEM_STEP_HEIGHT))
                            .px(px(pad_x))
                            .flex()
                            .items_center()
                            .justify_center()
                            .font_family(theme.typography.brand.clone())
                            .text_size(px(font_size))
                            .line_height(px(font_size))
                            .text_color(text_color)
                            .child(label),
                    );
                }

                let mut prev_hit = div().id(child_id(&self.id, "prev")).absolute().top_0().left_0().right_0().h(px(INACTIVE_TARGET_HEIGHT));
                if !self.disabled
                    && let Some(pi) = prev_idx
                {
                    let step = commit_step.clone();
                    let st = state.clone();
                    let f = focus.clone();
                    prev_hit = prev_hit.cursor_pointer().on_click(move |_, w, cx| {
                        cx.stop_propagation();
                        if st.update(cx, |s, _| std::mem::take(&mut s.swallow_click)) {
                            return;
                        }
                        w.focus(&f, cx);
                        step(pi, w, cx);
                    });
                }

                let mut next_hit =
                    div().id(child_id(&self.id, "next")).absolute().bottom_0().left_0().right_0().h(px(INACTIVE_TARGET_HEIGHT));
                if !self.disabled
                    && let Some(ni) = next_idx
                {
                    let step = commit_step.clone();
                    let st = state.clone();
                    let f = focus.clone();
                    next_hit = next_hit.cursor_pointer().on_click(move |_, w, cx| {
                        cx.stop_propagation();
                        if st.update(cx, |s, _| std::mem::take(&mut s.swallow_click)) {
                            return;
                        }
                        w.focus(&f, cx);
                        step(ni, w, cx);
                    });
                }

                let mut field = div()
                    .id(self.id.clone())
                    .role(gpui::Role::SpinButton)
                    .aria_label(a11y_name.clone())
                    .aria_value(current_text.clone())
                    .aria_orientation(gpui::Orientation::Vertical)
                    .relative()
                    .h(px(CONTAINER_HEIGHT))
                    .overflow_hidden()
                    .rounded(px(corners.top_start))
                    .bg(container_bg)
                    .child(strip)
                    .child(prev_hit)
                    .child(next_hit);
                field = if self.fill { field.w_full().min_w(px(width)) } else { field.w(px(width)) };

                if self.disabled {
                    field = crate::shared::interaction::a11y_disabled(field);
                } else {
                    let hover_st = state.clone();
                    let wheel_state = state.clone();
                    let wheel_change = self.on_change.clone();
                    let drag_start = state.clone();
                    let key_state = state.clone();
                    let key_opts = options_rc.clone();
                    let key_change = self.on_change.clone();
                    let f_down = focus.clone();
                    field = field
                        .track_focus(&focus)
                        .cursor_ns_resize()
                        .on_hover(move |h, _, cx| {
                            hover_st.update(cx, |s, cx| {
                                s.hovered = *h;
                                cx.notify();
                            });
                        })
                        .on_scroll(move |e: &ScrollEvent, w, cx| {
                            if len <= 1 {
                                return;
                            }
                            cx.stop_propagation();
                            match e.delta {
                                ScrollDelta::Lines(p) => {
                                    if !p.y.is_finite() || p.y == 0.0 {
                                        return;
                                    }
                                    // `gpui_platform_linux` scales 1 wheel detent by `SCROLL_LINES = 3.0`;
                                    // normalize and accumulate so 1 detent steps exactly 1 item
                                    let landed = wheel_state.update(cx, |s, cx| {
                                        s.wheel_snap = None;
                                        let step = accumulate_line_detents(&mut s.line_accum, p.y);
                                        if step == 0 {
                                            return None;
                                        }
                                        let base = s.glide_target.unwrap_or_else(|| s.visual_index.value()).round();
                                        let raw_target = base + step as f32;
                                        let target = if looping { raw_target } else { raw_target.clamp(0.0, (len - 1) as f32) };
                                        s.glide_target = Some(target);
                                        cx.notify();
                                        resolve_option(target.round() as isize, len, looping)
                                    });
                                    if let Some(next) = landed
                                        && next != selected
                                        && let Some(f) = &wheel_change
                                    {
                                        f(next, w, cx);
                                    }
                                }
                                ScrollDelta::Pixels(p) => {
                                    let dy = f32::from(p.y);
                                    if !dy.is_finite() || dy == 0.0 {
                                        return;
                                    }
                                    // Wayland mouse wheels send a single large pixel pulse (~45 dp per detent);
                                    // advance target by exactly 1 item and glide smoothly instead of teleporting
                                    if dy.abs() >= WHEEL_DETENT_PIXELS {
                                        let step = -dy.signum();
                                        let landed = wheel_state.update(cx, |s, cx| {
                                            s.wheel_snap = None;
                                            s.line_accum = 0.0;
                                            let base = s.glide_target.unwrap_or_else(|| s.visual_index.value()).round();
                                            let raw_target = base + step;
                                            let target = if looping { raw_target } else { raw_target.clamp(0.0, (len - 1) as f32) };
                                            s.glide_target = Some(target);
                                            cx.notify();
                                            resolve_option(target.round() as isize, len, looping)
                                        });
                                        if let Some(next) = landed
                                            && next != selected
                                            && let Some(f) = &wheel_change
                                        {
                                            f(next, w, cx);
                                        }
                                        return;
                                    }
                                    // Continuous trackpad pixel deltas track smoothly and snap once scrolling pauses
                                    let landed = wheel_state.update(cx, |s, cx| {
                                        let cur = s.glide_target.unwrap_or_else(|| s.visual_index.value());
                                        let raw = cur - dy / ITEM_STEP_HEIGHT;
                                        let clamped = if looping { raw } else { raw.clamp(0.0, (len - 1) as f32) };
                                        s.visual_index.snap(clamped);
                                        s.glide_target = Some(clamped);
                                        cx.notify();
                                        resolve_option(clamped.round() as isize, len, looping)
                                    });
                                    if let Some(next) = landed
                                        && next != selected
                                        && let Some(f) = &wheel_change
                                    {
                                        f(next, w, cx);
                                    }
                                    let weak = wheel_state.downgrade();
                                    let on_snap_change = wheel_change.clone();
                                    let task = w.spawn(cx, async move |cx| {
                                        cx.background_executor().timer(Duration::from_millis(WHEEL_SNAP_DELAY_MS)).await;
                                        let _ = cx.update(|w, cx| {
                                            let Some(st) = weak.upgrade() else { return };
                                            let snapped = st.update(cx, |s, cx| {
                                                s.wheel_snap = None;
                                                let cur = s.visual_index.value();
                                                let raw_snap = cur.round();
                                                let target = if looping { raw_snap } else { raw_snap.clamp(0.0, (len - 1) as f32) };
                                                s.glide_target = Some(target);
                                                cx.notify();
                                                resolve_option(target as isize, len, looping)
                                            });
                                            if let Some(next) = snapped
                                                && next != st.read(cx).last_selected
                                                && let Some(f) = &on_snap_change
                                            {
                                                f(next, w, cx);
                                            }
                                        });
                                    });
                                    wheel_state.update(cx, |s, _| s.wheel_snap = Some(task));
                                }
                            }
                        })
                        .capture_any_mouse_down(move |e, w, cx| {
                            if e.button != MouseButton::Left {
                                return;
                            }
                            let now = cx.background_executor().now();
                            let y = f32::from(e.position.y);
                            w.focus(&f_down, cx);
                            drag_start.update(cx, |s, cx| {
                                s.wheel_snap = None;
                                s.glide_target = None;
                                s.drag_start_y = Some(y);
                                s.drag_start_index = s.visual_index.value();
                                s.last_drag_sample = Some((now, y));
                                s.drag_velocity = 0.0;
                                s.dragging = false;
                                s.swallow_click = false;
                                cx.notify();
                            });
                            w.refresh();
                        })
                        .on_key_down(move |e: &KeyDownEvent, w, cx| {
                            if e.keystroke.modifiers.modified() || len == 0 {
                                return;
                            }
                            let next = match e.keystroke.key.as_str() {
                                "up" => Some(step_index(selected, -1, len, looping)),
                                "down" => Some(step_index(selected, 1, len, looping)),
                                "pageup" => Some(step_index(selected, -5, len, looping)),
                                "pagedown" => Some(step_index(selected, 5, len, looping)),
                                "home" if !looping => Some(0),
                                "end" if !looping => Some(len - 1),
                                key if key.chars().count() == 1 && key.chars().all(|c| c.is_alphanumeric()) => {
                                    key_state.update(cx, |s, _| {
                                        s.typed.push_str(key);
                                        if s.typed.len() > 4 {
                                            s.typed.drain(..s.typed.len() - 4);
                                        }
                                        match_typed(&key_opts, &s.typed).or_else(|| {
                                            s.typed = key.to_string();
                                            match_typed(&key_opts, &s.typed)
                                        })
                                    })
                                }
                                _ => None,
                            };
                            if let Some(next) = next {
                                cx.stop_propagation();
                                key_state.update(cx, |s, _| {
                                    s.glide_target = None;
                                    s.wheel_snap = None;
                                });
                                if next != selected
                                    && let Some(f) = &key_change
                                {
                                    f(next, w, cx);
                                }
                            }
                        });
                    if self.on_change.is_some() {
                        let inc = commit_step.clone();
                        let dec = commit_step.clone();
                        field = field
                            .on_a11y_action(gpui::AccessibleAction::Increment, move |_, w, cx| {
                                inc(step_index(selected, 1, len, looping), w, cx);
                            })
                            .on_a11y_action(gpui::AccessibleAction::Decrement, move |_, w, cx| {
                                dec(step_index(selected, -1, len, looping), w, cx);
                            });
                    }
                    if tracking_drag {
                        let mv = state.clone();
                        let up = state.clone();
                        let on_change_mv = self.on_change.clone();
                        let on_change_up = self.on_change.clone();
                        field = field.child(
                            canvas(
                                |_, _, _| {},
                                move |_, _, window, _| {
                                    let mv = mv.clone();
                                    let on_change_mv = on_change_mv.clone();
                                    window.on_mouse_event(move |e: &MouseMoveEvent, phase, w, cx| {
                                        if phase != DispatchPhase::Bubble {
                                            return;
                                        }
                                        let now = cx.background_executor().now();
                                        let y = f32::from(e.position.y);
                                        let live_idx = mv.update(cx, |s, cx| {
                                            let start_y = s.drag_start_y?;
                                            let dy = start_y - y;
                                            if dy.abs() > DRAG_SLOP {
                                                s.dragging = true;
                                            }
                                            if !s.dragging {
                                                return None;
                                            }
                                            if let Some((prev_t, prev_y)) = s.last_drag_sample {
                                                let dt = now.saturating_duration_since(prev_t).as_secs_f32();
                                                if dt > 1e-4 {
                                                    let inst = ((prev_y - y) / ITEM_STEP_HEIGHT) / dt;
                                                    s.drag_velocity = s.drag_velocity * 0.4 + inst * 0.6;
                                                }
                                            }
                                            s.last_drag_sample = Some((now, y));
                                            let raw = s.drag_start_index + dy / ITEM_STEP_HEIGHT;
                                            let pos = apply_bounds(raw, len, looping);
                                            s.visual_index.snap(pos);
                                            cx.notify();
                                            let clamped = if looping { pos } else { pos.clamp(0.0, (len - 1) as f32) };
                                            resolve_option(clamped.round() as isize, len, looping)
                                        });
                                        if let Some(next) = live_idx
                                            && next != mv.read(cx).last_selected
                                            && let Some(f) = &on_change_mv
                                        {
                                            f(next, w, cx);
                                        }
                                    });
                                    let (up, on_change) = (up.clone(), on_change_up.clone());
                                    window.on_mouse_event(move |e: &MouseUpEvent, phase, w, cx| {
                                        if phase != DispatchPhase::Capture || e.button != MouseButton::Left {
                                            return;
                                        }
                                        let landed = up.update(cx, |s, cx| {
                                            let was_dragging = s.dragging;
                                            s.drag_start_y = None;
                                            s.last_drag_sample = None;
                                            s.dragging = false;
                                            if !was_dragging {
                                                return None;
                                            }
                                            s.swallow_click = true;
                                            let cur = s.visual_index.value();
                                            let coast = (s.drag_velocity * FLING_PROJECTION_SECS).clamp(-MAX_FLING_ITEMS, MAX_FLING_ITEMS);
                                            let raw_target = (cur + coast).round();
                                            let target = if looping { raw_target } else { raw_target.clamp(0.0, (len - 1) as f32) };
                                            s.glide_target = Some(target);
                                            s.drag_velocity = 0.0;
                                            cx.notify();
                                            resolve_option(target as isize, len, looping)
                                        });
                                        if let Some(next) = landed
                                            && next != up.read(cx).last_selected
                                            && let Some(f) = &on_change
                                        {
                                            f(next, w, cx);
                                        }
                                    });
                                },
                            )
                            .absolute()
                            .size_0(),
                        );
                    }
                }
                field.into_any_element()
            }
            ScrollFieldMode::Input => {
                let typed = state.read(cx).typed.clone();
                let shown: SharedString = if typed.is_empty() { current_text.clone() } else { typed.into() };
                let outline_w = if self.disabled { DISABLED_OUTLINE_WIDTH } else { INPUT_OUTLINE_WIDTH };
                let mut content = div()
                    .flex()
                    .items_center()
                    .justify_center()
                    .gap(px(CARET_GAP))
                    .text_color(col.input_text)
                    .typeset(ACTIVE_FONT, &theme.typography)
                    .child(shown.clone());
                if !self.disabled && focus.is_focused(window) {
                    content = content.child(div().flex_none().w(px(CARET_WIDTH)).h(px(CARET_HEIGHT)).bg(col.caret));
                }
                let mut field = div()
                    .id(self.id.clone())
                    .role(gpui::Role::TextInput)
                    .aria_label(a11y_name.clone())
                    .aria_value(shown)
                    .relative()
                    .flex()
                    .items_center()
                    .justify_center()
                    .h(px(CONTAINER_HEIGHT))
                    .px(px(pad_x))
                    .rounded(px(corners.top_start))
                    .bg(container_bg)
                    .child(content)
                    .child(outline_layer(corners, Outline::new(col.input_outline, outline_w)));
                field = if self.fill { field.w_full().min_w(px(width)) } else { field.w(px(width)) };
                if self.disabled {
                    field = crate::shared::interaction::a11y_disabled(field);
                } else {
                    let hover_st = state.clone();
                    let f_down = focus.clone();
                    let key_state = state.clone();
                    let key_opts = options_rc.clone();
                    let key_change = self.on_change.clone();
                    field = field
                        .track_focus(&focus)
                        .cursor_text()
                        .on_hover(move |h, _, cx| {
                            hover_st.update(cx, |s, cx| {
                                s.hovered = *h;
                                cx.notify();
                            });
                        })
                        .on_mouse_down(MouseButton::Left, move |_, w, cx| {
                            w.focus(&f_down, cx);
                        })
                        .on_key_down(move |e: &KeyDownEvent, w, cx| {
                            if e.keystroke.modifiers.modified() || len == 0 {
                                return;
                            }
                            let key = e.keystroke.key.as_str();
                            match key {
                                "up" => {
                                    key_state.update(cx, |s, _| s.typed.clear());
                                    let next = step_index(selected, -1, len, looping);
                                    if next != selected
                                        && let Some(f) = &key_change
                                    {
                                        f(next, w, cx);
                                    }
                                    cx.stop_propagation();
                                }
                                "down" => {
                                    key_state.update(cx, |s, _| s.typed.clear());
                                    let next = step_index(selected, 1, len, looping);
                                    if next != selected
                                        && let Some(f) = &key_change
                                    {
                                        f(next, w, cx);
                                    }
                                    cx.stop_propagation();
                                }
                                "backspace" => {
                                    key_state.update(cx, |s, cx| {
                                        s.typed.pop();
                                        cx.notify();
                                    });
                                    cx.stop_propagation();
                                }
                                "enter" => {
                                    let matched = key_state.update(cx, |s, cx| {
                                        let m = match_typed(&key_opts, &s.typed);
                                        s.typed.clear();
                                        cx.notify();
                                        m
                                    });
                                    if let Some(next) = matched
                                        && next != selected
                                        && let Some(f) = &key_change
                                    {
                                        f(next, w, cx);
                                    }
                                    cx.stop_propagation();
                                }
                                _ if key.chars().count() == 1 && key.chars().all(|c| c.is_alphanumeric()) => {
                                    let matched = key_state.update(cx, |s, cx| {
                                        s.typed.push_str(key);
                                        if s.typed.len() > 4 {
                                            s.typed.drain(..s.typed.len() - 4);
                                        }
                                        cx.notify();
                                        match_typed(&key_opts, &s.typed)
                                    });
                                    if let Some(next) = matched
                                        && next != selected
                                        && let Some(f) = &key_change
                                    {
                                        f(next, w, cx);
                                    }
                                    cx.stop_propagation();
                                }
                                _ => {}
                            }
                        });
                }
                field.into_any_element()
            }
        };

        // Paint the M3 focus indicator outside the rounded container when focused via keyboard
        let mut framed = div().relative().child(body);
        if self.fill {
            framed = framed.w_full();
        }
        if focus_visible {
            let expand = FOCUS_RING_OFFSET + FOCUS_RING_THICKNESS;
            let ring_corners = Corners::all(corners.top_start + expand);
            framed = framed
                .child(div().absolute().inset(px(-expand)).child(outline_layer(ring_corners, Outline::new(ring, FOCUS_RING_THICKNESS))));
        }

        let mut col_el = div().flex().flex_col().items_center().gap(px(LABEL_SPACE)).child(framed);
        if self.fill {
            col_el = col_el.w_full();
        }
        let show_toggle = self.allow_mode_toggle && self.mode.is_none() && !self.disabled;
        if self.label.is_some() || show_toggle {
            let mut footer = div().flex().items_center().justify_center().gap(px(LABEL_SPACE));
            if let Some(lbl) = self.label {
                footer = footer.child(div().text_color(col.label).typeset(LABEL_FONT, &theme.typography).child(lbl));
            }
            if show_toggle {
                let toggle_id = child_id(&self.id, "mode");
                let icon_name = match mode {
                    ScrollFieldMode::Scroll => "keyboard",
                    ScrollFieldMode::Input => "unfold_more",
                };
                let toggle_label = match mode {
                    ScrollFieldMode::Scroll => "Switch to keyboard input",
                    ScrollFieldMode::Input => "Switch to scroll input",
                };
                let st = state.clone();
                let toggle = div()
                    .id(toggle_id.clone())
                    .role(gpui::Role::Button)
                    .aria_label(toggle_label)
                    .flex()
                    .items_center()
                    .justify_center()
                    .size(px(MODE_TOGGLE_SIZE))
                    .cursor_pointer()
                    .on_click(move |_: &ClickEvent, _, cx| {
                        st.update(cx, |s, cx| {
                            s.mode = match s.mode {
                                ScrollFieldMode::Scroll => ScrollFieldMode::Input,
                                ScrollFieldMode::Input => ScrollFieldMode::Scroll,
                            };
                            s.typed.clear();
                            cx.notify();
                        });
                    })
                    .child(Icon::new(icon_name).size(MODE_TOGGLE_ICON_SIZE).color(col.label));
                let surface = Surface {
                    style,
                    layer: col.label,
                    corners: Corners::FULL,
                    pressed: None,
                    height: MODE_TOGGLE_SIZE,
                    disabled: false,
                    focus_ring: Some(ring),
                    elevation: None,
                    outline: None,
                };
                footer = footer.child(interactive(toggle, toggle_id, surface, window, cx));
            }
            col_el = col_el.child(footer);
        }
        col_el
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn step_index_handles_bounded_and_looping_ranges() {
        assert_eq!(step_index(0, -1, 12, false), 0);
        assert_eq!(step_index(11, 1, 12, false), 11);
        assert_eq!(step_index(0, -1, 12, true), 11);
        assert_eq!(step_index(11, 1, 12, true), 0);
        assert_eq!(step_index(2, -5, 12, true), 9);
    }

    #[test]
    fn match_typed_matches_numeric_and_prefix_options() {
        let opts: Vec<SharedString> = ["00", "05", "10", "15", "20"].into_iter().map(Into::into).collect();
        assert_eq!(match_typed(&opts, "5"), Some(1));
        assert_eq!(match_typed(&opts, "15"), Some(3));
        assert_eq!(match_typed(&opts, "2"), Some(4));
        assert_eq!(match_typed(&opts, "99"), None);
    }

    #[test]
    fn recommended_sizes_match_spec_minimum_widths() {
        assert_eq!(min_width(ScrollFieldSize::Small), 100.0);
        assert_eq!(min_width(ScrollFieldSize::Medium), 120.0);
        assert_eq!(min_width(ScrollFieldSize::Large), 186.0);
    }

    #[test]
    fn linux_three_line_wheel_detent_steps_one_item_without_skipping() {
        let mut accum = 0.0;
        assert_eq!(accumulate_line_detents(&mut accum, -3.0), 1);
        assert_eq!(accumulate_line_detents(&mut accum, 3.0), -1);
        // High-resolution wheel sending 4 sub-detents summing to one 3-line click
        assert_eq!(accumulate_line_detents(&mut accum, -0.75), 0);
        assert_eq!(accumulate_line_detents(&mut accum, -0.75), 0);
        assert_eq!(accumulate_line_detents(&mut accum, -0.75), 0);
        assert_eq!(accumulate_line_detents(&mut accum, -0.75), 1);
    }
}
