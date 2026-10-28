//! The card of the three levels on the Tools page where `This project` is on show (`SettingsView::card_level`, `project_event`): it says the
//! level of the folder where the project says one (the general level where it says none), and a level that is pressed in it is asked of the
//! project's table and never of the top of the file. Nothing is started and nothing is written: what a press chooses is only heard.

use super::project_choice::{FOLDER, Heard, front, hear, project_says};
use super::tools_calm::{press_on, tools_window};
use super::*;
use crate::config::project::Key;

#[test]
fn the_level_of_a_folders_threads_is_the_level_of_the_card_it_came_from_and_no_tools_is_none_of_them() {
    for level in super::super::tools_page::LEVELS.iter().map(|card| card.set) {
        assert_eq!(super::super::tools_page::level_of_chat(config::ChatTools::of(level)), Some(level));
    }
    assert_eq!(super::super::tools_page::level_of_chat(config::ChatTools::None), None);
}

/// The level that the page says its card has, in the words of `describe`.
fn card_says(cx: &mut TestAppContext, view: &Entity<SettingsView>) -> String {
    let page = said(cx, view);
    let line = page.lines().find(|line| line.trim_start().starts_with("tools: level ")).expect("the Tools page says its level");
    line.trim_start().trim_start_matches("tools: level ").split(';').next().unwrap_or_default().to_string()
}

#[gpui_kit::test]
fn the_card_says_the_level_of_the_folder_in_this_project_and_the_general_level_in_all_projects(cx: &mut TestAppContext) {
    // The general level is `Panes and browser`, the Threads of the project are given only what looks.
    let config = project_says("", "chat_tools = \"read\"\n");
    let (_guard, handle, view) = tools_window(cx, &config);
    front(cx, handle, &view, true);
    drawn(cx, handle);
    assert_eq!(card_says(cx, &view), "Panes and browser", "all projects: the page as it always was");
    click(cx, handle, "settings-scope-this");
    drawn(cx, handle);
    assert_eq!(card_says(cx, &view), "Look only", "this project: the level of the folder, where the Threads' switch has its dot");
    assert!(drawn(cx, handle).has("settings-reset-chat-tools"));
    // And back: the choice is a choice of what the page shows.
    click(cx, handle, "settings-scope-all");
    assert_eq!(card_says(cx, &view), "Panes and browser");
}

/// What the card says in a window of its own where `This project` is on show: one window at a time (the registry of the controls is one for
/// the whole process), so the window's guard ends with this function.
fn card_in_this_project(cx: &mut TestAppContext, config: &Config) -> String {
    let (_guard, handle, view) = tools_window(cx, config);
    front(cx, handle, &view, true);
    click(cx, handle, "settings-scope-this");
    drawn(cx, handle);
    card_says(cx, &view)
}

#[gpui_kit::test]
fn a_project_that_has_no_tools_raises_none_of_the_three_and_one_that_says_nothing_shows_the_general_level(cx: &mut TestAppContext) {
    assert_eq!(
        card_in_this_project(cx, &project_says("", "chat_tools = \"none\"\n")),
        "none",
        "the Threads of this folder have no tools: no level is the chosen one"
    );
    // A project that says nothing of it, and a project whose word is above the general level (which is not applied): the general level.
    for config in [project_says("[tools]\nset = \"look\"\n", ""), project_says("[tools]\nset = \"look\"\n", "chat_tools = \"all\"\n")] {
        assert_eq!(card_in_this_project(cx, &config), "Look only", "the project says nothing that holds");
    }
}

#[gpui_kit::test]
fn a_level_pressed_in_this_project_is_the_projects_and_one_pressed_in_all_projects_is_the_top_of_the_file(cx: &mut TestAppContext) {
    // General: `Panes and browser`, which the Threads follow. The project turns its Threads down to `read`.
    let config = project_says("", "chat_tools = \"read\"\n");
    let (_guard, handle, view) = tools_window(cx, &config);
    front(cx, handle, &view, true);
    let (heard, _listening) = hear(cx, &view);
    // All projects: the general level, as ever.
    press_on(cx, handle, &view, "tools-set-look-only");
    assert_eq!(*heard.borrow(), [Heard::General(Pick::Tools(config::ToolsSet::Look))]);
    heard.borrow_mut().clear();
    // This project: the same row asks for the project's own level, in its table.
    click(cx, handle, "settings-scope-this");
    drawn(cx, handle);
    press_on(cx, handle, &view, "tools-set-look-only");
    assert_eq!(*heard.borrow(), [Heard::Project(FOLDER.to_string(), Pick::ChatTools(config::ChatTools::Read))]);
    heard.borrow_mut().clear();
    // Above the general level a project is never given more: that is the general step, so the project says nothing of it.
    press_on(cx, handle, &view, "tools-set-also-the-screen");
    assert_eq!(*heard.borrow(), [Heard::Reset(FOLDER.to_string(), Key::ChatTools)]);
    heard.borrow_mut().clear();
    // The general level itself is the project going back to it.
    press_on(cx, handle, &view, "tools-set-panes-and-browser");
    assert_eq!(*heard.borrow(), [Heard::Reset(FOLDER.to_string(), Key::ChatTools)]);
}
