//! A Manager that starts a helper by a profile (build150 t2, research31d R10) is held to its own power by the rule every start meets: the profile's mode
//! is on the line it starts with (`cursio acp --mode ID -- AGENT`), the door reads it in the card of the agent (`vendors/power_profile_tests.rs`), and a
//! profile above its Manager is refused WHOLE, with the words of every other refusal, and never started lower. The panes are the server's test panes
//! (no program, no terminal): `check_power` is asked, which reads the whole request as `handle` does, because a start that the cap let through would open
//! a terminal.

use super::power_cap::set_test_words;
use super::*;
use crate::chat::{Choose, Event, Setting};

/// The Manager (a Thread) and the helper it starts. The numbers are unusual: a pane's number is the key of stores that every test of the binary shares.
const MANAGER: u32 = 3050;
const HELPER: u32 = 3051;

// Mended to the NEW fact (build224): the Manager that only reads was a plain `claude`. That one begins in `auto` now (the adapter 0.101.0) and is `Edits`
// (`PowerTable::bare`), so a profile that edits is no longer above it; the Manager that only reads is the one that was started in `plan`.
const SAFE: &[&str] = &["claude", "--permission-mode", "plan"];
const FULL: &[&str] = &["claude", "--dangerously-skip-permissions"];

/// A profile's line as `agent start --profile` makes it for Claude Code.
fn by_profile(mode: &str) -> String {
    format!("\"$CURSIO_BIN\" acp --name 'Claude Code' --model opus --effort high --mode {mode} -- npx -y @agentclientprotocol/claude-agent-acp")
}

fn launch(line: &str) -> Request {
    Request::Launch(Launch { cwd: None, name: Some("review".into()), input: Some(format!("{line}\r")), parent_pane: Some(MANAGER), idem: None, tab: false })
}

type Kept = Vec<mpsc::Receiver<Vec<u8>>>;

/// A server with the Manager (a Thread, started with `words`, or with words that cannot be read) and the helper it started; the channels of the two
/// panes are kept by the caller for as long as the test runs.
fn seat(words: Option<&[&str]>) -> (Arc<Server>, Kept) {
    let server = Server::new_test_server();
    let kept = vec![server.add_test_pane(MANAGER, None, "cursio", Some("chat")), server.add_test_pane(HELPER, Some(MANAGER), "cursio", Some("chat"))];
    if let Some(words) = words {
        set_test_words(MANAGER, words);
    }
    (server, kept)
}

/// Says that the Manager's Thread is in `mode` now, as `cursio acp` tells its settings.
fn in_mode(server: &Server, mode: &str) {
    let choose = |value: &str| Choose { value: value.into(), name: value.into(), note: String::new(), group: String::new() };
    let setting = Setting {
        id: "mode".into(),
        name: "mode".into(),
        category: "mode".into(),
        current: mode.into(),
        choices: ["default", "acceptEdits", "plan", "auto", "bypassPermissions"].map(choose).to_vec(),
        note: String::new(),
    };
    let pane = server.pane(MANAGER).expect("the pane");
    let frame = crate::chat::event_command(pane.chat.as_ref().expect("a Thread has a key"), &Event::Settings { items: vec![setting] });
    let mut inner = lock(&pane.inner);
    server.hear_output(&pane, &mut inner, frame.as_bytes());
}

fn refused(server: &Server, line: &str) -> Option<String> {
    server.check_power(&launch(line)).err()
}

#[test]
fn a_profile_whose_mode_gives_more_than_its_manager_has_is_refused_whole_with_the_words_of_every_refusal() {
    let (server, _kept) = seat(Some(SAFE));
    assert_eq!(refused(&server, &by_profile("plan")), None, "a profile that only reads goes");
    assert_eq!(refused(&server, &by_profile("default")), None);
    let said = refused(&server, &by_profile("acceptEdits")).expect("a profile that edits is above a Manager that reads");
    assert!(said.starts_with("refused: a helper does not get more power than its Manager: it asked "), "{said}");
    assert!(said.ends_with("ask the user to start it"), "{said}");
    assert!(refused(&server, &by_profile("bypassPermissions")).is_some());
    // Whole: a tab of two panes, one of them by a profile that is above, is refused with no pane of it.
    let tab = Request::OpenTab(wire::TabSpec {
        panes: vec![
            Launch { cwd: None, name: None, input: Some(format!("{}\r", by_profile("plan"))), parent_pane: Some(MANAGER), idem: None, tab: false },
            Launch { cwd: None, name: None, input: Some(format!("{}\r", by_profile("bypassPermissions"))), parent_pane: Some(MANAGER), idem: None, tab: false },
        ],
        ..wire::TabSpec::default()
    });
    assert!(server.check_power(&tab).is_err());
    assert_eq!(lock(&server.panes).len(), 2, "nothing was made for it");
}

#[test]
fn a_profile_is_read_against_the_mode_the_manager_is_in_now_and_never_lowered_to_fit() {
    let (server, _kept) = seat(Some(FULL));
    // Started wide, the Manager is in plan mode now: the mode takes the place of the words, as it does for every start.
    in_mode(&server, "plan");
    assert!(refused(&server, &by_profile("acceptEdits")).is_some());
    assert_eq!(refused(&server, &by_profile("plan")), None);
    // In accept-edits it may start a profile that edits, or less, and not one that bypasses; the answer to the one above is a refusal, never a quieter start.
    in_mode(&server, "acceptEdits");
    assert_eq!(refused(&server, &by_profile("acceptEdits")), None);
    assert_eq!(refused(&server, &by_profile("auto")), None);
    assert_eq!(refused(&server, &by_profile("plan")), None);
    let said = refused(&server, &by_profile("bypassPermissions")).expect("above");
    assert!(said.contains("is in acceptEdits mode, which has less") || said.contains("Accept Edits") || said.contains("has less"), "{said}");
    in_mode(&server, "bypassPermissions");
    assert_eq!(refused(&server, &by_profile("bypassPermissions")), None);
}

#[test]
fn a_manager_that_cannot_be_read_counts_as_one_that_only_reads_and_a_person_is_never_capped() {
    let (server, _kept) = seat(None);
    assert_eq!(refused(&server, &by_profile("plan")), None);
    assert!(refused(&server, &by_profile("acceptEdits")).is_some(), "a Manager the server cannot read counts Safe, for a profile as for any line");
    // A start with no parent is a person's own: whatever mode the profile has, nothing is held back.
    let by_a_person = Request::Launch(Launch { cwd: None, name: None, input: Some(format!("{}\r", by_profile("bypassPermissions"))), parent_pane: None, idem: None, tab: false });
    assert_eq!(server.check_power(&by_a_person), Ok(()));
}
