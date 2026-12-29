//! What a Thread says when omp does not open the session it was asked for (`fix172` t2, his A544d). Three ways it goes wrong, measured on omp
//! 18.14.0 (the real checks of 2026-11-02, C53), each played by the stand-in of `omp_standin.rs`:
//! - a session that omp does not have: `omp --mode rpc --resume <id>` ends in 0.1 s with code 1 and `Error: Session "<id>" not found. Run
//!   `omp --resume` ...` on its error output. The Thread says in plain words that omp does not have the session, keeps the ways out of a Thread
//!   that did not open, shows no raw line of omp, and no other program is begun for it (`omp acp` would not have the session either);
//! - a session of ANOTHER folder, asked for in a Thread that is up (omp's `/resume` window): omp answers `success` with `cancelled`, and leaves a
//!   lock file in the folder it runs in. The Thread says that omp cannot open it here and where it can be opened, and omp is not asked;
//! - a switch that omp cancels for a reason of its own: the Thread stays as it was, and says so in words, not in the name of the command.

use super::omp_standin::*;
use super::*;

const MISSING: &str = "019a0000-0000-7000-8000-000000000000";
const OTHER: &str = "019a4c2e-7a31-7d11-8f41-5d2c0e8b1a77";

fn kept_by_omp(folder: &Path) -> Vec<OmpSession> {
    vec![OmpSession::new(OTHER, folder, &[("user", "an old talk"), ("assistant", "an old answer")])]
}

#[test]
fn a_session_that_omp_does_not_have_is_said_in_plain_words_and_the_folder_is_left_as_it_was() {
    let folder = work_folder("omp-missing-words");
    let before = names_in(&folder);
    let mut wired = Wired::start(omp_rpc_options(&folder, Some(MISSING)), kept_by_omp(&folder));
    let told = wired.heard();
    assert_eq!(failure_notes(&told), [format!("no session: omp does not have the session {MISSING}")], "one failure, in the words of a session that is not there: {told:?}");
    let every = every_note(&told);
    assert!(
        !every.iter().any(|text| text.contains("Error:") || text.contains("os error") || text.contains("omp --resume")),
        "omp's own line is not the Thread's words: {every:?}"
    );
    assert_eq!(names_in(&folder), before, "a session that is not there leaves nothing in the person's folder: {:?}", wired.omp.types());
    // The Thread has ended and omp's own line is not kept to be shown under the words (`gone`): the next test asks the engine before it ends.
    assert!(!wired.talk.engine.omp_lacks_session(), "what omp printed is not left to be shown again");
}

#[test]
fn the_engine_knows_from_omps_own_line_and_before_it_is_gone_that_the_session_is_not_there() {
    let line = not_found_line(MISSING);
    let mut asked = Talk::new(Options { omp_rpc: true, resume: Some(MISSING.into()), ..chatty() });
    asked.ev(Ev::Start);
    assert!(!asked.engine.omp_lacks_session(), "nothing was said yet");
    asked.ev(Ev::Log(line.clone()));
    assert!(asked.engine.omp_lacks_session(), "the program that runs the agent asks this before it begins another program for it");
    // A Thread that was not asked for a session, and one that does not go through omp's own protocol, are told no such thing.
    let mut fresh = Talk::new(Options { omp_rpc: true, ..chatty() });
    fresh.ev(Ev::Start);
    fresh.ev(Ev::Log(line.clone()));
    assert!(!fresh.engine.omp_lacks_session());
    let mut acp = Talk::new(Options { omp_rpc: false, resume: Some(MISSING.into()), ..chatty() });
    acp.ev(Ev::Start);
    acp.ev(Ev::Log(line));
    assert!(!acp.engine.omp_lacks_session());
}

#[test]
fn another_line_of_omp_is_not_taken_for_a_session_that_is_missing() {
    let mut talk = Talk::new(Options { omp_rpc: true, resume: Some(MISSING.into()), ..chatty() });
    talk.ev(Ev::Start);
    for line in ["Error: Model \"x\" not found.", "Session loaded", "warning: 3 sessions found", "Error: cannot read the file"] {
        talk.ev(Ev::Log(line.to_string()));
    }
    assert!(!talk.engine.omp_lacks_session(), "only a line that says a session was not found counts");
}

fn thread_up(folder: &Path, kept: Vec<OmpSession>) -> Wired {
    let mut wired = Wired::start(omp_rpc_options(folder, None), kept);
    let told = wired.heard();
    assert!(failure_notes(&told).is_empty(), "a Thread that is up: {told:?}");
    wired
}

#[cfg(unix)]
#[test]
fn a_session_of_another_folder_is_refused_in_words_before_omp_is_asked_and_no_lock_file_is_left() {
    let here = work_folder("omp-other-folder-here");
    let there = work_folder("omp-other-folder-there");
    let theirs = OmpSession::new(OTHER, &there, &[("user", "a talk of the other folder")]);
    let file = theirs.file.clone();
    let mut wired = thread_up(&here, vec![theirs]);
    let before = names_in(&here);
    wired.talk.says(chat::Input::OpenSession { session: file });
    wired.run();
    let told = wired.heard();
    assert_eq!(
        failure_notes(&told),
        ["Could not open that session: omp cannot open a session of another folder in this Thread; New tab opens it where it was made"],
        "{told:?}"
    );
    assert!(!wired.omp.types().iter().any(|kind| kind == "switch_session"), "omp is not asked: {:?}", wired.omp.types());
    assert_eq!(names_in(&here), before, "omp leaves a lock file in the folder it runs in when it is asked: nothing is left");
    assert!(!tells_a_session(&told), "the Thread is as it was: {told:?}");
}

#[test]
fn a_session_of_this_folder_that_is_asked_for_by_its_id_is_refused_in_words_and_omp_is_not_given_the_id_as_a_path() {
    let folder = work_folder("omp-id-in-a-thread-that-is-up");
    let mut wired = thread_up(&folder, kept_by_omp(&folder));
    let before = names_in(&folder);
    wired.talk.says(chat::Input::OpenSession { session: OTHER.into() });
    wired.run();
    let told = wired.heard();
    assert_eq!(
        failure_notes(&told),
        ["Could not open that session: omp opens a session in this Thread by its file, not by its id; New tab opens it by its id"],
        "{told:?}"
    );
    assert!(wired.omp.switched_to().is_empty(), "omp takes a path that is not absolute for a file under the working folder: {:?}", wired.omp.switched_to());
    assert_eq!(names_in(&folder), before, "no file and no lock file are made in the person's folder");
    assert!(!tells_a_session(&told), "{told:?}");
}

#[cfg(windows)]
#[test]
fn a_session_of_this_folder_under_another_case_of_its_name_is_not_taken_for_one_of_another_folder() {
    // Windows has one folder under every case of its name: a terminal that was typed `c:\work\app` made the folder of sessions that the list takes for the one of
    // `C:\Work\App` (`vendors::after_name`), so the open that follows the list must not call it another folder.
    let folder = work_folder("omp-case-of-the-folder");
    let real = folder.display().to_string();
    let typed = real.to_lowercase();
    assert_ne!(typed, real, "the drive letter has a case");
    let file = format!(r"{real}\sessions\{}\2026-10-27T10-00-00-000Z_abcd1234.jsonl", crate::vendors::omp::project_folder(Path::new(&typed)));
    let line = serde_json::json!({"jsonrpc": "2.0", "id": 7, "method": "session/load", "params": {"sessionId": file, "cwd": real, "mcpServers": []}}).to_string();
    let (to_rpc, to_engine) = crate::acp::omp_rpc::OmpRpcBridge::new().from_engine(&line);
    assert!(to_engine.is_empty(), "no refusal: {to_engine:?}");
    assert!(to_rpc.iter().any(|sent| sent.contains("get_session_lease")), "omp is asked who holds the session: {to_rpc:?}");
}

#[cfg(unix)]
#[test]
fn a_switch_that_omp_cancels_leaves_the_thread_as_it_was_and_says_so_in_words() {
    let folder = work_folder("omp-cancelled-switch");
    let same = OmpSession::new(OTHER, &folder, &[("user", "an old talk"), ("assistant", "an old answer")]);
    let file = same.file.clone();
    let mut wired = thread_up(&folder, vec![same]);
    wired.omp.cancels = true;
    wired.talk.says(chat::Input::OpenSession { session: file });
    wired.run();
    let told = wired.heard();
    assert_eq!(failure_notes(&told), ["Could not open that session: omp cancelled the switch to that session"], "the words, not the name of the command: {told:?}");
    assert!(!tells_a_session(&told), "what omp read of the session it did not open is not the Thread's: {told:?}");
    // What a window that came now would be given is the Thread that was left, in the session it was in.
    wired.talk.says(chat::Input::Resend);
    let again = wired.heard();
    assert!(
        again.iter().any(|event| matches!(event, chat::Event::Hello { session, .. } if session.as_deref() == Some("fresh-0"))),
        "the session that it was in: {again:?}"
    );
    let rows: Vec<&chat::Event> = again.iter().filter(|event| matches!(event, chat::Event::User { .. } | chat::Event::Said { .. })).collect();
    assert!(rows.is_empty(), "no row of the session that was not opened: {again:?}");
}

#[cfg(unix)]
#[test]
fn a_switch_that_omp_answers_with_no_reason_is_said_in_words_too() {
    // omp refuses and gives no reason (an empty `error`): the command's name is not what a person is told.
    let mut bridge = crate::acp::omp_rpc::OmpRpcBridge::new();
    let load = json!({"jsonrpc": "2.0", "id": 7, "method": "session/load", "params": {"sessionId": "/home/p/.omp/agent/sessions/--work-project--/2026-11-02T10-00-00-000Z_beef.jsonl", "cwd": "/work/project", "mcpServers": []}}).to_string();
    let (to_omp, _) = bridge.from_engine(&load);
    // Mended to the new fact (A3): the name of the file carries an id, so omp is asked who holds that session first (`get_session_lease`) and the switch is made
    // when the answer says that nobody does.
    assert!(!to_omp.iter().any(|line| line.contains("switch_session")), "the switch waits for the lease: {to_omp:?}");
    let lease = to_omp.iter().filter_map(|line| serde_json::from_str::<Value>(line).ok()).find(|frame| frame["type"] == "get_session_lease").map(|frame| frame["id"].clone()).expect("the lease is asked for");
    let free = json!({"id": lease, "type": "response", "command": "get_session_lease", "success": true, "data": {"held": [], "unknown": []}}).to_string();
    let (to_omp, _) = bridge.from_rpc(&free);
    assert!(to_omp.iter().any(|line| line.contains("switch_session")), "a file of this folder is switched to: {to_omp:?}");
    let id = to_omp.iter().filter_map(|line| serde_json::from_str::<Value>(line).ok()).find(|frame| frame["type"] == "switch_session").map(|frame| frame["id"].clone()).expect("the switch has an id");
    let failed = json!({"id": id, "type": "response", "command": "switch_session", "success": false}).to_string();
    let (_, told) = bridge.from_rpc(&failed);
    let said: Vec<String> = told
        .iter()
        .filter_map(|message| match message {
            Message::Response { result: Err(failure), .. } => Some(failure.message.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(said, ["omp could not switch to that session"], "{told:?}");
}

#[test]
fn omp_that_ended_for_a_session_it_does_not_have_is_not_replaced_by_another_program() {
    let gone = Ev::Gone(Some(1));
    // omp said so on its error output and ended: the program that runs it asks the engine before it begins `omp acp`, which would not have the session either.
    let mut says_so = Talk::new(Options { omp_rpc: true, resume: Some(MISSING.into()), ..chatty() });
    says_so.ev(Ev::Start);
    says_so.ev(Ev::Log(not_found_line(MISSING)));
    assert!(!crate::acp::cli::omp_falls_back(true, &gone, &says_so.engine), "no other program is begun for a session that omp does not have");
    // omp that ended with no word before its session began is replaced by `omp acp` as it was.
    let mut silent = Talk::new(Options { omp_rpc: true, resume: Some(MISSING.into()), ..chatty() });
    silent.ev(Ev::Start);
    assert!(crate::acp::cli::omp_falls_back(true, &gone, &silent.engine), "omp that did not answer is replaced by omp acp, as it was");
    // A line of another kind on its error output is no reason to keep it from the fallback.
    let mut other = Talk::new(Options { omp_rpc: true, resume: Some(MISSING.into()), ..chatty() });
    other.ev(Ev::Start);
    other.ev(Ev::Log("Error: cannot read the settings".to_string()));
    assert!(crate::acp::cli::omp_falls_back(true, &gone, &other.engine));
    // A Thread that does not go through omp's own protocol has none, and nothing falls back once its session began.
    assert!(!crate::acp::cli::omp_falls_back(false, &gone, &silent.engine));
    let folder = work_folder("omp-no-fallback-when-up");
    let up = Wired::start(omp_rpc_options(&folder, None), Vec::new());
    assert!(!crate::acp::cli::omp_falls_back(true, &gone, &up.talk.engine), "the session began: the end is not a start that failed");
}
