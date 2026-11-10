//! Tab in the sheets of a task (`render_task`): it walks the stops of the sheet and goes round, and the stops of the window behind it, which
//! nobody can see through the scrim, are never reached (before, Tab went on to the tab in front and to the head of the pane, and Return
//! pressed what it found there). A window of GPUI's test platform holds a workspace with one stand-in tab behind the sheet.

use super::*;
use crate::workspace::door_tests::{quiet_workspace, tab_of};
use crate::workspace::popover_kit::window;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};

type Scene = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>);

/// A window with one tab, `work`, behind whatever sheet the test opens: its tab chip and the head of its pane are stops.
fn scene(cx: &mut TestAppContext) -> Scene {
    let scene = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        ws.config.project_roots = vec![std::env::temp_dir().join("cursio-task-keys-no-such-folder").display().to_string()];
        ws.projects.recents = projects::Recents::new(&[]);
        tab_of(&mut ws, &[40], "work", window, cx);
        ws.active = 0;
        ws
    });
    drawn(cx, scene.1);
    scene
}

/// The window is drawn twice, so that the stops of the frame that follows a key are the ones that a person's next key meets.
fn drawn(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
}

/// A key as a person presses it, through the window's own dispatch: the bindings of the library first, then the listeners.
fn press(cx: &mut TestAppContext, handle: AnyWindowHandle, keys: &str) {
    cx.update_window(handle, |_, window, cx| {
        window.dispatch_keystroke(crate::testkit::keys::parse(keys).expect("a keystroke"), cx);
    })
    .expect("the window is open");
    drawn(cx, handle);
}

/// Where the keyboard is after each of `presses` presses of `keys`: whether it is inside the sheet that `held` is the handle of, and the
/// handle itself (to count the stops that were met).
fn walked(cx: &mut TestAppContext, handle: AnyWindowHandle, held: &FocusHandle, keys: &str, presses: usize) -> Vec<(bool, Option<FocusHandle>)> {
    (0..presses)
        .map(|_| {
            press(cx, handle, keys);
            cx.update_window(handle, |_, window, cx| (held.contains_focused(window, cx), window.focused(cx))).expect("the window is open")
        })
        .collect()
}

#[gpui_kit::test]
fn tab_in_the_sheet_of_a_new_task_goes_round_it_and_never_to_the_tab_or_the_pane_behind(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = scene(cx);
    handle.update(cx, |_, window, cx| workspace.update(cx, |ws, cx| ws.open_new_task(window, cx))).expect("the window is open");
    cx.run_until_parked();
    drawn(cx, handle);
    let held = cx.update(|cx| match &workspace.read(cx).task {
        Some(Dialog::New(form)) => form.stops.sheet.clone(),
        _ => panic!("the sheet of a new task is not open"),
    });
    let forward = walked(cx, handle, &held, "tab", 24);
    assert!(forward.iter().all(|(inside, _)| *inside), "Tab left the sheet: {forward:?}");
    let mut stops: Vec<FocusHandle> = Vec::new();
    for focus in forward.iter().filter_map(|(_, focus)| focus.as_ref()) {
        if !stops.contains(focus) {
            stops.push(focus.clone());
        }
    }
    assert!(stops.len() >= 3, "the sheet has stops of its own, and 24 presses went round them more than once: {stops:?}");
    let backward = walked(cx, handle, &held, "shift-tab", 24);
    assert!(backward.iter().all(|(inside, _)| *inside), "Shift-Tab left the sheet: {backward:?}");
}

#[gpui_kit::test]
fn tab_in_the_question_of_archiving_goes_round_it_and_never_to_the_tab_or_the_pane_behind(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = scene(cx);
    let held = handle
        .update(cx, |_, window, cx| {
            workspace.update(cx, |ws, cx| {
                let here = worktree::Here { root: PathBuf::from("/projects/alpha-worktrees/fix"), name: "fix".to_string(), branch: Some("cursio/fix".to_string()) };
                let standing = Some(Ok((worktree::State { branch: Some("cursio/fix".to_string()), base: "main".to_string(), ..Default::default() }, None)));
                let ask = ArchiveTask { here, standing, working: false, problem: None, focus: cx.focus_handle(), work: None, merged_pr: None };
                let held = ask.focus.clone();
                ws.task = Some(Dialog::Archive(Box::new(ask)));
                window.focus(&held, cx);
                held
            })
        })
        .expect("the window is open");
    cx.run_until_parked();
    drawn(cx, handle);
    let forward = walked(cx, handle, &held, "tab", 12);
    assert!(forward.iter().all(|(inside, _)| *inside), "Tab left the question: {forward:?}");
    let backward = walked(cx, handle, &held, "shift-tab", 12);
    assert!(backward.iter().all(|(inside, _)| *inside), "Shift-Tab left the question: {backward:?}");
}
