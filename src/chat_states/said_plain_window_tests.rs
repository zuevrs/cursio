//! Under `Details` the card of a Thread that did not open says what was being done before it shows what the program said (b2587): the first thing there is a line of the card's own,
//! never a path of the program's folder. The notes are strings; no agent is run.

use super::window_tests::{click, room_of, spots};
use crate::chat::Event;
use gpui_kit::TestAppContext;

const ID: &str = "00000000-0000-4000-8000-00000000c015";

/// The program says it is going back to the session, then why it cannot.
fn failed_open() -> Vec<Event> {
    vec![
        Event::Reset,
        Event::Hello { who: "omp".into(), cwd: "/w".into(), ready: false, session: Some(ID.into()) },
        Event::Note { text: format!("no session: omp does not have the session {ID}"), bad: true },
        Event::Over,
    ]
}

#[gpui_kit::test]
fn what_was_being_done_stands_over_what_the_program_said_under_details(cx: &mut TestAppContext) {
    let room = room_of(cx, true, failed_open());
    let closed = spots(cx, room.handle);
    assert!(closed.contains_key("chat-state-details"), "{closed:?}");
    assert!(!closed.contains_key("chat-state-doing"), "closed until it is pressed: {closed:?}");
    click(cx, room.handle, "chat-state-details");
    let open = spots(cx, room.handle);
    let (doing, lines) = (open["chat-state-doing"], open["chat-state-detail-lines"]);
    assert!(doing[1] < lines[1], "the line of what was being done is above the program's own: {doing:?} {lines:?}");
}
