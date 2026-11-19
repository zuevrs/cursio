//! A window whose data folder is not the person's own (a trial: `CURSIO_HOME` is a folder of its own) shares the person's HOME, and so the folders of their agents, with the Cursio that
//! the person uses (b2362, part a). It only SHOWS how an agent stands there and never writes a link, a hook or a folder into them: what a trial window put in `~/.claude/skills` pointed into
//! a library that is gone when the trial's folder is. The world of these tests is a private data folder and a scratch home (`Places::trial_under`), and what is looked at is every path
//! under that home before and after.

use super::agents_page::{self, Places};
use crate::library::Agent as Who;
use crate::testkit::scratch::Scratch;
use crate::welcome::{Agent, Standing};
use std::path::Path;

/// Every path under `root` and what it is (a file, a folder, a link), in order.
fn tree(root: &Path) -> Vec<String> {
    fn walk(dir: &Path, root: &Path, out: &mut Vec<String>) {
        let Ok(entries) = std::fs::read_dir(dir) else { return };
        for entry in entries.flatten() {
            let path = entry.path();
            let kind = match std::fs::symlink_metadata(&path) {
                Ok(meta) if meta.file_type().is_symlink() => "link",
                Ok(meta) if meta.is_dir() => "folder",
                Ok(_) => "file",
                Err(_) => "gone",
            };
            out.push(format!("{kind} {}", path.strip_prefix(root).unwrap_or(&path).display()));
            if kind == "folder" {
                walk(&path, root, out);
            }
        }
    }
    let mut out = Vec::new();
    walk(root, root, &mut out);
    out.sort();
    out
}

#[test]
fn a_window_with_a_data_folder_of_its_own_writes_nothing_in_the_folders_of_the_agents_and_says_so() {
    let (data, home) = (Scratch::new("trial-data"), Scratch::new("trial-home"));
    data.create();
    home.create();
    let trial = Places::trial_under(data.path(), home.path());
    // Claude Code has made its folder, and Codex has not: a Set up would make it, to put the link in it.
    std::fs::create_dir_all(trial.folders.folder(Who::Claude)).unwrap();
    let before = tree(home.path());
    for agent in [Agent::Claude, Agent::Codex] {
        for remove in [false, true] {
            let said = agents_page::change(&trial, agent, remove);
            assert!(!said.is_empty(), "it says that it left the folders as they are, for {agent:?} (take out: {remove})");
            assert_eq!(tree(home.path()), before, "nothing was written in the folders of the agents, for {agent:?} (take out: {remove}): {said:?}");
        }
        let said = agents_page::change_hooks_only(&trial, agent);
        assert!(!said.is_empty(), "the button of the hooks says it too, for {agent:?}");
        assert_eq!(tree(home.path()), before, "no hook was written, for {agent:?}: {said:?}");
    }
}

#[test]
fn a_data_folder_is_the_persons_own_when_it_is_the_same_folder_however_it_is_spelled_and_another_is_not() {
    let (one, other) = (Scratch::new("same-data-one"), Scratch::new("same-data-other"));
    one.create();
    other.create();
    assert!(agents_page::same_folder(one.path(), one.path()));
    assert!(agents_page::same_folder(&one.path().join("."), one.path()), "a folder written with a dot in it is the same");
    assert!(!agents_page::same_folder(one.path(), other.path()), "another folder is another");
    // A folder that is not made yet (the person's own data folder, before the first run) is told by how it is written.
    let (not_yet, elsewhere) = (one.path().join("not-yet"), one.path().join("elsewhere"));
    assert!(agents_page::same_folder(&not_yet, &not_yet));
    assert!(!agents_page::same_folder(&not_yet, &elsewhere));
    // Windows does not tell `C:\Users\Me` from `c:/users/me`, and neither does the window of a person whose `CURSIO_HOME` says the folder the other way round.
    let upper = not_yet.to_string_lossy().to_uppercase();
    assert_eq!(agents_page::same_folder(&not_yet, Path::new(&upper)), cfg!(windows), "the case of the spelling counts only where the system's own folders do not tell it: {upper}");
    if cfg!(windows) {
        let slashed = not_yet.to_string_lossy().replace('\\', "/");
        assert!(agents_page::same_folder(&not_yet, Path::new(&slashed)), "and the slash: {slashed}");
    }
}

/// b2732: two spellings of one folder are one by the rule that the rest of the program uses (`os_fs::same_place`), which does not tell the capitals of any alphabet apart on Windows
/// (a folder called `Работа`) and does not count a separator at the end.
#[test]
fn a_data_folder_is_the_same_folder_on_windows_for_a_capital_of_another_alphabet_and_a_separator_at_the_end_and_another_on_a_mac() {
    let scratch = Scratch::new("same-data-spelling");
    scratch.create();
    let not_yet = scratch.path().join("\u{420}\u{430}\u{431}\u{43e}\u{442}\u{430}");
    let upper = not_yet.to_string_lossy().to_uppercase();
    assert_eq!(agents_page::same_folder(&not_yet, Path::new(&upper)), cfg!(windows), "the capitals of the name of a folder, in another alphabet: {upper}");
    let ended = format!("{}{}", not_yet.to_string_lossy(), std::path::MAIN_SEPARATOR);
    assert!(agents_page::same_folder(&not_yet, Path::new(&ended)), "a separator at the end is no folder: {ended}");
    let other = scratch.path().join("\u{420}\u{430}\u{431}\u{43e}\u{442}\u{430}2");
    assert!(!agents_page::same_folder(&not_yet, &other), "another name is another folder");
}

#[test]
fn a_window_with_a_data_folder_of_its_own_shows_how_an_agent_stands_and_takes_nothing_out_of_it() {
    let (data, home) = (Scratch::new("trial-data"), Scratch::new("trial-home"));
    data.create();
    home.create();
    // The Cursio of the person sets Claude Code up, as its window does in its own world: that is the control, the same call writes where the window is the person's own.
    let own = Places::under(home.path());
    let said = agents_page::change_hooks_only(&own, Agent::Claude);
    assert!(said.is_empty(), "{said:?}");
    let written = tree(home.path());
    assert!(!written.is_empty(), "the person's own window writes the hooks of Claude Code");
    // The trial window reads what is there as it is.
    let trial = Places::trial_under(data.path(), home.path());
    let shown = trial.look(Agent::Claude);
    assert_eq!(shown, own.look(Agent::Claude), "it shows what the files say");
    assert!(!matches!(shown.hooks, None | Some(Standing::Absent | Standing::Open)), "the hooks that the person's window wrote are shown as in: {shown:?}");
    // And what is in is left in.
    agents_page::change(&trial, Agent::Claude, true);
    assert_eq!(tree(home.path()), written, "taking out is a thing that a trial window does not do either");
    assert_eq!(trial.look(Agent::Claude), shown);
}
