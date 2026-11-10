//! The entries of `[keys]` that type a key (`send`, `build132`, b648): which ids are of the kind, which keys are keys, what binds and in which context,
//! and what the file is told when an entry is wrong.

use super::edit::problems;
use super::send::{bindings, is_key, key_of};
use crate::actions::SendKey;
use crate::config::KeysConfig;

fn keys(entries: &[(&str, &[&str])]) -> KeysConfig {
    KeysConfig {
        rows: entries.iter().map(|(id, words)| (id.to_string(), words.iter().map(|word| word.to_string()).collect())).collect(),
        ..KeysConfig::default()
    }
}

/// What `bindings` makes for a file: the kit's loader reads the app's key mapper and its host, so it needs an app.
fn bound(cx: &gpui_kit::TestAppContext, file: &KeysConfig) -> Vec<gpui_kit::KeyBinding> {
    cx.update(|cx| bindings(file, cx))
}

/// What a binding presses and what it types, as the keymap keeps them.
fn pair(binding: &gpui_kit::KeyBinding) -> (String, String) {
    let chord = binding.keystrokes().iter().map(|stroke| stroke.inner().unparse(crate::testkit::keys::MAC)).collect::<Vec<_>>().join(" ");
    (chord, binding.action().as_any().downcast_ref::<SendKey>().expect("the action types a key").0.clone())
}

/// A chord as the keymap writes it once GPUI has read it: modifiers in GPUI's own order.
fn as_gpui(chord: &str) -> String {
    crate::testkit::keys::parse(chord).expect("a chord").unparse(crate::testkit::keys::MAC)
}

#[test]
fn an_id_that_begins_with_send_names_the_key_after_it() {
    assert_eq!(key_of("send-ctrl-u"), Some("ctrl-u"));
    assert_eq!(key_of("send-f5"), Some("f5"));
    assert_eq!(key_of("send-a"), Some("a"));
    for id in ["send-", "send", "sender", "split-right", "next-tab", ""] {
        assert_eq!(key_of(id), None, "{id:?}");
    }
}

#[test]
fn the_keys_that_cursio_keys_knows_are_keys_and_nothing_else_is() {
    for key in ["ctrl-u", "alt-b", "f5", "shift-tab", "enter", "esc", "up", "a", "ctrl-space"] {
        assert!(is_key(key), "{key}");
    }
    for key in ["foo", "ctrl-", "ctrl-1", "send", "", "hello world"] {
        assert!(!is_key(key), "{key:?}");
    }
}

#[gpui_kit::test]
fn an_entry_binds_each_of_its_chords_to_its_key_in_the_terminal_context_and_in_no_other(cx: &mut gpui_kit::TestAppContext) {
    let file = keys(&[("send-ctrl-u", &["cmd-shift-u", "ctrl-alt-u"]), ("send-f5", &["cmd-r"])]);
    let made = bound(cx, &file);
    assert_eq!(made.len(), 3, "one binding for each chord");
    for binding in &made {
        assert_eq!(binding.predicate().map(|predicate| predicate.to_string()).as_deref(), Some("Terminal"), "only a terminal pane hears it");
    }
    assert_eq!(
        made.iter().map(pair).collect::<Vec<_>>(),
        [
            (as_gpui("cmd-shift-u"), "ctrl-u".to_string()),
            (as_gpui("ctrl-alt-u"), "ctrl-u".to_string()),
            (as_gpui("cmd-r"), "f5".to_string()),
        ]
    );
}

#[gpui_kit::test]
fn the_entries_come_last_in_the_keymap_and_add_one_binding_for_each_chord(cx: &mut gpui_kit::TestAppContext) {
    let plain = cx.update(|cx| super::bindings(&KeysConfig::default(), cx));
    let with = cx.update(|cx| super::bindings(&keys(&[("send-ctrl-u", &["cmd-shift-u"])]), cx));
    assert_eq!(with.len(), plain.len() + 1, "the entry adds one binding and takes none away");
    assert_eq!(pair(with.last().unwrap()), (as_gpui("cmd-shift-u"), "ctrl-u".to_string()), "and it is the last: a later binding of a chord is read first");
}

#[gpui_kit::test]
fn an_entry_with_no_chord_or_with_a_key_that_is_no_key_binds_nothing(cx: &mut gpui_kit::TestAppContext) {
    for file in [keys(&[("send-ctrl-u", &[])]), keys(&[("send-foo", &["cmd-k"])]), keys(&[("send-ctrl-u", &["banana"])]), keys(&[("send-f5", &["prefix r"])])] {
        assert!(bound(cx, &file).is_empty(), "{:?}", file.rows);
    }
}

#[test]
fn a_key_that_is_no_key_is_told_with_its_entry_when_the_file_is_read() {
    let said = problems(&keys(&[("send-foo", &["cmd-k"])]));
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(said[0].starts_with("keys.send-foo:") && said[0].contains("\"foo\" is not a key to type") && said[0].ends_with("it is left out"), "{said:?}");
    assert!(!said[0].contains("is not a command"), "it is an entry that types a key and not a command that is not there: {said:?}");
}

#[test]
fn a_word_that_is_no_chord_is_told_like_every_bad_line_of_the_table() {
    let said = problems(&keys(&[("send-ctrl-u", &["banana"]), ("send-f5", &["prefix r"]), ("send-alt-b", &["double-cmd"])]));
    assert!(said.iter().any(|line| line.starts_with("keys.send-ctrl-u:") && line.contains("\"banana\" is not a key")), "{said:?}");
    assert!(said.iter().any(|line| line.starts_with("keys.send-f5:") && line.contains("\"prefix r\"") && line.contains("single chord")), "{said:?}");
    assert!(said.iter().any(|line| line.starts_with("keys.send-alt-b:") && line.contains("\"double-cmd\"") && line.contains("single chord")), "{said:?}");
}

#[test]
fn good_entries_are_told_nothing() {
    // b901: the second chord of `send-f5` was cmd-r, which is Command history's: that entry is not good (the test below), so the chord is a free one.
    let said = problems(&keys(&[("send-ctrl-u", &["cmd-shift-u"]), ("send-f5", &["alt-cmd-r", "ctrl-alt-r"]), ("send-shift-tab", &[])]));
    assert!(said.is_empty(), "{said:?}");
}

/// b901: a chord that an entry and a command both have is told like two commands that have one, as far as a Terminal pane goes: the entry is bound
/// in the `Terminal` context, so the window's own commands and the Terminal's are met and a command of a Thread is not.
#[test]
fn an_entry_and_a_command_that_have_one_chord_are_told_where_a_terminal_pane_hears_both() {
    // Command history is the window's, Clear screen is the Terminal's: each one's key is the entry's too.
    let said = problems(&keys(&[("send-f5", &["cmd-r"])]));
    assert_eq!(said, ["keys.send-f5 and Command history both have \u{2318}R: in a terminal pane the entry is heard first"], "{said:?}");
    let said = problems(&keys(&[("send-ctrl-l", &["ctrl-alt-r", "cmd-k"])]));
    assert_eq!(said, ["keys.send-ctrl-l and Clear screen both have \u{2318}K: in a terminal pane the entry is heard first"], "{said:?}");
    // A command that was given the chord in the file has it as the table's does, and an entry that is left out binds nothing to clash with.
    let given = KeysConfig {
        rows: [("find".to_string(), vec!["alt-cmd-r".to_string()]), ("send-f5".to_string(), vec!["alt-cmd-r".to_string()])].into_iter().collect(),
        ..KeysConfig::default()
    };
    let said = problems(&given);
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(said[0].starts_with("keys.send-f5 and Find both have"), "{said:?}");
    assert!(!problems(&keys(&[("send-foo", &["cmd-r"])])).iter().any(|line| line.contains("both have")), "an entry that is no key is left out");
    // The key of a Thread's own (Quote the selection, Add to prompt: cmd-l) is never heard with a Terminal pane.
    assert!(problems(&keys(&[("send-a", &["cmd-l"])])).is_empty());
}
