//! App bars: top app bars (small, center aligned, medium, large) and the bottom app bar
//!
//! Specs:
//! - <https://m3.material.io/components/app-bars/specs>
//! - <https://m3.material.io/components/bottom-app-bar/specs> (baseline; M3 Expressive moves
//!   bottom actions to the docked toolbar)
//!
//! Every top bar has a 64 dp row with a navigation icon 4 dp from the start and actions ending
//! 4 dp from the end. Small bars put the title in that row (title large, 16 dp from the start
//! without a navigation icon), center aligned bars centre it. Medium and large bars add a title
//! area below the row. Baseline (`Md3`) medium bars are 112 dp with a headline small title 24 dp
//! from the bottom, large bars 152 dp with headline medium 28 dp from the bottom. Expressive
//! (`M3e`) flexible bars are 112 dp (headline medium) and 120 dp (display small) and grow to 136
//! and 152 dp with a subtitle. [`TopAppBar::collapse`] shrinks the title area toward the small
//! bar as content scrolls; content scrolled under any bar switches it to the on-scroll color

mod style;

use gpui::{
    AnyElement, App, ElementId, InteractiveElement, IntoElement, ParentElement, RenderOnce, ScrollHandle, SharedString, Styled, Window,
    div, px,
};

use crate::core::color::mix;
use crate::core::motion::{TimedSpec, curve, settle};
use crate::core::theme::ActiveTheme;
use crate::core::tokens::{MotionKey, TypeRole, app_bar as tk, app_bar_small as small, bottom_app_bar as bottom};
use crate::shared::elevation::shadows;
use crate::shared::interaction::child_id;
use crate::shared::text::Typeset;
use crate::shared::tween::DualTrack;

pub use style::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum TopAppBarSize {
    #[default]
    Small,
    CenterAligned,
    Medium,
    Large,
}

#[derive(IntoElement)]
pub struct TopAppBar {
    id: ElementId,
    size: TopAppBarSize,
    title: SharedString,
    subtitle: Option<SharedString>,
    navigation: Option<AnyElement>,
    actions: Vec<AnyElement>,
    scrolled: bool,
    collapse: f32,
    scroll_handle: Option<ScrollHandle>,
}

impl TopAppBar {
    pub fn new(id: impl Into<ElementId>, size: TopAppBarSize, title: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            size,
            title: title.into(),
            subtitle: None,
            navigation: None,
            actions: Vec::new(),
            scrolled: false,
            collapse: 0.0,
            scroll_handle: None,
        }
    }

    pub fn small(id: impl Into<ElementId>, title: impl Into<SharedString>) -> Self {
        Self::new(id, TopAppBarSize::Small, title)
    }

    pub fn center_aligned(id: impl Into<ElementId>, title: impl Into<SharedString>) -> Self {
        Self::new(id, TopAppBarSize::CenterAligned, title)
    }

    pub fn medium(id: impl Into<ElementId>, title: impl Into<SharedString>) -> Self {
        Self::new(id, TopAppBarSize::Medium, title)
    }

    pub fn large(id: impl Into<ElementId>, title: impl Into<SharedString>) -> Self {
        Self::new(id, TopAppBarSize::Large, title)
    }

    /// Second line under the title, M3 Expressive only
    pub fn subtitle(mut self, subtitle: impl Into<SharedString>) -> Self {
        self.subtitle = Some(subtitle.into());
        self
    }

    /// Leading icon button, such as menu or back
    pub fn navigation(mut self, el: impl IntoElement) -> Self {
        self.navigation = Some(el.into_any_element());
        self
    }

    /// Trailing icon buttons or an avatar
    pub fn action(mut self, el: impl IntoElement) -> Self {
        self.actions.push(el.into_any_element());
        self
    }

    /// Content is scrolled under the bar: switch to the on-scroll container color
    pub fn scrolled(mut self, scrolled: bool) -> Self {
        self.scrolled = scrolled;
        self
    }

    /// How far a medium or large bar has collapsed toward the small bar, from 0 to 1
    pub fn collapse(mut self, collapse: f32) -> Self {
        self.collapse = collapse.clamp(0.0, 1.0);
        self
    }

    /// Link a scrollable body's `ScrollHandle` so scrolled-under elevation and medium/large collapse
    /// update automatically as the user scrolls (matches Flutter `SliverAppBar` / `scrolledUnderElevation`)
    pub fn scroll_handle(mut self, handle: ScrollHandle) -> Self {
        self.scroll_handle = Some(handle);
        self
    }
}

impl RenderOnce for TopAppBar {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let style = cx.theme().style;
        let expressive = style.is_expressive();
        let subtitle = self.subtitle.filter(|_| expressive);
        let (expanded_h, title_font, subtitle_font, title_bottom) = metrics(self.size, expressive, subtitle.is_some());
        let tall = matches!(self.size, TopAppBarSize::Medium | TopAppBarSize::Large);
        let scroll_y = self.scroll_handle.as_ref().map_or(0.0, |h| (-f32::from(h.offset().y)).max(0.0));
        let auto_scrolled = self.scrolled || scroll_y > 1.0;
        let auto_collapse = if tall && self.scroll_handle.is_some() {
            let span = (expanded_h - ROW_HEIGHT).max(1.0);
            (scroll_y / span).clamp(0.0, 1.0).max(self.collapse)
        } else {
            self.collapse
        };
        let scrolled_anim =
            window.use_keyed_state(child_id(&self.id, "scrolled"), cx, |_, _| DualTrack::at(if auto_scrolled { 1.0 } else { 0.0 }));
        let scroll_spec = TimedSpec::symmetric(SCROLLED_UNDER_MS, curve::EASE_OUT);
        if scrolled_anim.update(cx, |s, cx| {
            s.advance(style, if auto_scrolled { 1.0 } else { 0.0 }, MotionKey::FastEffects, settle::FADE, scroll_spec, cx)
        }) {
            window.request_animation_frame();
        }
        let scrolled_t = scrolled_anim.read(cx).value().clamp(0.0, 1.0);
        let theme = cx.theme();
        let typo = &theme.typography;
        let k = if tall { auto_collapse } else { 0.0 };
        let height = expanded_h + (ROW_HEIGHT - expanded_h) * k;
        // The on-scroll color fades in as the bar collapses or content scrolls under it
        let scroll = scrolled_t.max(k);
        let bg = mix(theme.color(tk::CONTAINER_COLOR), theme.color(tk::ON_SCROLL_CONTAINER_COLOR), scroll);
        let title_color = theme.color(tk::TITLE_COLOR);
        let subtitle_color = theme.color(tk::SUBTITLE_COLOR);
        let has_nav = self.navigation.is_some();
        let heading = |role: TypeRole, sub: Option<SharedString>, centered: bool| {
            let mut col = div().flex().flex_col().min_w_0();
            if centered {
                col = col.items_center();
            }
            col = col.child(div().text_color(title_color).typeset(role, typo).truncate().child(self.title.clone()));
            if let Some(s) = sub {
                col = col.child(div().text_color(subtitle_color).typeset(subtitle_font, typo).truncate().child(s));
            }
            col
        };

        let mut row =
            div().relative().flex().items_center().w_full().h(px(ROW_HEIGHT)).pl(px(tk::LEADING_SPACE)).pr(px(tk::TRAILING_SPACE));
        if let Some(nav) = self.navigation {
            row = row.child(div().flex_none().text_color(theme.color(tk::LEADING_ICON_COLOR)).child(nav));
        }
        let title_pad = if has_nav { NAV_TITLE_SPACE } else { TITLE_START - tk::LEADING_SPACE };
        match self.size {
            TopAppBarSize::Small => {
                row = row.child(div().flex_1().min_w_0().pl(px(title_pad)).child(heading(title_font, subtitle.clone(), false)));
            }
            TopAppBarSize::CenterAligned => {
                row = row.child(div().flex_1());
                // Centred on the bar, not on the space between the icons
                row = row.child(
                    div().absolute().left_0().right_0().top_0().bottom_0().flex().items_center().justify_center().child(heading(
                        title_font,
                        subtitle.clone(),
                        true,
                    )),
                );
            }
            TopAppBarSize::Medium | TopAppBarSize::Large => {
                // The small title fades in over the row as the large one collapses away
                let small_title = div().flex_1().min_w_0().pl(px(title_pad)).opacity(((k - 0.5) * 2.0).clamp(0.0, 1.0)).child(heading(
                    small::TITLE_FONT,
                    None,
                    false,
                ));
                row = row.child(small_title);
            }
        }
        let actions =
            div().flex().flex_none().items_center().gap(px(tk::ICON_BUTTON_SPACE)).text_color(theme.color(tk::TRAILING_ICON_COLOR));
        row = row.child(actions.children(self.actions));

        let mut bar = div().id(self.id).flex().flex_col().w_full().h(px(height)).overflow_hidden().bg(bg).child(row);
        if tall {
            let fade = (1.0 - k * 2.0).clamp(0.0, 1.0);
            bar = bar.child(
                div()
                    .flex_1()
                    .flex()
                    .flex_col()
                    .justify_end()
                    .px(px(TITLE_START))
                    .pb(px(title_bottom))
                    .opacity(fade)
                    .child(heading(title_font, subtitle, false)),
            );
        }
        bar
    }
}

/// Bottom app bar: actions at the start, an optional FAB at the end
#[derive(IntoElement)]
pub struct BottomAppBar {
    id: ElementId,
    actions: Vec<AnyElement>,
    fab: Option<AnyElement>,
}

impl BottomAppBar {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self { id: id.into(), actions: Vec::new(), fab: None }
    }

    pub fn action(mut self, el: impl IntoElement) -> Self {
        self.actions.push(el.into_any_element());
        self
    }

    /// A FAB at the end; give it the lowered style, the bar casts the shadow
    pub fn fab(mut self, el: impl IntoElement) -> Self {
        self.fab = Some(el.into_any_element());
        self
    }
}

impl RenderOnce for BottomAppBar {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        div()
            .id(self.id)
            .flex()
            .items_center()
            .w_full()
            .h(px(bottom::CONTAINER_HEIGHT))
            .pl(px(BOTTOM_START))
            .pr(px(BOTTOM_END))
            .bg(theme.color(bottom::CONTAINER_COLOR))
            .shadow(shadows(bottom::CONTAINER_ELEVATION, theme.colors.shadow))
            .child(div().flex().flex_1().items_center().children(self.actions))
            .children(self.fab)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flexible_bars_grow_with_a_subtitle() {
        assert_eq!(metrics(TopAppBarSize::Medium, false, false).0, 112.0);
        assert_eq!(metrics(TopAppBarSize::Large, false, false).0, 152.0);
        assert_eq!(metrics(TopAppBarSize::Medium, true, true).0, 136.0);
        assert_eq!(metrics(TopAppBarSize::Large, true, false), (120.0, TypeRole::DisplaySmall, TypeRole::TitleMedium, 20.0));
    }
}
