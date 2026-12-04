//! The key table in the language of the window (`i18n_other_b`, his A1033): a heading of the Keyboard page and the name of a command are the text of a const of the table, asked for where the
//! page draws them, and the English text of a row stays its key, which the palette matches its commands with and the tests know a row by. What a file, a script and the code know a command
//! by (its id, its chords, the contexts they work in) is the same in every language, and none of those names is put behind the language (the lint at the end reads the sources of the whole
//! family of files that say the keys: `chord`, `edit`, `modes`, `presets`, `scripts`, `scripts_run`, `send` and `table`). With Russian forced the tests read the real `i18n/ru.tsv`.

use super::*;
use crate::i18n::{self, Lang};
use crate::keymap::chord::Chord;
use crate::words_test::{Literal, is_test_file, literals, root, without_test_items};

/// What a file, a script and the palette know the rows by, one line for each row: its id, its English text, its group, and the chords it has in each context.
fn by_name() -> Vec<String> {
    all()
        .iter()
        .map(|row| {
            let binds: Vec<String> = row.binds.iter().map(|bind| format!("{}:{}", bind.context, bind.chords.join(","))).collect();
            format!("{} | {} | {:?} | {}", row.id, row.words, row.group, binds.join(" "))
        })
        .collect()
}

#[test]
fn a_heading_and_a_command_of_the_table_are_said_in_the_words_of_the_window_and_their_english_stays_the_key() {
    assert_eq!(i18n::lang(), Lang::En);
    let reopen = row_of("reopen-closed-tab").expect("a command of the table");
    assert_eq!((Group::More.words(), reopen.title(), reopen.words), ("More commands", "Reopen closed tab", "Reopen closed tab"));
    let english = by_name();
    assert!(english.len() > 100, "every row of the table and of the palette's commands: {}", english.len());

    let _speaking = crate::testkit::i18n::forced::speak(Lang::Ru);
    // The text of a const is asked for where it is said: the heading and the title are the words of the language's rows for them.
    assert_eq!(Group::More.words(), "Другие команды");
    assert_eq!(reopen.title(), "Вернуть закрытую вкладку");
    // The name of the program is its name in every language, and every heading and every title is what the language's table says of its English.
    assert_eq!(Group::App.words(), "Cursio");
    for group in Group::ALL {
        assert!(!group.words().is_empty(), "{group:?}");
    }
    for row in all() {
        assert_eq!(row.title(), tr!(row.words), "{}", row.id);
    }
    // The English text of a row is the key of the palette's commands and of the tests, and what a file, a script and a press know a command by does not follow the language.
    assert_eq!(reopen.words, "Reopen closed tab");
    assert_eq!(by_name(), english);
}

#[test]
fn the_key_called_space_is_said_in_the_words_of_the_window_and_every_other_key_is_what_it_was() {
    let chord = |text: &str| Chord::parse(text).expect("a chord");
    let said = || {
        ["cmd-shift-space", "ctrl-space", "cmd-w", "ctrl-alt-left", "alt-enter", "ctrl-shift-f5"]
            .map(|text| (chord(text).mac_glyphs(), chord(text).pc_words(), chord(text).unparse()))
    };
    let english = said();
    assert_eq!((english[0].0.as_str(), english[1].1.as_str()), ("\u{21e7}\u{2318}Space", "Ctrl+Space"));

    let _speaking = crate::testkit::i18n::forced::speak(Lang::Ru);
    let russian = said();
    assert_eq!((russian[0].0.as_str(), russian[1].1.as_str()), ("\u{21e7}\u{2318}Пробел", "Ctrl+Пробел"));
    // A letter, an arrow, a function key and a named key of a PC's keyboard are drawn as they were, and what a file calls a key is what it was.
    for at in 2..english.len() {
        assert_eq!(russian[at], english[at], "{}", english[at].2);
    }
    assert_eq!((russian[0].2.as_str(), russian[1].2.as_str()), ("cmd-shift-space", "ctrl-space"));
}

/// The files that say the keys, with their names.
const FILES: [&str; 8] =
    ["src/keymap/chord.rs", "src/keymap/edit.rs", "src/keymap/modes.rs", "src/keymap/presets.rs", "src/keymap/scripts.rs", "src/keymap/scripts_run.rs", "src/keymap/send.rs", "src/keymap/table.rs"];

/// The key contexts of the window, which the bindings of the keys are made for and which the commands are looked up by: names for the machine, as the ids of the commands are.
const CONTEXTS: [&str; 6] = ["Workspace", "Terminal", "Chat", "Palette", "Settings", "Welcome"];

/// A non-test source of the family, with its name and its literals (the `#[cfg(test)]` items blanked).
fn sources() -> Vec<(String, Vec<Literal>)> {
    FILES
        .iter()
        .map(|name| {
            assert!(!is_test_file(name), "{name}");
            let kept = without_test_items(&std::fs::read_to_string(root().join(name)).expect("a source"));
            (name.to_string(), literals(&kept))
        })
        .collect()
}

/// A text that is a name for a machine and no word for a person: the id of a command (`new-tab`), a chord (`cmd-t`, `ctrl-shift-]`), the name of a key (`escape`), a word of the config
/// (`keymap_prefix`) or the id of a preset (`ghostty`): one word, lower case, with digits and the marks that such names have.
fn is_a_name_for_a_machine(text: &str) -> bool {
    !text.is_empty() && text.chars().all(|ch| ch.is_ascii_lowercase() || ch.is_ascii_digit() || "-_.,:;[]=+/'\\`".contains(ch))
}

/// Whether a literal stands where a key context is given: the context of a bind (`at("Workspace", ..)`), a comparison of contexts (`overlap`), or a const that holds one.
fn is_a_context_site(lit: &Literal) -> bool {
    CONTEXTS.contains(&lit.text.as_str()) && (lit.chain.iter().any(|name| name == "at" || name == "overlap") || lit.before.contains("const "))
}

#[test]
fn no_id_chord_key_context_or_word_of_the_config_is_put_behind_the_language() {
    let sources = sources();
    for (file, lits) in &sources {
        for lit in lits {
            if lit.wrapped.is_some() {
                assert!(!is_a_name_for_a_machine(&lit.text), "{file}:{}: {:?} is a name for a machine and stands behind the language", lit.line, lit.text);
            }
            if is_a_context_site(lit) {
                assert!(lit.wrapped.is_none(), "{file}:{}: the key context {:?} is a name for the machine and stands behind the language", lit.line, lit.text);
            }
        }
    }

    // What this guards is where the lint looks for it, and none of it is wrapped (a move of the code fails here and does not pass for nothing).
    let find = |file: &str| &sources.iter().find(|(name, _)| name == file).expect("a source of the family").1;
    for (file, names) in [
        ("src/keymap/table.rs", &["new-tab", "close-pane", "split-right", "cmd-t", "alt-cmd-q"][..]),
        ("src/keymap/presets.rs", &["cursio", "ghostty", "kitty", "tmux", "ctrl-b", "cmd-t", "ctrl-shift-c"][..]),
        ("src/keymap/edit.rs", &["escape", "backspace", "cmd-shift-u", "cmd-shift-p"][..]),
        ("src/keymap/modes.rs", &["key-mode:", "key-mode-leave", "close-ask", "cmd-j"][..]),
        ("src/keymap/chord.rs", &["ctrl", "alt", "shift", "left", "pageup"][..]),
    ] {
        for name in names {
            let places: Vec<&Literal> = find(file).iter().filter(|lit| lit.text == *name).collect();
            assert!(!places.is_empty(), "{name:?} is no longer in {file}");
            assert!(places.iter().all(|lit| lit.wrapped.is_none()), "{name:?} of {file} is behind the language");
        }
    }
    for (file, context) in [
        ("src/keymap/table.rs", "Workspace"),
        ("src/keymap/table.rs", "Terminal"),
        ("src/keymap/table.rs", "Settings"),
        ("src/keymap/modes.rs", "Workspace"),
        ("src/keymap/scripts.rs", "Workspace"),
        ("src/keymap/send.rs", "Terminal"),
    ] {
        assert!(find(file).iter().any(|lit| lit.text == context && is_a_context_site(lit)), "the key context {context:?} is no longer given in {file}");
    }
    // The heading of a group says `Terminal` in the words of the window and the context of a Terminal is the same word as a name: the one is asked for and the other is not.
    let table = find("src/keymap/table.rs");
    assert!(table.iter().any(|lit| lit.text == "Terminal" && lit.wrapped.is_some()), "the heading of the Terminal group is asked for");
    assert!(table.iter().any(|lit| lit.text == "Terminal" && lit.wrapped.is_none()), "the context of a Terminal is not");
}
