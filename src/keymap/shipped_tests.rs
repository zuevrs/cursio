//! The record of the default keys that the last version run shipped (`shipped.rs`, his A1404): what an update changed of the table, who is asked and when, what the two answers write, and that the
//! record loses no default of the real table. Each of them is the logic and not a look: no word of a line is pinned here.

use super::edit::{self, Token};
use super::moved::{self, Keyboard, MOVED_DEFAULTS};
use super::remap::Lines;
use super::shipped::{self, Answer, Change, Defaults, Record, Shared, decide, difference, keep_previous, learn, learn_as, today};
use super::table::{self, row_of};
use crate::config::{Config, KeysConfig};
use crate::config_edit::{self, Pick};

/// The version that ran before, and the one that runs.
const LAST: &str = "0.1.0-alpha.5";
const NOW: &str = "0.1.0-alpha.6";

fn words(list: &[&str]) -> Vec<String> {
    list.iter().map(|word| (*word).to_string()).collect()
}

/// The keys of a person's file: a list for each command that is given.
fn keys_of(rows: &[(&str, &[&str])]) -> KeysConfig {
    let mut keys = KeysConfig::default();
    for (id, list) in rows {
        keys.rows.insert((*id).to_string(), words(list));
    }
    keys
}

/// Today's table on a Mac with the keys of some commands as an older version had them: the record that the start before left.
fn then_of(older: &[(&str, &[&str])]) -> Defaults {
    let mut then = today(Keyboard::Mac);
    for (id, list) in older {
        if list.is_empty() {
            then.remove(*id);
        } else {
            then.insert((*id).to_string(), words(list));
        }
    }
    then
}

/// What `0.1.0-alpha.5` had of the three tab commands that moved, which is what the older cards ask about.
fn alpha_five() -> Defaults {
    then_of(&[("close-tab", &["cmd-shift-w"]), ("next-tab", &["ctrl-tab", "cmd-shift-]"]), ("previous-tab", &["ctrl-shift-tab", "cmd-shift-["])])
}

fn ids(found: &[Change]) -> Vec<&'static str> {
    found.iter().map(|change| change.id).collect()
}

/// The keys of the file after lines are written into `text` as the window writes them, read back as the window reads them.
fn after(text: &str, rows: Lines) -> (String, KeysConfig) {
    let text = config_edit::apply(text, &Pick::Keys(rows).changes()).expect("the picks are written");
    let keys = Config::parse(&text).expect("and read again").keys;
    (text, keys)
}

/// The words of the keys that `id` has in `keys`.
fn has(id: &str, keys: &KeysConfig) -> Vec<String> {
    edit::tokens_of(row_of(id).expect("a row"), keys).iter().map(Token::unparse).collect()
}

// ---- the difference ------------------------------------------------------------------------------------------------------------------------------

#[test]
fn the_difference_is_the_commands_that_lost_a_default_key_in_the_order_of_the_table() {
    let found = difference(&alpha_five(), &today(Keyboard::Mac), &KeysConfig::default());
    assert_eq!(ids(&found), ["close-tab", "next-tab", "previous-tab"], "the three that moved, and no other");
    let place = |id: &str| table::all().iter().position(|row| row.id == id).expect("a row");
    assert!(found.windows(2).all(|pair| place(pair[0].id) < place(pair[1].id)), "in the order of the table");
    assert_eq!(found[0].old, words(&["cmd-shift-w"]));
    assert_eq!(found[0].new, words(&["alt-cmd-w"]));
    // The same three that the older cards of `MOVED_DEFAULTS` ask about.
    let moves: Vec<&str> = MOVED_DEFAULTS.iter().filter(|one| one.keyboard == Keyboard::Mac).map(|one| one.action).collect();
    assert_eq!(ids(&found), moves);
}

#[test]
fn nothing_changed_is_no_difference_and_a_key_that_is_only_spelled_another_way_is_not_a_change() {
    let none = KeysConfig::default();
    assert!(difference(&today(Keyboard::Mac), &today(Keyboard::Mac), &none).is_empty());
    // `cmd-}` and `cmd-shift-]` are one key.
    let spelled = then_of(&[("next-tab", &["cmd-}"])]);
    assert!(difference(&spelled, &today(Keyboard::Mac), &none).is_empty(), "{:?}", difference(&spelled, &today(Keyboard::Mac), &none));
}

#[test]
fn a_command_that_only_gained_a_key_a_new_command_and_one_the_table_dropped_are_no_change() {
    let none = KeysConfig::default();
    let now = today(Keyboard::Mac);
    let (id, chords) = now.iter().find(|(id, chords)| chords.len() >= 2 && row_of(id).is_some_and(|row| row.rebindable)).expect("a command with two default keys");
    // The version before had the first of its keys only: the command gained one.
    let mut gained = now.clone();
    gained.insert(id.clone(), chords[..1].to_vec());
    assert!(difference(&gained, &now, &none).is_empty(), "{id} only gained a key");
    // A command that the record does not have is new: it has nothing to keep.
    let mut new_command = now.clone();
    new_command.remove("close-tab");
    assert!(difference(&new_command, &now, &none).is_empty());
    // A line of the record for a command that is not in the table any more asks nothing.
    let mut dropped = now.clone();
    dropped.insert("a-command-of-an-older-version".to_string(), words(&["cmd-alt-shift-f12"]));
    assert!(difference(&dropped, &now, &none).is_empty());
}

#[test]
fn a_command_that_has_no_default_key_any_more_is_a_change_with_no_new_key() {
    let now = today(Keyboard::Mac);
    let bare = table::all().iter().find(|row| row.rebindable && !now.contains_key(row.id)).expect("a command that has no default key");
    let mut then = now.clone();
    then.insert(bare.id.to_string(), words(&["cmd-alt-shift-f12"]));
    let found = difference(&then, &now, &KeysConfig::default());
    assert_eq!(ids(&found), [bare.id]);
    assert!(found[0].new.is_empty() && found[0].old == words(&["cmd-alt-shift-f12"]));
}

#[test]
fn a_command_that_the_person_gave_keys_to_is_never_in_the_difference() {
    let then = alpha_five();
    let theirs = keys_of(&[("close-tab", &["cmd-shift-x"])]);
    assert_eq!(ids(&difference(&then, &today(Keyboard::Mac), &theirs)), ["next-tab", "previous-tab"], "Close tab is theirs");
    // The old key as their own line, the new key as their own line, and a command that they gave no key are theirs just as much.
    for line in [&["cmd-shift-w"][..], &["alt-cmd-w"][..], &[][..]] {
        let own = keys_of(&[("close-tab", line)]);
        assert!(!ids(&difference(&then, &today(Keyboard::Mac), &own)).contains(&"close-tab"), "a line {line:?} is theirs");
    }
    let all = keys_of(&[("close-tab", &["cmd-shift-x"]), ("next-tab", &["f9"]), ("previous-tab", &["f10"])]);
    assert!(difference(&then, &today(Keyboard::Mac), &all).is_empty());
    // A line for another command changes nothing about these.
    let other = keys_of(&[("new-tab", &["cmd-shift-t"])]);
    assert_eq!(ids(&difference(&then, &today(Keyboard::Mac), &other)).len(), 3);
}

#[test]
fn a_key_that_the_new_default_shares_with_a_command_the_person_has_is_marked() {
    let then = alpha_five();
    // Reopen closed tab is theirs, and has Option-Command-W, which Close tab has by default now.
    let theirs = keys_of(&[("reopen-closed-tab", &["alt-cmd-w"])]);
    let found = difference(&then, &today(Keyboard::Mac), &theirs);
    let close = found.iter().find(|change| change.id == "close-tab").expect("Close tab changed");
    assert_eq!(close.shared, [Shared { key: "alt-cmd-w".to_string(), with: "reopen-closed-tab" }]);
    // A key that the command had before the update is not what the update made it share.
    let kept = keys_of(&[("reopen-closed-tab", &["cmd-shift-]"])]);
    let found = difference(&then, &today(Keyboard::Mac), &kept);
    assert!(found.iter().find(|change| change.id == "next-tab").expect("Next tab changed").shared.is_empty());
    // A default of another command is not the person's, and no key is marked for it.
    assert!(difference(&then, &today(Keyboard::Mac), &KeysConfig::default()).iter().all(|change| change.shared.is_empty()));
}

#[test]
fn every_command_of_the_real_table_that_lost_a_key_is_found_on_both_keyboards_and_none_is_lost_by_the_record() {
    let none = KeysConfig::default();
    for keyboard in [Keyboard::Mac, Keyboard::Windows] {
        let pc = keyboard == Keyboard::Windows;
        let record = Record::of_today(NOW, keyboard);
        let mut count = 0;
        for row in table::all() {
            let chords = row.default_chords_as(pc);
            assert_eq!(record.keys.get(row.id).map(Vec::as_slice), (!chords.is_empty()).then_some(&words(chords)[..]), "{} on {keyboard:?}", row.id);
            count += usize::from(!chords.is_empty());
        }
        assert_eq!(record.keys.len(), count, "the record has every command that has a default key, and nothing else ({keyboard:?})");
        assert!(difference(&record.keys, &today(keyboard), &none).is_empty(), "a table against its own record is no change ({keyboard:?})");
        // One extra key in the record's line of each command, in turn: that command, and only it, is found.
        for row in table::all().iter().filter(|row| row.rebindable && !row.default_chords_as(pc).is_empty()) {
            let mut then = record.keys.clone();
            then.get_mut(row.id).expect("a line").push("cmd-alt-shift-f12".to_string());
            assert_eq!(ids(&difference(&then, &today(keyboard), &none)), [row.id], "{} on {keyboard:?}", row.id);
        }
    }
}

// ---- what a start does -----------------------------------------------------------------------------------------------------------------------------

#[test]
fn the_first_start_ever_writes_the_record_and_asks_nothing() {
    let none = KeysConfig::default();
    let started = decide(None, NOW, Keyboard::Mac, &none);
    assert!(!started.ask && started.waiting.is_empty());
    assert_eq!(started.write, Some(Record::of_today(NOW, Keyboard::Mac)));
    let dir = crate::testkit::scratch::fresh("shipped-keys-first");
    let path = Record::beside(&dir.join("update.json"));
    assert_eq!(path, dir.join("shipped_keys.json"), "a name of its own, in the folder of the update record");
    assert!(Record::load(&path).is_none());
    let learned = learn_as(&path, NOW, Keyboard::Mac, &none, false);
    assert!(!learned.ask && learned.waiting.is_empty());
    assert_eq!(Record::load(&path), Some(Record::of_today(NOW, Keyboard::Mac)), "written");
    assert!(shipped::waiting(&none).is_empty());
}

#[test]
fn a_record_that_cannot_be_read_or_is_of_the_other_keyboard_is_a_first_start() {
    let none = KeysConfig::default();
    let dir = crate::testkit::scratch::fresh("shipped-keys-damaged");
    let path = dir.join("shipped_keys.json");
    std::fs::write(&path, "{ this is not json").unwrap();
    let learned = learn_as(&path, NOW, Keyboard::Mac, &none, false);
    assert!(!learned.ask && learned.waiting.is_empty());
    assert!(dir.join("shipped_keys.json.bad").exists(), "what could not be read is kept beside, as for every file of Cursio's own");
    assert_eq!(Record::load(&path), Some(Record::of_today(NOW, Keyboard::Mac)));
    // A PC's record read by a Mac's table: the two tables differ in many commands, and no change is asked from it.
    let other = Record::of_today(LAST, Keyboard::Windows);
    assert_eq!(decide(Some(&other), NOW, Keyboard::Mac, &none).write, Some(Record::of_today(NOW, Keyboard::Mac)));
    assert!(!decide(Some(&other), NOW, Keyboard::Mac, &none).ask);
}

#[test]
fn an_update_that_changed_no_default_asks_nothing_and_the_record_moves_to_its_version() {
    let none = KeysConfig::default();
    let same = Record::of_today(LAST, Keyboard::Mac);
    let started = decide(Some(&same), NOW, Keyboard::Mac, &none);
    assert!(!started.ask && started.waiting.is_empty());
    assert_eq!(started.write, Some(Record::of_today(NOW, Keyboard::Mac)));
    // The same version again: nothing to write.
    let again = decide(Some(&Record::of_today(NOW, Keyboard::Mac)), NOW, Keyboard::Mac, &none);
    assert_eq!((again.write, again.ask, again.waiting.len()), (None, false, 0));
    // A change that the person's own lines cover is no question either, and the record moves on.
    let old = Record { keys: alpha_five(), ..Record::of_today(LAST, Keyboard::Mac) };
    let all = keys_of(&[("close-tab", &["cmd-shift-x"]), ("next-tab", &["f9"]), ("previous-tab", &["f10"])]);
    let started = decide(Some(&old), NOW, Keyboard::Mac, &all);
    assert!(!started.ask && started.waiting.is_empty());
    assert_eq!(started.write, Some(Record::of_today(NOW, Keyboard::Mac)));
}

#[test]
fn a_changed_default_is_asked_once_and_waits_without_a_second_line_until_it_is_answered() {
    let none = KeysConfig::default();
    let dir = crate::testkit::scratch::fresh("shipped-keys-once");
    let path = dir.join("shipped_keys.json");
    Record { keys: alpha_five(), ..Record::of_today(LAST, Keyboard::Mac) }.save(&path);
    let first = learn_as(&path, NOW, Keyboard::Mac, &none, false);
    assert!(first.ask, "the first start of the version asks");
    assert_eq!(ids(&first.waiting), ["close-tab", "next-tab", "previous-tab"]);
    assert_eq!(shipped::waiting(&none).len(), 3, "and the pages know what waits");
    let kept = Record::load(&path).expect("the record");
    assert_eq!(kept.told, ["close-tab", "next-tab", "previous-tab"], "which commands were put to the person");
    assert_eq!(kept.keys, alpha_five(), "the record still holds what the person last answered for");
    // The window ends with no answer: the next start asks nothing, and the change still waits.
    shipped::hold(None);
    let second = learn_as(&path, NOW, Keyboard::Mac, &none, false);
    assert!(!second.ask, "an ask never comes back as a line");
    assert_eq!(second.waiting.len(), 3, "it waits for the page");
    assert_eq!(shipped::waiting(&none).len(), 3);
    // Another update changes one more command before the answer: the new one is put, the others are not.
    let mut later = Record::load(&path).expect("the record");
    later.keys.insert("new-tab".to_string(), words(&["cmd-alt-shift-f12"]));
    later.save(&path);
    let third = learn_as(&path, "0.1.0-alpha.7", Keyboard::Mac, &none, false);
    assert!(third.ask);
    assert_eq!(Record::load(&path).expect("the record").told.last().map(String::as_str), Some("new-tab"));
}

#[test]
fn a_change_whose_command_the_person_has_since_given_keys_of_their_own_is_dropped_without_a_question() {
    let none = KeysConfig::default();
    let dir = crate::testkit::scratch::fresh("shipped-keys-theirs");
    let path = dir.join("shipped_keys.json");
    Record { keys: alpha_five(), ..Record::of_today(LAST, Keyboard::Mac) }.save(&path);
    learn_as(&path, NOW, Keyboard::Mac, &none, false);
    // On the Keyboard page the person gives Close tab a key of their own: what waits is what is still theirs to answer.
    let own = keys_of(&[("close-tab", &["cmd-shift-x"])]);
    assert_eq!(ids(&shipped::waiting(&own)), ["next-tab", "previous-tab"]);
    // At the next start, with the three theirs, the record moves on.
    let all = keys_of(&[("close-tab", &["cmd-shift-x"]), ("next-tab", &["f9"]), ("previous-tab", &["f10"])]);
    shipped::hold(None);
    let learned = learn_as(&path, NOW, Keyboard::Mac, &all, false);
    assert!(!learned.ask && learned.waiting.is_empty());
    assert_eq!(Record::load(&path), Some(Record::of_today(NOW, Keyboard::Mac)));
}

#[test]
fn a_record_of_a_later_version_is_a_downgrade_and_leaves_the_file_and_the_pages_alone() {
    let none = KeysConfig::default();
    let later = Record { keys: alpha_five(), ..Record::of_today("0.1.0-alpha.9", Keyboard::Mac) };
    let started = decide(Some(&later), NOW, Keyboard::Mac, &none);
    assert_eq!(started, shipped::Decision::default());
    let dir = crate::testkit::scratch::fresh("shipped-keys-downgrade");
    let path = dir.join("shipped_keys.json");
    later.save(&path);
    let learned = learn_as(&path, NOW, Keyboard::Mac, &none, false);
    assert!(!learned.ask && learned.waiting.is_empty() && shipped::held().is_none());
    assert_eq!(Record::load(&path), Some(later), "not rewritten");
}

#[test]
fn a_trial_window_neither_asks_nor_writes() {
    let none = KeysConfig::default();
    let dir = crate::testkit::scratch::fresh("shipped-keys-trial");
    let path = dir.join("shipped_keys.json");
    // A first start: nothing is written.
    let learned = learn_as(&path, NOW, Keyboard::Mac, &none, true);
    assert!(!learned.ask && learned.waiting.is_empty());
    assert!(!path.exists() && shipped::held().is_none());
    // An update that changed a default: nothing is asked, the file is as it was.
    let old = Record { keys: alpha_five(), ..Record::of_today(LAST, Keyboard::Mac) };
    old.save(&path);
    let learned = learn_as(&path, NOW, Keyboard::Mac, &none, true);
    assert!(!learned.ask && learned.waiting.is_empty() && shipped::waiting(&none).is_empty());
    assert_eq!(Record::load(&path), Some(old.clone()));
    // The window says it is a trial where it is one (`CURSIO_HOME`; a test says it for its own thread).
    crate::remarks::AS_TRIAL.with(|trial| trial.set(true));
    let learned = learn(&path, NOW, Keyboard::Mac, &none);
    crate::remarks::AS_TRIAL.with(|trial| trial.set(false));
    assert!(!learned.ask && learned.waiting.is_empty());
    assert_eq!(Record::load(&path), Some(old), "still as it was");
    assert!(shipped::answer(Answer::Keep, &path, NOW, Keyboard::Mac, &none).is_none(), "and there is nothing to answer");
}

// ---- what the answers write ------------------------------------------------------------------------------------------------------------------------

#[test]
fn keep_previous_writes_what_the_older_cards_write_for_the_same_moves() {
    let none = KeysConfig::default();
    let changes = difference(&alpha_five(), &today(Keyboard::Mac), &none);
    let lines = keep_previous(&changes, &none);
    let single: Vec<(&str, Option<Vec<String>>)> = MOVED_DEFAULTS.iter().filter(|one| one.keyboard == Keyboard::Mac).flat_map(|one| moved::keep(one, &none)).collect();
    fn by_id<'a>(lines: &[(&'a str, Option<Vec<String>>)]) -> Vec<(&'a str, Option<Vec<String>>)> {
        let mut sorted = lines.to_vec();
        sorted.sort();
        sorted
    }
    assert_eq!(by_id(&lines), by_id(&single));
    // The old key first, the new one after it, and the command that has the old key by default gives it up.
    let (_, keys) = after("", lines);
    assert_eq!(has("close-tab", &keys), ["cmd-shift-w", "alt-cmd-w"]);
    assert_eq!(has("next-tab", &keys), ["ctrl-tab", "cmd-shift-]"]);
    assert!(!has("close-window", &keys).contains(&"cmd-shift-w".to_string()));
    assert!(!has("recent-agents", &keys).contains(&"ctrl-tab".to_string()));
    assert!(edit::clashes(&keys).iter().all(|(a, b, _)| ![a.id, b.id].iter().any(|id| ["close-tab", "next-tab", "previous-tab"].contains(id))), "no key is left on two commands");
}

#[test]
fn keep_previous_does_not_take_a_key_from_a_command_that_the_person_set() {
    let theirs = keys_of(&[("recent-agents", &["ctrl-tab", "f9"])]);
    let changes = difference(&alpha_five(), &today(Keyboard::Mac), &theirs);
    let lines = keep_previous(&changes, &theirs);
    assert!(lines.iter().all(|(id, _)| *id != "recent-agents"), "their line is not touched: {lines:?}");
    let (_, keys) = after("[keys]\nrecent-agents = [\"ctrl-tab\", \"f9\"]\n", lines);
    assert_eq!(has("recent-agents", &keys), ["ctrl-tab", "f9"]);
    assert_eq!(has("next-tab", &keys)[0], "ctrl-tab");
}

#[test]
fn keep_previous_then_a_restart_leaves_the_old_keys() {
    let none = KeysConfig::default();
    let dir = crate::testkit::scratch::fresh("shipped-keys-kept");
    let path = dir.join("shipped_keys.json");
    Record { keys: alpha_five(), ..Record::of_today(LAST, Keyboard::Mac) }.save(&path);
    let first = learn_as(&path, NOW, Keyboard::Mac, &none, false);
    assert!(first.ask);
    let answered = shipped::answer(Answer::Keep, &path, NOW, Keyboard::Mac, &none).expect("three waited");
    assert_eq!(answered.count, 3);
    assert!(!answered.lines.is_empty());
    let (text, keys) = after("", answered.lines.clone());
    assert!(shipped::waiting(&keys).is_empty(), "nothing waits after the answer");
    // The restart: the pages forget what they held, the start reads the record and the person's file again.
    shipped::hold(None);
    let second = learn_as(&path, NOW, Keyboard::Mac, &keys, false);
    assert!(!second.ask && second.waiting.is_empty(), "answered once");
    assert_eq!(Record::load(&path), Some(Record::of_today(NOW, Keyboard::Mac)), "today's table is the record");
    assert_eq!(has("close-tab", &keys)[0], "cmd-shift-w", "the old key is still the first one of the command: {text}");
    // A start of the next version that changes nothing asks nothing either, and keeps the person's own keys.
    let third = learn_as(&path, "0.1.0-alpha.7", Keyboard::Mac, &keys, false);
    assert!(!third.ask && third.waiting.is_empty());
}

#[test]
fn use_new_writes_no_key_and_takes_todays_table_as_the_record_and_undo_follows_both_answers() {
    let none = KeysConfig::default();
    let dir = crate::testkit::scratch::fresh("shipped-keys-use");
    let path = dir.join("shipped_keys.json");
    let old = Record { keys: alpha_five(), ..Record::of_today(LAST, Keyboard::Mac) };
    old.save(&path);
    learn_as(&path, NOW, Keyboard::Mac, &none, false);
    let told = Record::load(&path).expect("the record");
    let answered = shipped::answer(Answer::Use, &path, NOW, Keyboard::Mac, &none).expect("three waited");
    assert!(answered.lines.is_empty() && answered.before.is_empty(), "no key is written");
    assert_eq!(Record::load(&path), Some(Record::of_today(NOW, Keyboard::Mac)));
    assert!(shipped::waiting(&none).is_empty());
    assert!(shipped::answer(Answer::Use, &path, NOW, Keyboard::Mac, &none).is_none(), "nothing waits to be answered twice");
    // Undo puts the record as it was, with what was told, so the quiet line is back and the line at the foot is not.
    assert_eq!(shipped::undo(&path, &none), Some(Vec::new()), "no key to put back");
    assert_eq!(Record::load(&path), Some(told.clone()));
    assert_eq!(shipped::waiting(&none).len(), 3);
    assert!(shipped::undo(&path, &none).is_none(), "an answer is taken back once");
    shipped::hold(None);
    assert!(!learn_as(&path, NOW, Keyboard::Mac, &none, false).ask, "an undone answer does not come back as a line");

    // `Keep previous` and Undo: the file has the keys that it had.
    let (text, own) = after("[keys]\nnew-tab = [\"cmd-t\", \"f9\"]\n", Vec::new());
    let kept = shipped::answer(Answer::Keep, &path, NOW, Keyboard::Mac, &own).expect("three waited");
    let (kept_text, kept_keys) = after(&text, kept.lines.clone());
    assert_ne!(kept_text, text, "keys were written");
    assert!(shipped::undoable(&kept_keys).is_some(), "and the answer can be taken back");
    // An edit of one of the commands since is a third thing, which Undo would take away: it is not offered then.
    let mut edited = kept_keys.clone();
    edited.rows.insert("close-tab".to_string(), words(&["cmd-shift-x"]));
    assert!(shipped::undoable(&edited).is_none());
    let before = shipped::undo(&path, &kept_keys).expect("taken back");
    let (undone_text, undone) = after(&kept_text, before);
    assert_eq!(undone, own, "the file has what it had for these commands: {undone_text}");
    assert_eq!(shipped::waiting(&undone).len(), 3, "and the three wait again");
}
