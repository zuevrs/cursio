//! Performance and virtualization tests for the Sessions panel (`session_rows.rs`).

use super::*;
use crate::workspace::door_tests::{quiet_workspace, tab_of};
use crate::workspace::popover_kit::{spots, window};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::TestAppContext;

fn setup_workspace_with_300_sessions(ws: &mut Workspace) {
    let root = PathBuf::from("/tmp/perf-sessions-300");
    let tree = files::Tree::far(root.clone());
    ws.files.tree = Some(tree);
    ws.files.sessions.open = true;
    ws.files.card.more = true;
    let base = SystemTime::UNIX_EPOCH + Duration::from_secs(1_791_800_000);
    let mut list = Vec::with_capacity(300);
    for ix in 0..300 {
        list.push(sessions::Past {
            product: if ix % 2 == 0 { sessions::Product::Claude } else { sessions::Product::Codex },
            id: format!("session-{ix:03}"),
            title: format!("Session task number {ix:03}"),
            cwd: root.clone(),
            at: base - Duration::from_secs(ix as u64 * 60),
            file: None,
            named: false,
            archived: false,
        });
    }
    ws.files.card.earlier = Some(Earlier {
        id: 1,
        root: root.clone(),
        all: false,
        list,
        trouble: None,
        at: Instant::now(),
        digests: HashMap::new(),
    });
    ws.files.card.heard = Some(Heard {
        id: 1,
        root,
        roots: vec![PathBuf::from("/tmp/perf-sessions-300")],
        of: Vec::new(),
        caches: Vec::new(),
        at: Instant::now(),
    });
}

#[gpui_kit::test]
fn a_long_sessions_list_is_not_rebuilt_on_every_frame(cx: &mut TestAppContext) {
    let (_guard, handle, view) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[1], "main", window, cx);
        ws.files.following = ws.current_directory(cx);
        setup_workspace_with_300_sessions(&mut ws);
        ws
    });

    // Draw 5 consecutive frames of the Sessions panel with 300 sessions.
    let rect = Rect::new(0.0, 0.0, 260.0, 600.0);
    cx.update_window(handle, |_, window, cx| {
        for _ in 0..5 {
            let _ = view.update(cx, |ws, cx| {
                let _ = ws.card_sessions(rect, false, window, cx);
            });
        }
    })
    .expect("window is open");

    let rebuilds = view.read_with(cx, |ws, _| ws.files.card.sessions_rebuilds.get());
    assert_eq!(
        rebuilds, 1,
        "the merged, sorted and filtered sessions list should be built once across 5 unchanged frames, got {rebuilds}"
    );

    // Also verify virtualization: only the rows in view are built at the top, and scrolling to the bottom draws the last row.
    let top_map = spots(cx, handle, "session-earlier-");
    let rows_drawn_top = view.read_with(cx, |ws, _| ws.files.card.sessions_rows_drawn.get());
    assert!(
        rows_drawn_top > 0 && rows_drawn_top < 60,
        "only the visible slice of session rows should be built at the top, got {rows_drawn_top}"
    );
    assert!(top_map.contains_key("session-earlier-0"), "the first session row must be drawn at the top");
    assert!(!top_map.contains_key("session-earlier-299"), "the 300th session row must not be drawn when scrolled to the top");

    let row_h = calm::session_row_height();
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |ws, _| {
            ws.files.card.scroll_sessions.set_offset(gpui_kit::point(px(0.0), px(-(290.0 * row_h))));
        });
        window.render_frame(cx);
    })
    .expect("window is open");

    let bottom_map = spots(cx, handle, "session-earlier-");
    let rows_drawn_bottom = view.read_with(cx, |ws, _| ws.files.card.sessions_rows_drawn.get());
    assert!(
        rows_drawn_bottom > 0 && rows_drawn_bottom < 60,
        "only the visible slice of session rows should be built at the bottom, got {rows_drawn_bottom}"
    );
    assert!(bottom_map.contains_key("session-earlier-299"), "the 300th session row must be drawn when scrolled to the bottom");
    assert!(!bottom_map.contains_key("session-earlier-0"), "the first session row must not be drawn when scrolled to the bottom");
}
