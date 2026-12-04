//! The five switches `Show` of the funnel and the line they put under a row's title (b3720, his A1065a-b; Cursor's list has the same five: the workspace, the branch, when it
//! was updated, which agent it was and the state of its pull request, each of them a switch of the list's menu). The window is a real one, with the real input path;
//! GitHub is never reached (`gitops::use_gh_in_tests`).

use super::session_archive_tests::{described, line_of, panel, past, settle};
use super::*;
use crate::workspace::popover_kit::{click, drawn, spots};
use gpui_kit::{AnyWindowHandle, Entity, TestAppContext};
use std::fs;

/// A folder that is on `branch`: what `branch_of` needs of a repository is the HEAD file.
fn folder_on(dir: &std::path::Path, name: &str, branch: &str) -> std::path::PathBuf {
    let folder = dir.join(name);
    fs::create_dir_all(folder.join(".git")).unwrap();
    fs::write(folder.join(".git/HEAD"), format!("ref: refs/heads/{branch}\n")).unwrap();
    folder
}

/// The stand-in `gh`: it lists no pull request. The window asks it once for each project it sees a branch in.
#[cfg(unix)]
const LISTS_NONE: &str = "#!/bin/sh\ncase \"$1 $2\" in\n  \"pr list\") echo '[]'; exit 0 ;;\nesac\nexit 2\n";
/// The same in the words of `cmd` (see `session_prs_tests`): the lines end with `\r\n`.
#[cfg(windows)]
const LISTS_NONE: &str = "@echo off\r\nif \"%~1 %~2\"==\"pr list\" goto list\r\nexit /b 2\r\n:list\r\necho []\r\nexit /b 0\r\n";

/// Two sessions, each in a folder of its own on its own branch.
fn the_window(cx: &mut TestAppContext, name: &str) -> (std::path::PathBuf, crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>) {
    let dir = std::env::temp_dir().join(format!("cursio-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("bin")).unwrap();
    crate::testkit::gitops::use_gh_in_tests(Some(super::session_prs_tests::gh_in(&dir.join("bin"), LISTS_NONE)));
    let list = vec![
        sessions::Past { cwd: folder_on(&dir, "api", "feat-open"), ..past(&format!("{name}-1"), "Add the parser", 10) },
        sessions::Past { cwd: folder_on(&dir, "web", "feat-draft"), ..past(&format!("{name}-2"), "Fix the printer", 20) },
    ];
    let (guard, handle, view) = panel(cx, 244.0, list);
    (dir, guard, handle, view)
}

/// The names of the switches the funnel has under `Show`.
fn switches(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Vec<String> {
    drawn(cx, handle, "session").into_iter().filter(|name| name.starts_with("session-piece-")).collect()
}

/// The menu of the funnel put away, as a press outside it or Escape does.
fn close_the_menu(cx: &mut TestAppContext, view: &Entity<Workspace>) {
    cx.update(|cx| {
        view.update(cx, |ws, cx| {
            ws.files.card.menu = None;
            cx.notify();
        })
    });
}

/// The funnel opened, one of its switches pressed (which closes the menu), and the frames after it.
fn press_switch(cx: &mut TestAppContext, handle: AnyWindowHandle, name: &str) {
    click(cx, handle, "session", "sessions-filter");
    click(cx, handle, "session", name);
    settle(cx, handle);
}

#[gpui_kit::test]
fn the_funnel_has_five_switches_under_show_and_a_press_puts_a_piece_in_the_line_under_each_title_and_takes_it_out_again(cx: &mut TestAppContext) {
    let (dir, _guard, handle, view) = the_window(cx, "show-pieces");
    settle(cx, handle);
    assert!(switches(cx, handle).is_empty(), "a shut funnel has drawn no switch: {:?}", switches(cx, handle));

    // As the rows were: the five switches are there, and no row has a line under its title.
    click(cx, handle, "session", "sessions-filter");
    assert_eq!(
        switches(cx, handle),
        ["session-piece-branch", "session-piece-folder", "session-piece-pr", "session-piece-source", "session-piece-updated"],
        "the five pieces a row can say"
    );
    close_the_menu(cx, &view);
    let before = described(cx, &view);
    assert!(!before.contains("sessions show:") && !before.contains("[subtitle:"), "nothing is said that was not: {before}");

    // The branch: each row says its own under its title, and that line has its place in the row, whole inside it and under the title.
    press_switch(cx, handle, "session-piece-branch");
    let out = described(cx, &view);
    assert!(out.contains("sessions show: branch updated pr"), "{out}");
    assert_eq!(cx.update(|cx| view.read(cx).files.card.groups_saved().show), Some(vec!["branch".to_string(), "updated".to_string(), "pr".to_string()]), "kept with the layout");
    assert!(line_of(&out, "Add the parser").contains("[subtitle: feat-open]"), "{out}");
    assert!(line_of(&out, "Fix the printer").contains("[subtitle: feat-draft]"), "{out}");
    let boxes = spots(cx, handle, "session-");
    for ix in 0..2 {
        let [row, title, sub] = ["session-earlier-", "session-title-", "session-sub-"].map(|prefix| boxes[&format!("{prefix}{ix}")]);
        assert!(sub[1] >= title[1] + title[3] - 0.5, "the line stands under the title: {title:?} {sub:?}");
        assert!(sub[1] + sub[3] <= row[1] + row[3] + 0.5, "and inside its row: {row:?} {sub:?}");
    }

    // The folder and the agent too: the line says them in the order the switches stand, folder, branch, agent.
    press_switch(cx, handle, "session-piece-folder");
    press_switch(cx, handle, "session-piece-source");
    let out = described(cx, &view);
    let line = line_of(&out, "Add the parser");
    assert!(line.contains("[subtitle: api \u{b7} feat-open \u{b7} Claude"), "{line}");

    // A press again takes a piece out of the line, and all of them out takes the line out of the rows.
    for name in ["session-piece-folder", "session-piece-source", "session-piece-branch"] {
        press_switch(cx, handle, name);
    }
    let out = described(cx, &view);
    assert!(!out.contains("[subtitle:") && !out.contains("sessions show:"), "no piece is on, no line, and the report is what it was: {out}");
    assert_eq!(cx.update(|cx| view.read(cx).files.card.groups_saved().show), None, "rows as they begin keep nothing");
    crate::testkit::gitops::forget_gh_in_tests();
    let _ = fs::remove_dir_all(&dir);
}
