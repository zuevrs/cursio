//! "For this project" on the pages of the settings, the parts that need no window (`project_scope.rs`, build59): which pages have the choice,
//! what it says of a long name, and the words of the dimmed row and of the way back.

use super::*;

#[test]
fn the_choice_is_for_the_four_pages_that_hold_a_row_a_project_may_say_and_for_no_other() {
    let with: Vec<Page> = Page::ALL.into_iter().filter(|page| page.has_project_rows()).collect();
    // The Projects page is the fourth since b1554: the days after which the Worktree of a Task is cleaned away are each project's own.
    assert_eq!(with, [Page::Notifications, Page::Projects, Page::Agents, Page::Tools], "the notifications, the clean-up of Worktrees, the default agent and checkpoints, the Threads' tools");
}

#[test]
fn every_key_a_project_may_say_has_its_row_on_one_of_those_pages() {
    // The keys that the allow-list names and the page whose row says each: a new key in `ALLOWED` needs a row on a page, or this says so. MENDED to the new fact (A1145): the scene behind the
    // Threads is a project's own too, and its choice is the card of scenes (`chat_ui::scene_card`, two choices at its head: all projects, this project), not a row of a page, so it is on none.
    let page_of = |key: config::project::Key| match key {
        config::project::Key::DefaultChatAgent | config::project::Key::Checkpoints => Some(Page::Agents),
        config::project::Key::ChatTools => Some(Page::Tools),
        config::project::Key::WorktreeCleanDays | config::project::Key::WorktreeIdleDays => Some(Page::Projects),
        config::project::Key::NotifyEnabled
        | config::project::Key::NotifyBell
        | config::project::Key::NotifyPrograms
        | config::project::Key::NotifyFinishedAfter
        | config::project::Key::NotifyAgentIdle => Some(Page::Notifications),
        config::project::Key::ThreadBackground => None,
    };
    let mut said_in_a_card = Vec::new();
    for row in config::project::ALLOWED {
        match page_of(row.key) {
            Some(page) => assert!(page.has_project_rows(), "{} is said on a page that has the choice", row.key.path()),
            None => said_in_a_card.push(row.key),
        }
    }
    assert_eq!(said_in_a_card, [config::project::Key::ThreadBackground], "only the scene is chosen in a card of its own");
}

#[test]
fn the_choice_names_the_project_by_its_folder_and_cuts_a_long_name_whole_at_a_letter() {
    assert_eq!(project_scope::this_label("alpha"), "This project: alpha");
    let long = "a-project-whose-folder-has-a-very-long-name";
    let cut = project_scope::this_label(long);
    assert!(cut.starts_with("This project: a-project-whose-folde") && cut.ends_with('\u{2026}'), "{cut}");
    assert_eq!(cut.chars().count(), "This project: ".chars().count() + 22 + 1, "twenty-two letters and the ellipsis: {cut}");
    // A family of emoji is one letter: it is kept whole or left out, never cut in its middle.
    let family = format!("{}{}", "x".repeat(21), "\u{1f469}\u{200d}\u{1f469}\u{200d}\u{1f467}\u{200d}\u{1f466}");
    let kept = project_scope::this_label(&family);
    assert!(kept.contains("\u{1f469}\u{200d}\u{1f469}\u{200d}\u{1f467}\u{200d}\u{1f466}") || !kept.contains('\u{200d}'), "never half a family: {kept}");
}

#[test]
fn the_words_of_the_dimmed_row_and_of_the_way_back_are_the_ones_the_owner_asked_for() {
    assert_eq!(project_scope::SAME_FOR_EVERY_PROJECT, "Same for every project");
    assert_eq!(project_scope::RESET_TO_GENERAL, "Reset to general");
}
