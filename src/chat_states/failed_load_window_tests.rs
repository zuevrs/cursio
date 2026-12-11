//! What the card of a Thread that did not open draws of the real words of a failed load (`failed_load_tests` has the table of what the card
//! reads): no `Details` where nothing is left behind it, and behind it none of the brackets and debug lines that an agent prints after its
//! failure. The notes are strings; no agent is run.

use super::window_tests::{click, room_of, spots};
use crate::chat::Event;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AppContext as _, TestAppContext};

const ID: &str = "00000000-0000-4000-8000-00000000c014";

/// The program says it is going back to the session, then why it cannot, then (where it prints something more) a second quiet note.
fn failed_load(who: &str, said: &str, printed: Option<&str>) -> Vec<Event> {
    let mut told = vec![
        Event::Reset,
        Event::Hello { who: who.into(), cwd: "/w".into(), ready: false, session: Some(ID.into()) },
        Event::Note { text: said.into(), bad: true },
    ];
    told.extend(printed.map(|text| Event::Note { text: text.into(), bad: false }));
    told.push(Event::Over);
    told
}

#[gpui_kit::test]
fn a_failed_load_with_nothing_left_to_say_behind_details_has_no_details(cx: &mut TestAppContext) {
    let debug = format!("[session/create] sessionId={ID} phase=settings durationMs=12 cwd=/tmp/proj\n[session/create] sessionId={ID} phase=mcp durationMs=3 servers=1");
    // MENDED to the new fact (`errors_form`): where the line is the window's own sentence the agent's words are behind `Details` (they were the line before), and where the
    // line is the engine's own sentence there is nothing behind it, so no `Details`. What the adapter printed after the failure (a debug line) is behind it in neither.
    for (who, said, printed, behind) in [
        // Claude Code's adapter prints its own debug lines after the failure, and a line of them is nothing for a person to read.
        ("Claude Code", "no session: Resource not found".to_string(), Some(debug.as_str()), true),
        ("Codex", format!("no session: Internal error (no rollout found for thread id {ID})"), None, true),
        ("dsh", format!("no session: Invalid params: session is not resumable: {ID}"), None, true),
        ("Claude Code", "it stopped before it was up".to_string(), Some(debug.as_str()), false),
    ] {
        let room = room_of(cx, true, failed_load(who, &said, printed));
        let seen = spots(cx, room.handle);
        for name in ["chat-state-card", "chat-state-reason", "chat-state-retry"] {
            assert!(seen.contains_key(name), "{who}: {name} is not drawn: {seen:?}");
        }
        assert_eq!(seen.contains_key("chat-state-details"), behind, "{who}: Details is there where the agent's words are behind it, and nowhere else: {seen:?}");
        assert!(!seen.contains_key("chat-state-detail-lines"), "{who}: closed until it is pressed: {seen:?}");
    }
}

#[gpui_kit::test]
fn a_session_that_omp_was_started_in_and_does_not_have_is_the_card_of_a_session_that_is_gone_with_its_ways_out(cx: &mut TestAppContext) {
    // omp ends with a line of its own when it is started in a session it does not have; the engine says it in these words and shows no second note
    // (`fix172`). The card is the one of a session that is gone: the reason, what omp said behind Details, a retry and the way to omp's own screen.
    let room = room_of(cx, true, failed_load("omp", &format!("no session: omp does not have the session {ID}"), None));
    let seen = spots(cx, room.handle);
    for name in ["chat-state-card", "chat-state-reason", "chat-state-details", "chat-state-retry", "chat-state-terminal"] {
        assert!(seen.contains_key(name), "{name} is not drawn: {seen:?}");
    }
    cx.update(|cx| {
        let line = room.states.read(cx).line(cx);
        // Mended to the new fact: the title of the card names the agent.
        assert!(line.starts_with("failed: omp did not open this Thread: omp no longer has the earlier messages"), "{line}");
        assert!(!line.contains(ID) && !line.contains("Error:") && !line.contains("os error"), "plain words, no id, no raw line: {line}");
    });
}

#[gpui_kit::test]
fn a_failed_load_that_dumped_an_error_object_lists_its_words_behind_details_and_none_of_the_brackets(cx: &mut TestAppContext) {
    // pi prints the object that it failed with as it came: the tail of it is the second note.
    let dumped = format!(" }}\n}} {{\n code: -32602,\n message: 'Invalid params',\n data: 'Unknown sessionId: {ID}'\n}}");
    let room = room_of(cx, true, failed_load("pi", &format!("no session: Invalid params (Unknown sessionId: {ID})"), Some(&dumped)));
    let seen = spots(cx, room.handle);
    assert!(seen.contains_key("chat-state-details"), "{seen:?}");
    assert!(!seen.contains_key("chat-state-detail-lines"), "closed until it is pressed: {seen:?}");
    // Mended to the new fact: the title of the card names the agent.
    cx.update(|cx| assert_eq!(room.states.read(cx).line(cx), "failed: pi did not open this Thread: pi no longer has the earlier messages [3 lines]"));
    click(cx, room.handle, "chat-state-details");
    let [x, y, w, h] = spots(cx, room.handle)["chat-state-detail-lines"];
    cx.update_window(room.handle, |_, window, cx| {
        // From inside the first line to inside the last: the box has 8 points of room round its words.
        window.drag(gpui_kit::point(gpui_kit::px(x + 9.0), gpui_kit::px(y + 9.0)), gpui_kit::point(gpui_kit::px(x + w - 9.0), gpui_kit::px(y + h - 9.0)), cx);
        let taken = gpui_kit::base::TextSelection::selected_text(window, cx);
        assert!(taken.contains("Unknown sessionId") && taken.contains("message: 'Invalid params',"), "the words of the program are there: {taken:?}");
        assert!(!taken.contains("-32602") && !taken.contains("} {"), "the first fields of the dump and its brackets are not: {taken:?}");
    })
    .expect("the window is open");
}
