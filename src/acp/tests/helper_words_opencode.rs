//! What a helper of OpenCode 2 (2.4.4, its `subagent` tool) says and thinks, in its card. The program tells what a helper does as updates of the SESSION OF THE TURN, each marked in `_meta` with the helper's
//! session (`opencode/child-session`), the words as `agent_thought_chunk` and `agent_message_chunk` with a message id of their own (a thought's ends in `:reasoning:0`). The words were left out and are rows
//! of the card of the call that began the helper now; the frames are those of the real run of `opencode_helpers`, with the ids as they were.

use super::helper_words_cursor::{ends_the_turn, rows};
use super::opencode_helpers::{CALL, at_work, marked, starts_a_helper};
use super::*;
use crate::chat::{Event, HELPER_TEXT, HELPER_THOUGHT};

const THOUGHT: &str = "msg_2412cb5310010U7fJHy3QEuCpX:reasoning:0";
const MESSAGE: &str = "msg_2412cb5310010U7fJHy3QEuCpX";

fn thinks(words: &str) -> Value {
    marked(json!({"sessionUpdate": "agent_thought_chunk", "messageId": THOUGHT, "content": {"type": "text", "text": words}}))
}

fn says(words: &str) -> Value {
    marked(json!({"sessionUpdate": "agent_message_chunk", "messageId": MESSAGE, "content": {"type": "text", "text": words}}))
}

fn words(kind: &str, text: &str) -> (String, Vec<String>) {
    (kind.to_string(), vec![text.to_string()])
}

#[test]
fn the_thoughts_and_the_words_of_a_helper_of_opencode_2_are_rows_of_the_card_that_began_it_told_when_the_turn_ends() {
    let mut talk = at_work();
    let mut told = starts_a_helper(&mut talk);
    for piece in ["The user wants me to read notes.txt ", "in /work and report its first line."] {
        talk.update(thinks(piece));
    }
    talk.update(says("alpha "));
    talk.update(says("one"));
    told.extend(talk.heard());
    // The thoughts are told when the words begin, which ends their block; the words are held while their own block is open, and told when the turn ends.
    assert_eq!(rows(&told, CALL), vec![words(HELPER_THOUGHT, "The user wants me to read notes.txt in /work and report its first line.")], "{told:?}");
    ends_the_turn(&mut talk);
    told.extend(talk.heard());
    assert_eq!(
        rows(&told, CALL),
        vec![words(HELPER_THOUGHT, "The user wants me to read notes.txt in /work and report its first line."), words(HELPER_TEXT, "alpha one")],
        "the thoughts and the words are two blocks, each told whole, under the call that began the helper: {told:?}"
    );
    assert!(!told.iter().any(|event| matches!(event, Event::Said { .. } | Event::Thought { .. })), "the helper's words are no words of the agent: {told:?}");
}

#[test]
fn what_a_helper_of_opencode_2_said_before_a_step_is_told_before_the_step_and_what_the_agent_says_itself_stays_its_own() {
    let mut talk = at_work();
    let mut told = starts_a_helper(&mut talk);
    talk.update(thinks("I will read the file."));
    talk.update(marked(json!({"sessionUpdate": "tool_call", "toolCallId": "ses_dbed34b32ffe43XSRhZgcHluc6:call_step", "name": "read", "title": "read", "kind": "read", "status": "pending", "locations": [], "rawInput": {}})));
    // The agent's own words come with no mark: they are its own, and the helper's block is not what they end.
    talk.update(json!({"sessionUpdate": "agent_message_chunk", "messageId": "msg_other", "content": {"type": "text", "text": "The helper is working."}}));
    talk.update(says("alpha one"));
    told.extend(talk.heard());
    let first = told.iter().position(|event| matches!(event, Event::ToolEnded { details, .. } if details.iter().any(|detail| matches!(detail, crate::chat::Detail::Output(line) if line.contains("read the file")))));
    let step = told.iter().position(|event| matches!(event, Event::ToolBegan { id, .. } if id.ends_with(":call_step")));
    assert!(first.is_some() && step.is_some() && first < step, "the words that stood before the step are told before it: {told:?}");
    assert!(told.iter().any(|event| matches!(event, Event::Said { text, .. } if text.contains("The helper is working."))), "{told:?}");
    ends_the_turn(&mut talk);
    told.extend(talk.heard());
    assert_eq!(rows(&told, CALL), vec![words(HELPER_THOUGHT, "I will read the file."), words(HELPER_TEXT, "alpha one")], "{told:?}");
}

#[test]
fn the_words_of_a_helper_of_opencode_2_that_no_call_here_began_are_left_out() {
    // The call that began the helper came in a turn this window did not see (a session that was gone back to, a helper of an earlier run): the helper has no card, and its words are not the agent's.
    let mut talk = at_work();
    talk.update(thinks("I was started before."));
    talk.update(says("alpha one"));
    ends_the_turn(&mut talk);
    let told = talk.heard();
    assert!(told.iter().all(|event| !matches!(event, Event::ToolBegan { kind, .. } if kind == HELPER_TEXT || kind == HELPER_THOUGHT)), "{told:?}");
    assert!(!told.iter().any(|event| matches!(event, Event::Said { .. } | Event::Thought { .. })), "{told:?}");
}
