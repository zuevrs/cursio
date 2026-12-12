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
    assert_eq!(many.reason, "This folder has more than 50000 files, which is too many for undo to keep.");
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
    assert_eq!(many.reason, "В этой папке more than 50000 files: это слишком много файлов, чтобы отмена могла их сохранить.");
    let much = undo_state(&too_big("more than 2.0 GiB of files"));
    assert_eq!(much.reason, "В этой папке more than 2.0 GiB of files: это слишком большой объём, чтобы отмена могла его сохранить.");
    // The key that raises the limit is the config's word and is put into the sentence of the table as it is.
    assert_eq!(many.details, "Чтобы сохранять больше, увеличьте checkpoints_max_files в файле настроек.");
    assert_eq!(much.details, "Чтобы сохранять больше, увеличьте checkpoints_max_mib в файле настроек.");
}
