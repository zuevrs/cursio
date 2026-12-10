//! The preview of a session that is gone back to (build89, `s2`): the program tells the window the last of what was said before the agent has
//! started (`acp::preview`), and the engine takes it back at once where the agent will not replay the session. What is read from the file is
//! `sessions::tail`'s; the rows that stand in the window are `chat::preview_tests`'.

use super::*;
use crate::acp::preview::{self, Gate};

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
    for command in ["cursor-agent", "opencode", "gemini", "grok", "dsh"] {
        assert!(!go(&Options { command: vec![command.into(), "acp".into()], resume: Some("s-1".into()), ..chatty() }), "{command}");
    }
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
