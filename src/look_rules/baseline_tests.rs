//! A row that sets two sizes of words on "one baseline" is crooked by half a point (b42, the owner's "why is the text crooked in the rows",
//! 2026-10-21, `fix18_row_look`). A text in GPUI is no item with a baseline for a flex row: `items_baseline()` falls back to the bottom of
//! the two boxes, and the baseline of a text stands a fixed part of its size above its bottom, so the smaller text rides 0.4 to 0.6 points
//! off the larger one (12.5 and 11: 0.6; 13 and 11.5: 0.7). The cure that the window has is ONE size on a line (`workspace::name_and_rest`: the
//! weight and the quiet ink tell the name from what follows it), and this file keeps the old way from coming back: a source file may say
//! `items_baseline()` only as many times as its row here, each with its reason, and the table only gets shorter.

use super::*;

/// The files that still say `items_baseline()`: the path, how many times, and why the line is right.
const BASELINES: &[(&str, usize, &str)] = &[
    ("src/chat_ui/ask_card.rs", 2, "the number of a question and its words, and the letter of an answer and its words, are of one size on each line: one box, one baseline"),
    (
        "src/chat_ui/effort_card/card.rs",
        1,
        "the head of the slider: `Effort` in the menu's words and the level's name at 15 points are a DESIGNED pair (a label and the figure it labels), which is \
         a look of its own (design16) and is not made one size without his word",
    ),
    // The four below are a name and what follows it on one line, as the rows that b42 mended were: they are still crooked by half a point, and
    // making them one size makes the second text as large as the first in a dense list, which changes what he SEES (a choice, not built:
    // way A is `name_and_rest` at the name's size, way B is to leave them). Each row goes when he says A.
    (
        "src/workspace/card/ship_view.rs",
        1,
        "CHOICE (b42): a changed file's name (13) and its folders or the word that says what happened to it (11) in the Changes list; at one size the folders \
         take a fifth more room in a list that is already cut from the middle",
    ),
    (
        "src/settings_ui/tools_page.rs",
        1,
        "CHOICE (b42): the name of a row of the Tools page (13.5) and the word of where it stands (12), `Has tools` and `No tools`",
    ),
    (
        "src/settings_ui/catalogue_page/rows.rs",
        1,
        "CHOICE (b42): an agent's name (13.5), how it stands (12), `default`, `yours` (11.5) and the newer version (12) on the line of a row of the agents' page",
    ),
    (
        "src/chat_ui/omp_settings/sheet.rs",
        1,
        "CHOICE (b42): the name of omp's setting (13.5) and the tab that holds it (11.5) in the sheet's rows",
    ),
];

const CALL: &str = ".items_baseline()";

#[test]
fn no_row_sets_two_sizes_of_words_on_a_baseline_that_a_text_does_not_have() {
    let mut found: Vec<(String, usize)> = programs()
        .into_iter()
        .filter_map(|(path, text)| {
            // A comment may name the call (this file does); only a line of code sets a row.
            let count = text.lines().filter(|line| !line.trim_start().starts_with("//")).map(|line| line.matches(CALL).count()).sum::<usize>();
            (count > 0).then_some((path, count))
        })
        .collect();
    found.sort();
    let mut misses = String::new();
    for (path, count) in &found {
        match BASELINES.iter().find(|(file, ..)| file == path) {
            None => misses.push_str(&format!(
                "{path} sets {count} row(s) with `items_baseline()`: a name and what follows it are ONE size on one line \
                 (`name_and_rest`), or a pair that is one size and `items_center()`\n"
            )),
            Some((_, most, _)) if count > most => {
                misses.push_str(&format!("{path} has {count} `items_baseline()` and its row says {most}\n"))
            }
            Some(_) => {}
        }
    }
    for (path, most, _) in BASELINES {
        let count = found.iter().find(|(file, _)| file == path).map_or(0, |(_, count)| *count);
        if count < *most {
            misses.push_str(&format!("{path} has {count} `items_baseline()` and its row says {most}: the table only gets shorter, mend the row\n"));
        }
    }
    assert!(misses.is_empty(), "\n{misses}");
}

#[test]
fn every_row_of_the_table_says_why_the_line_is_right() {
    for (path, most, why) in BASELINES {
        assert!(*most > 0 && why.len() > 40, "{path}: a row says how many and why");
    }
}
