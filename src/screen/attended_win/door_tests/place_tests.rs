//! Where the lent window stands, as the host's poll is told it over the fake Windows: a window that is moved or resized is told once for each change, so that the strip takes off what it drew
//! for the place the window had, and what that does not touch.
//!
//! The place is read for the one window of the lease that is armed, by the number that it was lent by, and only while the adapter holds that lease at the generation that the door holds: a window that
//! is another by now, one that is off the screen, a window that is only picked and a lease that is over are no place. The host reads it once the person's yes is taken and the door is armed, and that is
//! where a move is told from: a window that moves after the yes and before the first poll is told at that poll. A move is no word of the person's: the question that is asked stays asked, with its
//! number, no yes is given or taken by it, a lease that is held back stays held back, and a lease that is over stays over.

use super::super::backend::Monitor;
use super::super::fake_tests::WINDOW_AT;
use super::pause_tests::{asks_before_delete, assert_held_together};
use super::*;
use crate::screen::attended::Rect as Place;

/// Where the fixture window is moved to, and what it is then resized to: nothing but its place changes.
pub(super) const MOVED: Rect = Rect::new(160, 120, 800, 600);
const RESIZED: Rect = Rect::new(160, 120, 640, 480);

/// A place of the fake Windows as the host is told places: the pixels of the virtual screen, as numbers.
pub(super) fn at(rect: Rect) -> Place {
    Place { x: f64::from(rect.x), y: f64::from(rect.y), w: f64::from(rect.w), h: f64::from(rect.h) }
}

/// Every move that the host tells from now on, in order: the Thread that holds the lease, and where its window is.
pub(super) fn told_of_moves(live: &Live) -> Arc<Mutex<Vec<(String, Place)>>> {
    let told = Arc::new(Mutex::new(Vec::new()));
    let into = told.clone();
    live.on_window_moved(move |thread: &str, now: Place| into.locked().push((thread.to_string(), now)));
    told
}

#[test]
fn a_window_that_is_moved_or_resized_is_told_once_for_each_change_at_the_poll() {
    let session = lent(Authority::View);
    let moves = told_of_moves(&session.live);
    let asked = session.world.ops();

    // The place that the window had once the door was armed for it is where it is taken to have been, and a window that stays where it is is told of no more.
    session.live.poll();
    session.live.poll();
    let told = moves.locked().clone();
    assert!(told.is_empty(), "{told:?}");
    assert_eq!(session.live.window_place_of(THREAD), Some(at(WINDOW_AT)), "what is drawn for the window is stamped with where it stands");

    session.world.fake(|fake| fake.window_mut(WINDOW).rect = MOVED);
    session.live.poll();
    session.live.poll();
    assert_eq!(*moves.locked(), [(THREAD.to_string(), at(MOVED))], "told once, to the Thread that holds the lease");

    session.world.fake(|fake| fake.window_mut(WINDOW).rect = RESIZED);
    session.live.poll();
    assert_eq!(*moves.locked(), [(THREAD.to_string(), at(MOVED)), (THREAD.to_string(), at(RESIZED))]);
    assert_eq!(session.live.window_place_of(THREAD), Some(at(RESIZED)));

    assert_eq!(session.world.ops(), asked, "no look was asked of the adapter for any of it");
    session.world.nothing_was_done();
}

#[test]
fn only_the_window_that_was_lent_is_read_and_the_door_answers_for_its_number_alone() {
    let session = lent(Authority::View);
    let moves = told_of_moves(&session.live);
    session.live.poll();

    // Another window of the same desktop is moved, is resized and goes away: the lent window is where it was, and nothing is told.
    session.world.fake(|fake| fake.window_mut(OTHER).rect = Rect::new(10, 10, 200, 200));
    session.live.poll();
    session.world.fake(|fake| fake.windows.retain(|window| window.hwnd != OTHER));
    session.live.poll();
    let told = moves.locked().clone();
    assert!(told.is_empty(), "{told:?}");
    assert_eq!(session.live.window_place_of(THREAD), Some(at(WINDOW_AT)));

    // The number that the window was lent by is its place; the other window's number, one that was never a window and zero are not.
    assert_eq!(session.door.window_place(WINDOW as u32), Some(at(WINDOW_AT)));
    for number in [OTHER as u32, 0x999, 0, u32::MAX] {
        assert_eq!(session.door.window_place(number), None, "{number:#x}");
    }
    session.world.nothing_was_done();
}

#[test]
fn a_window_that_is_not_the_one_that_was_lent_is_no_place_and_no_move() {
    type Change = fn(&mut Fake);
    let changes: [(&str, Change); 5] = [
        ("closed", |fake| fake.windows.retain(|window| window.hwnd != WINDOW)),
        ("its number is another window's now", |fake| fake.window_mut(WINDOW).thread += 1),
        ("its program was started again", |fake| fake.program_mut(2000).started += 1),
        ("its program ended", |fake| {
            fake.programs.remove(&2000);
        }),
        ("it is a part of a window now", |fake| fake.window_mut(WINDOW).root = OTHER),
    ];
    for (what, change) in changes {
        let session = lent(Authority::View);
        let moves = told_of_moves(&session.live);
        session.live.poll();
        session.world.fake(change);
        // What has the number now is somewhere else as well: it is not asked where it is, and a move of it is no news.
        session.world.fake(|fake| {
            if let Some(window) = fake.windows.iter_mut().find(|window| window.hwnd == WINDOW) {
                window.rect = MOVED;
            }
        });
        assert_eq!(session.door.window_place(WINDOW as u32), None, "{what}");
        assert_eq!(session.live.window_place_of(THREAD), None, "{what}");
        session.live.poll();
        let told = moves.locked().clone();
        assert!(told.is_empty(), "{what}: {told:?}");
        session.world.nothing_was_done();
    }
}

#[test]
fn a_window_that_is_not_on_the_screen_is_no_place_and_its_return_to_where_it_was_is_no_move() {
    type Change = fn(&mut Fake);
    let cases: [(&str, Change, Change); 7] = [
        ("minimized", |fake| fake.window_mut(WINDOW).minimized = true, |fake| fake.window_mut(WINDOW).minimized = false),
        ("cloaked", |fake| fake.window_mut(WINDOW).cloaked = true, |fake| fake.window_mut(WINDOW).cloaked = false),
        ("hidden", |fake| fake.window_mut(WINDOW).visible = false, |fake| fake.window_mut(WINDOW).visible = true),
        ("on no monitor", |fake| fake.window_mut(WINDOW).rect = Rect::new(5000, 5000, 800, 600), |fake| fake.window_mut(WINDOW).rect = WINDOW_AT),
        (
            "the monitors cannot be",
            |fake| fake.monitors.push(Monitor { id: 2, rect: Rect::new(100, 100, 500, 500), dpi: 96 }),
            |fake| {
                fake.monitors.pop();
            },
        ),
        ("the program does not count in real pixels", |fake| fake.aware = false, |fake| fake.aware = true),
        ("the scale of the window cannot be told", |fake| fake.window_mut(WINDOW).dpi = 0, |fake| fake.window_mut(WINDOW).dpi = 96),
    ];
    for (what, away, back) in cases {
        let session = lent(Authority::View);
        let moves = told_of_moves(&session.live);
        session.live.poll();
        session.world.fake(away);
        assert_eq!(session.door.window_place(WINDOW as u32), None, "{what}");
        assert_eq!(session.live.window_place_of(THREAD), None, "{what}");
        session.live.poll();
        assert_eq!(session.door.standing(), Standing::Running, "{what}: a window that is off the screen does not end the lease or hold it");
        session.world.fake(back);
        session.live.poll();
        let told = moves.locked().clone();
        assert!(told.is_empty(), "{what}: {told:?}");
        assert_eq!(session.door.window_place(WINDOW as u32), Some(at(WINDOW_AT)), "{what}");
        session.world.nothing_was_done();
    }
}

#[test]
fn a_place_is_given_only_while_the_adapter_holds_the_lease_at_the_generation_that_the_door_holds() {
    let session = lent(Authority::View);
    let lease = lease_of(&session).expect("the lease is lent");
    let moves = told_of_moves(&session.live);
    session.live.poll();
    assert_eq!(session.door.window_place(WINDOW as u32), Some(at(WINDOW_AT)));

    // The adapter holds the lease at another generation than the one that the door armed: no place is read for it, and a window that moves is no news.
    session.world.adapter.locked().bindings.get_mut(&lease).expect("the adapter holds the lease").generation += 1;
    assert_eq!(session.world.lease(&lease), Some(("active".to_string(), "g2".to_string())));
    session.world.fake(|fake| fake.window_mut(WINDOW).rect = MOVED);
    assert_eq!(session.door.window_place(WINDOW as u32), None);
    session.live.poll();
    let told = moves.locked().clone();
    assert!(told.is_empty(), "{told:?}");

    // At the generation that the door holds the lease is read again, and what moved in the meantime is told at the first poll that sees it.
    session.world.adapter.locked().bindings.get_mut(&lease).expect("the adapter holds the lease").generation -= 1;
    assert_eq!(session.door.window_place(WINDOW as u32), Some(at(MOVED)));
    session.live.poll();
    assert_eq!(*moves.locked(), [(THREAD.to_string(), at(MOVED))]);

    // The adapter ended the lease at its own door: no place is read for a lease that is over there, whatever the door believes.
    session.world.straight(&json!({ "v": 1, "op": "stop", "thread": THREAD, "lease": lease }));
    assert_eq!(session.world.lease(&lease).map(|(state, _)| state), Some("revoked".to_string()));
    session.world.fake(|fake| fake.window_mut(WINDOW).rect = RESIZED);
    assert_eq!(session.door.window_place(WINDOW as u32), None);
    session.live.poll();
    assert_eq!(moves.locked().len(), 1);
    session.world.nothing_was_done();
}

#[test]
fn a_move_leaves_the_question_that_is_asked_as_it_is_gives_no_yes_and_the_same_number_is_asked_again() {
    let session = opened_with(World::new(), asks_before_delete());
    session.live.share(THREAD, WINDOW as u32, Authority::Do, 60_000).expect("the person's yes is taken");
    let moves = told_of_moves(&session.live);
    session.live.poll();
    looked(&session);
    assert_eq!(code_of(&by_ref(&session, "act", 5)), "needs_approval");
    let asked = session.live.controller().state(THREAD).asking.expect("the person is asked");

    // The window is moved and then resized, by whoever: each is told, and the question is what it was.
    for place in [MOVED, RESIZED] {
        session.world.fake(|fake| fake.window_mut(WINDOW).rect = place);
        session.live.poll();
    }
    assert_eq!(*moves.locked(), [(THREAD.to_string(), at(MOVED)), (THREAD.to_string(), at(RESIZED))]);
    let kept = session.live.controller().state(THREAD).asking.expect("the question is still asked");
    assert_eq!(kept.id, asked.id, "the question has the number that it had");
    assert!(held(&session).is_none(), "a move holds nothing back");
    assert_eq!(session.world.fake(|fake| fake.lit), None, "nothing was shown");
    session.world.nothing_was_done();

    // Asked again of the look that the question was asked of, it is the same question: the person is asked already, and no other number is made.
    let again = by_ref(&session, "act", 5);
    assert_eq!(code_of(&again), "needs_approval", "{again}");
    assert_eq!(session.live.controller().state(THREAD).asking.map(|asking| asking.id), Some(asked.id.clone()));
    session.world.nothing_was_done();

    // The person's yes is for the look that was asked of. The window is looked at again where it is now, and the yes does not go with the new look: nothing is done, and the person is asked.
    session.live.controller().approve(THREAD, &asked.id).expect("the person says yes");
    looked(&session);
    let next = by_ref(&session, "act", 5);
    assert_eq!(code_of(&next), "needs_approval", "{next}");
    session.world.nothing_was_done();
}

#[test]
fn a_move_of_a_window_that_is_held_back_is_told_and_neither_lets_it_go_nor_hands_anything_back() {
    let session = lent(Authority::Do);
    let lease = lease_of(&session).expect("the lease is lent");
    let moves = told_of_moves(&session.live);
    session.live.poll();
    looked(&session);
    session.live.hold(THREAD);
    assert_held_together(&session, "held");
    let asked = session.world.ops();

    session.world.fake(|fake| fake.window_mut(WINDOW).rect = MOVED);
    session.live.poll();
    assert_eq!(*moves.locked(), [(THREAD.to_string(), at(MOVED))], "the window of a lease that is held back is told all the same: what was drawn for its old place is taken off");
    assert_held_together(&session, "after the move");
    assert_eq!(session.world.ops(), asked, "the adapter was asked for nothing: no look, and no go on");
    session.world.nothing_was_done();

    // Only the person's go on lets it work again, and the place is read for the generation that the adapter handed back.
    session.live.go_on(THREAD).expect("the person goes on");
    assert_eq!(session.door.standing(), Standing::Running);
    assert_eq!(session.world.lease(&lease), Some(("active".to_string(), "g2".to_string())));
    assert_eq!(session.door.window_place(WINDOW as u32), Some(at(MOVED)));
    session.world.fake(|fake| fake.window_mut(WINDOW).rect = RESIZED);
    session.live.poll();
    assert_eq!(*moves.locked(), [(THREAD.to_string(), at(MOVED)), (THREAD.to_string(), at(RESIZED))]);
    session.world.nothing_was_done();
}

#[test]
fn a_lease_that_is_over_is_told_nothing_of_its_window_and_the_adapter_is_asked_nothing() {
    type Over = fn(&Session);
    let ways: [(&str, Over); 3] = [
        ("the person took it back", |session| session.live.take_back()),
        ("its time is over", |session| session.world.fake(|fake| fake.now += 61_000)),
        ("the window was let go of", |session| session.door.disarm()),
    ];
    for (what, over) in ways {
        let session = lent(Authority::View);
        let moves = told_of_moves(&session.live);
        session.live.poll();
        over(&session);
        session.live.poll();
        let asked = session.world.ops();
        session.world.fake(|fake| fake.window_mut(WINDOW).rect = MOVED);
        assert_eq!(session.door.window_place(WINDOW as u32), None, "{what}");
        assert_eq!(session.live.window_place_of(THREAD), None, "{what}");
        session.live.poll();
        let told = moves.locked().clone();
        assert!(told.is_empty(), "{what}: {told:?}");
        assert_eq!(session.world.ops(), asked, "{what}: the adapter was asked for nothing");
        session.world.nothing_was_done();
    }
}

#[test]
fn a_window_that_is_only_picked_is_no_place_until_the_person_said_yes_and_the_door_is_armed_for_it() {
    let session = opened(World::new());
    let moves = told_of_moves(&session.live);

    // The window is picked and nothing is said yes to: no lease is armed, so the door gives no place for it, whoever asks and however it is numbered.
    session.door.pick(WINDOW as u32).expect("the window is picked");
    assert_eq!(session.door.window_place(WINDOW as u32), None);
    assert_eq!(session.live.window_place_of(THREAD), None);
    session.live.poll();
    let told = moves.locked().clone();
    assert!(told.is_empty(), "{told:?}");

    // The person says yes and the door is armed: only then the place is given, and it is where the window stands.
    session.live.share(THREAD, WINDOW as u32, Authority::View, 60_000).expect("the person's yes is taken");
    assert_eq!(session.door.window_place(WINDOW as u32), Some(at(WINDOW_AT)));
    assert_eq!(session.live.window_place_of(THREAD), Some(at(WINDOW_AT)));
    session.world.nothing_was_done();
}

#[test]
fn a_window_that_is_moved_after_the_door_was_armed_and_before_the_first_poll_is_told_once_and_what_was_pointed_at_before_is_old() {
    let session = lent(Authority::View);
    let moves = told_of_moves(&session.live);
    // No poll has come since the yes. The place that the window had once the door was armed is where it is taken to have been, and a point at the element is stamped with it.
    looked(&session);
    let pointed = by_ref(&session, "show", 2);
    assert!(is_ok(&pointed), "{pointed}");
    let drawn_at = session.live.window_place_of(THREAD);
    assert_eq!(drawn_at, Some(at(WINDOW_AT)));

    // Something moves the window before the first poll: that poll tells it once, to the Thread that holds the lease, with a place that is not the one that the point was drawn at.
    session.world.fake(|fake| fake.window_mut(WINDOW).rect = MOVED);
    session.live.poll();
    assert_eq!(*moves.locked(), [(THREAD.to_string(), at(MOVED))], "the move was told at the first poll");
    assert_ne!(Some(at(MOVED)), drawn_at);
    session.live.poll();
    session.live.poll();
    assert_eq!(moves.locked().len(), 1, "once");
    assert!(lease_of(&session).is_some(), "the lease goes on: a window that moved is the window that was lent");
    assert_eq!(session.door.standing(), Standing::Running);
    session.world.nothing_was_done();
}
