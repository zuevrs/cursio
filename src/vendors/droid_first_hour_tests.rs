//! What a person needs of Droid in its first hour (`droid.rs`): the line that gets it, what is typed to sign in, what the first screen says and what Continue does for it. Its
//! page gives one install line and the variable `FACTORY_API_KEY` for a key; Cursio shows the line, types the program for the person to send, and neither reads nor writes the key.

use super::*;
use crate::firstrun::{Probe, Row};
use crate::welcome::plan::{Dot, plan};
use crate::welcome::{Agent, Standing};

fn droid() -> &'static VendorSpec {
    by_key("droid").expect("Droid has a card").spec()
}

fn agent() -> Agent {
    Agent::of_program("droid").expect("the first screen has Droid")
}

/// Droid as the first run found it: here or not, and no word of whether it is signed in (it cannot say).
fn row(here: bool) -> Row {
    Row {
        agent: agent(),
        here,
        program: here.then(|| std::path::PathBuf::from("/stand-in")),
        probe: Probe::Answered { version: Some("1.0".into()), signed_in: None },
        hooks: if here { Standing::Open } else { Standing::Absent },
        place: String::new(),
    }
}

#[test]
fn droid_is_got_with_the_one_line_of_its_page_and_signs_in_by_its_own_program() {
    let spec = droid();
    let lines: Vec<(&str, &str)> = spec.install.iter().map(|way| (way.label, way.line)).collect();
    assert_eq!(lines, [("curl", "curl -fsSL https://app.factory.ai/cli | sh")]);
    assert_eq!(spec.sign_in, "droid", "no saved page names a command for a login: the program's own first screen asks");
    // Mended to the new fact (the real Droid 1.17.0, 2026-11-21): `droid --version` printed `1.17.0`, so the card names the flag; it was none while no page and no look had one.
    assert_eq!(spec.version_args, Some(&["--version"][..]), "`droid --version` printed `1.17.0` on the real program");
    assert!(spec.known_bad.is_empty(), "no version of it was seen not to work");
}

#[test]
fn the_first_screen_and_the_agents_page_show_that_line_and_type_that_sign_in_and_the_key_is_words_only() {
    let agent = agent();
    assert_eq!(crate::firstrun::sign_in_line(agent), "droid");
    // On Windows no line is shown: the card says where to look (`droid_windows_tests`).
    if !cfg!(windows) {
        assert_eq!(crate::firstrun::install_line(agent), Some("curl -fsSL https://app.factory.ai/cli | sh"));
    }
    // Mended to the new fact (b4745): its program is what is typed and it stays open, so the note says that it is quit.
    let note = crate::firstrun::sign_in_note(agent);
    assert!(note.starts_with("It asks how to sign in on its first screen") && note.contains("then quit it"), "its program is what is typed, and it stays open: {note}");
    let page = crate::catalogue::builtin();
    let entry = page.iter().find(|entry| entry.name == "Droid").expect("the Agents page lists Droid");
    assert!(entry.auth.contains(&crate::catalogue::AuthHint::Terminal("droid".to_string())), "{:?}", entry.auth);
    // The key of its page is a line of words for the person: the card checks no file and no variable for it (`first_screen.signed_in`).
    assert!(entry.auth.contains(&crate::catalogue::AuthHint::EnvVar("FACTORY_API_KEY".to_string())), "{:?}", entry.auth);
    let check = droid().first_screen.signed_in;
    assert!(check.files.is_empty() && check.vars.is_empty() && check.command.is_none(), "Cursio neither reads nor writes the key: {check:?}");
}

#[test]
fn droid_is_found_where_its_program_is_and_continue_writes_its_hooks() {
    // Mended to the new fact (b4738): the program is here and nothing says whether Droid is signed in, so the first screen says `Found`, not `Ready`; it is served all the same.
    assert_eq!(Dot::of_row(&row(true)), Dot::Found, "its program is here and it cannot say it is signed out");
    assert_eq!(Dot::of_row(&row(false)), Dot::NotInstalled);
    // Mended to the new fact (the real Droid 1.17.0, `droid_hooks_tests`): its card has hooks now, so Continue has something to write for it and a ready Droid is in the plan. The pin said that its
    // card named no hooks and that it says nothing of itself, so that it had no row in the plan; a Droid that is not installed is still never written to.
    assert!(droid().hooks.is_some() && !droid().first_screen.tells_by_itself);
    assert_eq!(plan(&[row(true)], true).agents(), [agent()], "a ready Droid is given its hooks");
    assert!(plan(&[row(false)], true).agents().is_empty(), "one that is not installed is never written to");
    let with_pi = plan(&[row(true), Row { agent: Agent::of_program("pi").unwrap(), ..row(true) }], true);
    assert_eq!(with_pi.agents(), [agent(), Agent::of_program("pi").unwrap()], "the agents that can be given something are in it, in the order of the rows");
}
