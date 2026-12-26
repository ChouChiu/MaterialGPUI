//! Text fields: filled and outlined, with a floating label, icons, affixes, supporting text and a counter
//!
//! Spec: <https://m3.material.io/components/text-fields/specs>
//!
//! A text field is an entity that owns a [`TextInput`] and forwards its events. The container is
//! 56 dp tall for one line and grows with a multi-line input. The label rests in the middle at
//! body large and floats to body small while the field is focused or filled: to 8 dp from the top
//! of a filled field, onto the border of an outlined one, whose outline is stroked with a gap
//! behind the label. Content sits 16 dp from the sides, 12 dp beside an icon, with 16 dp between
//! icon and text; supporting text and the counter sit 4 dp below at 16 dp from the sides. The
//! label moves on the fast spatial spring in `M3e` or Flutter's 167 ms timed curve in `Md3`.
//! Optional [`TextField::clearable`], [`TextField::password_toggle`] and right-click Cut/Copy/Paste
//! context menu are built in. Both styles share these tokens

mod style;

use std::cell::Cell;
use std::rc::Rc;

use gpui::{
    Anchor, App, AppContext, Bounds, ClickEvent, Context, ElementId, Entity, EventEmitter, FocusHandle, Focusable, Hsla,
    InteractiveElement, IntoElement, MouseButton, ParentElement, Pixels, Point, Render, SharedString, StatefulInteractiveElement, Styled,
    Subscription, Window, canvas, div, px,
};

use crate::core::motion::{TimedSpec, curve, settle};
use crate::core::theme::ActiveTheme;
use crate::core::tokens::{ColorRole, Corners, MotionKey, TypeRole, filled_text_field as filled, outlined_text_field as outlined};
use crate::features::menu::{Menu, MenuItem};
use crate::shared::geometry::{rect, rounded_rect, stroke_polyline};
use crate::shared::icon::{Icon, IconName};
use crate::shared::interaction::{ClickHandler, Surface, child_id, interactive};
use crate::shared::overlay;
use crate::shared::presence::style_presence;
use crate::shared::text::Typeset;
use crate::shared::text_input::{TextInput, TextInputEvent};
use crate::shared::tween::DualTrack;

pub use style::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum TextFieldVariant {
    #[default]
    Filled,
    Outlined,
}

pub struct TextField {
    id: ElementId,
    input: Entity<TextInput>,
    variant: TextFieldVariant,
    label: Option<SharedString>,
    placeholder: SharedString,
    leading: Option<IconName>,
    trailing: Option<IconName>,
    trailing_rotation: f32,
    on_trailing: Option<ClickHandler>,
    trailing_label: Option<SharedString>,
    prefix: Option<SharedString>,
    suffix: Option<SharedString>,
    supporting: Option<SharedString>,
    error: bool,
    counter: Option<usize>,
    disabled: bool,
    hovered: bool,
    clearable: bool,
    password_toggle: bool,
    context_menu: Option<Point<Pixels>>,
    float: DualTrack,
    /// Window bounds of the floated label as last laid out, for the outline gap
    label_bounds: Rc<Cell<Option<Bounds<Pixels>>>>,
    _events: Subscription,
}

impl EventEmitter<TextInputEvent> for TextField {}

impl Focusable for TextField {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.input.focus_handle(cx)
    }
}

impl TextField {
    pub fn new(id: impl Into<ElementId>, variant: TextFieldVariant, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let input = cx.new(|cx| TextInput::new(window, cx));
        let events = cx.subscribe(&input, |_, _, e: &TextInputEvent, cx| {
            cx.emit(e.clone());
            cx.notify();
        });
        Self {
            id: id.into(),
            input,
            variant,
            label: None,
            placeholder: SharedString::default(),
            leading: None,
            trailing: None,
            trailing_rotation: 0.0,
            on_trailing: None,
            trailing_label: None,
            prefix: None,
            suffix: None,
            supporting: None,
            error: false,
            counter: None,
            disabled: false,
            hovered: false,
            clearable: false,
            password_toggle: false,
            context_menu: None,
            float: DualTrack::at(0.0),
            label_bounds: Rc::new(Cell::new(None)),
            _events: events,
        }
    }

    pub fn input(&self) -> &Entity<TextInput> {
        &self.input
    }

    pub fn text<'a>(&self, cx: &'a App) -> &'a str {
        self.input.read(cx).text()
    }

    pub fn set_text(&mut self, text: impl Into<String>, cx: &mut Context<Self>) {
        self.input.update(cx, |i, cx| i.set_text(text, cx));
    }

    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Hint shown in an empty field while it has focus, or always when it has no label
    pub fn placeholder(mut self, placeholder: impl Into<SharedString>) -> Self {
        self.placeholder = placeholder.into();
        self
    }

    pub fn leading_icon(mut self, icon: impl Into<IconName>) -> Self {
        self.leading = Some(icon.into());
        self
    }

    pub fn trailing_icon(mut self, icon: impl Into<IconName>) -> Self {
        self.trailing = Some(icon.into());
        self
    }

    /// Accessible name of the trailing action
    pub fn trailing_accessible_label(mut self, label: impl Into<SharedString>) -> Self {
        self.trailing_label = Some(label.into());
        self
    }

    /// Make the trailing icon a button, such as clear or show password
    pub fn on_trailing(mut self, f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_trailing = Some(Rc::new(f));
        self
    }

    pub fn set_on_trailing(&mut self, f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) {
        self.on_trailing = Some(Rc::new(f));
    }

    /// Rotate the trailing icon in radians (used by `Autocomplete` for its dropdown arrow)
    pub fn set_trailing_rotation(&mut self, radians: f32, cx: &mut Context<Self>) {
        if (self.trailing_rotation - radians).abs() > 1e-4 {
            self.trailing_rotation = radians;
            cx.notify();
        }
    }

    pub fn prefix(mut self, prefix: impl Into<SharedString>) -> Self {
        self.prefix = Some(prefix.into());
        self
    }

    pub fn suffix(mut self, suffix: impl Into<SharedString>) -> Self {
        self.suffix = Some(suffix.into());
        self
    }

    pub fn supporting(mut self, text: impl Into<SharedString>) -> Self {
        self.supporting = Some(text.into());
        self
    }

    pub fn set_supporting(&mut self, text: Option<SharedString>, cx: &mut Context<Self>) {
        self.supporting = text;
        cx.notify();
    }

    pub fn set_error(&mut self, error: bool, cx: &mut Context<Self>) {
        self.error = error;
        cx.notify();
    }

    pub fn error(mut self, error: bool) -> Self {
        self.error = error;
        self
    }

    /// Show a character counter and stop input at `max` characters
    pub fn max_chars(mut self, max: usize, cx: &mut Context<Self>) -> Self {
        self.counter = Some(max);
        self.input.update(cx, |i, _| i.set_max_chars(Some(max)));
        self
    }

    pub fn multiline(self, multiline: bool, cx: &mut Context<Self>) -> Self {
        self.input.update(cx, |i, _| i.set_multiline(multiline));
        self
    }

    pub fn password(self, password: bool, cx: &mut Context<Self>) -> Self {
        self.input.update(cx, |i, _| i.set_password(password));
        self
    }

    /// Show a built-in clear trailing button whenever the field has text and no custom trailing icon
    pub fn clearable(mut self, clearable: bool) -> Self {
        self.clearable = clearable;
        self
    }

    /// Show a built-in visibility toggle trailing button for password fields
    pub fn password_toggle(mut self, toggle: bool) -> Self {
        self.password_toggle = toggle;
        self
    }

    pub fn disabled(mut self, disabled: bool, cx: &mut Context<Self>) -> Self {
        self.set_disabled(disabled, cx);
        self
    }

    pub fn set_disabled(&mut self, disabled: bool, cx: &mut Context<Self>) {
        if self.disabled != disabled {
            self.disabled = disabled;
            self.input.update(cx, |i, _| i.set_disabled(disabled));
            cx.notify();
        }
    }

    pub fn initial_text(self, text: impl Into<String>, cx: &mut Context<Self>) -> Self {
        self.input.update(cx, |i, cx| i.set_text(text, cx));
        self
    }
}

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// Outline of an outlined field with the label gap `gap` (window x range) cut from its top edge
fn outline(bounds: Bounds<Pixels>, radius: f32, width: f32, gap: Option<(f32, f32)>, color: Hsla, window: &mut Window) {
    const SEGMENTS: usize = 6;
    let (x, y, w, h) = rect(bounds);
    let i = width / 2.0;
    let c = crate::core::tokens::Corners::all(radius).resolve(w - width, h - width);
    let pts = rounded_rect(x + i, y + i, w - width, h - width, c, SEGMENTS);
    // `rounded_rect` walks bottom-end, bottom-start, top-start, top-end; the top edge runs from
    // the end of the top-start arc to the start of the top-end arc
    let arc = SEGMENTS + 1;
    let line: Vec<(f32, f32)> = match gap {
        Some((g0, g1)) if pts.len() == 4 * arc => {
            let top = y + i;
            let mut line = vec![(g1, top)];
            line.extend_from_slice(&pts[3 * arc..]);
            line.extend_from_slice(&pts[..3 * arc]);
            line.push((g0, top));
            line
        }
        _ => {
            let mut line = pts.clone();
            line.push(pts[0]);
            line
        }
    };
    stroke_polyline(window, &line, width, color);
}

impl Render for TextField {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (focused, empty, chars, has_selection, is_password) = {
            let i = self.input.read(cx);
            (i.is_focused(window), i.is_empty(), i.char_count(), i.has_selection(), i.is_password())
        };
        let theme = cx.theme().clone();
        let col = colors(&theme, self.variant, focused, self.hovered && !self.disabled, self.error, self.disabled);
        let typo = &theme.typography;
        let is_filled = self.variant == TextFieldVariant::Filled;
        let floated = focused || !empty;
        let has_label = self.label.is_some();

        // The placeholder shows only where it cannot collide with a resting label
        let placeholder = if !has_label || focused { self.placeholder.clone() } else { SharedString::default() };
        self.input.update(cx, |i, _| i.set_placeholder(placeholder));

        let label_spec = TimedSpec::symmetric(LABEL_TRANSITION_MS, curve::FAST_OUT_SLOW_IN);
        if self.float.advance(theme.style, if floated { 1.0 } else { 0.0 }, MotionKey::FastSpatial, settle::PROGRESS, label_spec, cx) {
            window.request_animation_frame();
        }
        let p = self.float.value().clamp(0.0, 1.0);

        let builtin_trailing: Option<(IconName, SharedString, ClickHandler)> = if self.trailing.is_none() && !self.disabled {
            if self.password_toggle {
                let input = self.input.clone();
                let icon = if is_password { "visibility" } else { "visibility_off" };
                let label = if is_password { "Show password" } else { "Hide password" };
                Some((
                    icon.into(),
                    label.into(),
                    Rc::new(move |_, _, cx| {
                        input.update(cx, |i, cx| {
                            let next = !i.is_password();
                            i.set_password(next);
                            cx.notify();
                        });
                    }),
                ))
            } else if self.clearable && !empty {
                let input = self.input.clone();
                Some((
                    "close".into(),
                    "Clear".into(),
                    Rc::new(move |_, window, cx| {
                        input.update(cx, |i, cx| {
                            i.set_text("", cx);
                            i.focus(window, cx);
                        });
                    }),
                ))
            } else {
                None
            }
        } else {
            None
        };
        let has_trailing = self.trailing.is_some() || builtin_trailing.is_some();
        let lead_pad = if self.leading.is_some() { ICON_SIDE_PADDING } else { SIDE_PADDING };
        let trail_pad = if has_trailing { ICON_SIDE_PADDING } else { SIDE_PADDING };
        let text_x = if self.leading.is_some() { lead_pad + filled::LEADING_ICON_SIZE + ICON_TEXT_SPACE } else { SIDE_PADDING };
        let body = TypeRole::BodyLarge.metrics();
        let small = TypeRole::BodySmall.metrics();
        let input_line = f32::from(body.line_height);
        // A filled field with a label pushes the input below the floated label
        let (pad_top, pad_bottom) = if is_filled && has_label {
            (FILLED_LABEL_TOP + f32::from(small.line_height), FILLED_LABEL_TOP)
        } else {
            ((CONTAINER_HEIGHT - input_line) / 2.0, (CONTAINER_HEIGHT - input_line) / 2.0)
        };

        let mut input_row = div().flex().flex_1().min_w_0().items_start().text_color(col.input).typeset(filled::INPUT_FONT, typo);
        let affix_color = theme.color(ColorRole::OnSurfaceVariant).opacity(col.input.a);
        let show_affix = floated || !has_label;
        if let Some(pre) = self.prefix.clone().filter(|_| show_affix) {
            input_row = input_row.child(div().flex_none().pr(px(AFFIX_SPACE)).text_color(affix_color).child(pre));
        }
        input_row = input_row.child(div().flex_1().min_w_0().child(TextInput::labelled_element(
            &self.input,
            self.id.clone(),
            self.label.clone(),
            self.supporting.clone(),
            cx,
        )));
        if let Some(suf) = self.suffix.clone().filter(|_| show_affix) {
            input_row = input_row.child(div().flex_none().pl(px(AFFIX_SPACE)).text_color(affix_color).child(suf));
        }

        let mut container = div()
            .id(("text-field", cx.entity_id()))
            .relative()
            .flex()
            .items_start()
            .w_full()
            .min_h(px(CONTAINER_HEIGHT))
            .pt(px(pad_top))
            .pb(px(pad_bottom))
            .pl(px(lead_pad))
            .pr(px(trail_pad))
            .gap(px(ICON_TEXT_SPACE))
            .bg(col.container)
            .cursor_text()
            .on_hover(cx.listener(|this, h: &bool, _, cx| {
                this.hovered = *h;
                cx.notify();
            }));
        if !self.disabled {
            let input = self.input.clone();
            container = container
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, window, cx| {
                        this.context_menu = None;
                        let focus = input.read(cx).focus_handle(cx);
                        window.focus(&focus, cx);
                        cx.notify();
                    }),
                )
                .on_mouse_down(
                    MouseButton::Right,
                    cx.listener(|this, e: &gpui::MouseDownEvent, window, cx| {
                        let focus = this.input.read(cx).focus_handle(cx);
                        window.focus(&focus, cx);
                        this.context_menu = Some(e.position);
                        cx.stop_propagation();
                        cx.notify();
                    }),
                );
        }
        if is_filled {
            let r = filled::CONTAINER_SHAPE.corners();
            container = container.rounded_tl(px(r.top_start)).rounded_tr(px(r.top_end));
            // State layer over the container while hovered
            if self.hovered && !self.disabled {
                container = container.bg(crate::core::color::mix(
                    col.container,
                    theme.color(ColorRole::OnSurface),
                    crate::core::tokens::state_layer::HOVER_OPACITY,
                ));
            }
        }
        // Icons are centred on the first line of the container
        let icon_top = (CONTAINER_HEIGHT - filled::LEADING_ICON_SIZE) / 2.0 - pad_top;
        if let Some(icon) = self.leading.clone() {
            container = container
                .child(div().flex_none().mt(px(icon_top)).child(Icon::new(icon).size(filled::LEADING_ICON_SIZE).color(col.leading)));
        }
        container = container.child(input_row);
        let trailing_spec = self
            .trailing
            .clone()
            .map(|icon| (icon, self.trailing_label.clone(), self.on_trailing.clone()))
            .or_else(|| builtin_trailing.map(|(icon, label, f)| (icon, Some(label), Some(f))));
        if let Some((icon, custom_label, handler)) = trailing_spec {
            let mut glyph = Icon::new(icon.clone()).size(filled::TRAILING_ICON_SIZE).color(col.trailing);
            if self.trailing_rotation.abs() > 1e-4 {
                glyph = glyph.rotation(self.trailing_rotation);
            }
            let mut slot = div().relative().flex_none().mt(px(icon_top)).size(px(filled::TRAILING_ICON_SIZE));
            if let Some(f) = handler.filter(|_| !self.disabled) {
                let id = child_id(&self.id, "trailing");
                let label = custom_label.unwrap_or_else(|| icon.0.replace('_', " ").into());
                let action = div()
                    .id(id.clone())
                    .role(gpui::Role::Button)
                    .aria_label(label)
                    .flex()
                    .items_center()
                    .justify_center()
                    .size(px(TRAILING_ACTION_SIZE))
                    .cursor_pointer()
                    .child(glyph)
                    .on_click(move |e, w, cx| {
                        cx.stop_propagation();
                        f(e, w, cx);
                    });
                let surface = Surface {
                    style: theme.style,
                    layer: col.trailing,
                    corners: Corners::FULL,
                    pressed: None,
                    height: TRAILING_ACTION_SIZE,
                    disabled: false,
                    focus_ring: Some(theme.color(ColorRole::Secondary)),
                    elevation: None,
                    outline: None,
                };
                let inset = (TRAILING_ACTION_SIZE - filled::TRAILING_ICON_SIZE) / 2.0;
                slot = slot.child(div().absolute().top(px(-inset)).left(px(-inset)).child(interactive(action, id, surface, window, cx)));
            } else {
                slot = slot.child(glyph);
            }
            container = container.child(slot);
        }

        // Floating label
        if let Some(label) = self.label.clone() {
            let size = lerp(f32::from(body.size), f32::from(small.size), p);
            let line = lerp(f32::from(body.line_height), f32::from(small.line_height), p);
            let rest_top = (CONTAINER_HEIGHT - f32::from(body.line_height)) / 2.0;
            let float_top = if is_filled { FILLED_LABEL_TOP } else { -f32::from(small.line_height) / 2.0 };
            let top = lerp(rest_top, float_top, p);
            let cell = self.label_bounds.clone();
            container = container.child(
                div()
                    .absolute()
                    .top(px(top))
                    .left(px(text_x))
                    .font_family(typo.family(filled::LABEL_FONT))
                    .font_weight(body.weight)
                    .text_size(px(size))
                    .line_height(px(line))
                    .text_color(col.label)
                    .whitespace_nowrap()
                    .child(label)
                    .child(canvas(move |b, _, _| cell.set(Some(b)), |_, _, _, _| {}).absolute().top_0().left_0().size_full()),
            );
        }
        if is_filled {
            container = container.child(div().absolute().left_0().right_0().bottom_0().h(px(col.indicator_width)).bg(col.indicator));
        } else {
            let (cell, color, width, floated_p) = (self.label_bounds.clone(), col.indicator, col.indicator_width, p);
            let radius = outlined::CONTAINER_SHAPE.corners().top_start;
            container = container.child(
                canvas(
                    |_, _, _| {},
                    move |bounds, _, window, _| {
                        // The gap opens with the label as it floats
                        let gap = cell.get().filter(|_| floated_p > 0.01).map(|b| {
                            let (lx, _, lw, _) = rect(b);
                            let mid = lx + lw / 2.0;
                            let half = (lw / 2.0 + OUTLINE_LABEL_GAP) * floated_p;
                            (mid - half, mid + half)
                        });
                        outline(bounds, radius, width, gap, color, window);
                    },
                )
                .absolute()
                .top_0()
                .left_0()
                .size_full(),
            );
        }

        let mut col_el = div().flex().flex_col().w_full().child(container);
        if self.supporting.is_some() || self.counter.is_some() {
            let mut row = div()
                .flex()
                .w_full()
                .gap(px(ICON_TEXT_SPACE))
                .pt(px(SUPPORTING_TOP))
                .px(px(SIDE_PADDING))
                .text_color(col.supporting)
                .typeset(filled::SUPPORTING_FONT, typo)
                .child(div().flex_1().min_w_0().children(self.supporting.clone()));
            if let Some(max) = self.counter {
                row = row.child(div().flex_none().child(format!("{chars}/{max}")));
            }
            col_el = col_el.child(row);
        }
        let ctx_pos_state = window.use_keyed_state(child_id(&self.id, "ctx-pos"), cx, |_, _| None::<Point<Pixels>>);
        let ctx_open = self.context_menu.is_some() && !self.disabled;
        if let Some(pos) = self.context_menu.filter(|_| !self.disabled) {
            ctx_pos_state.update(cx, |p, _| *p = Some(pos));
        }
        let ctx_focus = overlay::trap_focus(&child_id(&self.id, "ctx-focus"), ctx_open, window, cx);
        let ctx_timed = TimedSpec::asymmetric(CTX_OPEN_MS, CTX_CLOSE_MS, curve::STANDARD_DECELERATE, curve::STANDARD_ACCELERATE);
        let ctx_p = style_presence(&child_id(&self.id, "ctx-presence"), ctx_open, MotionKey::FastEffects, ctx_timed, window, cx);
        if let (Some(p), Some(pos)) = (ctx_p, *ctx_pos_state.read(cx)) {
            let can_copy = has_selection && !is_password;
            let has_clip = cx.read_from_clipboard().and_then(|c| c.text()).is_some_and(|t| !t.is_empty());
            let input_cut = self.input.clone();
            let input_copy = self.input.clone();
            let input_paste = self.input.clone();
            let input_all = self.input.clone();
            let ctx_menu = Menu::new(child_id(&self.id, "ctx-menu"))
                .item(
                    MenuItem::new(child_id(&self.id, "ctx-cut"), "Cut")
                        .leading_icon("content_cut")
                        .disabled(!can_copy || !ctx_open)
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.context_menu = None;
                            input_cut.update(cx, |i, cx| i.cut_selection(window, cx));
                            cx.notify();
                        })),
                )
                .item(
                    MenuItem::new(child_id(&self.id, "ctx-copy"), "Copy")
                        .leading_icon("content_copy")
                        .disabled(!can_copy || !ctx_open)
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.context_menu = None;
                            input_copy.update(cx, |i, cx| i.copy_selection(window, cx));
                            cx.notify();
                        })),
                )
                .item(
                    MenuItem::new(child_id(&self.id, "ctx-paste"), "Paste")
                        .leading_icon("content_paste")
                        .disabled(!has_clip || !ctx_open)
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.context_menu = None;
                            input_paste.update(cx, |i, cx| i.paste_clipboard(window, cx));
                            cx.notify();
                        })),
                )
                .divider()
                .item(
                    MenuItem::new(child_id(&self.id, "ctx-all"), "Select all")
                        .leading_icon("select_all")
                        .disabled(empty || !ctx_open)
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.context_menu = None;
                            input_all.update(cx, |i, cx| i.select_all_text(window, cx));
                            cx.notify();
                        })),
                );
            let mut popup = div().id(child_id(&self.id, "ctx-popup")).opacity(p.clamp(0.0, 1.0)).child(ctx_menu);
            if ctx_open {
                let dismiss: ClickHandler = Rc::new(cx.listener(|this, _: &ClickEvent, _, cx| {
                    this.context_menu = None;
                    cx.notify();
                }));
                let scope = ctx_focus.clone();
                popup = overlay::focus_scope(popup.occlude(), &ctx_focus, Some(dismiss))
                    .on_mouse_down_out(cx.listener(|this, _, _, cx| {
                        this.context_menu = None;
                        cx.notify();
                    }))
                    .on_key_down(move |e: &gpui::KeyDownEvent, w, cx| {
                        if !e.keystroke.modifiers.modified() {
                            match e.keystroke.key.as_str() {
                                "up" => overlay::step_focus(&scope, false, w, cx),
                                "down" => overlay::step_focus(&scope, true, w, cx),
                                _ => return,
                            }
                            cx.stop_propagation();
                        }
                    });
            }
            col_el = col_el.child(overlay::popup_at(pos, Anchor::TopLeft, popup));
        }
        col_el
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::theme::Theme;

    #[test]
    fn focus_and_error_recolor_the_indicator() {
        let theme = Theme::default();
        let rest = colors(&theme, TextFieldVariant::Outlined, false, false, false, false);
        assert_eq!((rest.indicator, rest.indicator_width), (theme.color(ColorRole::Outline), 1.0));
        let focus = colors(&theme, TextFieldVariant::Outlined, true, false, false, false);
        assert_eq!((focus.indicator, focus.indicator_width), (theme.color(ColorRole::Primary), outlined::FOCUS_OUTLINE_WIDTH));
        let err = colors(&theme, TextFieldVariant::Filled, true, false, true, false);
        assert_eq!((err.indicator, err.label), (theme.color(ColorRole::Error), theme.color(ColorRole::Error)));
        let filled_rest = colors(&theme, TextFieldVariant::Filled, false, false, false, false);
        assert_eq!(filled_rest.container, theme.color(ColorRole::SurfaceContainerHighest));
    }
}
