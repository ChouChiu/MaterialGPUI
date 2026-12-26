//! Mail: a list-detail inbox
//!
//! Search bar, primary tabs with badges, filter chips, a list of conversations and an extended
//! FAB on the list pane; the reading pane has tooltips on its icon buttons, an overflow menu,
//! assist and suggestion chips and reply buttons. Archiving shows a snackbar with undo,
//! deleting asks in a dialog, composing opens a full-screen dialog of text fields and the
//! folder button opens a modal navigation drawer
//!
//! Conversations form one connected group with large outside corners, small inside corners,
//! tonal selection and vertically centered avatars
//! Spec: <https://m3.material.io/components/lists/specs>

use gpui::prelude::FluentBuilder;
use gpui::{AnyElement, Context, IntoElement, ParentElement, ScrollHandle, Styled, div, px};
use material_gpui::core::tokens::{navigation_rail_collapsed as collapsed_rail, navigation_rail_expanded as expanded_rail};
use material_gpui::features::badge::Badge;
use material_gpui::features::banner::MaterialBanner;
use material_gpui::features::chip::Chip;
use material_gpui::features::dialog::Dialog;
use material_gpui::features::fab::ExtendedFab;
use material_gpui::features::icon_button::IconButton;
use material_gpui::features::list::{Leading, List, ListItem, Trailing};
use material_gpui::features::menu::{DropdownMenu, Menu, MenuItem};
use material_gpui::features::navigation_bar::Destination;
use material_gpui::features::navigation_drawer::NavigationDrawer;
use material_gpui::features::refresh_indicator::RefreshIndicator;
use material_gpui::features::tabs::{Tab, Tabs};
use material_gpui::features::tooltip::Tooltip;
use material_gpui::prelude::*;
use material_gpui::shared::icon::Icon;

use super::space;
use super::{Demo, Inputs, Snack, avatar, pane, pick, set, text};
use crate::app::Gallery;

struct Mail {
    from: &'static str,
    initials: &'static str,
    subject: &'static str,
    body: &'static str,
    time: &'static str,
    tab: usize,
    attachment: bool,
    unread: bool,
}

const MAILS: [Mail; 9] = [
    Mail {
        from: "Ali Connors",
        initials: "A",
        subject: "Brunch this weekend?",
        body: "I'll be in your neighborhood doing errands this weekend. Do you want to grab brunch? The new place on the corner opens at nine and I hear the pancakes are worth the wait.",
        time: "8:24 AM",
        tab: 0,
        attachment: false,
        unread: true,
    },
    Mail {
        from: "Kyoto Stays",
        initials: "K",
        subject: "Your booking is confirmed",
        body: "Thanks for booking with us. Your room is ready from 3 PM on November 20, and your itinerary and tickets are attached. Reply to this message if your plans change.",
        time: "7:02 AM",
        tab: 0,
        attachment: true,
        unread: true,
    },
    Mail {
        from: "Sandra Adams",
        initials: "S",
        subject: "Summer BBQ photos",
        body: "Here are the photos from the barbecue. The one of the dog stealing the corn is my favorite, I think it should be framed.",
        time: "Yesterday",
        tab: 0,
        attachment: true,
        unread: false,
    },
    Mail {
        from: "Trevor Hansen",
        initials: "T",
        subject: "Recipe to try",
        body: "Oui oui! I finally wrote down the recipe for the tart. Use cold butter and do not skip resting the dough, it makes all the difference.",
        time: "Yesterday",
        tab: 0,
        attachment: false,
        unread: true,
    },
    Mail {
        from: "Britta Holt",
        initials: "B",
        subject: "Quarterly review notes",
        body: "Attached are the notes from today's review. The short version: we ship the new onboarding next month, and the team offsite moves to spring.",
        time: "Mon",
        tab: 0,
        attachment: true,
        unread: false,
    },
    Mail {
        from: "Jennifer Kim",
        initials: "J",
        subject: "Tagged you in a photo",
        body: "Jennifer tagged you in a photo from the climbing gym. Take a look and add a comment.",
        time: "9:12 AM",
        tab: 1,
        attachment: false,
        unread: true,
    },
    Mail {
        from: "Kai Ito",
        initials: "K",
        subject: "Started following you",
        body: "Kai Ito started following your travel journal. You have 3 new followers this week.",
        time: "Sun",
        tab: 1,
        attachment: false,
        unread: false,
    },
    Mail {
        from: "Library",
        initials: "L",
        subject: "A book you reserved is ready",
        body: "The Left Hand of Darkness is ready for pickup at the central branch until November 17.",
        time: "6:40 AM",
        tab: 2,
        attachment: false,
        unread: true,
    },
    Mail {
        from: "Bank",
        initials: "B",
        subject: "Your statement is available",
        body: "Your November statement is ready to view in the app.",
        time: "Fri",
        tab: 2,
        attachment: true,
        unread: false,
    },
];

const FOLDERS: [(&str, &str); 6] =
    [("inbox", "Inbox"), ("star", "Starred"), ("send", "Sent"), ("draft", "Drafts"), ("label", "Family"), ("label", "Work")];

const fn bit(i: usize) -> u32 {
    1 << i
}

fn is_unread(d: &Demo, i: usize) -> bool {
    MAILS[i].unread && d.mail_read & bit(i) == 0 && d.mail_archived & bit(i) == 0
}

pub fn unread(d: &Demo) -> u32 {
    (0..MAILS.len()).filter(|&i| MAILS[i].tab == 0 && is_unread(d, i)).count() as u32
}

fn visible(d: &Demo, i: usize) -> bool {
    let m = &MAILS[i];
    let f = d.mail_filters;
    m.tab == d.mail_tab
        && d.mail_archived & bit(i) == 0
        && (f & 1 == 0 || is_unread(d, i))
        && (f & 2 == 0 || d.mail_starred & bit(i) != 0)
        && (f & 4 == 0 || m.attachment)
}

const LIST_WIDTH: f32 = 440.0;
const READING_MIN_WIDTH: f32 = 280.0;

pub fn scene(demo: &Demo, inputs: &Inputs, window: &mut gpui::Window, cx: &mut Context<Gallery>) -> AnyElement {
    let theme = cx.theme().clone();
    let rail_width = match (theme.style.is_expressive(), demo.rail_expanded) {
        (true, true) => expanded_rail::CONTAINER_WIDTH_MINIMUM,
        (true, false) => collapsed_rail::CONTAINER_WIDTH,
        (false, _) => collapsed_rail::NARROW_CONTAINER_WIDTH,
    };
    let compact = window.viewport_size().width < px(rail_width + LIST_WIDTH + READING_MIN_WIDTH + space::MARGIN + space::ITEM);

    let tab_unread = |tab: usize| (0..MAILS.len()).filter(|&i| MAILS[i].tab == tab && is_unread(demo, i)).count() as u32;
    let tabs = Tabs::primary("mail-tabs", demo.mail_tab)
        .tab(Tab::new("Primary").icon("inbox"))
        .tab(Tab::new("Social").icon("group").badge(Badge::count(tab_unread(1))))
        .tab(Tab::new("Updates").icon("info").badge(Badge::dot()))
        .on_select(pick(cx, |d, i| d.mail_tab = i));
    let filters = ["Unread", "Starred", "Attachments"]
        .into_iter()
        .enumerate()
        .map(|(i, label)| {
            Chip::filter(("mail-filter", i), label, demo.mail_filters & bit(i) != 0).on_click(set(cx, move |d| d.mail_filters ^= bit(i)))
        })
        .collect::<Vec<_>>();
    let items: Vec<_> = (0..MAILS.len())
        .filter(|&i| visible(demo, i))
        .map(|i| {
            let m = &MAILS[i];
            let mut item = ListItem::new(("mail", i), m.from)
                .supporting(format!("{} · {}", m.subject, m.body), 2)
                .leading(Leading::Avatar(m.initials.into()))
                .center_leading(true)
                .trailing(Trailing::Text(m.time.into()))
                .container_color(ColorRole::SurfaceContainerLow)
                .selected(demo.mail_open == i)
                .on_click(set(cx, move |d| {
                    d.mail_open = i;
                    d.mail_detail = true;
                    d.mail_read |= bit(i);
                }));
            if is_unread(demo, i) {
                item = item.overline("New");
            }
            item
        })
        .collect();
    let list = if items.is_empty() {
        div()
            .flex()
            .flex_col()
            .items_center()
            .gap(px(12.0))
            .pt(px(64.0))
            .child(Icon::new("mark_email_read").size(48.0).color(theme.color(ColorRole::OnSurfaceVariant)))
            .child(text(TypeRole::BodyLarge, ColorRole::OnSurfaceVariant, "You're all caught up", &theme))
            .into_any_element()
    } else {
        List::new("mail-cards").segmented(true).items(items).into_any_element()
    };
    let compose = ExtendedFab::new("compose", "Compose").icon("edit").on_click(set(cx, |d| d.compose = true));
    let list_scroll = window.use_keyed_state("mail-list-scroll-handle", cx, |_, _| ScrollHandle::new()).read(cx).clone();
    let list_pane = div()
        .relative()
        .flex()
        .flex_col()
        .flex_none()
        .when(compact, |el| el.w_full())
        .when(!compact, |el| el.w(px(LIST_WIDTH)))
        .h_full()
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(4.0))
                .px(px(8.0))
                .py(px(8.0))
                .child(IconButton::standard("mail-folders", "menu").on_click(set(cx, |d| d.folders = true)))
                .child(div().flex_1().min_w_0().child(inputs.mail_search.clone())),
        )
        .child(tabs)
        .child(div().flex().flex_wrap().gap(px(space::ITEM)).px(px(space::MARGIN)).py(px(12.0)).children(filters))
        .child(
            div().flex_1().min_h_0().child(
                RefreshIndicator::new(
                    "mail-refresh",
                    demo.mail_refreshing,
                    material_gpui::shared::scroll::SmoothScroll::vertical("mail-list-scroll")
                        .handle(list_scroll.clone())
                        .child(div().px(px(space::MARGIN)).pb(px(96.0)).child(list)),
                )
                .scroll_handle(list_scroll)
                .on_refresh({
                    let l = cx.listener(|this, _: &(), window, cx| {
                        this.demo.mail_refreshing = true;
                        cx.notify();
                        let entity = cx.entity().clone();
                        window
                            .spawn(cx, async move |cx| {
                                cx.background_executor().timer(std::time::Duration::from_millis(900)).await;
                                cx.update(|window, cx| {
                                    entity.update(cx, |this, cx| {
                                        this.demo.mail_refreshing = false;
                                        this.demo.mail_banner = false;
                                        cx.notify();
                                    });
                                    window.refresh();
                                })
                                .ok();
                            })
                            .detach();
                    });
                    move |w, cx| l(&(), w, cx)
                }),
            ),
        )
        .child(div().absolute().right(px(16.0)).bottom(px(16.0)).child(compose));

    let open = demo.mail_open;
    let reading = if visible(demo, open) || (MAILS[open].tab == demo.mail_tab && demo.mail_archived & bit(open) == 0) {
        reading_pane(demo, compact, &theme, cx)
    } else {
        div()
            .size_full()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(px(12.0))
            .child(Icon::new("drafts").size(48.0).color(theme.color(ColorRole::OnSurfaceVariant)))
            .child(text(TypeRole::BodyLarge, ColorRole::OnSurfaceVariant, "No conversation selected", &theme))
            .into_any_element()
    };

    let delete = Dialog::new("mail-delete", demo.mail_delete)
        .icon("delete")
        .headline("Delete conversation?")
        .supporting("It moves to the trash and is deleted for good after 30 days.")
        .action("Cancel", set(cx, |d| d.mail_delete = false))
        .action(
            "Delete",
            set(cx, |d| {
                d.mail_delete = false;
                d.mail_archived |= bit(d.mail_open);
                d.mail_detail = false;
                d.snackbar = Some(Snack::Deleted(d.mail_open));
            }),
        )
        .on_dismiss(set(cx, |d| d.mail_delete = false));
    let compose_dialog = Dialog::full_screen("compose-dialog", demo.compose)
        .headline("New message")
        .action(
            "Send",
            set(cx, |d| {
                d.compose = false;
                d.snackbar = Some(Snack::Sent);
            }),
        )
        .on_dismiss(set(cx, |d| d.compose = false))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(space::GROUP))
                .pt(px(16.0))
                .child(inputs.to.clone())
                .child(inputs.subject.clone())
                .child(inputs.body.clone()),
        );
    let mut drawer = NavigationDrawer::modal("mail-drawer", demo.folder, demo.folders).headline("Mail");
    for (i, (icon, label)) in FOLDERS.into_iter().enumerate() {
        if i == 4 {
            drawer = drawer.divider().headline("Labels");
        }
        let count = match i {
            0 => Some(unread(demo).to_string().into()),
            3 => Some("3".into()),
            _ => None,
        };
        drawer = drawer.destination(Destination::new(icon, label), count);
    }
    let drawer = drawer
        .on_select(pick(cx, |d, i| {
            d.folder = i;
            d.folders = false;
        }))
        .on_dismiss(set(cx, |d| d.folders = false));

    div()
        .size_full()
        .flex()
        .pr(px(16.0))
        .pb(px(16.0))
        .when(!compact || !demo.mail_detail, |el| el.child(list_pane))
        // The spacing is a margin, not a flex gap: the dialogs and the drawer below are zero-size
        // flex children, and each would take a gap of its own on the trailing edge
        .when(!compact || demo.mail_detail, |el| {
            el.child(pane(&theme).flex_1().min_w_0().mt(px(8.0)).ml(px(8.0)).overflow_hidden().child(reading))
        })
        .child(delete)
        .child(compose_dialog)
        .child(drawer)
        .into_any_element()
}

/// Longest line of body text in the reading pane, about 90 characters of body large
const READING_MEASURE: f32 = 720.0;

fn reading_pane(demo: &Demo, compact: bool, theme: &Theme, cx: &mut Context<Gallery>) -> AnyElement {
    let i = demo.mail_open;
    let m = &MAILS[i];
    let starred = demo.mail_starred & bit(i) != 0;
    let menu_open = demo.mail_menu;
    let tip = |id: &'static str, label: &'static str, button: IconButton| Tooltip::plain(id, label).child(button.accessible_label(label));
    let menu = Menu::new("mail-more-menu")
        .item(MenuItem::new("mm-reply", "Reply").leading_icon("reply").on_click(close_menu(cx, |_| {})))
        .item(MenuItem::new("mm-reply-all", "Reply all").leading_icon("reply_all").on_click(close_menu(cx, |_| {})))
        .item(MenuItem::new("mm-forward", "Forward").leading_icon("forward").on_click(close_menu(cx, |_| {})))
        .divider()
        .item(
            MenuItem::new("mm-unread", "Mark as unread")
                .leading_icon("mark_email_unread")
                .on_click(close_menu(cx, |d| d.mail_read &= !bit(d.mail_open))),
        )
        .item(MenuItem::new("mm-block", "Block sender").leading_icon("block").disabled(true));
    let more = DropdownMenu::new("mail-more", menu_open)
        .trigger(
            IconButton::standard("mail-more-btn", "more_vert")
                .accessible_label("More actions")
                .on_click(set(cx, move |d| d.mail_menu = !menu_open)),
        )
        .menu(menu)
        .on_dismiss(set(cx, |d| d.mail_menu = false));
    let actions = div()
        .flex()
        .items_center()
        .gap(px(4.0))
        .px(px(12.0))
        .py(px(8.0))
        .when(compact, |el| {
            el.child(tip(
                "tip-back",
                "Back to inbox",
                IconButton::standard("mail-back", "arrow_back").on_click(set(cx, |d| {
                    d.mail_detail = false;
                    d.mail_menu = false;
                })),
            ))
        })
        .child(tip(
            "tip-archive",
            "Archive",
            IconButton::standard("mail-archive", "archive").on_click(set(cx, |d| {
                d.mail_archived |= bit(d.mail_open);
                d.mail_detail = false;
                d.snackbar = Some(Snack::Archived(d.mail_open));
            })),
        ))
        .child(tip("tip-delete", "Delete", IconButton::standard("mail-delete-btn", "delete").on_click(set(cx, |d| d.mail_delete = true))))
        .child(tip(
            "tip-star",
            if starred { "Unstar" } else { "Star" },
            IconButton::standard("mail-star", "star").toggle(starred).on_click(set(cx, move |d| d.mail_starred ^= bit(i))),
        ))
        .child(div().flex_1())
        .child(more);

    let sender = div()
        .flex()
        .items_center()
        .gap(px(space::GROUP))
        .child(avatar(m.initials, 40.0, theme))
        .child(div().flex_1().flex().flex_col().child(text(TypeRole::TitleSmall, ColorRole::OnSurface, m.from, theme)).child(text(
            TypeRole::BodySmall,
            ColorRole::OnSurfaceVariant,
            "to me",
            theme,
        )))
        .child(text(TypeRole::LabelMedium, ColorRole::OnSurfaceVariant, m.time, theme));
    let mut body = div()
        .flex()
        .flex_col()
        .gap(px(space::PANE))
        .px(px(24.0))
        .pt(px(20.0))
        .pb(px(24.0))
        .child(text(TypeRole::HeadlineSmall, ColorRole::OnSurface, m.subject, theme))
        .child(sender)
        // Only the running text keeps a readable measure; the sender row spans the pane so the
        // time lines up under the toolbar's trailing action at any window width
        .child(text(TypeRole::BodyLarge, ColorRole::OnSurface, m.body, theme).max_w(px(READING_MEASURE)));
    if m.attachment {
        body = body.child(
            div()
                .flex()
                .flex_wrap()
                .gap(px(space::ITEM))
                .child(Chip::assist("att-pdf", "itinerary.pdf").icon("picture_as_pdf").on_click(|_, _, _| {}))
                .child(Chip::assist("att-img", "tickets.png").icon("image").on_click(|_, _, _| {})),
        );
    }
    let replies = ["Sounds good", "See you then", "Can't make it"]
        .into_iter()
        .enumerate()
        .map(|(k, r)| Chip::suggestion(("smart-reply", k), r).on_click(set(cx, |d| d.compose = true)));
    body = body.child(div().flex().flex_wrap().gap(px(space::ITEM)).children(replies)).child(
        div()
            .flex()
            .flex_wrap()
            .gap(px(space::ITEM))
            .child(Button::tonal("mail-reply", "Reply").icon("reply").on_click(set(cx, |d| d.compose = true)))
            .child(Button::outlined("mail-forward", "Forward").icon("forward").on_click(set(cx, |d| d.compose = true))),
    );
    let banner = MaterialBanner::new("mail-sync-banner", "Background sync is paused on metered connections", demo.mail_banner)
        .leading_icon("cloud_off")
        .action("Sync now", set(cx, |d| d.mail_banner = false))
        .action("Dismiss", set(cx, |d| d.mail_banner = false));
    div()
        .size_full()
        .flex()
        .flex_col()
        .child(actions)
        .child(banner)
        .child(div().flex_1().min_h_0().child(material_gpui::shared::scroll::SmoothScroll::vertical("mail-reading").child(body)))
        .into_any_element()
}

/// A menu item handler that also closes the overflow menu
fn close_menu(cx: &mut Context<Gallery>, f: fn(&mut Demo)) -> impl Fn(&gpui::ClickEvent, &mut gpui::Window, &mut gpui::App) + 'static {
    set(cx, move |d| {
        f(d);
        d.mail_menu = false;
    })
}
