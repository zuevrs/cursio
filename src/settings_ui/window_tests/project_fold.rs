//! The fold of the Agents page where `This project` is on show (`SettingsView::project_groups`, `catalogue_page::more::more_differs_here`): More
//! opens for a project that says a row inside it otherwise than the general settings do, as it opens for a general setting that is not as it
//! starts (`folds_open.rs` is that rule), so that what a project changed is never behind a line a person has to find. Nothing is started and
//! nothing is written.

use super::agent_list::scrolled_to;
use super::project_choice::{front, go, project_says, show};
use super::*;

/// Whether the window has More of the Agents page open, as it keeps it.
fn more_is_open(cx: &mut TestAppContext, view: &Entity<SettingsView>) -> bool {
    cx.update(|cx| view.read(cx).expanded_advanced.contains(ADVANCED_AGENTS))
}

#[gpui_kit::test]
fn this_project_opens_more_for_a_project_that_turns_checkpoints_off_and_shows_its_dot_and_its_way_back(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Agents, &project_says("", "checkpoints = false\n"));
    front(cx, handle, &view, true);
    // All projects: the general settings say nothing, so More is shut and nothing of it is drawn (the page as it always was).
    let boxes = drawn(cx, handle);
    assert!(boxes.has("settings-advanced-agents") && !boxes.has("keep-checkpoints"), "{:?}", boxes.0.keys().collect::<Vec<_>>());
    assert!(!more_is_open(cx, &view));
    // This project: the project's own value is what the page shows, so the row is in view, with its dot and its way back.
    click(cx, handle, "settings-scope-this");
    let boxes = drawn(cx, handle);
    assert!(more_is_open(cx, &view), "the project turns checkpoints off, and More is where that row is");
    assert!(boxes.has("keep-checkpoints"), "the row is drawn: {:?}", boxes.0.keys().collect::<Vec<_>>());
    assert!(boxes.has("settings-reset-checkpoints"), "its dot and its way back are lit: {:?}", boxes.0.keys().collect::<Vec<_>>());
}

#[gpui_kit::test]
fn a_page_opened_while_this_project_is_chosen_opens_more_for_what_the_project_says(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Notifications, &project_says("", "checkpoints = false\n"));
    front(cx, handle, &view, true);
    click(cx, handle, "settings-scope-this");
    assert!(!more_is_open(cx, &view), "the Notifications page is not where the fold is");
    go(cx, handle, &view, Page::Agents);
    let boxes = drawn(cx, handle);
    assert!(more_is_open(cx, &view), "the Agents page is opened with This project chosen");
    assert!(boxes.has("keep-checkpoints") && boxes.has("settings-reset-checkpoints"), "{:?}", boxes.0.keys().collect::<Vec<_>>());
}

#[gpui_kit::test]
fn the_file_that_comes_to_say_it_for_the_project_opens_more_and_what_a_person_shut_stays_shut_for_the_same_file(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Agents, &project_says("", ""));
    front(cx, handle, &view, true);
    click(cx, handle, "settings-scope-this");
    assert!(!more_is_open(cx, &view) && !drawn(cx, handle).has("keep-checkpoints"), "the project says nothing of it");
    // An edit by hand, or the switch pressed in another window: the file says it for the project now.
    let off = project_says("", "checkpoints = false\n");
    show(cx, handle, &view, &off);
    let boxes = drawn(cx, handle);
    assert!(more_is_open(cx, &view) && boxes.has("keep-checkpoints") && boxes.has("settings-reset-checkpoints"), "More did not open for what was said just now");
    // The person shuts it: it stays shut through redraws and through the same file coming again (what is set was not set just now). Since build122
    // the card `Find an agent` makes the page taller, so the line of More is below the window until the page is taken down to it, as a person scrolls
    // (a press on a line that is below the window falls on nothing).
    scrolled_to(cx, handle, &view, "settings-advanced-agents");
    click(cx, handle, "settings-advanced-agents");
    assert!(!more_is_open(cx, &view) && !drawn(cx, handle).has("keep-checkpoints"));
    show(cx, handle, &view, &off);
    assert!(!more_is_open(cx, &view) && !drawn(cx, handle).has("keep-checkpoints"), "a save that changes nothing of it opened it again");
}

#[gpui_kit::test]
fn more_stays_shut_for_a_project_that_says_what_the_general_settings_say_or_something_that_is_not_in_it(cx: &mut TestAppContext) {
    // `checkpoints = true` is what an empty file says already, and the default agent is a row above the fold: neither is a reason.
    for (what, config) in [
        ("what is so already", project_says("", "checkpoints = true\n")),
        ("the same as the general settings", project_says("checkpoints = false\n", "checkpoints = false\n")),
        ("a row that is not in More", project_says("", "default_chat_agent = \"Other\"\n")),
    ] {
        let (_guard, handle, view) = settings_window(cx, Page::Agents, &config);
        front(cx, handle, &view, true);
        let general_is_set = more_is_open(cx, &view);
        click(cx, handle, "settings-scope-this");
        let boxes = drawn(cx, handle);
        assert_eq!(more_is_open(cx, &view), general_is_set, "{what}: This project changed what the fold says");
        if !general_is_set {
            assert!(!boxes.has("keep-checkpoints"), "{what}: the row is drawn in a fold that is shut");
        }
    }
}
