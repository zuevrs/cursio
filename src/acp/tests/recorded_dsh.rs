//! The engine against the words of a real dsh (`fix128_recorded_wires`, w4): the two turns that were recorded from `deepseek-harness-acp` 0.0.1,
//! one that is answered and one that is stopped, played by `cassette.rs` and read for what the window is told.
//!
//! The expectations are written from the lines of the wire (`src/acp/tests/wires/dsh-0.0.1-pong.jsonl`, `dsh-0.0.1-cancel.jsonl`), by hand, and say
//! nothing of how the engine gets there. Each is a function of what the window was told that returns what is wrong, so that the test that shows
//! it red with one word of the recording changed (`red_when_changed`) can say what it failed with.

use super::cassette::{answer_of, ends_of, first_at, last_usage, need, red_when_changed, red_when_said_again_changed, went_wrong, Cassette};
use super::*;

const PONG: &str = "dsh-0.0.1-pong";
const CANCEL: &str = "dsh-0.0.1-cancel";

/// The turn in which dsh was asked for the single word PONG. The lines of the wire say: the agent is `deepseek-harness-acp` 0.0.1 and gives the
/// session `S1`; the prompt is "Reply with the single word PONG and nothing else."; one `agent_message_chunk` with the text `PONG`; one
/// `usage_update` of 7783 used of 1000000, with no cost; the answer to the prompt says `end_turn`.
fn pong_is_told(told: &[chat::Event]) -> Result<(), String> {
    let ready = first_at(told, |event| matches!(event, chat::Event::Hello { ready: true, .. })).ok_or("the Thread is never told that the agent is ready")?;
    let chat::Event::Hello { who, cwd, session, .. } = &told[ready] else { unreachable!("the place of a Hello") };
    // fix176 (t6), the new fact: the Thread says the name of dsh's card, `dsh`, and the agent's own words (`deepseek-harness-acp 0.0.1`) are for the details.
    need(who == "dsh", || format!("the agent says it is deepseek-harness-acp 0.0.1; the Thread says the name of its card, dsh, and it says {who:?}"))?;
    need(cwd == "/tmp/work", || format!("the Thread was started in /tmp/work; it says {cwd:?}"))?;
    need(session.as_deref() == Some("S1"), || format!("the agent's session is S1; the Thread says {session:?}"))?;
    let asked = first_at(told, |event| matches!(event, chat::Event::User { text, .. } if text == "Reply with the single word PONG and nothing else."))
        .ok_or("the Thread does not show what the person asked")?;
    let answer = answer_of(told);
    need(answer == "PONG", || format!("the agent answered PONG; the Thread has {answer:?}"))?;
    let said = first_at(told, |event| matches!(event, chat::Event::Said { .. })).ok_or("the Thread is never told what the agent said")?;
    let usage = last_usage(told);
    need(usage == Some((7_783, 1_000_000, None)), || format!("the agent says the context holds 7783 of 1000000 tokens and no cost; the Thread says {usage:?}"))?;
    let ends = ends_of(told);
    need(ends == [chat::How::Fine], || format!("the agent ended the turn with end_turn, once; the Thread says the turns ended {ends:?}"))?;
    let done = first_at(told, |event| matches!(event, chat::Event::Done { .. })).ok_or("the turn never ends")?;
    need(ready < asked && asked < said && said < done, || format!("the order is: ready, what was asked, the answer, the end; the Thread has {ready}, {asked}, {said}, {done}"))?;
    need(!went_wrong(told), || format!("nothing went wrong in the turn; the Thread was told of something: {told:?}"))
}

/// The turn in which dsh was asked to run `python3 -c "import time; time.sleep(91)"` and was stopped. The lines of the wire say: a thought
/// that begins "The user wants me to run a specific shell command"; a `usage_update` of 7927; a `tool_call` T1 that dsh calls `bash`, of kind
/// `other`, with the command in its `rawInput`; the person's `session/cancel`; the call ends `failed` with the agent's words `Error: tool call
/// aborted`; the answer to the prompt says `cancelled`. A person reads the command that runs, and not the name of dsh's tool: the row of the
/// call is titled with the command and is a command (`execute`).
fn cancel_is_told(told: &[chat::Event]) -> Result<(), String> {
    let command = "python3 -c \"import time; time.sleep(91)\"";
    let thought = first_at(told, |event| matches!(event, chat::Event::Thought { text } if text.starts_with("The user wants me to run a specific shell command")))
        .ok_or("the Thread is never told what the agent thought")?;
    let began = first_at(told, |event| matches!(event, chat::Event::ToolBegan { id, title, kind, .. } if id == "T1" && title == command && kind == "execute"))
        .ok_or_else(|| format!("the Thread is never told that the call T1 began, titled with the command {command}, as a command (execute): {told:?}"))?;
    let ended = first_at(told, |event| matches!(event, chat::Event::ToolEnded { id, .. } if id == "T1")).ok_or("the Thread is never told that the call ended")?;
    let chat::Event::ToolEnded { ok, stopped, title, .. } = &told[ended] else { unreachable!("the place of a ToolEnded") };
    need(title == command, || format!("the call that ended is the command {command}; the Thread says {title:?}"))?;
    need(!*ok, || "the agent said the call failed; the Thread says it went well".to_string())?;
    need(*stopped, || "the person stopped the turn, and the call was cut short by that: the Thread must say it ended stopped, and not that it failed of itself".to_string())?;
    let usage = last_usage(told);
    need(usage == Some((7_927, 1_000_000, None)), || format!("the agent says the context holds 7927 of 1000000 tokens and no cost; the Thread says {usage:?}"))?;
    let ends = ends_of(told);
    need(ends == [chat::How::Stopped], || format!("the agent ended the turn with cancelled, once; the Thread says the turns ended {ends:?}"))?;
    let done = first_at(told, |event| matches!(event, chat::Event::Done { .. })).ok_or("the turn never ends")?;
    need(thought < began && began < ended && ended < done, || format!("the order is: the thought, the call began, the call ended, the end; the Thread has {thought}, {began}, {ended}, {done}"))?;
    need(!went_wrong(told), || format!("a stop is no fault; the Thread was told of one: {told:?}"))
}

fn pong_played(cassette: &Cassette) -> Result<(), String> {
    pong_is_told(&cassette.heard())
}

fn cancel_played(cassette: &Cassette) -> Result<(), String> {
    cancel_is_told(&cassette.heard())
}

#[test]
fn a_real_dsh_asked_for_pong_is_ready_answers_pong_shows_its_usage_and_ends_the_turn() {
    pong_is_told(&Cassette::load(PONG).heard()).unwrap_or_else(|why| panic!("{PONG}: {why}"));
}

#[test]
fn the_pong_expectation_is_red_when_the_recorded_answer_is_another_word_or_the_usage_or_the_end_is() {
    let why = red_when_changed(PONG, "\"text\":\"PONG\"", "\"text\":\"PING\"", pong_played);
    assert!(why.contains("\"PING\""), "it names what the Thread had: {why}");
    let why = red_when_changed(PONG, "\"used\":7783", "\"used\":7784", pong_played);
    assert!(why.contains("7784"), "{why}");
    let why = red_when_changed(PONG, "\"stopReason\":\"end_turn\"", "\"stopReason\":\"cancelled\"", pong_played);
    assert!(why.contains("Stopped"), "{why}");
}

#[test]
fn a_real_dsh_that_is_stopped_ends_the_long_command_stopped_and_the_turn_stopped() {
    cancel_is_told(&Cassette::load(CANCEL).heard()).unwrap_or_else(|why| panic!("{CANCEL}: {why}"));
}

#[test]
fn the_cancel_expectation_is_red_when_the_recorded_end_or_the_call_is_another() {
    let why = red_when_changed(CANCEL, "\"stopReason\":\"cancelled\"", "\"stopReason\":\"end_turn\"", cancel_played);
    assert!(why.contains("Fine"), "{why}");
    // The command is in the person's prompt and in the call: it is said again in both, and the Thread reads it from the call.
    let why = red_when_said_again_changed(CANCEL, "time.sleep(91)", "time.sleep(92)", cancel_played);
    assert!(why.contains("sleep(92)"), "{why}");
    let why = red_when_changed(CANCEL, "\"used\":7927", "\"used\":7000", cancel_played);
    assert!(why.contains("7000"), "{why}");
}
