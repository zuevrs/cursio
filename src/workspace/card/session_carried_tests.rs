//! A session whose whole talk a tab of the window carries (the Thread was continued there with another agent) is not offered as an earlier session while that tab is
//! open, and is offered again when the tab is closed (his A1156c, `fix_continued_session_offered_1128`). The list of the card, the rows under the vertical tabs, the group
//! `Running`, the palette's sessions and the one search's words all ask the same question of the window (`Workspace::sessions_carried`); these say the answers of the lists and
//! of the palette (the words are `session_index::carried_tests`). The window is a real one; nothing here looks at how a row is drawn.

use super::past_rows_tests::{column, described as past_says, rows, sessions_of};
use super::super::running_group::{Found, since_words};
use super::session_archive_tests::{described, panel, past, settle, ROOT};
use super::*;
use crate::workspace::door_tests::tab_of;
use crate::sessions::{Product, Running};
use crate::testkit::sessions::Known;
use crate::workspace::goto::Heard;
use gpui_kit::{AnyWindowHandle, Entity, TestAppContext};

fn list() -> Vec<sessions::Past> {
    vec![past("carried-a", "Fix the loader", 30), past("carried-b", "Write the changelog", 60), past("carried-c", "Tune the build", 90), past("carried-d", "Clean the folders", 120)]
}

/// The sessions of the project that the card lists, in the order of `ALL`: the rows of the card, as the harness tells them (`sessions_describe`).
fn listed(cx: &mut TestAppContext, view: &Entity<Workspace>) -> Vec<&'static str> {
    let out = described(cx, view);
    ALL.iter().copied().filter(|title| out.lines().any(|line| line.starts_with("session ") && line.contains(title))).collect()
}

/// What the one search offers as sessions, by their titles.
fn offered(cx: &mut TestAppContext, view: &Entity<Workspace>) -> Vec<String> {
    cx.update(|cx| view.read(cx).session_entries(cx).into_iter().map(|entry| entry.title).collect())
}

fn add_tab(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>, pane: u32) {
    cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| tab_of(ws, &[pane], "continued", window, cx))).expect("the window is open");
}

fn close_last_tab(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>) {
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |ws, cx| {
            let last = ws.tabs.len() - 1;
            ws.close_tab_at(last, window, cx);
        })
    })
    .expect("the window is open");
}

/// The pane is in `session` (the agent said so) and has the talk of `carried` above it, as a Thread that was continued has.
fn goes_on_from(cx: &mut TestAppContext, view: &Entity<Workspace>, pane: u32, session: Option<&str>, carried: &[&str]) {
    cx.update(|cx| {
        view.update(cx, |ws, cx| {
            let terminal = ws.panes.get(&pane).expect("the pane is there").terminal.clone();
            terminal.update(cx, |terminal, _| {
                if let Some(session) = session {
                    terminal.resumes(session.to_string());
                }
                terminal.carries_sessions(carried.iter().map(|id| id.to_string()).collect());
            });
            cx.notify();
        })
    });
}

fn heard_of(list: &[sessions::Past]) -> Vec<Heard> {
    list.iter().map(|past| Heard { past: past.clone(), root: std::path::PathBuf::from(ROOT) }).collect()
}

const ALL: [&str; 4] = ["Fix the loader", "Write the changelog", "Tune the build", "Clean the folders"];

#[gpui_kit::test]
fn a_session_a_tab_carries_is_left_out_of_the_list_while_the_tab_is_open_and_comes_back_when_it_is_closed(cx: &mut TestAppContext) {
    let (_guard, handle, view) = panel(cx, 244.0, list());
    add_tab(cx, handle, &view, 2);
    assert_eq!(listed(cx, &view), ALL, "no tab carries anything: the sessions of the project, as they were");

    goes_on_from(cx, &view, 2, None, &["carried-b"]);
    assert_eq!(listed(cx, &view), ["Fix the loader", "Tune the build", "Clean the folders"], "the tab has the talk of the session: it is the tab's work, no earlier one");

    // The program of the pane is over, and the tab is open still: it shows what was said in the session, so the session is not offered.
    cx.update(|cx| view.update(cx, |ws, cx| ws.panes[&2].terminal.update(cx, |terminal, _| terminal.exited = Some(0))));
    assert_eq!(listed(cx, &view).len(), 3, "a tab whose program is over still carries the talk");

    close_last_tab(cx, handle, &view);
    assert_eq!(cx.update(|cx| view.read(cx).tabs.len()), 1, "the tab is closed");
    assert_eq!(listed(cx, &view), ALL, "and the session is offered again");
}

#[gpui_kit::test]
fn a_second_continuation_leaves_both_old_sessions_out_and_the_session_the_tab_is_in_stays_out_as_it_did(cx: &mut TestAppContext) {
    let (_guard, handle, view) = panel(cx, 244.0, list());
    add_tab(cx, handle, &view, 2);
    // A went on in B, and B in C: the tab is in C, and has the talk of A and of B.
    goes_on_from(cx, &view, 2, Some("carried-c"), &["carried-a", "carried-b"]);
    assert_eq!(listed(cx, &view), ["Clean the folders"], "A and B are the tab's talk, C is the session it is in, and only the session of no tab is listed");
    // A session that a tab is only in, and carries nothing of, is out of the list as it always was, and no other is.
    goes_on_from(cx, &view, 2, None, &[]);
    assert_eq!(listed(cx, &view), ["Fix the loader", "Write the changelog", "Clean the folders"], "the sessions that were carried are offered again where the tab carries none");
}

#[gpui_kit::test]
fn the_palette_does_not_offer_a_session_a_tab_carries_either(cx: &mut TestAppContext) {
    let (_guard, handle, view) = panel(cx, 244.0, list());
    add_tab(cx, handle, &view, 2);
    cx.update(|cx| view.update(cx, |ws, _| ws.goto.set_test_heard(heard_of(&list()))));
    let titles = |offered: Vec<String>| {
        let mut titles = offered;
        titles.sort();
        titles
    };
    let mut every: Vec<String> = ALL.iter().map(|title| title.to_string()).collect();
    every.sort();
    assert_eq!(titles(offered(cx, &view)), every, "the sessions of the project");

    goes_on_from(cx, &view, 2, None, &["carried-a", "carried-d"]);
    assert_eq!(titles(offered(cx, &view)), ["Tune the build", "Write the changelog"], "what the tab carries is not offered");

    close_last_tab(cx, handle, &view);
    assert_eq!(titles(offered(cx, &view)), every, "and is offered again when the tab is closed");
}

#[gpui_kit::test]
fn the_rows_under_the_tabs_leave_out_a_session_a_tab_carries_until_that_tab_is_closed(cx: &mut TestAppContext) {
    let list = sessions_of("carriedrows", 3);
    let (_guard, handle, view) = column(cx, false, list.clone());
    settle(cx, handle);
    assert_eq!(rows(cx, handle).len(), 3, "the three sessions of the project are rows under the tabs");

    // The Thread of the third tab was continued from the second session, and has what was said in it.
    goes_on_from(cx, &view, 3, None, &[list[1].id.as_str()]);
    settle(cx, handle);
    let text = past_says(cx, &view);
    assert!(text.contains("past: on | 2 rows"), "{text}");
    assert_eq!(rows(cx, handle).len(), 2, "two are drawn: the tab has the talk of the third");

    close_last_tab(cx, handle, &view);
    settle(cx, handle);
    assert_eq!(rows(cx, handle).len(), 3, "and the session is a row again when the tab is closed");
}

#[gpui_kit::test]
fn the_group_running_does_not_list_a_session_a_tab_carries_either(cx: &mut TestAppContext) {
    let (_guard, handle, view) = panel(cx, 244.0, list());
    add_tab(cx, handle, &view, 2);
    let now = sessions::wall_now();
    let one = |id: &str| Running { product: Product::Omp, id: id.into(), folder: PathBuf::from(ROOT), title: id.into(), since: Some(now), at: now, known: Known::Pid, file: None, doing: None };
    cx.update(|cx| {
        view.update(cx, |ws, cx| {
            let words = vec![since_words(now, Some(now)); 2];
            ws.files.card.running.found = Some(Found { root: PathBuf::from(ROOT), all: false, list: vec![one("run-carried"), one("run-other")], words, at: Instant::now() });
            cx.notify();
        })
    });
    let running = |cx: &mut TestAppContext| cx.update(|cx| view.read(cx).running_ids(Path::new(ROOT), cx));
    assert_eq!(running(cx), ["run-carried", "run-other"], "nothing is carried: what the files say is running");

    // A session that is still being written is the same work as the tab that has its talk: it is no second thing that runs.
    goes_on_from(cx, &view, 2, None, &["run-carried"]);
    assert_eq!(running(cx), ["run-other"]);

    close_last_tab(cx, handle, &view);
    assert_eq!(running(cx), ["run-carried", "run-other"], "and it is listed again when the tab is closed");
}
