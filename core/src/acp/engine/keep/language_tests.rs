//! The footer's `Undo off` in the language of the window (`i18n_other_a`, his A1033): a reason is one whole sentence with the limit put in, and
//! the word for how much is never put into a sentence, so the folder that has too many files and the one that is too large are two sentences
//! of the table. The key of the config that raises a limit is said as it is. With Russian forced the tests read the real `i18n/ru.tsv`.

use super::*;
use crate::i18n::{self, Lang};

fn too_big(what: &str) -> checkpoint::Error {
    checkpoint::Error::TooBig { what: what.to_string(), files: 50_001, bytes: 0 }
}

#[test]
fn with_english_the_reasons_of_a_folder_that_is_too_big_are_what_the_code_wrote() {
    assert_eq!(i18n::lang(), Lang::En);
    let many = undo_state(&too_big("more than 50000 files"));
    // Mended to the new fact: the number of files is read out of the words of the refusal and has its thousands told apart, as every count of the window has.
    assert_eq!(many.reason, "This folder has more than 50,000 files, which is too many for undo to keep.");
    assert_eq!(many.what_to_do, "Open the Thread in a smaller folder.");
    // Mended to the new fact: the window calls it the settings file everywhere (`keep.rs`), and the sentence said the config file.
    assert_eq!(many.details, "To keep more, raise checkpoints_max_files in the settings file.");
    let much = undo_state(&too_big("more than 2.0 GiB of files"));
    assert_eq!(much.reason, "This folder has more than 2.0 GiB of files, which is too much for undo to keep.");
    assert_eq!(much.details, "To keep more, raise checkpoints_max_mib in the settings file.");
    assert_eq!(many.word, "Undo off");
}

#[test]
fn with_russian_a_folder_with_too_many_files_and_one_that_is_too_large_are_two_sentences_with_the_limit_put_in() {
    let _speaking = i18n::forced::speak(Lang::Ru);
    let many = undo_state(&too_big("more than 50000 files"));
    // Mended to the new fact: the sentence is all in Russian, where it had the English `more than 50000 files` in the middle of it: the number has its thousands told apart (a
    // no-break space) and `более` has the noun after it.
    assert_eq!(many.reason, "В этой папке более 50\u{a0}000 файлов: это слишком много, чтобы отмена могла их сохранить.");
    let much = undo_state(&too_big("more than 2.0 GiB of files"));
    assert_eq!(much.reason, "В этой папке более 2.0 GiB файлов: это слишком большой объём, чтобы отмена могла его сохранить.");
    // The key that raises the limit is the config's word and is put into the sentence of the table as it is.
    assert_eq!(many.details, "Чтобы сохранять больше, увеличьте checkpoints_max_files в файле настроек.");
    assert_eq!(much.details, "Чтобы сохранять больше, увеличьте checkpoints_max_mib в файле настроек.");
}

/// The words of the refusal come from `checkpoint` in English and with no thousands told apart; the window reads the number out of them, so that it is said as every other count is, with the
/// noun that goes with it (after `более` a number that ends in one has the singular of the genitive and the others the plural).
#[test]
fn the_limit_of_files_is_said_with_its_thousands_and_the_noun_that_goes_with_the_number() {
    let said = |count: usize| undo_state(&too_big(&format!("more than {count} files"))).reason;
    assert_eq!(said(1), "This folder has more than 1 file, which is too many for undo to keep.");
    assert_eq!(said(999), "This folder has more than 999 files, which is too many for undo to keep.");
    assert_eq!(said(1_234_567), "This folder has more than 1,234,567 files, which is too many for undo to keep.");
    let _speaking = i18n::forced::speak(Lang::Ru);
    let table = [
        (1, "1", "файла"),
        (2, "2", "файлов"),
        (5, "5", "файлов"),
        (11, "11", "файлов"),
        (21, "21", "файла"),
        (22, "22", "файлов"),
        (101, "101", "файла"),
        (1_000, "1\u{a0}000", "файлов"),
        (50_000, "50\u{a0}000", "файлов"),
        (1_000_001, "1\u{a0}000\u{a0}001", "файла"),
    ];
    for (count, shown, noun) in table {
        let reason = said(count);
        assert!(reason.starts_with(&format!("В этой папке более {shown} {noun}:")), "{count}: {reason}");
    }
}

#[test]
fn words_of_a_shape_that_the_window_cannot_read_a_limit_out_of_are_said_as_they_come() {
    for what in ["too many files", "more than many files", "more than 5 folders"] {
        let state = undo_state(&too_big(what));
        assert_eq!(state.reason, format!("This folder has {what}, which is too many for undo to keep."));
        assert_eq!(state.details, "To keep more, raise checkpoints_max_files in the settings file.", "{what}");
    }
}
