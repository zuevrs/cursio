//! The Russian table against the code: every text that the code asks for through `tr!`, `tr_f!`, `tr_n!` and `tr_const!` has a row in `i18n/ru.tsv`, so that a window that speaks Russian shows
//! no English where the code asked for the language. The test is exact: a text with no row fails it, wherever it stands, and its message gives the places and the count of each of the seven
//! areas of `BARE_ENGLISH` (by the file where a text stands first). A text that is meant to stay English is in `STAYS_ENGLISH` with its reason, and that list only shrinks.

use super::*;

/// The texts that the code asks for and that the Russian window keeps in English on purpose: the text, and why no row says it. A text with no word in it (`has_words`) owes no row and is
/// not listed. The list only shrinks: a text that gets a row leaves it (`the_texts_that_stay_english_are_asked_for_have_no_row_and_say_why`), and `STAYS_ENGLISH_NOW` goes down with it and
/// is never raised to let a text pass without its row.
const STAYS_ENGLISH: &[(&str, &str)] = &[];

/// How many texts `STAYS_ENGLISH` holds. Every text that is asked for has its row, so it holds none; the test fails both ways, as the count of `BARE_ENGLISH` does.
const STAYS_ENGLISH_NOW: usize = 0;

/// The file of a place that `asked()` gives (`src/palette.rs:120`).
fn file_of(place: &str) -> &str {
    place.rsplit_once(':').map_or(place, |(file, _)| file)
}

/// The texts of `asked` that have no row in `table`, as the areas count them: `(area, place, text, counted)`. A plain text has a row of two columns and a counted noun one of four, and
/// a text with no word in it (`has_words`) owes none.
fn without_row(asked: &Asked, table: &str) -> Vec<(usize, String, String, bool)> {
    let (mut plain, mut counted) = (BTreeSet::new(), BTreeSet::new());
    for (_, row) in i18n::rows(table) {
        match row {
            Row::Words { key, .. } => {
                plain.insert(i18n::unescape(key));
            }
            Row::Counted { key, .. } => {
                counted.insert(i18n::unescape(key));
            }
            Row::Bad => {}
        }
    }
    let owed = |texts: &BTreeMap<String, String>, said: &BTreeSet<String>, is_counted: bool| -> Vec<(usize, String, String, bool)> {
        texts
            .iter()
            .filter(|(text, _)| has_words(text) && !said.contains(*text))
            .map(|(text, place)| (row_of(file_of(place)), place.clone(), text.clone(), is_counted))
            .collect()
    };
    let mut all = owed(&asked.plain, &plain, false);
    all.extend(owed(&asked.counted, &counted, true));
    all
}

/// How many texts of each area have no row, in the order of `BARE_ENGLISH`.
fn counts(owed: &[(usize, String, String, bool)]) -> [usize; 7] {
    let mut now = [0; 7];
    for (area, ..) in owed {
        now[*area] += 1;
    }
    now
}

/// The texts of `owed` that the list `kept` does not hold.
fn unlisted<'a>(owed: &'a [(usize, String, String, bool)], kept: &[(&str, &str)]) -> Vec<&'a (usize, String, String, bool)> {
    owed.iter().filter(|(_, _, text, _)| !kept.iter().any(|(english, _)| english == text)).collect()
}

#[test]
fn every_text_that_the_code_asks_for_has_a_russian_row_or_stays_english_with_its_reason() {
    let owed = without_row(asked(), RU);
    let missing = unlisted(&owed, STAYS_ENGLISH);
    let names: Vec<String> = BARE_ENGLISH.iter().zip(counts(&owed)).map(|((area, _), count)| format!("{area}: {count}")).collect();
    assert!(
        missing.is_empty(),
        "A text that the code asks for through `tr!`, `tr_f!`, `tr_n!` or `tr_const!` brings its row with it: add it to i18n/ru.tsv (the English text, a tab, the Russian words; a counted noun has \
         three forms after it). A text that is meant to stay English goes into STAYS_ENGLISH (src/words_test/translations/ru_without_row_tests.rs) with its reason. These have no row \
         ({} in all; by area {names:?}):\n{}",
        missing.len(),
        missing.iter().map(|(_, place, text, counted)| format!("{place}: {text:?}{}", if *counted { " (a counted noun)" } else { "" })).collect::<Vec<_>>().join("\n")
    );
}

#[test]
fn the_texts_that_stay_english_are_asked_for_have_no_row_and_say_why() {
    let owed = without_row(asked(), RU);
    for (text, why) in STAYS_ENGLISH {
        assert!(!why.trim().is_empty(), "{text:?} stays English and says no reason");
        assert!(
            owed.iter().any(|(_, _, owed_text, _)| owed_text == text),
            "{text:?} is in STAYS_ENGLISH and is no text that the code asks for without a row now (it has a row, or the code does not ask for it): take it out of the list"
        );
    }
}

#[test]
fn the_list_of_texts_that_stay_english_only_shrinks() {
    assert_eq!(
        STAYS_ENGLISH.len(),
        STAYS_ENGLISH_NOW,
        "STAYS_ENGLISH holds this many texts and the number beside it says another: a text that gets its Russian row leaves the list and the number goes down; it is never raised to let a text pass without its row"
    );
}

#[test]
fn a_text_has_a_row_when_the_table_has_its_words_and_a_counted_noun_when_the_table_has_its_forms() {
    let mut asked = Asked { plain: BTreeMap::new(), counted: BTreeMap::new() };
    for (text, place) in [
        ("Open the folder", "src/settings_ui.rs:10"),
        ("Close the folder", "src/settings_ui/rows.rs:20"),
        ("Line one\nand two", "src/chat_ui/render.rs:5"),
        ("{n}%", "src/chat_ui/render.rs:6"),
        ("Back to {name}", "src/palette.rs:7"),
        ("Hello", "src/welcome_ui.rs:8"),
        ("A new file of the vendors", "src/vendors/claude.rs:9"),
    ] {
        asked.plain.insert(text.to_string(), place.to_string());
    }
    for (text, place) in [("{n} tab", "src/workspace/tabs.rs:1"), ("{n} file", "src/workspace/card.rs:2"), ("{n} chip", "src/rail_ui.rs:3")] {
        asked.counted.insert(text.to_string(), place.to_string());
    }
    // `{n} file` has a plain row only, which is no row of a counted noun; `{n} chip` is said in its three forms.
    let table = "# a note\n\nOpen the folder\tОткрыть папку\nLine one\\nand two\tСтрока один\\nи два\nHello\tПривет\n{n} file\t{n} файл\n{n} chip\t{n} чип\t{n} чипа\t{n} чипов\n";
    let owed = without_row(&asked, table);
    let named: Vec<(usize, &str)> = owed.iter().map(|(area, _, text, _)| (*area, text.as_str())).collect();
    assert_eq!(
        named,
        [(OTHER, "A new file of the vendors"), (PALETTE, "Back to {name}"), (SETTINGS, "Close the folder"), (WORKSPACE, "{n} file"), (WORKSPACE, "{n} tab")],
        "a text with no row, in the area of its file; no text that is only holes and signs; a counted noun with a plain row has none"
    );
    assert_eq!(counts(&owed), [2, 1, 0, 1, 1, 0, 0]);
    assert!(owed.iter().filter(|(.., counted)| *counted).all(|(_, _, text, _)| text.starts_with("{n} ")));
    // A text that is listed with its reason is not asked for a row; one that is not listed still is.
    let kept = [("Close the folder", "a name that the window shows as it is")];
    let left = unlisted(&owed, &kept);
    let still: Vec<&str> = left.iter().map(|(_, _, text, _)| text.as_str()).collect();
    assert_eq!(still, ["A new file of the vendors", "Back to {name}", "{n} file", "{n} tab"]);
}

#[test]
fn the_file_of_a_place_is_what_stands_before_the_last_colon() {
    assert_eq!(file_of("src/palette.rs:120"), "src/palette.rs");
    assert_eq!(file_of("src/palette.rs"), "src/palette.rs");
}
