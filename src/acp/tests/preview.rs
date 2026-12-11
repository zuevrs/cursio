//! The preview of a session that is gone back to (build89, `s2`): the program tells the window the last of what was said before the agent has
//! started (`acp::preview`), and the engine takes it back at once where the agent will not replay the session. What is read from the file is
//! `sessions::tail`'s; the rows that stand in the window are `chat::preview_tests`'.

use super::dialect_helpers::thread_of;
use super::*;
use crate::acp::preview::{self, Gate};
use crate::testkit::scratch::Scratch;
use crate::vendors::VendorId;

fn resumed(capabilities: Value) -> Talk {
    let mut talk = Talk::new(Options { resume: Some("sess-9".into()), ..chatty() });
    talk.engine.holds_preview(Gate::written());
    up_with(&mut talk, capabilities);
    talk
}

fn withdrawn(told: &[chat::Event]) -> bool {
    told.iter().any(|event| *event == chat::Event::Preview { rows: Vec::new() })
}

#[test]
fn an_agent_that_can_only_resume_the_session_has_the_preview_taken_back_at_once() {
    let mut talk = resumed(json!({"sessionCapabilities": {"resume": {}}}));
    let told = talk.heard();
    assert!(withdrawn(&told), "the window is told to take the rows away, before the agent is up: {told:?}");
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {}}));
    let up = talk.heard();
    assert!(!withdrawn(&up), "once, and not again: {up:?}");
    assert!(up.iter().any(|event| matches!(event, chat::Event::Hello { ready: true, .. })), "{up:?}");
}

/// A Thread of dsh that goes back to `session`, in a home of its own where the log of that session is `log`: dsh can only go on from a session (`session/resume`), and its card tells the session from
/// the log once the agent is up (`local_history`).
fn dsh_gone_back_to(home: &Scratch, session: &str, log: &str) -> Talk {
    let options = Options { resume: Some(session.into()), ..thread_of(VendorId::Dsh) };
    let cwd = options.cwd.to_string_lossy().into_owned();
    let dir = home.create().join(".dsh").join("sessions").join(crate::asked::dsh_project_key(&cwd)).join(crate::asked::dsh_segment(session));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("session.v3.jsonl"), log).unwrap();
    let mut talk = Talk::new(options);
    talk.engine.holds_preview(Gate::written());
    up_with(&mut talk, json!({"sessionCapabilities": {"resume": {}}}));
    talk
}

#[test]
fn a_thread_of_dsh_keeps_the_preview_that_was_read_from_its_log_and_the_replay_of_that_log_takes_its_place() {
    if std::env::var_os("DSH_HOME").is_some() {
        eprintln!("SKIPPED: DSH_HOME names a folder here, which the test cannot put its own in place of");
        return;
    }
    let home = Scratch::new("acp-preview-dsh-log");
    let _pin = crate::procinfo::pin_home_in_test(home.create().to_path_buf());
    let said = concat!(
        "{\"type\":\"user/message\",\"seq\":1,\"data\":{\"id\":\"u1\",\"source\":{\"kind\":\"user\"},\"content\":[{\"type\":\"text\",\"text\":\"make the build faster\"}]}}\n",
        "{\"type\":\"assistant/message\",\"seq\":2,\"data\":{\"message\":{\"id\":\"a2\",\"role\":\"assistant\",\"content\":[{\"type\":\"text\",\"text\":\"The cache was the slow part.\"}]}}}\n",
    );
    let mut talk = dsh_gone_back_to(&home, "sess-9", said);
    let told = talk.heard();
    assert!(!withdrawn(&told), "dsh tells none of the session, but the Thread does, from the log the rows were read from: they stay until it does: {told:?}");
    assert_eq!(talk.sent[1]["method"], "session/resume");
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {}}));
    let up = talk.heard();
    assert!(!withdrawn(&up), "{up:?}");
    assert!(up.iter().any(|event| matches!(event, chat::Event::Hello { ready: true, .. })), "{up:?}");
    let log = crate::testkit::small::log_of(up);
    assert_eq!(log.items.iter().filter(|item| matches!(item, chat::Item::User { .. })).count(), 1, "the message of the person is told from the log: {:?}", log.describe());
    assert!(log.items.contains(&chat::Item::Said("The cache was the slow part.".into())), "{:?}", log.describe());
}

#[test]
fn an_agent_other_than_dsh_that_can_only_resume_the_session_still_has_the_preview_taken_back() {
    // Cursor Agent only goes on from a session too, and its card has no log to tell the session from: the rows would stand over nothing.
    let mut cursor = Talk::new(Options { resume: Some("sess-9".into()), ..thread_of(VendorId::Cursor) });
    cursor.engine.holds_preview(Gate::written());
    up_with(&mut cursor, json!({"sessionCapabilities": {"resume": {}}}));
    let told = cursor.heard();
    assert!(withdrawn(&told), "{told:?}");
}

#[test]
fn an_agent_that_loads_the_session_keeps_the_preview_for_the_replay_to_take_the_place_of() {
    let mut talk = resumed(json!({"loadSession": true}));
    let told = talk.heard();
    assert!(!withdrawn(&told), "{told:?}");
    assert_eq!(talk.sent[1]["method"], "session/load");
}

#[test]
fn no_preview_was_told_so_none_is_taken_back() {
    let mut none = Talk::new(Options { resume: Some("sess-9".into()), ..chatty() });
    up_with(&mut none, json!({"sessionCapabilities": {"resume": {}}}));
    assert!(!withdrawn(&none.heard()), "the program found nothing to preview: the window has nothing to be told");
    // A gate that was never written to (the file was still being read, or gave nothing) tells nobody, and is closed for good.
    let gate = std::sync::Arc::new(Gate::default());
    let mut late = Talk::new(Options { resume: Some("sess-9".into()), ..chatty() });
    late.engine.holds_preview(gate.clone());
    up_with(&mut late, json!({"sessionCapabilities": {"resume": {}}}));
    assert!(!withdrawn(&late.heard()));
    assert!(!gate.withdraw(), "nothing was written, and nothing will be: the engine said so first");
}

#[test]
fn a_session_that_is_begun_is_given_no_preview() {
    let mut talk = Talk::new(chatty());
    talk.engine.holds_preview(Gate::written());
    talk.up();
    assert!(!withdrawn(&talk.heard()), "a new session has no earlier words: the engine goes by `session/new` and does not look at the gate");
}

#[test]
fn a_window_that_comes_later_is_not_told_the_preview() {
    let mut talk = resumed(json!({"loadSession": true}));
    talk.heard();
    talk.says(chat::Input::Resend);
    let told = talk.heard();
    assert!(!told.iter().any(|event| matches!(event, chat::Event::Preview { .. })), "{told:?}");
}

#[test]
fn the_program_gives_a_preview_only_to_a_thread_that_goes_back_to_a_session_of_an_agent_whose_file_it_reads() {
    let key = key();
    let go = |options: &Options| preview::begin(options, Some(&key)).is_some();
    // Nothing to go back to, a fork, a side and a run with a prompt that ends are no Thread that is shown a session.
    assert!(!go(&Options { resume: None, ..chatty() }));
    assert!(!go(&Options { resume: Some("s-1".into()), fork: Some("s-2".into()), ..chatty() }));
    assert!(!go(&Options { resume: Some("s-1".into()), side: Some(("mode".into(), "plan".into())), ..chatty() }));
    assert!(!go(&Options { resume: Some("s-1".into()), once: true, ..chatty() }));
    // An agent that has no file to read (a stand-in that is none of the four), and one whose sessions only it can read.
    assert!(!go(&Options { resume: Some("s-1".into()), ..chatty() }));
    // OpenCode is one of these where it has made no database (fix471, his A986b: its card reads a database where there is one, `opencode_is_given_a_preview_where_its_database_is`): the home
    // is an empty folder here, so that a person's own is never looked at.
    let empty = crate::testkit::scratch::Scratch::new("acp-preview-no-opencode");
    let _home = crate::procinfo::pin_home_in_test(empty.path().to_path_buf());
    // Mended to the new fact: dsh left this list, its card reads its log (`dsh_tail_tests.rs`). Grok, Droid, Devin and Antigravity have readers of their own now (`grok_tail_tests.rs` and its three), and the
    // list keeps `grok` for the home that is empty here: where the program has made no folder of sessions its card reads nothing, which is all that this line pins.
    for command in ["cursor-agent", "opencode", "gemini", "grok"] {
        assert!(!go(&Options { command: vec![command.into(), "acp".into()], resume: Some("s-1".into()), ..chatty() }), "{command}");
    }
    // The agent is asked of the command and not started (`begin` would read the log in a thread of its own, which is not under the pinned home).
    let dsh = Options { command: vec!["dsh".into(), "--profile".into(), "acp".into()], resume: Some("s-1".into()), ..chatty() };
    assert_eq!(preview::product_of(&dsh), Some(crate::sessions::Product::Dsh), "dsh: its log is read");
    // A pane that has no key is told nothing of a conversation, so nothing is read for it.
    assert!(preview::begin(&Options { command: vec!["claude-agent-acp".into()], resume: Some("s-1".into()), ..chatty() }, None).is_none());
}

#[test]
fn opencode_is_given_a_preview_where_its_database_is() {
    use crate::sessions::opencode_fixture::{Db, can_run};
    if !can_run("opencode_is_given_a_preview_where_its_database_is") {
        return;
    }
    // A home with the database of an OpenCode that ran in it. The agent is asked of the command and not started: `begin` would read the database in a thread of its own.
    let home = crate::testkit::scratch::Scratch::new("acp-preview-opencode");
    let data = home.create().join(".local/share/opencode");
    std::fs::create_dir_all(&data).unwrap();
    assert!(Db::new().make(&data.join("opencode.db"), true));
    let _pin = crate::procinfo::pin_home_in_test(home.path().to_path_buf());
    let opencode = Options { command: vec!["opencode".into(), "acp".into()], resume: Some("s-1".into()), ..chatty() };
    assert_eq!(preview::product_of(&opencode), Some(crate::sessions::Product::OpenCode));
    let named = Options { command: vec!["sh".into(), "-c".into(), "exec agent".into()], name: Some("OpenCode".into()), resume: Some("s-1".into()), ..chatty() };
    assert_eq!(preview::product_of(&named), Some(crate::sessions::Product::OpenCode), "or by the name that the pane is called");
}

#[test]
fn a_preview_that_is_switched_off_is_not_read_even_for_an_agent_whose_file_is_read() {
    let key = key();
    let claude = Options { command: vec!["claude-agent-acp".into()], resume: Some("s-1".into()), ..chatty() };
    assert!(preview::begin_unless(&claude, Some(&key), true).is_none(), "CURSIO_NO_PREVIEW=1 is the way the Thread went back before the preview was");
}

#[cfg(unix)]
#[test]
fn the_agent_is_known_by_its_command_or_by_the_name_the_pane_is_given() {
    use crate::sessions::Product;
    let of = |command: &[&str], name: Option<&str>| {
        preview::product_of(&Options { command: command.iter().map(|word| word.to_string()).collect(), name: name.map(str::to_string), ..chatty() })
    };
    assert_eq!(of(&["npx", "-y", "@zed-industries/claude-agent-acp"], None), Some(Product::Claude));
    assert_eq!(of(&["codex-acp"], None), Some(Product::Codex));
    assert_eq!(of(&["omp", "acp"], None), Some(Product::Omp));
    // A wrapper that says nothing of the agent is known by the name that the pane is called.
    assert_eq!(of(&["sh", "-c", "sleep 1; exec agent"], Some("Claude Code")), Some(Product::Claude));
    assert_eq!(of(&["sh", "-c", "sleep 1; exec agent"], Some("omp")), Some(Product::Omp));
    assert_eq!(of(&["sh", "-c", "sleep 1; exec agent"], None), None);
    // The agents whose sessions only they can read have none, however they are named.
    assert_eq!(of(&["sh", "-c", "sleep 1; exec agent"], Some("Cursor Agent")), None);
    // Mended to the new fact (b5936, rule 8): Gemini CLI has one where this computer has the folder in which it keeps its chats (`gemini_sessions::can_read`), and none where it has not. The home is a made-up one, so
    // that the answer is the same on a computer where the program has run.
    let home = crate::testkit::scratch::Scratch::new("acp-preview-gemini-known");
    let _home = crate::procinfo::pin_home_in_test(home.create().to_path_buf());
    assert_eq!(of(&["sh", "-c", "sleep 1; exec agent"], Some("Gemini CLI")), None, "no folder of chats here");
    std::fs::create_dir_all(home.path().join(".gemini/tmp")).unwrap();
    assert_eq!(of(&["sh", "-c", "sleep 1; exec agent"], Some("Gemini CLI")), Some(Product::Gemini), "the folder of chats is here");
}
