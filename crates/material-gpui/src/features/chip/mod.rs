//! Chips: assist, filter, input and suggestion, flat or elevated
//!
//! Spec: <https://m3.material.io/components/chips/specs>
//!
//! Baseline (`Md3`) chips keep an 8 dp shape. Expressive (`M3e`) chips use the shared `Chips`
//! token set: 12 dp at rest, fully round when selected, 8 dp while pressed

mod style;

use std::rc::Rc;

use gpui::{
    AnyElement, App, ClickEvent, ElementId, IntoElement, ParentElement, RenderOnce, SharedString, Styled, Window, div, prelude::*, px,
};

use crate::core::color::mix;
use crate::core::motion::{TimedSpec, curve, settle};
use crate::core::theme::ActiveTheme;
use crate::core::tokens::{ColorRole, Corners, MotionKey, assist_chip as assist, chips as ex};
use crate::shared::elevation::Elevation;
use crate::shared::geometry::lerp_corners;
use crate::shared::icon::{Icon, IconName, symbol};
use crate::shared::interaction::{ClickHandler, Outline, Surface, child_id, interactive};
use crate::shared::text::Typeset;
use crate::shared::tween::DualTrack;

pub use style::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ChipKind {
    Assist,
    Filter,
    Input,
    Suggestion,
}

impl ChipKind {
    pub const ALL: [Self; 4] = [Self::Assist, Self::Filter, Self::Input, Self::Suggestion];
}

#[derive(IntoElement)]
pub struct Chip {
    id: ElementId,
    kind: ChipKind,
    label: SharedString,
    icon: Option<IconName>,
    avatar: Option<AnyElement>,
    trailing: Option<IconName>,
    selected: bool,
    elevated: bool,
    disabled: bool,
    on_click: Option<ClickHandler>,
    on_trailing: Option<ClickHandler>,
}

impl Chip {
    fn new(id: impl Into<ElementId>, kind: ChipKind, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            kind,
            label: label.into(),
            icon: None,
            avatar: None,
            trailing: None,
            selected: false,
            elevated: false,
            disabled: false,
            on_click: None,
            on_trailing: None,
        }
    }

    pub fn assist(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self::new(id, ChipKind::Assist, label)
    }

    pub fn filter(id: impl Into<ElementId>, label: impl Into<SharedString>, selected: bool) -> Self {
        Self { selected, ..Self::new(id, ChipKind::Filter, label) }
    }

    /// An input chip with a remove button; call [`Chip::on_remove`] to handle it
    pub fn input(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self { trailing: Some(symbol::CLOSE.into()), ..Self::new(id, ChipKind::Input, label) }
    }

    pub fn suggestion(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self::new(id, ChipKind::Suggestion, label)
    }

    pub fn icon(mut self, icon: impl Into<IconName>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    /// Leading 24 dp circular avatar, typically used on input chips
    pub fn avatar(mut self, avatar: impl IntoElement) -> Self {
        self.avatar = Some(avatar.into_any_element());
        self
    }

    /// Trailing icon, e.g. a dropdown arrow on a filter chip
    pub fn trailing(mut self, icon: impl Into<IconName>) -> Self {
        self.trailing = Some(icon.into());
        self
    }

    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    /// Elevated instead of outlined; input chips are always flat
    pub fn elevated(mut self, elevated: bool) -> Self {
        self.elevated = elevated && self.kind != ChipKind::Input;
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

    pub fn on_remove(mut self, f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_trailing = Some(Rc::new(f));
        self
    }
}

impl RenderOnce for Chip {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme().clone();
        let style = theme.style;
        let col = colors(&theme, self.kind, self.selected, self.elevated, self.disabled);
        let col_unsel = colors(&theme, self.kind, false, self.elevated, self.disabled);
        let col_sel = colors(&theme, self.kind, true, self.elevated, self.disabled);
        let shadow = theme.colors.shadow;
        let ring = theme.color(ColorRole::Secondary);
        let h = ex::HEIGHT;
        let (rest, selected_shape, pressed) = shapes(style.is_expressive());
        let selectable = matches!(self.kind, ChipKind::Filter | ChipKind::Input);
        let (ct, st) = if selectable {
            let target = if self.selected { 1.0 } else { 0.0 };
            let color_anim = window.use_keyed_state(child_id(&self.id, "select"), cx, |_, _| DualTrack::at(target));
            let shape_anim = window.use_keyed_state(child_id(&self.id, "select-shape"), cx, |_, _| DualTrack::at(target));
            let spec = TimedSpec::symmetric(SELECT_MS, curve::FAST_OUT_SLOW_IN);
            let moving = color_anim.update(cx, |a, cx| a.advance(style, target, MotionKey::FastEffects, settle::FADE, spec, cx))
                | shape_anim.update(cx, |a, cx| a.advance(style, target, MotionKey::FastSpatial, settle::PROGRESS, spec, cx));
            if moving {
                window.request_animation_frame();
            }
            (color_anim.read(cx).value().clamp(0.0, 1.0), shape_anim.read(cx).value().clamp(0.0, 1.0))
        } else {
            (0.0, 0.0)
        };
        let corners = if selectable {
            lerp_corners(rest.corners().resolve(h, h), selected_shape.corners().resolve(h, h), st)
        } else {
            rest.corners()
        };
        let (container_bg, label_color, icon_color, trailing_color, outline_color) = if selectable {
            let bg =
                if col_unsel.container.a == 0.0 { col_sel.container.opacity(ct) } else { mix(col_unsel.container, col_sel.container, ct) };
            let outline = match (col_unsel.outline, col_sel.outline) {
                (Some(a), Some(b)) => Some(mix(a, b, ct)),
                (Some(a), None) if ct < 0.99 => Some(a.opacity(1.0 - ct)),
                (None, Some(b)) if ct > 0.01 => Some(b.opacity(ct)),
                _ => None,
            };
            (
                bg,
                mix(col_unsel.label, col_sel.label, ct),
                mix(col_unsel.icon, col_sel.icon, ct),
                mix(col_unsel.trailing, col_sel.trailing, ct),
                outline,
            )
        } else {
            (col.container, col.label, col.icon, col.trailing, col.outline)
        };
        let has_avatar = self.avatar.is_some();
        let has_icon = self.icon.is_some();
        // A selected filter chip without its own icon or avatar shows a check mark
        let auto_check_slot = self.kind == ChipKind::Filter && !has_icon && !has_avatar;
        let auto_check = auto_check_slot && (self.selected || ct > 0.05);
        let leading = if has_avatar {
            None
        } else if auto_check {
            Some(IconName::from(symbol::CHECK))
        } else {
            self.icon
        };
        let has_trailing = self.trailing.is_some();
        let (base_leading, trailing_pad) = padding(self.kind, has_avatar, has_icon, has_trailing);
        let leading_pad =
            if auto_check_slot { base_leading + (ex::PADDING_LEADING_WITH_LEADING_ICON - base_leading) * st } else { base_leading };

        let mut el = div()
            .id(self.id.clone())
            .role(gpui::Role::Button)
            .aria_label(self.label.clone())
            .flex()
            .flex_none()
            .items_center()
            .gap(px(ICON_LABEL_SPACE))
            .h(px(h))
            .pl(px(leading_pad))
            .pr(px(trailing_pad))
            .bg(container_bg)
            .text_color(label_color)
            .typeset(ex::LABEL_TEXT, &theme.typography);
        if selectable {
            el = el.aria_toggled(if self.selected { gpui::Toggled::True } else { gpui::Toggled::False });
        }
        let label = self.label.clone();
        if let Some(avatar) = self.avatar {
            el = el.child(
                div()
                    .flex_none()
                    .flex()
                    .items_center()
                    .justify_center()
                    .size(px(ex::AVATAR_SIZE))
                    .rounded_full()
                    .overflow_hidden()
                    .child(avatar),
            );
        } else if let Some(icon) = leading {
            let icon_el = Icon::new(icon).size(ex::LEADING_ICON_SIZE).color(icon_color);
            el = el.child(if auto_check { div().opacity(ct).child(icon_el).into_any_element() } else { icon_el.into_any_element() });
        }
        el = el.child(self.label);
        let key_remove = if self.kind == ChipKind::Input && !self.disabled { self.on_trailing.clone() } else { None };
        if let Some(icon) = self.trailing {
            let id = child_id(&self.id, "trailing");
            let action_label =
                if icon.0.as_ref() == "close" { format!("Remove {label}") } else { format!("{}: {label}", icon.0.replace('_', " ")) };
            let trail = div().id(id.clone()).child(Icon::new(icon).size(ex::TRAILING_ICON_SIZE).color(trailing_color));
            if let Some(f) = self.on_trailing.filter(|_| !self.disabled) {
                let trail = trail.role(gpui::Role::Button).aria_label(action_label).cursor_pointer().on_click(move |e, w, cx| {
                    cx.stop_propagation();
                    f(e, w, cx)
                });
                let surface = Surface {
                    style,
                    layer: trailing_color,
                    corners: Corners::FULL,
                    pressed: None,
                    height: ex::TRAILING_ICON_SIZE,
                    disabled: false,
                    focus_ring: Some(ring),
                    elevation: None,
                    outline: None,
                };
                el = el.child(interactive(trail, id, surface, window, cx));
            } else {
                el = el.child(trail);
            }
        }
        if !self.disabled {
            el = el.cursor_pointer();
            if let Some(f) = self.on_click {
                el = el.on_click(move |e, w, cx| f(e, w, cx));
            }
            if let Some(rm) = key_remove {
                el = el.on_key_down(move |e, w, cx| {
                    if !e.is_held && !e.keystroke.modifiers.modified() && matches!(e.keystroke.key.as_str(), "backspace" | "delete") {
                        cx.stop_propagation();
                        rm(&ClickEvent::default(), w, cx);
                    }
                });
            }
        }
        let surface = Surface {
            style,
            layer: label_color,
            corners,
            pressed: pressed.map(|k| k.corners()),
            height: h,
            disabled: self.disabled,
            focus_ring: Some(ring),
            elevation: Some(Elevation::new(col.elevation.0, col.elevation.1, col.elevation.2, shadow)),
            outline: outline_color.map(|o| Outline::new(o, assist::FLAT_OUTLINE_WIDTH)),
        };
        interactive(el, self.id, surface, window, cx)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::theme::Theme;
    use crate::core::tokens::ShapeKey;

    #[test]
    fn expressive_chips_morph_and_baseline_do_not() {
        assert_eq!(shapes(true), (ShapeKey::CornerMedium, ShapeKey::CornerFull, Some(ShapeKey::CornerSmall)));
        assert_eq!(shapes(false), (ShapeKey::CornerSmall, ShapeKey::CornerSmall, None));
    }

    #[test]
    fn selected_filter_uses_secondary_container() {
        let theme = Theme::default();
        let c = colors(&theme, ChipKind::Filter, true, false, false);
        assert_eq!(c.container, theme.color(ColorRole::SecondaryContainer));
        assert!(c.outline.is_none());
        assert!(colors(&theme, ChipKind::Assist, true, false, false).outline.is_some());
    }

    #[test]
    fn input_chip_avatar_and_token_paddings() {
        assert_eq!(padding(ChipKind::Input, true, false, true), (ex::PADDING_LEADING_WITH_AVATAR, ex::PADDING_TRAILING));
        assert_eq!(padding(ChipKind::Input, false, false, false), (ex::INPUT_PADDING_LEADING, ex::INPUT_PADDING_TRAILING));
        assert_eq!(padding(ChipKind::Input, false, true, true), (ex::PADDING_LEADING_WITH_LEADING_ICON, ex::PADDING_TRAILING));
        assert_eq!(padding(ChipKind::Filter, false, false, false), (ex::FILTER_PADDING_LEADING, ex::FILTER_PADDING_TRAILING));

        let chip = Chip::input("person", "Alex").avatar(div());
        assert!(chip.avatar.is_some());
    }
}
