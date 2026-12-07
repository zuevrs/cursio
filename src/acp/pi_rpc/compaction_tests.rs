//! What the bridge says of pi's compaction: one calm word where there is nothing to compact, a failure told once, and a stop that does not put the live line back.

use super::stand_in::*;
use super::*;
use crate::acp::tests::dones;
use crate::chat;

fn compaction_start(reason: &str) -> Value {
    json!({"type": "compaction_start", "reason": reason})
}

/// How pi says that a compaction ended: with an error, or stopped, or well (`result`).
fn compaction_end(error: Option<&str>, aborted: bool) -> Value {
    let mut record = json!({"type": "compaction_end", "reason": "manual", "result": null, "aborted": aborted, "willRetry": false});
    if let Some(why) = error {
        record["errorMessage"] = json!(why);
    }
    record
}

fn auto_compaction_end(error: &str) -> Value {
    json!({"type": "auto_compaction_end", "reason": "threshold", "result": null, "aborted": false, "willRetry": false, "errorMessage": error})
}

/// What pi says when it has nothing to compact, as the real pi says it: the same words in the end of the compaction and in the refusal of `compact`.
const NOTHING: &str = "Compaction failed: Nothing to compact (session too small)";
const NOTHING_REFUSED: &str = "Nothing to compact (session too small)";

/// A Thread that begins with `/compact` and a pi that says the start and the end of the compaction itself and answers `compact` after them, as the real pi does.
fn compacting(prompt: &str) -> Rig {
    let mut rig = Rig::new(Some(prompt));
    rig.pi.ignores.insert("compact".into());
    rig.up();
    rig.talk.heard();
    rig
}

/// pi's answer to the `compact` that the Thread sent.
fn compact_answered(rig: &mut Rig, success: bool, error: &str) {
    let id = rig.commands_of("compact")[0]["id"].clone();
    let mut answer = json!({"type": "response", "command": "compact", "success": success, "id": id});
    if !success {
        answer["error"] = json!(error);
    }
    rig.record(answer);
}

fn notes_of(told: &[chat::Event]) -> Vec<(String, bool)> {
    told.iter()
        .filter_map(|event| match event {
            chat::Event::Note { text, bad } => Some((text.clone(), *bad)),
            _ => None,
        })
        .collect()
}

/// What the live line said, in order.
fn works_of(told: &[chat::Event]) -> Vec<String> {
    told.iter()
        .filter_map(|event| match event {
            chat::Event::Working { doing, .. } => Some(doing.clone().unwrap_or_default()),
            _ => None,
        })
        .collect()
}

fn hows_of(told: &[chat::Event]) -> Vec<chat::How> {
    dones(told).iter().map(|(how, _)| *how).collect()
}

// ---- nothing to compact is no failure

#[test]
fn a_pi_with_nothing_to_compact_gives_one_calm_note_and_no_red_one() {
    for prompt in ["/compact", "/compact keep the file names"] {
        let mut rig = compacting(prompt);
        rig.play(&[compaction_start("manual"), compaction_end(Some(NOTHING), false)]);
        compact_answered(&mut rig, false, NOTHING_REFUSED);
        let told = rig.talk.heard();
        assert_eq!(notes_of(&told), [("Nothing to compact yet".to_string(), false)], "{prompt}: {told:?}");
        assert_eq!(hows_of(&told), [chat::How::Fine], "{prompt}: the turn ends well");
        assert_eq!(works_of(&told), ["Compacting context\u{2026}"], "{prompt}: and the live line says it once");
    }
}

#[test]
fn the_bridge_tells_nothing_of_a_manual_compaction_that_had_nothing_to_do_and_leaves_it_to_the_refusal() {
    let mut wire = Wire::open();
    wire.pi.ignores.insert("compact".into());
    wire.pi.refuses.insert("compact".into(), NOTHING_REFUSED.into());
    wire.prompts(3, "/compact");
    wire.play(&[compaction_start("manual"), compaction_end(Some(NOTHING), false)]);
    let updates = wire.updates();
    assert_eq!(kinds_of(&updates), ["compaction_update"], "only the beginning: no red note and no end that says failed");
    assert_eq!(updates[0]["status"], "in_progress");
    // pi's `compaction_end` comes before the answer of `compact`, which is what the Thread reads as the quiet kind of reply.
    wire.answer_late("compact");
    assert!(matches!(wire.answer(3), Some(Err(failure)) if failure.message.contains("Nothing to compact")));
    assert_eq!(wire.answers(3), 1);
}

#[test]
fn a_compaction_that_pi_begins_by_itself_and_has_nothing_to_do_is_one_calm_note_and_ends_the_wait() {
    for end in ["auto_compaction_end", "compaction_end"] {
        let mut wire = Wire::open();
        wire.prompts(3, "go");
        wire.pi_says(agent_start());
        wire.take();
        wire.pi_says(json!({"type": "auto_compaction_start", "reason": "threshold"}));
        let mut record = auto_compaction_end(NOTHING);
        record["type"] = json!(end);
        wire.pi_says(record);
        let updates = wire.updates();
        assert_eq!(kinds_of(&updates), ["compaction_update", "notice", "compaction_update"], "{end}");
        assert_eq!((updates[1]["level"].as_str(), updates[1]["message"].as_str()), (Some("info"), Some("Nothing to compact yet")), "{end}");
        // It is an end that the Thread reads as one, so that what waited for the compaction goes, and it is no failure.
        assert_eq!(updates[2]["status"], "skipped", "{end}");
    }
}

#[test]
fn words_that_hold_nothing_to_compact_in_any_form_are_calm_as_the_thread_reads_them() {
    // `compaction_note` calls any text that holds the words calm, whatever stands round them, in any letter case; the bridge asks the same function, so the two never disagree about a failure.
    for said in [
        "Nothing to compact",
        "NOTHING TO COMPACT (session too small)",
        "nothing to compact",
        "Compaction failed: nothing to compact in the tail of a session this small",
        "Summary failed after a retry; Nothing to compact (session too small)",
        "Nothing to\ncompact (session too small)",
        "Already compacted",
    ] {
        let mut wire = Wire::open();
        wire.prompts(3, "go");
        wire.pi_says(agent_start());
        wire.take();
        wire.play(&[compaction_start("threshold"), auto_compaction_end(said)]);
        let updates = wire.updates();
        let notes: Vec<&str> = updates.iter().filter(|update| update["sessionUpdate"] == "notice").filter_map(|update| update["message"].as_str()).collect();
        assert_eq!(notes.len(), 1, "{said:?}: {updates:?}");
        assert!(notes[0] == "Nothing to compact yet" || notes[0] == "Already compacted", "{said:?}: {notes:?}");
        assert!(updates.iter().all(|update| update["status"] != "failed"), "{said:?}: no failure is told");
    }
}

// ---- every other failure is told once

#[test]
fn a_failure_of_a_compaction_is_told_once_with_the_prefix_once() {
    for (said, told_as) in [
        ("the summary was too long", "Compaction failed: the summary was too long"),
        ("Compaction failed: the summary was too long", "Compaction failed: the summary was too long"),
        ("compaction failed: disk full", "Compaction failed: disk full"),
        ("COMPACTION FAILED: disk full", "Compaction failed: disk full"),
        ("Compaction Failed - disk full", "Compaction failed - disk full"),
        ("Compaction failed", "Compaction failed"),
        ("Compaction failed:", "Compaction failed"),
        ("Compaction failed:   ", "Compaction failed"),
        // The prefix is a word: letters that follow it make it no prefix.
        ("Compaction failedover", "Compaction failed: Compaction failedover"),
        // A pi that says it in its own tongue, with a cut of the prefix's length that falls inside a letter.
        ("Ошибка: нет места для сводки", "Compaction failed: Ошибка: нет места для сводки"),
        ("🙂🙂🙂🙂🙂 broke", "Compaction failed: 🙂🙂🙂🙂🙂 broke"),
        // An error of several lines is one line of the Thread.
        ("Compaction failed: the call broke\n  at summarise (compact.js:41)\n\n", "Compaction failed: the call broke at summarise (compact.js:41)"),
        ("the call broke\r\nthe model said no", "Compaction failed: the call broke the model said no"),
    ] {
        // Through the Thread's own engine, which tells a failure a second time when the note does not open with exactly its words.
        let mut rig = Rig::new(Some("go"));
        rig.up();
        rig.talk.heard();
        rig.play(&[agent_start(), json!({"type": "auto_compaction_start", "reason": "threshold"}), auto_compaction_end(said)]);
        let told = rig.talk.heard();
        assert_eq!(notes_of(&told), [(told_as.to_string(), true)], "{said:?}: {told:?}");
    }
}

#[test]
fn a_failure_is_told_once_whichever_record_pi_ends_it_with_and_ends_the_compaction_as_failed() {
    for end in ["compaction_end", "auto_compaction_end"] {
        let mut wire = Wire::open();
        wire.prompts(3, "go");
        wire.pi_says(agent_start());
        wire.take();
        let mut record = auto_compaction_end("Compaction failed: the summary was too long");
        record["type"] = json!(end);
        wire.pi_says(record);
        let updates = wire.updates();
        assert_eq!(kinds_of(&updates), ["notice", "compaction_update"], "{end}");
        assert_eq!((updates[0]["level"].as_str(), updates[0]["message"].as_str()), (Some("error"), Some("Compaction failed: the summary was too long")));
        assert_eq!(updates[1]["status"], "failed");
    }
}

#[test]
fn an_empty_error_message_is_no_error_and_a_retry_is_still_waited_for() {
    // pi that says `errorMessage` with nothing in it ended the compaction well: no failure is told.
    let mut wire = Wire::open();
    wire.prompts(3, "go");
    wire.pi_says(agent_start());
    wire.take();
    wire.play(&[
        compaction_start("overflow"),
        json!({"type": "compaction_end", "reason": "overflow", "result": {"summary": "s", "tokensBefore": 700}, "aborted": false, "willRetry": false, "errorMessage": "  "}),
    ]);
    let updates = wire.updates();
    assert_eq!(kinds_of(&updates), ["compaction_update", "compaction_update"]);
    assert_eq!((updates[1]["status"].as_str(), updates[1]["tokensBefore"].as_u64()), (Some("completed"), Some(700)));

    // A compaction that failed and that pi goes on from (`willRetry`) is told once, and the turn is still waited for.
    wire.play(&[
        compaction_start("overflow"),
        json!({"type": "compaction_end", "reason": "overflow", "result": null, "aborted": false, "willRetry": true, "errorMessage": "the summary was too long"}),
    ]);
    let updates = wire.updates();
    assert_eq!(kinds_of(&updates), ["compaction_update", "notice", "compaction_update"]);
    assert_eq!(updates[1]["message"], "Compaction failed: the summary was too long");
    assert!(wire.bridge.expect_more, "pi goes on from the compaction");
}

// ---- a stop in a compaction

#[test]
fn a_stop_in_a_compaction_says_aborted_once_and_does_not_put_the_live_line_back() {
    let mut rig = compacting("/compact");
    rig.record(compaction_start("manual"));
    rig.talk.says(chat::Input::Cancel);
    rig.serve();
    assert_eq!((rig.commands_of("abort").len(), rig.commands_of("abort_compaction").len()), (1, 1));
    rig.record(compaction_end(None, true));
    compact_answered(&mut rig, false, "Compaction cancelled");
    let told = rig.talk.heard();
    assert_eq!(notes_of(&told), [("Compaction aborted".to_string(), false)], "{told:?}");
    assert_eq!(hows_of(&told), [chat::How::Stopped]);
    // The live line says that it works, then that it cancels, and nothing after the note puts "Compacting context..." back for the moment before the turn is over.
    let at = told.iter().position(|event| matches!(event, chat::Event::Note { .. })).expect("the note");
    assert!(works_of(&told[at..]).is_empty(), "{:?}", works_of(&told[at..]));
    assert_eq!(works_of(&told), ["Compacting context\u{2026}", chat::CANCELLING]);
}

#[test]
fn the_bridge_tells_the_abort_of_a_manual_compaction_as_a_note_only() {
    let mut wire = Wire::open();
    wire.pi.ignores.insert("compact".into());
    wire.pi.refuses.insert("compact".into(), "Compaction cancelled".into());
    wire.prompts(3, "/compact");
    wire.pi_says(compaction_start("manual"));
    wire.asks(4, "session/cancel", json!({"sessionId": "s"}));
    wire.pi_says(compaction_end(None, true));
    let updates = wire.updates();
    assert_eq!(kinds_of(&updates), ["compaction_update", "notice"], "no end of the compaction that the Thread would read as still at work");
    assert_eq!(updates[0]["status"], "in_progress");
    assert_eq!(updates[1]["message"], "Compaction aborted");
    wire.answer_late("compact");
    assert_eq!(wire.answer(3).and_then(Result::ok), Some(json!({"stopReason": "cancelled"})));
}

#[test]
fn a_compaction_that_pi_begins_by_itself_and_is_stopped_is_still_told_as_ended() {
    // Nothing waits for the turn here, so the end is what lets the messages that waited for the compaction go.
    let mut wire = Wire::open();
    wire.prompts(3, "go");
    wire.pi_says(agent_start());
    wire.take();
    wire.play(&[json!({"type": "auto_compaction_start", "reason": "threshold"}), json!({"type": "auto_compaction_end", "reason": "threshold", "result": null, "aborted": true, "willRetry": false})]);
    let updates = wire.updates();
    assert_eq!(kinds_of(&updates), ["compaction_update", "notice", "compaction_update"]);
    assert_eq!(updates[2]["status"], "cancelled");
}
