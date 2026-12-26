//! Autocomplete / Exposed Dropdown Menu: filterable text field with attached option menu
//!
//! Spec: <https://m3.material.io/components/menus/guidelines>
//! Tokens: `filled_autocomplete` and `outlined_autocomplete`
//! Flutter reference: <https://github.com/flutter/flutter/blob/3.50.3/packages/flutter/lib/src/material/dropdown_menu.dart>

mod style;

use std::rc::Rc;

use gpui::{
    Anchor, App, AppContext, Context, ElementId, Entity, EventEmitter, FocusHandle, Focusable, InteractiveElement, IntoElement,
    KeyDownEvent, MouseButton, ParentElement, Render, SharedString, StatefulInteractiveElement, Styled, Subscription, Window, div, point,
    px,
};

use crate::core::motion::{TimedSpec, curve, settle};
use crate::core::theme::ActiveTheme;
use crate::core::tokens::{ColorRole, Corners, MotionKey};
use crate::features::text_field::{TextField, TextFieldVariant};
use crate::shared::elevation::shadows;
use crate::shared::feedback_clip;
use crate::shared::icon::IconName;
use crate::shared::interaction::{Surface, child_id, interactive, round};
use crate::shared::overlay;
use crate::shared::presence::style_presence;
use crate::shared::scroll::SmoothScroll;
use crate::shared::text::Typeset;
use crate::shared::text_input::TextInputEvent;
use crate::shared::tween::DualTrack;

pub use style::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum AutocompleteVariant {
    #[default]
    Filled,
    Outlined,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AutocompleteEvent {
    Selected(SharedString),
}

pub type SelectHandler = Rc<dyn Fn(SharedString, &mut Window, &mut App)>;

/// Filterable exposed dropdown menu combining a [`TextField`] with a popup option list
pub struct Autocomplete {
    id: ElementId,
    variant: AutocompleteVariant,
    field: Entity<TextField>,
    options: Vec<SharedString>,
    open: bool,
    focused: bool,
    disabled: bool,
    clicking_menu: bool,
    filter_active: bool,
    highlighted: usize,
    empty_label: SharedString,
    on_select: Option<SelectHandler>,
    chevron: DualTrack,
    _sub: Subscription,
}

impl EventEmitter<AutocompleteEvent> for Autocomplete {}

impl Focusable for Autocomplete {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.field.focus_handle(cx)
    }
}

/// Filter `options` by case-insensitive substring `query`
pub fn filter_options(options: &[SharedString], query: &str) -> Vec<SharedString> {
    let q = query.trim().to_lowercase();
    if q.is_empty() {
        return options.to_vec();
    }
    options.iter().filter(|o| o.to_lowercase().contains(&q)).cloned().collect()
}

impl Autocomplete {
    pub fn new(id: impl Into<ElementId>, variant: AutocompleteVariant, window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self::with_field(id, variant, window, cx, |f, _| f)
    }

    pub fn filled(id: impl Into<ElementId>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self::new(id, AutocompleteVariant::Filled, window, cx)
    }

    pub fn outlined(id: impl Into<ElementId>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self::new(id, AutocompleteVariant::Outlined, window, cx)
    }

    pub fn options(mut self, options: impl IntoIterator<Item = impl Into<SharedString>>) -> Self {
        self.options = options.into_iter().map(Into::into).collect();
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        if disabled {
            self.open = false;
        }
        self
    }

    pub fn set_disabled(&mut self, disabled: bool, cx: &mut Context<Self>) {
        self.disabled = disabled;
        if disabled {
            self.open = false;
        }
        self.field.update(cx, |f, cx| f.set_disabled(disabled, cx));
        cx.notify();
    }

    /// Access the underlying `TextField` entity for label, placeholder, icons, error or text
    pub fn field(&self) -> &Entity<TextField> {
        &self.field
    }

    pub fn text<'a>(&self, cx: &'a App) -> &'a str {
        self.field.read(cx).text(cx)
    }

    pub fn set_text(&mut self, text: impl Into<String>, cx: &mut Context<Self>) {
        self.field.update(cx, |f, cx| f.set_text(text, cx));
    }

    pub fn empty_label(mut self, label: impl Into<SharedString>) -> Self {
        self.empty_label = label.into();
        self
    }

    pub fn on_select(mut self, f: impl Fn(SharedString, &mut Window, &mut App) + 'static) -> Self {
        self.on_select = Some(Rc::new(f));
        self
    }

    /// Builder helper to set label, placeholder, leading icon, supporting text and initial value
    pub fn with_field(
        id: impl Into<ElementId>,
        variant: AutocompleteVariant,
        window: &mut Window,
        cx: &mut Context<Self>,
        build: impl FnOnce(TextField, &mut Context<TextField>) -> TextField,
    ) -> Self {
        let id = id.into();
        let tf_variant = match variant {
            AutocompleteVariant::Filled => TextFieldVariant::Filled,
            AutocompleteVariant::Outlined => TextFieldVariant::Outlined,
        };
        let field_id = child_id(&id, "field");
        let field = cx.new(|cx| build(TextField::new(field_id, tf_variant, window, cx), cx).trailing_icon("arrow_drop_down"));
        let weak = cx.weak_entity();
        field.update(cx, |f, _| {
            let weak = weak.clone();
            f.set_on_trailing(move |_, window, cx| {
                let _ = weak.update(cx, |this, cx| {
                    if this.disabled {
                        return;
                    }
                    this.open = !this.open;
                    if this.open {
                        this.filter_active = false;
                        this.highlighted = 0;
                        let focus = this.field.focus_handle(cx);
                        window.focus(&focus, cx);
                    }
                    cx.notify();
                });
            });
        });
        let sub = cx.subscribe(&field, |this, _, event: &TextInputEvent, cx| match event {
            TextInputEvent::Changed => {
                if this.focused && !this.disabled {
                    this.open = true;
                    this.filter_active = true;
                    this.highlighted = 0;
                    cx.notify();
                }
            }
            TextInputEvent::Submitted => {
                this.open = false;
                cx.notify();
            }
            TextInputEvent::Focused => {
                this.focused = true;
            }
            TextInputEvent::Blurred => {
                this.focused = false;
                if this.clicking_menu {
                    this.clicking_menu = false;
                } else if this.open {
                    this.open = false;
                    cx.notify();
                }
            }
        });
        Self {
            id,
            variant,
            field,
            options: Vec::new(),
            open: false,
            focused: false,
            disabled: false,
            clicking_menu: false,
            filter_active: false,
            highlighted: 0,
            empty_label: "No matches".into(),
            on_select: None,
            chevron: DualTrack::at(0.0),
            _sub: sub,
        }
    }

    fn pick(&mut self, value: SharedString, window: &mut Window, cx: &mut Context<Self>) {
        self.field.update(cx, |f, cx| f.set_text(value.to_string(), cx));
        self.open = false;
        self.filter_active = false;
        cx.emit(AutocompleteEvent::Selected(value.clone()));
        if let Some(cb) = self.on_select.clone() {
            cb(value, window, cx);
        }
        cx.notify();
    }
}

/// Optional leading icon helper re-export convenience
pub type AutocompleteIcon = IconName;

impl Render for Autocomplete {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme().clone();
        let style = theme.style;
        let col = colors(&theme, self.variant);
        let chev_spec = TimedSpec::symmetric(CHEVRON_ANIM_MS, curve::FAST_OUT_SLOW_IN);
        if self.chevron.advance(style, if self.open { 1.0 } else { 0.0 }, MotionKey::FastSpatial, settle::PROGRESS, chev_spec, cx) {
            window.request_animation_frame();
        }
        let chev_rot = -std::f32::consts::PI * self.chevron.value().clamp(0.0, 1.0);
        let disabled = self.disabled;
        self.field.update(cx, |f, cx| {
            f.set_disabled(disabled, cx);
            f.set_trailing_rotation(chev_rot, cx);
        });
        if disabled {
            self.open = false;
        }
        let current_text = self.field.read(cx).text(cx).to_string();
        let filtered = if self.filter_active { filter_options(&self.options, &current_text) } else { self.options.clone() };
        if !filtered.is_empty() && self.highlighted >= filtered.len() {
            self.highlighted = filtered.len() - 1;
        }

        let tracker = overlay::tracker(&self.id, window, cx);
        let target = overlay::bounds(&tracker, cx);
        if self.open && target.is_none() {
            window.request_animation_frame();
        }

        let filtered_keys = filtered.clone();
        let mut root = div()
            .id(self.id.clone())
            .relative()
            .w_full()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    if !this.disabled && !this.open {
                        this.open = true;
                        this.filter_active = false;
                        cx.notify();
                    }
                }),
            )
            .on_key_down(cx.listener(move |this, e: &KeyDownEvent, window, cx| {
                if this.disabled || e.keystroke.modifiers.modified() {
                    return;
                }
                match e.keystroke.key.as_str() {
                    "down" => {
                        if !this.open {
                            this.open = true;
                            this.filter_active = false;
                            this.highlighted = 0;
                        } else if !filtered_keys.is_empty() {
                            this.highlighted = (this.highlighted + 1) % filtered_keys.len();
                        }
                        cx.stop_propagation();
                        cx.notify();
                    }
                    "up" => {
                        if this.open && !filtered_keys.is_empty() {
                            this.highlighted = (this.highlighted + filtered_keys.len() - 1) % filtered_keys.len();
                            cx.stop_propagation();
                            cx.notify();
                        }
                    }
                    "enter" => {
                        if this.open
                            && let Some(val) = filtered_keys.get(this.highlighted).cloned()
                        {
                            this.pick(val, window, cx);
                            cx.stop_propagation();
                        }
                    }
                    "escape" if this.open => {
                        this.open = false;
                        cx.stop_propagation();
                        cx.notify();
                    }
                    _ => {}
                }
            }))
            .child(self.field.clone())
            .child(overlay::probe(&tracker, cx));

        let timed = TimedSpec::asymmetric(OPEN_MS, CLOSE_MS, curve::STANDARD_DECELERATE, curve::STANDARD_ACCELERATE);
        let shown = style_presence(&child_id(&self.id, "menu-presence"), self.open, MotionKey::FastSpatial, timed, window, cx);
        if let (Some(p), Some(bounds)) = (shown, target) {
            let p = p.clamp(0.0, 1.0);
            let measured = overlay::tracker(&child_id(&self.id, "popup-natural"), window, cx);
            let locked_h = window.use_keyed_state(child_id(&self.id, "popup-h"), cx, |_, _| 0.0f32);
            let cur_h = overlay::bounds(&measured, cx).map(|b| f32::from(b.size.height)).unwrap_or(0.0);
            let natural = locked_h.update(cx, |h, _| {
                if cur_h > 1.0 && (*h <= 1.0 || p >= 0.995) {
                    *h = cur_h;
                }
                (*h > 1.0).then_some(*h)
            });
            if natural.is_none() && p < 0.995 {
                window.request_animation_frame();
            }
            let mut list = div().flex().flex_col().w_full().py(px(col.vertical_padding));
            if filtered.is_empty() {
                list = list.child(
                    div()
                        .flex()
                        .items_center()
                        .h(px(col.item_height))
                        .px(px(MENU_SIDE_PADDING))
                        .text_color(col.empty_text)
                        .typeset(col.supporting_font, &theme.typography)
                        .child(self.empty_label.clone()),
                );
            } else {
                for (i, option) in filtered.into_iter().enumerate() {
                    let selected = option.as_ref() == current_text;
                    let highlighted = i == self.highlighted;
                    let bg = menu_item_bg(selected, highlighted, &col);
                    let fg = if selected { col.item_selected_text } else { col.item_text };
                    let opt_id = child_id(&self.id, format!("opt-{i}"));
                    let val = option.clone();
                    let row = div()
                        .id(opt_id.clone())
                        .role(gpui::Role::MenuItem)
                        .aria_label(option.clone())
                        .aria_selected(selected)
                        .flex()
                        .items_center()
                        .w_full()
                        .h(px(col.item_height))
                        .px(px(MENU_SIDE_PADDING))
                        .bg(bg)
                        .text_color(fg)
                        .typeset(col.label_font, &theme.typography)
                        .cursor_pointer()
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.pick(val.clone(), window, cx);
                        }))
                        .child(option);
                    let surface = Surface {
                        style,
                        layer: fg,
                        corners: Corners::all(0.0),
                        pressed: None,
                        height: col.item_height,
                        disabled: !self.open,
                        focus_ring: Some(theme.color(ColorRole::Secondary)),
                        elevation: None,
                        outline: None,
                    };
                    list = list.child(interactive(row, opt_id, surface, window, cx));
                }
            }
            let inner = div()
                .relative()
                .flex_none()
                .w(bounds.size.width)
                .max_h(px(MENU_MAX_HEIGHT))
                .bg(col.menu_container)
                .shadow(shadows(col.menu_elevation, theme.colors.shadow))
                .child(feedback_clip::rounded(
                    col.menu_shape.corners(),
                    SmoothScroll::vertical(child_id(&self.id, "options-scroll")).child(list),
                ))
                .child(overlay::probe(&measured, cx));
            let inner = round(inner, col.menu_shape.corners());
            let mut menu_box = div()
                .id(child_id(&self.id, "popup"))
                .flex()
                .flex_col()
                .opacity((p * 1.6).min(1.0))
                .capture_any_mouse_down(cx.listener(|this, _, _, _| {
                    this.clicking_menu = true;
                }))
                .on_mouse_down_out(cx.listener(move |this, e: &gpui::MouseDownEvent, _, cx| {
                    if !bounds.contains(&e.position) && this.open {
                        this.open = false;
                        cx.notify();
                    }
                }));
            if self.open {
                menu_box = menu_box.occlude();
            }
            if p < 0.995 {
                menu_box = menu_box.overflow_hidden().m(px(-REVEAL_SHADOW)).p(px(REVEAL_SHADOW));
                match natural {
                    Some(h) => menu_box = menu_box.h(px(h * p + 2.0 * REVEAL_SHADOW)).child(inner),
                    None => {
                        menu_box = menu_box
                            .relative()
                            .w(bounds.size.width + px(2.0 * REVEAL_SHADOW))
                            .h(px(0.0))
                            .opacity(0.0)
                            .child(div().absolute().top(px(REVEAL_SHADOW)).left(px(REVEAL_SHADOW)).w(bounds.size.width).child(inner));
                    }
                }
            } else {
                menu_box = menu_box.child(inner);
            }
            root = root.child(overlay::popup(bounds, Anchor::BottomLeft, Anchor::TopLeft, point(px(0.0), px(MENU_GAP)), menu_box));
        }
        root
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::style::DesignStyle;
    use crate::core::theme::Theme;
    use crate::core::tokens::state_layer;

    #[test]
    fn filter_options_is_case_insensitive_substring() {
        let opts: Vec<SharedString> = ["Kyoto", "Tokyo", "Osaka", "Nara"].into_iter().map(Into::into).collect();
        assert_eq!(filter_options(&opts, "").len(), 4);
        assert_eq!(filter_options(&opts, "kyo"), vec![SharedString::from("Kyoto"), SharedString::from("Tokyo")]);
        assert!(filter_options(&opts, "zz").is_empty());
    }

    #[test]
    fn autocomplete_tokens_follow_md3_and_m3e_styles() {
        let mut theme = Theme::default();
        theme.style = DesignStyle::Md3;
        let md3 = colors(&theme, AutocompleteVariant::Filled);
        assert_eq!(md3.item_height, 48.0);
        assert_eq!(md3.vertical_padding, 8.0);
        assert!((md3.item_highlight_bg.a - state_layer::HOVER_OPACITY).abs() < 1e-4);

        theme.style = DesignStyle::M3e;
        let m3e = colors(&theme, AutocompleteVariant::Outlined);
        assert_eq!(m3e.item_height, 44.0);
        assert_eq!(m3e.vertical_padding, 4.0);
        assert_ne!(md3.menu_shape, m3e.menu_shape);
    }
}
