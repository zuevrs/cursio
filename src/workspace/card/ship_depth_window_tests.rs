//! The stashes, the tags and the history of a file in the foot of the Changes panel, as the window draws them (`card/ship_depth.rs`, `card/ship_tags.rs`,
//! `card/ship_history.rs`): the quiet row with the count of the stashes, the list under it, the menu of one, the question that Drop asks, the lines of the
//! menu behind the three dots, the section of the tags with the question that Delete asks, and the commits that touched one file. Nothing here asks git:
//! the window is given the lists it would have read, and a press that would run a command is not made.

use super::*;
use crate::disk::Change;
use crate::gitops::{Branch, Commit, File, FileCommit, Kind, Status, Tag};
use crate::workspace::card::scene_tests::press;
use crate::workspace::door_tests::{quiet_workspace, tab_of};
use crate::workspace::popover_kit::{arrived, click, spots, window};
use gpui_kit::TestAppContext;

const ROOT: &str = "/tmp/ship-depth-window";
const HEAD: &str = "0123456789abcdef";

fn stash(index: usize, words: &str) -> Stash {
    let oid = format!("{index:0>2}abcdef0123456789");
    Stash { index, short: oid.chars().take(7).collect(), oid, message: format!("On main: {words}"), branch: Some("main".to_string()), time: 1_700_000_000 }
}

/// A window whose Changes view lists two files that are changed and not staged, with `stashes` under the commit box as if git had just said so (what
/// it says is believed for an hour, so that nothing is asked of git while the test runs).
pub(super) fn with_stashes(said: Result<Vec<Stash>, gitops::Error>) -> impl FnOnce(&mut Window, &mut Context<Workspace>) -> Workspace {
    move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[1], "main", window, cx);
        ws.files.following = ws.current_directory(cx);
        let root = PathBuf::from(ROOT);
        let mut tree = files::Tree::far(root.clone());
        let changes: Vec<Change> = (0..2).map(|ix| Change { path: format!("src/mod_{ix}.rs"), mark: files::Mark::Modified, from: None }).collect();
        let status_files: Vec<File> = changes
            .iter()
            .map(|change| File { path: change.path.clone(), from: None, index: None, worktree: Some(Kind::Modified), conflict: None, untracked: false })
            .collect();
        let counts = changes.iter().map(|change| (change.path.clone(), diff::Count { added: 3, removed: 1, binary: false })).collect();
        tree.set_changes(changes.clone());
        ws.files.tree = Some(tree);
        ws.files.open = true;
        ws.files.card.view = View::Changes;
        ws.files.card.counted = Some(Counted::new(root.clone(), changes.clone(), counts));
        let branch = Branch { name: Some("main".to_string()), oid: Some(HEAD.to_string()), upstream: None, ahead: 0, behind: 0 };
        let later = Instant::now() + Duration::from_secs(3600);
        ws.files.card.ship.read = Some(ship::Read { root: root.clone(), status: Status { branch, files: status_files, more: 0 }, branch_changes: None, at: later, of: changes, settled: Vec::new() });
        ws.files.card.ship.reading = None;
        ws.files.card.ship.depth.stashes = Some(Listed { root, key: (Some(HEAD.to_string()), 2), at: later, said });
        ws
    }
}

fn asking(cx: &mut TestAppContext, view: &gpui_kit::Entity<Workspace>) -> bool {
    view.read_with(cx, |ws, _| ws.files.card.ship.depth.asking())
}

#[gpui_kit::test]
fn the_row_of_the_stashes_says_how_many_there_are_and_a_press_lists_them_and_a_second_puts_them_away(cx: &mut TestAppContext) {
    let (_guard, handle, _view) = window(cx, with_stashes(Ok(vec![stash(0, "login"), stash(1, "wip")])));
    arrived(cx, handle, "ship-");
    let names = spots(cx, handle, "ship-stash");
    assert!(names.contains_key("ship-stashes"), "the quiet row is drawn: {names:?}");
    assert!(!names.keys().any(|name| name.starts_with("ship-stash-")), "it is closed, so no stash is listed yet: {names:?}");
    click(cx, handle, "ship-stash", "ship-stashes");
    let names = spots(cx, handle, "ship-stash");
    assert!(names.contains_key("ship-stash-0") && names.contains_key("ship-stash-1"), "a press lists them: {names:?}");
    // They are in the order git gave them, the newest on top, and each row is as wide as the row over them.
    assert!(names["ship-stash-0"][1] < names["ship-stash-1"][1], "{names:?}");
    click(cx, handle, "ship-stash", "ship-stashes");
    let names = spots(cx, handle, "ship-stash");
    assert!(names.contains_key("ship-stashes") && !names.contains_key("ship-stash-0"), "a second press puts the list away: {names:?}");
}

#[gpui_kit::test]
fn a_project_with_no_stash_has_no_row_and_neither_has_one_whose_list_could_not_be_read(cx: &mut TestAppContext) {
    let (_guard, handle, view) = window(cx, with_stashes(Ok(Vec::new())));
    assert!(spots(cx, handle, "ship-stash").is_empty(), "nothing is drawn while there is nothing to say");
    view.update(cx, |ws, _| {
        let listed = ws.files.card.ship.depth.stashes.as_mut().expect("the list is there");
        listed.said = Err(gitops::Error::NotARepo);
    });
    assert!(spots(cx, handle, "ship-stash").is_empty(), "a list that could not be read is no row: a Cursio on another computer may not know the word");
}

#[gpui_kit::test]
fn drop_asks_once_and_escape_or_keep_it_leaves_the_stash_in_the_list(cx: &mut TestAppContext) {
    let (_guard, handle, view) = window(cx, with_stashes(Ok(vec![stash(0, "login")])));
    arrived(cx, handle, "ship-");
    click(cx, handle, "ship-stash", "ship-stashes");
    // A press on a stash opens its menu: Apply, and Drop with its three dots, which asks.
    click(cx, handle, "ship-stash", "ship-stash-0");
    arrived(cx, handle, "ship-stash");
    let names = spots(cx, handle, "ship-stash");
    assert!(names.contains_key("ship-stash-apply") && names.contains_key("ship-stash-drop"), "the menu of the stash: {names:?}");
    click(cx, handle, "ship-stash", "ship-stash-drop");
    let names = spots(cx, handle, "ship-stash");
    assert!(names.contains_key("ship-stash-drop-yes") && names.contains_key("ship-stash-drop-no"), "the question is asked, and nothing is done yet: {names:?}");
    assert!(asking(cx, &view));
    assert!(view.read_with(cx, |ws, _| ws.files.card.ship.busy.is_none()), "nothing was run by the question");
    // Escape answers it.
    press(cx, handle, "escape");
    assert!(!asking(cx, &view), "Escape put the question away");
    assert!(spots(cx, handle, "ship-stash-drop-").is_empty());
    // Asked again, and this time answered by Keep it.
    click(cx, handle, "ship-stash", "ship-stash-0");
    arrived(cx, handle, "ship-stash");
    click(cx, handle, "ship-stash", "ship-stash-drop");
    assert!(asking(cx, &view));
    click(cx, handle, "ship-stash", "ship-stash-drop-no");
    assert!(!asking(cx, &view), "Keep it put the question away");
    assert!(view.read_with(cx, |ws, _| ws.files.card.ship.depth.stashes.as_ref().is_some_and(|listed| listed.said.as_ref().is_ok_and(|all| all.len() == 1))), "the stash is in the list");
}

#[gpui_kit::test]
fn the_menu_behind_the_three_dots_has_the_line_that_puts_the_changes_aside(cx: &mut TestAppContext) {
    let (_guard, handle, _view) = window(cx, with_stashes(Ok(Vec::new())));
    arrived(cx, handle, "ship-");
    click(cx, handle, "ship-more", "ship-more");
    arrived(cx, handle, "ship-");
    let names = spots(cx, handle, "ship-");
    assert!(names.contains_key("ship-stash-save"), "the line is in the menu while files have changed: {names:?}");
    // It stands with the other things that are done to the commits, before the one that asks twice.
    assert!(names["ship-stash-save"][1] < names["ship-force"][1], "{names:?}");
}

fn tag(name: &str, here: bool) -> Tag {
    let oid = format!("{name:0<40}");
    Tag { name: name.to_string(), short: oid.chars().take(7).collect(), oid, annotated: false, subject: "A commit".to_string(), time: 1_700_000_000, here }
}

/// The same window with the tags under the commit's, as if git had just said them (believed for an hour, so nothing is asked while the test runs).
fn with_tags(said: Result<Vec<Tag>, gitops::Error>) -> impl FnOnce(&mut Window, &mut Context<Workspace>) -> Workspace {
    move |window, cx| {
        let mut ws = with_stashes(Ok(Vec::new()))(window, cx);
        let later = Instant::now() + Duration::from_secs(3600);
        ws.files.card.ship.depth.tags.list = Some(Listed { root: PathBuf::from(ROOT), key: (Some(HEAD.to_string()), 2), at: later, said });
        ws
    }
}

#[gpui_kit::test]
fn the_line_tags_of_the_menu_opens_the_section_with_its_field_and_the_tags_and_the_line_again_puts_it_away(cx: &mut TestAppContext) {
    let (_guard, handle, view) = window(cx, with_tags(Ok(vec![tag("v2", true), tag("v1", false)])));
    arrived(cx, handle, "ship-");
    assert!(spots(cx, handle, "ship-tag").is_empty(), "closed, nothing of the tags is drawn");
    click(cx, handle, "ship-more", "ship-more");
    arrived(cx, handle, "ship-");
    let names = spots(cx, handle, "ship-tags");
    assert!(names.contains_key("ship-tags"), "the line is in the menu: {names:?}");
    click(cx, handle, "ship-tags", "ship-tags");
    let names = spots(cx, handle, "ship-tag");
    assert!(names.contains_key("ship-tag-input") && names.contains_key("ship-tag-0") && names.contains_key("ship-tag-1"), "the field and the list: {names:?}");
    assert!(names["ship-tag-0"][1] < names["ship-tag-1"][1], "they are in the order git gave them, the newest on top: {names:?}");
    assert!(view.read_with(cx, |ws, _| ws.files.card.ship.depth.tags.open));
    // The line again puts the section away.
    click(cx, handle, "ship-more", "ship-more");
    arrived(cx, handle, "ship-");
    click(cx, handle, "ship-tags", "ship-tags");
    assert!(spots(cx, handle, "ship-tag").is_empty(), "the section is put away");
}

#[gpui_kit::test]
fn a_project_with_no_tag_lists_none_and_neither_does_one_whose_list_could_not_be_read(cx: &mut TestAppContext) {
    let (_guard, handle, view) = window(cx, with_tags(Ok(Vec::new())));
    view.update(cx, |ws, _| ws.files.card.ship.depth.tags.open = true);
    assert!(!spots(cx, handle, "ship-tag").contains_key("ship-tag-0"), "no tag, no row");
    view.update(cx, |ws, _| {
        let listed = ws.files.card.ship.depth.tags.list.as_mut().expect("the list is there");
        listed.said = Err(gitops::Error::NotARepo);
    });
    assert!(!spots(cx, handle, "ship-tag").contains_key("ship-tag-0"), "an error is told in words and lists nothing");
}

#[gpui_kit::test]
fn delete_asks_once_and_escape_or_keep_it_leaves_the_tag_in_the_list(cx: &mut TestAppContext) {
    let (_guard, handle, view) = window(cx, with_tags(Ok(vec![tag("v1", true)])));
    arrived(cx, handle, "ship-");
    click(cx, handle, "ship-more", "ship-more");
    arrived(cx, handle, "ship-");
    click(cx, handle, "ship-tags", "ship-tags");
    // A press on a tag opens its menu: its name can be copied, and Delete asks.
    click(cx, handle, "ship-tag", "ship-tag-0");
    arrived(cx, handle, "ship-tag");
    let names = spots(cx, handle, "ship-tag");
    assert!(names.contains_key("ship-tag-copy") && names.contains_key("ship-tag-delete"), "the menu of the tag: {names:?}");
    click(cx, handle, "ship-tag", "ship-tag-delete");
    let names = spots(cx, handle, "ship-tag");
    assert!(names.contains_key("ship-tag-delete-yes") && names.contains_key("ship-tag-delete-no"), "the question is asked and nothing is done yet: {names:?}");
    assert!(asking(cx, &view));
    assert!(view.read_with(cx, |ws, _| ws.files.card.ship.busy.is_none()), "nothing was run by the question");
    press(cx, handle, "escape");
    assert!(!asking(cx, &view), "Escape put the question away");
    assert!(spots(cx, handle, "ship-tag-delete-").is_empty());
    // Asked again, and this time answered by Keep it.
    click(cx, handle, "ship-tag", "ship-tag-0");
    arrived(cx, handle, "ship-tag");
    click(cx, handle, "ship-tag", "ship-tag-delete");
    assert!(asking(cx, &view));
    click(cx, handle, "ship-tag", "ship-tag-delete-no");
    assert!(!asking(cx, &view), "Keep it put the question away");
    assert!(view.read_with(cx, |ws, _| ws.files.card.ship.depth.tags.list.as_ref().is_some_and(|listed| listed.said.as_ref().is_ok_and(|all| all.len() == 1))), "the tag is in the list");
}

fn commit(ix: usize, subject: &str, path: &str) -> FileCommit {
    let oid = format!("{ix:0>2}abcdef0123456789");
    FileCommit { commit: Commit { short: oid.chars().take(7).collect(), oid, subject: subject.to_string(), author: "Ann".to_string(), time: 1_700_000_000 }, path: path.to_string() }
}

/// The same window with the history of `src/mod_0.rs` open in the foot, as if git had just said it (`commits` none is a history that is still being asked for).
fn with_history(commits: Option<Result<Vec<FileCommit>, gitops::Error>>) -> impl FnOnce(&mut Window, &mut Context<Workspace>) -> Workspace {
    move |window, cx| {
        let mut ws = with_stashes(Ok(Vec::new()))(window, cx);
        ws.files.card.ship.depth.history = Some(super::super::ship_history::History { root: PathBuf::from(ROOT), rel: "src/mod_0.rs".to_string(), commits, reading: None });
        ws
    }
}

#[gpui_kit::test]
fn the_history_of_a_file_lists_its_commits_the_newest_on_top_and_close_puts_it_away(cx: &mut TestAppContext) {
    let all = vec![commit(0, "Mend the login", "src/mod_0.rs"), commit(1, "Start the module", "src/old.rs")];
    let (_guard, handle, view) = window(cx, with_history(Some(Ok(all))));
    arrived(cx, handle, "ship-");
    let names = spots(cx, handle, "ship-history");
    assert!(names.contains_key("ship-history-0") && names.contains_key("ship-history-1") && names.contains_key("ship-history-close"), "the commits and Close: {names:?}");
    assert!(names["ship-history-0"][1] < names["ship-history-1"][1], "they are in the order git gave them, the newest on top: {names:?}");
    click(cx, handle, "ship-history", "ship-history-close");
    assert!(spots(cx, handle, "ship-history").is_empty(), "Close put the section away");
    assert!(view.read_with(cx, |ws, _| ws.files.card.ship.depth.history.is_none()));
}

#[gpui_kit::test]
fn a_history_still_being_asked_for_or_empty_or_not_read_lists_no_commit_and_keeps_its_close(cx: &mut TestAppContext) {
    let (_guard, handle, view) = window(cx, with_history(None));
    arrived(cx, handle, "ship-");
    for commits in [None, Some(Ok(Vec::new())), Some(Err(gitops::Error::NotARepo))] {
        view.update(cx, |ws, _| ws.files.card.ship.depth.history.as_mut().expect("the history is open").commits = commits);
        let names = spots(cx, handle, "ship-history");
        assert!(names.contains_key("ship-history-close") && !names.contains_key("ship-history-0"), "no commit to list, and a way to put the words away: {names:?}");
    }
}
