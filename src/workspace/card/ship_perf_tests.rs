//! Performance and virtualization tests for the Changes panel (`ship_view.rs`).

use super::*;
use crate::disk::Change;
use crate::gitops::{Branch, File, Kind, Status};
use crate::workspace::door_tests::{quiet_workspace, tab_of};
use crate::workspace::popover_kit::{spots, window};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::TestAppContext;

fn setup_workspace_with_500_changes(ws: &mut Workspace) {
    let root = PathBuf::from("/tmp/perf-changes-500");
    let mut tree = files::Tree::far(root.clone());
    let mut changes = Vec::with_capacity(500);
    let mut status_files = Vec::with_capacity(500);
    let mut counts = HashMap::with_capacity(500);
    for ix in 0..500 {
        let path = format!("src/mod_{ix:03}.rs");
        changes.push(Change {
            path: path.clone(),
            mark: files::Mark::Modified,
            from: None,
        });
        status_files.push(File {
            path: path.clone(),
            from: None,
            index: None,
            worktree: Some(Kind::Modified),
            conflict: None,
            untracked: false,
        });
        counts.insert(path, diff::Count { added: ix + 1, removed: 1, binary: false });
    }
    tree.set_changes(changes.clone());
    ws.files.tree = Some(tree);
    ws.files.open = true;
    ws.files.card.view = View::Changes;
    ws.files.card.counted = Some(Counted::new(root.clone(), changes.clone(), counts));
    ws.files.card.ship.read = Some(ship::Read {
        root,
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
        // A read is believed for six seconds of the wall clock and then git is asked again (`ship_follow`): a test that is held up for longer (a loaded
        // machine) would find git asked in the middle of its frames, hence the read is dated an hour ahead, as `rules_tests/hit_tests.rs` does.
        at: Instant::now() + std::time::Duration::from_secs(3600),
        of: changes,
        settled: Vec::new(),
    });
    // Prevent background git tasks from spawning in the unit test.
    ws.files.card.ship.reading = None;
}

#[gpui_kit::test]
fn the_line_counts_of_500_changed_files_are_looked_up_once(cx: &mut TestAppContext) {
    let (_guard, handle, view) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[1], "main", window, cx);
        ws.files.following = ws.current_directory(cx);
        setup_workspace_with_500_changes(&mut ws);
        ws
    });

    // Draw 5 consecutive frames of the Changes panel with 500 changed files.
    cx.update_window(handle, |_, window, cx| {
        for _ in 0..5 {
            view.update(cx, |ws, cx| {
                let _ = ws.card_changes(280.0, 836.0, window, cx);
            });
        }
    })
    .expect("window is open");

    let lookups = view.read_with(cx, |ws, _| ws.files.card.changes_count_lookups.get());
    assert_eq!(
        lookups, 500,
        "each of the 500 changed files should have its line count looked up once across unchanged frames, got {lookups}"
    );
}

#[gpui_kit::test]
fn the_changes_list_draws_only_the_rows_in_view(cx: &mut TestAppContext) {
    let (_guard, handle, view) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[1], "main", window, cx);
        ws.files.following = ws.current_directory(cx);
        setup_workspace_with_500_changes(&mut ws);
        ws
    });

    // Render at the top of the list.
    let top_map = spots(cx, handle, "change-");
    let rows_drawn_top = view.read_with(cx, |ws, _| ws.files.card.changes_rows_drawn.get());
    assert!(
        rows_drawn_top > 0 && rows_drawn_top < 60,
        "only the visible slice of rows should be built at the top, got {rows_drawn_top}"
    );
    assert!(top_map.contains_key("change-0"), "the first row must be drawn at the top of the list");
    assert!(!top_map.contains_key("change-499"), "the 500th row must not be drawn when scrolled to the top");

    // Scroll to the bottom of `#card-changes-list` and verify the last row is drawn and the first row is not.
    let row_h = calm::change_row_height();
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |ws, _| {
            ws.files.card.scroll_changes.set_offset(gpui_kit::point(px(0.0), px(-(490.0 * row_h))));
        });
        window.render_frame(cx);
    })
    .expect("window is open");

    let bottom_map = spots(cx, handle, "change-");
    let rows_drawn_bottom = view.read_with(cx, |ws, _| ws.files.card.changes_rows_drawn.get());
    assert!(
        rows_drawn_bottom > 0 && rows_drawn_bottom < 60,
        "only the visible slice of rows should be built at the bottom, got {rows_drawn_bottom}"
    );
    assert!(bottom_map.contains_key("change-499"), "the 500th row must be drawn when scrolled to the bottom");
    assert!(!bottom_map.contains_key("change-0"), "the first row must not be drawn when scrolled to the bottom");
}
