//! The box over a long list of changed files, as the window draws it: it stands over a list of eight files or more, the words narrow the rows and the line under it counts the files that are
//! left out and puts them back, the funnel leaves out the deleted and the test files, the keys walk only the rows that are left, and Escape takes the words out. Nothing here asks git: the
//! window is given the files it would have read.

use super::*;
use crate::disk::Change;
use crate::gitops::{Branch, File, Kind, Status};
use crate::workspace::card::scene_tests::press;
use crate::workspace::door_tests::{quiet_workspace, tab_of};
use crate::workspace::popover_kit::{arrived, click, spots, window};
use crate::workspace::ship;
use gpui_kit::{AnyWindowHandle, Entity, TestAppContext};
use std::time::{Duration, Instant};

const ROOT: &str = "/tmp/changes-filter-window";
const HEAD: &str = "0123456789abcdef";

/// Ten files: two of them deleted, two of them tests, three of them under a folder named `chat`.
const FILES: [(&str, Kind); 10] = [
    ("Cargo.toml", Kind::Modified),
    ("README.md", Kind::Modified),
    ("docs/old.md", Kind::Deleted),
    ("src/app.rs", Kind::Modified),
    ("src/chat/view.rs", Kind::Modified),
    ("src/chat/view_test.rs", Kind::Modified),
    ("src/gone.rs", Kind::Deleted),
    ("src/keymap.rs", Kind::Modified),
    ("src/theme.rs", Kind::Modified),
    ("tests/chat.rs", Kind::Modified),
];

/// A window whose Changes view lists the first `count` of `FILES`, changed and not staged, as if git had just said so (what it says is believed for an hour, so that nothing is asked of git while
/// the test runs).
fn with_files(count: usize) -> impl FnOnce(&mut Window, &mut Context<Workspace>) -> Workspace {
    with_files_at(count, PathBuf::from(ROOT))
}

/// The same window for the project at `root`, which may be a folder that has a CODEOWNERS file.
fn with_files_at(count: usize, root: PathBuf) -> impl FnOnce(&mut Window, &mut Context<Workspace>) -> Workspace {
    move |window, cx| {
        crate::app::bind_keys(cx);
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[1], "main", window, cx);
        ws.files.following = ws.current_directory(cx);
        let mut tree = files::Tree::far(root.clone());
        let changes: Vec<Change> = FILES[..count].iter().map(|(path, _)| Change { path: path.to_string(), mark: files::Mark::Modified, from: None }).collect();
        let status_files: Vec<File> =
            FILES[..count].iter().map(|(path, kind)| File { path: path.to_string(), from: None, index: None, worktree: Some(*kind), conflict: None, untracked: false }).collect();
        let counts = changes.iter().map(|change| (change.path.clone(), diff::Count { added: 3, removed: 1, binary: false })).collect();
        tree.set_changes(changes.clone());
        ws.files.tree = Some(tree);
        ws.files.open = true;
        ws.files.card.view = View::Changes;
        ws.files.card.counted = Some(Counted::new(root.clone(), changes.clone(), counts));
        let branch = Branch { name: Some("main".to_string()), oid: Some(HEAD.to_string()), upstream: None, ahead: 0, behind: 0 };
        let later = Instant::now() + Duration::from_secs(3600);
        ws.files.card.ship.read = Some(ship::Read { root, status: Status { branch, files: status_files, more: 0 }, branch_changes: None, at: later, of: changes, settled: Vec::new() });
        ws.files.card.ship.reading = None;
        ws
    }
}

/// The rows of the list that a frame drew (`change-0`, `change-1`, ...), not the parts of a row.
fn rows_listed(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Vec<String> {
    spots(cx, handle, "change-")
        .into_keys()
        .filter(|name| name.strip_prefix("change-").is_some_and(|rest| !rest.is_empty() && rest.chars().all(|letter| letter.is_ascii_digit())))
        .collect()
}

/// Words typed into the box as the input method would deliver them.
fn type_in_the_box(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>, text: &str) {
    let field = view.read_with(cx, |ws, _| ws.files.card.changes_filter.field.clone()).expect("the box is made while the panel is open");
    cx.update_window(handle, |_, window, cx| field.update(cx, |field, cx| field.type_text(text, window, cx))).expect("the window is open");
    cx.run_until_parked();
}

/// The paths of the rows that the keys walk, in their order.
fn walked(cx: &mut TestAppContext, view: &Entity<Workspace>) -> Vec<String> {
    view.read_with(cx, |ws, _| ws.ship_visual_rows().into_iter().map(|row| row.file.path).collect())
}

fn hidden_and_total(cx: &mut TestAppContext, view: &Entity<Workspace>) -> (usize, usize) {
    view.read_with(cx, |ws, _| ws.files.card.changes_filter.drawn.get())
}

#[gpui_kit::test]
fn a_list_of_eight_files_or_more_has_the_box_over_it(cx: &mut TestAppContext) {
    let (_guard, handle, view) = window(cx, with_files(FILES.len()));
    arrived(cx, handle, "changes-");
    let names = spots(cx, handle, "changes-filter");
    assert!(names.contains_key("changes-filter") && names.contains_key("changes-filter-funnel"), "the box and its funnel are drawn: {names:?}");
    assert!(!names.contains_key("changes-filter-banner") && !names.contains_key("changes-filter-clear"), "nothing is typed and nothing is left out: {names:?}");
    assert_eq!(rows_listed(cx, handle).len(), FILES.len(), "every file has its row");
    assert_eq!(hidden_and_total(cx, &view), (0, FILES.len()));
    // The box stands over the list and not in it: the list takes the typed letters for its own walk, so a field inside it would never be typed in.
    assert!(names["changes-filter"][1] < spots(cx, handle, "changes-scope")["changes-scope"][1], "over the scope line, which is the first thing in the list: {names:?}");
}

#[gpui_kit::test]
fn a_short_list_has_no_box_over_it(cx: &mut TestAppContext) {
    let (_guard, handle, _view) = window(cx, with_files(3));
    arrived(cx, handle, "changes-");
    assert!(spots(cx, handle, "changes-filter").is_empty(), "three files need no box");
    assert_eq!(rows_listed(cx, handle).len(), 3);
}

#[gpui_kit::test]
fn words_narrow_the_rows_and_the_line_under_the_box_counts_what_is_left_out_and_puts_it_back(cx: &mut TestAppContext) {
    let (_guard, handle, view) = window(cx, with_files(FILES.len()));
    arrived(cx, handle, "changes-");
    type_in_the_box(cx, handle, &view, "chat");
    assert_eq!(rows_listed(cx, handle).len(), 3, "the three files that have `chat` in their path");
    assert_eq!(hidden_and_total(cx, &view), (7, 10), "seven of ten are left out");
    let names = spots(cx, handle, "changes-filter");
    assert!(names.contains_key("changes-filter-banner") && names.contains_key("changes-filter-reset") && names.contains_key("changes-filter-clear"), "{names:?}");
    assert_eq!(walked(cx, &view), vec!["src/chat/view.rs", "src/chat/view_test.rs", "tests/chat.rs"], "the keys walk what is left, in the order it is drawn");

    // A second word narrows it further.
    type_in_the_box(cx, handle, &view, " test");
    assert_eq!(walked(cx, &view), vec!["src/chat/view_test.rs", "tests/chat.rs"]);
    assert_eq!(rows_listed(cx, handle).len(), 2);

    click(cx, handle, "changes-filter", "changes-filter-reset");
    assert_eq!(rows_listed(cx, handle).len(), FILES.len(), "Reset lists every file again");
    let (typed, hidden) = view.read_with(cx, |ws, cx| {
        let filter = &ws.files.card.changes_filter;
        (filter.field.as_ref().map(|field| field.read(cx).text().to_string()).unwrap_or_default(), filter.drawn.get().0)
    });
    assert!(typed.is_empty() && hidden == 0, "the box is empty and nothing is left out: {typed:?}, {hidden}");
    assert!(!spots(cx, handle, "changes-filter").contains_key("changes-filter-banner"), "the line is gone with what it counted");
}

#[gpui_kit::test]
fn the_funnel_leaves_out_the_deleted_files_and_the_test_files_and_a_second_press_lists_them_again(cx: &mut TestAppContext) {
    let (_guard, handle, view) = window(cx, with_files(FILES.len()));
    arrived(cx, handle, "changes-");
    click(cx, handle, "changes-filter", "changes-filter-funnel");
    let names = spots(cx, handle, "changes-filter");
    for line in ["changes-filter-show", "changes-filter-deleted", "changes-filter-viewed", "changes-filter-tests"] {
        assert!(names.contains_key(line), "the menu has the line {line}: {names:?}");
    }

    click(cx, handle, "changes-filter", "changes-filter-deleted");
    assert_eq!(rows_listed(cx, handle).len(), 8, "the two deleted files are out");
    assert_eq!(hidden_and_total(cx, &view), (2, 10));
    assert!(!walked(cx, &view).iter().any(|path| path == "src/gone.rs" || path == "docs/old.md"));
    assert!(!spots(cx, handle, "changes-filter").contains_key("changes-filter-deleted"), "the choice shuts the menu");

    click(cx, handle, "changes-filter", "changes-filter-funnel");
    click(cx, handle, "changes-filter", "changes-filter-tests");
    assert_eq!(rows_listed(cx, handle).len(), 6, "the two test files go too");
    assert_eq!(hidden_and_total(cx, &view), (4, 10));
    let walk = walked(cx, &view);
    assert!(!walk.iter().any(|path| path == "tests/chat.rs" || path == "src/chat/view_test.rs"), "{walk:?}");

    click(cx, handle, "changes-filter", "changes-filter-reset");
    assert_eq!(rows_listed(cx, handle).len(), FILES.len());
}

#[gpui_kit::test]
fn files_that_the_filter_left_out_are_not_an_empty_list_and_the_words_can_be_taken_back(cx: &mut TestAppContext) {
    let (_guard, handle, view) = window(cx, with_files(FILES.len()));
    arrived(cx, handle, "changes-");
    type_in_the_box(cx, handle, &view, "zzz");
    assert!(rows_listed(cx, handle).is_empty());
    let names = spots(cx, handle, "state-changes");
    assert!(names.contains_key("state-changes-filtered"), "the panel says that no file matches, not that nothing changed: {names:?}");
    assert!(!names.contains_key("state-changes-empty"), "{names:?}");
    assert_eq!(hidden_and_total(cx, &view), (10, 10));
    // Mended to the NEW fact: the way back over the empty list is the one step of its sentence (`changes-reset-filter`), and the note over the files, which had a button of its own for the same thing,
    // is not drawn beside it.
    let names = spots(cx, handle, "changes-");
    assert!(names.contains_key("changes-filter") && names.contains_key("changes-reset-filter"), "the box and its way back stay over the empty list: {names:?}");
    assert!(!names.contains_key("changes-filter-reset") && !names.contains_key("changes-filter-banner"), "and the way back is not offered twice: {names:?}");
    assert!(walked(cx, &view).is_empty(), "no row to walk");

    click(cx, handle, "changes-filter", "changes-filter-clear");
    assert_eq!(rows_listed(cx, handle).len(), FILES.len(), "the cross of the box takes the words out");

    type_in_the_box(cx, handle, &view, "zzz");
    assert!(rows_listed(cx, handle).is_empty());
    click(cx, handle, "changes-", "changes-reset-filter");
    assert_eq!(rows_listed(cx, handle).len(), FILES.len(), "the step of the empty list lists every file again");
}

#[gpui_kit::test]
fn escape_takes_the_words_out_and_then_gives_the_keyboard_back_and_return_goes_on_to_the_files(cx: &mut TestAppContext) {
    let (_guard, handle, view) = window(cx, with_files(FILES.len()));
    arrived(cx, handle, "changes-");
    let in_the_box = |cx: &mut TestAppContext| {
        cx.update_window(handle, |_, window, cx| view.read(cx).files.card.changes_filter.field.as_ref().is_some_and(|field| field.read(cx).focus.is_focused(window))).unwrap()
    };
    click(cx, handle, "changes-filter", "changes-filter");
    assert!(in_the_box(cx), "a press on the box gives it the keyboard");
    type_in_the_box(cx, handle, &view, "chat");
    assert_eq!(rows_listed(cx, handle).len(), 3);

    press(cx, handle, "escape");
    assert_eq!(rows_listed(cx, handle).len(), FILES.len(), "the first Escape takes the words out");
    assert!(in_the_box(cx), "and the keyboard stays where it is");
    press(cx, handle, "escape");
    assert!(!in_the_box(cx), "the second gives the keyboard back to the pane");

    click(cx, handle, "changes-filter", "changes-filter");
    type_in_the_box(cx, handle, &view, "keymap");
    press(cx, handle, "enter");
    let on_the_list = cx.update_window(handle, |_, window, cx| view.read(cx).card_stop_handle("changes-list", cx).is_focused(window)).unwrap();
    assert!(on_the_list, "Return goes on to the files that are left");
    assert_eq!(walked(cx, &view), vec!["src/keymap.rs"]);
}

#[gpui_kit::test]
fn the_owners_of_the_files_are_in_the_funnel_and_a_choice_keeps_their_files_only(cx: &mut TestAppContext) {
    let root = std::env::temp_dir().join(format!("cursio-changes-owners-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join(".github")).unwrap();
    std::fs::write(root.join(".github/CODEOWNERS"), "* @core\n/tests/ @qa\n/src/chat/ @chat-team\n").unwrap();
    let (_guard, handle, view) = window(cx, with_files_at(FILES.len(), root.clone()));
    arrived(cx, handle, "changes-");
    click(cx, handle, "changes-filter", "changes-filter-funnel");
    let names = spots(cx, handle, "changes-filter");
    assert!(names.contains_key("changes-filter-owner-caption"), "the project names owners, so the menu has a caption for them: {names:?}");
    // Seven files are @core's, two the chat team's and one the QA's: the most first.
    for line in ["changes-filter-owner-0", "changes-filter-owner-1", "changes-filter-owner-2"] {
        assert!(names.contains_key(line), "{line} is listed: {names:?}");
    }
    assert!(!names.contains_key("changes-filter-owner-3"), "three owners are named: {names:?}");

    click(cx, handle, "changes-filter", "changes-filter-owner-2");
    assert_eq!(walked(cx, &view), vec!["tests/chat.rs"], "the files of @qa");
    assert_eq!(hidden_and_total(cx, &view), (9, 10));
    click(cx, handle, "changes-filter", "changes-filter-funnel");
    click(cx, handle, "changes-filter", "changes-filter-owner-1");
    assert_eq!(walked(cx, &view), vec!["src/chat/view.rs", "src/chat/view_test.rs", "tests/chat.rs"], "two owners: the files of either");

    click(cx, handle, "changes-filter", "changes-filter-reset");
    assert_eq!(rows_listed(cx, handle).len(), FILES.len(), "Reset lists every owner's files again");
    let _ = std::fs::remove_dir_all(&root);
}

#[gpui_kit::test]
fn another_project_starts_whole_and_the_first_is_as_it_was_left_when_the_person_comes_back_to_it(cx: &mut TestAppContext) {
    let (_guard, handle, view) = window(cx, with_files(FILES.len()));
    arrived(cx, handle, "changes-");
    type_in_the_box(cx, handle, &view, "chat");
    view.update(cx, |ws, cx| ws.changes_filter_flip(Hideable::Deleted, cx));
    cx.run_until_parked();
    assert_eq!(rows_listed(cx, handle).len(), 3);

    // Another project in front: what was asked of the first means nothing to it.
    view.update(cx, |ws, cx| {
        ws.files.tree = Some(files::Tree::far(PathBuf::from("/tmp/changes-filter-other")));
        cx.notify();
    });
    cx.run_until_parked();
    spots(cx, handle, "changes-");
    let (words, deleted, typed) = view.read_with(cx, |ws, cx| {
        let filter = &ws.files.card.changes_filter;
        (filter.words.clone(), filter.hide_deleted, filter.field.as_ref().map(|field| field.read(cx).text().to_string()).unwrap_or_default())
    });
    assert!(words.is_empty() && !deleted && typed.is_empty(), "the other project's list starts whole: {words:?}, {deleted}, {typed:?}");
    assert_eq!(view.read_with(cx, |ws, _| ws.files.card.changes_filter.away.len()), 1, "the first project is put away with what was asked of it");

    // Back to the first: its words and its switch are there again.
    view.update(cx, |ws, cx| {
        ws.files.tree = Some(files::Tree::far(PathBuf::from(ROOT)));
        cx.notify();
    });
    cx.run_until_parked();
    spots(cx, handle, "changes-");
    let (words, deleted, typed) = view.read_with(cx, |ws, cx| {
        let filter = &ws.files.card.changes_filter;
        (filter.words.clone(), filter.hide_deleted, filter.field.as_ref().map(|field| field.read(cx).text().to_string()).unwrap_or_default())
    });
    assert_eq!((words, deleted, typed.as_str()), (vec!["chat".to_string()], true, "chat"));
    assert!(view.read_with(cx, |ws, _| ws.files.card.changes_filter.away.is_empty()), "nothing is kept away for the project in front");
}
