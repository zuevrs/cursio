//! The stars of the first menu where it has its row of tabs (`model_stars`): a press on a star fills it at once and moves no row of the list that is open, since the order of the rows is the one
//! that the stars made when the menu was opened (as the list of a menu without tabs has it), and the menu opened again stands the starred model first in its group. A row that slides away from
//! under the pointer that pressed its star is where the next press goes wrong.

use super::model_agent_tabs::{click, opened, seen, tell, three_ready, window_of};
use super::menus_and_slash::close_menu;
use super::*;

fn y_of(boxes: &Boxes, name: &str) -> f32 {
    boxes.get(name).unwrap_or_else(|| panic!("{name} is drawn: {boxes:?}")).1
}

#[gpui_kit::test]
fn a_star_pressed_in_the_open_tabbed_menu_moves_no_row_and_the_next_opening_has_the_starred_model_first(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view, _clock) = window_of(cx);
    tell(cx, &view, three_ready);
    let plain = opened(cx, handle, &terminal, &view);
    assert!(plain.contains_key("chat-model-tabs"), "the menu has its row of tabs: {plain:?}");
    // The agent lists Sonnet (the one in use), Opus and Haiku, in that order.
    let rows = ["chat-setting-model-sonnet", "chat-setting-model-opus", "chat-setting-model-haiku"];
    assert!(y_of(&plain, rows[0]) < y_of(&plain, rows[1]) && y_of(&plain, rows[1]) < y_of(&plain, rows[2]), "the agent's own order, with no star: {plain:?}");
    // The star of the last row: it is filled at once, and every row stays where it was while the menu is open.
    click(cx, handle, "chat-model-star-haiku");
    let pressed = seen(cx, handle);
    assert!(pressed.contains_key("chat-model-star-on-haiku"), "the star is filled at once: {pressed:?}");
    for row in rows {
        assert_eq!(y_of(&pressed, row), y_of(&plain, row), "{row} stays where it was under the pointer that pressed a star: {pressed:?}");
    }
    // The next time the menu is made, the starred model stands first and the rest keep the agent's order.
    cx.update_window(handle, |_, window, cx| close_menu(window, cx)).unwrap();
    let again = opened(cx, handle, &terminal, &view);
    assert!(again.contains_key("chat-model-star-on-haiku"), "it is still starred: {again:?}");
    assert!(y_of(&again, rows[2]) < y_of(&again, rows[0]) && y_of(&again, rows[0]) < y_of(&again, rows[1]), "the starred model stands first now, the rest in the agent's order: {again:?}");
    cx.update_window(handle, |_, window, cx| close_menu(window, cx)).unwrap();
}
