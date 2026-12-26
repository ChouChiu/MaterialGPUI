//! Components: categorized interactive catalog and sandbox covering every MaterialGPUI family
//!
//! Organised into five focused tabs so each view stays crisp, fast to rebuild, and zero-idle:
//! Actions, Navigation, Inputs, Lists & Data, and Feedback

use gpui::{AnyElement, Context, IntoElement, ParentElement, Styled, Window, div, px};
use material_gpui::features::app_bar::{BottomAppBar, TopAppBar};
use material_gpui::features::badge::{Badge, badged};
use material_gpui::features::banner::MaterialBanner;
use material_gpui::features::button_group::{ButtonGroup, GroupItem};
use material_gpui::features::card::{Card, CardVariant};
use material_gpui::features::checkbox::Checkbox;
use material_gpui::features::data_table::{DataColumn, DataRow, DataTable, Pagination};
use material_gpui::features::fab::{ExtendedFab, ExtendedFabSize, Fab, FabColor, FabSize};
use material_gpui::features::icon_button::{IconButton, IconButtonWidth};
use material_gpui::features::list::{ExpandableListItem, ListItem, ReorderableItem, ReorderableList, RevealAction, RevealListItem};
use material_gpui::features::menu::{Menu, MenuBar, MenuBarItem, MenuItem};
use material_gpui::features::navigation_bar::{Destination, NavigationBar};
use material_gpui::features::radio_button::RadioButton;
use material_gpui::features::refresh_indicator::RefreshIndicator;
use material_gpui::features::scroll_field::{ScrollField, ScrollFieldSize};
use material_gpui::features::slider::Slider;
use material_gpui::features::split_button::SplitButton;
use material_gpui::features::stepper::{Step, StepState, Stepper, StepperOrientation};
use material_gpui::features::switch::Switch;
use material_gpui::features::tabs::{Tab, Tabs};
use material_gpui::features::toolbar::{Toolbar, ToolbarColors};
use material_gpui::prelude::*;
use material_gpui::shared::icon::Icon;

use super::space;
use super::{Demo, Inputs, Snack, pick, scroll_linked_layout, set, slide, text};
use crate::app::Gallery;

fn heading(label: &'static str, theme: &Theme) -> gpui::Div {
    text(TypeRole::TitleMedium, ColorRole::OnSurface, label, theme)
}

fn row_wrap() -> gpui::Div {
    div().flex().flex_wrap().items_center().gap(px(12.0))
}

pub fn scene(demo: &Demo, inputs: &Inputs, window: &mut Window, cx: &mut Context<Gallery>) -> AnyElement {
    let theme = cx.theme().clone();
    let bar = TopAppBar::small("components-bar", "Components");
    let tabs = Tabs::secondary("components-tabs", demo.comp_tab)
        .tab(Tab::new("Actions"))
        .tab(Tab::new("Navigation"))
        .tab(Tab::new("Inputs"))
        .tab(Tab::new("Lists & Data"))
        .tab(Tab::new("Feedback"))
        .on_select(pick(cx, |d, i| d.comp_tab = i));

    let content: AnyElement = match demo.comp_tab {
        0 => actions_tab(demo, &theme, cx),
        1 => navigation_tab(demo, &theme, cx),
        2 => inputs_tab(demo, inputs, &theme, cx),
        3 => lists_data_tab(demo, &theme, cx),
        _ => feedback_tab(demo, &theme, cx),
    };

    let body = div().flex().flex_col().gap(px(space::PANE)).px(px(space::MARGIN)).pb(px(space::SECTION)).child(tabs).child(content);
    scroll_linked_layout("components-scroll", bar, body, window, cx)
}

fn actions_tab(demo: &Demo, theme: &Theme, cx: &mut Context<Gallery>) -> AnyElement {
    let toggle = demo.comp_toggle;
    let variants = row_wrap()
        .child(Button::filled("c-btn-filled", "Filled").icon("add").on_click(set(cx, |d| d.comp_toggle = !d.comp_toggle)))
        .child(Button::tonal("c-btn-tonal", "Tonal").toggle(toggle).on_click(set(cx, |d| d.comp_toggle = !d.comp_toggle)))
        .child(Button::elevated("c-btn-elevated", "Elevated").icon("star").on_click(|_, _, _| {}))
        .child(Button::outlined("c-btn-outlined", "Outlined").toggle(toggle).on_click(set(cx, |d| d.comp_toggle = !d.comp_toggle)))
        .child(Button::text("c-btn-text", "Text").on_click(|_, _, _| {}));

    let sizes = row_wrap()
        .child(Button::filled("c-sz-xs", "XS").size(ButtonSize::ExtraSmall).on_click(|_, _, _| {}))
        .child(Button::filled("c-sz-s", "Small").size(ButtonSize::Small).on_click(|_, _, _| {}))
        .child(Button::filled("c-sz-m", "Medium").size(ButtonSize::Medium).on_click(|_, _, _| {}))
        .child(Button::filled("c-sz-l", "Large").size(ButtonSize::Large).on_click(|_, _, _| {}))
        .child(Button::filled("c-sz-xl", "XL").size(ButtonSize::ExtraLarge).on_click(|_, _, _| {}));

    let icon_buttons = row_wrap()
        .child(IconButton::standard("c-ib-std", "favorite").toggle(toggle).on_click(set(cx, |d| d.comp_toggle = !d.comp_toggle)))
        .child(IconButton::filled("c-ib-fill", "bookmark").toggle(toggle).on_click(set(cx, |d| d.comp_toggle = !d.comp_toggle)))
        .child(
            IconButton::tonal("c-ib-tonal", "edit")
                .size(ButtonSize::Medium)
                .width(IconButtonWidth::Wide)
                .toggle(toggle)
                .on_click(set(cx, |d| d.comp_toggle = !d.comp_toggle)),
        )
        .child(
            IconButton::outlined("c-ib-out", "share")
                .size(ButtonSize::Medium)
                .width(IconButtonWidth::Narrow)
                .toggle(toggle)
                .on_click(set(cx, |d| d.comp_toggle = !d.comp_toggle)),
        );

    let std_group = ["Cut", "Copy", "Paste"].into_iter().enumerate().fold(ButtonGroup::standard("c-std-grp"), |g, (i, l)| {
        g.item(GroupItem::new(l).selected(demo.comp_btn_group == i).on_click(set(cx, move |d| d.comp_btn_group = i)))
    });
    let conn_group = ["Day", "Week", "Month"].into_iter().enumerate().fold(ButtonGroup::connected("c-conn-grp"), |g, (i, l)| {
        g.item(GroupItem::new(l).selected(demo.comp_btn_group == i).on_click(set(cx, move |d| d.comp_btn_group = i)))
    });
    let split = SplitButton::new("c-split", "Deploy")
        .icon("rocket_launch")
        .open(demo.comp_split_open)
        .on_click(set(cx, |d| d.snackbar = Some(Snack::Sent)))
        .on_toggle(set(cx, |d| d.comp_split_open = !d.comp_split_open));

    let fabs = FabColor::ALL.into_iter().enumerate().fold(row_wrap(), |r, (i, color)| {
        r.child(Fab::new(("c-fab", i), "add").color(color).size(FabSize::Regular).on_click(|_, _, _| {}))
    });
    let ext_fabs = row_wrap()
        .child(ExtendedFab::new("c-efab-s", "Small").icon("edit").size(ExtendedFabSize::Small).on_click(|_, _, _| {}))
        .child(
            ExtendedFab::new("c-efab-m", "Medium")
                .icon("add")
                .size(ExtendedFabSize::Medium)
                .color(FabColor::Primary)
                .on_click(|_, _, _| {}),
        )
        .child(
            ExtendedFab::new("c-efab-l", "Large")
                .icon("auto_awesome")
                .size(ExtendedFabSize::Large)
                .color(FabColor::SecondaryContainer)
                .on_click(|_, _, _| {}),
        );

    div()
        .flex()
        .flex_col()
        .gap(px(space::PANE))
        .child(heading("Buttons & toggle morph", theme))
        .child(variants)
        .child(sizes)
        .child(heading("Icon buttons", theme))
        .child(icon_buttons)
        .child(heading("Button groups & split button", theme))
        .child(row_wrap().child(std_group).child(conn_group).child(split))
        .child(heading("FAB color roles & extended sizes", theme))
        .child(fabs)
        .child(ext_fabs)
        .into_any_element()
}

fn navigation_tab(demo: &Demo, theme: &Theme, cx: &mut Context<Gallery>) -> AnyElement {
    let export_sub = Menu::new("mb-export-sub")
        .item(MenuItem::new("mb-exp-png", "PNG image").leading_icon("image").on_click(|_, _, _| {}))
        .item(MenuItem::new("mb-exp-pdf", "PDF document").leading_icon("picture_as_pdf").on_click(|_, _, _| {}))
        .item(MenuItem::new("mb-exp-svg", "SVG vector").leading_icon("polyline").on_click(|_, _, _| {}));
    let menubar = MenuBar::new("comp-menubar")
        .item(MenuBarItem::new(
            "mb-file",
            "File",
            Menu::new("mb-file-menu")
                .item(MenuItem::new("mb-new", "New window").leading_icon("add").trailing_text("Ctrl+N").on_click(|_, _, _| {}))
                .item(MenuItem::new("mb-open", "Open...").leading_icon("folder_open").trailing_text("Ctrl+O").on_click(|_, _, _| {}))
                .item(MenuItem::new("mb-export", "Export as").leading_icon("ios_share").submenu(export_sub))
                .divider()
                .item(MenuItem::new("mb-quit", "Close").leading_icon("close").on_click(|_, _, _| {})),
        ))
        .item(MenuBarItem::new(
            "mb-edit",
            "Edit",
            Menu::new("mb-edit-menu")
                .item(MenuItem::new("mb-undo", "Undo").leading_icon("undo").trailing_text("Ctrl+Z").on_click(|_, _, _| {}))
                .item(MenuItem::new("mb-redo", "Redo").leading_icon("redo").trailing_text("Ctrl+Y").on_click(|_, _, _| {})),
        ))
        .item(MenuBarItem::new(
            "mb-view",
            "View",
            Menu::new("mb-view-menu")
                .item(MenuItem::new("mb-zoom-in", "Zoom in").leading_icon("zoom_in").on_click(|_, _, _| {}))
                .item(MenuItem::new("mb-zoom-out", "Zoom out").leading_icon("zoom_out").on_click(|_, _, _| {})),
        ));

    let nav_bar = NavigationBar::new("comp-navbar", demo.comp_nav)
        .destination(Destination::new("home", "Home"))
        .destination(Destination::new("explore", "Explore").badge(Badge::dot().id("c-nav-dot").visible(demo.comp_badge_visible)))
        .destination(Destination::new("notifications", "Alerts").badge(Badge::count(12).id("c-nav-cnt").visible(demo.comp_badge_visible)))
        .destination(Destination::new("person", "Profile"))
        .on_select(pick(cx, |d, i| d.comp_nav = i));

    let docked_toolbar = Toolbar::docked("comp-docked-tb")
        .item(IconButton::standard("dtb-1", "format_bold").on_click(|_, _, _| {}))
        .item(IconButton::standard("dtb-2", "format_italic").on_click(|_, _, _| {}))
        .item(IconButton::standard("dtb-3", "format_underlined").on_click(|_, _, _| {}))
        .item(IconButton::standard("dtb-4", "link").on_click(|_, _, _| {}));

    let vibrant_toolbar = Toolbar::floating("comp-vib-tb")
        .colors(ToolbarColors::Vibrant)
        .item(IconButton::standard("vtb-1", "palette").content_color(ColorRole::OnPrimaryContainer).on_click(|_, _, _| {}))
        .item(IconButton::standard("vtb-2", "brush").content_color(ColorRole::OnPrimaryContainer).on_click(|_, _, _| {}))
        .item(IconButton::standard("vtb-3", "tune").content_color(ColorRole::OnPrimaryContainer).on_click(|_, _, _| {}));

    let bottom_bar = BottomAppBar::new("comp-bottom-bar")
        .action(IconButton::standard("cbb-1", "menu").on_click(|_, _, _| {}))
        .action(IconButton::standard("cbb-2", "search").on_click(|_, _, _| {}))
        .action(IconButton::standard("cbb-3", "favorite").on_click(|_, _, _| {}))
        .fab(Fab::new("cbb-fab", "add").lowered(true).on_click(|_, _, _| {}));

    div()
        .flex()
        .flex_col()
        .gap(px(space::PANE))
        .child(heading("MenuBar & cascading submenu", theme))
        .child(menubar)
        .child(heading("Navigation bar", theme))
        .child(div().max_w(px(560.0)).child(nav_bar))
        .child(heading("Docked & floating toolbars", theme))
        .child(div().max_w(px(560.0)).child(docked_toolbar))
        .child(vibrant_toolbar)
        .child(heading("Bottom app bar", theme))
        .child(div().max_w(px(560.0)).child(bottom_bar))
        .into_any_element()
}

fn inputs_tab(demo: &Demo, inputs: &Inputs, theme: &Theme, cx: &mut Context<Gallery>) -> AnyElement {
    let scroll_change = cx.listener(|this, idx: &usize, _, cx| {
        this.demo.comp_scroll_val = *idx;
        cx.notify();
    });
    let scroll_field = ScrollField::new("comp-scroll-field", ["XS", "S", "M", "L", "XL"], demo.comp_scroll_val)
        .size(ScrollFieldSize::Medium)
        .label("Size")
        .on_change(move |i, w, cx| scroll_change(&i, w, cx));

    let controls = row_wrap()
        .child(Switch::new("c-sw", demo.comp_switch).icons(true).on_click(set(cx, |d| d.comp_switch = !d.comp_switch)))
        .child(Checkbox::checked("c-cb", demo.comp_checked).on_click(set(cx, |d| d.comp_checked = !d.comp_checked)))
        .child(RadioButton::new("c-rb-0", demo.comp_radio == 0).on_click(set(cx, |d| d.comp_radio = 0)))
        .child(RadioButton::new("c-rb-1", demo.comp_radio == 1).on_click(set(cx, |d| d.comp_radio = 1)));

    let slider = Slider::new("c-slider", demo.comp_slider)
        .bounds(0.0, 100.0)
        .steps(10)
        .value_indicator(true)
        .length(360.0)
        .on_change(slide(cx, |d, v| d.comp_slider = v[0]));

    div()
        .flex()
        .flex_col()
        .gap(px(space::PANE))
        .max_w(px(640.0))
        .child(heading("Autocomplete (Filled & Outlined)", theme))
        .child(
            div()
                .flex()
                .flex_wrap()
                .gap(px(space::GROUP))
                .child(div().flex_1().min_w(px(260.0)).child(inputs.comp_autocomplete_filled.clone()))
                .child(div().flex_1().min_w(px(260.0)).child(inputs.comp_autocomplete_outlined.clone())),
        )
        .child(heading("TextField (Clearable & right-click context menu)", theme))
        .child(inputs.comp_textfield.clone())
        .child(heading("Selection controls & ScrollField", theme))
        .child(row_wrap().child(controls).child(scroll_field))
        .child(heading("Slider", theme))
        .child(div().pt(px(20.0)).child(slider))
        .into_any_element()
}

fn lists_data_tab(demo: &Demo, theme: &Theme, cx: &mut Context<Gallery>) -> AnyElement {
    let expandable = ExpandableListItem::new("c-exp", "Expandable list item")
        .supporting("Consumes official expanded_list tokens")
        .leading_icon("unfold_more")
        .segmented(true)
        .container_color(ColorRole::SurfaceContainerLow)
        .child(text(
            TypeRole::BodyMedium,
            ColorRole::OnSurfaceVariant,
            "Body height is measured with overlay::probe and revealed smoothly on the active style's dual track.",
            theme,
        ));

    const ITEMS: [&str; 4] = ["Design tokens", "Motion curves", "Desktop scrollbars", "Accessibility tree"];
    let reorder_items = demo.comp_reorder.iter().copied().map(|idx| {
        ReorderableItem::new(("c-reo", idx), ITEMS[idx])
            .supporting("Drag handle or Alt+Up/Down")
            .leading_icon("layers")
            .container_color(ColorRole::SurfaceContainerLow)
    });
    let reorder_cb = cx.listener(|this, (from, to): &(usize, usize), _, cx| {
        if *from < this.demo.comp_reorder.len() && *to < this.demo.comp_reorder.len() {
            let moved = this.demo.comp_reorder.remove(*from);
            this.demo.comp_reorder.insert(*to, moved);
            cx.notify();
        }
    });
    let reorderable =
        ReorderableList::new("c-reorder-list").items(reorder_items).on_reorder(move |from, to, w, cx| reorder_cb(&(from, to), w, cx));

    let reveal = RevealListItem::new(
        "c-reveal",
        material_gpui::features::list::List::new("c-reveal-list").segmented(true).item(
            ListItem::new("c-reveal-row", "Swipe left to reveal actions")
                .supporting("Consumes official reveal_list tokens", 1)
                .leading_icon("swipe_left")
                .container_color(ColorRole::SurfaceContainerLow),
        ),
    )
    .segmented(true)
    .action(RevealAction::new("c-rev-star", "star", "Star", set(cx, |d| d.snackbar = Some(Snack::Shared))))
    .action(RevealAction::new("c-rev-arch", "archive", "Archive", set(cx, |d| d.snackbar = Some(Snack::Sent))).primary(true));

    const ROWS: [(&str, &str, u32); 4] =
        [("Button", "Actions", 5), ("DataTable", "Data", 3), ("Autocomplete", "Inputs", 2), ("Stepper", "Navigation", 2)];
    let mut order: Vec<usize> = (0..ROWS.len()).collect();
    if let Some(col) = demo.comp_table_sort {
        order.sort_by(|&a, &b| {
            let o = match col {
                0 => ROWS[a].0.cmp(ROWS[b].0),
                1 => ROWS[a].1.cmp(ROWS[b].1),
                _ => ROWS[a].2.cmp(&ROWS[b].2),
            };
            if demo.comp_table_asc { o } else { o.reverse() }
        });
    }
    let order_for_row = order.clone();
    let table = DataTable::new("c-table")
        .selectable(true)
        .sort(demo.comp_table_sort, demo.comp_table_asc)
        .columns([
            DataColumn::new("Component").sortable(true),
            DataColumn::new("Category").sortable(true),
            DataColumn::new("Variants").numeric(true).sortable(true),
        ])
        .rows(order.iter().map(|&idx| {
            let (name, cat, count) = ROWS[idx];
            DataRow::new([name.to_string(), cat.to_string(), count.to_string()]).selected(demo.comp_table_selected & (1 << idx) != 0)
        }))
        .pagination(Pagination::new(0, 4, ROWS.len()))
        .on_sort({
            let l = cx.listener(|this, (c, a): &(usize, bool), _, cx| {
                this.demo.comp_table_sort = Some(*c);
                this.demo.comp_table_asc = *a;
                cx.notify();
            });
            move |c, a, w, cx| l(&(c, a), w, cx)
        })
        .on_row_select({
            let l = cx.listener(move |this, (r, on): &(usize, bool), _, cx| {
                if let Some(&orig) = order_for_row.get(*r) {
                    if *on {
                        this.demo.comp_table_selected |= 1 << orig;
                    } else {
                        this.demo.comp_table_selected &= !(1 << orig);
                    }
                    cx.notify();
                }
            });
            move |r, on, w, cx| l(&(r, on), w, cx)
        })
        .on_select_all({
            let l = cx.listener(|this, on: &bool, _, cx| {
                this.demo.comp_table_selected = if *on { 0b1111 } else { 0 };
                cx.notify();
            });
            move |on, w, cx| l(&on, w, cx)
        });

    let stepper = Stepper::new("c-vstepper", demo.comp_step)
        .orientation(StepperOrientation::Vertical)
        .step(Step::new("Select tokens").state(if demo.comp_step > 0 { StepState::Complete } else { StepState::Editing }).content(text(
            TypeRole::BodyMedium,
            ColorRole::OnSurfaceVariant,
            "All 121 Compose Material 3 token modules wired.",
            theme,
        )))
        .step(Step::new("Align motion").state(if demo.comp_step > 1 { StepState::Complete } else { StepState::Indexed }).content(text(
            TypeRole::BodyMedium,
            ColorRole::OnSurfaceVariant,
            "Dual-track curves in Md3 and physics springs in M3e.",
            theme,
        )))
        .step(Step::new("Verify").state(if demo.comp_step == 2 { StepState::Complete } else { StepState::Indexed }).content(text(
            TypeRole::BodyMedium,
            ColorRole::OnSurfaceVariant,
            "Snapshots, bench 0% idle frames, and cross-target checks.",
            theme,
        )))
        .on_step_tapped(pick(cx, |d, i| d.comp_step = i))
        .on_step_continue(set(cx, |d| d.comp_step = (d.comp_step + 1).min(2)))
        .on_step_cancel(set(cx, |d| d.comp_step = d.comp_step.saturating_sub(1)));

    div()
        .flex()
        .flex_col()
        .gap(px(space::PANE))
        .max_w(px(720.0))
        .child(heading("Expandable & swipe-to-reveal lists", theme))
        .child(expandable)
        .child(reveal)
        .child(heading("Reorderable list", theme))
        .child(reorderable)
        .child(heading("DataTable", theme))
        .child(table)
        .child(heading("Vertical Stepper", theme))
        .child(stepper)
        .into_any_element()
}

fn feedback_tab(demo: &Demo, theme: &Theme, cx: &mut Context<Gallery>) -> AnyElement {
    let banner = MaterialBanner::new("c-banner", "MaterialBanner slides smoothly on dual-track presence", demo.comp_banner_open)
        .leading_icon("campaign")
        .action("Dismiss", set(cx, |d| d.comp_banner_open = false));

    let badge_demo = row_wrap()
        .child(badged(
            Icon::new("notifications").size(24.0).color(theme.color(ColorRole::OnSurface)),
            Badge::count(9).id("c-anim-badge").visible(demo.comp_badge_visible),
        ))
        .child(
            Button::tonal("c-toggle-badge", if demo.comp_badge_visible { "Hide badge" } else { "Show badge" })
                .on_click(set(cx, |d| d.comp_badge_visible = !d.comp_badge_visible)),
        )
        .child(Button::outlined("c-toggle-banner", "Toggle banner").on_click(set(cx, |d| d.comp_banner_open = !d.comp_banner_open)))
        .child(Button::filled("c-show-snack", "Show snackbar").on_click(set(cx, |d| d.snackbar = Some(Snack::Shared))));

    let refresh_box = div().h(px(140.0)).w_full().max_w(px(480.0)).child(
        RefreshIndicator::new(
            "c-refresh",
            demo.comp_refreshing,
            Card::new("c-refresh-card", CardVariant::Outlined).child(div().p(px(20.0)).flex().flex_col().gap(px(8.0)).child(text(
                TypeRole::TitleSmall,
                ColorRole::OnSurface,
                "Pull down here to trigger RefreshIndicator",
                theme,
            ))),
        )
        .on_refresh({
            let l = cx.listener(|this, _: &(), _, cx| {
                this.demo.comp_refreshing = false;
                this.demo.snackbar = Some(Snack::Shared);
                cx.notify();
            });
            move |w, cx| l(&(), w, cx)
        }),
    );

    let cards = row_wrap()
        .child(Card::new("c-card-elev", CardVariant::Elevated).on_click(|_, _, _| {}).child(div().p(px(16.0)).child("Elevated card")))
        .child(Card::new("c-card-fill", CardVariant::Filled).on_click(|_, _, _| {}).child(div().p(px(16.0)).child("Filled card")))
        .child(Card::new("c-card-out", CardVariant::Outlined).on_click(|_, _, _| {}).child(div().p(px(16.0)).child("Outlined card")));

    div()
        .flex()
        .flex_col()
        .gap(px(space::PANE))
        .max_w(px(720.0))
        .child(heading("MaterialBanner", theme))
        .child(banner)
        .child(heading("Animated Badge & Snackbar", theme))
        .child(badge_demo)
        .child(heading("RefreshIndicator", theme))
        .child(refresh_box)
        .child(heading("Cards", theme))
        .child(cards)
        .into_any_element()
}
