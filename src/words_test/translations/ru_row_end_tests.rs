//! The last mark of a row. An English text that ends with a full stop, a question mark, an exclamation mark or a colon has a Russian row that ends with the same mark. A row that lost its last
//! words ends in a letter and reads as a whole sentence to anyone who does not hold the English beside it: one long row, the one about the permission to record the screen, stopped after a
//! verb and passed every other test. This pins what the table says and no word of the window.

use super::*;

/// The marks that end a sentence.
const MARKS: [char; 4] = ['.', '?', '!', ':'];

/// What a text ends with, once the escapes of the file are read and the spaces at its end are gone.
fn last_of(written: &str) -> Option<char> {
    i18n::unescape(written).trim_end().chars().last()
}

/// The rows whose English ends with a mark of `MARKS` and whose Russian, in each of the three forms of a counted noun, ends with another character: `(line, English, Russian)`.
fn lost_marks(table: &str) -> Vec<(usize, String, String)> {
    let mut lost = Vec::new();
    for (line, row) in i18n::rows(table) {
        let (key, said): (&str, Vec<&str>) = match row {
            Row::Words { key, words } => (key, vec![words]),
            Row::Counted { key, forms } => (key, forms.to_vec()),
            Row::Bad => continue,
        };
        let Some(mark) = last_of(key).filter(|mark| MARKS.contains(mark)) else { continue };
        for words in said {
            if last_of(words) != Some(mark) {
                lost.push((line, key.to_string(), words.to_string()));
            }
        }
    }
    lost
}

#[test]
fn a_row_that_ends_without_the_mark_its_english_ends_with_is_found_and_the_others_are_not() {
    let table = "# a note\n\
        Open it.\tОткрыть его.\n\
        Open it.\tОткрыть его\n\
        Is it open?\tОткрыто ли?\n\
        Is it open?\tОткрыто\n\
        Open it\tОткрыть его.\n\
        Hello\tПривет\n\
        Line one:\\nline two.\tСтрока один:\\nстрока два.\n\
        {n} file.\t{n} файл.\t{n} файла.\t{n} файлов\n\
        Back to {name}:\t{name}: назад\n";
    let lost = lost_marks(table);
    let found: Vec<(usize, &str)> = lost.iter().map(|(line, english, _)| (*line, english.as_str())).collect();
    assert_eq!(
        found,
        [(3, "Open it."), (5, "Is it open?"), (9, "{n} file."), (10, "Back to {name}:")],
        "a row that ends in another character than the English mark; no row whose English has no mark; every form of a counted noun is read"
    );
}

#[test]
fn every_russian_row_ends_with_the_mark_that_its_english_text_ends_with() {
    let lost = lost_marks(RU);
    assert!(
        lost.is_empty(),
        "A sentence of the table that ends with `.`, `?`, `!` or `:` says the same mark in Russian: these rows end in another character, which is how a row that lost its last words looks \
         (line of i18n/ru.tsv, English, Russian):\n{}",
        lost.iter().map(|(line, english, words)| format!("{line}: {english}\n   {words}")).collect::<Vec<_>>().join("\n")
    );
}
