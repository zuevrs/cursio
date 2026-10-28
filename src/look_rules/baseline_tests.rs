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
    // The two below are a name and what follows it on one line, as the rows that b42 mended were, and they are still crooked by half a point.
    // Making them one size makes the second text as large as the first, which changes what he SEES, so they stay as his choice (b42): the other two
    // rows of the four, the Tools page and the Agents page, were mended to way A (fix104 g5: one size, the weight and the quiet ink tell the name
    // from the rest), and each of these goes when he says A for it.
    (
        "src/workspace/card/ship_view.rs",
        1,
        "CHOICE (b42, way B): a changed file's name (13) and its folders or the word that says what happened to it (11) in the Changes list; the folders \
         are already cut from the middle, and at one size they would take a fifth more room in a list that is cut already, so the row keeps its two sizes",
    ),
    (
        "src/workspace/card/turn_group.rs",
        2,
        "CHOICE (b42, way B, as `ship_view.rs`; build51): the list of what ONE turn changed is the Changes list's row for a past turn, a file's name (13) and \
         its folders (11), so it keeps that row's two sizes until he says A for the Changes list; and the line of the menu of the turns (`Turn 3` 12.5, when it \
         ended 11, how many files 11) was drawn so and is looked at with it; each goes when he says A for its row",
    ),
    (
        "src/chat_ui/omp_settings/sheet.rs",
        1,
        "CHOICE (b42): the name of omp's setting (13.5) and the tab that holds it (11.5) in the sheet's rows: the tab is a label that says where the setting \
         lives, not the rest of its name, and at the size of the name it would read as loud as the name",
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
