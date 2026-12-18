//! The filters of the search of Settings, `@changed` and `@project` (`search_filters.rs`), in the window: which lines each lists, where a press on a line goes, what the Reset of a line writes and what
//! the strip of changes says to it, and a project that the window does not list. The shell is the stand-in of the tests of the strip (`changed_visit`): the settings file in memory, answering
//! a choice, a reset and an Undo through the writer. Nothing is read from a disk or written to one, and nothing here pins a word of the window: what is checked is which lines there are, where
//! they go and what is written.

use super::changed_visit::{Standing, strip_says};
use super::project_choice::{FOLDER as ALPHA, front, go};
use super::row_link::right_press;
use super::*;
use crate::config::project;
use crate::config_edit::Change;
use crate::settings_ui::changed;
use crate::settings_ui::visits::changes;
use std::path::PathBuf;

const BETA: &str = if cfg!(windows) { "C:/projects/beta" } else { "/projects/beta" };

/// The general file of two projects: alpha turns the bell off for itself, beta says what everyone says of the checkpoints.
fn two_projects() -> String {
    format!("checkpoints = true\n[notifications]\nbell = true\n[projects.\"{ALPHA}\".notifications]\nbell = false\n[projects.\"{BETA}\"]\ncheckpoints = true\n")
}

/// A window with `file` in the memory of the shell, the window listing `known` projects, and `typed` in the search.
fn searching(cx: &mut TestAppContext, file: &str, known: &[&str], typed: &str) -> (WindowGuard, AnyWindowHandle, Entity<SettingsView>, Standing) {
    let config = Config::parse(file).expect("a settings file that reads");
    let (guard, handle, view) = settings_window(cx, Page::General, &config);
    let shell = Standing::on(cx, &view, file);
    let roots: Vec<PathBuf> = known.iter().map(PathBuf::from).collect();
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.set_known_projects(roots, window, cx))).expect("the window is open");
    if !typed.is_empty() {
        ask(cx, handle, &view, typed);
    }
    (guard, handle, view, shell)
}

/// What is typed in the search, after what was there is cleared.
fn ask(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, typed: &str) {
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.search.update(cx, |field, cx| field.clear(window, cx));
            view.type_search(typed, window, cx);
        })
    })
    .expect("the window is open");
    drawn(cx, handle);
}

/// What the search shows now for `typed`: the page, the title and the line under it of each, in the order of the list.
fn lines(cx: &mut TestAppContext, view: &Entity<SettingsView>, typed: &str) -> Vec<(Page, &'static str, String)> {
    cx.update(|cx| view.read(cx).found_for(typed).into_iter().map(|hit| (hit.page, hit.title, hit.detail.to_string())).collect())
}

fn titles(found: &[(Page, &'static str, String)]) -> Vec<&'static str> {
    found.iter().map(|(_, title, _)| *title).collect()
}

/// Where the line called `title` stands in the list that is drawn.
fn at(cx: &mut TestAppContext, view: &Entity<SettingsView>, title: &str) -> usize {
    cx.update(|cx| view.read(cx).results_shown.iter().position(|(_, shown, _)| *shown == title)).unwrap_or_else(|| panic!("{title} is not in the list"))
}

fn lit(cx: &mut TestAppContext, view: &Entity<SettingsView>) -> Option<(Page, &'static str)> {
    cx.update(|cx| view.read(cx).flash.as_ref().map(|flash| (flash.page, flash.title)))
}

/// The project that `This project` is, and whether it is the one that is chosen.
fn chosen(cx: &mut TestAppContext, view: &Entity<SettingsView>) -> (Option<PathBuf>, bool) {
    cx.update(|cx| {
        let view = view.read(cx);
        (view.yours.scoped.clone(), view.scope == project_scope::Scope::This)
    })
}

#[gpui_kit::test]
fn the_filter_changed_lists_what_differs_from_the_defaults_and_a_press_goes_to_its_row(cx: &mut TestAppContext) {
    let (_guard, handle, view, _shell) = searching(cx, "show_status_bar = false\nkeep_awake = \"while_working\"\nshow_tips = true\n", &[], "@changed");
    let found = lines(cx, &view, "@changed");
    let mut names = titles(&found);
    names.sort_unstable();
    assert_eq!(names, ["Keep awake", "Status bar"], "a setting that says what the program does without it is no difference: {found:?}");
    for (_, title, detail) in &found {
        // What the file says and what the platform's own file says are both on the line.
        let (now, default) = if *title == "Keep awake" { ("while working", "off") } else { ("Off", "On") };
        assert!(detail.contains(now) && detail.contains(default), "{title}: {detail}");
    }
    let (page, _, _) = found.iter().find(|(_, title, _)| *title == "Status bar").cloned().expect("listed");
    let n = at(cx, &view, "Status bar");
    click(cx, handle, &format!("settings-result-{n}"));
    assert_eq!(lit(cx, &view), Some((page, "Status bar")), "the press went where the row is, and lit it");
}

#[gpui_kit::test]
fn words_after_the_filter_narrow_its_list_and_a_list_with_nothing_in_it_says_so(cx: &mut TestAppContext) {
    let (guard, handle, view, _shell) = searching(cx, "show_status_bar = false\nkeep_awake = \"while_working\"\n", &[], "@changed status");
    assert_eq!(titles(&lines(cx, &view, "@changed status")), ["Status bar"]);
    ask(cx, handle, &view, "@changed zzzz");
    assert!(lines(cx, &view, "@changed zzzz").is_empty());
    assert!(drawn(cx, handle).has("state-settings-search"), "a list that has nothing says so, as a search does");

    // A file that has nothing different: the filter alone lists nothing, and says so. One window at a time: the first is taken away and its lock let go of before the second is opened
    // (a binding that shadows the first guard keeps it, and the second window then waits for the lock that its own test holds).
    cx.update_window(handle, |_, window, _| window.remove_window()).expect("the window is open");
    drop(guard);
    let (_guard, handle, view, _shell) = searching(cx, "show_tips = true\n", &[], "@changed");
    assert!(lines(cx, &view, "@changed").is_empty());
    assert!(drawn(cx, handle).has("state-settings-search"));
}

#[gpui_kit::test]
fn an_at_sign_alone_says_which_filters_there_are_and_any_other_word_is_searched_for_as_always(cx: &mut TestAppContext) {
    let (_guard, handle, view, _shell) = searching(cx, "show_status_bar = false\n", &[], "@");
    assert!(lines(cx, &view, "@").is_empty());
    assert!(drawn(cx, handle).has("state-settings-search"), "the help is said where the results would stand");
    let same = cx.update(|cx| view.read(cx).found_rows("@bell").len());
    assert_eq!(lines(cx, &view, "@bell").len(), same, "a word that no filter begins with is a search like any other");
}

#[gpui_kit::test]
fn the_list_follows_the_file_when_it_is_taken_up_and_a_restart_makes_the_same_list_and_a_frame_reads_nothing(cx: &mut TestAppContext) {
    let (guard, handle, view, shell) = searching(cx, "show_status_bar = false\nkeep_awake = \"while_working\"\n", &[], "@changed");
    assert_eq!(lines(cx, &view, "@changed").len(), 2);
    let reads = changed::reads_made();
    drawn(cx, handle);
    drawn(cx, handle);
    assert_eq!(changed::reads_made(), reads, "the file is read where an event comes in, never in a frame");

    shell.edit(|text| text.replace("show_status_bar = false\n", ""));
    shell.taken_up(cx);
    let now = lines(cx, &view, "@changed");
    assert_eq!(titles(&now), ["Keep awake"], "a new config is the new list");

    // A restart: nothing was kept, the file is all there is, and another window on it lists the same.
    let file = shell.file.borrow().clone();
    cx.update_window(handle, |_, window, _| window.remove_window()).expect("the window is open");
    drop(guard);
    let (_guard, _handle, again, _shell) = searching(cx, &file, &[], "@changed");
    assert_eq!(lines(cx, &again, "@changed"), now);
}

#[gpui_kit::test]
fn the_filter_project_lists_what_each_project_says_with_what_all_projects_say(cx: &mut TestAppContext) {
    let (_guard, handle, view, _shell) = searching(cx, &two_projects(), &[ALPHA, BETA], "@project");
    let found = lines(cx, &view, "@project");
    assert_eq!(found.len(), 2, "{found:?}");
    assert_eq!(found[0].1, "Bell banner");
    assert!(found[0].2.contains("alpha") && found[0].2.contains("Off") && found[0].2.contains("On"), "the project, what it says and what all projects say: {}", found[0].2);
    assert_eq!(found[1].1, checkpoints_page::CHECKPOINTS);
    assert!(found[1].2.contains("beta"), "a project that says what the others say is listed as well: {}", found[1].2);
    // Words after the filter narrow it by the project and by the row.
    ask(cx, handle, &view, "@project beta");
    assert_eq!(lines(cx, &view, "@project beta").len(), 1);
}

#[gpui_kit::test]
fn a_press_on_the_line_of_a_project_chooses_exactly_that_project_before_its_page_opens(cx: &mut TestAppContext) {
    let (_guard, handle, view, _shell) = searching(cx, &two_projects(), &[ALPHA, BETA], "");
    // The front tab is in alpha, and the line that is pressed is beta's: neither the front project nor the first one is taken in its place.
    front(cx, handle, &view, true);
    ask(cx, handle, &view, "@project");
    let n = at(cx, &view, checkpoints_page::CHECKPOINTS);
    click(cx, handle, &format!("settings-result-{n}"));
    assert_eq!(chosen(cx, &view), (Some(PathBuf::from(BETA)), true), "beta is the project of the page");
    assert_eq!(lit(cx, &view).map(|(_, title)| title), Some(checkpoints_page::CHECKPOINTS));

    // And the other project's line chooses the other one.
    ask(cx, handle, &view, "@project");
    let n = at(cx, &view, "Bell banner");
    click(cx, handle, &format!("settings-result-{n}"));
    assert_eq!(chosen(cx, &view), (Some(PathBuf::from(ALPHA)), true));
}

#[gpui_kit::test]
fn a_project_that_the_window_does_not_list_is_a_line_that_goes_nowhere_and_no_other_project_takes_its_place(cx: &mut TestAppContext) {
    let file = format!("[projects.\"{ALPHA}\".notifications]\nbell = false\n");
    let (_guard, handle, view, _shell) = searching(cx, &file, &[BETA], "@project");
    let found = lines(cx, &view, "@project");
    assert_eq!(titles(&found), ["Bell banner"], "the table is in the file, so its setting is listed");
    assert!(found[0].2.contains("alpha"), "{}", found[0].2);

    click(cx, handle, "settings-result-0");
    let (problem, searching_still) = cx.update(|cx| (view.read(cx).problem.clone(), !view.read(cx).results_shown.is_empty()));
    assert!(problem.is_some_and(|words| words.contains("alpha")), "what went wrong is said, with the project's name");
    assert!(searching_still, "the list is still there");
    assert_eq!(chosen(cx, &view), (None, false), "the choice is as it was: beta, the only project there is, is not taken for it");
    assert_eq!(lit(cx, &view), None, "no row was gone to");
}

#[gpui_kit::test]
fn the_reset_of_a_general_line_is_the_reset_of_its_row_whatever_project_is_chosen_and_the_tray_puts_it_back(cx: &mut TestAppContext) {
    let file = format!("show_status_bar = false\nkeep_awake = \"while_working\"\n# my note\n[notifications]\nbell = true\n[projects.\"{ALPHA}\".notifications]\nbell = false\n");
    let (_guard, handle, view, shell) = searching(cx, &file, &[ALPHA], "");
    // The page that has the choice of project is open with `This project` chosen: a reset of a general line is still the general file's.
    front(cx, handle, &view, true);
    go(cx, handle, &view, Page::Notifications);
    click(cx, handle, "settings-scope-this");
    ask(cx, handle, &view, "@changed");
    let n = at(cx, &view, "Status bar");
    right_press(cx, handle, &format!("settings-result-{n}"));
    assert!(drawn(cx, handle).has("settings-result-reset"), "the card of the line offers the reset beside the link");
    click(cx, handle, "settings-result-reset");

    assert_eq!(shell.last(), [Change::Unset { table: "", key: "show_status_bar" }], "the row's own keys, and nothing else");
    assert!(!shell.says("show_status_bar") && shell.says("keep_awake") && shell.says("# my note") && shell.says("bell = false"), "{}", shell.file.borrow());
    assert_eq!(titles(&lines(cx, &view, "@changed")), ["Keep awake"], "the line is gone and the other stays");
    assert_eq!(strip_says(cx, &view)[0], "changed: 1", "the tray has it");

    click(cx, handle, "settings-changed-undo");
    assert!(shell.says("show_status_bar = false"), "Undo puts the value back: {}", shell.file.borrow());
    assert_eq!(lines(cx, &view, "@changed").len(), 2, "and the line is back");
}

#[gpui_kit::test]
fn a_reset_that_the_disk_refuses_writes_nothing_and_says_why_and_the_list_is_as_it_was(cx: &mut TestAppContext) {
    let (_guard, handle, view, shell) = searching(cx, "show_status_bar = false\nkeep_awake = \"while_working\"\n", &[], "@changed");
    *shell.refuse.borrow_mut() = Some("the disk is full".to_string());
    let n = at(cx, &view, "Keep awake");
    right_press(cx, handle, &format!("settings-result-{n}"));
    click(cx, handle, "settings-result-reset");
    assert_eq!(shell.saves(), 0, "nothing was written");
    assert!(said(cx, &view).contains("the disk is full"), "{}", said(cx, &view));
    assert_eq!(lines(cx, &view, "@changed").len(), 2, "both lines are still there");

    *shell.refuse.borrow_mut() = None;
    let n = at(cx, &view, "Keep awake");
    right_press(cx, handle, &format!("settings-result-{n}"));
    click(cx, handle, "settings-result-reset");
    assert_eq!(shell.last(), [Change::Unset { table: "", key: "keep_awake" }]);
    assert_eq!(titles(&lines(cx, &view, "@changed")), ["Status bar"]);
}

#[gpui_kit::test]
fn the_reset_of_a_projects_line_takes_that_setting_out_of_its_table_and_leaves_the_general_one(cx: &mut TestAppContext) {
    let (_guard, handle, view, shell) = searching(cx, &two_projects(), &[ALPHA, BETA], "@project");
    let n = at(cx, &view, "Bell banner");
    right_press(cx, handle, &format!("settings-result-{n}"));
    click(cx, handle, "settings-result-reset");
    assert_eq!(shell.last(), [Change::ResetForProject { folder: ALPHA.to_string(), table: "notifications", key: "bell" }]);
    assert!(shell.says("bell = true") && !shell.says("bell = false") && shell.says(BETA), "the general bell and the other project stay: {}", shell.file.borrow());
    assert_eq!(lines(cx, &view, "@project").len(), 1, "alpha has nothing of its own now");
}

#[gpui_kit::test]
fn a_setting_that_the_tray_does_not_put_back_is_listed_for_its_project_with_no_reset(cx: &mut TestAppContext) {
    let file = format!("worktree_clean_days = 14\n[projects.\"{ALPHA}\"]\nworktree_clean_days = 3\n");
    let (_guard, handle, view, _shell) = searching(cx, &file, &[ALPHA], "@project");
    let found = lines(cx, &view, "@project");
    assert_eq!(found.len(), 1, "{found:?}");
    right_press(cx, handle, "settings-result-0");
    let names = drawn(cx, handle);
    assert!(names.has("settings-result-copy-link") && !names.has("settings-result-reset"), "its reset is the page's, where what it takes away is said");
}

#[gpui_kit::test]
fn every_setting_that_a_project_may_say_and_that_has_a_row_is_listed_at_it(cx: &mut TestAppContext) {
    let file = format!(
        "[projects.\"{ALPHA}\"]\ndefault_chat_agent = \"alpha\"\ncheckpoints = false\nworktree_clean_days = 3\nworktree_idle_days = 3\n[projects.\"{ALPHA}\".notifications]\nenabled = false\nbell = false\nprograms = false\nfinished_after = 5\nagent_idle = 5\n"
    );
    let (_guard, _handle, view, _shell) = searching(cx, &file, &[ALPHA], "@project");
    let found = lines(cx, &view, "@project");
    let wanted: Vec<project::Key> = project::ALLOWED.iter().map(|row| row.key).filter(|key| !matches!(key, project::Key::ChatTools | project::Key::ThreadBackground)).collect();
    assert_eq!(found.len(), wanted.len(), "{found:?}");
    // The tools of the Threads have a row too, and it is the one that a line of the project goes to.
    let places = cx.update(|cx| search_filters::Places::of(view.read(cx)));
    for key in project::ALLOWED.iter().map(|row| row.key).filter(|key| *key != project::Key::ThreadBackground) {
        let title = project_overrides::row_title(key).expect("a row of Settings tells it");
        assert!(places.by_title(title).is_some(), "{key:?} has no row called {title:?}");
    }
}

#[gpui_kit::test]
fn every_setting_that_may_be_listed_has_a_row_to_go_to_but_the_ones_that_no_row_writes(cx: &mut TestAppContext) {
    // A row that hangs on another setting is not drawn while that stands the other way (`hung.rs`), and no layout of the tabs draws the rows of a strip and of the list together: so the two
    // windows that draw every row between them are asked, and a setting is lost only where neither has its row.
    let mut lost: Option<Vec<String>> = None;
    for mut config in [hung::every_row_drawn(), hung::every_row_drawn_in_a_list()] {
        // Two rows hang on what `hung.rs` does not list: the rows under the switch of the Quick Terminal stand while it is on, and `Only online` once the list of computers has one in it. A window that
        // draws every row has both, so a setting is lost here only where the page has no row for it.
        config.quick_terminal.enabled = true;
        config.machines = vec![crate::config::MachineConfig { name: "studio".into(), host: "me@studio".into(), command: None, ssh_args: Vec::new(), watch: false }];
        let (_guard, _handle, view) = settings_window(cx, Page::General, &config);
        let places = cx.update(|cx| search_filters::Places::of(view.read(cx)));
        let mut here = Vec::new();
        for &(table, keys) in changes::GENERAL {
            for &key in keys {
                let id = changes::SettingId { scope: changes::Scope::General, table, key };
                if places.by_key(table, key, &changed::name_of(&id)).is_none() {
                    here.push(if table.is_empty() { key.to_string() } else { format!("{table}.{key}") });
                }
            }
        }
        lost = Some(match lost {
            None => here,
            Some(before) => before.into_iter().filter(|id| here.contains(id)).collect(),
        });
    }
    assert_eq!(lost.unwrap_or_default(), ["list_sort", "eye_group", "thinking_summaries"], "a setting that has no row to go to is listed in `rows_of_keys.tsv` with a dash and a reason");
}
