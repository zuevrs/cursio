//! A list of sessions that is scrolled down stays where the person left it when newer sessions land above the view, through the window: the session that stood at a place stands there after the read
//! that found them, and under a pointer that rests the row is the same session. At the top of the list what lands is seen to land.

use super::session_previews_tests::{FOLDER, in_view, open, scroll_to, the_list, this_run};
use super::*;
use crate::workspace::popover_kit::spots;
use gpui_kit::{Entity, TestAppContext};

/// Three sessions that are newer than all of the list of the test, newest first.
fn newer(run: u64) -> Vec<sessions::Past> {
    let root = PathBuf::from(FOLDER);
    let base = SystemTime::UNIX_EPOCH + Duration::from_secs(1_791_800_000);
    (0..3u64)
        .map(|ix| sessions::Past {
            product: sessions::Product::Claude,
            id: format!("newer-{run}-{ix}"),
            title: format!("Newer task number {ix}"),
            cwd: root.clone(),
            at: base + Duration::from_secs((3 - ix) * 60),
            file: Some(root.join(format!("newer-{ix}.jsonl"))),
            named: false,
            archived: false,
        })
        .collect()
}

/// The list is read again and lands with the three newer sessions over the rest.
fn land_the_newer(cx: &mut TestAppContext, view: &Entity<Workspace>, run: u64) {
    let root = PathBuf::from(FOLDER);
    let mut list = newer(run);
    list.extend(the_list(run));
    cx.update(|cx| {
        view.update(cx, |ws, cx| {
            let all = ws.session_all();
            ws.earlier_arrived(root.clone(), all, Ok((list, false, Vec::new())), cx)
        })
    });
}

/// Where a row stands, from the top of the window.
fn top_of(rows: &std::collections::BTreeMap<String, [f32; 4]>, ix: usize) -> f32 {
    rows.get(&format!("session-earlier-{ix}")).unwrap_or_else(|| panic!("row {ix} is drawn: {:?}", rows.keys().collect::<Vec<_>>()))[1]
}

#[gpui_kit::test]
fn a_list_that_is_scrolled_down_keeps_its_session_in_place_when_newer_ones_land_above(cx: &mut TestAppContext) {
    let run = this_run();
    let (_guard, handle, view) = open(cx, run);
    scroll_to(cx, handle, &view, 150.0);
    let (from, to) = in_view(cx, &view);
    // A session in the middle of what is drawn: it stands in view.
    let row = (from + to) / 2;
    let was = top_of(&spots(cx, handle, "session-earlier-"), row);

    land_the_newer(cx, &view, run);
    let now = top_of(&spots(cx, handle, "session-earlier-"), row + 3);
    assert!((now - was).abs() < 1.0, "the session that was row {row} is row {} now and stands at {now}, where it stood at {was}", row + 3);
}

#[gpui_kit::test]
fn a_list_that_is_read_again_with_nothing_new_does_not_move(cx: &mut TestAppContext) {
    let run = this_run();
    let (_guard, handle, view) = open(cx, run);
    scroll_to(cx, handle, &view, 150.0);
    let (from, to) = in_view(cx, &view);
    let row = (from + to) / 2;
    let was = top_of(&spots(cx, handle, "session-earlier-"), row);

    let root = PathBuf::from(FOLDER);
    let list = the_list(run);
    cx.update(|cx| {
        view.update(cx, |ws, cx| {
            let all = ws.session_all();
            ws.earlier_arrived(root.clone(), all, Ok((list, false, Vec::new())), cx)
        })
    });
    let now = top_of(&spots(cx, handle, "session-earlier-"), row);
    assert!((now - was).abs() < 1.0, "the rows stand where they stood: {was} then and {now} now");
}

#[gpui_kit::test]
fn a_list_at_its_top_shows_the_newer_sessions_that_land_there(cx: &mut TestAppContext) {
    let run = this_run();
    let (_guard, handle, view) = open(cx, run);
    let first = top_of(&spots(cx, handle, "session-earlier-"), 0);

    land_the_newer(cx, &view, run);
    let rows = spots(cx, handle, "session-earlier-");
    assert!((top_of(&rows, 0) - first).abs() < 1.0, "the first row is still at the top of the list, and it is a newer session now");
    assert!(top_of(&rows, 3) > top_of(&rows, 0), "the session that was first is under the three that landed");
}
