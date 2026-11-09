//! Going back to an omp session by its id, in a Thread (`fix172` t1, his A544d). `Product::chat(Some(id))` starts `cursio acp --resume <id> --
//! omp --mode rpc`, and the bridge asked omp to `switch_session` to `<id>`: omp took the bare id for a RELATIVE PATH, answered `success`, began a new
//! empty session, wrote `<working folder>/<id>` and a hidden `.<id>.lock.os` into the person's folder, and the engine then said `no session`
//! (`real_checks_2026-11-02.md` C53). The start now carries omp's own flag, `--resume <id>`, which opens the session from any folder; the bridge
//! knows omp began in it and asks only for what it holds. The stand-in plays omp's old mistake (`omp_standin.rs`), so these tests fail on the old
//! code: the Thread is empty, and the folder has two files that it did not have.

use super::omp_standin::*;
use super::*;
use crate::acp::omp_rpc::OmpRpcBridge;
#[cfg(unix)]
use crate::acp::omp_rpc::{resume_flag_of, resumed_command};

const ASKED: &str = "019a4c2e-7a31-7d11-8f41-5d2c0e8b1a77";

fn omp_line() -> Vec<String> {
    ["omp", "--mode", "rpc"].map(String::from).to_vec()
}

fn asking_for(session: &str, folder: &Path) -> Options {
    Options { omp_rpc: true, resume: Some(session.into()), cwd: folder.to_path_buf(), command: omp_line(), ..chatty() }
}

fn made_in(folder: &Path) -> OmpSession {
    OmpSession::new(ASKED, folder, &[("user", "what is in this folder"), ("assistant", "two files")])
}

fn bad_notes(told: &[chat::Event]) -> Vec<String> {
    told.iter().filter_map(|event| match event { chat::Event::Note { text, bad: true } => Some(text.clone()), _ => None }).collect()
}

fn is_up_in(told: &[chat::Event], session: &str) -> bool {
    told.iter().any(|event| matches!(event, chat::Event::Hello { ready: true, session: known, .. } if known.as_deref() == Some(session)))
        && told.iter().any(|event| matches!(event, chat::Event::Resumed { loaded: true, told: 2 }))
}

fn strings(words: &[&str]) -> Vec<String> {
    words.iter().map(|word| word.to_string()).collect()
}

#[test]
fn a_thread_that_goes_back_to_an_omp_session_by_its_id_shows_that_session() {
    let folder = work_folder("omp-resume-id-shows");
    let mut wired = Wired::start(asking_for(ASKED, &folder), vec![made_in(&folder)]);
    let told = wired.heard();
    assert!(bad_notes(&told).is_empty(), "the Thread is not told that the session is not there: {told:?}");
    assert!(is_up_in(&told, ASKED), "the Thread is up in the session that was asked for, with its two rows: {told:?}");
    assert!(told.iter().any(|event| matches!(event, chat::Event::User { text, .. } if text == "what is in this folder")), "{told:?}");
    assert!(told.iter().any(|event| matches!(event, chat::Event::Said { text, .. } if text == "two files")), "{told:?}");
    assert!(!told.iter().any(|event| matches!(event, chat::Event::Over)), "the Thread did not end: {told:?}");
}

#[test]
fn omp_is_never_given_a_bare_id_as_the_path_of_a_session_and_the_working_folder_is_left_as_it_was() {
    let folder = work_folder("omp-resume-id-folder");
    let before = names_in(&folder);
    let mut wired = Wired::start(asking_for(ASKED, &folder), vec![made_in(&folder)]);
    wired.heard();
    let paths = wired.omp.switched_to();
    assert!(paths.iter().all(|path| path.starts_with('/')), "omp takes a path that is not absolute for a file under the working folder: {paths:?}");
    assert_eq!(names_in(&folder), before, "the files that omp made in the person's folder when it took the id for a path: {:?}", wired.omp.types());
    assert!(!wired.omp.types().iter().any(|kind| kind == "new_session"), "no other session is begun: {:?}", wired.omp.types());
}

#[test]
fn the_start_of_omp_names_the_session_with_omps_own_flag() {
    let folder = work_folder("omp-resume-id-flag");
    let started = crate::acp::cli::command_to_start(&asking_for(ASKED, &folder));
    assert_eq!(started, strings(&["omp", "--mode", "rpc", "--resume", ASKED]), "the flag is the one omp has, put after the mode");
    // A Thread that goes back to nothing starts as it was configured.
    let fresh = Options { resume: None, ..asking_for(ASKED, &folder) };
    assert_eq!(crate::acp::cli::command_to_start(&fresh), omp_line());
    // The line that is configured (what a new session, the wake and the fallback to `omp acp` start from) is not changed by it.
    let options = asking_for(ASKED, &folder);
    crate::acp::cli::command_to_start(&options);
    assert_eq!(options.command, omp_line());
}

#[test]
fn a_session_that_is_asked_for_by_the_start_of_its_id_is_opened_and_named_by_its_whole_id() {
    let folder = work_folder("omp-resume-id-prefix");
    let mut wired = Wired::start(asking_for("019a4c2e", &folder), vec![made_in(&folder)]);
    let told = wired.heard();
    assert!(bad_notes(&told).is_empty(), "{told:?}");
    assert!(is_up_in(&told, ASKED), "the Thread says the whole id: {told:?}");
    assert_eq!(names_in(&folder), Vec::<String>::new());
}

#[test]
fn a_session_of_another_folder_comes_up_too_because_omp_opens_it_by_its_flag_from_anywhere() {
    let (here, there) = (work_folder("omp-resume-id-here"), work_folder("omp-resume-id-there"));
    let mut wired = Wired::start(asking_for(ASKED, &here), vec![made_in(&there)]);
    let told = wired.heard();
    assert!(bad_notes(&told).is_empty() && is_up_in(&told, ASKED), "{told:?}");
    assert_eq!(names_in(&here), Vec::<String>::new(), "omp left nothing in the folder it ran in: {:?}", wired.omp.types());
    assert_eq!(names_in(&there), Vec::<String>::new());
}

#[cfg(unix)]
#[test]
fn a_session_of_the_same_folder_is_still_gone_to_by_its_file_in_a_thread_that_is_up() {
    let folder = work_folder("omp-resume-id-swap");
    let other = OmpSession::new("beef", &folder, &[("user", "an old question"), ("assistant", "an old answer")]);
    let mut wired = Wired::start(asking_for(ASKED, &folder), vec![made_in(&folder), other.clone()]);
    wired.heard();
    wired.talk.says(chat::Input::OpenSession { session: other.file.clone() });
    wired.run();
    let told = wired.heard();
    assert_eq!(wired.omp.switched_to(), std::slice::from_ref(&other.file), "omp is given the file");
    assert!(
        told.iter().any(|event| matches!(event, chat::Event::Hello { ready: true, session, .. } if session.as_deref() == Some("beef"))),
        "{told:?}"
    );
    assert!(bad_notes(&told).is_empty(), "{told:?}");
    assert_eq!(names_in(&folder), Vec::<String>::new());
}

#[test]
fn a_bridge_that_is_not_in_the_session_does_not_send_its_id_to_omp_as_a_path() {
    let mut bridge = OmpRpcBridge::new();
    let load = json!({"jsonrpc": "2.0", "id": 7, "method": "session/load", "params": {"sessionId": ASKED, "cwd": "/work/project", "mcpServers": []}});
    let (to_rpc, told) = bridge.from_engine(&load.to_string());
    let kinds: Vec<String> = to_rpc.iter().filter_map(|line| serde_json::from_str::<Value>(line).ok()).filter_map(|frame| frame["type"].as_str().map(str::to_string)).collect();
    assert!(!kinds.iter().any(|kind| kind == "switch_session"), "an id is no path: {kinds:?}");
    assert!(matches!(told.as_slice(), [Message::Response { id, result: Err(failure) }] if id == &json!(7) && !failure.message.is_empty()), "the load is answered at once, with words: {told:?}");
}

#[test]
fn a_bridge_that_began_in_the_session_asks_for_its_messages_and_its_state_and_tells_the_rows_as_of_the_session_that_was_asked_for() {
    let mut bridge = OmpRpcBridge::for_command(&strings(&["omp", "--mode", "rpc", "--resume", ASKED]));
    let load = json!({"jsonrpc": "2.0", "id": 7, "method": "session/load", "params": {"sessionId": ASKED, "cwd": "/work/project", "mcpServers": []}});
    let (to_rpc, told) = bridge.from_engine(&load.to_string());
    let kinds: Vec<String> = to_rpc.iter().filter_map(|line| serde_json::from_str::<Value>(line).ok()).filter_map(|frame| frame["type"].as_str().map(str::to_string)).collect();
    assert_eq!(kinds, ["get_messages", "get_state"], "nothing is switched: omp is in it");
    assert!(told.is_empty(), "{told:?}");
    let (_, told) = bridge.from_rpc(r#"{"id":"rpc_1","type":"response","command":"get_messages","success":true,"data":{"messages":[{"role":"user","content":"a question"}]}}"#);
    assert!(
        matches!(told.as_slice(), [Message::Notice { params, .. }] if params["sessionId"] == ASKED),
        "the engine hears the rows under the id it asked for, or it throws them away: {told:?}"
    );
    // Asked for again, the same session is no switch either: the bridge is in it.
    let again = bridge.from_engine(&load.to_string()).0;
    assert!(again.iter().all(|line| !line.contains("\"switch_session\"")), "{again:?}");
}

#[cfg(unix)]
#[test]
fn the_flag_is_put_after_the_mode_once_and_never_beside_a_flag_of_the_same_kind_nor_for_an_id_that_could_be_a_flag() {
    let plain = omp_line();
    assert_eq!(resumed_command(&plain, "abc-123"), strings(&["omp", "--mode", "rpc", "--resume", "abc-123"]));
    // A line that has the flag already (the person's own, or one that went through this twice) is not given a second.
    let own = strings(&["omp", "--mode", "rpc", "--resume", "mine"]);
    assert_eq!(resumed_command(&own, "abc-123"), own);
    let short = strings(&["omp", "-r", "mine", "--mode", "rpc"]);
    assert_eq!(resumed_command(&short, "abc-123"), short);
    let equals = strings(&["omp", "--resume=mine", "--mode", "rpc"]);
    assert_eq!(resumed_command(&equals, "abc-123"), equals);
    // An id that omp would read as a flag, or that is no id, is not put.
    for odd in ["", "-x", "a b", "a/b", "../x"] {
        assert_eq!(resumed_command(&plain, odd), plain, "{odd:?}");
    }
    // A file is named by its whole path, a blank in it (a person's folder may have one) or not: it is one word of the command.
    let file = "/Users/a b/.omp/agent/sessions/--work--/2026-11-02T10-00-00-000Z_abc.jsonl";
    assert_eq!(resumed_command(&plain, file), strings(&["omp", "--mode", "rpc", "--resume", file]));
    // Where it stands among other flags: right after the mode, before whatever follows.
    let more = strings(&["omp", "--mode", "rpc", "--model", "m", "--no-skills"]);
    assert_eq!(resumed_command(&more, "abc"), strings(&["omp", "--mode", "rpc", "--resume", "abc", "--model", "m", "--no-skills"]));
    assert_eq!(resume_flag_of(&resumed_command(&more, "abc")).as_deref(), Some("abc"));
    assert_eq!(resume_flag_of(&strings(&["omp", "--resume=zz", "--mode", "rpc"])).as_deref(), Some("zz"));
    assert_eq!(resume_flag_of(&plain), None);
    assert_eq!(resume_flag_of(&strings(&["omp", "--resume"])), None, "a flag with no value names nothing");
}
