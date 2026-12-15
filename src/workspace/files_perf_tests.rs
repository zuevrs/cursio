//! Performance tests for the Files tree panel (`files_panel.rs`).

use super::*;
use crate::workspace::door_tests::{quiet_workspace, tab_of};
use crate::workspace::popover_kit::window;
use gpui_kit::TestAppContext;
use gpui_kit::test::TestWindowExt as _;
use std::fs;
use std::sync::atomic::{AtomicU64, Ordering};

static NEXT_DIR: AtomicU64 = AtomicU64::new(0);

fn temp_folder(tag: &str) -> PathBuf {
    let n = NEXT_DIR.fetch_add(1, Ordering::Relaxed);
    let path = std::env::temp_dir().join(format!("cursio-files-perf-{tag}-{}-{n}", std::process::id()));
    let _ = fs::remove_dir_all(&path);
    fs::create_dir_all(&path).unwrap();
    path
}

#[gpui_kit::test]
fn a_folder_that_opens_is_listed_off_the_ui_thread(cx: &mut TestAppContext) {
    let dir = temp_folder("bg-open");
    let sub = dir.join("sub");
    fs::create_dir_all(&sub).unwrap();
    for ix in 0..50 {
        fs::write(sub.join(format!("file-{ix:03}.rs")), "// code\n").unwrap();
    }

    let (_guard, handle, view) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[1], "main", window, cx);
        if let Some(pane) = ws.panes.get(&1) {
            pane.terminal.update(cx, |t, _| t.cwd = Some(dir.clone()));
        }
        ws.files.open = true;
        ws.files.card.view = card::View::Files;
        ws.files.following = Some(dir.clone());
        ws.files.tree = Some(files::Tree::new(dir.clone()));
        ws
    });

    // Click to open `sub`: before the background executor runs, `sub` is marked open and waiting, not synchronously read on the UI thread.
    let sub_clone = sub.clone();
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |ws, cx| {
            ws.file_clicked(&sub_clone, true, window, cx);
        });
    })
    .expect("window is open");

    let waiting_before_bg = view.read_with(cx, |ws, _| {
        let tree = ws.files.tree.as_ref().expect("tree exists");
        assert!(tree.is_open(&sub), "folder is marked open immediately");
        tree.is_waiting()
    });
    assert!(
        waiting_before_bg,
        "opening a folder must defer disk::list to the background executor rather than reading on the UI thread"
    );

    // Run the background executor to completion: the folder listing arrives and `sub` is no longer waiting.
    cx.executor().run_until_parked();

    let (waiting_after_bg, rows_len) = view.read_with(cx, |ws, _| {
        let tree = ws.files.tree.as_ref().expect("tree exists");
        (tree.is_waiting(), tree.rows().len())
    });
    assert!(!waiting_after_bg, "folder listing must be filled after the background task finishes");
    assert_eq!(rows_len, 51, "root folder `sub` plus its 50 files must be in the tree");

    let _ = fs::remove_dir_all(&dir);
}

#[gpui_kit::test]
fn an_unchanged_tree_does_not_rebuild_its_list(cx: &mut TestAppContext) {
    let dir = temp_folder("unchanged");
    let sub = dir.join("src");
    fs::create_dir_all(&sub).unwrap();
    for ix in 0..200 {
        fs::write(sub.join(format!("mod_{ix:03}.rs")), "pub fn f() {}\n").unwrap();
    }

    let (_guard, handle, view) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[1], "main", window, cx);
        if let Some(pane) = ws.panes.get(&1) {
            pane.terminal.update(cx, |t, _| t.cwd = Some(dir.clone()));
        }
        ws.files.open = true;
        ws.files.card.view = card::View::Files;
        ws.files.following = Some(dir.clone());
        let mut tree = files::Tree::new(dir.clone());
        tree.toggle(&sub);
        ws.files.tree = Some(tree);
        ws
    });

    // `window(...)` renders the initial frame, which calls `follow_files` -> `sync_files_list` once.
    let initial_rebuilds = view.read_with(cx, |ws, _| ws.files.list_rebuilds.get());
    assert_eq!(initial_rebuilds, 1, "initial frame builds the list once");

    // Draw 5 consecutive frames with the Files panel open and nothing changed in the tree. MENDED to the new fact: the head of the panel fades a control in by a state that belongs to the view
    // that is being drawn (`quiet::reveal`), so the panel is drawn by the window's own frames and not by a call of `render_files` from outside one.
    cx.update_window(handle, |_, window, cx| {
        for _ in 0..5 {
            view.update(cx, |ws, cx| ws.sync_files_list(cx));
            window.render_frame(cx);
        }
    })
    .expect("window is open");

    let rebuilds_after_frames = view.read_with(cx, |ws, _| ws.files.list_rebuilds.get());
    assert_eq!(
        rebuilds_after_frames, 1,
        "an unchanged tree must not rebuild its list across frames, got {rebuilds_after_frames}"
    );

    // Mutate the tree (e.g., set git changes): revision increments and the next sync rebuilds once.
    cx.update_window(handle, |_, _, cx| {
        view.update(cx, |ws, cx| {
            ws.files.tree.as_mut().unwrap().set_changes(vec![crate::disk::Change {
                path: "src/mod_000.rs".into(),
                mark: crate::disk::Mark::Modified,
                from: None,
            }]);
            ws.sync_files_list(cx);
            ws.sync_files_list(cx);
        });
    })
    .expect("window is open");

    let rebuilds_after_change = view.read_with(cx, |ws, _| ws.files.list_rebuilds.get());
    assert_eq!(rebuilds_after_change, 2, "changing the tree bumps revision and rebuilds once");

    let _ = fs::remove_dir_all(&dir);
}
