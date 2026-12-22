//! The ring of the keys on the Sessions list and the lists that land late, through the window: a read that lands above the ring (the whole list after the first rows) leaves the ring on its session, and
//! Return is for that one; a read for a project that is not in front is let go and does not take the place of the list that is shown.

use super::session_archive_tests::{ROOT, key, panel, past, settle};
use super::*;
use gpui_kit::{Entity, TestAppContext};

/// A list that lands as a read of the disk brings it, for the project at `root`.
fn land(cx: &mut TestAppContext, view: &Entity<Workspace>, root: PathBuf, list: Vec<sessions::Past>) {
    cx.update(|cx| {
        view.update(cx, |ws, cx| {
            let all = ws.session_all();
            ws.earlier_arrived(root, all, Ok((list, false, Vec::new())), cx)
        })
    });
}

/// The key of the session that has the ring, where the stop it is on is a session.
fn under_the_ring(cx: &mut TestAppContext, view: &Entity<Workspace>) -> Option<String> {
    view.read_with(cx, |ws, cx| {
        let root = ws.sessions_root()?;
        let at = ws.files.card.session_pick;
        ws.shown_earlier_rows(&root, cx).get(at).map(|(item, _)| item.key.clone())
    })
}

fn ring_at(cx: &mut TestAppContext, view: &Entity<Workspace>) -> usize {
    view.read_with(cx, |ws, _| ws.files.card.session_pick)
}

/// The ids of the sessions of one test: the marks that a press leaves are kept for the whole run, so no test shares a session with another.
fn ids() -> impl Fn(&str) -> String {
    let run = session_marks::now_ms();
    move |name| format!("landed-{run}-{name}")
}

#[gpui_kit::test]
fn the_ring_stays_on_its_session_when_a_longer_list_lands_above_it(cx: &mut TestAppContext) {
    let id = ids();
    let (a, b, c) = (past(&id("a"), "Fix the loader", 60), past(&id("b"), "Write the changelog", 120), past(&id("c"), "Tune the build", 180));
    let (_guard, handle, view) = panel(cx, 244.0, vec![a.clone(), b.clone(), c.clone()]);
    settle(cx, handle);
    cx.update(|cx| view.update(cx, |ws, _| ws.walked_to(1, 3)));
    assert_eq!(under_the_ring(cx, &view), Some(key(&b)), "the keys walked to the second row");

    // What the first read of a long list brought was its first rows; the whole list has two sessions that are newer than all of them.
    let (n1, n2) = (past(&id("n1"), "Add the sheet", 10), past(&id("n2"), "Fix the sheet", 20));
    land(cx, &view, PathBuf::from(ROOT), vec![n1, n2, a, b.clone(), c]);
    assert_eq!(under_the_ring(cx, &view), Some(key(&b)), "the ring is on the session it was on, which is the fourth row now");
    assert_eq!(ring_at(cx, &view), 3);
}

#[gpui_kit::test]
fn a_ring_that_the_keys_never_moved_stays_on_the_first_row(cx: &mut TestAppContext) {
    let id = ids();
    let (a, b) = (past(&id("a"), "Fix the loader", 60), past(&id("b"), "Write the changelog", 120));
    let (_guard, handle, view) = panel(cx, 244.0, vec![a.clone(), b.clone()]);
    settle(cx, handle);
    assert_eq!(under_the_ring(cx, &view), Some(key(&a)));

    let newer = past(&id("newer"), "Add the sheet", 10);
    land(cx, &view, PathBuf::from(ROOT), vec![newer.clone(), a, b]);
    assert_eq!(under_the_ring(cx, &view), Some(key(&newer)), "nobody went to the first row: it is the first stop, whichever session stands there");
}

#[gpui_kit::test]
fn a_ring_whose_session_is_gone_from_the_list_stays_at_its_number(cx: &mut TestAppContext) {
    let id = ids();
    let (a, b, c) = (past(&id("a"), "Fix the loader", 60), past(&id("b"), "Write the changelog", 120), past(&id("c"), "Tune the build", 180));
    let (_guard, handle, view) = panel(cx, 244.0, vec![a.clone(), b.clone(), c.clone()]);
    settle(cx, handle);
    cx.update(|cx| view.update(cx, |ws, _| ws.walked_to(1, 3)));

    land(cx, &view, PathBuf::from(ROOT), vec![a, c.clone()]);
    assert_eq!(under_the_ring(cx, &view), Some(key(&c)), "the session it was on is not listed any more: the next row has the ring, as when a row is put away");
}

/// Four sessions, newest first, and a window whose keys have walked to the second.
fn four_with_the_ring_on_the_second(cx: &mut TestAppContext) -> (crate::probe::WindowGuard, Entity<Workspace>, Vec<sessions::Past>) {
    let id = ids();
    let list: Vec<sessions::Past> = [("a", 60), ("b", 120), ("c", 180), ("d", 240)].iter().map(|(name, minutes)| past(&id(name), &format!("Task {name}"), *minutes)).collect();
    let (guard, handle, view) = panel(cx, 244.0, list.clone());
    settle(cx, handle);
    cx.update(|cx| view.update(cx, |ws, _| ws.walked_to(1, 4)));
    assert_eq!(under_the_ring(cx, &view), Some(key(&list[1])), "the keys walked to the second row");
    (guard, view, list)
}

#[gpui_kit::test]
fn the_ring_stays_on_its_session_when_a_press_pins_a_session_that_stood_under_it(cx: &mut TestAppContext) {
    let (_guard, view, list) = four_with_the_ring_on_the_second(cx);
    // The press on the pin of the last row puts that session first: every row over it moves down by one.
    let last = key(&list[3]);
    cx.update(|cx| view.update(cx, |ws, cx| ws.toggle_session_pin(&last, cx)));
    assert_eq!(under_the_ring(cx, &view), Some(key(&list[1])), "the ring is on the session it was on, which is the third row now");
    assert_eq!(ring_at(cx, &view), 2);
}

#[gpui_kit::test]
fn the_ring_stays_on_its_session_when_the_marks_of_another_window_pin_one_under_it(cx: &mut TestAppContext) {
    let (_guard, view, list) = four_with_the_ring_on_the_second(cx);
    let last = key(&list[3]);
    cx.update(|cx| {
        view.update(cx, |ws, cx| {
            // Another window wrote the file; this one reads it when the time of what it read is up.
            let _ = session_marks::edit_all(&session_marks::path(), &[], &[(last.clone(), Edit::Pin(true))], session_marks::now_ms());
            ws.files.card.marks_at = None;
            ws.card_read_marks(cx);
        })
    });
    assert_eq!(under_the_ring(cx, &view), Some(key(&list[1])), "the ring is on the session it was on, which is the third row now");
    assert_eq!(ring_at(cx, &view), 2);
}

#[gpui_kit::test]
fn a_read_for_a_project_that_is_not_in_front_does_not_take_the_place_of_the_list_that_is_shown(cx: &mut TestAppContext) {
    let id = ids();
    let (a, b, c) = (past(&id("a"), "Fix the loader", 60), past(&id("b"), "Write the changelog", 120), past(&id("c"), "Tune the build", 180));
    let (_guard, handle, view) = panel(cx, 244.0, vec![a.clone(), b.clone(), c.clone()]);
    settle(cx, handle);
    cx.update(|cx| view.update(cx, |ws, _| ws.walked_to(1, 3)));

    // The hand went to another project while this one was read: what lands for it is no one's here.
    let late = vec![past(&id("late-1"), "Fix the loader", 5), past(&id("late-2"), "Write the changelog", 6)];
    land(cx, &view, PathBuf::from(ROOT).join("elsewhere"), late);
    let (root, rows) = view.read_with(cx, |ws, _| {
        let earlier = ws.files.card.earlier.as_ref().expect("the list of the project in front is there");
        (earlier.root.clone(), earlier.list.len())
    });
    assert_eq!((root, rows), (PathBuf::from(ROOT), 3), "the list that is shown is still the one of the project in front");
    assert_eq!(under_the_ring(cx, &view), Some(key(&b)), "and the ring is on its session");

    // What lands for the project in front takes its place.
    land(cx, &view, PathBuf::from(ROOT), vec![a, b, c, past(&id("d"), "Tidy the notes", 240)]);
    assert_eq!(view.read_with(cx, |ws, _| ws.files.card.earlier.as_ref().map(|earlier| earlier.list.len())), Some(4));
}
