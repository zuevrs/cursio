//! What the page of an agent must NEVER do, said as tests that fail the day it does (the owner chose the way that only reads, 2026-10-21; these tests were the sheet's and came here when
//! the sheet's body left, `agent_page_retire`): write a byte of any agent's files or make a folder for it, show the value of a key of a file, or hand the Mac a file that is not there.
//! The writes that the page does make (Codex's four keys, a pick of Cursio's own table) are `agent_page_starts`'s, with the proof that a press writes that key and no other. Each of
//! these is checked on every agent of the first screen, in a throwaway home (`agent_sheet::test_home`): no test reads the home of whoever runs it. The lines that read are behind the fold of the
//! page (More), which each of them opens.

use super::agent_page::{pick_open, the_page_at};
use super::agents_calm::press_into;
use super::welcome_settings::narrow;
use super::*;
use crate::testkit::agent_sheet::test_home::TestHome;
use crate::welcome::Agent;
use std::path::Path;

/// What the Mac was asked to open in this test's home, a line each (`files::opened` keeps the lines of the whole run, and a test's home has a name of its own, so only its lines are these).
fn asked_of_the_mac(home: &TestHome) -> Vec<String> {
    let home = home.home().to_string_lossy().into_owned();
    crate::files::opened().into_iter().filter(|line| line.contains(&home)).collect()
}

/// The controls of the page that only read: a line of what the agent has (a press opens Customize on that kind), the foot's command that is shown and put away, and the line that opens
/// the settings file as text. The head's buttons and the menus of the starts are not these: they start, install or write, and have their own tests.
fn reads(boxes: &Drawn) -> Vec<String> {
    boxes
        .0
        .keys()
        .filter(|name| {
            (name.starts_with("agent-page-has-") && !name.ends_with("-value") && !name.contains("-says")) || *name == "agent-page-command" || *name == "agent-page-open-file"
        })
        .cloned()
        .collect()
}

#[gpui_kit::test]
fn opening_and_pressing_what_reads_on_the_page_of_each_agent_writes_no_byte_and_makes_no_file_or_folder(cx: &mut TestAppContext) {
    let home = TestHome::of_all_seven("page-never");
    let before = home.snapshot();
    assert!(before.len() > 20 && before.values().all(|line| line.contains("changed 1000000000000000000")), "the fixture is as old as it was made: {before:#?}");
    let (_guard, handle, view) = the_page_at(cx, home.home(), &[], Config::default());
    narrow(cx, handle, 1000.0, 900.0);
    let mut pressed = 0;
    for agent in Agent::all() {
        let key = agent.spec().key;
        let boxes = pick_open(cx, handle, &view, key);
        assert!(boxes.has("agent-page-head"), "{key}: the page of the agent is drawn: {:?}", boxes.0.keys().collect::<Vec<_>>());
        for name in reads(&boxes) {
            press_into(cx, handle, &view, &name);
            pressed += 1;
        }
        assert!(drawn(cx, handle).has("agent-page-head"), "{key}: a press on a line that reads leaves the page where it was");
    }
    assert!(pressed >= Agent::all().len(), "every agent has at least one line to press, or this proves nothing: {pressed}");
    assert_eq!(home.snapshot(), before, "a file or a folder of the home was written, made or taken away");
    // What the Mac was asked to open is the files that were read, as text (`-t`), and nothing made for the purpose.
    let asked = asked_of_the_mac(&home);
    assert!(!asked.is_empty(), "the lines that open a file were pressed");
    for line in &asked {
        let path = line.strip_prefix("-t ").unwrap_or_else(|| panic!("{line} is not a file asked for as text"));
        assert!(Path::new(path).exists(), "the Mac was asked to open {line}, which is not there");
    }
}

#[gpui_kit::test]
fn the_page_of_an_agent_that_has_left_nothing_on_this_computer_makes_nothing_for_it_and_has_no_line_that_opens_a_file(cx: &mut TestAppContext) {
    let home = TestHome::new("page-never-bare");
    let before = home.snapshot();
    assert_eq!(before.keys().collect::<Vec<_>>(), ["project"], "the home has the project folder and nothing else");
    let (_guard, handle, view) = the_page_at(cx, home.home(), &[], Config::default());
    narrow(cx, handle, 1000.0, 900.0);
    for agent in Agent::all() {
        let key = agent.spec().key;
        let boxes = pick_open(cx, handle, &view, key);
        assert!(!boxes.has("agent-page-open-file"), "{key}: there is no file, so no line opens one: {:?}", boxes.0.keys().collect::<Vec<_>>());
        for name in reads(&boxes) {
            press_into(cx, handle, &view, &name);
        }
        assert!(drawn(cx, handle).has("agent-page-head"), "{key}: the page stays where it was");
    }
    assert_eq!(asked_of_the_mac(&home), Vec::<String>::new(), "the Mac was asked to open nothing");
    assert_eq!(home.snapshot(), before, "no folder of an agent was made, and no file");
}

#[gpui_kit::test]
fn a_key_that_a_file_holds_reaches_neither_what_the_page_says_nor_the_names_of_what_it_draws(cx: &mut TestAppContext) {
    // The fixture's files hold fake secrets under `env` and `authInfo` (and a person's address): the page names keys and counts what there is, and says no value of a secret.
    let home = TestHome::of_all_seven("page-secret");
    let (_guard, handle, view) = the_page_at(cx, home.home(), &[], Config::default());
    narrow(cx, handle, 1000.0, 900.0);
    for agent in Agent::all() {
        let key = agent.spec().key;
        let boxes = pick_open(cx, handle, &view, key);
        let report = said(cx, &view);
        assert!(!report.contains("FAKE-SECRET-VALUE"), "{key}: a secret is in what the page says:\n{report}");
        for name in boxes.0.keys() {
            assert!(!name.contains("FAKE-SECRET-VALUE"), "{key}: a secret is in the name of {name}");
        }
    }
}

#[gpui_kit::test]
fn the_line_that_opens_the_settings_file_asks_the_mac_for_that_file_as_text_and_leaves_the_page_where_it_is(cx: &mut TestAppContext) {
    let home = TestHome::of_all_seven("page-open-file");
    let (_guard, handle, view) = the_page_at(cx, home.home(), &[], Config::default());
    narrow(cx, handle, 1000.0, 900.0);
    // The six agents whose settings file the fixture lays, and where it is.
    let files = [
        ("claude", ".claude/settings.json"),
        ("codex", ".codex/config.toml"),
        ("cursor", ".cursor/cli-config.json"),
        ("opencode", ".config/opencode/opencode.json"),
        ("pi", ".pi/agent/settings.json"),
        ("gemini", ".gemini/settings.json"),
    ];
    for (key, rel) in files {
        let before = asked_of_the_mac(&home).len();
        let boxes = pick_open(cx, handle, &view, key);
        assert!(boxes.has("agent-page-open-file"), "{key}: its file is there, and the page has the line that opens it: {:?}", boxes.0.keys().collect::<Vec<_>>());
        press_into(cx, handle, &view, "agent-page-open-file");
        let asked = asked_of_the_mac(&home);
        assert_eq!(asked.len(), before + 1, "{key}: one press, one ask of the Mac: {asked:?}");
        assert_eq!(asked.last().cloned(), Some(format!("-t {}", home.path(rel).display())), "{key}: the file as text, and no other");
        assert!(drawn(cx, handle).has("agent-page-head"), "{key}: the page stays where it was");
    }
}
