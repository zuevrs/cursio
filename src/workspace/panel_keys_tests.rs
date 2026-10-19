//! Keyboard navigation and focus tests for the three panels beside the panes (`Sessions`, `Files`, `Changes`).

use super::*;
use crate::disk::Change;
use crate::gitops::{Branch, File, Kind, Status};
use crate::workspace::door_tests::{quiet_workspace, tab_of};
use crate::workspace::popover_kit::window;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::TestAppContext;
use std::fs;
use std::sync::atomic::{AtomicU64, Ordering};

static NEXT_DIR: AtomicU64 = AtomicU64::new(0);

fn temp_folder(tag: &str) -> PathBuf {
    let n = NEXT_DIR.fetch_add(1, Ordering::Relaxed);
    let path = std::env::temp_dir().join(format!("cursio-panel-keys-{tag}-{}-{n}", std::process::id()));
    let _ = fs::remove_dir_all(&path);
    fs::create_dir_all(&path).unwrap();
    path
}

fn setup_changes(ws: &mut Workspace, root: &Path) {
    let mut tree = files::Tree::new(root.to_path_buf());
    let mut changes = Vec::new();
    let mut status_files = Vec::new();
    for path in ["src/a.rs", "src/b.rs", "src/c.rs"] {
        changes.push(Change {
            path: path.to_string(),
            mark: files::Mark::Modified,
        });
        status_files.push(File {
            path: path.to_string(),
            from: None,
            index: None,
            worktree: Some(Kind::Modified),
            conflict: None,
            untracked: false,
        });
    }
    tree.set_changes(changes.clone());
    ws.files.tree = Some(tree);
    ws.files.card.ship.read = Some(ship::Read {
        root: root.to_path_buf(),
        status: Status {
            branch: Branch {
                name: Some("main".to_string()),
                oid: Some("0123456789abcdef".to_string()),
                upstream: None,
                ahead: 0,
                behind: 0,
            },
            files: status_files,
            more: 0,
        },
        branch_changes: None,
        at: Instant::now(),
        of: changes,
        settled: Vec::new(),
    });
    ws.files.card.ship.reading = None;
}

#[gpui_kit::test]
fn panel_keys_open_and_focus_sessions_files_and_changes_walk_rows_and_escape_returns_to_pane(cx: &mut TestAppContext) {
    let dir = temp_folder("panels");
    let src = dir.join("src");
    fs::create_dir_all(&src).unwrap();
    fs::write(src.join("a.rs"), "pub fn a() {}\n").unwrap();
    fs::write(src.join("b.rs"), "pub fn b() {}\n").unwrap();
    fs::write(dir.join("README.md"), "# readme\n").unwrap();

    let (_guard, handle, view) = window(cx, |window, cx| {
        crate::app::bind_keys(cx);
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[1], "main", window, cx);
        if let Some(pane) = ws.panes.get(&1) {
            pane.terminal.update(cx, |t, _| t.cwd = Some(dir.clone()));
        }
        ws.files.following = Some(dir.clone());
        setup_changes(&mut ws, &dir);
        ws.focus_current(window, cx);
        ws
    });

    // Initially panels are closed and the active pane has the keyboard.
    let (sessions_open, files_open, pane_focused) = cx
        .update_window(handle, |_, window, cx| {
            let ws = view.read(cx);
            let pane_focused = ws.panes.get(&1).unwrap().view.read(cx).focus.is_focused(window);
            (ws.files.sessions.open, ws.files.open, pane_focused)
        })
        .unwrap();
    assert!(!sessions_open && !files_open && pane_focused);

    // 1. `cmd-alt-f` (`FocusFiles`) opens the Files panel and puts the keyboard on `files-tree`.
    cx.update_window(handle, |_, window, cx| {
        window.press("cmd-alt-f", cx);
        window.render_frame(cx);
        window.render_frame(cx);
    })
    .unwrap();
    let (files_open, stop_name, selected_ix) = cx
        .update_window(handle, |_, window, cx| {
            let ws = view.read(cx);
            let sel = ws.files.list.as_ref().and_then(|l| l.read(cx).selected_index());
            (ws.files.open && ws.files.card.view == card::View::Files, controls::stop_here(window), sel)
        })
        .unwrap();
    assert!(files_open, "cmd-alt-f must open the Files panel");
    assert_eq!(stop_name.as_deref(), Some("files-tree"), "cmd-alt-f must focus the files tree");
    assert_eq!(selected_ix, Some(0), "initial selected row in files tree is 0");

    // `Down` walks to row 1 (`README.md`), `Right` on row 0 (`src` folder) unfolds it.
    cx.update_window(handle, |_, window, cx| {
        window.press("right", cx);
        window.render_frame(cx);
    })
    .unwrap();
    cx.executor().run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("down", cx);
        window.render_frame(cx);
    })
    .unwrap();
    let selected_after_down = cx
        .update_window(handle, |_, _, cx| {
            view.read(cx).files.list.as_ref().and_then(|l| l.read(cx).selected_index())
        })
        .unwrap();
    assert_eq!(selected_after_down, Some(1), "Down moves selection to row 1");

    // `Esc` returns keyboard focus to the active pane.
    cx.update_window(handle, |_, window, cx| {
        window.press("escape", cx);
        window.render_frame(cx);
    })
    .unwrap();
    let pane_focused_after_esc = cx
        .update_window(handle, |_, window, cx| {
            view.read(cx).panes.get(&1).unwrap().view.read(cx).focus.is_focused(window)
        })
        .unwrap();
    assert!(pane_focused_after_esc, "Escape in Files tree must return keyboard focus to the pane");

    // 2. `cmd-alt-c` (`FocusChanges`) switches the right panel to Changes and focuses `changes-list`.
    cx.update_window(handle, |_, window, cx| {
        window.press("cmd-alt-c", cx);
        window.render_frame(cx);
        window.render_frame(cx);
    })
    .unwrap();
    let (is_changes, stop_name, change_pick) = cx
        .update_window(handle, |_, window, cx| {
            let ws = view.read(cx);
            (
                ws.files.open && ws.files.card.view == card::View::Changes,
                controls::stop_here(window),
                ws.files.card.change_pick,
            )
        })
        .unwrap();
    assert!(is_changes, "cmd-alt-c must switch to Changes view");
    assert_eq!(stop_name.as_deref(), Some("changes-list"), "cmd-alt-c must focus changes-list");
    assert_eq!(change_pick, 0);

    // `Down` walks to change 1, `Left` folds the changes list, `Right` unfolds it, `Esc` returns to pane.
    cx.update_window(handle, |_, window, cx| {
        window.press("down", cx);
        window.render_frame(cx);
    })
    .unwrap();
    assert_eq!(view.read_with(cx, |ws, _| ws.files.card.change_pick), 1);

    cx.update_window(handle, |_, window, cx| {
        window.press("left", cx);
        window.render_frame(cx);
    })
    .unwrap();
    assert!(view.read_with(cx, |ws, _| ws.files.card.changes_folded));

    cx.update_window(handle, |_, window, cx| {
        window.press("right", cx);
        window.render_frame(cx);
        window.press("escape", cx);
        window.render_frame(cx);
    })
    .unwrap();
    let (unfolded, back_in_pane) = cx
        .update_window(handle, |_, window, cx| {
            let ws = view.read(cx);
            (
                !ws.files.card.changes_folded,
                ws.panes.get(&1).unwrap().view.read(cx).focus.is_focused(window),
            )
        })
        .unwrap();
    assert!(unfolded && back_in_pane);

    // 3. `cmd-alt-s` (`FocusSessions`) opens the Sessions panel and focuses `sessions-list`.
    cx.update_window(handle, |_, window, cx| {
        window.press("cmd-alt-s", cx);
        window.render_frame(cx);
        window.render_frame(cx);
    })
    .unwrap();
    let (sessions_open, stop_name) = cx
        .update_window(handle, |_, window, cx| {
            let ws = view.read(cx);
            (ws.files.sessions.open, controls::stop_here(window))
        })
        .unwrap();
    assert!(sessions_open, "cmd-alt-s must open the Sessions panel");
    assert_eq!(stop_name.as_deref(), Some("sessions-list"), "cmd-alt-s must focus sessions-list");

    // `Esc` in Sessions panel returns focus to the pane.
    cx.update_window(handle, |_, window, cx| {
        window.press("escape", cx);
        window.render_frame(cx);
    })
    .unwrap();
    let back_in_pane = cx
        .update_window(handle, |_, window, cx| {
            view.read(cx).panes.get(&1).unwrap().view.read(cx).focus.is_focused(window)
        })
        .unwrap();
    assert!(back_in_pane, "Escape in Sessions list must return keyboard focus to the pane");

    let _ = fs::remove_dir_all(&dir);
}
