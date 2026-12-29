//! What `cursio mcp install`, `uninstall` and `config` do with words that ask for the screen's tools where the system has none (Windows: each of them is `cursio screen`, which is refused there). Putting them
//! on an agent's list, or printing the lines for a list that a person writes by hand, is refused in words that say why, before anything is written or printed, and no other tools are put in their place. `--all` is
//! what the system has. Taking tools off is let be. The system is a value (`windows`), since a test is never run as Windows (`win_help::here`); nothing here starts an agent's program or reads a list of any.

use super::*;

fn words(items: &[&str]) -> Vec<String> {
    items.iter().map(|item| item.to_string()).collect()
}

/// What `--all` is written as on Windows, and on the other systems.
const WINDOWS_ALL: [&str; 5] = ["--panes", "--browser", "--project", "--publish", "--plugins"];
const EVERY_GROUP: [&str; 6] = ["--panes", "--browser", "--screen", "--project", "--publish", "--plugins"];

#[test]
fn putting_the_screen_on_a_list_is_refused_on_windows_with_the_reason_and_is_taken_elsewhere() {
    for said in [
        &["--screen"][..],
        &["claude", "--screen"],
        &["--screen-only", "Notes"],
        &["codex", "--screen-only=Notes,Safari", "--dry-run"],
        &["--scope", "screen"],
        &["--scope", "read,screen"],
        &["--tools=screen"],
        &["all", "--screen", "--read-only"],
        &["--all", "--screen-only", "Notes"],
    ] {
        let refused = read_on(&words(said), false, true).err().unwrap_or_else(|| panic!("{said:?} is taken, and would be told as put on the list"));
        assert!(refused.contains("not available on Windows") && refused.contains("leave out --screen"), "{said:?}: {refused}");
        assert!(read_on(&words(said), false, false).is_ok(), "{said:?} is taken where the screen is served");
    }
}

#[test]
fn taking_tools_off_is_let_through_on_windows_whatever_the_words_say() {
    for said in [&["claude", "--screen"][..], &["--scope", "screen"], &["--screen-only", "Notes"], &["all"]] {
        let asked = read_on(&words(said), true, true).unwrap_or_else(|why| panic!("{said:?} is refused when taking off: {why}"));
        assert!(!asked.agents.is_empty(), "{said:?}");
    }
}

#[test]
fn the_words_that_ask_for_nothing_of_the_screen_are_taken_on_windows_as_they_are_elsewhere() {
    for said in [
        &[][..],
        &["claude"],
        &["--dry-run"],
        &["codex", "--read-only"],
        &["--panes"],
        &["--browser", "--profile", "work"],
        &["--scope", "read"],
        &["--scope", "panes,browser,git"],
        &["--tools=read"],
        &["--project", "--publish"],
        &["all", "--dry-run"],
    ] {
        let on_windows = read_on(&words(said), false, true).unwrap_or_else(|why| panic!("{said:?} is refused on Windows: {why}"));
        let elsewhere = read_on(&words(said), false, false).unwrap_or_else(|why| panic!("{said:?} is refused: {why}"));
        assert_eq!(on_windows.serve, elsewhere.serve, "{said:?}");
        assert_eq!((on_windows.agents, on_windows.all, on_windows.dry), (elsewhere.agents, elsewhere.all, elsewhere.dry), "{said:?}");
    }
}

#[test]
fn all_is_written_as_the_tools_that_the_system_has() {
    for said in [&["--all"][..], &["--scope", "all"], &["--tools=all"], &["claude", "--all"]] {
        let on_windows = read_on(&words(said), false, true).unwrap_or_else(|why| panic!("{said:?}: {why}"));
        assert_eq!(on_windows.serve, words(&WINDOWS_ALL), "{said:?}");
        let elsewhere = read_on(&words(said), false, false).unwrap_or_else(|why| panic!("{said:?}: {why}"));
        assert_eq!(elsewhere.serve, words(&EVERY_GROUP), "{said:?}");
    }
}

#[test]
fn a_refused_install_leaves_nothing_behind_and_the_corrected_one_is_taken_for_the_same_agent() {
    let first = words(&["claude", "--screen", "--read-only"]);
    let refused = read_on(&first, false, true).err().expect("the screen is refused on Windows");
    for (corrected, serve) in [
        (&["claude", "--read-only"][..], &["--read-only"][..]),
        (&["claude", "--scope", "read"], &["--read-only"]),
        (&["claude", "--all", "--read-only"], &["--panes", "--browser", "--project", "--publish", "--plugins", "--read-only"]),
    ] {
        let asked = read_on(&words(corrected), false, true).unwrap_or_else(|why| panic!("{corrected:?} is refused: {why}"));
        assert_eq!(asked.agents, vec![Agent::Claude], "{corrected:?}");
        assert!(!asked.all && !asked.dry, "{corrected:?}");
        assert_eq!(asked.serve, words(serve), "{corrected:?}");
    }
    // What was refused is refused again in the same words, and is not a thing that the corrected words changed.
    assert_eq!(read_on(&first, false, true).err(), Some(refused));
}

#[test]
fn words_that_are_wrongly_said_are_told_alike_on_both_systems_for_putting_on_and_for_taking_off() {
    for said in [
        &["--scope"][..],
        &["--tools"],
        &["--screen-only"],
        &["--profile"],
        &["--scope", ""],
        &["--scope", "everything"],
        &["--screen-only", ""],
        &["--screen-only", "--read-only"],
        &["nonsense"],
        &["claude", "--nonsense"],
        &["--scope", "none,screen"],
    ] {
        for remove in [false, true] {
            let on_windows = read_on(&words(said), remove, true).err();
            assert!(on_windows.is_some(), "{said:?} is taken (taking off: {remove})");
            assert_eq!(on_windows, read_on(&words(said), remove, false).err(), "{said:?} (taking off: {remove})");
        }
    }
}

#[test]
fn the_lines_for_an_agent_that_is_set_up_by_hand_are_not_printed_for_tools_that_windows_lacks() {
    for said in [&["--screen"][..], &["--screen-only", "Notes"], &["--scope", "screen"], &["--read-only", "--screen"]] {
        let refused = config_options_on(&words(said), true).err().unwrap_or_else(|| panic!("{said:?} would be printed"));
        assert!(refused.contains("not available on Windows"), "{said:?}: {refused}");
        assert!(config_options_on(&words(said), false).is_ok(), "{said:?} is printed where the screen is served");
    }
    let all = config_options_on(&words(&["--all"]), true).expect("`--all` is taken");
    assert_eq!(all.words(), words(&WINDOWS_ALL));
    assert!(config_options_on(&[], true).expect("no word is taken").words().is_empty());
    assert!(config_options_on(&words(&["--scope", "everything"]), true).is_err());
}
