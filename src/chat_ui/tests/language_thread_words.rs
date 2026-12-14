//! The Thread's words in the language of the window: a text that a const holds, a sentence with holes and a counted noun are found in the table of
//! Russian when the window speaks it and are the English of the code when it does not, and what a script, a keymap, the environment or the agent's own
//! protocol knows a text by never stands behind the language. With Russian forced the tests read the real `i18n/ru.tsv`, so the rows they name are the
//! ones that are in it.

use super::*;
use crate::i18n::{self, Lang};
use crate::words_test::{Literal, is_test_file, literals, without_test_items};

#[test]
fn a_text_that_a_const_holds_is_the_key_in_every_language_and_is_asked_for_where_it_is_shown() {
    assert_eq!(undrawable::TITLE, "This Thread could not be drawn");
    assert_eq!(undrawable::RELOAD, "Reload");
    assert_eq!(i18n::text(undrawable::TITLE), "This Thread could not be drawn");
    assert_eq!(i18n::text(undrawable::RELOAD), "Reload");

    let _speaking = crate::testkit::i18n::forced::speak(Lang::Ru);
    assert_eq!(undrawable::TITLE, "This Thread could not be drawn", "the const is the English text of the code, which a row is found by");
    assert_eq!(undrawable::RELOAD, "Reload");
    // Mended to the new fact: the glossary of the Russian window says Тред for Thread, and `Reload` had no row when this was written and was the English of the code; the Russian words of the window brought it one.
    assert_eq!(i18n::text(undrawable::TITLE), "Этот Тред не удалось отобразить");
    assert_eq!(i18n::text(undrawable::RELOAD), "Перезагрузить");
}

#[test]
fn a_sentence_of_the_thread_with_holes_is_put_together_by_the_sentence_of_the_table() {
    let calls = || Some("3 calls".to_string());
    assert_eq!(turn::more_words(120), "and 120 more in Review");
    assert_eq!(turn::more_words(1_200), "and 1,200 more in Review");
    assert_eq!(turn::status_line(Some("explore"), ToolState::Running, false, calls(), 1, None), "explore \u{b7} 3 calls, 1 at work");

    let _speaking = crate::testkit::i18n::forced::speak(Lang::Ru);
    // Mended to the new fact: the Russian window says `Ревью` for Review everywhere (the row `Review`), and the sentence says it too.
    assert_eq!(turn::more_words(120), "и ещё 120 в Ревью");
    // Mended to the new fact: Russian sets the thousands of a count apart with a no-break space (`diff::thousands`), not with a comma.
    assert_eq!(turn::more_words(1_200), "и ещё 1\u{a0}200 в Ревью", "the count is written the way the language writes it before it is put in");
    assert_eq!(turn::status_line(Some("explore"), ToolState::Running, false, calls(), 1, None), "explore \u{b7} 3 calls, в работе: 1");
    // A line that has no row for what it says is English still, with its holes put in.
    assert_eq!(turn::status_line(None, ToolState::Running, false, calls(), 0, None), "3 calls");
}

#[test]
fn a_counted_noun_of_the_thread_has_the_three_forms_of_russian_and_the_two_that_english_always_had() {
    for (count, words) in [(1, "1 file changed"), (2, "2 files changed"), (1_234, "1,234 files changed")] {
        assert_eq!(turn::changed_words(count), words);
    }
    assert_eq!(visual::about_words(1, false, 1), "1 row \u{b7} 1 column");
    assert_eq!(visual::about_words(5, true, 3), "5+ rows \u{b7} 3 columns");

    let _speaking = crate::testkit::i18n::forced::speak(Lang::Ru);
    for (count, words) in [
        (1, "1 файл изменён"),
        (2, "2 файла изменено"),
        (4, "4 файла изменено"),
        (5, "5 файлов изменено"),
        (11, "11 файлов изменено"),
        (21, "21 файл изменён"),
        (22, "22 файла изменено"),
        // Mended to the new fact: the no-break space of Russian, where English has the comma.
        (1_234, "1\u{a0}234 файла изменено"),
    ] {
        assert_eq!(turn::changed_words(count), words);
    }
    // Two counted nouns in one line, and the plus of a table that was cut, which is a hole of its own.
    assert_eq!(visual::about_words(1, false, 1), "1 строка \u{b7} 1 столбец");
    assert_eq!(visual::about_words(5, true, 3), "5+ строк \u{b7} 3 столбца");
    assert_eq!(visual::about_words(22, false, 11), "22 строки \u{b7} 11 столбцов");
}

/// The files of the Thread that are no tests, with their literals (the `#[cfg(test)]` items left out).
fn sources() -> Vec<(String, Vec<Literal>)> {
    crate::testkit::sources::by_path()
        .iter()
        .filter(|(path, _)| (path.starts_with("src/chat_ui/") || *path == "src/chat_ui.rs") && !is_test_file(path))
        .map(|(path, text)| (path.to_string(), literals(&without_test_items(text))))
        .collect()
}

/// A text that is a name for a machine and no word for a person: a probe's name, a word of a command line, the name of a tool of the MCP server, an
/// environment variable, a key of a config file.
fn is_a_name_for_a_machine(text: &str) -> bool {
    const PROBES: [&str; 14] =
        ["chat-", "side-", "turn-", "undo-", "omp-", "model-", "msg-", "visual-", "queue-", "popover:", "checkpoint-", "fold-", "tool-", "picture-"];
    let one_word = !text.contains(' ');
    let made_of = |extra: char| text.chars().all(|ch| ch.is_ascii_lowercase() || ch.is_ascii_digit() || ch == extra);
    PROBES.iter().any(|probe| text.starts_with(probe))
        || text.starts_with("--")
        || text.contains(" --")
        || text.contains("$CURSIO_BIN")
        || (one_word && text.contains('-') && made_of('-'))
        || (one_word && text.contains('_') && made_of('_'))
        || (one_word && text.contains('_') && text.chars().all(|ch| ch.is_ascii_uppercase() || ch.is_ascii_digit() || ch == '_'))
        || (one_word && text.contains('.') && !text.contains('/') && text.starts_with(|ch: char| ch.is_ascii_lowercase()))
}

#[test]
fn no_probe_name_key_context_environment_variable_config_key_or_tool_name_is_put_behind_the_language() {
    let sources = sources();
    assert!(sources.len() > 100, "the files of the Thread: {}", sources.len());
    for (file, lits) in &sources {
        for lit in lits.iter().filter(|lit| lit.wrapped.is_some()) {
            assert!(!is_a_name_for_a_machine(&lit.text), "{file}:{}: {:?} is a name for a machine and stands behind the language", lit.line, lit.text);
        }
    }

    // What this guards is where the lint looks for it: each of these is a name that a keymap, the environment, a config file, the server of the
    // panes or the agent's own tools know a text by, it is still in its file, and none of it is wrapped (a move of the code fails here and does
    // not pass for nothing).
    const NAMES: [(&str, &str); 10] = [
        ("src/chat_ui/render.rs", "Composer Offering"),
        ("src/chat_ui/render.rs", "Chat Permit"),
        ("src/chat_ui/selection.rs", "SelectionBar"),
        ("src/chat_ui/view_hit.rs", "CURSIO_SCRIPT"),
        ("src/chat_ui/scroll_log.rs", "CURSIO_SCROLL_LOG"),
        ("src/chat_ui/omp_settings/sheet.rs", "OMP_CODING_AGENT_DIR"),
        ("src/chat_ui/omp_settings.rs", "modelRoles."),
        ("src/chat_ui/side/slot.rs", "Side question"),
        ("src/chat_ui/view_draft.rs", "Escape"),
        ("src/chat_ui/thread_refs.rs", "thread_read"),
    ];
    for (file, name) in NAMES {
        let (_, lits) = sources.iter().find(|(path, _)| path == file).unwrap_or_else(|| panic!("{file} is no file of the Thread any more"));
        let places: Vec<&Literal> = lits.iter().filter(|lit| lit.text.contains(name)).collect();
        assert!(!places.is_empty(), "{name:?} is no longer in {file}");
        assert!(places.iter().all(|lit| lit.wrapped.is_none()), "{name:?} is behind the language in {file}");
    }
}
