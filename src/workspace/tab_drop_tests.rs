//! Window tests for dropping Finder folders onto the horizontal tab strip (`bar.rs`) and onto the vertical sidebar (`sidebar.rs`).

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::{spots, window};
use super::*;
use crate::config::TabsLayout;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, FileDropEvent, PlatformInput, TestAppContext};

type Scene = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>);

fn scene(cx: &mut TestAppContext, tabs_layout: TabsLayout) -> Scene {
    window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        ws.config.tabs = tabs_layout;
        tab_of(&mut ws, &[1], "one", window, cx);
        ws.active = 0;
        ws
    })
}

fn control_center(cx: &mut TestAppContext, handle: AnyWindowHandle, name: &str) -> gpui_kit::Point<gpui_kit::Pixels> {
    spots(cx, handle, name);
    let (x, y) = crate::probe::centre(name).unwrap_or_else(|| panic!("control {name} should be drawn"));
    point(px(x), px(y))
}

fn drop_external_paths(cx: &mut TestAppContext, handle: AnyWindowHandle, control: &str, paths: Vec<PathBuf>) {
    let position = control_center(cx, handle, control);
    let external = ExternalPaths(paths.into());
    cx.update_window(handle, |_, window, cx| {
        window.dispatch_event(PlatformInput::FileDrop(FileDropEvent::Entered { position, paths: external }), cx);
        window.render_frame(cx);
        window.dispatch_event(PlatformInput::FileDrop(FileDropEvent::Pending { position }), cx);
        window.render_frame(cx);
        window.dispatch_event(PlatformInput::FileDrop(FileDropEvent::Submit { position }), cx);
        window.render_frame(cx);
    })
    .expect("window is open");
}

fn tab_folders(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> Vec<Option<PathBuf>> {
    cx.update(|cx| {
        let ws = workspace.read(cx);
        ws.tabs
            .iter()
            .map(|tab| ws.panes.get(&tab.focused).and_then(|pane| pane.terminal.read(cx).cwd.clone()))
            .collect()
    })
}

#[gpui_kit::test]
fn dropping_two_folders_on_the_horizontal_tab_strip_opens_two_tabs_and_a_file_opens_none(cx: &mut TestAppContext) {
    let root = std::env::temp_dir().join(format!("cursio-strip-drop-horiz-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let first = root.join("alpha");
    let second = root.join("beta");
    let file = root.join("note.txt");
    std::fs::create_dir_all(&first).expect("mkdir alpha");
    std::fs::create_dir_all(&second).expect("mkdir beta");
    std::fs::write(&file, "plain file").expect("write file");

    let (_guard, handle, workspace) = scene(cx, TabsLayout::Horizontal);

    // Dropping a plain file onto the strip opens no tab.
    drop_external_paths(cx, handle, "strip-free", vec![file.clone()]);
    assert_eq!(tab_folders(cx, &workspace).len(), 1);

    // Dropping two folders onto the strip opens one tab for each, in order.
    drop_external_paths(cx, handle, "strip-free", vec![first.clone(), second.clone()]);
    let folders = tab_folders(cx, &workspace);
    assert_eq!(folders.len(), 3);
    assert_eq!(folders[1].as_deref(), Some(first.as_path()));
    assert_eq!(folders[2].as_deref(), Some(second.as_path()));

    let _ = std::fs::remove_dir_all(&root);
}

#[gpui_kit::test]
fn dropping_two_folders_on_the_vertical_sidebar_opens_two_tabs_and_a_file_opens_none(cx: &mut TestAppContext) {
    let root = std::env::temp_dir().join(format!("cursio-strip-drop-vert-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let first = root.join("gamma");
    let second = root.join("delta");
    let file = root.join("note.txt");
    std::fs::create_dir_all(&first).expect("mkdir gamma");
    std::fs::create_dir_all(&second).expect("mkdir delta");
    std::fs::write(&file, "plain file").expect("write file");

    let (_guard, handle, workspace) = scene(cx, TabsLayout::Vertical);

    // Dropping a plain file onto the vertical tab list opens no tab.
    drop_external_paths(cx, handle, "side-list", vec![file.clone()]);
    assert_eq!(tab_folders(cx, &workspace).len(), 1);

    // Dropping two folders onto the vertical tab list opens one tab for each, in order.
    drop_external_paths(cx, handle, "side-list", vec![first.clone(), second.clone()]);
    let folders = tab_folders(cx, &workspace);
    assert_eq!(folders.len(), 3);
    assert_eq!(folders[1].as_deref(), Some(first.as_path()));
    assert_eq!(folders[2].as_deref(), Some(second.as_path()));

    let _ = std::fs::remove_dir_all(&root);
}
