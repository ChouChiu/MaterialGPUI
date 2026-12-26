//! Dialogs: basic and full-screen
//!
//! Spec: <https://m3.material.io/components/dialogs/specs>
//!
//! A basic dialog is 280 to 560 dp wide on the high surface container with extra large corners,
//! 24 dp padding, an optional secondary icon centred above a headline small headline, body
//! medium supporting text, any content, and text button actions at the end 8 dp apart, 24 dp
//! below the content. It appears over a scrim and closes on a
//! click on the scrim or Escape when the app handles [`Dialog::on_dismiss`]. A full-screen dialog
//! fills the window on the high surface container (`SurfaceContainerHigh`) with a 56 dp header:
//! a close button, a title large headline and a confirming action at the end
//! The baseline dialog fades in place like Flutter DialogRoute:
//! <https://github.com/flutter/flutter/blob/stable/packages/flutter/lib/src/material/dialog.dart>

mod style;

use std::rc::Rc;

use gpui::{
    AnyElement, App, ClickEvent, ElementId, InteractiveElement, IntoElement, ParentElement, RenderOnce, SharedString,
    StatefulInteractiveElement, Styled, Window, div, px,
};

use crate::core::theme::ActiveTheme;
use crate::core::tokens::{ColorRole, MotionKey, TypeRole, dialog as tk, scrim};
use crate::features::button::{Button, ButtonVariant};
use crate::features::icon_button::IconButton;
use crate::shared::elevation::shadows;
use crate::shared::icon::{Icon, IconName};
use crate::shared::interaction::{ClickHandler, child_id};
use crate::shared::overlay;
use crate::shared::presence::style_presence;
use crate::shared::text::Typeset;

pub use style::*;

struct Action {
    label: SharedString,
    on_click: Option<ClickHandler>,
}

#[derive(IntoElement)]
pub struct Dialog {
    id: ElementId,
    open: bool,
    full_screen: bool,
    bare: bool,
    icon: Option<IconName>,
    headline: Option<SharedString>,
    supporting: Option<SharedString>,
    content: Vec<AnyElement>,
    actions: Vec<Action>,
    width: Option<f32>,
    on_dismiss: Option<ClickHandler>,
}

impl Dialog {
    pub fn new(id: impl Into<ElementId>, open: bool) -> Self {
        Self {
            id: id.into(),
            open,
            full_screen: false,
            bare: false,
            icon: None,
            headline: None,
            supporting: None,
            content: Vec::new(),
            actions: Vec::new(),
            width: None,
            on_dismiss: None,
        }
    }

    /// A dialog filling the window, for tasks with several fields
    pub fn full_screen(id: impl Into<ElementId>, open: bool) -> Self {
        Self { full_screen: true, ..Self::new(id, open) }
    }

    /// Keep the container, scrim and motion but drop the padding, for content that lays itself
    /// out such as a date or time picker
    pub fn bare(mut self) -> Self {
        self.bare = true;
        self
    }

    pub fn icon(mut self, icon: impl Into<IconName>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    pub fn headline(mut self, text: impl Into<SharedString>) -> Self {
        self.headline = Some(text.into());
        self
    }

    pub fn supporting(mut self, text: impl Into<SharedString>) -> Self {
        self.supporting = Some(text.into());
        self
    }

    /// A text button action; the last one is the confirming action of a full-screen dialog
    pub fn action(mut self, label: impl Into<SharedString>, f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.actions.push(Action { label: label.into(), on_click: Some(Rc::new(f)) });
        self
    }

    /// Fixed width, clamped to 280 to 560 dp
    pub fn width(mut self, width: f32) -> Self {
        self.width = Some(width.clamp(MIN_WIDTH, MAX_WIDTH));
        self
    }

    /// Called on a click on the scrim, on Escape, and by the close button of a full-screen dialog
    pub fn on_dismiss(mut self, f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_dismiss = Some(Rc::new(f));
        self
    }
}

impl gpui::ParentElement for Dialog {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.content.extend(elements);
    }
}

fn action_button(id: ElementId, a: Action, open: bool) -> Button {
    let mut b = Button::new(id, a.label, ButtonVariant::Text).content_color(tk::ACTION_LABEL_TEXT_COLOR).disabled(!open);
    if open && let Some(f) = a.on_click {
        b = b.on_click(move |e, w, cx| f(e, w, cx));
    }
    b
}

impl RenderOnce for Dialog {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme().clone();
        let flutter_route = !self.full_screen && !theme.style.is_expressive();
        let (key, timed) =
            if self.full_screen { (MotionKey::DefaultSpatial, FULL_SCREEN_TIMED) } else { (MotionKey::FastEffects, BASIC_TIMED) };
        let progress = style_presence(&self.id, self.open, key, timed, window, cx);
        let focus = overlay::trap_focus(&self.id, progress.is_some(), window, cx);
        let Some(p) = progress else { return div().into_any_element() };
        let typo = &theme.typography;
        let fade = p.clamp(0.0, 1.0);
        let dismiss = self.on_dismiss.filter(|_| self.open);
        let viewport = window.viewport_size();
        let name = self.headline.clone();

        if self.full_screen {
            let mut header = div()
                .flex()
                .items_center()
                .gap(px(FULL_SCREEN_HEADER_SPACE))
                .h(px(FULL_SCREEN_HEADER_HEIGHT))
                .px(px(FULL_SCREEN_HEADER_SPACE))
                .child({
                    let mut close = IconButton::standard(child_id(&self.id, "close"), "close")
                        .accessible_label("Close")
                        .content_color(ColorRole::OnSurface)
                        .disabled(!self.open);
                    if let Some(f) = dismiss.clone() {
                        close = close.on_click(move |e, w, cx| f(e, w, cx));
                    }
                    close
                })
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_color(theme.color(tk::HEADLINE_COLOR))
                        .typeset(TypeRole::TitleLarge, typo)
                        .truncate()
                        .children(self.headline.clone()),
                );
            let n = self.actions.len();
            for (i, a) in self.actions.into_iter().enumerate().skip(n.saturating_sub(1)) {
                header = header.child(action_button(child_id(&self.id, format!("action{i}")), a, self.open));
            }
            // Slides up from the bottom edge
            let mut panel = div()
                .id(child_id(&self.id, "full"))
                .absolute()
                .left_0()
                .w_full()
                .h_full()
                .top(px(f32::from(viewport.height) * (1.0 - p.min(1.0)) * 0.25))
                .opacity(fade)
                .flex()
                .flex_col()
                // The spec's full-screen color roles give the same container as a basic dialog
                .bg(theme.color(tk::CONTAINER_COLOR))
                .child(header)
                .child(
                    div().flex_1().min_h_0().child(
                        crate::shared::scroll::SmoothScroll::vertical(child_id(&self.id, "body"))
                            .child(div().px(px(PADDING)).children(self.content)),
                    ),
                );
            panel = panel.role(gpui::Role::Dialog);
            if let Some(name) = name {
                panel = panel.aria_label(name);
            }
            let panel = overlay::focus_scope(panel, &focus, dismiss);
            return overlay::modal(child_id(&self.id, "layer"), None, [panel.into_any_element()], window).into_any_element();
        }

        let centred = self.icon.is_some();
        let mut card = div()
            .id(child_id(&self.id, "card"))
            .occlude()
            .flex()
            .flex_col()
            .min_w(px(MIN_WIDTH))
            .max_w(px(MAX_WIDTH.min(f32::from(viewport.width) - WINDOW_MARGIN)))
            .max_h(px(f32::from(viewport.height) - WINDOW_MARGIN))
            .p(px(if self.bare { 0.0 } else { PADDING }))
            .overflow_hidden()
            .rounded(px(tk::CONTAINER_SHAPE.corners().top_start))
            .bg(theme.color(tk::CONTAINER_COLOR))
            .shadow(shadows(tk::CONTAINER_ELEVATION, theme.colors.shadow))
            .opacity(fade)
            .mt(px(if flutter_route { 0.0 } else { ENTER_RISE * (1.0 - fade) }));
        if let Some(w) = self.width {
            card = card.w(px(w));
        }
        if let Some(icon) = self.icon {
            card = card.child(
                div()
                    .flex()
                    .justify_center()
                    .pb(px(ICON_SPACE))
                    .child(Icon::new(icon).size(tk::ICON_SIZE).color(theme.color(tk::ICON_COLOR))),
            );
        }
        if let Some(h) = self.headline {
            let mut h = div().pb(px(HEADLINE_SPACE)).text_color(theme.color(tk::HEADLINE_COLOR)).typeset(tk::HEADLINE_FONT, typo).child(h);
            if centred {
                h = h.text_center();
            }
            card = card.child(h);
        }
        if let Some(s) = self.supporting {
            card = card.child(div().text_color(theme.color(tk::SUPPORTING_TEXT_COLOR)).typeset(tk::SUPPORTING_TEXT_FONT, typo).child(s));
        }
        card = card.children(self.content);
        if !self.actions.is_empty() {
            let open = self.open;
            let buttons =
                self.actions.into_iter().enumerate().map(|(i, a)| action_button(child_id(&self.id, format!("action{i}")), a, open));
            card = card.child(div().flex().justify_end().gap(px(ACTION_SPACE)).pt(px(ACTIONS_TOP)).children(buttons));
        }
        let scrim_color = theme.color(scrim::CONTAINER_COLOR).opacity(scrim::CONTAINER_OPACITY * fade);
        let mut catcher = div().id(child_id(&self.id, "scrim")).absolute().top_0().left_0().size_full();
        if let Some(f) = dismiss.clone() {
            catcher = catcher.on_click(move |e, w, cx| f(e, w, cx));
        }
        card = card.role(gpui::Role::Dialog);
        if let Some(name) = name {
            card = card.aria_label(name);
        }
        let card = overlay::focus_scope(card, &focus, dismiss);
        let centre = div().absolute().top_0().left_0().size_full().flex().items_center().justify_center().child(card);
        overlay::modal(child_id(&self.id, "layer"), Some(scrim_color), [catcher.into_any_element(), centre.into_any_element()], window)
            .into_any_element()
    }
}
