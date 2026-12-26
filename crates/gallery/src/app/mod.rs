//! Gallery shell: a navigation rail beside the current scene, with the app's snackbars
//!
//! Switching destinations fades the new scene in on the effects spring: top level destinations
//! are not related, so the transitions spec asks for a quick fade rather than a lateral or
//! container transition, <https://m3.material.io/styles/motion/transitions/applying-transitions>

use gpui::{App, Context, FocusHandle, IntoElement, ParentElement, Render, Styled, Window, div, prelude::*};
use material_gpui::core::motion::{TimedSpec, curve, settle};
use material_gpui::core::tokens::{MotionKey, motion};
use material_gpui::features::badge::Badge;
use material_gpui::features::icon_button::IconButton;
use material_gpui::features::navigation_bar::Destination;
use material_gpui::features::navigation_rail::NavigationRail;
use material_gpui::features::snackbar::{self, Snackbar};
use material_gpui::prelude::*;
use material_gpui::shared::tween::DualTrack;

use crate::features::{Demo, Inputs, Page, Snack, unread};

pub struct Gallery {
    page: Page,
    pub demo: Demo,
    /// Text entry entities, built on the first render since they need a window
    inputs: Option<Inputs>,
    /// Root focus, so key bindings such as Tab reach the root element before anything is focused
    focus: FocusHandle,
    /// Keep a dismissed notice mounted long enough for its exit animation
    last_snack: Option<Snack>,
    /// Dual-track fade-in progress for top-level destination switches (Flutter fade-through in Md3, spring in M3e)
    scene_fade: DualTrack,
}

impl Gallery {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        material_gpui::follow_window(window, cx);
        // `GALLERY_PAGE=photos` opens a scene directly
        let page = std::env::var("GALLERY_PAGE").ok().and_then(|p| Page::find(&p)).unwrap_or(Page::ALL[0]);
        let this = Self::with_page(page, cx);
        window.focus(&this.focus, cx);
        cx.on_focus_lost(window, |this, window, cx| {
            let target = window.focus_lost_restore_target(cx).unwrap_or_else(|| this.focus.clone());
            window.focus(&target, cx);
        })
        .detach();
        this
    }

    /// A gallery showing `page` that does not follow the window appearance, for offscreen rendering
    pub fn with_page(page: Page, cx: &mut App) -> Self {
        Self { page, demo: Demo::default(), inputs: None, focus: cx.focus_handle(), last_snack: None, scene_fade: DualTrack::at(1.0) }
    }

    pub fn focus_handle(&self) -> &FocusHandle {
        &self.focus
    }
}

impl Snack {
    fn presentation(self) -> (gpui::ElementId, &'static str, Option<&'static str>) {
        match self {
            Self::Archived(mail) => (("mail-archived", mail).into(), "Conversation archived", Some("Undo")),
            Self::Deleted(mail) => (("mail-deleted", mail).into(), "Conversation moved to trash", Some("Undo")),
            Self::Sent => ("snack-sent".into(), "Message sent", None),
            Self::Shared => ("snack-shared".into(), "Link copied", None),
            Self::Booked => ("snack-booked".into(), "Your stay in Kyoto is booked", Some("View")),
            Self::Reset => ("snack-reset".into(), "Settings reset", None),
        }
    }
}

impl Render for Gallery {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.inputs.is_none() {
            self.inputs = Some(Inputs::new(window, cx));
        }
        let inputs = self.inputs.clone().expect("built above");
        let theme = cx.theme();
        let style = theme.style;
        let expressive = style.is_expressive();
        let surface = theme.color(ColorRole::Surface);
        let on_surface = theme.color(ColorRole::OnSurface);
        let family = theme.typography.plain.clone();

        let selected = Page::ALL.iter().position(|&p| p == self.page).unwrap_or(0);
        let mut rail = NavigationRail::new("gallery-rail", selected).expanded(self.demo.rail_expanded);
        if expressive {
            let open = self.demo.rail_expanded;
            rail = rail.header(IconButton::standard("rail-menu", if open { "menu_open" } else { "menu" }).on_click(cx.listener(
                move |this, _, _, cx| {
                    this.demo.rail_expanded = !open;
                    cx.notify();
                },
            )));
        }
        let mail_unread = unread(&self.demo);
        for page in Page::ALL {
            let mut d = Destination::new(page.icon(), page.name());
            if page == Page::Mail && mail_unread > 0 {
                d = d.badge(Badge::count(mail_unread));
            }
            rail = rail.destination(d);
        }
        let select = cx.listener(|this, i: &usize, _, cx| {
            let next = Page::ALL[*i];
            if this.page != next {
                this.page = next;
                this.scene_fade.snap(0.0);
                cx.notify();
            }
        });
        let rail = rail.on_select(move |i, w, cx| select(&i, w, cx));

        let fade_spec = TimedSpec::symmetric(motion::DURATION_SHORT4, curve::STANDARD_DECELERATE);
        if self.scene_fade.advance(style, 1.0, MotionKey::FastEffects, settle::FADE, fade_spec, cx) {
            window.request_animation_frame();
        }
        let scene_opacity = self.scene_fade.value().clamp(0.0, 1.0);

        let demo = self.demo.clone();
        let scene = self.page.render(&demo, &inputs, window, cx);
        self.last_snack = demo.snackbar.or(self.last_snack);
        let snackbar = self.last_snack.map(|snack| {
            let (id, message, action) = snack.presentation();
            let hide = cx.listener(move |this, _, _, cx| {
                if this.demo.snackbar == Some(snack) {
                    this.demo.snackbar = None;
                    cx.notify();
                }
            });
            let mut bar = Snackbar::new(id, message, demo.snackbar == Some(snack)).on_dismiss(hide);
            if let Some(label) = action {
                let undo = cx.listener(move |this, _, _, cx| {
                    if this.demo.snackbar != Some(snack) {
                        return;
                    }
                    if let Snack::Archived(mail) | Snack::Deleted(mail) = snack {
                        this.demo.mail_archived &= !(1 << mail);
                    }
                    this.demo.snackbar = None;
                    cx.notify();
                });
                bar = bar.action(label, undo).timeout(snackbar::LONG);
            } else {
                bar = bar.timeout(snackbar::SHORT);
            }
            bar
        });

        material_gpui::focus_navigation(div().id("gallery").track_focus(&self.focus))
            .size_full()
            .flex()
            .bg(surface)
            .text_color(on_surface)
            .font_family(family)
            .child(rail)
            .child(div().id(("scene", selected)).flex_1().min_w_0().h_full().opacity(scene_opacity).child(scene))
            .children(snackbar)
    }
}
