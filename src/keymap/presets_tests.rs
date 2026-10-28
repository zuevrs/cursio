//! The presets of keys (`presets.rs`): that the data is well made, that a preset only adds keys, that a key another command has is not taken, that
//! applying a preset twice changes nothing, that the page can say which preset the keys are, and what it says before one is applied.

use super::chord::Chord;
use super::edit::{self, Token};
use super::presets::{self, ALL, CURSIO, GHOSTTY, KITTY, Plan};
use super::table::{ROWS, row_of};
use crate::config::{Config, KeysConfig};
use crate::config_edit::{self, Pick};

fn words(tokens: &[Token]) -> Vec<String> {
    tokens.iter().map(Token::unparse).collect()
}

fn keys(rows: &[(&str, &[&str])]) -> KeysConfig {
    KeysConfig { rows: rows.iter().map(|(id, list)| (id.to_string(), list.iter().map(|word| word.to_string()).collect())).collect(), ..KeysConfig::default() }
}

/// The keys after a plan is applied the way the window writes it: the rows it names are set or taken out, and a restore takes the table out.
fn after(plan: &Plan, now: &KeysConfig) -> KeysConfig {
    let mut next = now.clone();
    if plan.restore {
        next.rows.clear();
    }
    for (id, list) in &plan.rows {
        match list {
            Some(list) => {
                next.rows.insert(id.to_string(), list.clone());
            }
            None => {
                next.rows.remove(*id);
            }
        }
    }
    next
}

fn gained(plan: &Plan, id: &str) -> Vec<String> {
    plan.moves.iter().find(|one| one.row.id == id).map(|one| words(&one.gained)).unwrap_or_default()
}

#[test]
fn every_row_of_every_preset_is_a_command_that_can_be_changed_with_keys_written_as_the_keymap_writes_them() {
    let mut ids: Vec<&str> = Vec::new();
    for preset in ALL {
        let mut seen: Vec<&str> = Vec::new();
        for (id, chords) in preset.rows {
            let row = row_of(id).unwrap_or_else(|| panic!("{}: {id} is not a command", preset.name));
            assert!(row.rebindable, "{}: {id} cannot be changed", preset.name);
            assert!(!seen.contains(id), "{}: {id} is there twice", preset.name);
            seen.push(id);
            assert!(!chords.is_empty(), "{}: {id} has no key", preset.name);
            for (at, word) in chords.iter().enumerate() {
                let chord = Chord::parse(word).unwrap_or_else(|| panic!("{}: {id}: {word} is no key", preset.name));
                assert_eq!(&chord.unparse(), word, "{}: {id}: {word} is written another way by the keymap", preset.name);
                assert!(!chords[..at].contains(word), "{}: {id}: {word} is there twice", preset.name);
            }
        }
        assert!(!preset.name.is_empty() && !preset.source.is_empty(), "{} says where its keys are from", preset.id);
        assert!(!ids.contains(&preset.id), "{} is a preset twice", preset.id);
        ids.push(preset.id);
    }
    assert_eq!(ids, ["cursio", "ghostty", "kitty"]);
    assert_eq!(presets::by_id("kitty").map(|preset| preset.name), Some("kitty"));
    assert!(presets::by_id("emacs").is_none());
}

#[test]
fn ghostty_changes_one_command_because_cursio_already_has_its_keys() {
    let plan = presets::plan(&GHOSTTY, &KeysConfig::default());
    assert_eq!(plan.moves.iter().map(|one| one.row.id).collect::<Vec<_>>(), ["close-tab"]);
    assert_eq!(gained(&plan, "close-tab"), ["alt-cmd-w"]);
    assert!(plan.left.is_empty(), "{:?}", plan.left.iter().map(|one| (one.row.id, one.token.unparse(), one.other.id)).collect::<Vec<_>>());
    assert_eq!(plan.same, GHOSTTY.rows.len() - 1, "every other command already has what Ghostty has for it");
    let rebindable = ROWS.iter().filter(|row| row.rebindable).count();
    assert_eq!(plan.kept, rebindable - GHOSTTY.rows.len());
    assert_eq!(plan.rows, [("close-tab", Some(words_of(&["cmd-shift-w", "alt-cmd-w"])))], "the whole list of the command is written, the key it had first");
}

fn words_of(list: &[&str]) -> Vec<String> {
    list.iter().map(|word| word.to_string()).collect()
}

#[test]
fn kitty_adds_its_keys_and_does_not_take_command_w_from_close_pane() {
    let plan = presets::plan(&KITTY, &KeysConfig::default());
    for (id, key) in [
        ("copy", "ctrl-shift-c"),
        ("paste", "ctrl-shift-v"),
        ("new-tab", "ctrl-shift-t"),
        ("close-tab", "ctrl-shift-q"),
        ("close-pane", "ctrl-shift-w"),
        ("next-tab", "ctrl-shift-right"),
        ("previous-tab", "ctrl-shift-left"),
        ("next-pane", "ctrl-shift-]"),
        ("previous-pane", "ctrl-shift-["),
        ("bigger-text", "ctrl-shift-="),
        ("smaller-text", "ctrl-shift--"),
        ("actual-text-size", "ctrl-shift-backspace"),
    ] {
        assert_eq!(gained(&plan, id), [key], "{id}");
    }
    assert_eq!(plan.moves.len(), 12, "{:?}", plan.moves.iter().map(|one| one.row.id).collect::<Vec<_>>());
    // kitty closes a tab with Command W, which is Close pane's here: it is not taken, and the plan says so.
    assert_eq!(plan.left.iter().map(|one| (one.row.id, one.token.unparse(), one.other.id)).collect::<Vec<_>>(), [("close-tab", "cmd-w".to_string(), "close-pane")]);
    // And the keys it has that Cursio has already (move tab, the tab keys, Command C) are not changes.
    assert!(!plan.moves.iter().any(|one| matches!(one.row.id, "move-tab-left" | "move-tab-right")));
    // The whole thing leaves no two commands on one key.
    let next = after(&plan, &KeysConfig::default());
    assert!(edit::clashes(&next).is_empty(), "{:?}", edit::problems(&next));
}

#[test]
fn a_preset_only_adds_the_keys_a_command_had_stay_first_and_in_their_order() {
    let customs = [
        KeysConfig::default(),
        keys(&[("new-tab", &["cmd-shift-x"]), ("copy", &[]), ("next-tab", &["ctrl-tab", "cmd-shift-]", "alt-cmd-j"])]),
    ];
    for now in &customs {
        for preset in [&GHOSTTY, &KITTY] {
            let plan = presets::plan(preset, now);
            for one in &plan.moves {
                let before = edit::tokens_of(one.row, now);
                let next = edit::tokens_of(one.row, &after(&plan, now));
                assert_eq!(&next[..before.len()], before.as_slice(), "{}: {} keeps what it had, in its order", preset.name, one.row.id);
                assert_eq!(&next[before.len()..], one.gained.as_slice(), "{}: {}", preset.name, one.row.id);
                assert!(one.lost.is_empty());
            }
        }
    }
}

#[test]
fn applying_a_preset_twice_changes_nothing_the_second_time() {
    for preset in [&GHOSTTY, &KITTY] {
        let first = presets::plan(preset, &KeysConfig::default());
        let now = after(&first, &KeysConfig::default());
        let second = presets::plan(preset, &now);
        assert!(second.moves.is_empty() && second.rows.is_empty(), "{}: {:?}", preset.name, second.moves.iter().map(|one| one.row.id).collect::<Vec<_>>());
        assert_eq!(after(&second, &now), now);
    }
}

#[test]
fn a_key_that_another_command_has_is_not_given_and_the_plan_says_which_has_it() {
    // A person gave Split down the key that kitty has for Close pane.
    let now = keys(&[("split-down", &["ctrl-shift-w"])]);
    let plan = presets::plan(&KITTY, &now);
    assert!(gained(&plan, "close-pane").is_empty(), "the key is not taken from Split down");
    let left: Vec<(&str, String, &str)> = plan.left.iter().map(|one| (one.row.id, one.token.unparse(), one.other.id)).collect();
    assert!(left.contains(&("close-pane", "ctrl-shift-w".to_string(), "split-down")), "{left:?}");
    assert!(left.contains(&("close-tab", "cmd-w".to_string(), "close-pane")), "{left:?}");
    assert!(plan.lines().iter().any(|line| line == "Close pane does not get \u{2303}\u{21e7}W: Split down has it"), "{:?}", plan.lines());
    let next = after(&plan, &now);
    assert_eq!(edit::clashes(&next).len(), 0, "{:?}", edit::problems(&next));
}

#[test]
fn cursio_puts_every_changed_command_back_and_the_plan_counts_them() {
    let now = keys(&[("new-tab", &["cmd-shift-x"]), ("quit", &[]), ("find", &["cmd-f", "alt-cmd-j"])]);
    let plan = presets::plan(&CURSIO, &now);
    assert!(plan.restore);
    // In the order of the table, and each with what it gets back and what it loses.
    assert_eq!(plan.moves.iter().map(|one| one.row.id).collect::<Vec<_>>(), ["quit", "new-tab", "find"]);
    assert_eq!(words(&plan.moves[0].gained), ["cmd-q"]);
    assert_eq!((words(&plan.moves[1].gained), words(&plan.moves[1].lost)), (words_of(&["cmd-t"]), words_of(&["cmd-shift-x"])));
    assert_eq!((words(&plan.moves[2].gained), words(&plan.moves[2].lost)), (Vec::new(), words_of(&["alt-cmd-j"])));
    assert_eq!(plan.summary(), "3 commands go back to the keys Cursio gives");
    assert_eq!(after(&plan, &now), KeysConfig::default());
    let none = presets::plan(&CURSIO, &KeysConfig::default());
    assert!(none.moves.is_empty());
    assert_eq!(none.summary(), "Every command has the keys Cursio gives it");
}

#[test]
fn the_page_can_say_which_preset_the_keys_are() {
    let current = |now: &KeysConfig| presets::current(now).map(|preset| preset.id);
    assert_eq!(current(&KeysConfig::default()), Some("cursio"));
    let ghostty = after(&presets::plan(&GHOSTTY, &KeysConfig::default()), &KeysConfig::default());
    assert_eq!(current(&ghostty), Some("ghostty"));
    let kitty = after(&presets::plan(&KITTY, &KeysConfig::default()), &KeysConfig::default());
    assert_eq!(current(&kitty), Some("kitty"));
    // Both added, or one command that a person changed on top of one: the keys are their own.
    let both = after(&presets::plan(&KITTY, &ghostty), &ghostty);
    assert_eq!(current(&both), None);
    assert_eq!(current(&keys(&[("new-tab", &["cmd-shift-x"])])), None);
    assert_eq!(current(&after(&presets::plan(&CURSIO, &kitty), &kitty)), Some("cursio"));
    // A file that spells the table's own keys is no change.
    assert_eq!(current(&keys(&[("new-tab", &["cmd-t"])])), Some("cursio"));
}

#[test]
fn the_summary_and_the_lines_say_what_changes_in_words_before_anything_is_applied() {
    let rebindable = ROWS.iter().filter(|row| row.rebindable).count();
    let plan = presets::plan(&GHOSTTY, &KeysConfig::default());
    assert_eq!(
        plan.summary(),
        format!("1 command changes; {} commands already have these keys; {} commands keep theirs because Ghostty has none for them", GHOSTTY.rows.len() - 1, rebindable - GHOSTTY.rows.len())
    );
    assert_eq!(plan.lines(), ["Close tab gets \u{2325}\u{2318}W"]);
    let plan = presets::plan(&KITTY, &KeysConfig::default());
    let summary = plan.summary();
    assert!(summary.starts_with("12 commands change; ") && summary.contains("1 key is not added because another command has it; "), "{summary}");
    assert!(summary.ends_with(" because kitty has none for them"), "{summary}");
    let lines = plan.lines();
    assert_eq!(lines.first().map(String::as_str), Some("Copy gets \u{2303}\u{21e7}C"));
    assert_eq!(lines.last().map(String::as_str), Some("Close tab does not get \u{2318}W: Close pane has it"));
    // The one that is already so: no command changes.
    let done = after(&plan, &KeysConfig::default());
    let again = presets::plan(&KITTY, &done);
    assert!(again.summary().starts_with("No command changes; "), "{}", again.summary());
}

#[test]
fn a_plan_is_written_to_the_file_as_the_window_writes_a_pick_and_reads_back_the_same_keys() {
    let plan = presets::plan(&KITTY, &KeysConfig::default());
    let pick = Pick::Keys(plan.rows.clone());
    let text = config_edit::apply("theme = \"dark\"\n", &pick.changes()).expect("a table is written");
    let read = Config::parse(&text).expect("and read");
    for one in &plan.moves {
        let wanted: Vec<String> = edit::tokens_of(one.row, &KeysConfig::default()).iter().chain(&one.gained).map(Token::unparse).collect();
        assert_eq!(words(&edit::tokens_of(one.row, &read.keys)), wanted, "{}", one.row.id);
    }
    assert!(text.starts_with("theme = \"dark\"\n"), "{text}");
    // Back to Cursio takes the table out.
    let back = config_edit::apply(&text, &Pick::KeysRestore.changes()).expect("taken out");
    assert!(!back.contains("[keys]"), "{back}");
    assert_eq!(Config::parse(&back).expect("read").keys, KeysConfig::default());
}
