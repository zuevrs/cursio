//! The place of the window of a lease at the tick (`Live::poll`, `Live::on_window_moved`, `Live::window_place_of`): the platform is asked where the window stands, and nothing else, and a window that
//! anything moved, the agent or not, is told once to the Thread that holds its lease and to no other. The first place seen is where the window is taken to have been, a place that the platform cannot
//! say is no move, and a lease that is over is told of nothing. The platform is a stand-in: no window, screen, key or permission of a computer is touched.

use super::*;

/// Where the stand-in's window stands, `x` points from the left edge.
fn at(x: f64) -> Rect {
    Rect { x, y: 80.0, w: 400.0, h: 300.0 }
}

/// Who is told that the window moved from now on, in order: the Thread and where the window is.
fn moved_of(open: &Opened) -> Arc<Mutex<Vec<(String, Rect)>>> {
    let told = Arc::new(Mutex::new(Vec::<(String, Rect)>::new()));
    let into = told.clone();
    open.live.on_window_moved(move |thread, now| into.locked().push((thread.to_string(), now)));
    told
}

fn stands(open: &Opened, place: Option<Rect>) {
    *open.machine.place.locked() = place;
}

#[test]
fn a_window_that_anything_moves_is_told_once_to_the_thread_that_holds_its_lease_and_nothing_is_asked_for_it() {
    let open = opened();
    // A second Thread is bound and holds nothing: it is the first that is told.
    open.live.thread_began("thread-2", "claude-code", &json!({}), true).expect("a second Thread is bound");
    stands(&open, Some(at(0.0)));
    lend(&open);
    let moved = moved_of(&open);
    let controller = Arc::new(Mutex::new(Vec::<String>::new()));
    let into = controller.clone();
    open.live.controller().subscribe(move |event| into.locked().push(format!("{event:?}")));
    let asked = open.machine.asked.locked().len();

    // The window stands where it stood: nothing is told, however often the tick comes.
    open.live.poll();
    open.live.poll();
    assert!(moved.locked().is_empty());

    // Something else moves it, and the agent has asked for nothing: the tick finds it.
    stands(&open, Some(at(200.0)));
    open.live.poll();
    assert_eq!(*moved.locked(), [(THREAD.to_string(), at(200.0))]);

    // Once for the move: the ticks after it say nothing more, and half a point is the platform's own rounding.
    open.live.poll();
    stands(&open, Some(at(200.4)));
    open.live.poll();
    assert_eq!(moved.locked().len(), 1);

    // Another move is another word.
    stands(&open, Some(at(10.0)));
    open.live.poll();
    assert_eq!(*moved.locked(), [(THREAD.to_string(), at(200.0)), (THREAD.to_string(), at(10.0))]);

    assert!(open.live.controller().lease_of(THREAD).is_some(), "the lease goes on: a window that moved is the window that was lent");
    assert!(controller.locked().is_empty(), "the controller heard nothing of a place: {:?}", controller.locked());
    assert_eq!(open.machine.asked.locked().len(), asked, "the platform's adapter was asked for nothing");
}

#[test]
fn the_first_place_seen_is_where_the_window_is_taken_to_have_been_and_a_place_that_cannot_be_said_is_no_move() {
    let open = opened();
    // The platform could not say where the window stood as it was lent.
    lend(&open);
    let moved = moved_of(&open);
    open.live.poll();
    assert!(moved.locked().is_empty());

    stands(&open, Some(at(0.0)));
    open.live.poll();
    assert!(moved.locked().is_empty(), "the first place seen is where it was");

    // Off the screen for a moment, or a place that is no number: nothing to compare, and nothing is lost of where it was.
    stands(&open, None);
    open.live.poll();
    stands(&open, Some(Rect { x: f64::NAN, ..at(0.0) }));
    open.live.poll();
    stands(&open, Some(at(0.0)));
    open.live.poll();
    assert!(moved.locked().is_empty());

    stands(&open, Some(at(50.0)));
    open.live.poll();
    assert_eq!(*moved.locked(), [(THREAD.to_string(), at(50.0))]);
}

#[test]
fn a_lease_that_is_over_is_told_of_nothing_and_the_next_lease_is_judged_from_the_place_it_began_at() {
    let open = opened();
    stands(&open, Some(at(0.0)));
    lend(&open);
    let moved = moved_of(&open);

    // The window is gone: the lease is over at the tick, and what happens to a window that is nobody's is told to nobody.
    *open.machine.window_lost.locked() = Some("closed".to_string());
    stands(&open, Some(at(300.0)));
    open.live.poll();
    assert!(open.live.controller().lease_of(THREAD).is_none(), "the window that went ended the lease");
    assert!(moved.locked().is_empty());
    assert_eq!(open.live.window_place_of(THREAD), None, "no lease is held: no window is read for the Thread");

    // The person says yes again with the window at 300: that is where it stood for this lease, and it is not told as a move from where the lease before saw it.
    *open.machine.window_lost.locked() = None;
    lend(&open);
    open.live.poll();
    assert!(moved.locked().is_empty());
    stands(&open, Some(at(0.0)));
    open.live.poll();
    assert_eq!(*moved.locked(), [(THREAD.to_string(), at(0.0))]);
}

#[test]
fn the_place_of_a_window_is_read_for_the_thread_that_holds_its_lease_and_for_no_other() {
    let open = opened();
    open.live.thread_began("thread-2", "claude-code", &json!({}), true).expect("a second Thread is bound");
    stands(&open, Some(at(0.0)));
    assert_eq!(open.live.window_place_of(THREAD), None, "nothing is lent yet");

    lend(&open);
    assert_eq!(open.live.window_place_of(THREAD), Some(at(0.0)));
    assert_eq!(open.live.window_place_of("thread-2"), None, "the other Thread holds no lease");
    stands(&open, Some(at(40.0)));
    assert_eq!(open.live.window_place_of(THREAD), Some(at(40.0)), "it is the place as the platform says it now");
    stands(&open, None);
    assert_eq!(open.live.window_place_of(THREAD), None, "the platform cannot say");
}
