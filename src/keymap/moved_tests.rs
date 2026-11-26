//! The default keys that moved since the last release (`moved.rs`, his b4153): the table is true of the key tables as they stand, a move is due at the first start of the version that made it and is asked once,
//! a command that a person gave keys of their own is never asked about, and what `Keep` writes makes the keymap do what the answer says, on a Mac and on a PC.

use super::bindings::bindings;
use super::edit::{self, Token, clashes};
use super::moved::{Asked, Keyboard, MOVED_DEFAULTS, Moved, due, keep, words};
use super::table::row_of;
use super::windows::as_a_pc;
use crate::config::{Config, KeysConfig};
use crate::config_edit::{self, Pick};
use crate::update_version;

/// The release that ran before the version that moved the keys, and that version.
const LAST: &str = "0.1.0-alpha.5";
const NOW: &str = "0.1.0-alpha.6";

/// The move of a command on a keyboard.
fn move_of(action: &str, keyboard: Keyboard) -> Moved {
    *MOVED_DEFAULTS.iter().find(|one| one.action == action && one.keyboard == keyboard).unwrap_or_else(|| panic!("the table has a move of {action}"))
}

/// The keys of a person's file: a list for each command that is given.
fn keys_of(rows: &[(&str, &[&str])]) -> KeysConfig {
    let mut keys = KeysConfig::default();
    for (id, list) in rows {
        keys.rows.insert((*id).to_string(), list.iter().map(|word| (*word).to_string()).collect());
    }
    keys
}

/// The moves that are due at the first start of `NOW` after `LAST`, as (command, old key).
fn due_for(keyboard: Keyboard, keys: &KeysConfig, asked: &Asked) -> Vec<(&'static str, &'static str)> {
    due(MOVED_DEFAULTS, keyboard, LAST, NOW, keys, asked).iter().map(|one| (one.action, one.old)).collect()
}

/// The keys of the file after picks are written into it as the window writes them, read back as the window reads them.
fn after(rows: Vec<(&'static str, Option<Vec<String>>)>) -> KeysConfig {
    let text = config_edit::apply("", &Pick::Keys(rows).changes()).expect("the picks are written");
    Config::parse(&text).expect("and read again").keys
}

#[test]
fn the_table_lists_the_moves_of_the_key_tables_since_the_last_release_one_line_for_a_command_and_a_keyboard() {
    // Read from the history of `table.rs` and `windows.rs` against the key tables of `0.1.0-alpha.5`: a key that a command had and has no more. A key that a command only gained is not a move.
    let of = |keyboard| MOVED_DEFAULTS.iter().filter(|one| one.keyboard == keyboard).map(|one| (one.action, one.old, one.new)).collect::<Vec<_>>();
    assert_eq!(of(Keyboard::Mac), [("close-tab", "cmd-shift-w", "alt-cmd-w"), ("next-tab", "ctrl-tab", "cmd-shift-]"), ("previous-tab", "ctrl-shift-tab", "cmd-shift-[")]);
    assert_eq!(of(Keyboard::Windows), [("next-tab", "ctrl-tab", "ctrl-pagedown"), ("previous-tab", "ctrl-shift-tab", "ctrl-pageup")]);
    assert!(MOVED_DEFAULTS.iter().all(|one| one.version == NOW), "the version that makes them is the one after the release");
    let mut seen: Vec<(&str, Keyboard)> = Vec::new();
    for one in MOVED_DEFAULTS {
        assert!(!seen.contains(&(one.action, one.keyboard)), "{} is there twice for one keyboard", one.action);
        seen.push((one.action, one.keyboard));
    }
}

#[test]
fn every_line_is_true_of_the_key_table_of_its_keyboard_as_it_stands() {
    for one in MOVED_DEFAULTS {
        let row = row_of(one.action).unwrap_or_else(|| panic!("{} has a row among the keys", one.action));
        assert!(row.rebindable, "{}: a key that cannot be changed has nothing to keep", one.action);
        assert!(update_version::is_version(one.version), "{}: {:?} reads as a version", one.action, one.version);
        let (old, new) = (Token::parse(one.old), Token::parse(one.new));
        assert!(old.is_some() && new.is_some() && old != new, "{}: two keys that are not the same one", one.action);
        let has = row.default_chords_as(one.keyboard == Keyboard::Windows);
        assert!(has.contains(&one.new), "{} has {} now, and has {has:?}", one.action, one.new);
        assert!(!has.contains(&one.old), "{} has {} no more, and has {has:?}", one.action, one.old);
    }
}

#[test]
fn the_keyboard_is_the_one_that_the_window_binds() {
    assert_eq!(Keyboard::here(), Keyboard::Mac, "a test window is a Mac's until it is made a PC's");
    assert_eq!(as_a_pc(Keyboard::here), Keyboard::Windows);
}

#[test]
fn a_move_is_due_at_the_first_start_of_its_version_for_a_command_with_no_keys_of_the_persons_own() {
    let (none, nothing) = (KeysConfig::default(), Asked::default());
    assert_eq!(due_for(Keyboard::Mac, &none, &nothing), [("close-tab", "cmd-shift-w"), ("next-tab", "ctrl-tab"), ("previous-tab", "ctrl-shift-tab")], "in the order of the table");
    assert_eq!(due_for(Keyboard::Windows, &none, &nothing), [("next-tab", "ctrl-tab"), ("previous-tab", "ctrl-shift-tab")], "a PC's Close tab did not move");
    // A person who skipped a version is owed the move of it.
    assert_eq!(due(MOVED_DEFAULTS, Keyboard::Windows, LAST, "0.1.0-alpha.9", &none, &nothing).len(), 2);
    // A file that spells the table's own keys has not changed them.
    assert_eq!(due_for(Keyboard::Mac, &keys_of(&[("close-tab", &["alt-cmd-w"])]), &nothing).len(), 3);
}

#[test]
fn nothing_is_due_at_a_first_start_ever_at_the_same_version_after_a_downgrade_before_the_version_or_from_a_field_that_is_no_version() {
    let (none, nothing) = (KeysConfig::default(), Asked::default());
    for (last, running) in [
        ("", NOW),
        ("  ", NOW),
        (NOW, NOW),
        ("0.1.0-alpha.7", NOW),
        ("0.1.0-alpha.3", "0.1.0-alpha.4"),
        ("0.1.0-alpha.4", LAST),
        ("not a version at all", NOW),
        (LAST, "not a version at all"),
        (LAST, ""),
    ] {
        assert!(due(MOVED_DEFAULTS, Keyboard::Mac, last, running, &none, &nothing).is_empty(), "{last:?} then {running:?}");
    }
}

#[test]
fn a_command_that_the_person_gave_keys_of_their_own_is_never_asked_and_neither_is_one_that_has_none() {
    let nothing = Asked::default();
    let own = keys_of(&[("close-tab", &["cmd-shift-x"])]);
    assert_eq!(due_for(Keyboard::Mac, &own, &nothing), [("next-tab", "ctrl-tab"), ("previous-tab", "ctrl-shift-tab")], "Close tab is theirs");
    let none_at_all = keys_of(&[("close-tab", &[]), ("next-tab", &[])]);
    assert_eq!(due_for(Keyboard::Mac, &none_at_all, &nothing), [("previous-tab", "ctrl-shift-tab")], "a command that was given no key is theirs too");
    let all_theirs = keys_of(&[("close-tab", &["cmd-shift-x"]), ("next-tab", &["f9"]), ("previous-tab", &["f10"])]);
    assert!(due_for(Keyboard::Mac, &all_theirs, &nothing).is_empty());
    assert!(due_for(Keyboard::Windows, &all_theirs, &nothing).is_empty());
}

#[test]
fn a_move_whose_old_key_is_the_persons_own_for_another_command_is_not_asked() {
    let nothing = Asked::default();
    let theirs = keys_of(&[("reopen-closed-tab", &["cmd-shift-w"])]);
    assert_eq!(due_for(Keyboard::Mac, &theirs, &nothing), [("next-tab", "ctrl-tab"), ("previous-tab", "ctrl-shift-tab")], "Shift-Command-W is Reopen closed tab's now, and is not taken from it");
    // The way that the table itself shows to give Control-Tab to the tabs: Recent agents has none and Recently used tabs has it. The key is theirs and is not asked.
    let cursor = keys_of(&[("recent-tabs", &["ctrl-tab"]), ("recent-agents", &[])]);
    assert_eq!(due_for(Keyboard::Mac, &cursor, &nothing), [("close-tab", "cmd-shift-w"), ("previous-tab", "ctrl-shift-tab")]);
}

#[test]
fn the_answers_are_kept_in_a_file_of_their_own_beside_the_record_and_a_move_in_it_is_not_due_again() {
    let dir = crate::testkit::scratch::fresh("moved-keys-file");
    let record = dir.join("update.json");
    let path = Asked::beside(&record);
    assert_eq!(path, dir.join("moved_keys.json"), "a name of its own, in the folder of the record");
    assert_eq!(Asked::load(&path), Asked::default(), "no file is nothing asked");
    let (close, next) = (move_of("close-tab", Keyboard::Mac), move_of("next-tab", Keyboard::Mac));
    let mut asked = Asked::load(&path);
    asked.put(&close, false);
    asked.save(&path);
    let again = Asked::load(&path);
    assert!(again.has(&close) && !again.kept(&close), "put to the person, and `Use` is what the version made");
    assert!(!again.has(&next), "the others were not");
    assert_eq!(due_for(Keyboard::Mac, &KeysConfig::default(), &again), [("next-tab", "ctrl-tab"), ("previous-tab", "ctrl-shift-tab")], "asked once");
    // A press replaces the answer of the line that is there and does not add another.
    let mut asked = again;
    asked.put(&close, true);
    asked.save(&path);
    let kept = Asked::load(&path);
    assert!(kept.kept(&close) && kept.moves.len() == 1, "{:?}", kept.moves);
    assert!(due_for(Keyboard::Mac, &KeysConfig::default(), &kept).iter().all(|(id, _)| *id != "close-tab"), "and a kept key is not asked again either");
}

#[test]
fn a_move_that_was_made_out_and_whose_card_was_not_drawn_is_due_again_at_the_next_start_until_it_is_drawn() {
    let dir = crate::testkit::scratch::fresh("moved-keys-waits");
    let path = Asked::beside(&dir.join("update.json"));
    let none = KeysConfig::default();
    let first = due(MOVED_DEFAULTS, Keyboard::Mac, LAST, NOW, &none, &Asked::default());
    let mut asked = Asked::default();
    assert_eq!(first.iter().map(|one| asked.queue(one)).collect::<Vec<_>>(), [true, true, true], "each is a line that was not there");
    assert!(!asked.queue(&first[0]), "and a line that is there is as it was");
    asked.put(&first[0], false);
    asked.save(&path);
    // The window ended with the first card drawn: the next start has the version as the last that ran, and the other two are still owed.
    let next_start = Asked::load(&path);
    assert!(next_start.has(&first[0]) && next_start.waits(&first[1]) && next_start.waits(&first[2]));
    let owed = due(MOVED_DEFAULTS, Keyboard::Mac, NOW, NOW, &none, &next_start);
    assert_eq!(owed.iter().map(|one| one.action).collect::<Vec<_>>(), ["next-tab", "previous-tab"]);
    // A move that was never made out is not owed by a start that has nothing before it.
    assert!(due(MOVED_DEFAULTS, Keyboard::Mac, NOW, NOW, &none, &Asked::default()).is_empty());
}

#[test]
fn a_file_that_cannot_be_read_is_nothing_asked_and_is_kept_aside_and_one_that_is_too_long_is_cut() {
    let dir = crate::testkit::scratch::fresh("moved-keys-damaged");
    let path = dir.join("moved_keys.json");
    std::fs::write(&path, "{ this is not json").unwrap();
    assert_eq!(Asked::load(&path), Asked::default());
    assert!(dir.join("moved_keys.json.bad").exists(), "what could not be read is kept beside, as for every file of Cursio's own");
    let many = Asked {
        moves: (0..500).map(|at| super::moved::Answer { action: format!("command-{at}"), old: "a".to_string(), new: "b".to_string(), kept: false, waiting: false }).collect(),
    };
    many.save(&path);
    assert!(Asked::load(&path).moves.len() <= 200, "the file does not grow what is held");
}

#[test]
fn keep_writes_the_old_key_first_and_takes_it_from_the_command_that_has_it_now() {
    let none = KeysConfig::default();
    let strings = |list: &[&str]| Some(list.iter().map(|word| (*word).to_string()).collect::<Vec<_>>());
    assert_eq!(keep(&move_of("close-tab", Keyboard::Mac), &none), [("close-window", strings(&[])), ("close-tab", strings(&["cmd-shift-w", "alt-cmd-w"]))]);
    assert_eq!(keep(&move_of("next-tab", Keyboard::Mac), &none), [("recent-agents", strings(&[])), ("next-tab", strings(&["ctrl-tab", "cmd-shift-]"]))]);
    assert_eq!(keep(&move_of("previous-tab", Keyboard::Mac), &none), [("least-recent-agents", strings(&[])), ("previous-tab", strings(&["ctrl-shift-tab", "cmd-shift-["]))]);
    as_a_pc(|| {
        assert_eq!(keep(&move_of("next-tab", Keyboard::Windows), &none), [("recent-agents", strings(&[])), ("next-tab", strings(&["ctrl-tab", "ctrl-pagedown"]))]);
        assert_eq!(keep(&move_of("previous-tab", Keyboard::Windows), &none), [("least-recent-agents", strings(&[])), ("previous-tab", strings(&["ctrl-shift-tab", "ctrl-pageup"]))]);
    });
}

#[test]
fn keep_leaves_a_command_that_does_not_hold_the_old_key_alone_and_what_the_person_has_in_the_file() {
    // Recent agents has other keys of the person's own and not Control-Tab: nothing is taken from it, and the other commands' lines are not touched.
    let mine = keys_of(&[("recent-agents", &["cmd-shift-r"]), ("copy", &["f5"])]);
    let rows = keep(&move_of("next-tab", Keyboard::Mac), &mine);
    assert_eq!(rows.iter().map(|(id, _)| *id).collect::<Vec<_>>(), ["next-tab"], "{rows:?}");
    let keys = after(rows);
    let tokens = |id: &str, keys: &KeysConfig| edit::tokens_of(row_of(id).unwrap(), keys).iter().map(Token::unparse).collect::<Vec<_>>();
    assert_eq!(tokens("next-tab", &keys), ["ctrl-tab", "cmd-shift-]"]);
    // A move whose command is not there is nothing to write.
    let strange = Moved { action: "no-such-command", old: "ctrl-tab", new: "f1", version: NOW, keyboard: Keyboard::Mac };
    assert!(keep(&strange, &mine).is_empty());
    assert!(words(&strange, &mine).is_none());
}

#[gpui_kit::test]
fn the_keymap_hears_the_old_key_for_the_command_after_keep_and_the_command_that_gave_it_up_has_none(cx: &mut gpui_kit::TestAppContext) {
    let lines_of = |all: &[gpui_kit::KeyBinding], action: &str| -> Vec<String> {
        let mut lines: Vec<String> = all
            .iter()
            .filter(|binding| binding.action().name() == action)
            .map(|binding| binding.keystrokes().iter().map(|stroke| stroke.inner().unparse(crate::testkit::keys::MAC)).collect::<Vec<_>>().join(" "))
            .collect();
        lines.sort();
        lines
    };
    let start = cx.update(|cx| bindings(&KeysConfig::default(), cx));
    assert_eq!(lines_of(&start, "cursio::CloseTab"), ["alt-cmd-w"], "as the table has it");
    assert_eq!(lines_of(&start, "cursio::CloseWindow"), ["cmd-shift-w"]);
    for (one, action, donor, mine, left) in [
        (move_of("close-tab", Keyboard::Mac), "cursio::CloseTab", "cursio::CloseWindow", vec!["alt-cmd-w", "cmd-shift-w"], "close-window"),
        (move_of("next-tab", Keyboard::Mac), "cursio::NextTab", "cursio::OpenRecentAgents", vec!["cmd-shift-]", "ctrl-tab"], "recent-agents"),
        (move_of("previous-tab", Keyboard::Mac), "cursio::PreviousTab", "cursio::OpenLeastRecentAgents", vec!["cmd-shift-[", "ctrl-shift-tab"], "least-recent-agents"),
    ] {
        let rows = keep(&one, &KeysConfig::default());
        assert!(rows.iter().any(|(id, keys)| *id == left && keys.as_ref().is_some_and(Vec::is_empty)), "{left} gives the key up: {rows:?}");
        let keys = after(rows.clone());
        let all = cx.update(|cx| bindings(&keys, cx));
        assert_eq!(lines_of(&all, action), mine, "{} hears both its old key and its new one", one.action);
        assert!(lines_of(&all, donor).is_empty(), "{left} has no key now");
        let touched: Vec<&str> = rows.iter().map(|(id, _)| *id).collect();
        let pairs: Vec<String> = clashes(&keys).into_iter().filter(|(a, b, _)| touched.contains(&a.id) || touched.contains(&b.id)).map(|(a, b, chord)| format!("{} and {} on {chord:?}", a.id, b.id)).collect();
        assert!(pairs.is_empty(), "{pairs:?}");
    }
}

#[test]
fn the_words_of_the_card_name_the_command_both_keys_and_the_command_that_gives_the_key_up() {
    let one = move_of("close-tab", Keyboard::Mac);
    let said = words(&one, &KeysConfig::default()).expect("a card for a command of the table");
    let (old, new) = (Token::parse(one.old).unwrap().glyphs(), Token::parse(one.new).unwrap().glyphs());
    let title = row_of("close-tab").unwrap().title();
    assert!(said.question.contains(title) && said.question.contains(&old) && said.question.contains(&new), "{:?}", said.question);
    assert!(said.keep.contains(&old) && !said.keep.contains(&new), "{:?}", said.keep);
    assert!(said.use_new.contains(&new) && !said.use_new.contains(&old), "{:?}", said.use_new);
    assert_eq!(said.gives_up.len(), 1, "{:?}", said.gives_up);
    assert!(said.gives_up[0].contains(row_of("close-window").unwrap().title()) && said.gives_up[0].contains(&old), "{:?}", said.gives_up);
    // Where nobody else has the key there is no such line.
    let alone = words(&move_of("next-tab", Keyboard::Mac), &keys_of(&[("recent-agents", &["cmd-shift-r"])])).expect("a card");
    assert!(alone.gives_up.is_empty(), "{:?}", alone.gives_up);
    // A PC says its keys in a PC's words.
    let pc = as_a_pc(|| words(&move_of("next-tab", Keyboard::Windows), &KeysConfig::default())).expect("a card on a PC");
    assert!(pc.keep.contains("Ctrl") && pc.use_new.contains("Ctrl"), "{pc:?}");
}
