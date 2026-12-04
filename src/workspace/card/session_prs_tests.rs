//! The state of the pull request of a session's branch, through the real input path: the word on its row, and the funnel's lines that list the sessions in a
//! state. GitHub is never reached: `gitops::use_gh_in_tests` puts a `gh` of the test's own where the window finds one, and the folders are the places that
//! `branch_of` reads a HEAD in. What `gh` printed is read by `gitops::pulls`, with its own tests; these say that the window asks once for each project, shows
//! what came back, and says nothing where nothing came.

use super::session_archive_tests::{described, line_of, panel, past, settle};
use super::*;
use crate::workspace::popover_kit::{click, drawn};
use gpui_kit::{AnyWindowHandle, Entity, TestAppContext};
use std::fs;

/// The pull requests that the stand-in `gh` lists, as `gh pr list --json` prints them.
const PRINTED: &str = r#"[
  {"number":7,"headRefName":"feat-open","state":"OPEN","isDraft":false},
  {"number":8,"headRefName":"feat-draft","state":"OPEN","isDraft":true},
  {"number":5,"headRefName":"feat-merged","state":"MERGED","isDraft":false},
  {"number":3,"headRefName":"feat-closed","state":"CLOSED","isDraft":false},
  {"number":2,"headRefName":"feat-again","state":"CLOSED","isDraft":false},
  {"number":9,"headRefName":"feat-again","state":"OPEN","isDraft":false}
]"#;

/// A folder that is on `branch`: what `branch_of` needs of a repository is the HEAD file.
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

/// The stand-in `gh`: it lists `PRINTED` for `pr list` and keeps each call it gets; the folder it stands in is the test's own.
fn stand_in(dir: &std::path::Path, script_says: &str) -> std::path::PathBuf {
    let bin = dir.join("bin");
    fs::create_dir_all(&bin).unwrap();
    fs::write(bin.join("prs.json"), PRINTED).unwrap();
    gh_in(&bin, script_says)
}

/// The program of a stand-in `gh` in `bin`, which says what `script` says: a shell script on a Unix, and on a Windows, which has no `sh`, a `.cmd` (a program is found there by the endings of `PATHEXT`).
/// The other two files of the window's tests that have a `gh` of their own use this one.
pub(super) fn gh_in(bin: &std::path::Path, script: &str) -> std::path::PathBuf {
    #[cfg(unix)]
    {
        crate::testkit::stage::executable(&bin.join("gh"), script)
    }
    #[cfg(windows)]
    {
        let program = bin.join("gh.cmd");
        fs::write(&program, script).unwrap();
        program
    }
}

#[cfg(unix)]
const LISTS: &str = "#!/bin/sh\nD=\"$(dirname \"$0\")\"\necho \"$*\" >> \"$D/calls\"\ncase \"$1 $2\" in\n  \"pr list\") cat \"$D/prs.json\"; exit 0 ;;\nesac\necho \"stand-in gh: not supported: $*\" >&2\nexit 2\n";
#[cfg(unix)]
const SIGNED_OUT: &str = "#!/bin/sh\nD=\"$(dirname \"$0\")\"\necho \"$*\" >> \"$D/calls\"\necho 'To get started with GitHub CLI, please run:  gh auth login' >&2\nexit 4\n";

// The same two in the words of `cmd`, which a Windows runs a `.cmd` with: the call is put at the end of `calls` (the redirection stands first on its line, because `echo 12>>file` reads the `2` as the number
// of a stream), `pr list` prints the file, and the lines end with `\r\n`, because `cmd` can miss the label of a `goto` in a file whose lines end with a bare `\n`.
#[cfg(windows)]
const LISTS: &str = "@echo off\r\n>>\"%~dp0calls\" echo %*\r\nif \"%~1 %~2\"==\"pr list\" goto list\r\n>&2 echo stand-in gh: not supported: %*\r\nexit /b 2\r\n:list\r\ntype \"%~dp0prs.json\"\r\nexit /b 0\r\n";
#[cfg(windows)]
const SIGNED_OUT: &str = "@echo off\r\n>>\"%~dp0calls\" echo %*\r\n>&2 echo To get started with GitHub CLI, please run:  gh auth login\r\nexit /b 4\r\n";

fn calls_of(dir: &std::path::Path) -> Vec<String> {
    fs::read_to_string(dir.join("bin/calls")).unwrap_or_default().lines().map(str::to_string).collect()
}

/// The window has asked and the answers have come back: the frames after it are drawn.
fn after_the_reading(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    for _ in 0..4 {
        cx.executor().advance_clock(Duration::from_secs(1));
        cx.run_until_parked();
        settle(cx, handle);
    }
}

fn the_window(cx: &mut TestAppContext, name: &str, says: &str) -> (std::path::PathBuf, crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>) {
    let dir = std::env::temp_dir().join(format!("cursio-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    crate::testkit::gitops::use_gh_in_tests(Some(stand_in(&dir, says)));
    let a = folder_on(&dir, "a", "feat-open");
    let list = vec![
        session(&format!("{name}-1"), "Add the parser", 10, &a),
        session(&format!("{name}-2"), "Fix the printer", 20, &a),
        session(&format!("{name}-3"), "Draft the plan", 30, &folder_on(&dir, "b", "feat-draft")),
        session(&format!("{name}-4"), "Ship the docs", 40, &folder_on(&dir, "c", "feat-merged")),
        session(&format!("{name}-5"), "Drop the idea", 50, &folder_on(&dir, "d", "feat-closed")),
        session(&format!("{name}-6"), "Branch used twice", 60, &folder_on(&dir, "e", "feat-again")),
        session(&format!("{name}-7"), "Plain work", 70, &folder_on(&dir, "f", "no-pull-request")),
    ];
    let (guard, handle, view) = panel(cx, 244.0, list);
    (dir, guard, handle, view)
}

#[gpui_kit::test]
fn a_row_says_the_state_of_the_pull_request_of_its_branch_and_the_newest_of_a_branch_that_was_used_twice_is_the_one(cx: &mut TestAppContext) {
    let (dir, _guard, handle, view) = the_window(cx, "pr-words", LISTS);
    settle(cx, handle);
    after_the_reading(cx, handle);
    let out = described(cx, &view);
    assert!(line_of(&out, "Add the parser").contains("pr open"), "{out}");
    assert!(line_of(&out, "Draft the plan").contains("pr draft"), "an open one that is a draft says draft: {out}");
    assert!(line_of(&out, "Ship the docs").contains("pr merged"), "{out}");
    assert!(line_of(&out, "Drop the idea").contains("pr closed"), "{out}");
    assert!(line_of(&out, "Branch used twice").contains("pr open"), "the newest pull request of a name that was used again: {out}");
    assert!(!line_of(&out, "Plain work").contains(" pr "), "a branch with no pull request says nothing: {out}");
    // One question for each project that has a session in the list, and not one for each session: the first two sessions are in one folder, so seven
    // sessions are six projects, each asked once.
    let calls = calls_of(&dir);
    assert_eq!(calls.len(), 6, "{calls:?}");
    assert!(calls.iter().all(|call| call.starts_with("pr list --state all")), "{calls:?}");
    crate::testkit::gitops::forget_gh_in_tests();
    let _ = fs::remove_dir_all(dir);
}

#[gpui_kit::test]
fn the_funnel_lists_the_sessions_in_a_state_of_pull_request_with_how_many_each_has(cx: &mut TestAppContext) {
    let (dir, _guard, handle, view) = the_window(cx, "pr-filter", LISTS);
    settle(cx, handle);
    after_the_reading(cx, handle);
    click(cx, handle, "session", "sessions-filter");
    let lines = drawn(cx, handle, "session-pr-");
    assert_eq!(
        lines,
        ["session-pr-closed", "session-pr-draft", "session-pr-merged", "session-pr-none", "session-pr-open"],
        "the states that some session is in, and the line for the ones that have none"
    );
    click(cx, handle, "session", "session-pr-merged");
    settle(cx, handle);
    let out = described(cx, &view);
    assert!(out.contains("sessions pr filter: merged"), "{out}");
    let rows: Vec<&str> = out.lines().filter(|line| line.starts_with("session ")).collect();
    assert_eq!(rows.len(), 1, "only the merged one is listed: {out}");
    assert!(rows[0].contains("Ship the docs"), "{out}");

    // A second state is added to the first, and the line of the first lets go of it.
    click(cx, handle, "session", "sessions-filter");
    click(cx, handle, "session", "session-pr-draft");
    settle(cx, handle);
    let out = described(cx, &view);
    assert!(out.contains("sessions pr filter: draft,merged"), "{out}");
    assert_eq!(out.lines().filter(|line| line.starts_with("session ")).count(), 2, "{out}");
    click(cx, handle, "session", "sessions-filter");
    click(cx, handle, "session", "session-pr-none");
    settle(cx, handle);
    let out = described(cx, &view);
    assert_eq!(out.lines().filter(|line| line.starts_with("session ")).count(), 3, "the sessions that have no pull request are a state too: {out}");
    crate::testkit::gitops::forget_gh_in_tests();
    let _ = fs::remove_dir_all(dir);
}

#[gpui_kit::test]
fn a_gh_that_is_not_signed_in_leaves_the_rows_as_they_were_and_the_funnel_has_no_pull_request_lines(cx: &mut TestAppContext) {
    let (dir, _guard, handle, view) = the_window(cx, "pr-signed-out", SIGNED_OUT);
    settle(cx, handle);
    after_the_reading(cx, handle);
    let out = described(cx, &view);
    assert!(!out.contains(" pr "), "no word where GitHub was not asked successfully: {out}");
    click(cx, handle, "session", "sessions-filter");
    assert!(drawn(cx, handle, "session-pr-").is_empty(), "nothing to filter by: {:?}", drawn(cx, handle, "session-pr-"));
    // It is asked again only after a while, not at every frame.
    let before = calls_of(&dir).len();
    after_the_reading(cx, handle);
    assert_eq!(calls_of(&dir).len(), before, "a failure is remembered for a while");
    crate::testkit::gitops::forget_gh_in_tests();
    let _ = fs::remove_dir_all(dir);
}
