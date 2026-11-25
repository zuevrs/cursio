//! The adapter's own compaction of an idle session (claude-agent-acp 0.102.0, its PR #1522; build224, A4). A session whose prompt cache is about to lapse (54
//! minutes after its last answer, with 200,000 tokens or more in its context) is compacted by the adapter itself, as a turn of its own through the path of a
//! prompt: no `session/prompt` of ours is open, and a client that said `session.compaction` in `initialize` (this one does) is told it as the lifecycle of the
//! protocol, `compaction_update` `in_progress`, the summary as it streams in `compaction_summary_chunk`s, and `compaction_update` `completed`, `failed` or
//! `cancelled` (`context-compaction.js` of the adapter: the frames below are its own shapes, and its `/compact` is never echoed to the client). What the
//! Thread shows of it, and does:
//! - the live line and the pill, from the first word of the adapter to its last (`Working`, told between turns, and taken away by `WorkOver`), as the card of
//!   Claude Code says (`VendorAcpQuirks::idle_compaction_is_work`); nothing is told of it to the rail, which would show a tab that worked and is done;
//! - ONE quiet note at its end, in the agent's own words: no message of the person (the `/compact` is the adapter's, never typed here), no answer of the
//!   agent, and no second row for the summary that streams in;
//! - a Stop gives it up (`session/cancel`: the adapter runs the compaction as a turn, which a cancel ends) and gives the words that wait back to the field;
//! - what the person says meanwhile waits where a message waits behind a turn, goes once at its end, and what was already waiting is not touched;
//! - an agent whose card does not say so (omp, Pi, Codex ...) is told nothing as work, as `hostile.rs` pins for omp: its Stop would have nothing to stop.
//!
//! Each stand-in is a list of messages of the adapter's own shape, never a real agent.

use super::hostile::{ends_turn, thread_of};
use super::*;

const ADAPTER: [&str; 3] = ["npx", "-y", "@agentclientprotocol/claude-agent-acp@0.112.0"];
const ID: &str = "compaction-1";

/// A Thread of the agent whose program is `command`, whose first turn has ended: it waits for what is said next, and the next request has the id 4.
fn idle_with(command: &[&str]) -> (Talk, chat::ChatLog) {
    let command = command.iter().map(|word| word.to_string()).collect();
    let mut talk = Talk::new(Options { command, prompt: Some("first".into()), ..chatty() });
    talk.up();
    assert_eq!(prompts_sent(&talk), ["first"]);
    ends_turn(&mut talk, 3);
    let mut log = chat::ChatLog::default();
    thread_of(&mut talk, &mut log);
    (talk, log)
}

/// A Thread of Claude Code's adapter at rest.
fn idle() -> (Talk, chat::ChatLog) {
    idle_with(&ADAPTER)
}

fn began() -> Value {
    json!({"sessionUpdate": "compaction_update", "compactionId": ID, "status": "in_progress"})
}

fn summary(text: &str) -> Value {
    json!({"sessionUpdate": "compaction_summary_chunk", "compactionId": ID, "content": {"type": "text", "text": text}})
}

fn ended(status: &str) -> Value {
    json!({"sessionUpdate": "compaction_update", "compactionId": ID, "status": status})
}

fn usage() -> Value {
    json!({"sessionUpdate": "usage_update", "used": 21_000, "size": 200_000})
}

/// The whole of it as the adapter tells it when it streams the summary: the opening, the pieces, how full the context is now, the end.
fn compaction(talk: &mut Talk) {
    talk.update(began());
    talk.update(summary("The person asked for the cache to be kept warm "));
    talk.update(summary("and the tests were passing."));
    talk.update(usage());
    talk.update(ended("completed"));
}

fn says(talk: &mut Talk, text: &str) {
    talk.says(chat::Input::Say { text: text.into(), files: vec![] });
}

fn cancels(talk: &Talk) -> usize {
    talk.sent_methods().iter().filter(|method| *method == "session/cancel").count()
}

/// What the window is told since it looked, kept by the Thread, and given back.
fn hear(talk: &mut Talk, log: &mut chat::ChatLog) -> Vec<chat::Event> {
    let told = talk.heard();
    for event in told.clone() {
        log.apply(event);
    }
    told
}

/// What a window that comes now is told of the Thread: everything that the engine keeps for it, as `Resend` asks for it.
fn newcomer(talk: &mut Talk) -> chat::ChatLog {
    talk.says(chat::Input::Resend);
    let mut log = chat::ChatLog::default();
    for event in talk.heard() {
        log.apply(event);
    }
    log
}

fn worked(told: &[chat::Event]) -> usize {
    told.iter().filter(|event| matches!(event, chat::Event::Working { .. })).count()
}

fn doing(log: &chat::ChatLog) -> Option<&str> {
    log.working.as_ref().and_then(|working| working.doing.as_deref())
}

#[test]
fn the_adapters_own_compaction_of_an_idle_session_is_one_quiet_note_of_the_agent_and_no_message_of_anyone() {
    let (mut talk, mut log) = idle();
    let before = log.items.len();
    compaction(&mut talk);
    thread_of(&mut talk, &mut log);
    let rows = &log.items[before..];
    assert!(matches!(rows, [chat::Item::Note { text, bad: false }] if text == "Context compacted"), "one quiet note and nothing else: {rows:?}");
    // The `/compact` that the adapter sent itself is nobody's message, and the summary is not an answer.
    assert!(log.items.iter().all(|item| !matches!(item, chat::Item::User { text, .. } if text.contains("compact"))), "{:?}", log.items);
    assert!(log.items.iter().all(|item| !matches!(item, chat::Item::Said(text) if text.contains("cache"))), "{:?}", log.items);
    assert_eq!(prompts_sent(&talk), ["first"], "nothing was sent to the agent for it");
}

#[test]
fn a_summary_that_comes_whole_with_the_end_is_the_same_one_note() {
    // Where the adapter did not stream the summary it is in the last update, as a list of blocks of content: the note is the same one.
    let (mut talk, mut log) = idle();
    let before = log.items.len();
    talk.update(began());
    talk.update(json!({"sessionUpdate": "compaction_update", "compactionId": ID, "status": "completed", "summary": [{"type": "text", "text": "The tests were passing."}]}));
    thread_of(&mut talk, &mut log);
    let rows = &log.items[before..];
    assert!(matches!(rows, [chat::Item::Note { bad: false, .. }]), "{rows:?}");
}

#[test]
fn the_thread_works_from_the_first_word_of_the_adapters_compaction_to_its_end_whichever_end_it_is() {
    for end in ["completed", "failed", "cancelled"] {
        let (mut talk, mut log) = idle();
        let told_before = talk.told.len();
        let mut told = Vec::new();
        talk.update(began());
        told.extend(hear(&mut talk, &mut log));
        assert_eq!(doing(&log), Some("Compacting context\u{2026}"), "{end}: the live line and the pill come on with its first word");
        // Its summary, how full the context is, and the adapter saying again that it goes on are no end, and are no new beginning.
        for update in [summary("The person asked "), usage(), began()] {
            talk.update(update);
            told.extend(hear(&mut talk, &mut log));
            assert!(log.working.is_some(), "{end}: it stands until the adapter says the end");
        }
        assert_eq!(worked(&told), 1, "{end}: told once, at its first word: {told:?}");
        // The rail is told nothing of it: a tab that works and then is done would say that the agent finished.
        assert!(talk.told[told_before..].iter().all(|told| told.state != Some(AgentState::Working)), "{end}: {:?}", &talk.told[told_before..]);
        talk.update(ended(end));
        told.extend(hear(&mut talk, &mut log));
        assert!(log.working.is_none(), "{end}: they go with the end of the compaction: {told:?}");
        assert!(matches!(told.last(), Some(chat::Event::WorkOver)), "{end}: {told:?}");
    }
}

#[test]
fn a_window_that_comes_while_the_adapter_compacts_is_told_that_it_works_and_one_that_comes_after_its_end_is_not() {
    let (mut talk, mut log) = idle();
    talk.update(began());
    hear(&mut talk, &mut log);
    // A window that comes while it compacts is told the work (a late window takes it as work between turns), and one that comes after it is not.
    let late = newcomer(&mut talk);
    assert_eq!(doing(&late), Some("Compacting context\u{2026}"));
    talk.update(ended("completed"));
    hear(&mut talk, &mut log);
    let later = newcomer(&mut talk);
    assert!(later.working.is_none(), "the window that comes after its end is not told it works");
}

#[test]
fn a_stop_while_the_adapter_compacts_asks_it_to_give_up_once_and_gives_the_waiting_words_back() {
    let (mut talk, mut log) = idle();
    talk.update(began());
    says(&mut talk, "next");
    hear(&mut talk, &mut log);
    assert_eq!(cancels(&talk), 0);
    talk.says(chat::Input::Cancel);
    let told = hear(&mut talk, &mut log);
    assert_eq!(cancels(&talk), 1, "the adapter runs its compaction as a turn of its own, which a cancel ends");
    assert!(told.iter().any(|event| matches!(event, chat::Event::QueueDropped { texts, .. } if *texts == ["next"])), "the words go back to the field: {told:?}");
    assert_eq!(doing(&log), Some(chat::CANCELLING), "it is given up and says so, until the adapter says that it ended");
    talk.says(chat::Input::Cancel);
    assert_eq!(cancels(&talk), 1, "a second Stop asks nothing more");
    talk.update(ended("cancelled"));
    hear(&mut talk, &mut log);
    assert!(log.working.is_none());
    assert_eq!(prompts_sent(&talk), ["first"], "what was given back is not sent");
}

#[test]
fn a_compaction_that_the_adapter_never_ends_does_not_leave_the_thread_working_for_ever() {
    let (mut talk, mut log) = idle();
    talk.update(began());
    hear(&mut talk, &mut log);
    talk.later(Duration::from_secs(60));
    talk.ev(Ev::Tick);
    hear(&mut talk, &mut log);
    assert!(log.working.is_some(), "a minute is not too long for a compaction");
    talk.later(Duration::from_secs(600));
    talk.ev(Ev::Tick);
    hear(&mut talk, &mut log);
    assert!(log.working.is_none(), "ten minutes is: the wait for it ends and so does the work that was told for it");
}

#[test]
fn what_is_said_while_the_adapter_compacts_waits_and_goes_once_at_its_end_and_the_field_and_the_queue_are_not_touched() {
    let (mut talk, mut log) = idle();
    talk.update(began());
    says(&mut talk, "next");
    says(&mut talk, "and then");
    // The words wait where a message waits behind a turn, in the order they were said, and nothing goes to the agent while it compacts.
    thread_of(&mut talk, &mut log);
    let waiting = |log: &chat::ChatLog| log.items.iter().filter(|item| matches!(item, chat::Item::User { queued: true, .. })).count();
    assert_eq!(waiting(&log), 2);
    assert_eq!(prompts_sent(&talk), ["first"]);
    talk.update(summary("The person asked "));
    talk.update(usage());
    assert_eq!(prompts_sent(&talk), ["first"], "its summary and its usage are no end");
    talk.update(ended("completed"));
    // The first goes, once, as the next turn; the second waits behind that turn as it always does.
    assert_eq!(prompts_sent(&talk), ["first", "next"]);
    let told = talk.heard();
    assert!(told.iter().all(|event| !matches!(event, chat::Event::QueueDropped { .. } | chat::Event::EditorText { .. })), "{told:?}");
    for event in told {
        log.apply(event);
    }
    assert_eq!(waiting(&log), 1, "the second still waits");
    assert!(log.working.is_some(), "the turn that the first message began is at work, and the end of the compaction did not take that away");
    ends_turn(&mut talk, 4);
    assert_eq!(prompts_sent(&talk), ["first", "next", "and then"]);
}

#[test]
fn a_message_sent_now_begins_its_turn_and_the_end_of_the_compaction_leaves_the_work_of_that_turn_alone() {
    let (mut talk, mut log) = idle();
    talk.update(began());
    says(&mut talk, "next");
    hear(&mut talk, &mut log);
    talk.says(chat::Input::SendNow { at: 0, text: "next".into() });
    hear(&mut talk, &mut log);
    assert_eq!(prompts_sent(&talk), ["first", "next"], "the person said it is theirs to send");
    assert!(log.working.is_some(), "the turn is at work");
    // The adapter says the end of its compaction while that turn runs: a note, and not the end of the work of the turn.
    talk.update(ended("completed"));
    let told = hear(&mut talk, &mut log);
    assert!(!told.iter().any(|event| matches!(event, chat::Event::WorkOver)), "{told:?}");
    assert!(log.working.is_some(), "the work of the turn stays until the turn ends");
    ends_turn(&mut talk, 4);
    hear(&mut talk, &mut log);
    assert!(log.working.is_none());
}

#[test]
fn a_compaction_that_a_session_tells_again_from_its_past_is_history_and_is_no_work() {
    let mut talk = Talk::new(Options { command: ADAPTER.iter().map(|word| word.to_string()).collect(), resume: Some("sess-9".into()), ..chatty() });
    up_with(&mut talk, json!({"loadSession": true}));
    in_session(&mut talk, "sess-9", user_said("m1", "fix the build"));
    in_session(&mut talk, "sess-9", said("Looking."));
    in_session(&mut talk, "sess-9", began());
    in_session(&mut talk, "sess-9", ended("completed"));
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {}}));
    let mut log = chat::ChatLog::default();
    let told = hear(&mut talk, &mut log);
    assert_eq!(worked(&told), 0, "{told:?}");
    assert!(log.working.is_none(), "{told:?}");
}

#[test]
fn an_agent_whose_card_does_not_say_so_is_told_nothing_as_work_and_its_stop_has_nothing_to_stop() {
    for command in [&["/opt/fake/agent", "--acp"][..], &["npx", "-y", "pi-acp"], &["npx", "-y", "@agentclientprotocol/codex-acp@2.12.0"]] {
        let (mut talk, mut log) = idle_with(command);
        let told_before = talk.told.len();
        for update in [began(), summary("The person asked "), usage()] {
            talk.update(update);
            thread_of(&mut talk, &mut log);
            assert!(log.working.is_none(), "{command:?}: no turn is open, so the Thread would say Working for good with a Stop that does nothing");
        }
        assert!(talk.told[told_before..].iter().all(|told| told.state != Some(AgentState::Working)), "{command:?}: {:?}", &talk.told[told_before..]);
        talk.says(chat::Input::Cancel);
        assert_eq!(cancels(&talk), 0, "{command:?}: Stop has nothing to stop");
        talk.update(ended("completed"));
        thread_of(&mut talk, &mut log);
        assert!(log.working.is_none(), "{command:?}");
    }
}
