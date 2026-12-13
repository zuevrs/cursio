//! What is said of another terminal's keys and of a file of keys in the language of the window (`i18n_other_b`, his A1033): the line that says how many keys were read takes the form its number
//! asks for, as a whole sentence for each form (the verb follows the count in Russian), the remark about a key that was not added names the command that has it by its words, and what a
//! preset is (its id, its keys, its prefix) and what becomes of each key do not follow the language. With Russian forced the tests read the real `i18n/ru.tsv`.

use super::*;
use crate::i18n::{self, Lang};

/// A file of keys with `taken` keys on one command and `left` lines about commands that are none.
fn file_of(taken: usize, left: usize) -> KeysConfig {
    let mut keys = KeysConfig::default();
    keys.rows.insert("new-tab".to_string(), (1..=taken).map(|number| format!("ctrl-alt-shift-f{number}")).collect());
    for at in 0..left {
        keys.rows.insert(format!("zzz-not-a-command-{at}"), vec!["cmd-x".to_string()]);
    }
    keys
}

#[test]
fn the_line_of_what_was_read_takes_the_form_its_number_asks_for_and_says_the_rest_in_the_same_sentence() {
    assert_eq!(i18n::lang(), Lang::En);
    for (taken, left, said) in [
        // Mended to the new fact: the file is called the settings file in every sentence that names it.
        (1, 0, "Read 1 key from your settings file"),
        (5, 0, "Read 5 keys from your settings file"),
        (2, 2, "Read 2 keys from your settings file, 2 left out"),
        (1, 3, "Read 1 key from your settings file, 3 left out"),
    ] {
        assert_eq!(read_line(&file_of(taken, left)), said);
    }

    let _speaking = crate::testkit::i18n::forced::speak(Lang::Ru);
    // Three forms, and the verb and the number follow them: one, two to four, and the rest with eleven to fourteen, as the words of a table are written whole.
    for (taken, said) in [
        (1, "Прочитана 1 клавиша из файла настроек"),
        (2, "Прочитано 2 клавиши из файла настроек"),
        (4, "Прочитано 4 клавиши из файла настроек"),
        (5, "Прочитано 5 клавиш из файла настроек"),
        (11, "Прочитано 11 клавиш из файла настроек"),
        (21, "Прочитана 21 клавиша из файла настроек"),
        (22, "Прочитано 22 клавиши из файла настроек"),
        (25, "Прочитано 25 клавиш из файла настроек"),
    ] {
        assert_eq!(read_line(&file_of(taken, 0)), said);
    }
    // What was left out is a second number in the same sentence, and it is no noun of its own.
    assert_eq!(read_line(&file_of(2, 2)), "Прочитано 2 клавиши из файла настроек, пропущено: 2");
    assert_eq!(read_line(&file_of(1, 3)), "Прочитана 1 клавиша из файла настроек, пропущено: 3");
}

#[test]
fn a_remark_about_a_key_that_was_not_added_names_the_command_that_has_it_by_its_words() {
    // New tab asks for the key of Reopen closed tab, and that command keeps it.
    let wanted = [Wanted { id: "new-tab", word: "cmd-shift-t", prefix: None }];
    let brought = bring(&KeysConfig::default(), &wanted);
    assert_eq!(brought.fates, [Fate::Taken("Reopen closed tab")], "the fate holds the English text of the command, which the rows of the table are known by");
    assert_eq!(brought.fates[0].remark().as_deref(), Some("Not added: Reopen closed tab has this key"));

    let _speaking = crate::testkit::i18n::forced::speak(Lang::Ru);
    let brought = bring(&KeysConfig::default(), &wanted);
    assert_eq!(brought.fates, [Fate::Taken("Reopen closed tab")], "what becomes of a key is the same in every language");
    // The sentence is the row of the table with the command's words put in, and the words of the command are the table's own for it.
    assert_eq!(brought.fates[0].remark().as_deref(), Some("Не добавлено: эта клавиша уже есть у команды «Вернуть закрытую вкладку»"));
    // Every other fate has its remark, or none when the key simply comes along.
    for fate in [Fate::Has, Fate::Theirs, Fate::Fixed, Fate::NoPrefix, Fate::OtherPrefix] {
        assert!(fate.remark().is_some_and(|remark| !remark.is_empty()), "{fate:?}");
    }
    assert_eq!(Fate::Added.remark(), None);
}

/// What a preset is, one line for each: its id, its keys and its prefix.
fn by_name() -> Vec<String> {
    ALL.iter().map(|preset| format!("{} | {:?} | {:?}", preset.id, preset.rows, preset.prefix)).collect()
}

#[test]
fn what_a_preset_is_known_by_is_the_same_in_every_language() {
    let english = by_name();
    assert_eq!(english.len(), 4, "the keys Cursio gives, Ghostty, kitty and tmux");
    let plans = || [&CURSIO, &GHOSTTY, &KITTY, &TMUX].map(|preset| plan(preset, &KeysConfig::default()).moves.len());
    let moves = plans();
    let _speaking = crate::testkit::i18n::forced::speak(Lang::Ru);
    assert_eq!(by_name(), english);
    assert_eq!(plans(), moves, "the same commands change");
    // The line a person can look up the keys by is the text of a const and is shown as it is, in a language that has no words for it.
    assert!(ALL.iter().all(|preset| !preset.source.is_empty() && !preset.name.is_empty()));
}
