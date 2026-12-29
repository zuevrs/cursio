//! What the computers, the runs, the tips and the other small texts that `i18n_other_c` put behind the language say in the language of the window (his A1033): the key of a const is
//! what the code wrote and the table is asked for it where it is shown, a line that was two pieces is one sentence with two holes so that a language can put the second where it says
//! it, and what a machine reads (an environment variable, a thread's name, the id of a look) is no text of the window and stands outside the language. With Russian forced the tests
//! read the real `i18n/ru.tsv`.

use super::*;
use crate::i18n::{self, Lang};
use crate::words_test::{Literal, is_command, literals, read_as_prose, root, without_test_items};

#[test]
fn the_key_of_a_const_is_what_the_code_wrote_and_a_russian_window_asks_the_table_for_it_where_it_is_shown() {
    assert_eq!(i18n::lang(), Lang::En);
    assert_eq!((tr!(NO_ANSWER_CHIP), tr!(RETRY_NOW)), ("No answer", "Retry now"));

    let _speaking = crate::testkit::i18n::forced::speak(Lang::Ru);
    assert_eq!((tr!(NO_ANSWER_CHIP), tr!(RETRY_NOW)), ("Нет ответа", "Повторить сейчас"));
    // The const is the key of its row, and what a script or a test presses it by: no language changes it.
    assert_eq!((NO_ANSWER_CHIP, RETRY_NOW), ("No answer", "Retry now"));
}

#[test]
fn where_a_computer_goes_is_one_sentence_with_the_jump_put_in_where_the_language_says_it() {
    let host = SshHost {
        name: "work".to_string(),
        host_name: Some("10.1.2.3".to_string()),
        user: Some("sergey".to_string()),
        port: Some(2222),
        proxy_jump: Some("bastion".to_string()),
        found: Found::Config,
    };
    let direct = SshHost { proxy_jump: None, ..host.clone() };
    assert_eq!(host.detail().as_deref(), Some("sergey@10.1.2.3:2222 through bastion"));
    assert_eq!(direct.detail().as_deref(), Some("sergey@10.1.2.3:2222"));

    let _speaking = crate::testkit::i18n::forced::speak(Lang::Ru);
    assert_eq!(host.detail().as_deref(), Some("sergey@10.1.2.3:2222 через bastion"));
    // What ssh is told is no word of a language, and a computer that goes nowhere special says nothing in any.
    assert_eq!(direct.detail().as_deref(), Some("sergey@10.1.2.3:2222"));
    assert_eq!(SshHost::named("plain", Found::Config).detail(), None);
}

/// The files of the slice, as paths from the root of the crate.
const FILES: [&str; 31] = [
    "src/keymap/taps.rs",
    "src/keymap/windows.rs",
    "src/keys.rs",
    "src/links.rs",
    "src/logging.rs",
    "src/machines.rs",
    "src/macos.rs",
    "core/src/pricing.rs",
    "src/probe/flag_rules.rs",
    "src/quiet_start.rs",
    "src/region.rs",
    "src/runs_inbox.rs",
    "src/secure_input.rs",
    "src/selection_look.rs",
    "src/services.rs",
    "src/session.rs",
    "src/size_note.rs",
    "core/src/small_jobs.rs",
    "src/speech.rs",
    "src/system_look.rs",
    "src/termfont.rs",
    "src/termfont/symbols.rs",
    "src/terminal.rs",
    "src/theme.rs",
    "src/theme/schemes.rs",
    "src/this_computer.rs",
    "src/tsp_view.rs",
    "core/src/typeahead/words.rs",
    "src/voice.rs",
    "core/src/watch.rs",
    "src/work_motion.rs",
];

/// The literals of each file of the slice, with the `#[cfg(test)]` items blanked.
fn sources() -> Vec<(&'static str, Vec<Literal>)> {
    FILES.iter().map(|file| (*file, literals(&without_test_items(&std::fs::read_to_string(root().join(file)).expect("a source of the slice"))))).collect()
}

/// A text that is a name for a machine and no word for a person: the name of an environment variable, of a thread or of a look in the config, a class of Apple's, a word of a command
/// line. What stands between backticks inside a sentence is the thing itself and part of the sentence.
fn is_a_name_for_a_machine(text: &str) -> bool {
    let prose = read_as_prose(text);
    let one_word = !text.contains(' ');
    let made_of = |extra: char| text.chars().all(|ch| ch.is_ascii_lowercase() || ch.is_ascii_digit() || ch == extra);
    let shouted = one_word && text.contains('_') && text.chars().all(|ch| ch.is_ascii_uppercase() || ch.is_ascii_digit() || ch == '_');
    let class_of_apple = one_word && text.len() > 3 && text.starts_with("NS") && text[2..].starts_with(|ch: char| ch.is_ascii_uppercase());
    is_command(text)
        || text.contains("$CURSIO_BIN")
        || prose.starts_with("--")
        || prose.contains(" --")
        || shouted
        || class_of_apple
        || (one_word && text.contains('-') && made_of('-'))
        || (one_word && text.contains('_') && made_of('_'))
}

#[test]
fn no_variable_thread_look_id_or_word_of_a_command_line_is_put_behind_the_language() {
    let sources = sources();
    assert_eq!(sources.len(), FILES.len());
    let wrapped: usize = sources.iter().map(|(_, lits)| lits.iter().filter(|lit| lit.wrapped.is_some()).count()).sum();
    assert!(wrapped > 80, "the texts of these files that are asked for through the language: {wrapped}");
    for (file, lits) in &sources {
        for lit in lits.iter().filter(|lit| lit.wrapped.is_some()) {
            assert!(!is_a_name_for_a_machine(&lit.text), "{file}:{}: {:?} is a name for a machine and stands behind the language", lit.line, lit.text);
        }
    }

    // What this guards is where the lint looks for it, and none of it is wrapped (a move of the code fails here and does not pass for nothing).
    for (file, name) in [
        ("src/links.rs", "CURSIO_SCRIPT"),
        ("src/links.rs", "CURSIO_OPENED"),
        ("src/speech.rs", "CURSIO_VOICE_SAY"),
        ("src/macos.rs", "CURSIO_TOPMOST"),
        ("core/src/watch.rs", "cursio-watch"),
        ("core/src/watch.rs", "cursio-schemes-watch"),
        ("src/session.rs", "greeting ends"),
        ("src/theme/schemes.rs", "solarized-dark"),
        ("src/theme/schemes.rs", "nord"),
    ] {
        let (_, lits) = sources.iter().find(|(path, _)| *path == file).expect("a file of the slice");
        let places: Vec<&Literal> = lits.iter().filter(|lit| lit.text == name).collect();
        assert!(!places.is_empty(), "{name:?} is no longer in {file}");
        assert!(places.iter().all(|lit| lit.wrapped.is_none()), "{name:?} of {file} is behind the language");
    }
    // The names of the looks are words of the picker and are asked for; the ids that the config keeps them by are not.
    let (_, schemes) = sources.iter().find(|(path, _)| *path == "src/theme/schemes.rs").expect("the looks");
    assert!(schemes.iter().filter(|lit| lit.wrapped.is_some()).count() >= 30, "the names of the looks are asked for through the language");
}
