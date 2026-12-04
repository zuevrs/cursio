//! The pill over the field goes while the line after the last row stands (the owner's A933a: two things said `Working` at once, the pill at the field and the line under the
//! last row). The line comes 300 ms after Send, so no frame is bare for longer than that; and the pill stays where the line does not say what it says: the wait for the provider
//! (the pill's own sentence) and the pane that is veiled while its computer comes back; the helpers that run are counted by the chip of the agents.
//! No agent runs: the Thread is told by hand, and the time is the window's motion clock, moved by the test.

use super::live_line::{at_send, began, drawn, hear, pass};
use super::*;
use crate::chat::Event;

/// The notice of a wait that omp says in a thought (`acp::omp_rpc`): the first of ten tries, in 30 s.
const NOTICE: &str = "\n[Retrying (1/10) in 30000ms: 429 Rate limit reached for requests\nRate limit reached for requests (type=1302)]\n";

/// What a test about the place and the size of the pill over the field adds to a Thread at work to have a pill at all: the wait for the provider, told LAST (a word, a tool
/// or a plan after it ends the wait), so that the line under the last row does not stand and the pill is the one that says the work. It is the state in which a pill is
/// still drawn over a card at work (A933a); the pill's own sentence is the notice, its geometry is what these tests pin.
pub(super) fn with_the_pill(mut told: Vec<Event>) -> Vec<Event> {
    told.push(Event::Thought { text: NOTICE.into() });
    told
}

#[gpui_kit::test]
fn the_pill_goes_where_the_line_stands_and_no_frame_has_neither_for_longer_than_the_line_waits_and_the_pill_stays_where_the_line_does_not_say_it(cx: &mut TestAppContext) {
    // From Send on, in steps of 50 ms: never both, and the bare time between Send and the line is the 300 ms that the line waits, not more.
    {
        let _clock = crate::widgets::step_clock_in_test();
        let (_guard, handle, _terminal, view) = chat_window(cx, true, at_send());
        let mut bare_since: Option<u64> = None;
        for at in (0..=900u64).step_by(50) {
            let boxes = drawn(cx, handle, &view, 860.0, 900.0);
            let (pill, line) = (boxes.contains_key("chat-edge"), boxes.contains_key("chat-live-line"));
            assert!(!(pill && line), "at {at} ms the pill and the line both say that the agent works: {:?}", names_with(&boxes, "chat-"));
            if pill || line {
                bare_since = None;
            } else {
                let since = *bare_since.get_or_insert(at);
                assert!(at - since <= 300, "at {at} ms neither the pill nor the line has said that the agent works since {since} ms");
            }
            if at >= 300 {
                assert!(line && !pill && !boxes.contains_key("chat-edge-time"), "at {at} ms the line stands and the pill is gone: {:?}", names_with(&boxes, "chat-"));
            }
            pass(50);
        }
    }
    // The wait for the provider is the pill's own sentence, and the line does not say it (`retry_line`): the pill stays.
    {
        let _clock = crate::widgets::step_clock_in_test();
        let told = vec![Event::User { text: "say one word".into(), queued: false, files: Vec::new() }, Event::Started, Event::Working { doing: None, secs: 3 }, Event::Thought { text: NOTICE.into() }];
        let (_guard, handle, _terminal, view) = chat_window(cx, true, told);
        drawn(cx, handle, &view, 860.0, 900.0);
        pass(2000);
        let boxes = drawn(cx, handle, &view, 860.0, 900.0);
        assert!(boxes.contains_key("chat-edge") && boxes.contains_key("chat-retry-line"), "the wait is the pill's sentence: {:?}", names_with(&boxes, "chat-"));
    }
    // A pane that is veiled while its computer comes back has no line, and the pill says it.
    {
        let _clock = crate::widgets::step_clock_in_test();
        let (_guard, handle, terminal, view) = chat_window(cx, true, at_send());
        drawn(cx, handle, &view, 860.0, 900.0);
        pass(400);
        assert!(!drawn(cx, handle, &view, 860.0, 900.0).contains_key("chat-edge"), "the line stands");
        cx.update_window(handle, |_, _, cx| terminal.update(cx, |terminal, _| terminal.reconnecting = true)).unwrap();
        let boxes = drawn(cx, handle, &view, 860.0, 900.0);
        assert!(boxes.contains_key("chat-edge") && boxes.contains_key("chat-reconnecting-line"), "the pill says that the computer is on its way back: {:?}", names_with(&boxes, "chat-"));
    }
    // Helpers that run, with no roster told by the agent: the chip of the agents says how many work (`subagent_list`), so the pill has nothing of its own left to say for them. MENDED to the new
    // fact: the pill used to stay for `1 subagent running`, the one thing that the line did not say.
    {
        let _clock = crate::widgets::step_clock_in_test();
        let (_guard, handle, terminal, view) = chat_window(cx, true, at_send());
        drawn(cx, handle, &view, 860.0, 900.0);
        pass(400);
        hear(cx, handle, &terminal, &view, vec![began("h1", "Look through the repo", crate::activity::SUBAGENT)]);
        pass(400);
        let boxes = drawn(cx, handle, &view, 860.0, 900.0);
        assert!(boxes.contains_key("chat-foot-chip-agents") && !boxes.contains_key("chat-subagents"), "the chip says the count and the strip over the field does not say it again: {:?}", names_with(&boxes, "chat-"));
    }
}

/// How many helpers are at work is said once (b3983): where the live words of the pill count them (`Running 2 subagents`, which the batch of their calls says in its head) the strip that counts
/// them again (`2 subagents running`) is not drawn, so the number stands in one place and the pill goes where the batch says it. The one helper above is told by what it was sent to do and
/// not by a count, and the chip of the agents says it (`1 working`).
#[gpui_kit::test]
fn the_count_of_helpers_at_work_is_said_in_one_place_and_the_pill_does_not_count_them_a_second_time(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = chat_window(cx, true, at_send());
    drawn(cx, handle, &view, 860.0, 900.0);
    pass(400);
    let two = vec![began("h1", "Look through the repo", crate::activity::SUBAGENT), began("h2", "Read the docs", crate::activity::SUBAGENT)];
    hear(cx, handle, &terminal, &view, two);
    pass(400);
    let boxes = drawn(cx, handle, &view, 860.0, 900.0);
    assert!(!boxes.contains_key("chat-subagents"), "the pill counts the helpers a second time, after the live words that count them: {:?}", names_with(&boxes, "chat-"));
    // The helpers are still said to be at work, once: by the head of the batch that holds the two calls, with no pill beside it to say it again.
    assert!(boxes.keys().any(|name| name.starts_with("chat-runwords-")), "the head of the batch says the helpers that are at work: {:?}", names_with(&boxes, "chat-"));
    assert!(!boxes.contains_key("chat-edge"), "and no pill stands beside it: {:?}", names_with(&boxes, "chat-"));
}
