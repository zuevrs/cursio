//! A rail with nothing on it that turns asks for no frames. The ring of an agent at work turns a step at each `TICK`; the mark of an agent
//! that waits for an answer is a dot that stays, and the agents behind the `+N` chip have no tile at all. The tick that turns the rings
//! used to go on for any agent that waited too, and so redrew the pill twelve times a second all through a night with a question left open.

use super::*;
use std::{cell::{Cell, RefCell}, rc::Rc};

/// A window with a pill over `agents`, and the count of how many times the pill said that it had changed (each of them is a frame).
fn pill_over(agents: Vec<Agent>, cx: &mut gpui_kit::TestAppContext) -> (Entity<RailState>, Rc<Cell<u32>>) {
    let state = cx.new(|_| RailState {
        theme: Theme::new(crate::theme::Appearance::Dark),
        mono: "Menlo".into(),
        agents,
        card: None,
        side: Side::Right,
        tucked: false,
        peek: None,
    });
    let made: Rc<RefCell<Option<Entity<Pill>>>> = Rc::default();
    let notes = Rc::new(Cell::new(0));
    cx.update(|cx| {
        gpui_kit::init(cx);
        let kept = made.clone();
        let own = state.clone();
        gpui_kit::open_window(gpui_kit::WindowOptions::default(), cx, move |_, cx| {
            let pill = cx.new(|cx| Pill::new(own.clone(), cx));
            *kept.borrow_mut() = Some(pill.clone());
            pill
        })
        .expect("a window");
        let pill = made.borrow().clone().expect("the pill was made");
        let counted = notes.clone();
        cx.observe(&pill, move |_, _| counted.set(counted.get() + 1)).detach();
    });
    cx.run_until_parked();
    notes.set(0);
    (state, notes)
}

/// Lets `beats` of the pill's own tick go by on the executor's clock, one at a time, so that a loop that asks for the next one is given it.
fn beats(cx: &mut gpui_kit::TestAppContext, beats: u32) {
    for _ in 0..beats {
        cx.executor().advance_clock(TICK);
        cx.run_until_parked();
    }
}

/// Seconds of beats: two seconds of the tick is 25 of them.
const TWO_SECONDS: u32 = 25;

#[gpui_kit::test]
fn an_agent_that_waits_for_an_answer_leaves_the_rail_still(cx: &mut gpui_kit::TestAppContext) {
    let _turn = one_at_a_time();
    rail::clear_slot_controls();
    let (_state, notes) = pill_over(vec![agent(1, Look::Waiting)], cx);
    beats(cx, TWO_SECONDS);
    assert_eq!(notes.get(), 0, "its mark is a dot that stays: nothing on the rail changes between its beats, so no frame is asked for");
    rail::clear_slot_controls();
}

#[gpui_kit::test]
fn the_ring_of_an_agent_at_work_still_turns_a_step_at_each_beat(cx: &mut gpui_kit::TestAppContext) {
    let _turn = one_at_a_time();
    rail::clear_slot_controls();
    let (_state, notes) = pill_over(vec![agent(1, Look::Working), agent(2, Look::Waiting)], cx);
    beats(cx, TWO_SECONDS);
    assert!(notes.get() >= TWO_SECONDS - 2, "a ring that turns is drawn again at each beat: {} frames in two seconds", notes.get());
    rail::clear_slot_controls();
}

#[gpui_kit::test]
fn the_beat_stops_when_the_work_ends_and_begins_again_with_the_next(cx: &mut gpui_kit::TestAppContext) {
    let _turn = one_at_a_time();
    rail::clear_slot_controls();
    let (state, notes) = pill_over(vec![agent(1, Look::Working)], cx);
    let look = |state: &Entity<RailState>, look: Look, cx: &mut gpui_kit::TestAppContext| {
        state.update(cx, |state, cx| {
            state.agents[0].look = look;
            cx.notify();
        });
    };
    beats(cx, 5);
    assert!(notes.get() >= 4, "at work, it turns: {} frames in five beats", notes.get());
    // The agent asks something: the beat that finds nothing left to turn is the last one.
    look(&state, Look::Waiting, cx);
    beats(cx, 2);
    notes.set(0);
    beats(cx, TWO_SECONDS);
    assert_eq!(notes.get(), 0, "waiting, it is still");
    // The answer comes and the agent goes on: the ring is turning again within a beat.
    look(&state, Look::Working, cx);
    notes.set(0);
    beats(cx, 5);
    assert!(notes.get() >= 4, "at work again, it turns: {} frames in five beats", notes.get());
    rail::clear_slot_controls();
}

#[gpui_kit::test]
fn agents_at_work_behind_the_more_chip_have_no_ring_to_turn(cx: &mut gpui_kit::TestAppContext) {
    let _turn = one_at_a_time();
    rail::clear_slot_controls();
    // More agents than the pill has seats for: the tiles that are drawn are all idle, and those at work are the ones the chip counts.
    let (shown, _) = rail::seats(12);
    let agents: Vec<Agent> = (1..=12u32).map(|pane| agent(pane, if (pane as usize) <= shown { Look::Idle } else { Look::Working })).collect();
    let (_state, notes) = pill_over(agents, cx);
    beats(cx, TWO_SECONDS);
    assert_eq!(notes.get(), 0, "no tile that is drawn has a ring, so nothing turns on the rail");
    rail::clear_slot_controls();
}

#[gpui_kit::test]
fn a_rail_at_rest_asks_for_no_frames_whatever_work_is_going_on_and_turns_again_when_it_opens(cx: &mut gpui_kit::TestAppContext) {
    let _turn = one_at_a_time();
    rail::clear_slot_controls();
    let (state, notes) = pill_over(vec![agent(1, Look::Working), agent(2, Look::Working)], cx);
    let tuck = |state: &Entity<RailState>, tucked: bool, cx: &mut gpui_kit::TestAppContext| {
        state.update(cx, |state, cx| {
            state.tucked = tucked;
            cx.notify();
        });
    };
    // At rest the rail is the sliver, which draws nothing that turns: the beat that finds no ring on the screen is the last one.
    tuck(&state, true, cx);
    beats(cx, 2);
    notes.set(0);
    beats(cx, TWO_SECONDS);
    assert_eq!(notes.get(), 0, "two agents at work and the rail at rest: {} frames in two seconds, and no ring to turn", notes.get());
    // A plate that comes out of it is a tile that is done or asks, and no ring either: the work behind it is not drawn.
    state.update(cx, |state, cx| {
        state.agents[1].look = Look::Done;
        state.peek = Some(rail::peek::Peek { key: (None, 2), kind: rail::peek::Kind::Done, count: 1, took: None });
        cx.notify();
    });
    beats(cx, 2);
    notes.set(0);
    beats(cx, TWO_SECONDS);
    assert_eq!(notes.get(), 0, "a plate is out and the other agent works: {} frames in two seconds", notes.get());
    // The pointer comes and the rail is the pill: the ring of the agent at work turns again within a beat.
    state.update(cx, |state, _| state.peek = None);
    tuck(&state, false, cx);
    notes.set(0);
    beats(cx, 5);
    assert!(notes.get() >= 4, "open, it turns: {} frames in five beats", notes.get());
    rail::clear_slot_controls();
}
