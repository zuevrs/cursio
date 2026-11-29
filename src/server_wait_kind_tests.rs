//! What a Manager's agent is told of a helper that waits (`research60` I07): which kind of wait it is and what it may do about it, in the words of
//! `wait_kind::wait_clause`; the memory that lets one line of why follow an agent's own refusal (`Refusals`, `is_a_reason`); and that every sentence
//! the server can write of a wait is one that a saved session knows for a report and draws no bubble for (`acp::is_subagent_wake_prompt`). What the
//! guard does with the keys and with the line is in `server_answer_guard_tests.rs`, and what a Manager hears of a helper's END is in
//! `server_helper_end_tests.rs`.

use super::*;
use crate::waiting::Kind;

/// Every kind of wait that a report can carry, and the one that is not known.
const KINDS: [Option<Kind>; 5] = [Some(Kind::Question), Some(Kind::Permission), Some(Kind::Plan), Some(Kind::SignIn), None];

fn clause(kind: Option<Kind>) -> String {
    wait_kind::wait_clause(7, "codex", "Allow git push?", kind)
}

fn waiting(kind: Option<Kind>) -> ChildReport {
    ChildReport {
        background: 0,
        child_pane: 7,
        child_name: "codex".into(),
        state: AgentState::Waiting,
        duration: Duration::from_secs(15),
        detail: "Allow git push?".into(),
        at: Instant::now(),
        folder: None,
        said: None,
        wait: kind,
    }
}

fn done() -> ChildReport {
    ChildReport {
        background: 0,
        child_pane: 9,
        child_name: "pi".into(),
        state: AgentState::Done,
        duration: Duration::from_secs(30),
        detail: "All tests pass.".into(),
        at: Instant::now(),
        folder: None,
        said: None,
        wait: None,
    }
}

#[test]
fn each_kind_of_wait_is_told_in_words_that_say_what_the_manager_may_do_about_it() {
    assert_eq!(
        clause(Some(Kind::Question)),
        "pane 7 (codex) asks: \"Allow git push?\". You may answer it: cursio answer 7 lists its options and cursio answer 7 NUMBER picks one. If you cannot answer it, tell the user."
    );
    let permission = "pane 7 (codex) needs permission: \"Allow git push?\". Only the user can allow it, on the Board or in pane 7: tell the user. You may refuse it: cursio answer 7 NUMBER with the number of the option that says no, then one line of why with cursio send 7 --when idle \"REASON\". Never allow it yourself.";
    assert_eq!(clause(Some(Kind::Permission)), permission);
    assert_eq!(clause(Some(Kind::Plan)), permission, "approving a plan lets the helper write: it is a permission, and the Manager may not allow it");
    assert_eq!(
        clause(Some(Kind::SignIn)),
        "pane 7 (codex) needs the user to sign in: \"Allow git push?\". Tell the user; you cannot sign in for them."
    );
    assert_eq!(
        clause(None),
        "pane 7 (codex) is waiting for the person: \"Allow git push?\". A plain question you may answer (cursio answer 7); a permission only the user can allow, though you may refuse it with a reason; if you cannot tell which it is, tell the user."
    );
}

#[test]
fn no_wait_is_told_with_the_one_closing_that_said_tell_the_user_for_every_wait() {
    for kind in KINDS {
        let said = clause(kind);
        assert!(!said.contains("Do not answer it yourself"), "{kind:?}: {said}");
        assert!(said.starts_with("pane 7 (codex) "), "{kind:?} names the pane first: {said}");
        assert!(said.contains("\"Allow git push?\""), "{kind:?} says what is asked: {said}");
    }
}

#[test]
fn a_question_may_be_answered_a_permission_may_be_refused_and_nothing_tells_the_manager_to_allow() {
    let question = clause(Some(Kind::Question));
    assert!(question.contains("You may answer it: cursio answer 7"), "{question}");
    assert!(!question.contains("Never allow"), "a question has nothing to allow: {question}");
    for kind in [Kind::Permission, Kind::Plan] {
        let said = clause(Some(kind));
        assert!(said.contains("Only the user can allow it, on the Board or in pane 7"), "{kind:?}: {said}");
        assert!(said.contains("You may refuse it: cursio answer 7 NUMBER") && said.contains("cursio send 7 --when idle \"REASON\""), "{kind:?}: {said}");
        assert!(said.ends_with("Never allow it yourself."), "{kind:?}: {said}");
        assert!(!said.contains("You may answer it"), "a permission is not answered for the user: {said}");
    }
    let sign_in = clause(Some(Kind::SignIn));
    assert!(sign_in.contains("you cannot sign in for them") && !sign_in.contains("cursio answer"), "{sign_in}");
    // A wait of which the kind is not known says all of it, short, so that a Manager that is told no more is not told to leave a question.
    let unknown = clause(None);
    assert!(unknown.contains("you may answer") && unknown.contains("only the user can allow") && unknown.contains("refuse it with a reason"), "{unknown}");
    // No wording of any kind hands the Manager an allowing key.
    for kind in KINDS {
        let said = clause(kind).to_lowercase();
        assert!(!said.contains("you may allow") && !said.contains("allow it with") && !said.contains("press yes"), "{kind:?}: {said}");
    }
}

#[test]
fn a_report_says_what_it_waits_for_and_a_report_with_no_kind_says_all_of_it() {
    for kind in KINDS {
        let report = format_single_child_report(&waiting(kind), 0);
        assert_eq!(report, format!("[cursio] {}", clause(kind)), "{kind:?}");
    }
    // The clause that a report carries as it stands (`said`) is not worded again.
    let said = ChildReport { said: Some("two Worktrees changed src/lib.rs".into()), ..waiting(Some(Kind::Question)) };
    assert_eq!(format_single_child_report(&said, 0), "[cursio] two Worktrees changed src/lib.rs");
}

#[test]
fn a_wake_that_carries_no_report_is_worded_as_a_wait_of_which_the_kind_is_not_known() {
    let wake = wire::SubagentWake {
        background: 0,
        parent_pane: 1,
        child_pane: 7,
        child_name: Some("codex".into()),
        state: AgentState::Waiting,
        message: None,
        ask: Some("Allow git push?".into()),
        report: None,
        waited: false,
    };
    assert_eq!(format_wake_fallback(&wake), format!("[cursio] {}", clause(None)));
    // And a wake that does carry its report says that, whole.
    let told = wire::SubagentWake { report: Some(format!("[cursio] {}", clause(Some(Kind::Question)))), ..wake };
    assert_eq!(format_wake_fallback(&told), format!("[cursio] {}", clause(Some(Kind::Question))));
}

#[test]
fn every_sentence_the_server_writes_of_a_wait_is_one_a_saved_session_knows_and_a_persons_words_are_not() {
    let known = crate::acp::is_subagent_wake_prompt;
    for kind in KINDS {
        for dropped in [0, 1, 3] {
            let single = format_single_child_report(&waiting(kind), dropped);
            assert!(known(&single), "{kind:?}, {dropped} dropped: {single}");
            // Told with another report, in either order, as the merge of the box of reports says it.
            for reports in [[waiting(kind), done()], [done(), waiting(kind)]] {
                let merged = format_merged_child_reports(&reports, dropped);
                assert!(known(&merged), "{kind:?}, {dropped} dropped: {merged}");
            }
        }
    }
    // A wake that carries no report is worded by the fallback, and that is a report too.
    let wake = wire::SubagentWake {
        background: 0,
        parent_pane: 1,
        child_pane: 7,
        child_name: Some("codex".into()),
        state: AgentState::Waiting,
        message: Some("Allow git push?".into()),
        ask: None,
        report: None,
        waited: false,
    };
    assert!(known(&format_wake_fallback(&wake)));
    // What a person writes is drawn: a line that begins as a report and does not end as one, a report without its mark, or a sentence that
    // only has a closing of ours in it.
    for person in [
        "[cursio] pane 7 (codex) asks: please tell me which database",
        "[cursio] pane 7 (codex) needs permission to push, can you check it",
        "pane 7 (codex) asks: \"Allow git push?\". You may answer it: cursio answer 7 lists its options and cursio answer 7 NUMBER picks one. If you cannot answer it, tell the user.",
        "[cursio] why is pane 7 waiting? Never allow it yourself.",
    ] {
        assert!(!known(person), "{person}");
    }
}

#[test]
fn a_refusal_opens_the_line_of_why_for_that_agent_and_that_status_for_a_minute_and_the_line_closes_it() {
    let now = Instant::now();
    let mut refusals = wait_kind::Refusals::default();
    assert_eq!(refusals.open_for(5, 1, now), None, "nothing was refused");
    refusals.note(5, 1, 40, now);
    assert_eq!(refusals.open_for(5, 1, now), Some(40));
    assert_eq!(refusals.open_for(5, 2, now), None, "another agent's line does not follow this agent's refusal");
    assert_eq!(refusals.open_for(6, 1, now), None, "another pane");
    let nearly = now + wait_kind::REASON_WITHIN - Duration::from_secs(1);
    assert_eq!(refusals.open_for(5, 1, nearly), Some(40));
    assert_eq!(refusals.open_for(5, 1, now + wait_kind::REASON_WITHIN), None, "a minute later it is over");
    refusals.used(5);
    assert_eq!(refusals.open_for(5, 1, now), None, "the line is let through once");
    // A refusal of the same pane again opens it again, for the status of that one; another agent's refusal takes the place of it.
    refusals.note(5, 1, 41, now);
    assert_eq!(refusals.open_for(5, 1, now), Some(41));
    refusals.note(5, 2, 42, now);
    assert_eq!(refusals.open_for(5, 1, now), None);
    assert_eq!(refusals.open_for(5, 2, now), Some(42));
}

#[test]
fn a_reason_is_words_on_one_line_and_neither_a_key_nor_a_message() {
    for good in ["No: the migration must not run in production.", "  Not now, the tests are red.  ", "Too risky", "Nein, ändere das bitte nicht"] {
        assert!(wait_kind::is_a_reason(good), "{good:?}");
    }
    // At the longest it is cut at 300 letters, counted as letters and not as bytes.
    let longest = format!("{}ww", "w ".repeat(149));
    assert_eq!(longest.chars().count(), wait_kind::REASON_MOST);
    assert!(wait_kind::is_a_reason(&longest));
    assert!(!wait_kind::is_a_reason(&"w ".repeat(151)), "301 letters");
    assert!(wait_kind::is_a_reason(&"ä ".repeat(150)), "299 letters, and more bytes than the cut");
    for bad in ["", "   ", "y", "yes", "1", "no", "Enter", "two lines\nof words", "a key \x1b[B in it", "with\ttab inside", "cr\rhere now"] {
        assert!(!wait_kind::is_a_reason(bad), "{bad:?}");
    }
}
