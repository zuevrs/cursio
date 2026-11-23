//! omp 19 opens the NEWEST file of a conversation that went on in another file, and says so on its error output; a Thread that asked for the older
//! file is in the same conversation, under the id of the newer one, and shows no word of it (his A1061c, 2026-11-22: a Thread resumed `OLD`, omp
//! answered from `NEW`, and the Thread said "omp no longer has the earlier messages" on a conversation that was whole). What stays a failure is omp's
//! own `Error: Session "ID" not found`, and an answer that omp did not explain. omp's program is not run: the stand-in of `omp_standin.rs` plays the
//! four wordings of its line, and the notice that it saves to a new file (`omp_redirect.rs` of the parent says the words).

use super::omp_standin::*;
use super::*;

const OLD: &str = "0195a000-0000-7000-8000-00000000a1d0";
const NEW: &str = "0195a000-0000-7000-8000-00000000ba5e";
/// A session of another conversation, which omp answers with when it begins one of its own.
const BEGUN: &str = "0195a000-0000-7000-8000-00000000beef";

const ROWS_OLD: [(&str, &str); 2] = [("user", "first question"), ("assistant", "first answer")];
const ROWS_NEW: [(&str, &str); 4] = [("user", "first question"), ("assistant", "first answer"), ("user", "second question"), ("assistant", "second answer")];

/// The conversation as omp 19 keeps it after it went on in a second file.
fn chain(folder: &Path) -> Vec<OmpSession> {
    vec![OmpSession::new(OLD, folder, &ROWS_OLD), OmpSession::new(NEW, folder, &ROWS_NEW).continuing(OLD)]
}

fn is_up_in(told: &[chat::Event], session: &str, rows: usize) -> bool {
    told.iter().any(|event| matches!(event, chat::Event::Hello { ready: true, session: known, .. } if known.as_deref() == Some(session)))
        && told.iter().any(|event| matches!(event, chat::Event::Resumed { loaded: true, told: n } if *n == rows as u64))
}

fn has_ended(told: &[chat::Event]) -> bool {
    told.iter().any(|event| matches!(event, chat::Event::Over))
}

/// Whether a note of the Thread names a file or says that omp went on in another: nothing of that is for a person.
fn names_the_file(notes: &[String]) -> bool {
    notes.iter().any(|note| {
        ["resuming", "saves to", ".jsonl", "went on in", "~/.omp", "another omp process", "mixing its entries"].iter().any(|word| note.contains(word))
    })
}

#[test]
fn a_resume_that_omp_answers_from_the_newest_file_of_the_conversation_is_the_same_thread_in_that_file_in_each_of_the_four_wordings() {
    for wording in Redirect::ALL {
        let folder = work_folder(&format!("omp-redirect-resume-{wording:?}"));
        let mut wired = Wired::start_with(omp_rpc_options(&folder, Some(OLD)), chain(&folder), |omp| omp.wording = wording);
        let told = wired.heard();
        assert!(failure_notes(&told).is_empty(), "{wording:?}: the conversation is whole, and the Thread says it is not: {told:?}");
        assert!(!names_the_file(&every_note(&told)), "{wording:?}: nothing is said of the file omp went on in: {told:?}");
        assert!(is_up_in(&told, NEW, 4), "{wording:?}: the Thread is up under the id of the file omp opened, with all four rows: {told:?}");
        assert!(!has_ended(&told), "{wording:?}: the Thread did not end: {told:?}");
        assert_eq!(wired.omp.now_in().id, NEW, "{wording:?}");
        assert!(!wired.omp.types().iter().any(|kind| kind == "new_session" || kind == "switch_session"), "{wording:?}: omp is not sent anywhere: {:?}", wired.omp.types());
    }
}

#[test]
fn a_conversation_that_went_on_twice_is_opened_at_its_newest_file() {
    let folder = work_folder("omp-redirect-twice");
    let mut kept = chain(&folder);
    let rows: Vec<(&'static str, &str)> = ROWS_NEW.iter().copied().chain([("user", "third question"), ("assistant", "third answer")]).collect();
    kept.push(OmpSession::new(BEGUN, &folder, &rows).continuing(NEW));
    let mut wired = Wired::start(omp_rpc_options(&folder, Some(OLD)), kept);
    let told = wired.heard();
    assert!(failure_notes(&told).is_empty() && is_up_in(&told, BEGUN, 6), "the third file is the conversation's end: {told:?}");
}

/// An omp Thread that is asked to go back to `session`, with the load not answered yet.
fn omp_resuming(session: &str) -> Talk {
    let mut talk = Talk::new(Options { omp_rpc: true, resume: Some(session.into()), ..chatty() });
    up_with(&mut talk, omp_capabilities());
    talk
}

fn answers_with(talk: &mut Talk, session: &str) {
    let mut result = omp_session("anthropic/claude-sonnet-4-5", "auto", &["low", "high"], "default");
    result["sessionId"] = json!(session);
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": result}));
}

fn said_it_went_to(talk: &mut Talk, wording: Redirect, session: &str) {
    let folder = Path::new("/work/app");
    let (old, new) = (OmpSession::new(OLD, folder, &[]), OmpSession::new(session, folder, &[]));
    talk.ev(Ev::Log(wording.line(&old, &new)));
}

#[test]
fn an_answer_that_omp_did_not_explain_or_explained_with_another_file_is_still_a_session_that_is_missing() {
    let said = [format!("no session: omp does not have the session {OLD}")];
    // Nothing was said: omp began a session of its own, and the Thread is not the old one (the real check of 2026-10-29, C14).
    let mut silent = omp_resuming(OLD);
    answers_with(&mut silent, NEW);
    assert_eq!(failure_notes(&silent.heard()), said, "an answer with no word before it");
    // It said it went to one file and answered with another.
    let mut other = omp_resuming(OLD);
    said_it_went_to(&mut other, Redirect::WentOn, NEW);
    answers_with(&mut other, BEGUN);
    assert_eq!(failure_notes(&other.heard()), said, "the id that was named is not the one that came");
    // It said it went to the file that it answered with: the same conversation.
    let mut same = omp_resuming(OLD);
    said_it_went_to(&mut same, Redirect::WentOn, NEW);
    answers_with(&mut same, NEW);
    let told = same.heard();
    assert!(failure_notes(&told).is_empty() && is_up_in(&told, NEW, 0), "{told:?}");
}

#[test]
fn a_line_that_says_a_session_was_not_found_is_not_a_line_about_a_file_it_went_on_in() {
    let mut talk = omp_resuming(OLD);
    talk.ev(Ev::Log(not_found_line(NEW)));
    answers_with(&mut talk, NEW);
    assert_eq!(failure_notes(&talk.heard()), [format!("no session: omp does not have the session {OLD}")], "omp's own refusal is a refusal, whatever it names");
}

#[test]
fn what_a_failure_shows_under_its_words_leaves_omps_line_about_the_file_out() {
    let mut talk = omp_resuming(OLD);
    said_it_went_to(&mut talk, Redirect::Many, NEW);
    talk.ev(Ev::Log("Error: the model's key was refused".to_string()));
    answers_with(&mut talk, BEGUN);
    let told = talk.heard();
    let lines = every_note(&told);
    assert!(lines.iter().any(|line| line.contains("the model's key was refused")), "what went wrong is under the words: {lines:?}");
    assert!(!names_the_file(&lines), "and omp's good news about the file is not: {lines:?}");
}

#[test]
fn the_notice_that_omp_saves_to_another_file_is_no_row_of_the_thread_and_the_thread_goes_on() {
    for reason in ["open-elsewhere", "replaced", "contested"] {
        let folder = work_folder(&format!("omp-redirect-notice-{reason}"));
        let mut wired = Wired::start(omp_rpc_options(&folder, Some(OLD)), vec![OmpSession::new(OLD, &folder, &ROWS_OLD)]);
        let before = wired.heard();
        assert!(is_up_in(&before, OLD, 2), "{reason}: {before:?}");
        wired.omp_saves_elsewhere(reason, NEW);
        let told = wired.heard();
        assert!(every_note(&told).is_empty(), "{reason}: no row at all, with no file name, no id and nothing to hide: {told:?}");
        assert!(!has_ended(&told), "{reason}: the Thread goes on: {told:?}");
        assert_eq!(wired.omp.now_in().id, NEW, "{reason}: omp is in the new file");
    }
}

#[test]
fn omps_failure_to_write_is_still_told_in_red() {
    let folder = work_folder("omp-redirect-failure-stays");
    let mut wired = Wired::start(omp_rpc_options(&folder, Some(OLD)), vec![OmpSession::new(OLD, &folder, &ROWS_OLD)]);
    wired.heard();
    let words = "Session persistence failed: disk full. Writes are retried; unsaved entries stay in memory until the store accepts them again.";
    wired.omp_says(&json!({"type": "notice", "level": "error", "message": words, "source": "session-persistence"}).to_string());
    assert_eq!(failure_notes(&wired.heard()), [words], "a failure to write is what a person has to know");
    // And a warning of the same source that is not one of the three redirects is a note like any other.
    wired.omp_says(&json!({"type": "notice", "level": "warning", "message": "Session is large; compaction is advised.", "source": "session-persistence"}).to_string());
    assert_eq!(every_note(&wired.heard()), ["Session is large; compaction is advised."]);
}

#[test]
fn a_thread_that_comes_back_to_the_session_omp_saved_on_from_is_up_in_the_new_file_and_makes_no_third() {
    let folder = work_folder("omp-redirect-round-trip");
    // The Thread went back to `OLD` while another process held it: omp saved on in a new file at its first write, and the Thread did not say a word.
    let mut first = Wired::start(omp_rpc_options(&folder, Some(OLD)), vec![OmpSession::new(OLD, &folder, &ROWS_OLD)]);
    first.heard();
    first.omp_saves_elsewhere("open-elsewhere", NEW);
    assert!(every_note(&first.heard()).is_empty());
    let kept = first.omp.kept.clone();
    assert_eq!(kept.len(), 2, "the conversation is in two files now");
    let before = names_in(&folder);
    // The pane goes to its Terminal and back, and the Thread asks for the id that it had: omp opens the newest file, and the Thread is up with the same rows.
    let mut back = Wired::start(omp_rpc_options(&folder, Some(OLD)), kept.clone());
    let told = back.heard();
    assert!(failure_notes(&told).is_empty() && !names_the_file(&every_note(&told)), "{told:?}");
    assert!(is_up_in(&told, NEW, 2), "ready, in the file that omp saved on in, with the rows of the conversation: {told:?}");
    assert_eq!(back.omp.kept.len(), 2, "no second continuation");
    assert_eq!(names_in(&folder), before, "and nothing is left in the folder");
    // The id that the Thread has now is the new file's: asked for again, it is no redirect at all.
    let mut again = Wired::start(omp_rpc_options(&folder, Some(NEW)), kept);
    let told = again.heard();
    assert!(failure_notes(&told).is_empty() && is_up_in(&told, NEW, 2), "{told:?}");
}
