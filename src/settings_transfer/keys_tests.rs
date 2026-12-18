//! The shortcuts a file may carry: which commands, and how a key is said so that it means the same on a Mac and on Windows.

use super::allow::{Place, Why};
use super::keys::{self, Portable, SAFE_ACTIONS};
use super::{Platform, fixtures_tests as fixtures};
use crate::keymap::chord::Chord;
use crate::keymap::table;

fn chord(text: &str) -> Chord {
    Chord::parse(text).unwrap_or_else(|| panic!("{text} is a chord"))
}

fn settings(text: &str) -> toml::Table {
    text.parse().expect("the fixture is TOML")
}

#[test]
fn every_command_that_travels_is_one_whose_keys_a_person_may_change() {
    let mut seen: Vec<&str> = Vec::new();
    for id in SAFE_ACTIONS {
        let row = table::row_of(id).unwrap_or_else(|| panic!("{id} is no command of the keymap's table"));
        assert!(row.rebindable, "{id} cannot be given keys");
        assert!(!seen.contains(id), "{id} is in the list twice");
        seen.push(id);
        assert_eq!(keys::safe_id(id), Some(*id));
    }
    assert_eq!(keys::safe_id("quit"), None);
    assert_eq!(keys::safe_id("Next-Tab"), None, "an id is spelled as the table spells it");
    assert_eq!(keys::safe_id(""), None);
}

/// No command of the list sends a message, answers or decides for an agent, starts, stops, closes, ends, deletes or runs something, or changes what an agent is, costs or does. The list is read by
/// a person who adds to it, and this stops the cheapest mistake: a word of what a command does that is on the other side of the line.
#[test]
fn no_command_that_travels_sends_runs_ends_or_decides_anything() {
    let words = [
        "send", "run", "answer", "approve", "allow", "deny", "accept", "reject", "exec", "script", "shell", "launch", "spawn", "stop", "kill", "quit", "close", "delete", "remove", "archive", "commit",
        "push", "merge", "ask", "model", "thinking", "fast", "hand", "stage", "install", "import", "export", "sleep", "restart", "key", "mode", "permission",
    ];
    // Two modes of the view that decide nothing for an agent: the one that hides the chrome, and the one that moves a selection through the Terminal's text.
    let views = ["zen-mode", "copy-mode"];
    for id in SAFE_ACTIONS {
        for part in id.split('-') {
            assert!(!words.contains(&part) || views.contains(id), "{id} has the word {part}");
        }
        let row = table::row_of(id).unwrap();
        assert!(row.command.is_none() || !format!("{:?}", row.command).to_lowercase().contains("run"), "{id} runs something");
    }
}

#[test]
fn a_key_has_one_spelling() {
    for good in ["primary-t", "primary-shift-]", "control-alt-left", "alt-shift-d", "f6", "shift-f10", "primary--", "primary-shift-,", "primary-1", "primary-space", "primary-control-x", "a", "primary-alt-shift-enter"] {
        let key = Portable::parse(good).unwrap_or_else(|| panic!("{good} is a key"));
        assert_eq!(key.word(), good);
    }
    for bad in [
        "cmd-t", "ctrl-t", "Primary-t", "primary-T", "shift-primary-t", "primary-primary-t", "primary-", "", "primary", "primary-shift", "primary-ab", " primary-t", "primary-t ", "primary-t-t",
        "primary-shift-shift-t", "alt-cmd-t", "primary-cmd-t", "win-t", "primary-f99", "primary-t>primary-u", "prefix t", "double-cmd", "primary-shift-", "control-control-a", "alt-alt-a", "control-primary-x", "alt-primary-x",
    ] {
        assert_eq!(Portable::parse(bad), None, "{bad:?} should not be read");
    }
}

#[test]
fn a_key_is_said_by_its_modifiers_so_that_both_computers_read_it() {
    let mac = |text: &str| Portable::from_chord(&chord(text), Platform::Mac).unwrap().word();
    let pc = |text: &str| Portable::from_chord(&chord(text), Platform::Windows).unwrap().word();
    assert_eq!(mac("cmd-shift-]"), "primary-shift-]");
    assert_eq!(mac("alt-cmd-right"), "primary-alt-right");
    assert_eq!(mac("ctrl-a"), "control-a");
    assert_eq!(mac("ctrl-cmd-f"), "primary-control-f");
    assert_eq!(pc("ctrl-shift-]"), "primary-shift-]");
    assert_eq!(pc("alt-shift-d"), "alt-shift-d");
    assert_eq!(pc("ctrl-pagedown"), "primary-pagedown");
    // The Windows key has no twin, and is kept by the system.
    assert_eq!(Portable::from_chord(&chord("cmd-t"), Platform::Windows), Err(Why::NotOneKey));

    let key = |word: &str| Portable::parse(word).unwrap();
    assert_eq!(key("primary-shift-]").on(Platform::Mac).unwrap().unparse(), "cmd-shift-]");
    assert_eq!(key("primary-shift-]").on(Platform::Windows).unwrap().unparse(), "ctrl-shift-]");
    assert_eq!(key("control-a").on(Platform::Mac).unwrap().unparse(), "ctrl-a");
    assert_eq!(key("control-a").on(Platform::Windows).unwrap().unparse(), "ctrl-a");
    assert_eq!(key("alt-shift-d").on(Platform::Windows).unwrap().unparse(), "alt-shift-d");
    assert_eq!(key("primary-control-f").on(Platform::Mac).unwrap().unparse(), "ctrl-cmd-f");
    assert_eq!(key("primary-control-f").on(Platform::Windows), None, "two Controls on a PC are one: it cannot be said there");
    assert_eq!(key("f6").on(Platform::Windows).unwrap().unparse(), "f6");
}

#[test]
fn only_the_key_that_has_the_commands_changes_places_between_computers() {
    let key = |word: &str| Portable::parse(word).unwrap();
    assert!(key("primary-t").moves_a_modifier(Platform::Mac, Platform::Windows));
    assert!(key("primary-t").moves_a_modifier(Platform::Windows, Platform::Mac));
    assert!(!key("primary-t").moves_a_modifier(Platform::Mac, Platform::Mac));
    assert!(!key("primary-t").moves_a_modifier(Platform::Windows, Platform::Windows));
    assert!(!key("alt-shift-d").moves_a_modifier(Platform::Mac, Platform::Windows));
    assert!(!key("control-a").moves_a_modifier(Platform::Mac, Platform::Windows));
    assert!(!key("f6").moves_a_modifier(Platform::Windows, Platform::Mac));
}

/// A key that is said on one computer and read on the other and on the way back is the key it was.
#[test]
fn a_key_that_goes_over_and_back_is_the_key_it_was() {
    for text in ["cmd-shift-]", "alt-cmd-right", "cmd-1", "cmd--", "alt-shift-d", "shift-f10", "ctrl-a", "cmd-,"] {
        let mac = chord(text);
        let over = Portable::from_chord(&mac, Platform::Mac).unwrap().on(Platform::Windows).unwrap();
        let back = Portable::from_chord(&over, Platform::Windows).unwrap().on(Platform::Mac).unwrap();
        if mac.mods.ctrl && !mac.mods.cmd {
            // The Control key of a Mac has no twin: on Windows it is the key that has the commands, and so it comes back as Command.
            assert_eq!(back.unparse(), text.replace("ctrl-", "cmd-"), "{text}");
        } else {
            assert_eq!(back, mac, "{text}");
        }
    }
}

#[test]
fn the_keys_of_a_mac_are_carried_in_the_way_both_computers_read_and_the_rest_stay() {
    let (entries, left) = keys::from_settings(&settings(fixtures::MAC), Platform::Mac);
    let mut carried: Vec<(&str, Vec<String>)> = entries.iter().map(|entry| (entry.id, entry.chords.iter().map(Portable::word).collect())).collect();
    carried.sort();
    let say = |id: &'static str, words: &[&str]| (id, words.iter().map(|word| word.to_string()).collect::<Vec<_>>());
    assert_eq!(
        carried,
        [
            say("find-previous", &[]),
            say("next-tab", &["primary-shift-y"]),
            say("split-right", &["alt-shift-y"]),
            say("tab-1", &["alt-j"]),
        ]
    );
    let mut stays: Vec<(String, Why)> = left.iter().map(|one| (format!("{:?}", one.place), one.why)).collect();
    stays.sort_by(|a, b| a.0.cmp(&b.0));
    let named = |id: &str| format!("{:?}", Place::Named(id.to_string()));
    let expected = {
        let mut list = vec![
            (named("find"), Why::NotOneKey),
            (named("new-thread"), Why::NotOneKey),
            (named("quit"), Why::NotCarried),
            (named("send-ctrl-u"), Why::NotCarried),
            (named("zoom-pane"), Why::NotOneKey),
        ];
        list.sort_by(|a, b| a.0.cmp(&b.0));
        list
    };
    assert_eq!(stays, expected);
}

#[test]
fn the_keys_of_a_pc_are_carried_and_the_key_of_the_windows_key_stays() {
    let (entries, left) = keys::from_settings(&settings(fixtures::WINDOWS), Platform::Windows);
    let mut carried: Vec<(&str, Vec<String>)> = entries.iter().map(|entry| (entry.id, entry.chords.iter().map(Portable::word).collect())).collect();
    carried.sort();
    let say = |id: &'static str, words: &[&str]| (id, words.iter().map(|word| word.to_string()).collect::<Vec<_>>());
    assert_eq!(carried, [say("find-next", &["alt-l"]), say("next-tab", &["primary-shift-y", "alt-k"])]);
    assert_eq!(left.len(), 1);
    assert_eq!((left[0].place.clone(), left[0].why), (Place::Named("new-tab".into()), Why::NotOneKey));
}

#[test]
fn a_command_with_a_word_that_is_no_key_or_a_value_that_is_no_list_stays_whole() {
    let table = settings("[keys]\nnext-tab = [\"cmd-t\", \"nonsense words\"]\nprevious-tab = 3\nfind = [3]\nfind-next = { a = 1 }\ncopy = [\"cmd-c\", \"cmd-c\"]\ngo-back = [\"cmd-1\", \"cmd-2\", \"cmd-3\", \"cmd-4\", \"cmd-5\"]\n");
    let (entries, left) = keys::from_settings(&table, Platform::Mac);
    assert_eq!(entries.len(), 1, "{entries:?}");
    assert_eq!((entries[0].id, entries[0].chords.len()), ("copy", 1), "a key said twice is one, as the keymap reads it");
    let why = |id: &str| left.iter().find(|one| one.place == Place::Named(id.to_string())).map(|one| one.why);
    assert_eq!(why("next-tab"), Some(Why::NotOneKey));
    assert_eq!(why("previous-tab"), Some(Why::WrongKind));
    assert_eq!(why("find"), Some(Why::WrongKind));
    assert_eq!(why("find-next"), Some(Why::WrongKind));
    assert_eq!(why("go-back"), Some(Why::OutOfRange));
}

#[test]
fn a_config_without_keys_carries_none() {
    for text in ["", "theme = \"dark\"\n", "keys = 3\n", "[keys]\n"] {
        let (entries, left) = keys::from_settings(&settings(text), Platform::Mac);
        assert!(entries.is_empty() && left.is_empty(), "{text:?}");
    }
}
