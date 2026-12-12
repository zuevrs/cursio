//! `Insert recent path...` as a place to browse, in a window (GPUI's test platform, a folder of the test's own, a stand-in pane whose session is closed): a path typed in the field lists the
//! names of its folder, Tab completes the row that is lit, a path that was put into the pane comes back first with a clock and Command-Delete takes it out of those. No shell, no agent and no
//! pty is used, and the record of the inserted paths is in memory under test (`recent_paths::chosen`).

use super::float_window_tests::{open, run, settle};
use super::recent_paths_window_tests::{fresh, palette_is_open, press, quoted, said, sent_to, set_folder};
use super::*;
use crate::testkit::scratch::Scratch;
use gpui_kit::TestAppContext;

/// `alpha` and `alpine` (folders), `beta.txt` (a file) and `.hidden` (a folder), in a folder of the test's own.
struct Tree {
    _scratch: Scratch,
    root: PathBuf,
}

fn tree(name: &str) -> Tree {
    let scratch = Scratch::new(name);
    let root = crate::os_fs::canonical(scratch.create()).expect("the folder is there");
    for folder in ["alpha", "alpine", ".hidden"] {
        std::fs::create_dir_all(root.join(folder)).expect("a folder");
    }
    std::fs::write(root.join("beta.txt"), "b").expect("a file");
    Tree { _scratch: scratch, root }
}

/// The text that a person types to name `below` in the tree, as the folder is spelled with a separator after it.
fn way(tree: &Tree, below: &str) -> String {
    format!("{}/{below}", tree.root.display())
}

/// The list is opened, as the command does it.
fn open_the_list(cx: &mut TestAppContext, handle: gpui_kit::AnyWindowHandle, workspace: &Entity<Workspace>) {
    run(cx, handle, workspace, |ws, window, cx| ws.open_recent_paths(window, cx));
}

/// `text` is typed in the field of the open list, as the input method would.
fn type_in_the_field(cx: &mut TestAppContext, handle: gpui_kit::AnyWindowHandle, workspace: &Entity<Workspace>, text: &str) {
    let text = text.to_string();
    run(cx, handle, workspace, move |ws, window, cx| {
        let palette = ws.palette.clone().expect("the list is open");
        palette.update(cx, |palette, cx| palette.type_text(&text, window, cx));
    });
    settle(cx, handle);
}

/// The rows of the list that is open: title, the line under it, and the picture.
fn rows(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> Vec<(String, Option<String>, Option<&'static str>)> {
    cx.update(|cx| workspace.read(cx).palette.clone().map(|palette| palette.read(cx).rows_told()).unwrap_or_default())
}

fn titles_of<'a>(rows: &'a [(String, Option<String>, Option<&'static str>)]) -> Vec<&'a str> {
    rows.iter().map(|(title, _, _)| title.as_str()).collect()
}

/// What the foot of the tree's own folder is called in the list: the folder's name and a slash.
fn this_folder(tree: &Tree) -> String {
    format!("{}/", tree.root.file_name().expect("a name").to_string_lossy())
}

#[gpui_kit::test]
fn a_typed_path_lists_the_names_of_its_folder_the_folder_itself_first_then_folders_and_files_and_no_hidden_name(cx: &mut TestAppContext) {
    let tree = tree("insert-path-names");
    let (_guard, handle, workspace) = fresh(cx);
    open_the_list(cx, handle, &workspace);
    type_in_the_field(cx, handle, &workspace, &way(&tree, ""));
    let listed = rows(cx, &workspace);
    assert_eq!(titles_of(&listed), [this_folder(&tree).as_str(), "alpha/", "alpine/", "beta.txt"], "the folder itself, the folders by name, then the file; `.hidden` is not listed");
    assert!(listed[0].1.is_some(), "the first row says in a line under its name that it is the folder that was typed");
    assert_eq!(listed[1].1, None, "a name in it has no line under it");
    assert_ne!(listed[1].2, listed[3].2, "a folder and a file have pictures of their own");
}

#[gpui_kit::test]
fn what_is_typed_after_the_last_separator_narrows_the_names_and_a_name_that_nothing_has_says_so(cx: &mut TestAppContext) {
    let tree = tree("insert-path-narrow");
    let (_guard, handle, workspace) = fresh(cx);
    open_the_list(cx, handle, &workspace);
    type_in_the_field(cx, handle, &workspace, &way(&tree, "al"));
    assert_eq!(titles_of(&rows(cx, &workspace)), ["alpha/", "alpine/"], "no row for the folder itself: the text does not end with a separator");
    type_in_the_field(cx, handle, &workspace, "ph");
    assert_eq!(titles_of(&rows(cx, &workspace)), ["alpha/"]);
    type_in_the_field(cx, handle, &workspace, "zzz");
    assert!(rows(cx, &workspace).is_empty());
    let told = said(cx, &workspace);
    assert!(told.contains("nothing: ") && told.contains("alphzzz"), "the list says that nothing has the name that was typed: {told}");
}

#[gpui_kit::test]
fn a_folder_that_is_not_there_says_nothing_is_named_so(cx: &mut TestAppContext) {
    let tree = tree("insert-path-missing");
    let (_guard, handle, workspace) = fresh(cx);
    open_the_list(cx, handle, &workspace);
    type_in_the_field(cx, handle, &workspace, &way(&tree, "gone/"));
    assert!(rows(cx, &workspace).is_empty());
    let told = said(cx, &workspace);
    assert!(told.contains("nothing: ") && told.contains("gone"), "the list says which folder of the way is not there: {told}");
}

#[gpui_kit::test]
fn tab_completes_the_row_that_is_lit_and_goes_into_a_folder_and_nothing_is_typed_into_the_pane(cx: &mut TestAppContext) {
    let tree = tree("insert-path-tab");
    let (_guard, handle, workspace) = fresh(cx);
    open_the_list(cx, handle, &workspace);
    type_in_the_field(cx, handle, &workspace, &way(&tree, "al"));
    press(cx, handle, "tab");
    let told = said(cx, &workspace);
    assert!(told.contains(&format!("query {:?}", way(&tree, "alpha/"))), "Tab took the lit row, a folder, and went into it: {told}");
    assert!(palette_is_open(cx, &workspace), "the list stays for the next name");
    assert_eq!(titles_of(&rows(cx, &workspace)), ["alpha/"], "the folder is empty: only its own row is listed");
    assert!(sent_to(cx, &workspace, 1).is_empty(), "Tab only completes: no line was typed into the pane");
    press(cx, handle, "tab");
    assert!(said(cx, &workspace).contains(&format!("query {:?}", way(&tree, "alpha/"))), "on the folder itself there is nothing to complete");
}

#[gpui_kit::test]
fn tab_on_a_file_completes_its_name_without_a_separator(cx: &mut TestAppContext) {
    let tree = tree("insert-path-tab-file");
    let (_guard, handle, workspace) = fresh(cx);
    open_the_list(cx, handle, &workspace);
    type_in_the_field(cx, handle, &workspace, &way(&tree, "be"));
    press(cx, handle, "tab");
    assert!(said(cx, &workspace).contains(&format!("query {:?}", way(&tree, "beta.txt"))), "{}", said(cx, &workspace));
}

#[gpui_kit::test]
fn return_on_a_name_of_a_folder_types_its_whole_path_into_the_pane_and_the_path_comes_back_first_with_a_clock(cx: &mut TestAppContext) {
    let tree = tree("insert-path-return");
    let (_guard, handle, workspace) = fresh(cx);
    open_the_list(cx, handle, &workspace);
    type_in_the_field(cx, handle, &workspace, &way(&tree, "alpi"));
    press(cx, handle, "enter");
    let alpine = tree.root.join("alpine");
    assert_eq!(sent_to(cx, &workspace, 1), [format!("{} ", quoted(&alpine)).into_bytes()], "the whole path, as any row of the list is typed");
    assert!(!palette_is_open(cx, &workspace));
    open_the_list(cx, handle, &workspace);
    let listed = rows(cx, &workspace);
    assert_eq!(listed.first().map(|row| row.0.as_str()), Some("alpine/"), "the path that was put into the pane is first");
    let clock = listed.first().and_then(|row| row.2);
    assert!(clock.is_some(), "with a picture of its own: the clock");
    // A path that is read from a pane has the picture of a folder, not the clock.
    set_folder(cx, &workspace, 1, Some(tree.root.clone()));
    open_the_list(cx, handle, &workspace);
    let listed = rows(cx, &workspace);
    assert_eq!(titles_of(&listed), ["alpine/", this_folder(&tree).as_str()], "the path that was put in, then the folder of the pane");
    assert_ne!(listed[0].2, listed[1].2, "the clock is the mark of what was put into a pane, and a folder that was only read has none");
}

#[gpui_kit::test]
fn a_path_inserted_twice_is_listed_once_and_the_newest_is_first(cx: &mut TestAppContext) {
    let tree = tree("insert-path-twice");
    let (_guard, handle, workspace) = fresh(cx);
    for name in ["alpha", "alpine", "alpha"] {
        open_the_list(cx, handle, &workspace);
        type_in_the_field(cx, handle, &workspace, &way(&tree, name));
        press(cx, handle, "enter");
    }
    open_the_list(cx, handle, &workspace);
    let listed = rows(cx, &workspace);
    assert_eq!(titles_of(&listed), ["alpha/", "alpine/"], "each once, the one that was put in last first");
    assert_eq!(listed[0].2, listed[1].2, "both have the same mark");
}

#[gpui_kit::test]
fn command_delete_on_a_row_with_a_clock_takes_the_path_out_of_those_and_the_light_stays_where_it_was(cx: &mut TestAppContext) {
    let tree = tree("insert-path-forget");
    let (_guard, handle, workspace) = fresh(cx);
    for name in ["alpha", "alpine"] {
        open_the_list(cx, handle, &workspace);
        type_in_the_field(cx, handle, &workspace, &way(&tree, name));
        press(cx, handle, "enter");
    }
    open_the_list(cx, handle, &workspace);
    assert_eq!(titles_of(&rows(cx, &workspace)), ["alpine/", "alpha/"]);
    press(cx, handle, "cmd-backspace");
    assert!(palette_is_open(cx, &workspace), "the list stays open");
    assert_eq!(titles_of(&rows(cx, &workspace)), ["alpha/"], "the path of the lit row is gone from the list");
    assert!(said(cx, &workspace).contains("> alpha/"), "the light is on the row that took its place: {}", said(cx, &workspace));
    // The list is the same when it is opened again: the record was changed, not only the rows.
    press(cx, handle, "escape");
    open_the_list(cx, handle, &workspace);
    assert_eq!(titles_of(&rows(cx, &workspace)), ["alpha/"]);
}

#[gpui_kit::test]
fn command_delete_on_a_row_without_a_clock_leaves_the_list_and_the_record_as_they_are(cx: &mut TestAppContext) {
    let tree = tree("insert-path-no-clock");
    let (_guard, handle, workspace) = fresh(cx);
    set_folder(cx, &workspace, 1, Some(tree.root.clone()));
    open_the_list(cx, handle, &workspace);
    let before = rows(cx, &workspace);
    assert_eq!(titles_of(&before), [this_folder(&tree).as_str()], "the folder of the pane, read from the pane, with no clock");
    press(cx, handle, "cmd-backspace");
    assert_eq!(rows(cx, &workspace), before, "such a row is not a thing to forget: it would be found again");
    assert!(palette_is_open(cx, &workspace));
}

#[gpui_kit::test]
fn command_delete_with_words_typed_is_the_fields_own_and_takes_no_path_out_of_the_record(cx: &mut TestAppContext) {
    let tree = tree("insert-path-words");
    let (_guard, handle, workspace) = fresh(cx);
    run(cx, handle, &workspace, |ws, _, _| ws.inserted_paths.choose(&std::env::temp_dir()));
    open_the_list(cx, handle, &workspace);
    assert_eq!(rows(cx, &workspace).len(), 1, "the one path that was put in");
    type_in_the_field(cx, handle, &workspace, &way(&tree, "al"));
    press(cx, handle, "cmd-backspace");
    assert_eq!(run(cx, handle, &workspace, |ws, _, _| ws.inserted_paths.listed().len()), 1, "the key took the words from the field, not a path from the record");
}

#[gpui_kit::test]
fn with_the_record_of_paths_off_nothing_is_kept_and_no_clock_is_shown(cx: &mut TestAppContext) {
    let tree = tree("insert-path-off");
    let (_guard, handle, workspace) = fresh(cx);
    run(cx, handle, &workspace, |ws, _, _| ws.config.terminal.recent_paths = false);
    open_the_list(cx, handle, &workspace);
    type_in_the_field(cx, handle, &workspace, &way(&tree, "alpha"));
    press(cx, handle, "enter");
    assert_eq!(sent_to(cx, &workspace, 1).len(), 1, "the path was typed all the same");
    assert!(run(cx, handle, &workspace, |ws, _, _| ws.inserted_paths.listed().is_empty()), "but no record of it was kept");
    set_folder(cx, &workspace, 1, Some(tree.root.clone()));
    open_the_list(cx, handle, &workspace);
    assert_eq!(titles_of(&rows(cx, &workspace)), [this_folder(&tree).as_str()], "the list has the folder of the pane and no path that was put in");
}

#[gpui_kit::test]
fn a_folder_that_does_not_answer_holds_no_key_of_the_list_and_what_was_typed_stays(cx: &mut TestAppContext) {
    let tree = tree("insert-path-stalled");
    let (_guard, handle, workspace) = fresh(cx);
    open_the_list(cx, handle, &workspace);
    // The reader of the folder never returns, as a mount that does not answer would not.
    let _stalled = crate::read_later::stood::hold();
    type_in_the_field(cx, handle, &workspace, &way(&tree, "al"));
    // The window answers: the next letter is typed and stays, the list says that it is reading, and no row is made of a folder that has not been read.
    type_in_the_field(cx, handle, &workspace, "p");
    let told = said(cx, &workspace);
    assert!(told.contains(&format!("query {:?}", way(&tree, "alp"))), "what was typed stays in the field: {told}");
    assert!(rows(cx, &workspace).is_empty(), "no row until the folder is read");
    assert!(told.contains("nothing: Reading"), "the list says what it waits for: {told}");
    // Tab completes the row of a look, and there is none: it does nothing, and does not take a row of another list or put the list away.
    press(cx, handle, "tab");
    assert!(palette_is_open(cx, &workspace), "the list stays");
    assert!(sent_to(cx, &workspace, 1).is_empty(), "nothing was typed into the pane");
    assert!(said(cx, &workspace).contains(&format!("query {:?}", way(&tree, "alp"))), "and the text is as it was");
    // Escape is the list's own, and it puts the list away.
    press(cx, handle, "escape");
    assert!(!palette_is_open(cx, &workspace), "Escape puts the list away");
}

#[gpui_kit::test]
fn a_folder_that_keeps_not_answering_says_so_after_fifteen_seconds_and_try_again_asks_for_it_once_more(cx: &mut TestAppContext) {
    use super::popover_kit::click;
    use crate::controls::{RETRY, SLOW_AFTER, TAKING_LONGER};
    use crate::testkit::steps::wait;
    use std::time::Duration;
    // The clock moves only by the waits of the test: the real time that the frames take must not count towards the fifteen seconds.
    let _clock = crate::widgets::step_clock_in_test();
    let tree = tree("insert-path-slow");
    let (_guard, handle, workspace) = fresh(cx);
    open_the_list(cx, handle, &workspace);
    // The reader of the folder never returns, as a mount that does not answer would not.
    let _stalled = crate::read_later::stood::hold();
    let before = crate::read_later::stood::asked();
    type_in_the_field(cx, handle, &workspace, &way(&tree, "al"));
    let asked = crate::read_later::stood::asked();
    assert!(asked > before, "the folder was asked for");
    let told = said(cx, &workspace);
    assert!(told.contains("nothing: Reading") && !told.contains(TAKING_LONGER), "a read that has only begun does not say that it is slow: {told}");
    // Time goes by, to a little short of the end of the wait: it still says that it reads, and nothing asks again by itself.
    wait(cx, SLOW_AFTER - Duration::from_secs(2));
    let told = said(cx, &workspace);
    assert!(told.contains("nothing: Reading") && !told.contains(TAKING_LONGER), "it is not slow before its time: {told}");
    // Its time is up: the list says so, and has the button that asks again, which asks for the folder once more.
    wait(cx, Duration::from_secs(3));
    let told = said(cx, &workspace);
    assert!(told.contains(&format!("hint: {TAKING_LONGER}")) && told.contains(&format!("button: {RETRY}")), "a read that is slow says so: {told}");
    assert_eq!(crate::read_later::stood::asked(), asked, "and has not asked again by itself");
    click(cx, handle, "", "palette-path-again");
    settle(cx, handle);
    assert!(crate::read_later::stood::asked() > asked, "Try again asks for the folder once more");
    let told = said(cx, &workspace);
    assert!(told.contains("nothing: Reading") && !told.contains(TAKING_LONGER), "and the new read begins as one does: {told}");
}

#[gpui_kit::test]
fn a_window_of_another_computer_does_not_browse_this_macs_disk(cx: &mut TestAppContext) {
    let tree = tree("insert-path-remote");
    let (_guard, handle, workspace) = open(cx, &[&[1]]);
    run(cx, handle, &workspace, |ws, _, _| ws.machine = Some("far".to_string()));
    open_the_list(cx, handle, &workspace);
    type_in_the_field(cx, handle, &workspace, &way(&tree, ""));
    assert!(rows(cx, &workspace).is_empty(), "no row of this Mac's folders is listed in a window of another computer");
}
