//! The button that empties the search of the first menu of the model, in a window of GPUI's test platform: it is drawn at the end of the well while there are words in the field, in the
//! menu of the Thread's own list and in the one under the row of tabs; a press empties the field so that the whole list comes back, the button goes with the words, and the keyboard
//! stays in the field for the next ones.

use super::menus_and_slash::{chip_of, close_menu, drawn_again, levels_of, menu_boxes, names_with, open_menu, thirty_models};
use super::mentions_and_drafts::click_on;
use super::model_agent_tabs::{settings, tell, window_of};
use super::*;
use crate::chat_ui::agent_list::{AgentList, AgentRow};

/// One update of the window. What a menu does for a word or a press is done after the update it was begun in, so the frame that shows it is drawn by the update after.
fn in_a_step<R>(cx: &mut TestAppContext, handle: AnyWindowHandle, run: impl FnOnce(&mut Window, &mut App) -> R) -> R {
    cx.update_window(handle, |_, window, cx| run(window, cx)).expect("the window is open")
}

/// Where the button stands in the well: inside it, at its right end, and as high as the field is.
fn inside_at_the_end(boxes: &Boxes, why: &str) {
    let (well, clear) = (boxes["chat-model-search"], boxes["chat-model-search-clear"]);
    // The boxes are told in whole points, so a point and a half is what the same place can differ by.
    assert!(
        clear.0 >= well.0 + well.2 / 2.0 && clear.0 + clear.2 <= well.0 + well.2 + 1.5 && clear.1 >= well.1 - 1.5 && clear.1 + clear.3 <= well.1 + well.3 + 1.5,
        "{why}: the button is inside the well, at its right end: {clear:?} {well:?}"
    );
}

#[gpui_kit::test]
fn the_search_of_the_models_list_has_a_button_that_empties_it_while_there_are_words_in_it(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![]);
    let items = vec![thirty_models(), levels_of("medium")];
    let whole = menu_boxes(cx, handle, &terminal, &view, "OpenCode", &items, chip_of(&items, "model"));
    assert!(whole.contains_key("chat-model-search"), "thirty models have a field: {:?}", names_with(&whole, "chat-model-"));
    assert!(!whole.contains_key("chat-model-search-clear"), "nothing is typed, so there is nothing to clear: {:?}", names_with(&whole, "chat-model-"));
    let rows = names_with(&whole, "chat-setting-model-");
    // The keyboard is in the field when the menu has opened: what is typed is what is searched for.
    in_a_step(cx, handle, |window, cx| window.input("gemini", cx));
    let narrowed = in_a_step(cx, handle, |window, cx| drawn_again(window, cx));
    assert_eq!(names_with(&narrowed, "chat-setting-model-").len(), 4, "the four models that say gemini");
    assert!(narrowed.contains_key("chat-model-search-clear"), "words are in the field: {:?}", names_with(&narrowed, "chat-model-"));
    inside_at_the_end(&narrowed, "the plain list");
    in_a_step(cx, handle, |window, cx| click_on(window, cx, "chat-model-search-clear"));
    let cleared = in_a_step(cx, handle, |window, cx| drawn_again(window, cx));
    assert_eq!(names_with(&cleared, "chat-setting-model-"), rows, "the whole list is back");
    assert!(cleared.contains_key("chat-model-search") && !cleared.contains_key("chat-model-search-clear"), "the button goes with the words and the field stays: {:?}", names_with(&cleared, "chat-model-"));
    // The keyboard is in the field still: the next words narrow the list again.
    in_a_step(cx, handle, |window, cx| window.input("deepseek", cx));
    let again = in_a_step(cx, handle, |window, cx| drawn_again(window, cx));
    assert_eq!(names_with(&again, "chat-setting-model-").len(), 4, "the four of DeepSeek: {:?}", names_with(&again, "chat-setting-model-"));
    in_a_step(cx, handle, |window, cx| close_menu(window, cx));
}

fn two_ready() -> AgentList {
    let row = |name: &str, in_use: bool| AgentRow {
        id: crate::catalogue::slug(name),
        name: name.into(),
        word: String::new(),
        command: String::new(),
        note: String::new(),
        lacks: String::new(),
        in_use,
        open: 0,
    };
    AgentList { rows: vec![row("Claude Code", true), row("Codex", false)], current: "Claude Code".into(), ..AgentList::default() }
}

#[gpui_kit::test]
fn the_search_under_the_row_of_tabs_has_the_same_button(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view, _calm) = window_of(cx);
    tell(cx, &view, two_ready);
    let items = settings();
    let boxes = in_a_step(cx, handle, |window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        window.bounds_changed(cx);
        open_menu(window, cx, &terminal, &view, "Claude Code", &items, chip_of(&items, "model"))
    });
    assert!(boxes.contains_key("chat-model-tabs") && boxes.contains_key("chat-model-search"), "the tabs and the field: {:?}", names_with(&boxes, "chat-model-"));
    assert!(!boxes.contains_key("chat-model-search-clear"), "nothing is typed: {:?}", names_with(&boxes, "chat-model-"));
    let rows = names_with(&boxes, "chat-setting-model-");
    assert_eq!(rows.len(), 3, "the three models of the lit agent: {rows:?}");
    in_a_step(cx, handle, |window, cx| view.update(cx, |view, cx| view.type_text("opus", window, cx)));
    let narrowed = in_a_step(cx, handle, |window, cx| drawn_again(window, cx));
    assert_eq!(names_with(&narrowed, "chat-setting-model-"), ["chat-setting-model-opus"], "typing narrows the list");
    inside_at_the_end(&narrowed, "under the tabs");
    in_a_step(cx, handle, |window, cx| click_on(window, cx, "chat-model-search-clear"));
    let cleared = in_a_step(cx, handle, |window, cx| drawn_again(window, cx));
    assert_eq!(names_with(&cleared, "chat-setting-model-"), rows, "the whole list is back");
    assert!(!cleared.contains_key("chat-model-search-clear") && cleared.contains_key("chat-model-tabs"), "the button goes and the tabs stay: {:?}", names_with(&cleared, "chat-model-"));
    in_a_step(cx, handle, |window, cx| view.update(cx, |view, cx| view.type_text("haiku", window, cx)));
    let again = in_a_step(cx, handle, |window, cx| drawn_again(window, cx));
    assert_eq!(names_with(&again, "chat-setting-model-"), ["chat-setting-model-haiku"], "the field takes the next words");
    in_a_step(cx, handle, |window, cx| close_menu(window, cx));
}
