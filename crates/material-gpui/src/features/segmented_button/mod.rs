//! Segmented buttons, single or multi select
//!
//! Spec: <https://m3.material.io/components/segmented-buttons/specs>
//!
//! A baseline component. Expressive guidance recommends a connected button group instead, which
//! lives in `button_group`; segmented buttons render the same in both styles

mod style;

use std::rc::Rc;

use gpui::{App, ClickEvent, ElementId, IntoElement, ParentElement, RenderOnce, SharedString, Styled, Window, div, prelude::*, px};

use crate::core::motion::{TimedSpec, curve, settle};
use crate::core::theme::ActiveTheme;
use crate::core::tokens::{ColorRole, Corners, MotionKey, outlined_segmented_button as seg};
use crate::shared::icon::{Icon, IconName, symbol};
use crate::shared::interaction::{ClickHandler, Outline, Surface, child_id, interactive, use_state};
use crate::shared::text::Typeset;
use crate::shared::tween::DualTrack;

use style::*;

pub struct Segment {
    label: SharedString,
    icon: Option<IconName>,
    selected: bool,
    disabled: bool,
    on_click: Option<ClickHandler>,
}

impl Segment {
    pub fn new(label: impl Into<SharedString>, selected: bool) -> Self {
        Self { label: label.into(), icon: None, selected, disabled: false, on_click: None }
    }

    /// Icon shown when unselected; selected segments show a check mark instead
    pub fn icon(mut self, icon: impl Into<IconName>) -> Self {
        self.icon = Some(icon.into());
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

#[derive(IntoElement)]
pub struct SegmentedButtons {
    id: ElementId,
    segments: Vec<Segment>,
}

impl SegmentedButtons {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self { id: id.into(), segments: Vec::new() }
    }

    pub fn segment(mut self, segment: Segment) -> Self {
        self.segments.push(segment);
        self
    }
}

impl RenderOnce for SegmentedButtons {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme().clone();
        let style = theme.style;
        let c = |r: ColorRole| theme.color(r);
        let outline = c(seg::OUTLINE_COLOR);
        let disabled_outline = c(seg::DISABLED_OUTLINE_COLOR).opacity(seg::DISABLED_OUTLINE_OPACITY);
        let selected_fg = c(seg::SELECTED_LABEL_TEXT_COLOR);
        let fg = c(seg::UNSELECTED_LABEL_TEXT_COLOR);
        let disabled_fg = c(seg::DISABLED_LABEL_TEXT_COLOR).opacity(seg::DISABLED_LABEL_TEXT_OPACITY);
        let ring = c(ColorRole::Secondary);
        let typography = theme.typography.clone();
        let h = seg::CONTAINER_HEIGHT;
        let n = self.segments.len();
        let handles: Rc<[Option<gpui::FocusHandle>]> = self
            .segments
            .iter()
            .enumerate()
            .map(|(i, s)| (!s.disabled).then(|| use_state(&child_id(&self.id, i.to_string()), window, cx).read(cx).focus.clone()))
            .collect();
        let spec = TimedSpec::symmetric(SELECT_MS, curve::FAST_OUT_SLOW_IN);

        let mut row = div().id(self.id.clone()).role(gpui::Role::Group).flex().items_center();
        for (i, s) in self.segments.into_iter().enumerate() {
            let id = child_id(&self.id, i.to_string());
            let anim = window.use_keyed_state(child_id(&id, "select"), cx, |_, _| DualTrack::at(if s.selected { 1.0 } else { 0.0 }));
            if anim.update(cx, |a, cx| a.advance(style, if s.selected { 1.0 } else { 0.0 }, MotionKey::FastEffects, settle::FADE, spec, cx))
            {
                window.request_animation_frame();
            }
            let t = anim.read(cx).value().clamp(0.0, 1.0);
            let full = f32::INFINITY;
            let corners = Corners::new(
                if i == 0 { full } else { 0.0 },
                if i + 1 == n { full } else { 0.0 },
                if i + 1 == n { full } else { 0.0 },
                if i == 0 { full } else { 0.0 },
            );
            let content = if s.disabled {
                disabled_fg
            } else if s.selected {
                selected_fg
            } else {
                fg
            };
            let bg = segment_background(&theme, s.disabled, t);
            let label_name = if !s.label.is_empty() {
                s.label.clone()
            } else {
                s.icon.as_ref().map(|i| i.0.replace('_', " ").into()).unwrap_or_default()
            };
            let mut el = div()
                .id(id.clone())
                .role(gpui::Role::Button)
                .aria_label(label_name)
                .aria_toggled(if s.selected { gpui::Toggled::True } else { gpui::Toggled::False })
                .flex_1()
                .flex()
                .items_center()
                .justify_center()
                .gap(px(ICON_LABEL_SPACE))
                .h(px(h))
                .px(px(SIDE_SPACE))
                .bg(bg)
                .text_color(content)
                .typeset(seg::LABEL_TEXT_FONT, &typography);
            // Each segment strokes its whole outline; neighbours overlap by the outline width so
            // the shared edge is drawn once in place
            if i > 0 {
                el = el.ml(px(-seg::OUTLINE_WIDTH));
            }
            let line = Outline::new(if s.disabled { disabled_outline } else { outline }, seg::OUTLINE_WIDTH);
            let icon = if s.selected { Some(IconName::from(symbol::CHECK)) } else { s.icon };
            if let Some(icon) = icon {
                el = el.child(Icon::new(icon).size(seg::ICON_SIZE));
            }
            if !s.label.is_empty() {
                el = el.child(s.label);
            }
            if !s.disabled {
                el = el.cursor_pointer();
                if let Some(f) = s.on_click {
                    el = el.on_click(move |e, w, cx| f(e, w, cx));
                }
                let handles = handles.clone();
                el = el.on_key_down(move |e, w, cx| {
                    if e.keystroke.modifiers.modified() || n <= 1 {
                        return;
                    }
                    let target = match e.keystroke.key.as_str() {
                        "left" => (1..n).find_map(|d| handles[(i + n - d) % n].clone()),
                        "right" => (1..n).find_map(|d| handles[(i + d) % n].clone()),
                        "home" => handles.iter().find_map(Clone::clone),
                        "end" => handles.iter().rev().find_map(Clone::clone),
                        _ => return,
                    };
                    if let Some(h) = target {
                        w.focus(&h, cx);
                        cx.stop_propagation();
                    }
                });
            }
            let surface = Surface {
                style,
                layer: content,
                corners,
                pressed: None,
                height: h,
                disabled: s.disabled,
                focus_ring: Some(ring),
                elevation: None,
                outline: Some(line),
            };
            row = row.child(interactive(el, id, surface, window, cx));
        }
        row
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::theme::Theme;

    #[test]
    fn disabled_selected_segment_uses_disabled_container() {
        let theme = Theme::default();
        assert_eq!(segment_background(&theme, false, 0.0).a, 0.0);
        assert_eq!(segment_background(&theme, true, 0.0).a, 0.0);
        assert_eq!(segment_background(&theme, false, 1.0), theme.color(seg::SELECTED_CONTAINER_COLOR));
        let disabled_sel = segment_background(&theme, true, 1.0);
        let expected = theme.color(ColorRole::OnSurface).opacity(0.12);
        assert_eq!(disabled_sel, expected);
    }

    #[test]
    fn icon_only_segment_supports_empty_label() {
        let seg = Segment::new("", false).icon(symbol::CHECK).disabled(true);
        assert!(seg.label.is_empty());
        assert!(seg.icon.is_some());
        assert!(seg.disabled);
    }
}
