//! Which sessions' files are read for the previews of the Sessions list, through the window: the rows that are in view, wherever the list is scrolled to and whatever is pinned, then the row that
//! has the ring. The files of the test are not there, so what is looked at is what is asked for (`digests_to_ask`) and what the draw of a frame leaves for it (`rows_seen`), and nothing is read.

use gpui_kit::test::TestWindowExt as _;
use super::*;
use crate::workspace::door_tests::{quiet_workspace, tab_of};
use crate::workspace::popover_kit::{spots, window};
use gpui_kit::{AnyWindowHandle, Entity, TestAppContext};

pub(super) const FOLDER: &str = "/tmp/previews-of-the-rows-in-view";
const SESSIONS: usize = 300;

/// What the ids of the sessions of one test carry: a pin is kept in a file of the process, and no other test shares a session with this one.
pub(super) fn this_run() -> u64 {
    session_marks::now_ms()
}

pub(super) fn id_of(run: u64, ix: usize) -> String {
    format!("view-{run}-{ix:03}")
}

/// The sessions of the test, newest first, each with a file that is not there.
pub(super) fn the_list(run: u64) -> Vec<sessions::Past> {
    let root = PathBuf::from(FOLDER);
    let base = SystemTime::UNIX_EPOCH + Duration::from_secs(1_791_800_000);
    (0..SESSIONS)
        .map(|ix| sessions::Past {
            product: sessions::Product::Claude,
            id: id_of(run, ix),
            title: format!("Session task number {ix:03}"),
            cwd: root.clone(),
            at: base - Duration::from_secs(ix as u64 * 60),
            file: Some(root.join(format!("{ix:03}.jsonl"))),
            named: false,
            archived: false,
        })
        .collect()
}

/// A window with the list, drawn.
pub(super) fn open(cx: &mut TestAppContext, run: u64) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>) {
    let (guard, handle, view) = window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[1], "main", window, cx);
        ws.files.following = ws.current_directory(cx);
        let root = PathBuf::from(FOLDER);
        ws.files.tree = Some(files::Tree::far(root.clone()));
        ws.ask_for_the_sessions();
        // All that were read are listed, as in the test of the long list (`session_perf_tests`).
        ws.files.card.more = usize::MAX;
        ws.found.clear();
        ws.files.card.set_test_earlier(root, the_list(run));
        ws
    });
    spots(cx, handle, "session-earlier-");
    cx.run_until_parked();
    (guard, handle, view)
}

/// The list is scrolled to `row` rows from its top and drawn.
pub(super) fn scroll_to(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>, row: f32) {
    let row_h = calm::session_row_height();
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |ws, _| ws.sidebar.scroll.set_offset(gpui_kit::point(px(0.0), px(-(row * row_h)))));
        window.render_frame(cx);
    })
    .expect("the window is open");
    spots(cx, handle, "session-earlier-");
    cx.run_until_parked();
}

pub(super) fn in_view(cx: &mut TestAppContext, view: &Entity<Workspace>) -> (usize, usize) {
    view.read_with(cx, |ws, _| ws.files.card.rows_seen.get()).expect("a frame drew the rows of the list")
}

/// The ids of the sessions whose files are asked for now, in the order they are asked.
fn asked(cx: &mut TestAppContext, view: &Entity<Workspace>) -> Vec<String> {
    view.read_with(cx, |ws, cx| ws.digests_to_ask(&PathBuf::from(FOLDER), cx).into_iter().map(|past| past.id).collect::<Vec<String>>())
}

#[gpui_kit::test]
fn the_files_of_the_rows_in_view_are_asked_for_first_at_the_top_and_when_the_list_is_scrolled(cx: &mut TestAppContext) {
    let run = this_run();
    let (_guard, handle, view) = open(cx, run);
    let top = in_view(cx, &view);
    assert_eq!(top.0, 0, "the list is at its top");
    let at_the_top = asked(cx, &view);
    assert_eq!(at_the_top.first(), Some(&id_of(run, 0)), "the newest session is the first row in view, and the first that is read");

    scroll_to(cx, handle, &view, 150.0);
    let seen = in_view(cx, &view);
    assert!(seen.0 <= 150 && 150 < seen.1, "the rows that were drawn are the ones at row 150: {seen:?}");
    let there = asked(cx, &view);
    let in_the_run: Vec<String> = (seen.0..seen.1).take(there.len()).map(|ix| id_of(run, ix)).collect();
    assert_eq!(there[..in_the_run.len()], in_the_run[..], "the rows in view are read first, from the first of them, and not the first rows of the list");
    assert!(!there.contains(&id_of(run, 0)), "the top of the list, out of view, is not read before the rows under the view");
}

#[gpui_kit::test]
fn the_rows_that_are_in_view_after_the_list_is_scrolled_are_asked_for_by_the_frame_that_drew_them(cx: &mut TestAppContext) {
    let run = this_run();
    let (_guard, handle, view) = open(cx, run);
    scroll_to(cx, handle, &view, 120.0);
    let (listed, seen, asked_for) = view.read_with(cx, |ws, _| (ws.files.card.earlier.as_ref().map(|earlier| earlier.id), ws.files.card.rows_seen.get(), ws.files.card.digests_for));
    assert!(seen.is_some(), "a frame drew the rows");
    assert_eq!(asked_for, listed.map(|id| (id, seen)), "the files were asked for again, for the list that is shown and the rows that are in view now");
}

#[gpui_kit::test]
fn the_row_with_the_ring_is_asked_for_right_after_the_rows_in_view(cx: &mut TestAppContext) {
    let run = this_run();
    let (_guard, _handle, view) = open(cx, run);
    let (from, to) = in_view(cx, &view);
    assert!(to - from < DIGESTS, "the test list has fewer rows in view than the most that are read: {from}..{to}");
    // The keys went to a row far under the view (no frame has brought it into view yet).
    view.update(cx, |ws, _| {
        ws.files.card.session_pick = 250;
        ws.files.card.ring_engaged = true;
    });
    let wanted = asked(cx, &view);
    assert_eq!(wanted[to - from], id_of(run, 250), "after the rows in view and before the rows under them");
    assert_eq!(wanted[to - from + 1], id_of(run, to), "and the rows under the view go on after it");
}

#[gpui_kit::test]
fn a_pinned_row_is_read_with_the_rows_in_view_whatever_its_place_in_the_list_was(cx: &mut TestAppContext) {
    let run = this_run();
    let (_guard, handle, view) = open(cx, run);
    let key = sessions::name_key(sessions::Product::Claude, &id_of(run, 200));
    cx.update(|cx| view.update(cx, |ws, cx| ws.toggle_session_pin(&key, cx)));
    spots(cx, handle, "session-earlier-");
    cx.run_until_parked();
    let wanted = asked(cx, &view);
    assert_eq!(wanted.first(), Some(&id_of(run, 200)), "a pinned session stands first in the list, so it is the first row in view");
    assert_eq!(wanted.get(1), Some(&id_of(run, 0)), "and the rows that stood first follow it");
}

#[gpui_kit::test]
fn a_go_for_a_list_that_has_been_replaced_is_kept_and_is_the_last_of_its_read(cx: &mut TestAppContext) {
    let run = this_run();
    let (_guard, _handle, view) = open(cx, run);
    let root = PathBuf::from(FOLDER);
    let (listed, seen) = view.read_with(cx, |ws, _| (ws.files.card.earlier.as_ref().map(|earlier| earlier.id).expect("a list"), ws.files.card.rows_seen.get()));
    let digest = sessions::Digest { recap: Some("Said it".into()), ..sessions::Digest::default() };

    let still = cx.update(|cx| view.update(cx, |ws, cx| ws.digests_arrived(&root, listed, seen, vec![(id_of(run, 3), digest.clone())], cx)));
    assert!(still, "the list is the one that was asked for, and so are the rows in view: the next go is made");

    // The list is read again and lands: the next go of the read that was going is not made, and what it has said is kept for the session all the same.
    cx.update(|cx| {
        view.update(cx, |ws, cx| {
            let all = ws.session_all();
            ws.earlier_arrived(root.clone(), all, Ok((the_list(run), false, Vec::new())), cx)
        })
    });
    let still = cx.update(|cx| view.update(cx, |ws, cx| ws.digests_arrived(&root, listed, seen, vec![(id_of(run, 4), digest.clone())], cx)));
    assert!(!still, "another list is shown now");
    let kept = view.read_with(cx, |ws, _| {
        let earlier = ws.files.card.earlier.as_ref().expect("a list");
        (earlier.digests.get(&id_of(run, 3)).cloned(), earlier.digests.get(&id_of(run, 4)).cloned())
    });
    assert_eq!(kept, (Some(digest.clone()), Some(digest)), "what was said is kept for the sessions, by their ids, across a list that is read again");

    // The rows in view moved on: the next go is not made either.
    let now = view.read_with(cx, |ws, _| ws.files.card.earlier.as_ref().map(|earlier| earlier.id).expect("a list"));
    view.update(cx, |ws, _| ws.files.card.rows_seen.set(Some((200, 220))));
    let still = cx.update(|cx| view.update(cx, |ws, cx| ws.digests_arrived(&root, now, seen, Vec::new(), cx)));
    assert!(!still, "other rows are in view than the go was made for");
}
