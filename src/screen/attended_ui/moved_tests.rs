//! What the strip does with the ring on the screen when it is told that the shared window is somewhere else.
//!
//! A ring is over a place on the screen, and the window it was put over can be moved, by the person or by the app, with no request of the agent after it. The places here are made up: the window,
//! the same window dragged a little, the window far from where it was, and a button over each. There is no window, display or input of this Mac in any of them.

use super::*;

/// Where the window is when the share begins, as it is when it is dragged a little, and as it is when it is far from there.
const HERE: Rect = Rect::new(40.0, 40.0, 800.0, 600.0);
const DRAGGED: Rect = Rect::new(70.0, 40.0, 800.0, 600.0);
const FAR: Rect = Rect::new(1200.0, 300.0, 800.0, 600.0);

/// A button over `HERE`, which `DRAGGED` covers as well, and one over `FAR`, which `HERE` does not cover.
const ON_HERE: Rect = Rect::new(100.0, 100.0, 80.0, 24.0);
const ON_FAR: Rect = Rect::new(1300.0, 400.0, 80.0, 24.0);

/// A share of a window that goes on, with the window at `frame` where that is known.
fn going_at(frame: Option<Rect>) -> Ui {
    let scope = Scope::Window { id: 102, app: "Notes".to_string(), title: "Shopping list".to_string() };
    let mut ui = Ui::new();
    ui.choose("pane-1", Recipient { agent: "Codex".to_string(), computer: None }, scope, Asked::Person).expect("the preview comes");
    ui.intend(Intent::Share).expect("the grant is asked for");
    ui.apply(Event::Granted { frame });
    ui
}

/// The word that a ring is put over `rect`.
fn ring(rect: Rect) -> Event {
    Event::Marked(Highlight { rect, label: "Save".to_string(), says: String::new(), doing: false })
}

/// Where the ring that stands is, if one does.
fn ringing(ui: &Ui) -> Option<Rect> {
    ui.live().and_then(|live| live.marking.as_ref()).map(|mark| mark.rect)
}

/// Where the strip believes the window is.
fn window_of(ui: &Ui) -> Option<Rect> {
    ui.live().and_then(|live| live.frame)
}

#[test]
fn a_ring_over_the_place_the_window_had_goes_when_the_window_is_told_to_be_elsewhere_with_no_request_after_it() {
    for moved_to in [FAR, DRAGGED] {
        let mut ui = going_at(Some(HERE));
        ui.apply(ring(ON_HERE));
        assert_eq!(ringing(&ui), Some(ON_HERE));

        ui.apply(Event::Moved(moved_to));
        assert_eq!(ringing(&ui), None, "{moved_to:?}");
        assert_eq!(window_of(&ui), Some(moved_to), "the window is where it was told to be");
        assert!(matches!(ui.step(), Step::Live(_)), "the share goes on as it was");
    }
}

#[test]
fn a_word_that_the_window_is_where_it_was_takes_nothing_off_and_a_ring_after_a_move_rings_again() {
    let mut ui = going_at(Some(HERE));
    ui.apply(ring(ON_HERE));
    ui.apply(Event::Moved(HERE));
    assert_eq!(ringing(&ui), Some(ON_HERE));

    // The window goes, the ring with it, and the agent points at the button where it is now: that ring is the one that stands, however often the same word comes.
    ui.apply(Event::Moved(FAR));
    assert_eq!(ringing(&ui), None);
    ui.apply(ring(ON_FAR));
    assert_eq!(ringing(&ui), Some(ON_FAR));
    for _ in 0..2 {
        ui.apply(Event::Moved(FAR));
        assert_eq!(ringing(&ui), Some(ON_FAR));
    }
}

#[test]
fn the_word_of_a_move_that_comes_after_the_ring_of_the_new_place_leaves_that_ring_and_takes_off_one_over_the_old() {
    let mut ui = going_at(Some(HERE));
    ui.apply(ring(ON_HERE));
    // The agent points at the button where it is now, and the word that the window moved comes after that point, as the older ring is replaced by it.
    ui.apply(ring(ON_FAR));
    ui.apply(Event::Moved(FAR));
    assert_eq!(ringing(&ui), Some(ON_FAR), "a ring that lies over the window as it is, and did not as it was, is of the new place");

    // Where the window goes back, a ring over the place it left is left behind whatever order the words came in.
    ui.apply(Event::Moved(HERE));
    assert_eq!(ringing(&ui), None);

    // A ring over both places cannot be told from the old one, and goes.
    let mut ui = going_at(Some(HERE));
    ui.apply(ring(ON_HERE));
    ui.apply(Event::Moved(DRAGGED));
    assert_eq!(ringing(&ui), None);
}

#[test]
fn a_ring_that_is_not_over_the_window_goes_with_the_word_of_a_move_and_so_does_one_that_only_touches_its_edge() {
    let beyond = Rect::new(3000.0, 3000.0, 80.0, 24.0);
    // Its left edge is the window's right edge: it meets the window at a line, which is no place over it.
    let touching = Rect::new(FAR.right(), 400.0, 80.0, 24.0);
    for ring_at in [beyond, touching] {
        let mut ui = going_at(Some(HERE));
        ui.apply(ring(ring_at));
        ui.apply(Event::Moved(FAR));
        assert_eq!(ringing(&ui), None, "{ring_at:?}");
    }
}

#[test]
fn a_window_whose_place_was_not_known_keeps_a_ring_over_the_place_it_is_told_to_be_at_and_loses_one_that_is_not() {
    let mut ui = going_at(None);
    ui.apply(ring(ON_HERE));
    ui.apply(Event::Moved(HERE));
    assert_eq!(ringing(&ui), Some(ON_HERE), "nothing says the ring is of any other place");
    assert_eq!(window_of(&ui), Some(HERE));

    let mut ui = going_at(None);
    ui.apply(ring(ON_FAR));
    ui.apply(Event::Moved(HERE));
    assert_eq!(ringing(&ui), None);
    assert_eq!(window_of(&ui), Some(HERE));
}

#[test]
fn a_move_takes_off_the_ring_and_nothing_else_the_question_that_waits_for_the_person_stays() {
    let mut ui = going_at(Some(HERE));
    let ask = Ask { id: 1, kind: AskKind::Target, target: Target { selector: "save".to_string(), label: "Save".to_string(), action: "click".to_string(), rect: ON_HERE } };
    ui.apply(Event::Asks(ask.clone()));
    ui.apply(ring(ON_HERE));
    let reach = ui.live().map(|live| live.reach);

    ui.apply(Event::Moved(FAR));
    assert_eq!(ringing(&ui), None);
    assert_eq!(ui.live().and_then(|live| live.asking.clone()), Some(ask), "the controller takes a question back, and the strip does not");
    assert_eq!(ui.live().map(|live| live.reach), reach);
    assert!(ui.live().is_some_and(|live| live.paused.is_none()));
}

#[test]
fn a_word_of_a_move_when_no_share_goes_on_changes_nothing() {
    let mut ui = Ui::new();
    ui.apply(Event::Moved(FAR));
    assert!(matches!(ui.step(), Step::Idle));
    assert!(ui.live().is_none());
}

#[test]
fn the_outline_of_a_question_goes_by_its_number_and_the_question_stays_to_be_answered_as_it_was() {
    let mut ui = going_at(Some(HERE));
    let ask = Ask { id: 1, kind: AskKind::Target, target: Target { selector: "save".to_string(), label: "Save".to_string(), action: "click".to_string(), rect: ON_HERE } };
    ui.apply(Event::Asks(ask.clone()));
    ui.apply(ring(ON_HERE));

    // The question of another number is none of this one's: nothing is taken off.
    ui.apply(Event::Unringed(2));
    assert_eq!(ui.live().and_then(|live| live.asking.clone()), Some(ask.clone()));

    // Its own number takes the outline off and nothing else: the question stays and is answered as it was, and the ring is another thing, which `Unmarked` takes off.
    ui.apply(Event::Unringed(1));
    let kept = Ask { target: Target { rect: Rect::default(), ..ask.target.clone() }, ..ask.clone() };
    assert_eq!(ui.live().and_then(|live| live.asking.clone()), Some(kept));
    assert_eq!(ringing(&ui), Some(ON_HERE));

    // A question that is answered has no outline to take off, and a strip that shares nothing has no question.
    ui.apply(Event::Unasked(1));
    ui.apply(Event::Unringed(1));
    assert!(ui.live().is_some_and(|live| live.asking.is_none()));
    let mut idle = Ui::new();
    idle.apply(Event::Unringed(1));
    assert!(matches!(idle.step(), Step::Idle));
}
