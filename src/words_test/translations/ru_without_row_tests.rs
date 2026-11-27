//! The meter of the Russian table: how many of the texts that the code asks for through `tr!`, `tr_f!`, `tr_n!` and `tr_const!` have no row in `i18n/ru.tsv` yet, by the seven areas of
//! `BARE_ENGLISH` (the same `row_of`, by the file where a text stands first). `BARE_ENGLISH` counts what the code does not ask for yet; this counts what it asks for and the table does
//! not say yet, which is what a Russian window still shows in English.
//!
//! The test fails when a count RISES: a text asked for through `tr!` from now on brings its row with it, and the failure says the number that the area has now. It does not fail when a
//! count falls, so that two packs that each add rows never turn one another red. The pack that adds rows of an area lowers the row of `RU_WITHOUT_ROW` to what is left, and the pack
//! that brings an area to 0 sets its row to 0, which the test then holds there.

use super::*;

/// The texts that the code asks for and the table of Russian has no row for, in the areas of `BARE_ENGLISH` and in its order: a text with a word in it (`has_words`; a text that is
/// only holes and signs is no text that a language says), counted once, in the area of the file where it stands first.
///
/// The numbers are those of the tree where the meter landed (2026-11-26) plus what was in the lane in the same hours, scanned on the sum of both, so that no order of landing turns a
/// tail red: the work that had asked for texts before the meter existed brings 2 more of Thread and 99 more of Other window files (a pack that wrapped bare English in `tr!` and
/// wrote no row yet), and the areas that fell since the meter was written (Workspace, Palette, Rail) are set to what they are now. The pack that lands last lowers a row to what is left.
/// The Russian stack of the window (2026-11-26) takes the rows of the other areas down and leaves Other window files at 330: the 99 texts of the last slice of that area were asked for through `tr!`
/// before their rows were written, and the rows of that area are still to come.
const RU_WITHOUT_ROW: [(&str, usize); 7] = [
    // 465 where the stack lands without the pack of the past rows (464 with it; the scanner of this file said so on both sums).
    // Raised to 867 where the third slice of the Workspace files was put behind the language layer (`i18n_workspace_c`, his A1033): 544 texts of the area are asked for through `tr!`, `tr_f!`, `tr_n!` and
    // `tr_const!` that were bare, and the slice writes only the three rows that its own tests read, so 407 more texts have no row yet (460 were found on main, 867 are found now: the scanner of this file said so).
    // The rows of the area are still to come, as those of Other window files are; the pack that writes them lowers this row to what is left.
    // Lowered where batch 95 (the keys, the Services, the Diagnostics cards and the screen reader's names) met the three: Settings 723 to 719 and Thread 1075 to 1073 (the scanner of this file said so on the sum).
    // Lowered where the batches 89, 90 and 92 of 2026-11-27 met in one landing: 867 to 861, 729 to 723, 1086 to 1075, 329 to 328, 568 to 564 and 205 to 204 (the scanner of this file said so on the sum;
    // each batch alone was scanned on its own base).
    // Raised to 1242 where the fourth slice of the Workspace files was put behind the language layer (`i18n_workspace_d`, his A1033): 386 more texts of the area are asked for through `tr!`, `tr_f!`, `tr_n!` and
    // `tr_const!` that were bare, and the slice writes only the five rows that its own tests read, so 381 more texts have no row yet (861 were found on main, 1242 are found now: the scanner of this file said so).
    // The rows of the area are still to come, as those of the third slice are; the pack that writes them lowers this row to what is left.
    ("Workspace", 1242),
    // 0: every text that the Settings window and its pages ask for has its Russian row (the count was 729 where the third slice of the Settings files asked for 303 more texts before their rows were written). A text of these files that is
    // asked for from now on brings its row with it, and the test holds the area here.
    ("Settings", 0),
    ("Thread", 1073),
    ("Other window files", 328),
    ("Palette", 564),
    ("Rail, Manager, Board", 0),
    ("Thread states, Welcome, Controls, Notifications, Updates, Error words", 204),
];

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

#[test]
fn the_texts_asked_for_that_have_no_russian_row_only_fall() {
    let now = counts(&without_row(asked(), RU));
    let mut wrong = Vec::new();
    for (((area, kept), found), (named, _)) in RU_WITHOUT_ROW.iter().zip(now).zip(BARE_ENGLISH.iter()) {
        assert_eq!(area, named, "RU_WITHOUT_ROW has the areas of BARE_ENGLISH, in its order");
        if found > *kept {
            wrong.push(format!("{area}: {found} texts have no row in i18n/ru.tsv, and the table allows {kept}"));
        }
    }
    assert!(
        wrong.is_empty(),
        "A text that the code asks for through `tr!`, `tr_f!`, `tr_n!` or `tr_const!` brings its row with it: add it to i18n/ru.tsv (the English text, a tab, the Russian words). \
         These areas have more texts without a row than their number in RU_WITHOUT_ROW (src/words_test/translations/ru_without_row_tests.rs):\n{}\n(all areas now: {now:?})",
        wrong.join("\n")
    );
}

#[test]
fn the_table_of_the_meter_has_the_areas_of_the_plan_in_its_order_and_a_count_is_never_above_the_texts_asked_for() {
    assert!(RU_WITHOUT_ROW.iter().map(|(area, _)| area).eq(BARE_ENGLISH.iter().map(|(area, _)| area)));
    let asked = asked();
    let total: usize = RU_WITHOUT_ROW.iter().map(|(_, kept)| kept).sum();
    assert!(total <= asked.plain.len() + asked.counted.len(), "{total} texts without a row, and the code asks for {} in all", asked.plain.len() + asked.counted.len());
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
}

#[test]
fn the_file_of_a_place_is_what_stands_before_the_last_colon() {
    assert_eq!(file_of("src/palette.rs:120"), "src/palette.rs");
    assert_eq!(file_of("src/palette.rs"), "src/palette.rs");
}
