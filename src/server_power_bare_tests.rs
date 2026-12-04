//! A helper that names no mode, started under a Manager that asks (build224, A2). Since the adapter 0.101.0 a plain `claude` begins in `auto` and changes
//! files without asking (`vendors::power`, `PowerTable::bare`), so the door that caps a helper at its Manager's power refuses it whole under a Manager that
//! asks, with the way out in its words, lets it through under one that may change files, and never looks at a person's own start. What is tried is the
//! door's own look (`check_power`, which reads the whole request as `handle` does): no request is given to `handle`, which could open a terminal for a
//! start that the cap let through. `vendors/power_bare_tests.rs` has the reading as arithmetic, `server_power_tests.rs` the rest of the door.
//!
//! For a Unix only, as each of its four tests is: the lines that they type into a pane are lines of a POSIX shell (`sh -c '...'`, `"$CURSIO_BIN"`, `cd src && claude`), and
//! everything else here (the numbers of the panes, the lines, the server they are given) is for those tests alone, so a build for Windows leaves the whole file out.
#![cfg(unix)]

use super::power_cap::set_test_words;
use super::*;
use crate::chat::{Choose, Event, Setting};

/// The Manager, a person's plain shell, and the Thread that is a Manager of the last test. The numbers are unusual: a pane's number is the key of stores that
/// every test of the binary shares.
const MANAGER: u32 = 3090;
const SHELL: u32 = 3091;
const THREAD: u32 = 3092;

const ASKS: &[&str] = &["claude", "--permission-mode", "plan"];
const EDITS: &[&str] = &["codex", "--full-auto"];
const ADAPTER: &str = "npx -y @agentclientprotocol/claude-agent-acp@0.113.0";

fn launch(line: &str, parent: Option<u32>) -> Request {
    Request::Launch(Launch { cwd: None, name: Some(format!("pane-{MANAGER}")), input: Some(format!("{line}\r")), parent_pane: parent, idem: None, tab: false })
}

fn pane_of(line: &str, parent: Option<u32>) -> Launch {
    Launch { cwd: None, name: None, input: Some(format!("{line}\r")), parent_pane: parent, idem: None, tab: false }
}

fn tab(panes: &[(&str, Option<u32>)]) -> Request {
    Request::OpenTab(wire::TabSpec { panes: panes.iter().map(|(line, parent)| pane_of(line, *parent)).collect(), ..wire::TabSpec::default() })
}

type Kept = Vec<mpsc::Receiver<Vec<u8>>>;

/// A server with the Manager (started with `words`) and a person's plain shell.
fn seat(words: &[&str]) -> (Arc<Server>, Kept) {
    let server = Server::new_test_server();
    let kept = vec![server.add_test_pane(MANAGER, None, "claude", None), server.add_test_shell(SHELL)];
    set_test_words(MANAGER, words);
    (server, kept)
}

/// What the cap says of a start that names no mode, with the way out that the card of Claude Code gives.
fn refusal(asked: &str) -> String {
    let way = crate::vendors::VendorId::Claude.spec().power.bare.expect("Claude Code says what a plain start begins in").way_out;
    format!("refused: a helper does not get more power than its Manager: it asked {asked} and pane-{MANAGER} has less; {way}, or ask the user to start it")
}

#[test]
fn a_manager_that_asks_is_refused_a_plain_claude_whole_and_told_how_to_start_it() {
    let (server, _kept) = seat(ASKS);
    let before = lock(&server.panes).len();
    let plain = refusal("to change files without asking");
    for line in ["claude", "claude --model opus", "cd src && claude", "sh -c 'claude'", "npx -y @anthropic-ai/claude-code@latest", &format!("\"$CURSIO_BIN\" acp --name 'Claude Code' -- {ADAPTER}")] {
        assert_eq!(server.check_power(&launch(line, Some(MANAGER))), Err(plain.clone()), "{line}");
        assert_eq!(server.check_power(&tab(&[(line, Some(MANAGER))])), Err(plain.clone()), "a tab of {line}");
    }
    // The way out is in the words, in the words of the card: the mode to name, and the person as the last resort.
    assert!(plain.contains("--permission-mode plan") && plain.contains("manual") && plain.ends_with(", or ask the user to start it"), "{plain}");
    // One plain start among others is enough, and the refusal is of the whole tab: nothing is made.
    assert_eq!(server.check_power(&tab(&[("claude --permission-mode plan", Some(MANAGER)), ("claude", Some(MANAGER))])), Err(plain));
    assert_eq!(lock(&server.panes).len(), before, "a refused start makes no pane");
    // A start that asks for full access is refused in the words that it always was, with no way out added: it did not ask by being silent.
    assert_eq!(
        server.check_power(&launch("claude --dangerously-skip-permissions", Some(MANAGER))),
        Err(format!("refused: a helper does not get more power than its Manager: it asked for full access and pane-{MANAGER} has less; ask the user to start it"))
    );
    assert_eq!(
        server.check_power(&launch("claude --permission-mode acceptEdits", Some(MANAGER))),
        Err(format!("refused: a helper does not get more power than its Manager: it asked to change files without asking and pane-{MANAGER} has less; ask the user to start it")),
        "a mode that was named is read as it names itself"
    );
}

#[test]
fn a_manager_that_asks_lets_a_claude_start_that_names_a_mode_that_asks_and_a_thread_that_is_started_in_one() {
    let (server, _kept) = seat(ASKS);
    for line in [
        "claude --permission-mode plan",
        "claude --permission-mode manual",
        "claude --permission-mode default",
        "claude --permission-mode dontAsk",
        "claude --settings '{\"permissions\":{\"defaultMode\":\"plan\"}}'",
        &format!("\"$CURSIO_BIN\" acp --name 'Claude Code' --mode default -- {ADAPTER}"),
        &format!("\"$CURSIO_BIN\" acp --name 'Claude Code' --mode plan -- {ADAPTER}"),
        // Another agent's plain start asks for nothing, as it always did.
        "codex",
        "gemini",
    ] {
        assert_eq!(server.check_power(&launch(line, Some(MANAGER))), Ok(()), "{line}");
        assert_eq!(server.check_power(&tab(&[(line, Some(MANAGER)), ("claude --permission-mode plan", Some(MANAGER))])), Ok(()), "a tab of {line}");
    }
}

#[test]
fn a_manager_that_may_change_files_lets_a_plain_claude_start_and_a_person_is_never_capped() {
    for manager in [EDITS, &["claude"], &["claude", "--permission-mode", "acceptEdits"]] {
        let (server, _kept) = seat(manager);
        assert_eq!(server.check_power(&launch("claude", Some(MANAGER))), Ok(()), "{manager:?}");
        assert_eq!(server.check_power(&launch("claude --permission-mode plan", Some(MANAGER))), Ok(()), "{manager:?}");
        assert!(server.check_power(&launch("claude --dangerously-skip-permissions", Some(MANAGER))).is_err(), "{manager:?}: full access is above them");
    }
    // The person's own starts, from no pane and from a plain shell, are what they say and are never capped.
    let (server, _kept) = seat(ASKS);
    for line in ["claude", "claude --dangerously-skip-permissions"] {
        assert_eq!(server.check_power(&launch(line, None)), Ok(()), "{line} from nobody");
        assert_eq!(server.check_power(&launch(line, Some(SHELL))), Ok(()), "{line} from a plain shell");
    }
}

fn choose(value: &str) -> Choose {
    Choose { value: value.into(), name: value.into(), note: String::new(), group: String::new() }
}

/// The settings of a Claude Code Thread as `cursio acp` tells them, with the five modes that the adapter offers.
fn mode_is(current: &str) -> Event {
    let mode = Setting {
        id: "mode".into(),
        name: "mode".into(),
        category: "mode".into(),
        current: current.into(),
        choices: ["default", "acceptEdits", "plan", "auto", "bypassPermissions"].map(choose).to_vec(),
        note: String::new(),
    };
    Event::Settings { items: vec![mode] }
}

#[test]
fn a_thread_that_is_a_manager_is_read_by_the_mode_it_is_in_and_not_by_the_words_that_began_it() {
    let server = Server::new_test_server();
    let _kept = [server.add_test_pane(THREAD, None, "cursio", Some("chat")), server.add_test_shell(SHELL)];
    // It was started with no mode word, which is the start in auto: until it says its mode it may change files, and a plain helper is no more.
    set_test_words(THREAD, &["claude"]);
    let helper = |server: &Server| server.check_power(&Request::Launch(Launch { cwd: None, name: Some(format!("pane-{THREAD}")), input: Some("claude\r".into()), parent_pane: Some(THREAD), idem: None, tab: false }));
    assert_eq!(helper(&server), Ok(()));
    let say = |server: &Server, event: &Event| {
        let pane = server.pane(THREAD).expect("the pane");
        let frame = crate::chat::event_command(pane.chat.as_ref().expect("a Thread has a key"), event);
        let mut inner = lock(&pane.inner);
        server.hear_output(&pane, &mut inner, frame.as_bytes());
    };
    // The person switched it to `default`: it asks again, and the same helper is refused, in the words of the mode that decided.
    say(&server, &mode_is("default"));
    let refused = helper(&server).expect_err("a Thread that asks is above a plain helper");
    assert!(refused.contains("is in default mode") || refused.contains("has less"), "{refused}");
    assert!(refused.contains("--permission-mode plan"), "the way out is told here as well: {refused}");
    // And back to `auto`, which the adapter begins in: it may start the helper.
    say(&server, &mode_is("auto"));
    assert_eq!(helper(&server), Ok(()));
}
