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

    // Dragging or dropping a plain file onto the strip does not light the strip, opens no tab, and leaves a calm one-line note.
    let _ = tab_drop::take_last_strip_drag_lit();
    drop_external_paths(cx, handle, "strip-free", vec![file.clone()]);
    assert_eq!(tab_drop::take_last_strip_drag_lit(), Some(false));
    assert_eq!(tab_folders(cx, &workspace).len(), 1);
    cx.update(|cx| {
        let ws = workspace.read(cx);
        let note = ws.panes[&ws.tabs[ws.active].focused].note.as_ref().map(|note| (note.text.as_str(), note.bad));
        assert_eq!(note, Some((tab_drop::ONLY_FOLDERS_NOTE, false)));
    });

    // Dropping two folders onto the strip lights the strip and opens one tab for each, in order.
    drop_external_paths(cx, handle, "strip-free", vec![first.clone(), second.clone()]);
    assert_eq!(tab_drop::take_last_strip_drag_lit(), Some(true));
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

    // Dragging or dropping a plain file onto the vertical tab list does not light the list, opens no tab, and leaves a calm note.
    let _ = tab_drop::take_last_strip_drag_lit();
    drop_external_paths(cx, handle, "side-list", vec![file.clone()]);
    assert_eq!(tab_drop::take_last_strip_drag_lit(), Some(false));
    assert_eq!(tab_folders(cx, &workspace).len(), 1);
    cx.update(|cx| {
        let ws = workspace.read(cx);
        let note = ws.panes[&ws.tabs[ws.active].focused].note.as_ref().map(|note| (note.text.as_str(), note.bad));
        assert_eq!(note, Some((tab_drop::ONLY_FOLDERS_NOTE, false)));
    });

    // Dropping two folders onto the vertical tab list lights the list and opens one tab for each, in order.
    drop_external_paths(cx, handle, "side-list", vec![first.clone(), second.clone()]);
    assert_eq!(tab_drop::take_last_strip_drag_lit(), Some(true));
    let folders = tab_folders(cx, &workspace);
    assert_eq!(folders.len(), 3);
    assert_eq!(folders[1].as_deref(), Some(first.as_path()));
    assert_eq!(folders[2].as_deref(), Some(second.as_path()));

    let _ = std::fs::remove_dir_all(&root);
}

#[gpui_kit::test]
fn two_tabs_of_the_same_agent_in_the_same_folder_have_distinct_labels_in_the_strip_vertical_list_and_board(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = scene(cx, TabsLayout::Horizontal);
    handle
        .update(cx, |_, window, cx| {
            workspace.update(cx, |ws, cx| {
                ws.tabs.clear();
                ws.panes.clear();
                tab_of(&mut *ws, &[1], "claude", window, cx);
                tab_of(&mut *ws, &[2], "claude", window, cx);
                for id in [1_u32, 2] {
                    let term = ws.panes[&id].terminal.clone();
                    term.update(cx, |terminal, _| {
                        terminal.cwd = Some(PathBuf::from("/tmp/proj-alpha"));
                        terminal.process = Some("claude".to_string());
                    });
                }
                ws.active = 0;
            });
        })
        .expect("window update");

    cx.update(|cx| {
        let ws = workspace.read(cx);
        let horizontal = ws.describe(cx);
        assert!(horizontal.contains("strip tab 0: claude\n"), "{horizontal}");
        assert!(horizontal.contains("strip tab 1: claude | \u{b7} 2\n"), "{horizontal}");
        let agents = ws.agents(cx);
        assert_eq!(ws.tab_titles(&agents, cx), vec!["claude".to_string(), "claude \u{b7} 2".to_string()]);
    });

    handle
        .update(cx, |_, _window, cx| {
            workspace.update(cx, |ws, _cx| {
                ws.config.tabs = TabsLayout::Vertical;
            });
        })
        .expect("window update");

    cx.update(|cx| {
        let ws = workspace.read(cx);
        let vertical = ws.describe(cx);
        assert!(vertical.contains("row 0 tab 3: claude | Idle | Idle | 0s | picked\n"), "{vertical}");
        assert!(vertical.contains("row 1 tab 4: claude | Idle | Idle | 0s | after: \u{b7} 2\n"), "{vertical}");
    });
}
