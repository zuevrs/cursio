//! The checkpoints' row of the Agents page where `This project` is on show: it stands on the tab Workers & access (no fold holds it any more), and for a project that says it otherwise than the general
//! settings do, the row shows the project's own value with its dot and its way back. The choice of the project itself stands on the two tabs that have a row a project may say for itself (Connections and
//! Workers & access) and on no other. Nothing is started and nothing is written.

use super::project_choice::{front, go, project_says, show};
use super::*;

/// The tab of the Agents page that a person presses.
fn open_tab(cx: &mut TestAppContext, handle: AnyWindowHandle, word: &str) {
    click(cx, handle, &format!("agents-tab-{word}"));
}

#[gpui_kit::test]
fn the_checkpoints_row_stands_on_the_workers_tab_and_a_project_that_turns_it_off_shows_its_dot_and_its_way_back(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Agents, &project_says("", "checkpoints = false\n"));
    front(cx, handle, &view, true);
    let boxes = drawn(cx, handle);
    assert!(!boxes.has("keep-checkpoints"), "the first tab is the connections, and the row is not on it: {:?}", boxes.0.keys().collect::<Vec<_>>());
    // All projects: the general settings say nothing, so the row is there with no dot.
    open_tab(cx, handle, "workers");
    let boxes = drawn(cx, handle);
    assert!(boxes.has("keep-checkpoints") && !boxes.has("settings-reset-checkpoints"), "{:?}", boxes.0.keys().collect::<Vec<_>>());
    // This project: the project's own value is what the page shows, so the row has its dot and its way back.
    click(cx, handle, "settings-scope-this");
    let boxes = drawn(cx, handle);
    assert!(boxes.has("keep-checkpoints") && boxes.has("settings-reset-checkpoints"), "{:?}", boxes.0.keys().collect::<Vec<_>>());
}

#[gpui_kit::test]
fn a_page_opened_while_this_project_is_chosen_shows_what_the_project_says_on_the_workers_tab(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Notifications, &project_says("", "checkpoints = false\n"));
    front(cx, handle, &view, true);
    click(cx, handle, "settings-scope-this");
    go(cx, handle, &view, Page::Agents);
    open_tab(cx, handle, "workers");
    let boxes = drawn(cx, handle);
    assert!(boxes.has("keep-checkpoints") && boxes.has("settings-reset-checkpoints"), "{:?}", boxes.0.keys().collect::<Vec<_>>());
}

#[gpui_kit::test]
fn the_file_that_comes_to_say_it_for_the_project_lights_the_dot_of_the_row_while_the_tab_stays(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Agents, &project_says("", ""));
    front(cx, handle, &view, true);
    open_tab(cx, handle, "workers");
    click(cx, handle, "settings-scope-this");
    let boxes = drawn(cx, handle);
    assert!(boxes.has("keep-checkpoints") && !boxes.has("settings-reset-checkpoints"), "the project says nothing of it");
    // An edit by hand, or the switch pressed in another window: the file says it for the project now.
    show(cx, handle, &view, &project_says("", "checkpoints = false\n"));
    let boxes = drawn(cx, handle);
    assert!(boxes.has("keep-checkpoints") && boxes.has("settings-reset-checkpoints"), "the dot did not come for what was said just now");
    assert!(boxes.has("agents-tab-workers"), "the tab is still the one the person was on");
}

#[gpui_kit::test]
fn the_choice_of_the_project_stands_on_the_tabs_that_have_a_row_for_it_and_on_no_other(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Agents, &project_says("", ""));
    front(cx, handle, &view, true);
    for (word, held) in [("connections", true), ("thread", false), ("workers", true), ("thread", false)] {
        open_tab(cx, handle, word);
        let boxes = drawn(cx, handle);
        assert_eq!(boxes.has("settings-scope-this"), held, "the tab {word}: {:?}", boxes.0.keys().filter(|key| key.starts_with("settings-scope")).collect::<Vec<_>>());
    }
}
