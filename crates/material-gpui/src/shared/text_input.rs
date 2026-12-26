//! Editable text with IME support, the engine behind text fields and search
//!
//! Built on the structure of GPUI's own `examples/input.rs` (an `EntityInputHandler` plus a
//! custom element that shapes and paints the text), extended with hard line breaks, word
//! movement, undo and redo, multi-click selection, password masking, a length limit, horizontal
//! scrolling and a timer-driven caret blink.
//!
//! Offsets are UTF-8 byte offsets into `content`; the platform input handler speaks UTF-16, and
//! the conversions follow the example. Lines are split on `\n` only, soft wrapping is not done

use std::ops::Range;
use std::time::Duration;

mod element;
mod keys;

use gpui::{
    App, Bounds, ClipboardItem, Context, CursorStyle, ElementId, Entity, EntityInputHandler, EventEmitter, FocusHandle, Focusable,
    MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels, Point, ShapedLine, SharedString, Task, UTF16Selection, Window, div,
    point, prelude::*, px,
};
use unicode_segmentation::UnicodeSegmentation;

use self::element::TextElement;
pub use self::keys::bind_keys;
use self::keys::*;

const BLINK: Duration = Duration::from_millis(500);
/// Opacity of the primary color behind selected text, Compose `TextSelectionBackgroundOpacity`
const SELECTION_OPACITY: f32 = 0.4;
const HISTORY: usize = 200;
const MASK: char = '•';

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TextInputEvent {
    Changed,
    /// Enter in a single-line input
    Submitted,
    Focused,
    Blurred,
}

#[derive(Clone)]
struct Snapshot {
    content: String,
    selected: Range<usize>,
}

/// Shaped lines of the last paint, used for hit testing and IME geometry
struct Layout {
    /// Start offset (into `content`) and shaped display line
    lines: Vec<(usize, ShapedLine)>,
    bounds: Bounds<Pixels>,
    line_height: Pixels,
}

pub struct TextInput {
    focus: FocusHandle,
    content: String,
    placeholder: SharedString,
    selected: Range<usize>,
    reversed: bool,
    marked: Option<Range<usize>>,
    multiline: bool,
    password: bool,
    max_chars: Option<usize>,
    disabled: bool,
    undo: Vec<Snapshot>,
    redo: Vec<Snapshot>,
    layout: Option<Layout>,
    scroll_x: Pixels,
    selecting: bool,
    blink_on: bool,
    blink: Option<Task<()>>,
    /// Column kept when moving up and down through lines of different length
    goal_x: Option<Pixels>,
}

impl EventEmitter<TextInputEvent> for TextInput {}

impl Focusable for TextInput {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl TextInput {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let focus = cx.focus_handle().tab_stop(true);
        cx.on_focus(&focus, window, |this, _, cx| {
            this.start_blink(cx);
            cx.emit(TextInputEvent::Focused);
            cx.notify();
        })
        .detach();
        cx.on_blur(&focus, window, |this, _, cx| {
            this.blink = None;
            this.marked = None;
            cx.emit(TextInputEvent::Blurred);
            cx.notify();
        })
        .detach();
        Self {
            focus,
            content: String::new(),
            placeholder: SharedString::default(),
            selected: 0..0,
            reversed: false,
            marked: None,
            multiline: false,
            password: false,
            max_chars: None,
            disabled: false,
            undo: Vec::new(),
            redo: Vec::new(),
            layout: None,
            scroll_x: px(0.0),
            selecting: false,
            blink_on: true,
            blink: None,
            goal_x: None,
        }
    }

    pub fn text(&self) -> &str {
        &self.content
    }

    pub fn is_empty(&self) -> bool {
        self.content.is_empty() && self.marked.is_none()
    }

    pub fn char_count(&self) -> usize {
        self.content.chars().count()
    }

    pub fn is_focused(&self, window: &Window) -> bool {
        self.focus.is_focused(window)
    }

    pub fn has_selection(&self) -> bool {
        !self.selected.is_empty()
    }

    pub fn is_password(&self) -> bool {
        self.password
    }

    /// Cut the current selection to the system clipboard (no-op when masked or empty)
    pub fn cut_selection(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.cut(&Cut, window, cx);
    }

    /// Copy the current selection to the system clipboard (no-op when masked or empty)
    pub fn copy_selection(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.copy(&Copy, window, cx);
    }

    /// Paste from the system clipboard at the caret or over the selection
    pub fn paste_clipboard(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.paste(&Paste, window, cx);
    }

    /// Select all text in the input
    pub fn select_all_text(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.select_all(&SelectAll, window, cx);
    }

    pub fn set_text(&mut self, text: impl Into<String>, cx: &mut Context<Self>) {
        self.content = text.into();
        let end = self.content.len();
        self.selected = end..end;
        self.marked = None;
        cx.emit(TextInputEvent::Changed);
        cx.notify();
    }

    pub fn set_placeholder(&mut self, placeholder: impl Into<SharedString>) {
        self.placeholder = placeholder.into();
    }

    pub fn set_multiline(&mut self, multiline: bool) {
        self.multiline = multiline;
    }

    pub fn set_password(&mut self, password: bool) {
        self.password = password;
    }

    pub fn set_max_chars(&mut self, max: Option<usize>) {
        self.max_chars = max;
    }

    pub fn set_disabled(&mut self, disabled: bool) {
        self.disabled = disabled;
        self.focus = self.focus.clone().tab_stop(!disabled);
        if disabled {
            self.blink = None;
            self.selecting = false;
            self.marked = None;
        }
    }

    pub fn focus(&self, window: &mut Window, cx: &mut App) {
        window.focus(&self.focus, cx);
    }

    fn start_blink(&mut self, cx: &mut Context<Self>) {
        self.blink_on = true;
        let task = cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(BLINK).await;
                let alive = this.update(cx, |this, cx| {
                    if !cx.reduce_motion() {
                        this.blink_on = !this.blink_on;
                        cx.notify();
                    }
                });
                if alive.is_err() {
                    break;
                }
            }
        });
        self.blink = Some(task);
    }

    /// Show the caret solid right after any edit or movement
    fn wake_caret(&mut self, cx: &mut Context<Self>) {
        if self.blink.is_some() {
            self.start_blink(cx);
        }
    }

    // ----- offsets

    fn cursor(&self) -> usize {
        if self.reversed { self.selected.start } else { self.selected.end }
    }

    fn prev_boundary(&self, offset: usize) -> usize {
        self.content.grapheme_indices(true).rev().find_map(|(i, _)| (i < offset).then_some(i)).unwrap_or(0)
    }

    fn next_boundary(&self, offset: usize) -> usize {
        self.content.grapheme_indices(true).find_map(|(i, _)| (i > offset).then_some(i)).unwrap_or(self.content.len())
    }

    fn prev_word(&self, offset: usize) -> usize {
        self.content.unicode_word_indices().rev().find_map(|(i, _)| (i < offset).then_some(i)).unwrap_or(0)
    }

    fn next_word(&self, offset: usize) -> usize {
        self.content.unicode_word_indices().find_map(|(i, w)| (i + w.len() > offset).then_some(i + w.len())).unwrap_or(self.content.len())
    }

    fn word_at(&self, offset: usize) -> Range<usize> {
        for (i, w) in self.content.split_word_bound_indices() {
            if offset >= i && offset <= i + w.len() && !w.trim().is_empty() {
                return i..i + w.len();
            }
        }
        offset..offset
    }

    fn line_range(&self, offset: usize) -> Range<usize> {
        let start = self.content[..offset].rfind('\n').map_or(0, |i| i + 1);
        let end = self.content[offset..].find('\n').map_or(self.content.len(), |i| offset + i);
        start..end
    }

    fn offset_from_utf16(&self, offset: usize) -> usize {
        let mut utf8 = 0;
        let mut utf16 = 0;
        for ch in self.content.chars() {
            if utf16 >= offset {
                break;
            }
            utf16 += ch.len_utf16();
            utf8 += ch.len_utf8();
        }
        utf8
    }

    fn offset_to_utf16(&self, offset: usize) -> usize {
        let mut utf16 = 0;
        let mut utf8 = 0;
        for ch in self.content.chars() {
            if utf8 >= offset {
                break;
            }
            utf8 += ch.len_utf8();
            utf16 += ch.len_utf16();
        }
        utf16
    }

    fn range_to_utf16(&self, r: &Range<usize>) -> Range<usize> {
        self.offset_to_utf16(r.start)..self.offset_to_utf16(r.end)
    }

    fn range_from_utf16(&self, r: &Range<usize>) -> Range<usize> {
        self.offset_from_utf16(r.start)..self.offset_from_utf16(r.end)
    }

    /// Map a content offset to the offset in the displayed (possibly masked) line text
    fn display_offset(&self, line_start: usize, offset: usize) -> usize {
        if self.password { self.content[line_start..offset].chars().count() * MASK.len_utf8() } else { offset - line_start }
    }

    fn content_offset(&self, line_start: usize, display: usize) -> usize {
        if !self.password {
            return line_start + display;
        }
        let n = display / MASK.len_utf8();
        self.content[line_start..].char_indices().nth(n).map_or(self.content.len(), |(i, _)| line_start + i)
    }

    // ----- geometry

    fn position_of(&self, offset: usize) -> Option<(usize, Pixels)> {
        let layout = self.layout.as_ref()?;
        let idx = layout.lines.iter().rposition(|(start, _)| *start <= offset)?;
        let (start, line) = &layout.lines[idx];
        Some((idx, line.x_for_index(self.display_offset(*start, offset))))
    }

    fn index_for_point(&self, p: Point<Pixels>) -> usize {
        let Some(layout) = self.layout.as_ref() else { return 0 };
        if layout.lines.is_empty() {
            return 0;
        }
        let row = ((p.y - layout.bounds.top()) / layout.line_height).floor().max(0.0) as usize;
        let row = row.min(layout.lines.len() - 1);
        let (start, line) = &layout.lines[row];
        let x = p.x - layout.bounds.left() + self.scroll_x;
        self.content_offset(*start, line.closest_index_for_x(x))
    }

    // ----- selection

    fn move_to(&mut self, offset: usize, window: &Window, cx: &mut Context<Self>) {
        self.selected = offset..offset;
        self.reversed = false;
        self.goal_x = None;
        window.notify_text_selection_changed(&self.focus);
        self.wake_caret(cx);
        cx.notify();
    }

    fn select_to(&mut self, offset: usize, window: &Window, cx: &mut Context<Self>) {
        if self.reversed {
            self.selected.start = offset
        } else {
            self.selected.end = offset
        }
        if self.selected.end < self.selected.start {
            self.reversed = !self.reversed;
            self.selected = self.selected.end..self.selected.start;
        }
        window.notify_text_selection_changed(&self.focus);
        self.wake_caret(cx);
        cx.notify();
    }

    /// Offset one line up or down from the cursor, keeping the goal column
    fn vertical(&mut self, down: bool) -> Option<usize> {
        let (row, x) = self.position_of(self.cursor())?;
        let goal = *self.goal_x.get_or_insert(x);
        let layout = self.layout.as_ref()?;
        let target = if down { row + 1 } else { row.checked_sub(1)? };
        let (start, line) = layout.lines.get(target)?;
        Some(self.content_offset(*start, line.closest_index_for_x(goal)))
    }

    // ----- editing

    fn snapshot(&mut self) {
        self.undo.push(Snapshot { content: self.content.clone(), selected: self.selected.clone() });
        if self.undo.len() > HISTORY {
            self.undo.remove(0);
        }
        self.redo.clear();
    }

    fn insert_allowed(&self, range: &Range<usize>, text: &str) -> String {
        let mut text = if self.multiline { text.replace("\r\n", "\n") } else { text.replace(['\n', '\r'], " ") };
        if let Some(max) = self.max_chars {
            let kept = self.content.chars().count() - self.content[range.clone()].chars().count();
            text = text.chars().take(max.saturating_sub(kept)).collect();
        }
        text
    }

    fn replace(&mut self, range: Range<usize>, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        if self.disabled {
            return;
        }
        let text = self.insert_allowed(&range, text);
        self.content.replace_range(range.clone(), &text);
        let end = range.start + text.len();
        self.selected = end..end;
        self.reversed = false;
        self.marked = None;
        self.goal_x = None;
        window.notify_text_input_changed(&self.focus);
        self.wake_caret(cx);
        cx.emit(TextInputEvent::Changed);
        cx.notify();
    }

    fn delete_to(&mut self, offset: usize, window: &mut Window, cx: &mut Context<Self>) {
        if self.selected.is_empty() {
            let c = self.cursor();
            if offset == c {
                return;
            }
            self.selected = c.min(offset)..c.max(offset);
        }
        self.snapshot();
        self.replace(self.selected.clone(), "", window, cx);
    }

    fn backspace(&mut self, _: &Backspace, w: &mut Window, cx: &mut Context<Self>) {
        let to = self.prev_boundary(self.cursor());
        self.delete_to(to, w, cx);
    }

    fn delete(&mut self, _: &Delete, w: &mut Window, cx: &mut Context<Self>) {
        let to = self.next_boundary(self.cursor());
        self.delete_to(to, w, cx);
    }

    fn delete_word_left(&mut self, _: &DeleteWordLeft, w: &mut Window, cx: &mut Context<Self>) {
        let to = self.prev_word(self.cursor());
        self.delete_to(to, w, cx);
    }

    fn delete_word_right(&mut self, _: &DeleteWordRight, w: &mut Window, cx: &mut Context<Self>) {
        let to = self.next_word(self.cursor());
        self.delete_to(to, w, cx);
    }

    fn left(&mut self, _: &Left, w: &mut Window, cx: &mut Context<Self>) {
        let to = if self.selected.is_empty() { self.prev_boundary(self.cursor()) } else { self.selected.start };
        self.move_to(to, w, cx);
    }

    fn right(&mut self, _: &Right, w: &mut Window, cx: &mut Context<Self>) {
        let to = if self.selected.is_empty() { self.next_boundary(self.cursor()) } else { self.selected.end };
        self.move_to(to, w, cx);
    }

    fn up(&mut self, _: &Up, w: &mut Window, cx: &mut Context<Self>) {
        let goal = self.goal_x;
        let to = self.vertical(false).unwrap_or(0);
        self.move_to(to, w, cx);
        self.goal_x = goal.or(self.goal_x);
    }

    fn down(&mut self, _: &Down, w: &mut Window, cx: &mut Context<Self>) {
        let len = self.content.len();
        let to = self.vertical(true).unwrap_or(len);
        let goal = self.goal_x;
        self.move_to(to, w, cx);
        self.goal_x = goal;
    }

    fn word_left(&mut self, _: &WordLeft, w: &mut Window, cx: &mut Context<Self>) {
        let to = self.prev_word(self.cursor());
        self.move_to(to, w, cx);
    }

    fn word_right(&mut self, _: &WordRight, w: &mut Window, cx: &mut Context<Self>) {
        let to = self.next_word(self.cursor());
        self.move_to(to, w, cx);
    }

    fn select_left(&mut self, _: &SelectLeft, w: &mut Window, cx: &mut Context<Self>) {
        let to = self.prev_boundary(self.cursor());
        self.select_to(to, w, cx);
    }

    fn select_right(&mut self, _: &SelectRight, w: &mut Window, cx: &mut Context<Self>) {
        let to = self.next_boundary(self.cursor());
        self.select_to(to, w, cx);
    }

    fn select_up(&mut self, _: &SelectUp, w: &mut Window, cx: &mut Context<Self>) {
        let to = self.vertical(false).unwrap_or(0);
        self.select_to(to, w, cx);
    }

    fn select_down(&mut self, _: &SelectDown, w: &mut Window, cx: &mut Context<Self>) {
        let len = self.content.len();
        let to = self.vertical(true).unwrap_or(len);
        self.select_to(to, w, cx);
    }

    fn select_word_left(&mut self, _: &SelectWordLeft, w: &mut Window, cx: &mut Context<Self>) {
        let to = self.prev_word(self.cursor());
        self.select_to(to, w, cx);
    }

    fn select_word_right(&mut self, _: &SelectWordRight, w: &mut Window, cx: &mut Context<Self>) {
        let to = self.next_word(self.cursor());
        self.select_to(to, w, cx);
    }

    fn select_all(&mut self, _: &SelectAll, w: &mut Window, cx: &mut Context<Self>) {
        self.move_to(0, w, cx);
        self.select_to(self.content.len(), w, cx);
    }

    fn home(&mut self, _: &Home, w: &mut Window, cx: &mut Context<Self>) {
        let to = self.line_range(self.cursor()).start;
        self.move_to(to, w, cx);
    }

    fn end(&mut self, _: &End, w: &mut Window, cx: &mut Context<Self>) {
        let to = self.line_range(self.cursor()).end;
        self.move_to(to, w, cx);
    }

    fn select_home(&mut self, _: &SelectHome, w: &mut Window, cx: &mut Context<Self>) {
        let to = self.line_range(self.cursor()).start;
        self.select_to(to, w, cx);
    }

    fn select_end(&mut self, _: &SelectEnd, w: &mut Window, cx: &mut Context<Self>) {
        let to = self.line_range(self.cursor()).end;
        self.select_to(to, w, cx);
    }

    fn enter(&mut self, _: &Enter, w: &mut Window, cx: &mut Context<Self>) {
        if self.multiline {
            self.snapshot();
            self.replace(self.selected.clone(), "\n", w, cx);
        } else {
            cx.emit(TextInputEvent::Submitted);
        }
    }

    fn paste(&mut self, _: &Paste, w: &mut Window, cx: &mut Context<Self>) {
        if let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) {
            self.snapshot();
            self.replace(self.selected.clone(), &text, w, cx);
        }
    }

    fn copy(&mut self, _: &Copy, _: &mut Window, cx: &mut Context<Self>) {
        // Never copy a masked password
        if !self.selected.is_empty() && !self.password {
            cx.write_to_clipboard(ClipboardItem::new_string(self.content[self.selected.clone()].to_string()));
        }
    }

    fn cut(&mut self, _: &Cut, w: &mut Window, cx: &mut Context<Self>) {
        if !self.selected.is_empty() && !self.password {
            cx.write_to_clipboard(ClipboardItem::new_string(self.content[self.selected.clone()].to_string()));
            self.snapshot();
            self.replace(self.selected.clone(), "", w, cx);
        }
    }

    fn undo(&mut self, _: &Undo, w: &mut Window, cx: &mut Context<Self>) {
        if let Some(s) = self.undo.pop() {
            self.redo.push(Snapshot { content: self.content.clone(), selected: self.selected.clone() });
            self.restore(s, w, cx);
        }
    }

    fn redo(&mut self, _: &Redo, w: &mut Window, cx: &mut Context<Self>) {
        if let Some(s) = self.redo.pop() {
            self.undo.push(Snapshot { content: self.content.clone(), selected: self.selected.clone() });
            self.restore(s, w, cx);
        }
    }

    fn restore(&mut self, s: Snapshot, w: &mut Window, cx: &mut Context<Self>) {
        self.content = s.content;
        self.selected = s.selected;
        self.reversed = false;
        self.marked = None;
        w.notify_text_input_changed(&self.focus);
        cx.emit(TextInputEvent::Changed);
        cx.notify();
    }

    fn on_mouse_down(&mut self, e: &MouseDownEvent, w: &mut Window, cx: &mut Context<Self>) {
        if self.disabled {
            return;
        }
        self.focus(w, cx);
        w.request_virtual_keyboard();
        let at = self.index_for_point(e.position);
        match e.click_count {
            2 => {
                let r = self.word_at(at);
                self.move_to(r.start, w, cx);
                self.select_to(r.end, w, cx);
            }
            n if n >= 3 => {
                let r = if self.multiline { self.line_range(at) } else { 0..self.content.len() };
                self.move_to(r.start, w, cx);
                self.select_to(r.end, w, cx);
            }
            _ => {
                self.selecting = true;
                if e.modifiers.shift { self.select_to(at, w, cx) } else { self.move_to(at, w, cx) }
            }
        }
    }

    fn on_mouse_up(&mut self, _: &MouseUpEvent, _: &mut Window, _: &mut Context<Self>) {
        self.selecting = false;
    }

    fn on_mouse_move(&mut self, e: &MouseMoveEvent, w: &mut Window, cx: &mut Context<Self>) {
        if self.selecting {
            let at = self.index_for_point(e.position);
            self.select_to(at, w, cx);
        }
    }

    /// The editable area; the caller provides text style (size, color, font) through its parent
    pub fn element(this: &Entity<Self>, id: ElementId, cx: &App) -> impl IntoElement + use<> {
        let me = this.read(cx);
        Self::build(this, id, me, None, None)
    }

    pub(crate) fn labelled_element(
        this: &Entity<Self>,
        id: ElementId,
        label: Option<SharedString>,
        description: Option<SharedString>,
        cx: &App,
    ) -> impl IntoElement + use<> {
        Self::build(this, id, this.read(cx), label, description)
    }

    fn build(
        this: &Entity<Self>,
        id: ElementId,
        input: &Self,
        label: Option<SharedString>,
        description: Option<SharedString>,
    ) -> gpui::Stateful<gpui::Div> {
        let role = if input.password {
            gpui::Role::PasswordInput
        } else if input.multiline {
            gpui::Role::MultilineTextInput
        } else {
            gpui::Role::TextInput
        };
        let mut base = div().id(id).role(role).aria_placeholder(input.placeholder.clone());
        if let Some(label) = label {
            base = base.aria_label(label);
        }
        if let Some(description) = description {
            base = base.aria_description(description);
        }
        if !input.password {
            base = base.aria_value(input.content.clone());
        }
        if input.disabled {
            return super::interaction::a11y_disabled(base).w_full().min_w_0().overflow_hidden().child(TextElement { input: this.clone() });
        }
        let editable = this.clone();
        let el = base
            .on_a11y_action(gpui::accesskit::Action::SetValue, move |data, window, cx| {
                if let Some(gpui::accesskit::ActionData::Value(text)) = data {
                    editable.update(cx, |input, cx| input.replace(0..input.content.len(), text, window, cx));
                }
            })
            .key_context(CONTEXT)
            .track_focus(&input.focus)
            .cursor(CursorStyle::IBeam)
            .w_full()
            .min_w_0()
            .overflow_hidden()
            .on_action(window_listener(this, Self::backspace))
            .on_action(window_listener(this, Self::delete))
            .on_action(window_listener(this, Self::delete_word_left))
            .on_action(window_listener(this, Self::delete_word_right))
            .on_action(window_listener(this, Self::left))
            .on_action(window_listener(this, Self::right))
            .on_action(window_listener(this, Self::word_left))
            .on_action(window_listener(this, Self::word_right))
            .on_action(window_listener(this, Self::select_left))
            .on_action(window_listener(this, Self::select_right))
            .on_action(window_listener(this, Self::select_word_left))
            .on_action(window_listener(this, Self::select_word_right))
            .on_action(window_listener(this, Self::select_all))
            .on_action(window_listener(this, Self::home))
            .on_action(window_listener(this, Self::end))
            .on_action(window_listener(this, Self::select_home))
            .on_action(window_listener(this, Self::select_end))
            .on_action(window_listener(this, Self::enter))
            .on_action(window_listener(this, Self::paste))
            .on_action(window_listener(this, Self::copy))
            .on_action(window_listener(this, Self::cut))
            .on_action(window_listener(this, Self::undo))
            .on_action(window_listener(this, Self::redo))
            .on_mouse_down(MouseButton::Left, window_listener(this, Self::on_mouse_down))
            .on_mouse_up(MouseButton::Left, window_listener(this, Self::on_mouse_up))
            .on_mouse_up_out(MouseButton::Left, window_listener(this, Self::on_mouse_up))
            .on_mouse_move(window_listener(this, Self::on_mouse_move));
        let el = if input.multiline {
            el.on_action(window_listener(this, Self::up))
                .on_action(window_listener(this, Self::down))
                .on_action(window_listener(this, Self::select_up))
                .on_action(window_listener(this, Self::select_down))
        } else {
            el
        };
        el.child(TextElement { input: this.clone() })
    }
}

impl gpui::Render for TextInput {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let id = ElementId::View(cx.entity_id());
        Self::build(&cx.entity(), id, self, None, None)
    }
}

/// `cx.listener` for an entity the caller does not render itself
fn window_listener<T: 'static, E: ?Sized>(
    entity: &Entity<T>,
    f: impl Fn(&mut T, &E, &mut Window, &mut Context<T>) + 'static,
) -> impl Fn(&E, &mut Window, &mut App) + 'static {
    let entity = entity.downgrade();
    move |e, window, cx| {
        entity.update(cx, |this, cx| f(this, e, window, cx)).ok();
    }
}

impl EntityInputHandler for TextInput {
    fn text_for_range(
        &mut self,
        range_utf16: Range<usize>,
        actual: &mut Option<Range<usize>>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<String> {
        let range = self.range_from_utf16(&range_utf16);
        actual.replace(self.range_to_utf16(&range));
        Some(self.content[range].to_string())
    }

    fn selected_text_range(&mut self, _: bool, _: &mut Window, _: &mut Context<Self>) -> Option<UTF16Selection> {
        Some(UTF16Selection { range: self.range_to_utf16(&self.selected), reversed: self.reversed })
    }

    fn set_selected_text_range(&mut self, range_utf16: Range<usize>, w: &mut Window, cx: &mut Context<Self>) {
        self.selected = self.range_from_utf16(&range_utf16);
        self.reversed = false;
        w.notify_text_selection_changed(&self.focus);
        cx.notify();
    }

    fn text_length_utf16(&mut self, _: &mut Window, _: &mut Context<Self>) -> Option<usize> {
        Some(self.content.encode_utf16().count())
    }

    fn marked_text_range(&self, _: &mut Window, _: &mut Context<Self>) -> Option<Range<usize>> {
        self.marked.as_ref().map(|r| self.range_to_utf16(r))
    }

    fn unmark_text(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if let Some(range) = self.marked.clone() {
            let text = self.content[range.clone()].to_owned();
            self.replace(range, &text, w, cx);
        }
    }

    fn replace_text_in_range(&mut self, range_utf16: Option<Range<usize>>, text: &str, w: &mut Window, cx: &mut Context<Self>) {
        let range = range_utf16.as_ref().map(|r| self.range_from_utf16(r)).or(self.marked.clone()).unwrap_or(self.selected.clone());
        // Committing a composition replaces the marked text; snapshot the text before it
        if self.marked.is_none() {
            self.snapshot();
        }
        self.replace(range, text, w, cx);
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        range_utf16: Option<Range<usize>>,
        text: &str,
        new_selected_utf16: Option<Range<usize>>,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.disabled {
            return;
        }
        let range = range_utf16.as_ref().map(|r| self.range_from_utf16(r)).or(self.marked.clone()).unwrap_or(self.selected.clone());
        if self.marked.is_none() {
            self.snapshot();
        }
        self.content.replace_range(range.clone(), text);
        self.marked = (!text.is_empty()).then(|| range.start..range.start + text.len());
        let start16 = self.offset_to_utf16(range.start);
        let len16 = text.encode_utf16().count();
        self.selected = new_selected_utf16
            .map(|s| self.range_from_utf16(&(start16 + s.start.min(len16)..start16 + s.end.min(len16))))
            .unwrap_or_else(|| range.start + text.len()..range.start + text.len());
        self.reversed = false;
        w.notify_text_input_changed(&self.focus);
        self.wake_caret(cx);
        cx.notify();
    }

    fn bounds_for_range(
        &mut self,
        range_utf16: Range<usize>,
        _bounds: Bounds<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        let range = self.range_from_utf16(&range_utf16);
        let (row, x0) = self.position_of(range.start)?;
        let (_, x1) = self.position_of(range.end).unwrap_or((row, x0));
        let layout = self.layout.as_ref()?;
        let top = layout.bounds.top() + layout.line_height * row as f32;
        let left = layout.bounds.left() - self.scroll_x;
        Some(Bounds::from_corners(point(left + x0, top), point(left + x1.max(x0), top + layout.line_height)))
    }

    fn selection_bounds_for_range(
        &mut self,
        range_utf16: Range<usize>,
        bounds: Bounds<Pixels>,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<Bounds<Pixels>> {
        self.bounds_for_range(range_utf16, bounds, w, cx).into_iter().collect()
    }

    fn character_index_for_point(&mut self, p: Point<Pixels>, _: &mut Window, _: &mut Context<Self>) -> Option<usize> {
        self.layout.as_ref()?;
        Some(self.offset_to_utf16(self.index_for_point(p)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::TestAppContext;

    fn with_input(cx: &mut TestAppContext, text: &str, f: impl FnOnce(&mut TextInput, &mut Window, &mut Context<TextInput>)) {
        cx.update(|cx| cx.set_global(crate::core::theme::Theme::default()));
        let window = cx.add_window(|window, cx| {
            let mut input = TextInput::new(window, cx);
            input.content = text.to_string();
            input
        });
        window.update(cx, |input, window, cx| f(input, window, cx)).unwrap();
    }

    /// Every binding must parse; `KeyBinding::new` panics at startup otherwise
    #[gpui::test]
    fn all_key_bindings_parse(cx: &mut TestAppContext) {
        cx.update(|cx| {
            bind_keys(cx);
            crate::bind_focus_keys(cx);
        });
    }

    #[gpui::test]
    fn word_and_grapheme_boundaries(cx: &mut TestAppContext) {
        with_input(cx, "héllo wörld 中文", |input, _, _| {
            assert_eq!(input.next_boundary(1), 3, "é is two bytes");
            assert_eq!(input.next_word(0), 6);
            // UAX #29 treats each CJK ideograph as a word, so word-left from the end stops before 文
            assert_eq!(input.prev_word(input.content.len()), "héllo wörld 中".len());
            assert_eq!(input.prev_word("héllo wörld 中".len()), "héllo wörld ".len());
            assert_eq!(input.word_at(2), 0..6);
        });
    }

    #[gpui::test]
    fn ime_composition_then_commit(cx: &mut TestAppContext) {
        with_input(cx, "ab", |input, window, cx| {
            input.selected = 1..1;
            input.replace_and_mark_text_in_range(None, "zhong", Some(5..5), window, cx);
            assert_eq!(input.content, "azhongb");
            assert_eq!(input.marked, Some(1..6));
            input.replace_text_in_range(None, "中", window, cx);
            assert_eq!(input.content, "a中b");
            assert_eq!(input.marked, None);
            assert_eq!(input.selected, 4..4);
        });
    }

    #[gpui::test]
    fn ime_unmark_commits_with_limit_notification_and_undo(cx: &mut TestAppContext) {
        let changes = std::rc::Rc::new(std::cell::Cell::new(0));
        cx.update(|cx| cx.set_global(crate::core::theme::Theme::default()));
        let window = cx.add_window(TextInput::new);
        let observed = changes.clone();
        let _subscription = window
            .update(cx, |_, _, cx| {
                cx.subscribe_self(move |_, event: &TextInputEvent, _| {
                    if matches!(event, TextInputEvent::Changed) {
                        observed.set(observed.get() + 1);
                    }
                })
            })
            .unwrap();
        window
            .update(cx, |input, window, cx| {
                input.set_max_chars(Some(1));
                input.replace_and_mark_text_in_range(None, "中文", Some(2..2), window, cx);
                assert_eq!(input.text(), "中文");
                input.unmark_text(window, cx);
                assert_eq!(input.text(), "中");
                assert_eq!(input.marked, None);
                assert_eq!(input.selected, 3..3);
                input.unmark_text(window, cx);
                input.undo(&Undo, window, cx);
                assert_eq!(input.text(), "");
            })
            .unwrap();
        assert_eq!(changes.get(), 2, "only the commit and undo emit Changed");
    }

    #[gpui::test]
    fn undo_redo_and_length_limit(cx: &mut TestAppContext) {
        with_input(cx, "", |input, window, cx| {
            input.max_chars = Some(3);
            input.replace_text_in_range(None, "abcdef", window, cx);
            assert_eq!(input.content, "abc");
            input.undo(&Undo, window, cx);
            assert_eq!(input.content, "");
            input.redo(&Redo, window, cx);
            assert_eq!(input.content, "abc");
        });
    }

    #[gpui::test]
    fn single_line_flattens_newlines_and_password_maps_offsets(cx: &mut TestAppContext) {
        with_input(cx, "", |input, window, cx| {
            input.replace_text_in_range(None, "a\nb", window, cx);
            assert_eq!(input.content, "a b");
            input.password = true;
            assert_eq!(input.display_offset(0, 2), 2 * MASK.len_utf8());
            assert_eq!(input.content_offset(0, 2 * MASK.len_utf8()), 2);
        });
    }
}
