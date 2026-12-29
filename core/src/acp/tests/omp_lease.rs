//! omp keeps a lease on every session that a program has open, and omp 18.14.1 answers who holds which (`get_session_lease`). It does NOT refuse a
//! `switch_session` into a session that another omp holds: it writes a copy of it under a new name and goes on there, so a Thread that meant to go on
//! with the old talk was in a copy of it and nothing said so. The bridge asks first, and the engine waits for the holder as the start of a Thread
//! waits for one (`session_failed`). The frames of the lease were made by the stand-in from the text of omp 18.16.0's own program (read with
//! `strings`, not run): no recorded wire holds one. A Thread that is started in a session by omp's own flag cannot ask first (no omp is there to ask
//! yet): what it is told when omp answers with another session is `resume_began_another`.

#[cfg(unix)]
use super::omp_standin::*;
#[cfg(unix)]
use super::*;
#[cfg(unix)]
use crate::acp::omp_rpc::{OmpRpcBridge, SESSION_HELD};

#[cfg(unix)]
const THEIRS: &str = "019a4c2e-7a31-7d11-8f41-5d2c0e8b1a77";

#[cfg(unix)]
fn kept_by_omp(folder: &Path) -> Vec<OmpSession> {
    vec![OmpSession::new(THEIRS, folder, &[("user", "an old talk"), ("assistant", "an old answer")])]
}

#[cfg(unix)]
fn thread_up(folder: &Path, setup: impl FnOnce(&mut FakeOmp)) -> Wired {
    let mut wired = Wired::start_with(omp_rpc_options(folder, None), kept_by_omp(folder), setup);
    let told = wired.heard();
    assert!(failure_notes(&told).is_empty(), "a Thread that is up: {told:?}");
    wired
}

/// How many times omp was asked who holds what.
#[cfg(unix)]
fn asked(wired: &Wired) -> usize {
    wired.omp.types().iter().filter(|kind| *kind == "get_session_lease").count()
}

#[cfg(unix)]
fn waiting_notes(told: &[chat::Event]) -> usize {
    every_note(told).iter().filter(|text| text.contains("waiting for the program that has this session open")).count()
}

/// One more moment goes by, and the engine asks again for what waits.
#[cfg(unix)]
fn a_moment_later(wired: &mut Wired) {
    wired.talk.later(HELD_RETRY_AFTER);
    wired.talk.ev(Ev::Tick);
    wired.run();
}

#[cfg(unix)]
#[test]
fn a_session_omp_says_it_holds_is_waited_for_before_the_start() {
    let folder = work_folder("omp-lease-held");
    let file = kept_by_omp(&folder)[0].file.clone();
    let mut wired = thread_up(&folder, |omp| omp.holds(THEIRS, 2));
    wired.talk.says(chat::Input::OpenSession { session: file.clone() });
    wired.run();
    let told = wired.heard();
    // omp was asked who holds the session, and was not asked to go there: the copy that it makes of a held session is not what was meant.
    assert_eq!(asked(&wired), 1, "{:?}", wired.omp.types());
    assert!(wired.omp.switched_to().is_empty(), "{:?}", wired.omp.types());
    assert_eq!(waiting_notes(&told), 1, "the Thread says once that it waits: {told:?}");
    assert!(failure_notes(&told).is_empty(), "waiting is no failure: {told:?}");
    assert!(!tells_a_session(&told), "the Thread is as it was: {told:?}");
    // Asked again after a moment, the holder is there still.
    a_moment_later(&mut wired);
    assert_eq!((asked(&wired), wired.omp.switched_to().len()), (2, 0), "{:?}", wired.omp.types());
    // And when it lets go, the session is gone to and the Thread is told it.
    a_moment_later(&mut wired);
    assert_eq!(asked(&wired), 3, "{:?}", wired.omp.types());
    assert_eq!(wired.omp.switched_to(), [file], "{:?}", wired.omp.types());
    let told = wired.heard();
    assert!(tells_a_session(&told) && failure_notes(&told).is_empty(), "{told:?}");
    assert_eq!(waiting_notes(&told), 0, "it was said once and not at every try: {told:?}");
}

#[cfg(unix)]
#[test]
fn a_session_that_stays_held_is_given_up_in_words_and_the_thread_stays_as_it_was() {
    let folder = work_folder("omp-lease-given-up");
    let file = kept_by_omp(&folder)[0].file.clone();
    let mut wired = thread_up(&folder, |omp| omp.holds(THEIRS, 99));
    wired.talk.says(chat::Input::OpenSession { session: file });
    wired.run();
    for _ in 0..HELD_RETRIES {
        a_moment_later(&mut wired);
    }
    let told = wired.heard();
    assert_eq!(asked(&wired), HELD_RETRIES as usize + 1, "{:?}", wired.omp.types());
    assert!(wired.omp.switched_to().is_empty(), "omp was never asked to make the copy: {:?}", wired.omp.types());
    assert_eq!(waiting_notes(&told), 1, "it was said once that it waits: {told:?}");
    assert_eq!(failure_notes(&told), [format!("Could not open that session: {SESSION_HELD}")], "{told:?}");
    assert!(!tells_a_session(&told), "what omp read of the session it did not open is not the Thread's: {told:?}");
    // What a window that came now would be given is the Thread that was left, in the session it was in.
    wired.talk.says(chat::Input::Resend);
    let again = wired.heard();
    assert!(again.iter().any(|event| matches!(event, chat::Event::Hello { session, .. } if session.as_deref() == Some("fresh-0"))), "{again:?}");
}

#[cfg(unix)]
#[test]
fn a_session_nobody_holds_is_gone_to_after_one_question_and_an_omp_that_does_not_know_it_is_gone_into_as_before() {
    for (name, no_lease) in [("omp-lease-free", false), ("omp-lease-old-omp", true)] {
        let folder = work_folder(name);
        let file = kept_by_omp(&folder)[0].file.clone();
        let mut wired = thread_up(&folder, |omp| omp.no_lease = no_lease);
        wired.talk.says(chat::Input::OpenSession { session: file.clone() });
        wired.run();
        let told = wired.heard();
        assert_eq!(wired.omp.switched_to(), [file], "{name}: {:?}", wired.omp.types());
        assert_eq!(asked(&wired), 1, "{name}");
        assert!(failure_notes(&told).is_empty() && waiting_notes(&told) == 0, "{name}: {told:?}");
        assert!(tells_a_session(&told), "{name}: {told:?}");
    }
}

#[cfg(unix)]
fn kinds(lines: &[String]) -> Vec<String> {
    lines.iter().filter_map(|line| serde_json::from_str::<Value>(line).ok()).filter_map(|value| value["type"].as_str().map(str::to_string)).collect()
}

#[cfg(unix)]
fn lease_answer(question: &Value, held: &[&str]) -> String {
    json!({"id": question, "type": "response", "command": "get_session_lease", "success": true, "data": {"held": held, "unknown": []}}).to_string()
}

#[cfg(unix)]
#[test]
fn the_bridge_switches_only_when_the_answer_says_nobody_holds_it_and_never_asks_about_the_session_omp_is_in() {
    let file = format!("/h/.omp/agent/sessions/--w--/2026-11-02T10-00-00-000Z_{THEIRS}.jsonl");
    let load = |id: u64| json!({"jsonrpc": "2.0", "id": id, "method": "session/load", "params": {"sessionId": file, "cwd": "/w", "mcpServers": []}}).to_string();
    // Another session: omp is asked about its id, and nothing else yet.
    let mut bridge = OmpRpcBridge::new();
    let (to_omp, told) = bridge.from_engine(&load(7));
    assert_eq!(kinds(&to_omp), ["get_session_lease"]);
    assert!(told.is_empty(), "{told:?}");
    let lease: Value = serde_json::from_str(&to_omp[0]).unwrap();
    assert_eq!(lease["sessionIds"], json!([THEIRS]));
    // Nobody holds it: the switch, then its messages and its state.
    let (to_omp, told) = bridge.from_rpc(&lease_answer(&lease["id"], &[]));
    assert_eq!(kinds(&to_omp), ["switch_session", "get_messages", "get_state"]);
    assert!(told.is_empty(), "{told:?}");
    // Held: the engine is answered in the words that make it wait, and omp is told nothing more.
    let mut bridge = OmpRpcBridge::new();
    let (to_omp, _) = bridge.from_engine(&load(8));
    let lease: Value = serde_json::from_str(&to_omp[0]).unwrap();
    let (to_omp, told) = bridge.from_rpc(&lease_answer(&lease["id"], &[THEIRS]));
    assert!(to_omp.is_empty(), "{to_omp:?}");
    match told.as_slice() {
        [Message::Response { id, result: Err(failure) }] => assert_eq!((id, failure.message.as_str()), (&json!(8), SESSION_HELD)),
        other => panic!("the engine is answered once: {other:?}"),
    }
    // The answer of an older question that nobody waits for any more starts nothing.
    let (to_omp, told) = bridge.from_rpc(&lease_answer(&lease["id"], &[]));
    assert!(to_omp.is_empty() && told.is_empty(), "{to_omp:?} {told:?}");
    // omp that is in the session already is not asked about it.
    let mut bridge = OmpRpcBridge::new();
    bridge.from_rpc(&json!({"id": "rpc_1", "type": "response", "command": "get_state", "success": true, "data": {"sessionId": THEIRS}}).to_string());
    let (to_omp, _) = bridge.from_engine(&load(9));
    assert!(!kinds(&to_omp).iter().any(|kind| kind == "get_session_lease"), "{to_omp:?}");
}

#[cfg(unix)]
#[test]
fn a_name_with_no_id_in_it_is_switched_to_at_once_as_it_was_before() {
    // A file that is not named `<time>_<id>.jsonl` has no id to be asked about: nothing is known of its session, and omp is not asked.
    let mut bridge = OmpRpcBridge::new();
    let line = json!({"jsonrpc": "2.0", "id": 3, "method": "session/load", "params": {"sessionId": "/h/.omp/agent/sessions/--w--/old.jsonl", "cwd": "/w", "mcpServers": []}}).to_string();
    let (to_omp, _) = bridge.from_engine(&line);
    assert_eq!(kinds(&to_omp), ["switch_session", "get_messages", "get_state"]);
}
