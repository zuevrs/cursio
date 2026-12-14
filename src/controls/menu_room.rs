//! The one rule for how tall a menu of the component library may be. A menu opens from a control and the window keeps it inside itself (`popup_layer`), which moves it and cannot make
//! it shorter: a menu with more lines than the window has room for stood with its last lines under the window's foot, where nothing could take the pointer or the keys to them. Every menu
//! is built here instead of with `PopupMenu::build`, so that it is no taller than the window less its margin and scrolls what does not fit (the library keeps the lit line in view as the
//! arrows walk). A menu that is better shorter than that in a big window (a list of tabs that were closed) says how much, and the window's room still holds it; a menu that sets its
//! own height in `fill` (the model's lists, which count the room of their pane) keeps it.

use super::*;
use gpui_kit::component::menu::PopupMenu;
use gpui_kit::{App, Context, Entity, Window};

/// The room that a menu is given at the least, in a window so low that less is left: a few lines.
pub(super) const LEAST: f32 = 160.0;

/// How tall a menu may be in a window `high` points tall (the points of the chrome): the window less the margin that `popup_layer` keeps from its edge at each side and the line round the menu.
pub(super) fn room_in(high: f32) -> f32 {
    (high - 2.0 * (SM + 1.0)).max(LEAST)
}

/// The most a menu is tall in a window `high` points tall, where it asks for no more than `cap`: that, or the room of the window where that is less.
pub(super) fn cap_of(cap: f32, high: f32) -> f32 {
    cap.min(room_in(high))
}

/// `PopupMenu::build` for the menu of a control: the menu is held to the room of the window, or to `cap` where that is less, and scrolls inside it; `fill` makes the lines.
pub fn build_menu(
    window: &mut Window,
    cx: &mut App,
    cap: Option<f32>,
    fill: impl FnOnce(PopupMenu, &mut Window, &mut Context<PopupMenu>) -> PopupMenu,
) -> Entity<PopupMenu> {
    let high = f32::from(crate::scale::viewport(window).height);
    let most = cap.map_or(room_in(high), |cap| cap_of(cap, high));
    PopupMenu::build(window, cx, move |menu, window, cx| fill(menu.max_h(px(most)).scrollable(true), window, cx))
}
