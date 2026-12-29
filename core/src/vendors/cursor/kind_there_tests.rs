//! `cursor-agent` on a computer that is reached over ssh: its program is not the one on this computer, so the fork word, the box of what is typed and the flag of a mode of a screen there are those of
//! the program that is THERE (`kind::on`), asked of that computer by its own `--version` and never read from this one's. No agent runs: `forced` says what this computer has, `forced_there` what the
//! computers over ssh have, and a script that stands in for ssh answers the question itself.

use super::*;
use crate::chat::{Choose, Setting};
use crate::handoff::{Route, fork_route, fork_route_on};
use crate::sessions::Product;

const UNIFIED_LINE: &str = "grok 2.0.9 (a43f92cc35ed, public 1.0.100) [unified]";
const LEGACY_LINE: &str = "2026.12.02-5c6ebdc";
const ID: &str = "5c1b2f7e-30d4-4a8e-9b61-0f2e7d3a9c44";
const FAR: &str = "devbox";

fn plan() -> Vec<Setting> {
    let choices = ["agent", "plan", "ask"].iter().map(|value| Choose { value: value.to_string(), name: value.to_string(), note: String::new(), group: String::new() }).collect();
    vec![Setting { id: "mode".into(), name: "mode".into(), category: "mode".into(), current: "plan".into(), choices, note: String::new() }]
}

fn far() -> MachineConfig {
    MachineConfig { name: FAR.into(), host: "me@devbox.example.com".into(), command: None, ssh_args: Vec::new(), watch: false }
}

/// What the words of a screen are for a computer whose program is `there`, with the program on this computer `here`: the fork, the box and the line of a Thread in plan mode.
fn words_there(here: ProgramKind, there: ProgramKind) -> (Option<Route>, bool, String) {
    let _here = forced(here);
    let _there = forced_there(FAR, there);
    let kind = on(Some(FAR), &[far()]);
    let card = VendorId::Cursor.spec();
    (
        fork_route_on(Product::Cursor, None, ID, kind),
        card.draft_frame_for(kind).is_some(),
        Product::Cursor.terminal_with_on(Some(ID), &plan(), None, kind).expect("a screen"),
    )
}

#[test]
fn a_screen_on_another_computer_takes_the_words_of_the_program_there_and_not_of_the_one_here() {
    // This computer has the unified program and the other the older one: nothing of the unified one is put on what that computer runs.
    let (fork, boxed, line) = words_there(ProgramKind::Unified, ProgramKind::Legacy);
    assert_eq!(fork, None, "the older program has no word that forks");
    assert!(!boxed, "the older program draws no box");
    assert_eq!(line, format!("cursor-agent --mode plan --resume {ID}"));
    // The other way round: the older program here, and the unified one there.
    let (fork, boxed, line) = words_there(ProgramKind::Legacy, ProgramKind::Unified);
    assert_eq!(fork, Some(Route::ResumeFlag(vec!["--resume".into(), ID.into(), "--fork-session".into()])));
    assert!(boxed, "the unified program draws the box that Grok's card knows");
    assert_eq!(line, format!("cursor-agent --permission-mode plan --resume {ID}"));
}

#[test]
fn a_computer_that_has_said_nothing_is_read_as_the_older_program_and_never_as_this_one() {
    let _here = forced(ProgramKind::Unified);
    assert_eq!(on(Some(FAR), &[far()]), ProgramKind::Unknown, "nothing was said by the computer there");
    assert_eq!(on(Some("not in the settings"), &[far()]), ProgramKind::Unknown);
    // A Thread there is forked as the older program is, and this computer's own is untouched.
    assert_eq!(fork_route_on(Product::Cursor, None, ID, on(Some(FAR), &[far()])), None);
    assert!(fork_route(Product::Cursor, None, ID).is_some());
    // No computer named is this computer.
    assert_eq!(on(None, &[far()]), ProgramKind::Unified);
}

#[test]
fn what_the_answer_of_the_version_says_is_read_by_the_line_and_by_nothing_else() {
    let said = |code: i32, stdout: &str| kind_of_said(&crate::remote::Executed { code, stdout: stdout.to_string(), stderr: String::new() });
    assert_eq!(said(0, &format!("{UNIFIED_LINE}\n")), ProgramKind::Unified);
    assert_eq!(said(0, &format!("{LEGACY_LINE}\r\n")), ProgramKind::Legacy);
    // A login that prints words of its own first does not hide the program's line.
    assert_eq!(said(0, &format!("Welcome to devbox\n\n{UNIFIED_LINE}\n")), ProgramKind::Unified);
    for (code, stdout) in [(0, ""), (0, "Welcome to devbox\n"), (0, "grok 1.0.89 (28be5bb1bf65) [stable]\n"), (127, ""), (127, &format!("{UNIFIED_LINE}\n")[..]), (1, UNIFIED_LINE)] {
        assert_eq!(said(code, stdout), ProgramKind::Unknown, "{code}: {stdout:?}");
    }
}

/// A script in a folder of its own that stands in for ssh, and the file where it writes the words it was run with.
#[cfg(unix)]
fn stand_in(name: &str, body: &str) -> (std::path::PathBuf, std::path::PathBuf) {
    let dir = crate::testkit::scratch::fresh(name);
    let words = dir.join("words");
    let script = format!("#!/bin/sh\nfor word in \"$@\"; do printf '%s\\n' \"$word\"; done > '{}'\n{body}\n", words.display());
    (crate::testkit::stage::executable(&dir.join("ssh"), script), words)
}

#[cfg(unix)]
#[test]
fn a_computer_is_asked_by_ssh_for_the_version_of_the_agents_program_and_not_of_cursio() {
    let (ssh, words) = stand_in("kind-there-asked", &format!("echo '{UNIFIED_LINE}'"));
    let _through = crate::remote::program_in_test(ssh.to_str().expect("a path"));
    assert_eq!(ask_there(&far()), ProgramKind::Unified);
    let said = std::fs::read_to_string(&words).expect("the stand-in was run");
    assert!(said.contains("cursor-agent") && said.contains("--version"), "the program there is asked for its version: {said}");
    assert!(!said.contains("--stdio"), "Cursio there is not what is run: {said}");

    let (ssh, _) = stand_in("kind-there-older", &format!("echo '{LEGACY_LINE}'"));
    let _through = crate::remote::program_in_test(ssh.to_str().expect("a path"));
    assert_eq!(ask_there(&far()), ProgramKind::Legacy);
}

#[cfg(unix)]
#[test]
fn a_computer_that_is_not_reached_or_has_no_such_program_is_unknown_and_is_not_an_error() {
    // ssh itself ends with 255 where it could not connect; a shell that has no `cursor-agent` ends with 127.
    let (ssh, _) = stand_in("kind-there-refused", "echo 'ssh: connect to host devbox port 22: Connection refused' >&2\nexit 255");
    let _through = crate::remote::program_in_test(ssh.to_str().expect("a path"));
    assert_eq!(ask_there(&far()), ProgramKind::Unknown);
    let (ssh, _) = stand_in("kind-there-missing", "echo 'sh: 1: exec: cursor-agent: not found' >&2\nexit 127");
    let _through = crate::remote::program_in_test(ssh.to_str().expect("a path"));
    assert_eq!(ask_there(&far()), ProgramKind::Unknown);
}

#[test]
fn the_engine_of_a_thread_asks_for_the_line_where_it_runs_and_reads_it_as_the_window_does() {
    // In a test no program is asked and nothing is read from a file: `asked` is what `here` says, so the Thread of a computer where the unified program is forced asks by itself and any other does not.
    for (kind, asks) in [(ProgramKind::Unified, true), (ProgramKind::Legacy, false), (ProgramKind::Unknown, false)] {
        let _is = forced(kind);
        assert_eq!(asked(), kind);
        assert_eq!(asked().is_unified(), asks, "{kind:?}");
    }
}
