//! Badges: a small dot or a large badge with a count or short label
//!
//! Spec: <https://m3.material.io/components/badges/specs>
//! Flutter reference: <https://github.com/flutter/flutter/blob/3.50.3/packages/flutter/lib/src/material/badge.dart>

mod style;

use gpui::{AnyElement, App, ElementId, IntoElement, ParentElement, RenderOnce, SharedString, Styled, Window, div, px};

use crate::core::motion::{TimedSpec, curve, settle};
use crate::core::theme::ActiveTheme;
use crate::core::tokens::{MotionKey, badge as b, motion};
use crate::shared::interaction::child_id;
use crate::shared::text::Typeset;
use crate::shared::tween::DualTrack;

use style::*;

#[derive(IntoElement, Clone)]
pub struct Badge {
    id: Option<ElementId>,
    label: Option<SharedString>,
    visible: bool,
}

impl Badge {
    /// A 6 dp dot
    pub fn dot() -> Self {
        Self { id: None, label: None, visible: true }
    }

    /// A count, shown as "999+" above 999
    pub fn count(n: u32) -> Self {
        Self { id: None, label: Some(if n > 999 { "999+".into() } else { n.to_string().into() }), visible: true }
    }

    pub fn label(label: impl Into<SharedString>) -> Self {
        Self { id: None, label: Some(label.into()), visible: true }
    }

    /// Give the badge a stable id to enable dual-track animated show/hide via [`Badge::visible`]
    pub fn id(mut self, id: impl Into<ElementId>) -> Self {
        self.id = Some(id.into());
        self
    }

    /// Whether the badge is visible (matches Flutter `Badge.isLabelVisible`)
    pub fn visible(mut self, visible: bool) -> Self {
        self.visible = visible;
        self
    }

    /// Whether this badge carries a count or label rather than being a small dot
    pub fn is_large(&self) -> bool {
        self.label.is_some()
    }
}

impl RenderOnce for Badge {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let scale = if let Some(id) = &self.id {
            let style = cx.theme().style;
            let target = if self.visible { 1.0 } else { 0.0 };
            let anim = window.use_keyed_state(child_id(id, "vis"), cx, |_, _| DualTrack::at(target));
            let spec = TimedSpec::symmetric(motion::DURATION_SHORT3, curve::FAST_OUT_SLOW_IN);
            if anim.update(cx, |s, cx| s.advance(style, target, MotionKey::FastEffects, settle::PROGRESS, spec, cx)) {
                window.request_animation_frame();
            }
            anim.read(cx).value().clamp(0.0, 1.0)
        } else if self.visible {
            1.0
        } else {
            0.0
        };
        if scale <= 0.01 {
            return div().size_0();
        }
        let opacity = scale;
        let theme = cx.theme();
        match self.label {
            None => div()
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .size(px(b::SIZE))
                .child(div().size(px(b::SIZE * scale)).rounded_full().bg(theme.color(b::COLOR)).opacity(opacity)),
            Some(label) => {
                // Keep the full pill box and fade cleanly without squeezing text below its line height
                div()
                    .flex_none()
                    .flex()
                    .items_center()
                    .justify_center()
                    .h(px(b::LARGE_SIZE))
                    .min_w(px(b::LARGE_SIZE))
                    .px(px(LARGE_SIDE_SPACE))
                    .rounded_full()
                    .bg(theme.color(b::LARGE_COLOR))
                    .text_color(theme.color(b::LARGE_LABEL_TEXT_COLOR))
                    .typeset(b::LARGE_LABEL_TEXT_FONT, &theme.typography)
                    .opacity(opacity)
                    .child(label)
            }
        }
    }
}

/// Place a badge over the top-end corner of `anchor`, typically a 24 dp icon
pub fn badged(anchor: impl IntoElement, badge: Badge) -> AnyElement {
    let dot = badge.label.is_none();
    let (top, left) = if dot {
        (b::SIZE - DOT_OVERLAP, ANCHOR_SIZE - DOT_OVERLAP)
    } else {
        (LARGE_VERTICAL_OVERLAP - b::LARGE_SIZE, ANCHOR_SIZE - LARGE_HORIZONTAL_OFFSET)
    };
    div().relative().flex_none().child(anchor).child(div().absolute().top(px(top)).left(px(left)).child(badge)).into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn is_large_distinguishes_dot_from_labeled() {
        assert!(!Badge::dot().is_large());
        assert!(Badge::count(5).is_large());
        assert!(Badge::label("NEW").is_large());
    }
}
