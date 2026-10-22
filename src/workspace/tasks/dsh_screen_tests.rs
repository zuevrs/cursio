//! dsh in the sheet of a new task (`open_new_task_as`): the agents it lists come from `agents::available`, told that the window is on this
//! Mac (a task is made on this Mac only: a window on another Computer is refused before the sheet is made, so its list is never asked for).
//! dsh has its screen as the other form only where this Mac has the `tui` profile. The home of dsh is a folder made for the test
//! (`vendors::dsh::TestHome`), never the home of the person who runs it, and the programs of this Mac are given, never read.

use super::*;
use crate::vendors::dsh::{TestHome, screen_command};
use crate::workspace::door_tests::{quiet_workspace, tab_of};
use crate::workspace::popover_kit::window;
use gpui_kit::{AnyWindowHandle, TestAppContext};

type Scene = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>);

/// A window on this Mac with one tab, `work`, and dsh and `npx` on the Mac; what it remembers of projects is nothing.
fn scene(cx: &mut TestAppContext) -> Scene {
    window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        // The scan of the window must not read the folders of the Mac the test runs on: it looks nowhere.
        ws.config.project_roots = vec![std::env::temp_dir().join("cursio-dsh-sheet-no-such-folder").display().to_string()];
        ws.projects.recents = projects::Recents::new(&[]);
        tab_of(&mut ws, &[82], "work", window, cx);
        ws.active = 0;
        ws.found = ["dsh", "npx"].into_iter().map(str::to_string).collect();
        ws
    })
}

/// An empty folder of its own in the temp folder, where the tab of the scene is (a place that is no repository: git says so, and the test
/// lets it finish).
fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("cursio-dsh-sheet-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("a folder");
    dir
}

/// New Task is asked for in the folder, and the row of dsh that the sheet lists is read; the sheet is put away again.
fn dsh_in_the_sheet(cx: &mut TestAppContext, scene: &Scene, dir: &Path) -> Agent {
    let (_, handle, workspace) = scene;
    handle
        .update(cx, |_, window, cx| {
            workspace.update(cx, |ws, cx| {
                ws.panes[&82].terminal.update(cx, |terminal, _| terminal.cwd = Some(dir.to_path_buf()));
                ws.open_new_task(window, cx);
            })
        })
        .expect("the window is open");
    cx.run_until_parked();
    let dsh = cx.update(|cx| match &workspace.read(cx).task {
        Some(Dialog::New(form)) => form.agents.iter().find(|agent| agent.name == "dsh").cloned(),
        _ => panic!("the sheet of a new task is not open for {}", dir.display()),
    });
    handle.update(cx, |_, window, cx| workspace.update(cx, |ws, cx| ws.close_task(window, cx))).expect("the window is open");
    dsh.expect("dsh is in the sheet")
}

#[gpui_kit::test]
fn the_sheet_of_a_new_task_lists_dsh_with_its_screen_where_this_mac_has_it_and_as_its_thread_only_where_it_has_not(cx: &mut TestAppContext) {
    let dir = folder("screen");
    let none = TestHome::new("sheet-none");
    let scene = scene(cx);
    let dsh = dsh_in_the_sheet(cx, &scene, &dir);
    assert_eq!(dsh.other_form(), None, "no profile is made: the Thread is all there is");
    drop(none);
    let home = TestHome::new("sheet-tui");
    home.make_the_screen();
    let dsh = dsh_in_the_sheet(cx, &scene, &dir);
    assert_eq!(dsh.other_form().map(|other| other.command), Some(screen_command()), "made: the screen is the other form, never the bare program");
    let _ = std::fs::remove_dir_all(&dir);
}

#[gpui_kit::test]
fn a_window_on_another_computer_makes_no_task_so_its_sheet_is_never_made_to_list_dsh(cx: &mut TestAppContext) {
    let home = TestHome::new("sheet-far");
    home.make_the_screen();
    let (_guard, handle, workspace) = scene(cx);
    cx.update(|cx| workspace.update(cx, |ws, _| ws.machine = Some("devbox".to_string())));
    handle
        .update(cx, |_, window, cx| {
            workspace.update(cx, |ws, cx| {
                assert!(ws.open_new_task_with("fix the build", window, cx).is_err(), "a task is made on this Mac only");
                ws.open_new_task(window, cx);
                assert!(ws.task.is_none(), "no sheet was made");
            })
        })
        .expect("the window is open");
}
