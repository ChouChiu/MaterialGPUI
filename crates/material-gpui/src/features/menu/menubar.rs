//! Horizontal desktop MenuBar aligned with Flutter `MenuBar` (`menu_anchor.dart`)
//!
//! Clicking any top-level item opens its menu. While any menu in the bar is open, moving the
//! pointer over another top-level item switches seamlessly to that menu; Left and Right arrows
//! step between menus and Escape or an outside click closes the active menu

use std::rc::Rc;

use gpui::{
    Anchor, App, ClickEvent, ElementId, InteractiveElement, IntoElement, KeyDownEvent, MouseButton, ParentElement, RenderOnce,
    SharedString, StatefulInteractiveElement, Styled, Window, div, point, px,
};

use super::Menu;
use super::style::*;
use crate::core::theme::ActiveTheme;
use crate::core::tokens::{ColorRole, MotionKey, TypeRole};
use crate::shared::interaction::{ClickHandler, Surface, child_id, interactive, round};
use crate::shared::overlay;
use crate::shared::presence::style_presence;
use crate::shared::text::Typeset;

/// One top-level entry in a [`MenuBar`]
pub struct MenuBarItem {
    pub id: ElementId,
    pub label: SharedString,
    pub menu: Menu,
}

impl MenuBarItem {
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>, menu: Menu) -> Self {
        Self { id: id.into(), label: label.into(), menu }
    }
}

#[derive(Default)]
struct BarState {
    open: Option<usize>,
}

/// Horizontal desktop menu bar with hover-switch while open and keyboard navigation
#[derive(IntoElement)]
pub struct MenuBar {
    id: ElementId,
    items: Vec<MenuBarItem>,
}

impl MenuBar {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self { id: id.into(), items: Vec::new() }
    }

    pub fn item(mut self, item: MenuBarItem) -> Self {
        self.items.push(item);
        self
    }

    pub fn items(mut self, items: impl IntoIterator<Item = MenuBarItem>) -> Self {
        self.items.extend(items);
        self
    }
}

impl RenderOnce for MenuBar {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme().clone();
        let style = theme.style;
        let typo = &theme.typography;
        let count = self.items.len();
        let state = window.use_keyed_state(child_id(&self.id, "bar-state"), cx, |_, _| BarState::default());
        let open_idx = state.read(cx).open.filter(|&i| i < count);

        let mut bar = div()
            .id(self.id.clone())
            .role(gpui::Role::MenuBar)
            .flex()
            .items_center()
            .gap(px(MENUBAR_ITEM_GAP))
            .h(px(MENUBAR_HEIGHT))
            .px(px(MENUBAR_PADDING))
            .bg(theme.color(MENUBAR_CONTAINER_COLOR));

        for (i, item) in self.items.into_iter().enumerate() {
            let is_open = open_idx == Some(i);
            let tracker = overlay::tracker(&item.id, window, cx);
            let target = overlay::bounds(&tracker, cx);
            if is_open && target.is_none() {
                window.request_animation_frame();
            }

            let fg = theme.color(if is_open { ColorRole::OnSecondaryContainer } else { ColorRole::OnSurface });
            let bg = if is_open { theme.color(ColorRole::SecondaryContainer) } else { gpui::transparent_black() };

            let st_click = state.clone();
            let st_hover = state.clone();
            let btn = div()
                .id(item.id.clone())
                .role(gpui::Role::MenuItem)
                .aria_label(item.label.clone())
                .aria_expanded(is_open)
                .flex()
                .items_center()
                .justify_center()
                .h(px(MENUBAR_ITEM_HEIGHT))
                .px(px(MENUBAR_ITEM_PADDING))
                .bg(bg)
                .text_color(fg)
                .typeset(TypeRole::LabelLarge, typo)
                .cursor_pointer()
                .on_click(move |_: &ClickEvent, window, cx| {
                    st_click.update(cx, |s, cx| {
                        s.open = if s.open == Some(i) { None } else { Some(i) };
                        cx.notify();
                    });
                    window.refresh();
                })
                .child(item.label);

            let surface = Surface {
                style,
                layer: fg,
                corners: MENUBAR_SHAPE.corners(),
                pressed: None,
                height: MENUBAR_ITEM_HEIGHT,
                disabled: false,
                focus_ring: Some(theme.color(ColorRole::Secondary)),
                elevation: None,
                outline: None,
            };
            let mut slot = div()
                .id(child_id(&item.id, "bar-slot"))
                .relative()
                .flex_none()
                .on_hover(move |hovered, window, cx| {
                    if *hovered {
                        let switched = st_hover.update(cx, |s, cx| {
                            if s.open.is_some() && s.open != Some(i) {
                                s.open = Some(i);
                                cx.notify();
                                true
                            } else {
                                false
                            }
                        });
                        if switched {
                            window.refresh();
                        }
                    }
                })
                .child(interactive(btn, item.id.clone(), surface, window, cx))
                .child(overlay::probe(&tracker, cx));

            let popup_focus = overlay::trap_focus(&child_id(&item.id, "bar-focus"), is_open && target.is_some(), window, cx);
            let shown = style_presence(&child_id(&item.id, "bar-menu"), is_open, MotionKey::FastSpatial, MENU_TIMED, window, cx);
            if let (Some(p), Some(bounds)) = (shown, target) {
                let (height_p, opacity) = panel_motion(p, is_open);
                let measured = overlay::tracker(&child_id(&item.id, "bar-natural"), window, cx);
                let locked_h = window.use_keyed_state(child_id(&item.id, "bar-h"), cx, |_, _| 0.0f32);
                let cur_h = overlay::bounds(&measured, cx).map(|b| f32::from(b.size.height)).unwrap_or(0.0);
                let natural = locked_h.update(cx, |h, _| {
                    if cur_h > 1.0 && (*h <= 1.0 || height_p >= 0.995) {
                        *h = cur_h;
                    }
                    (*h > 1.0).then_some(*h)
                });
                if natural.is_none() && height_p < 0.995 {
                    window.request_animation_frame();
                }
                let mut menu = item.menu;
                menu.interactive = is_open;
                menu.progress = Some(p);
                let st_out = state.clone();
                let st_keys = state.clone();
                let st_dismiss = state.clone();
                let dismiss: ClickHandler = Rc::new(move |_, window, cx| {
                    st_dismiss.update(cx, |s, cx| {
                        s.open = None;
                        cx.notify();
                    });
                    window.refresh();
                });
                let mut body = div().relative().flex_none().child(menu).child(overlay::probe(&measured, cx));
                if is_open {
                    body = body.occlude();
                }
                let mut popup = div()
                    .id(child_id(&item.id, "bar-popup"))
                    .flex()
                    .flex_col()
                    .overflow_hidden()
                    .m(px(-REVEAL_SHADOW))
                    .p(px(REVEAL_SHADOW))
                    .opacity(opacity);
                if height_p < 0.995 {
                    match natural {
                        Some(h) => popup = popup.h(px(h * height_p + 2.0 * REVEAL_SHADOW)).child(body),
                        None => {
                            popup = popup.relative().h(px(0.0)).opacity(0.0).child(div().absolute().top_0().left_0().child(body));
                        }
                    }
                } else {
                    popup = popup.child(body);
                }
                if is_open {
                    let scope = popup_focus.clone();
                    popup = overlay::focus_scope(popup, &popup_focus, Some(dismiss))
                        .on_mouse_down_out(move |e, window, cx| {
                            if e.button == MouseButton::Left && !bounds.contains(&e.position) {
                                let closed = st_out.update(cx, |s, cx| {
                                    if s.open == Some(i) {
                                        s.open = None;
                                        cx.notify();
                                        true
                                    } else {
                                        false
                                    }
                                });
                                if closed {
                                    window.refresh();
                                }
                            }
                        })
                        .on_key_down(move |e: &KeyDownEvent, window, cx| {
                            if e.keystroke.modifiers.modified() {
                                return;
                            }
                            match e.keystroke.key.as_str() {
                                "up" => {
                                    overlay::step_focus(&scope, false, window, cx);
                                    cx.stop_propagation();
                                }
                                "down" => {
                                    overlay::step_focus(&scope, true, window, cx);
                                    cx.stop_propagation();
                                }
                                "left" if count > 1 => {
                                    st_keys.update(cx, |s, cx| {
                                        s.open = Some((i + count - 1) % count);
                                        cx.notify();
                                    });
                                    window.refresh();
                                    cx.stop_propagation();
                                }
                                "right" if count > 1 => {
                                    st_keys.update(cx, |s, cx| {
                                        s.open = Some((i + 1) % count);
                                        cx.notify();
                                    });
                                    window.refresh();
                                    cx.stop_propagation();
                                }
                                _ => {}
                            }
                        });
                }
                slot = slot.child(overlay::popup(bounds, Anchor::BottomLeft, Anchor::TopLeft, point(px(0.0), px(0.0)), popup));
            }
            bar = bar.child(slot);
        }

        round(bar, MENUBAR_SHAPE.corners())
    }
}
