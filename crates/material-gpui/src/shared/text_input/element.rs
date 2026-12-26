//! Text shaping, scrolling and painting for an input entity

use gpui::{
    App, Bounds, Element, ElementId, ElementInputHandler, Entity, GlobalElementId, LayoutId, Pixels, ShapedLine, Style, TextRun,
    UnderlineStyle, Window, fill, point, px, relative, size,
};

use super::{Layout, MASK, SELECTION_OPACITY, TextInput};
use crate::core::theme::ActiveTheme;
use crate::core::tokens::ColorRole;

pub(super) struct TextElement {
    pub(super) input: Entity<TextInput>,
}

pub(super) struct Prepaint {
    lines: Vec<(usize, ShapedLine)>,
    line_height: Pixels,
    quads: Vec<gpui::PaintQuad>,
    caret: Option<gpui::PaintQuad>,
    placeholder: Option<ShapedLine>,
    scroll_x: Pixels,
}

impl Element for TextElement {
    type RequestLayoutState = ();
    type PrepaintState = Prepaint;

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&gpui::InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        let lines = self.input.read(cx).content.split('\n').count().max(1);
        let mut style = Style::default();
        style.size.width = relative(1.).into();
        style.size.height = (window.line_height() * lines as f32).into();
        (window.request_layout(style, [], cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&gpui::InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) -> Prepaint {
        let theme = cx.theme();
        let caret_color = theme.color(ColorRole::Primary);
        let selection_color = theme.color(ColorRole::Primary).opacity(SELECTION_OPACITY);
        let placeholder_color = theme.color(ColorRole::OnSurfaceVariant);
        let input = self.input.read(cx);
        let style = window.text_style();
        let font_size = style.font_size.to_pixels(window.rem_size());
        let line_height = window.line_height();
        let run =
            |len: usize, color| TextRun { len, font: style.font(), color, background_color: None, underline: None, strikethrough: None };

        let mut lines = Vec::new();
        let mut start = 0;
        for raw in input.content.split('\n') {
            let shown: String = if input.password { std::iter::repeat_n(MASK, raw.chars().count()).collect() } else { raw.to_string() };
            let end = start + raw.len();
            let mut runs = vec![run(shown.len(), style.color)];
            if let Some(m) = input.marked.as_ref().filter(|m| m.start >= start && m.end <= end) {
                let (a, b) = (input.display_offset(start, m.start), input.display_offset(start, m.end));
                let underline = Some(UnderlineStyle { color: Some(style.color), thickness: px(1.0), wavy: false });
                runs = vec![run(a, style.color), TextRun { underline, ..run(b - a, style.color) }, run(shown.len() - b, style.color)];
                runs.retain(|r| r.len > 0);
            }
            let line = window.text_system().shape_line(shown.into(), font_size, &runs, None);
            lines.push((start, line));
            start = end + 1;
        }
        let placeholder = (input.content.is_empty() && !input.placeholder.is_empty()).then(|| {
            window.text_system().shape_line(input.placeholder.clone(), font_size, &[run(input.placeholder.len(), placeholder_color)], None)
        });

        let x_of = |offset: usize| -> (usize, Pixels) {
            let row = lines.iter().rposition(|(s, _)| *s <= offset).unwrap_or(0);
            let (s, l) = &lines[row];
            (row, l.x_for_index(input.display_offset(*s, offset)))
        };
        // Keep the caret visible in a single-line input by scrolling horizontally
        let (caret_row, caret_x) = x_of(input.cursor());
        let mut scroll_x = input.scroll_x;
        if !input.multiline {
            let width = bounds.size.width - px(2.0);
            if caret_x - scroll_x > width {
                scroll_x = caret_x - width;
            }
            if caret_x < scroll_x {
                scroll_x = caret_x;
            }
            let line_width = lines.first().map_or(px(0.0), |(_, l)| l.width());
            scroll_x = scroll_x.min((line_width - width).max(px(0.0))).max(px(0.0));
        } else {
            scroll_x = px(0.0);
        }
        let origin = |row: usize, x: Pixels| point(bounds.left() + x - scroll_x, bounds.top() + line_height * row as f32);

        let mut quads = Vec::new();
        let caret = if input.selected.is_empty() {
            let focused = input.focus.is_focused(window);
            (focused && !input.disabled && (input.blink_on || cx.reduce_motion()))
                .then(|| fill(Bounds::new(origin(caret_row, caret_x), size(px(2.0), line_height)), caret_color))
        } else {
            let (r0, x0) = x_of(input.selected.start);
            let (r1, x1) = x_of(input.selected.end);
            for (row, (_, line)) in lines.iter().enumerate().take(r1 + 1).skip(r0) {
                let a = if row == r0 { x0 } else { px(0.0) };
                let b = if row == r1 { x1 } else { line.width() + px(4.0) };
                quads.push(fill(Bounds::from_corners(origin(row, a), origin(row, b) + point(px(0.0), line_height)), selection_color));
            }
            None
        };
        Prepaint { lines, line_height, quads, caret, placeholder, scroll_x }
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&gpui::InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        state: &mut Prepaint,
        window: &mut Window,
        cx: &mut App,
    ) {
        let input = self.input.read(cx);
        if !input.disabled {
            let focus = input.focus.clone();
            window.handle_input(&focus, ElementInputHandler::new(bounds, self.input.clone()), cx);
        }
        window.with_content_mask(Some(gpui::ContentMask { bounds }), |window| {
            for q in state.quads.drain(..) {
                window.paint_quad(q);
            }
            if let Some(p) = state.placeholder.take() {
                let _ = p.paint(bounds.origin, state.line_height, gpui::TextAlign::Left, None, window, cx);
            }
            for (row, (_, line)) in state.lines.iter().enumerate() {
                let o = point(bounds.left() - state.scroll_x, bounds.top() + state.line_height * row as f32);
                let _ = line.paint(o, state.line_height, gpui::TextAlign::Left, None, window, cx);
            }
            if let Some(c) = state.caret.take() {
                window.paint_quad(c);
            }
        });
        let lines = std::mem::take(&mut state.lines);
        let (line_height, scroll_x) = (state.line_height, state.scroll_x);
        self.input.update(cx, |input, _| {
            input.layout = Some(Layout { lines, bounds, line_height });
            input.scroll_x = scroll_x;
        });
    }
}
