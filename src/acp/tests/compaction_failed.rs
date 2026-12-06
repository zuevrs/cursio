//! A compaction that failed (`compaction_update` with the status `failed` or `error`) was told as work: the Thread said `Compacting context…` for a
//! compaction that was over, and nothing said that the context was as full as it had been, which is why the agent may refuse the next message. It is
//! now a red note that says so and the agent's reason where it gives one; the other ends (cancelled, skipped, stopped) were a choice and say nothing.

use super::hostile::{at_work, dones, ends_turn};
use super::*;

fn compaction(fields: Value) -> Value {
    let mut update = json!({"sessionUpdate": "compaction_update"});
    for (key, value) in fields.as_object().into_iter().flatten() {
        update[key] = value.clone();
    }
    update
}

#[test]
fn a_compaction_that_failed_says_so_and_why_in_a_red_note_and_is_not_shown_as_work_again() {
    for (fields, said) in [
        (json!({"status": "failed", "error": "No API key for anthropic"}), "Context compaction failed: No API key for anthropic"),
        (json!({"status": "failed", "error": {"message": "context   too\nsmall"}}), "Context compaction failed: context too small"),
        (json!({"status": "Error", "message": "model refused"}), "Context compaction failed: model refused"),
        (json!({"status": "failed"}), "Context compaction failed"),
    ] {
        let mut talk = at_work();
        talk.update(compaction(json!({"status": "in_progress", "reason": "threshold"})));
        talk.heard();
        let told_before = talk.told.len();
        talk.update(compaction(fields.clone()));
        let heard = talk.heard();
        assert_eq!(notes(&heard), [(said.to_string(), true)], "{fields}: {heard:?}");
        assert!(
            talk.told[told_before..].iter().all(|told| told.activity.as_deref() != Some("Compacting context\u{2026}")),
            "{fields}: the failure is no work: {:?}",
            &talk.told[told_before..]
        );
    }
}

#[test]
fn the_ends_that_were_a_choice_say_nothing_and_a_compaction_that_went_well_is_what_it_was() {
    for status in ["cancelled", "skipped", "stopped"] {
        let mut talk = at_work();
        talk.update(compaction(json!({"status": status, "error": "not a failure"})));
        let heard = talk.heard();
        assert!(notes(&heard).is_empty(), "{status}: {heard:?}");
    }
    let mut talk = at_work();
    talk.update(compaction(json!({"status": "completed", "tokensBefore": 150_000, "tokensAfter": 20_000})));
    let heard = talk.heard();
    let found = notes(&heard);
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].0.starts_with("compacted") && !found[0].1, "{found:?}");
}

#[test]
fn a_reason_of_a_megabyte_is_cut_and_a_flood_of_failures_is_counted_and_the_turn_still_ends() {
    let mut talk = at_work();
    talk.update(compaction(json!({"status": "failed", "error": "x ".repeat(500_000)})));
    let heard = talk.heard();
    let found = notes(&heard);
    assert_eq!(found.len(), 1, "{}", found.len());
    assert!(found[0].0.chars().count() < 400, "{} letters", found[0].0.chars().count());
    for _ in 0..3_000 {
        talk.update(compaction(json!({"status": "failed", "error": "again"})));
    }
    let heard = talk.heard();
    assert!(notes(&heard).len() <= 2_001, "{} notes", notes(&heard).len());
    ends_turn(&mut talk, 3);
    assert_eq!(dones(&talk.heard()), 1);
}

#[test]
fn what_omp_said_in_its_notice_is_not_said_again_by_the_end_and_does_not_hush_the_next_failure() {
    let mut talk = at_work();
    talk.update(compaction(json!({"status": "in_progress"})));
    talk.update(json!({"sessionUpdate": "notice", "level": "error", "message": "Compaction failed: no model"}));
    talk.update(compaction(json!({"status": "failed"})));
    let heard = talk.heard();
    assert_eq!(notes(&heard), [("Compaction failed: no model".to_string(), true)], "once, with the reason the agent gave: {heard:?}");
    // The next compaction is its own: its failure is told, though the flag of the one before was never used up by a frame that carried a reason.
    talk.update(compaction(json!({"status": "in_progress"})));
    talk.update(compaction(json!({"status": "failed", "error": "the summary was too long"})));
    let heard = talk.heard();
    assert_eq!(notes(&heard), [("Context compaction failed: the summary was too long".to_string(), true)], "{heard:?}");
    // A notice that is no failure of a compaction does not take the next one's note away.
    talk.update(json!({"sessionUpdate": "notice", "level": "error", "message": "The provider is slow"}));
    talk.update(compaction(json!({"status": "failed"})));
    let heard = talk.heard();
    assert_eq!(notes(&heard).len(), 2, "{heard:?}");
    assert!(notes(&heard).contains(&("Context compaction failed".to_string(), true)), "{heard:?}");
}

// ---- a `/compact` that the agent refuses with an ERROR in the words of one that has nothing to do (pi-acp: PI-1 of 2026-12-06)

fn always() -> bool {
    true
}

/// A Thread of pi's adapter whose person sent `text`: the agent answers that prompt with the error `Internal error (details)`, as pi-acp does, and the Thread is
/// told what the window is told. `retry` is the setting that sends a failed turn again.
fn refused(text: &str, details: &str, retry: bool) -> (Talk, Vec<chat::Event>) {
    let command = ["npx", "-y", "pi-acp"].iter().map(|word| word.to_string()).collect();
    let mut talk = Talk::new(Options { command, name: Some("pi".into()), ..chatty() });
    if retry {
        talk.engine.tries_again_by(always, None);
    }
    talk.up();
    talk.heard();
    talk.says(chat::Input::Say { text: text.into(), files: vec![] });
    let id = last_id(&talk);
    talk.heard();
    talk.hears(json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32603, "message": "Internal error", "data": {"details": details}}}));
    let told = talk.heard();
    (talk, told)
}

#[test]
fn pi_with_nothing_to_compact_ends_the_turn_as_the_quiet_note_and_not_as_a_failure() {
    // The words are the ones of the real run: the adapter's error for a session that has said nothing yet.
    let details = "pi compact failed: Nothing to compact (session too small)";
    for retry in [false, true] {
        let (mut talk, told) = refused("/compact", details, retry);
        assert_eq!(notes(&told), [("Nothing to compact yet".to_string(), false)], "retry {retry}: {told:?}");
        assert_eq!(super::dones(&told), [(chat::How::Fine, "done".to_string())], "retry {retry}: not a red failure: {told:?}");
        assert!(!told.iter().any(|event| matches!(event, chat::Event::Retrying { .. })), "retry {retry}: nothing here may pass, so nothing is sent again: {told:?}");
        assert!(talk.engine.is_at_rest(), "retry {retry}: the Thread is free for the next message");
        talk.says(chat::Input::Say { text: "next".into(), files: vec![] });
        assert_eq!(prompts_sent(&talk), ["/compact", "next"], "retry {retry}");
    }
}

#[test]
fn a_compaction_refused_as_already_done_is_the_quiet_note_too() {
    let (_, told) = refused("/compact keep the plan", "pi compact failed: Already compacted", false);
    assert_eq!(notes(&told), [("Already compacted".to_string(), false)], "{told:?}");
    assert_eq!(super::dones(&told), [(chat::How::Fine, "done".to_string())], "{told:?}");
}

#[test]
fn any_other_failure_of_a_compaction_stays_a_failure_and_so_do_these_words_outside_one() {
    // A real failure of the compaction is as red as it was, and says why.
    let (_, told) = refused("/compact", "pi compact failed: No API key for anthropic", false);
    let done = super::dones(&told);
    assert_eq!(done.len(), 1, "{told:?}");
    assert_eq!(done[0].0, chat::How::Failed, "{told:?}");
    assert!(!notes(&told).iter().any(|(text, _)| text == "Nothing to compact yet"), "{told:?}");
    // The same words for a turn that is no compaction are no quiet note: only a compaction has nothing to compact.
    let (_, told) = refused("fix the build", "pi compact failed: Nothing to compact (session too small)", false);
    let done = super::dones(&told);
    assert_eq!(done.len(), 1, "{told:?}");
    assert_eq!(done[0].0, chat::How::Failed, "{told:?}");
    assert!(!notes(&told).iter().any(|(text, _)| text == "Nothing to compact yet"), "{told:?}");
}
