//! What the panels of the window keep where they were while what they list goes from one state to the next: the rows of the list of tabs while an agent in one of them goes through its states, and
//! the Changes panel while git is asked, fails and answers. What is read is where each control was drawn, by its name, in the points of the window; no size, colour, word or gap is pinned.
//! The windows are GPUI's test platform with stand-in panes and a folder that git has not been asked about: no program or agent runs.

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::{self, spots, window};
use super::tab_list_rows_tests::{agent, open, set};
use super::*;
use crate::gitops;
use crate::wire::AgentState;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, Entity, TestAppContext};
use std::collections::BTreeMap;

// Numbers that no other test gives a pane: what the window knows of what an agent does is kept for each pane number for the whole run.
const FIRST: PaneId = 9851;
const MIDDLE: PaneId = 9852;
const LAST: PaneId = 9853;

/// How far a control may be from where it was and still be where it was: the layout rounds to half a point and the probe to a whole one.
const NEAR: f32 = 1.5;

/// How far the top of what is first under the head may be from where it was: a block that says how git stands and the first row of the list begin a few points apart by their own padding,
/// and a jump is a row or more.
const TOP_NEAR: f32 = 6.0;

fn near(a: f32, b: f32) -> bool {
    (a - b).abs() <= NEAR
}

#[gpui_kit::test]
fn the_rows_of_the_list_of_tabs_keep_their_boxes_while_an_agent_in_one_of_them_goes_through_its_states(cx: &mut TestAppContext) {
    let (_guard, handle, view, _clock) = open(cx, &[(FIRST, "first"), (MIDDLE, "middle"), (LAST, "last")], false);
    type Case<'a> = (&'a str, Option<(AgentState, Option<&'a str>)>);
    let states: [Case<'_>; 6] = [
        ("no agent", None),
        ("at work", Some((AgentState::Working, Some("Reading src/lib.rs")))),
        ("asking", Some((AgentState::Waiting, Some("Run the tests?")))),
        ("done", Some((AgentState::Done, None))),
        ("failed", Some((AgentState::Error, Some("It stopped")))),
        ("at work again", Some((AgentState::Working, None))),
    ];
    let mut seen: Vec<(&str, BTreeMap<String, [f32; 4]>)> = Vec::new();
    for (name, state) in states {
        if let Some((state, said)) = state {
            set(cx, &view, MIDDLE, agent(state, said));
        }
        let boxes: BTreeMap<String, [f32; 4]> = spots(cx, handle, "side-").into_iter().filter(|(name, _)| name.starts_with("side-tab-") || name.starts_with("side-title-name-")).collect();
        seen.push((name, boxes));
    }
    let (_, rest) = &seen[0];
    assert!(rest.keys().filter(|name| name.starts_with("side-tab-")).count() >= 3, "the three rows are drawn: {:?}", rest.keys().collect::<Vec<_>>());
    let mut moved = Vec::new();
    for (name, boxes) in seen.iter().skip(1) {
        for (control, was) in rest {
            match boxes.get(control) {
                None => moved.push(format!("{name}: {control} is not drawn")),
                Some(now) if !(0..4).all(|at| near(now[at], was[at])) => moved.push(format!("{name}: {control} is {now:?} and was {was:?}")),
                Some(_) => {}
            }
        }
    }
    assert!(moved.is_empty(), "the rows of the list of tabs stay in their boxes while an agent goes through its states; these did not:\n{}", moved.join("\n"));
}

/// A folder that is none of the repositories of this machine, and what git was asked of it.
fn folder() -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("cursio-steady-changes-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// A window with one pane in a folder, and the panel at the right open on the Changes.
fn changes_window(cx: &mut TestAppContext) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>) {
    let dir = folder();
    let (guard, handle, view) = window(cx, move |window, cx| {
        crate::app::bind_keys(cx);
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[1], "main", window, cx);
        if let Some(pane) = ws.panes.get(&1) {
            pane.terminal.update(cx, |terminal, _| terminal.cwd = Some(dir.clone()));
        }
        ws.files.following = Some(dir.clone());
        ws.files.tree = Some(files::Tree::new(dir));
        ws.focus_current(window, cx);
        ws
    });
    cx.update_window(handle, |_, window, cx| {
        window.press("cmd-alt-c", cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    // The panel eases in from the edge: it is read once it has arrived.
    popover_kit::arrived(cx, handle, "card-switch");
    popover_kit::arrived(cx, handle, "card-switch");
    (guard, handle, view)
}

/// What git said of `count` files that have changed, as the panel is told it.
fn read_of(view: &Entity<Workspace>, cx: &mut TestAppContext, count: usize) -> ship::Read {
    let root = cx.update(|cx| view.read(cx).files.tree.as_ref().unwrap().root().to_path_buf());
    let files = (0..count)
        .map(|ix| gitops::File { path: format!("src/file_{ix}.rs"), from: None, index: None, worktree: Some(gitops::Kind::Modified), conflict: None, untracked: false })
        .collect();
    ship::Read {
        root,
        status: gitops::Status { branch: gitops::Branch { name: Some("main".to_string()), oid: None, upstream: None, ahead: 0, behind: 0 }, files, more: 0 },
        branch_changes: None,
        // A read is believed for a few seconds of the wall clock and then git is asked again; dated ahead it is fresh for as long as the test runs.
        at: std::time::Instant::now() + std::time::Duration::from_secs(3600),
        of: Vec::new(),
        settled: Vec::new(),
    }
}

#[gpui_kit::test]
fn the_head_of_the_changes_panel_and_the_place_of_what_is_first_under_it_stay_put_while_git_is_asked_fails_and_answers(cx: &mut TestAppContext) {
    let (_guard, handle, view) = changes_window(cx);
    let failed = || Some(gitops::Error::Failed { code: Some(1), output: "boom".into() });
    // The ways the panel can stand while it goes from the first ask to a list that has been read: git is being asked, it failed and nothing was read, it answered with a few files and with many.
    let states: Vec<(&str, Option<gitops::Error>, Option<usize>)> =
        vec![("git is being asked", None, None), ("git failed", failed(), None), ("git answered with three files", None, Some(3)), ("git answered with sixty files", None, Some(60)), ("git failed after a read", failed(), Some(3))];
    // What a frame shows of the panel: the head, the first thing under it, and the names that were drawn (for the one who reads a failure).
    type Seen<'a> = (&'a str, Option<[f32; 4]>, Option<f32>, Vec<String>);
    let mut seen: Vec<Seen<'_>> = Vec::new();
    for (name, trouble, read) in states {
        let read = read.map(|count| read_of(&view, cx, count));
        view.update(cx, |ws, cx| {
            ws.files.card.ship.trouble = trouble;
            ws.files.card.ship.read = read;
            cx.notify();
        });
        // What eases has come to where it goes before anything is read.
        popover_kit::arrived(cx, handle, "card-switch");
        let head = spots(cx, handle, "card-switch").get("card-switch").copied();
        let mut drawn: BTreeMap<String, [f32; 4]> = spots(cx, handle, "state-changes-");
        drawn.extend(spots(cx, handle, "changes-"));
        let top = drawn.values().map(|spot| spot[1]).fold(None, |least: Option<f32>, top| Some(least.map_or(top, |least| least.min(top))));
        seen.push((name, head, top, drawn.iter().map(|(name, spot)| format!("{name} {spot:?}")).collect()));
    }
    let mut broken = Vec::new();
    let (first, first_head, first_top, _) = &seen[0];
    for (name, head, top, names) in &seen {
        match (head, first_head) {
            (Some(now), Some(was)) if !(0..4).all(|at| near(now[at], was[at])) => broken.push(format!("{name}: the head is {now:?} and was {was:?} while {first}")),
            (None, _) => broken.push(format!("{name}: the head is not drawn")),
            _ => {}
        }
        match (top, first_top) {
            (Some(now), Some(was)) if (now - was).abs() > TOP_NEAR => broken.push(format!("{name}: what is first under the head begins at {now:.0} and began at {was:.0} while {first}; drawn: {names:?}")),
            (None, _) => broken.push(format!("{name}: nothing is drawn under the head; drawn: {names:?}")),
            _ => {}
        }
    }
    assert!(broken.is_empty(), "the head of the Changes panel and the place of what is first under it stay put; these did not:\n{}", broken.join("\n"));
}
