//! Search: the search bar and its docked or full-screen search view
//!
//! Spec: <https://m3.material.io/components/search/specs>
//!
//! The bar is a fully rounded 56 dp pill on the high surface container with a leading search
//! icon, the input with its hint, and trailing icons or an avatar. Focusing it opens the view:
//! docked, a box with extra large corners that grows down from the bar with a 56 dp header, a
//! divider and the suggestions, at least 240 dp tall and at most two thirds of the window; in M3
//! Expressive the contained style instead keeps the bar and drops the suggestions in their own
//! 12 dp box 2 dp below it, at most half the window, as Compose's `ExpandedDockedSearchBarWithGap`
//! does; or full screen, a 72 dp header over the whole window. The docked
//! view opens with Flutter SearchAnchor timing: the bar's container becomes the view's, its color
//! and elevation blend, and the suggestions are revealed from the top as they fade in; closing
//! plays the same motion back. The full-screen view fades over the page. In the view
//! the leading icon turns into a back arrow and a clear button appears once there is text.
//! Escape, the back arrow, or a click outside a docked view closes it. Both styles share these
//! tokens
//! <https://github.com/flutter/flutter/blob/stable/packages/flutter/lib/src/material/search_anchor.dart>

mod style;

use std::rc::Rc;

use gpui::{
    Anchor, AnyElement, App, AppContext, ClickEvent, Context, ElementId, Entity, EventEmitter, FocusHandle, Focusable, InteractiveElement,
    IntoElement, MouseButton, ParentElement, Render, SharedString, Styled, Subscription, Window, div, point, px,
};

use crate::core::color::mix;
use crate::core::theme::ActiveTheme;
use crate::core::tokens::{MotionKey, motion, search_bar as bar, search_view as view};
use crate::features::icon_button::IconButton;
use crate::shared::elevation::shadows;
use crate::shared::feedback_clip;
use crate::shared::icon::{Icon, IconName};
use crate::shared::interaction::{ClickHandler, child_id, round};
use crate::shared::overlay;
use crate::shared::presence::style_presence;
use crate::shared::scroll::SmoothScroll;
use crate::shared::text::Typeset;
use crate::shared::text_input::{TextInput, TextInputEvent};

pub use style::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum SearchViewMode {
    #[default]
    Docked,
    FullScreen,
}

pub type Suggestions = Rc<dyn Fn(&str, &mut Window, &mut App) -> Vec<AnyElement>>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SearchEvent {
    Changed(String),
    Submitted(String),
    Opened,
    Closed,
}

struct TrailingAction {
    icon: IconName,
    label: Option<SharedString>,
    on_click: Option<ClickHandler>,
}

pub struct SearchBar {
    id: ElementId,
    input: Entity<TextInput>,
    trailing: Vec<TrailingAction>,
    avatar: Option<SharedString>,
    mode: SearchViewMode,
    suggestions: Option<Suggestions>,
    active: bool,
    view_focus: FocusHandle,
    returning_to_bar: bool,
    _events: Subscription,
}

impl EventEmitter<SearchEvent> for SearchBar {}

impl Focusable for SearchBar {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.input.focus_handle(cx)
    }
}

impl SearchBar {
    pub fn new(id: impl Into<ElementId>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let input = cx.new(|cx| TextInput::new(window, cx));
        let events = cx.subscribe(&input, |this, input, e: &TextInputEvent, cx| {
            let text = input.read(cx).text().to_string();
            match e {
                TextInputEvent::Changed => cx.emit(SearchEvent::Changed(text)),
                TextInputEvent::Submitted => cx.emit(SearchEvent::Submitted(text)),
                TextInputEvent::Focused => {
                    if !std::mem::take(&mut this.returning_to_bar) && !this.active {
                        this.active = true;
                        cx.emit(SearchEvent::Opened);
                    }
                }
                TextInputEvent::Blurred => this.returning_to_bar = false,
            }
            cx.notify();
        });
        Self {
            id: id.into(),
            input,
            trailing: Vec::new(),
            avatar: None,
            mode: SearchViewMode::Docked,
            suggestions: None,
            active: false,
            view_focus: cx.focus_handle(),
            returning_to_bar: false,
            _events: events,
        }
    }

    pub fn placeholder(self, hint: impl Into<SharedString>, cx: &mut Context<Self>) -> Self {
        let hint = hint.into();
        self.input.update(cx, |i, _| i.set_placeholder(hint));
        self
    }

    pub fn trailing_icon(mut self, icon: impl Into<IconName>) -> Self {
        self.trailing.push(TrailingAction { icon: icon.into(), label: None, on_click: None });
        self
    }

    /// Add a trailing icon button with an accessible label and click handler
    pub fn trailing_action(
        mut self,
        icon: impl Into<IconName>,
        label: impl Into<SharedString>,
        on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.trailing.push(TrailingAction { icon: icon.into(), label: Some(label.into()), on_click: Some(Rc::new(on_click)) });
        self
    }

    /// A 30 dp avatar with these initials at the end of the bar
    pub fn avatar(mut self, initials: impl Into<SharedString>) -> Self {
        self.avatar = Some(initials.into());
        self
    }

    pub fn mode(mut self, mode: SearchViewMode) -> Self {
        self.mode = mode;
        self
    }

    /// Build the view's suggestions for the current query, typically list items
    pub fn suggestions(mut self, f: impl Fn(&str, &mut Window, &mut App) -> Vec<AnyElement> + 'static) -> Self {
        self.suggestions = Some(Rc::new(f));
        self
    }

    pub fn query<'a>(&self, cx: &'a App) -> &'a str {
        self.input.read(cx).text()
    }

    pub fn is_active(&self) -> bool {
        self.active
    }

    /// Close the view, keeping the query
    pub fn close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.active {
            // Keep keyboard navigation on the collapsed bar if a suggestion or the back
            // button had focus. An outside pointer press may still focus its destination
            let input = self.input.focus_handle(cx);
            if !input.is_focused(window) && self.view_focus.contains_focused(window, cx) {
                self.returning_to_bar = true;
                window.focus(&input, cx);
            }
            self.active = false;
            cx.emit(SearchEvent::Closed);
            cx.notify();
        }
    }

    fn header(&self, height: f32, active: bool, cx: &mut Context<Self>) -> gpui::Stateful<gpui::Div> {
        let theme = cx.theme().clone();
        let typo = &theme.typography;
        let empty = self.input.read(cx).is_empty();
        let leading: AnyElement = if active {
            IconButton::standard(("search-back", cx.entity_id()), "arrow_back")
                .accessible_label("Back")
                .content_color(view::HEADER_LEADING_ICON_COLOR)
                .on_click(cx.listener(|this, _, w, cx| this.close(w, cx)))
                .into_any_element()
        } else {
            Icon::new("search").color(theme.color(bar::LEADING_ICON_COLOR)).into_any_element()
        };
        let mut row = div()
            .id(("search-header", cx.entity_id()))
            .flex()
            .items_center()
            .w_full()
            .h(px(height))
            .pl(px(if active { ICON_BUTTON_SPACE } else { SIDE_PADDING }))
            .pr(px(ICON_BUTTON_SPACE))
            .gap(px(if active { ICON_BUTTON_SPACE } else { ICON_TEXT_SPACE }))
            .cursor_text()
            .child(leading)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .text_color(theme.color(bar::INPUT_TEXT_COLOR))
                    .typeset(bar::INPUT_TEXT_FONT, typo)
                    .child(TextInput::element(&self.input, self.id.clone(), cx)),
            );
        row = row.on_mouse_down(
            MouseButton::Left,
            cx.listener(|this, _, window, cx| {
                let focus = this.input.read(cx).focus_handle(cx);
                window.focus(&focus, cx);
                window.prevent_default();
                if !this.active {
                    this.returning_to_bar = false;
                    this.active = true;
                    cx.emit(SearchEvent::Opened);
                    cx.notify();
                }
            }),
        );
        if active && !empty {
            row = row.child(
                IconButton::standard(("search-clear", cx.entity_id()), "close")
                    .accessible_label("Clear")
                    .content_color(view::HEADER_TRAILING_ICON_COLOR)
                    .on_click(cx.listener(|this, _, _, cx| this.input.update(cx, |i, cx| i.set_text("", cx)))),
            );
        }
        if !active {
            for (i, action) in self.trailing.iter().enumerate() {
                let mut btn = IconButton::standard(child_id(&self.id, format!("trailing-{i}")), action.icon.clone())
                    .accessible_label(action.label.clone().unwrap_or_else(|| action.icon.0.clone()))
                    .content_color(bar::TRAILING_ICON_COLOR);
                if let Some(cb) = action.on_click.clone() {
                    btn = btn.on_click(move |e, w, cx| cb(e, w, cx));
                }
                row = row.child(btn);
            }
            if let Some(a) = self.avatar.clone() {
                row = row.child(
                    div().flex().items_center().justify_center().size(px(AVATAR_TARGET)).child(
                        div()
                            .flex()
                            .items_center()
                            .justify_center()
                            .size(px(bar::AVATAR_SIZE))
                            .rounded_full()
                            .bg(theme.color(crate::core::tokens::ColorRole::PrimaryContainer))
                            .text_color(theme.color(crate::core::tokens::ColorRole::OnPrimaryContainer))
                            .typeset(crate::core::tokens::TypeRole::LabelLarge, typo)
                            .child(a),
                    ),
                );
            }
        }
        row
    }
}

impl Render for SearchBar {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme().clone();
        let shadow = theme.colors.shadow;
        let query = self.input.read(cx).text().to_string();
        let active = self.active;
        let dismiss: Option<crate::shared::interaction::ClickHandler> =
            active.then(|| Rc::new(cx.listener(|this, _: &gpui::ClickEvent, w, cx| this.close(w, cx))) as _);
        let tracker = overlay::tracker(&self.id, window, cx);
        let mut root = div()
            .id(("search", cx.entity_id()))
            .relative()
            .min_w(px(MIN_WIDTH))
            .h(px(bar::CONTAINER_HEIGHT))
            .child(overlay::probe(&tracker, cx));
        // The view stays built while it closes; `t` is how far it is open
        let Some(p) = style_presence(&self.id, active, MotionKey::DefaultSpatial, SEARCH_TIMED, window, cx) else {
            let header = self.header(bar::CONTAINER_HEIGHT, false, cx);
            return root
                .child(header.rounded_full().bg(theme.color(bar::CONTAINER_COLOR)).shadow(shadows(bar::CONTAINER_ELEVATION, shadow)))
                .into_any_element();
        };
        let t = p.clamp(0.0, 1.0);
        let list_opacity = reveal(t, 133.0, 233.0);
        let divider_opacity = reveal(t, 0.0, motion::DURATION_SHORT2);
        let lerp = |a: f32, b: f32| a + (b - a) * t;
        let results = self.suggestions.clone().map(|f| f(&query, window, cx)).unwrap_or_default();
        let divider = div().w_full().h(px(DIVIDER_THICKNESS)).bg(theme.color(view::DIVIDER_COLOR)).opacity(divider_opacity);
        let container = mix(theme.color(bar::CONTAINER_COLOR), theme.color(view::CONTAINER_COLOR), t);
        match self.mode {
            SearchViewMode::Docked => {
                let Some(target) = overlay::bounds(&tracker, cx) else {
                    window.request_animation_frame();
                    return root.into_any_element();
                };
                let header_height = lerp(bar::CONTAINER_HEIGHT, view::DOCKED_HEADER_CONTAINER_HEIGHT);
                let header = self.header(header_height, active, cx);
                // M3 Expressive uses the contained style: the results drop down in their own box
                // below a gap instead of under a divider, and may take less of the window
                let contained = theme.style.is_expressive();
                let max_ratio = if contained { DOCKED_CONTAINED_MAX_HEIGHT_RATIO } else { DOCKED_MAX_HEIGHT_RATIO };
                let max_total = f32::from(window.viewport_size().height) * max_ratio;
                let min_total = DOCKED_MIN_HEIGHT.min(max_total);
                let chrome = view::DOCKED_HEADER_CONTAINER_HEIGHT + if contained { DOCKED_DROPDOWN_GAP } else { DIVIDER_THICKNESS };
                // The suggestions keep their natural height, capped by the spec's share of the
                // window and scrolled beyond it, measured last frame, and are revealed from the
                // top by a clip that grows with the view
                let measured = overlay::tracker(&child_id(&self.id, "results"), window, cx);
                let locked_h = window.use_keyed_state(child_id(&self.id, "results-h"), cx, |_, _| 0.0f32);
                let cur_h = overlay::bounds(&measured, cx).map_or(0.0, |b| f32::from(b.size.height));
                let natural = locked_h.update(cx, |h, _| {
                    if cur_h > 1.0 && (*h <= 1.0 || t >= 0.995) {
                        *h = cur_h;
                    }
                    (*h > 1.0).then_some(*h)
                });
                if natural.is_none() && t < 0.995 {
                    window.request_animation_frame();
                }
                let list = div().flex().flex_col().min_h(px((min_total - chrome).max(0.0))).max_h(px((max_total - chrome).max(0.0))).child(
                    SmoothScroll::vertical(child_id(&self.id, "docked-results"))
                        .child(div().flex().flex_col().pb(px(VIEW_BOTTOM)).opacity(list_opacity).children(results)),
                );
                let mut body = div().relative().flex().flex_col().flex_none();
                let elevation = shadows(lerp(bar::CONTAINER_ELEVATION, view::CONTAINER_ELEVATION), shadow);
                body = if contained {
                    let r = DOCKED_DROPDOWN_SHAPE.corners();
                    let dropdown = round(div().overflow_hidden().bg(theme.color(view::CONTAINER_COLOR)), r).shadow(elevation.clone());
                    body.pt(px(DOCKED_DROPDOWN_GAP)).child(dropdown.child(feedback_clip::rounded(r, list)))
                } else {
                    body.child(divider).child(list)
                };
                let body = body.child(overlay::probe(&measured, cx));
                let mut reveal = div().flex().flex_col();
                if t < 0.995 {
                    reveal = reveal.overflow_hidden();
                    reveal = if contained {
                        // The dropdown casts its own shadow, so the clip reaches past it on the sides
                        // and below by the shadow's extent, with margins that keep the layout
                        let e = DOCKED_DROPDOWN_SHADOW;
                        match natural {
                            Some(h) => reveal.h(px(h * t + e)).mx(px(-e)).px(px(e)).mb(px(-e)).pb(px(e)).child(body),
                            None => reveal.relative().h(px(0.0)).opacity(0.0).child(div().absolute().top_0().left_0().w_full().child(body)),
                        }
                    } else {
                        match natural {
                            Some(h) => reveal.h(px(h * t)).child(body),
                            None => reveal.relative().h(px(0.0)).opacity(0.0).child(div().absolute().top_0().left_0().w_full().child(body)),
                        }
                    };
                } else {
                    reveal = reveal.child(body);
                }
                // Occludes the page, so the list below an open view gets no hover or clicks
                let mut panel = div().id(("search-view", cx.entity_id())).occlude().flex().flex_col().w(target.size.width);
                panel = if contained {
                    // The bar keeps its pill and color, the dropdown carries the view's container
                    panel.child(header.rounded_full().bg(theme.color(bar::CONTAINER_COLOR)).shadow(elevation)).child(reveal)
                } else {
                    let r = view::DOCKED_CONTAINER_SHAPE.corners().top_start;
                    panel.rounded(px(r)).overflow_hidden().bg(container).shadow(elevation).child(header).child(reveal)
                };
                // A view on its way out is already closed
                if active {
                    panel = panel.on_mouse_down_out(cx.listener(|this, e: &gpui::MouseDownEvent, w, cx| {
                        if e.button == MouseButton::Left {
                            this.close(w, cx);
                        }
                    }));
                }
                let panel = overlay::focus_scope(panel, &self.view_focus, dismiss);
                let panel = if contained {
                    panel.into_any_element()
                } else {
                    feedback_clip::rounded(view::DOCKED_CONTAINER_SHAPE.corners(), panel).into_any_element()
                };
                root = root.child(overlay::popup(target, Anchor::TopLeft, Anchor::TopLeft, point(px(0.0), px(0.0)), panel));
            }
            SearchViewMode::FullScreen => {
                let viewport = window.viewport_size();
                let initial = overlay::bounds(&tracker, cx)
                    .unwrap_or_else(|| gpui::Bounds::new(point(px(0.0), px(0.0)), gpui::size(viewport.width, px(bar::CONTAINER_HEIGHT))));
                let header = self.header(lerp(bar::CONTAINER_HEIGHT, view::FULL_SCREEN_HEADER_CONTAINER_HEIGHT), active, cx);
                let panel = div()
                    .id(("search-full", cx.entity_id()))
                    .absolute()
                    .top(initial.origin.y * (1.0 - t))
                    .left(initial.origin.x * (1.0 - t))
                    .w(initial.size.width + (viewport.width - initial.size.width) * t)
                    .h(initial.size.height + (viewport.height - initial.size.height) * t)
                    .overflow_hidden()
                    .flex()
                    .flex_col()
                    .rounded(px(lerp(bar::CONTAINER_HEIGHT / 2.0, 0.0)))
                    .bg(container)
                    .child(header.flex_none())
                    .child(divider.flex_none())
                    .child(
                        div().flex_1().min_h_0().child(
                            SmoothScroll::vertical(child_id(&self.id, "full-results"))
                                .child(div().flex().flex_col().opacity(list_opacity).children(results)),
                        ),
                    );
                let panel = overlay::focus_scope(panel, &self.view_focus, dismiss);
                root = root.child(overlay::modal(("search-layer", cx.entity_id()), None, [panel.into_any_element()], window));
            }
        }
        root.into_any_element()
    }
}
