//! The two lines of the menu of a session that copy where its work stands (b3718, his A1065a-b; Cursor's Copy list has the branch and the link of the pull request after
//! the ids): `Copy branch` and `Copy pull request link`, through the real input path. Each is offered only where there is something to copy: the branch where the folder of
//! the session is on one, the link where GitHub said the branch has a pull request and gave its link. GitHub is never reached: `gitops::use_gh_in_tests` puts a `gh` of the
//! test's own where the window finds one.

use super::session_archive_tests::{panel, past, point_at, settle};
use super::session_keys_tests::press_key;
use super::*;
use crate::workspace::popover_kit::{click, drawn, spots};
use gpui_kit::{AnyWindowHandle, Entity, TestAppContext};
use std::cell::RefCell;
use std::fs;
use std::rc::Rc;

/// The pull requests that the stand-in `gh` lists: the one of `feat-open` and the newest of the name that was used twice have links, the one of `feat-no-link` has none.
const PRINTED: &str = r#"[
  {"number":7,"headRefName":"feat-open","state":"OPEN","isDraft":false,"url":"https://github.com/o/r/pull/7"},
  {"number":2,"headRefName":"feat-again","state":"CLOSED","isDraft":false,"url":"https://github.com/o/r/pull/2"},
  {"number":9,"headRefName":"feat-again","state":"OPEN","isDraft":false,"url":"https://github.com/o/r/pull/9"},
  {"number":4,"headRefName":"feat-no-link","state":"OPEN","isDraft":false}
]"#;

#[cfg(unix)]
const LISTS: &str = "#!/bin/sh\nD=\"$(dirname \"$0\")\"\ncase \"$1 $2\" in\n  \"pr list\") cat \"$D/prs.json\"; exit 0 ;;\nesac\necho \"stand-in gh: not supported: $*\" >&2\nexit 2\n";
#[cfg(unix)]
const SIGNED_OUT: &str = "#!/bin/sh\necho 'To get started with GitHub CLI, please run:  gh auth login' >&2\nexit 4\n";

// The same two in the words of `cmd` (see `session_prs_tests`): the lines end with `\r\n`.
#[cfg(windows)]
const LISTS: &str = "@echo off\r\nif \"%~1 %~2\"==\"pr list\" goto list\r\n>&2 echo stand-in gh: not supported: %*\r\nexit /b 2\r\n:list\r\ntype \"%~dp0prs.json\"\r\nexit /b 0\r\n";
#[cfg(windows)]
const SIGNED_OUT: &str = "@echo off\r\n>&2 echo To get started with GitHub CLI, please run:  gh auth login\r\nexit /b 4\r\n";

/// A folder that is on `branch`: what the window needs of a repository is the HEAD file.
fn folder_on(dir: &std::path::Path, name: &str, branch: &str) -> std::path::PathBuf {
    let folder = dir.join(name);
    fs::create_dir_all(folder.join(".git")).unwrap();
    fs::write(folder.join(".git/HEAD"), format!("ref: refs/heads/{branch}\n")).unwrap();
    folder
}

/// A session of `folder`.
fn session(id: &str, title: &str, minutes: u64, folder: &std::path::Path) -> sessions::Past {
    sessions::Past { cwd: folder.to_path_buf(), ..past(id, title, minutes) }
}

/// The stand-in `gh`, which says `script_says` to every call.
fn stand_in(dir: &std::path::Path, script_says: &str) -> std::path::PathBuf {
    let bin = dir.join("bin");
    fs::create_dir_all(&bin).unwrap();
    fs::write(bin.join("prs.json"), PRINTED).unwrap();
    super::session_prs_tests::gh_in(&bin, script_says)
}

/// The window has asked and the answers have come back: the frames after it are drawn.
fn after_the_reading(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    for _ in 0..4 {
        cx.executor().advance_clock(Duration::from_secs(1));
        cx.run_until_parked();
        settle(cx, handle);
    }
}

/// Five sessions, newest first: on a branch with a pull request (`feat-open`), on the name that was used twice (`feat-again`), on a branch with none, on a branch whose
/// pull request has no link, and in a folder that is no repository.
fn the_window(cx: &mut TestAppContext, name: &str, says: &str) -> (std::path::PathBuf, crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>) {
    let dir = std::env::temp_dir().join(format!("cursio-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("plain")).unwrap();
    crate::gitops::use_gh_in_tests(Some(stand_in(&dir, says)));
    let list = vec![
        session(&format!("{name}-0"), "Open work", 10, &folder_on(&dir, "a", "feat-open")),
        session(&format!("{name}-1"), "Branch used twice", 20, &folder_on(&dir, "b", "feat-again")),
        session(&format!("{name}-2"), "Plain work", 30, &folder_on(&dir, "c", "no-pull-request")),
        session(&format!("{name}-3"), "No link", 40, &folder_on(&dir, "d", "feat-no-link")),
        session(&format!("{name}-4"), "Not a repository", 50, &dir.join("plain")),
    ];
    let (guard, handle, view) = panel(cx, 244.0, list);
    settle(cx, handle);
    after_the_reading(cx, handle);
    (dir, guard, handle, view)
}

/// The menu of the row at `ix` opened with the pointer on it and a press of its dots, and the names of its lines.
fn menu_of(cx: &mut TestAppContext, handle: AnyWindowHandle, ix: usize) -> Vec<String> {
    point_at(cx, handle, &format!("session-earlier-{ix}"));
    click(cx, handle, "session-", &format!("session-menu-{ix}"));
    cx.executor().run_until_parked();
    drawn(cx, handle, "session-menu-")
}

/// Closes the menu that is open.
fn close_menu(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    press_key(cx, handle, "escape");
    cx.executor().run_until_parked();
}

/// What the shell is told from here on.
fn listen(cx: &mut TestAppContext, view: &Entity<Workspace>) -> Rc<RefCell<Vec<String>>> {
    let told: Rc<RefCell<Vec<String>>> = Rc::default();
    let log = told.clone();
    cx.update(|cx| {
        cx.subscribe(view, move |_, event: &WorkspaceEvent, _| {
            if let WorkspaceEvent::Tell(words) = event {
                log.borrow_mut().push(words.clone());
            }
        })
        .detach();
    });
    told
}

fn clipboard(cx: &mut TestAppContext) -> Option<String> {
    cx.update(|cx| cx.read_from_clipboard().and_then(|item| item.text()))
}

const BRANCH: &str = "session-menu-copy-branch";
const PULL: &str = "session-menu-copy-pull";

#[gpui_kit::test]
fn the_menu_offers_the_branch_where_the_folder_is_on_one_and_the_link_where_the_branch_has_a_pull_request_with_a_link(cx: &mut TestAppContext) {
    let (dir, _guard, handle, _view) = the_window(cx, "copy-where-lines", LISTS);
    // (row, the line that copies the branch, the line that copies the link)
    for (ix, branch, pull) in [(0, true, true), (1, true, true), (2, true, false), (3, true, false), (4, false, false)] {
        let lines = menu_of(cx, handle, ix);
        assert!(lines.iter().any(|name| name == "session-menu-hide"), "the menu of row {ix} is open: {lines:?}");
        assert_eq!(lines.iter().any(|name| name == BRANCH), branch, "row {ix}, the branch: {lines:?}");
        assert_eq!(lines.iter().any(|name| name == PULL), pull, "row {ix}, the link: {lines:?}");
        if branch && pull {
            // They stand with the lines that copy: after the id, and the link under the branch.
            let at = spots(cx, handle, "session-menu-");
            assert!(at["session-menu-copy-id"][1] < at[BRANCH][1] && at[BRANCH][1] < at[PULL][1], "the order of the copy lines: {at:?}");
        }
        close_menu(cx, handle);
    }
    crate::gitops::forget_gh_in_tests();
    let _ = fs::remove_dir_all(dir);
}

#[gpui_kit::test]
fn a_press_of_the_line_puts_the_branch_or_the_link_of_the_newest_pull_request_on_the_clipboard_and_tells_the_shell(cx: &mut TestAppContext) {
    let (dir, _guard, handle, view) = the_window(cx, "copy-where-press", LISTS);
    let told = listen(cx, &view);
    cx.update(|cx| cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string("what was there".to_string())));

    menu_of(cx, handle, 0);
    click(cx, handle, "session-menu-", PULL);
    cx.executor().run_until_parked();
    assert_eq!(clipboard(cx).as_deref(), Some("https://github.com/o/r/pull/7"));

    // The name that was used twice: the link is the newest pull request's.
    menu_of(cx, handle, 1);
    click(cx, handle, "session-menu-", PULL);
    cx.executor().run_until_parked();
    assert_eq!(clipboard(cx).as_deref(), Some("https://github.com/o/r/pull/9"), "the newest pull request of the branch");

    menu_of(cx, handle, 2);
    click(cx, handle, "session-menu-", BRANCH);
    cx.executor().run_until_parked();
    assert_eq!(clipboard(cx).as_deref(), Some("no-pull-request"), "the branch the folder is on, whole");
    assert_eq!(told.borrow().as_slice(), ["Pull request link copied", "Pull request link copied", "Branch copied"]);
    crate::gitops::forget_gh_in_tests();
    let _ = fs::remove_dir_all(dir);
}

#[gpui_kit::test]
fn where_github_cannot_be_asked_the_branch_is_still_there_to_copy_and_the_link_is_not_offered(cx: &mut TestAppContext) {
    let (dir, _guard, handle, _view) = the_window(cx, "copy-where-off", SIGNED_OUT);
    let lines = menu_of(cx, handle, 0);
    assert!(lines.iter().any(|name| name == BRANCH), "a branch is read from the folder and needs no GitHub: {lines:?}");
    assert!(!lines.iter().any(|name| name == PULL), "no pull request is known, so no link is offered: {lines:?}");
    crate::gitops::forget_gh_in_tests();
    let _ = fs::remove_dir_all(dir);
}
