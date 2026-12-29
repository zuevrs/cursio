//! The two names of one program: where `cursor-agent` and `grok` are one file (Grok Build's updater links both to it), the window lists that program once, under Grok. Logic only: the
//! computer's two names are what a test says (`forced_twins`), and the only files looked at are those the test makes in a folder of its own. No agent runs.

use super::forced_twins;
// Only the test of two names that are one file reads it, and that one makes links (`cfg(unix)`).
#[cfg(unix)]
use super::same_file;
use crate::agents::{self, Agent};
use crate::catalogue::{self, Entry};
use crate::config::Config;
use std::collections::HashSet;

fn entry_of(name: &str) -> Entry {
    catalogue::builtin().into_iter().find(|entry| entry.name == name).unwrap_or_else(|| panic!("the catalogue has {name}"))
}

fn names(list: &[Agent]) -> Vec<&str> {
    list.iter().map(|agent| agent.name.as_str()).collect()
}

#[cfg(unix)]
#[test]
fn two_names_are_one_file_when_the_links_between_them_lead_to_the_same_place_and_not_when_they_are_a_copy_or_are_missing() {
    let dir = std::env::temp_dir().join(format!("cursio-fold-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let real = dir.join("agent-host");
    std::fs::write(&real, "one program").unwrap();
    // `~/.local/bin/grok` and `cursor-agent` led to `~/.grok/bin/agent-host`, which led on to the file in `downloads/`: two links, one of them through another.
    let grok = dir.join("grok");
    let cursor = dir.join("cursor-agent");
    std::os::unix::fs::symlink(&real, &grok).unwrap();
    std::os::unix::fs::symlink(&grok, &cursor).unwrap();
    assert!(same_file(&grok, &cursor));
    assert!(same_file(&cursor, &real));
    // A copy with the same bytes is another file: two programs that were installed twice are two programs.
    let copy = dir.join("copy");
    std::fs::write(&copy, "one program").unwrap();
    assert!(!same_file(&copy, &real));
    // A name that leads nowhere is no file, and two of them are not one.
    let gone = dir.join("gone");
    std::os::unix::fs::symlink(dir.join("nowhere"), &gone).unwrap();
    assert!(!same_file(&gone, &gone));
    assert!(!same_file(&dir.join("never-made"), &real));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn only_cursor_agents_own_entry_is_folded_and_only_where_the_two_names_are_one_file() {
    let (cursor, grok, codex) = (entry_of("Cursor Agent"), entry_of("Grok Build"), entry_of("Codex"));
    for entry in [&cursor, &grok, &codex] {
        assert!(!catalogue::is_folded(entry), "two files, or nothing known of them: nothing is folded ({})", entry.name);
    }
    {
        let _same = forced_twins(true);
        assert!(catalogue::is_folded(&cursor));
        assert!(!catalogue::is_folded(&grok), "the survivor");
        assert!(!catalogue::is_folded(&codex));
        // An agent of the person's own that runs the same program is theirs and is never folded.
        assert!(!catalogue::is_folded(&Entry { own: true, ..cursor.clone() }));
    }
    let _two = forced_twins(false);
    assert!(!catalogue::is_folded(&cursor));
}

#[test]
fn the_agents_that_are_offered_have_one_of_the_two_names_and_a_window_on_another_computer_has_both() {
    let candidates = agents::candidates(&Config::default());
    let found: HashSet<String> = ["cursor-agent", "grok", "codex"].iter().map(|word| word.to_string()).collect();
    let offered = |local: bool| names(&agents::available(&candidates, &found, local)).iter().map(|name| name.to_string()).collect::<Vec<_>>();
    let has = |list: &[String], name: &str| list.iter().any(|one| one == name);
    let both = offered(true);
    assert!(has(&both, "Cursor Agent") && has(&both, "Grok Build") && has(&both, "Codex"), "two files: {both:?}");
    let _same = forced_twins(true);
    let one = offered(true);
    assert!(!has(&one, "Cursor Agent") && has(&one, "Grok Build") && has(&one, "Codex"), "one file: {one:?}");
    // The files that were looked at are this Mac's: another computer's window lists what that computer has.
    let there = offered(false);
    assert!(has(&there, "Cursor Agent") && has(&there, "Grok Build"), "{there:?}");
}

#[test]
fn an_agent_of_the_persons_own_that_is_named_like_cursors_is_offered_whatever_the_two_names_are() {
    let config = Config::parse("[[agents]]\nname = \"Cursor Agent\"\ncommand = \"cursor-agent --model x\"\n").unwrap();
    let candidates = agents::candidates(&config);
    let found: HashSet<String> = ["cursor-agent", "grok"].iter().map(|word| word.to_string()).collect();
    let _same = forced_twins(true);
    let offered = agents::available(&candidates, &found, true);
    assert!(names(&offered).contains(&"Cursor Agent"), "{:?}", names(&offered));
}
