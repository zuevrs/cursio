//! How a sentence of a failed start is kept from leaving one word alone on its last line (`keep_last_two`, `pack_adapter_first_start_offline_1203`, row 7: the Codex band said
//! `... Check the connection, then try` and `again` under it, and the Russian one `повторите` alone).

use super::keep_last_two;

#[test]
fn the_last_two_words_of_a_sentence_are_tied_with_a_space_that_does_not_break() {
    for (before, tied) in [
        ("Codex could not be downloaded: the network did not answer. Check the connection, then try again", "try\u{a0}again"),
        ("Claude Code не удалось скачать: сеть не отвечает. Проверьте соединение и повторите", "и\u{a0}повторите"),
        ("Claude Code stopped (exit code 1)", "code\u{a0}1)"),
    ] {
        let said = keep_last_two(before);
        assert!(said.ends_with(tied), "{said:?}");
        // Only that one space changed, so the rest of the sentence breaks where it did.
        assert_eq!(said.replace('\u{a0}', " "), before);
        assert_eq!(said.matches('\u{a0}').count(), 1, "{said:?}");
    }
}

#[test]
fn a_text_with_nothing_before_its_last_word_or_after_its_last_space_is_as_it_was() {
    for text in ["", "again", " ", " again", "again ", "Stopped"] {
        assert_eq!(keep_last_two(text), text, "{text:?}");
    }
}
