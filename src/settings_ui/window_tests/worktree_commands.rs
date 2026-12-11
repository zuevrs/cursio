//! The rows `New Worktree command` and `Removal command` on the Projects page (`worktree_command_rows`): two fields, the command that runs in a new Worktree once it is made and the one that runs in a
//! Worktree just before it is taken away, each with `Use` and `Reset` and the one quiet line under its name that says when it runs. What a press picks is heard from the window; nothing is written and no
//! command is run.

use super::keyboard_page::touch;
use super::*;
use crate::settings_ui::worktree_command_rows::Which;

fn type_in(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, which: Which, text: &str) {
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.type_worktree_command(which, text, window, cx))).expect("the window is open");
    drawn(cx, handle);
}

/// What the field of a command holds.
fn typed(cx: &mut TestAppContext, view: &Entity<SettingsView>, which: Which) -> String {
    cx.update(|cx| {
        let commands = &view.read(cx).worktree_commands;
        match which {
            Which::Made => commands.made.read(cx).text().to_string(),
            Which::Removed => commands.removed.read(cx).text().to_string(),
        }
    })
}

#[gpui_kit::test]
fn the_two_rows_stand_after_the_clean_up_row_with_a_field_and_two_buttons_for_each_command_and_say_that_nothing_runs(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Projects, &Config::default());
    fold_open(cx, handle, &view, super::roots::MORE_ID);
    let boxes = drawn(cx, handle);
    for name in [
        "worktree-made-field",
        "worktree-made-use",
        "worktree-made-reset",
        "worktree-made-line",
        "worktree-removed-field",
        "worktree-removed-use",
        "worktree-removed-reset",
        "worktree-removed-line",
    ] {
        assert!(boxes.has(name), "{name} is not drawn: {:?}", boxes.0.keys().collect::<Vec<_>>());
    }
    // After the rows of the Worktrees that the page ended with, the one over the other; nothing of the page above them moved to make room.
    let (clean, made, removed) = (boxes.at("clean-merged"), boxes.at("worktree-made-line"), boxes.at("worktree-removed-line"));
    assert!(made.y > clean.y && removed.y >= made.y + made.h - 0.5, "the clean-up row, the command for a new Worktree, the command before one is removed: {clean:?} {made:?} {removed:?}");
    // Each stands as its field, then Use, then Reset.
    for (field, used, reset) in [("worktree-made-field", "worktree-made-use", "worktree-made-reset"), ("worktree-removed-field", "worktree-removed-use", "worktree-removed-reset")] {
        let (field, used, reset) = (boxes.at(field), boxes.at(used), boxes.at(reset));
        assert!(field.x < used.x && used.x < reset.x, "the field, then Use, then Reset: {field:?} {used:?} {reset:?}");
    }
    // Today's behaviour is the default: the fields are empty, and the window says that nothing runs.
    assert_eq!((typed(cx, &view, Which::Made), typed(cx, &view, Which::Removed)), (String::new(), String::new()));
    let seen = said(cx, &view);
    assert!(seen.contains("  worktrees: when made runs nothing\n") && seen.contains("  worktrees: before removed runs nothing\n"), "{seen}");
}

#[gpui_kit::test]
fn use_picks_what_was_typed_trimmed_for_its_own_command_and_reset_takes_it_out_and_empties_the_field(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Projects, &Config::default());
    fold_open(cx, handle, &view, super::roots::MORE_ID);
    let (picked, _listening) = listen(cx, &view);
    type_in(cx, handle, &view, Which::Made, "  npm install  ");
    assert!(picked.borrow().is_empty(), "typing picks nothing: {:?}", picked.borrow());
    assert_eq!((typed(cx, &view, Which::Made), typed(cx, &view, Which::Removed)), ("  npm install  ".to_string(), String::new()), "each field is its own");
    touch(cx, handle, &view, "worktree-made-use");
    assert_eq!(*picked.borrow(), [Pick::WorktreeMadeCommand("npm install".to_string())], "trimmed, and the command of a new Worktree");
    type_in(cx, handle, &view, Which::Removed, "docker compose down");
    touch(cx, handle, &view, "worktree-removed-use");
    assert_eq!(picked.borrow().last(), Some(&Pick::WorktreeRemovedCommand("docker compose down".to_string())));
    assert_eq!(picked.borrow().len(), 2);
    // Reset is no command, and the field is emptied.
    touch(cx, handle, &view, "worktree-made-reset");
    assert_eq!(picked.borrow().last(), Some(&Pick::WorktreeMadeCommand(String::new())));
    assert_eq!((typed(cx, &view, Which::Made), typed(cx, &view, Which::Removed)), (String::new(), "docker compose down".to_string()), "the other field is as it was");
    // Only spaces is no command, as it is for the file.
    type_in(cx, handle, &view, Which::Removed, "     ");
    touch(cx, handle, &view, "worktree-removed-use");
    assert_eq!(picked.borrow().last(), Some(&Pick::WorktreeRemovedCommand(String::new())));
}

#[gpui_kit::test]
fn return_in_a_field_does_what_use_does_for_that_field_alone(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Projects, &Config::default());
    fold_open(cx, handle, &view, super::roots::MORE_ID);
    let (picked, _listening) = listen(cx, &view);
    type_in(cx, handle, &view, Which::Removed, "docker compose down");
    type_in(cx, handle, &view, Which::Made, "make setup");
    touch(cx, handle, &view, "worktree-removed-field");
    cx.update_window(handle, |_, window, cx| window.dispatch_keystroke(gpui_kit::Keystroke::parse("enter").expect("a key"), cx)).expect("the window is open");
    drawn(cx, handle);
    assert_eq!(*picked.borrow(), [Pick::WorktreeRemovedCommand("docker compose down".to_string())], "the command of the field that the keyboard is in");
    touch(cx, handle, &view, "worktree-made-field");
    cx.update_window(handle, |_, window, cx| window.dispatch_keystroke(gpui_kit::Keystroke::parse("enter").expect("a key"), cx)).expect("the window is open");
    drawn(cx, handle);
    assert_eq!(picked.borrow().last(), Some(&Pick::WorktreeMadeCommand("make setup".to_string())));
    assert_eq!(picked.borrow().len(), 2);
}

#[gpui_kit::test]
fn the_fields_start_with_what_the_file_says_and_the_lines_follow_the_file(cx: &mut TestAppContext) {
    let config = Config::parse("worktree_made_command = \"npm install\"\nworktree_removed_command = \"docker compose down\"\n").unwrap();
    let (_guard, handle, view) = settings_window(cx, Page::Projects, &config);
    fold_open(cx, handle, &view, super::roots::MORE_ID);
    assert_eq!((typed(cx, &view, Which::Made), typed(cx, &view, Which::Removed)), ("npm install".to_string(), "docker compose down".to_string()));
    let seen = said(cx, &view);
    assert!(seen.contains("  worktrees: when made runs npm install\n") && seen.contains("  worktrees: before removed runs docker compose down\n"), "{seen}");
    // One that the file stops saying is told as none, and the other stays.
    super::agent_page::set_config(cx, handle, &view, Config::parse("worktree_removed_command = \"docker compose down\"\n").unwrap());
    let seen = said(cx, &view);
    assert!(seen.contains("  worktrees: when made runs nothing\n") && seen.contains("  worktrees: before removed runs docker compose down\n"), "{seen}");
}

#[gpui_kit::test]
fn the_two_rows_can_be_found_by_the_search_on_the_projects_page(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    for query in ["worktree command", "install", "remove worktree"] {
        cx.update_window(handle, |_, window, cx| {
            view.update(cx, |view, cx| {
                // The field keeps what was typed before: each query is typed into an empty one.
                view.search.update(cx, |field, cx| field.clear(window, cx));
                view.type_search(query, window, cx);
            })
        })
        .expect("the window is open");
        drawn(cx, handle);
        let found = cx.update(|cx| view.read(cx).results_shown.clone());
        assert!(found.iter().any(|(page, title, ..)| *page == Page::Projects && ["New Worktree command", "Removal command"].contains(title)), "{query:?}: {found:?}");
    }
}
