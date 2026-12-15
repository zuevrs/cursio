//! One count is one writing (b340, fix98 p1). Five places in the program set a number's thousands apart with a comma, each with the same
//! loop: `diff::thousands` (a `usize`), `chat::grouped` and `chat_checkpoint::grouped` (a `u64`), `import::grouped` and the dollars of
//! `pricing::cost_said`. `diff::thousands` is the home that has the tests and the most callers, and the two that b340 names went into it. This file keeps
//! it so: a lint reads the sources for a loop that asks for every third digit and pushes a comma, and finds it in `i18n.rs` once (`diff::thousands` asks it
//! for the language of the window) and in the files of the table OWED, which are outside the pack and wait; and the one place that said a count with `chat::grouped` and no test of its words, the
//! handoff brief, has its pin.

use std::path::{Path, PathBuf};

/// The files that still hold a copy of their own, and what is owed. The table only shrinks: a row goes with its copy, and a row whose file has
/// no copy any more fails the test, so that whoever mends the file takes the row out.
const OWED: [(&str, &str); 2] = [
    ("src/import.rs", "`pub fn grouped(usize)` has one caller (the Scrollback line of `comes`) and four asserts in `the_time_is_a_file_name`; the file is outside the pack of fix98, which found it as a fourth copy besides the three that b340 names"),
    ("src/pricing.rs", "`cost_said` sets the thousands of its dollars apart in a loop of its own (`$1,284`); the dollars are a `u64` before they are digits, so `diff::thousands` writes the same words; the file is outside the pack of fix98, which found it as a fifth copy"),
];

/// Every `.rs` file under `dir`, in the order of their names.
fn sources(dir: &Path, found: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    let mut entries: Vec<PathBuf> = entries.filter_map(|entry| entry.ok().map(|entry| entry.path())).collect();
    entries.sort();
    for path in entries {
        if path.is_dir() {
            sources(&path, found);
        } else if path.extension().is_some_and(|extension| extension == "rs") {
            found.push(path);
        }
    }
}

/// How many times the text sets the thousands of a number apart by hand: a line that asks for every third digit (`.is_multiple_of(3)`
/// or `% 3 == 0`) with a comma pushed in it or in one of the three lines after it.
fn hand_made_groupings(text: &str) -> usize {
    let lines: Vec<&str> = text.lines().collect();
    (0..lines.len())
        .filter(|&at| {
            let every_third = lines[at].contains(".is_multiple_of(3)") || lines[at].contains("% 3 == 0");
            // The comma is pushed as it is, or as the arm of the language that writes it (`Lang::En => ','`: the loop of `i18n::grouped` picks its separator by language).
            every_third
                && lines[at..lines.len().min(at + 4)].iter().any(|line| line.contains("push(',')") || line.contains("push_str(\",\")") || line.contains("Lang::En => ','"))
        })
        .count()
}

#[test]
fn the_lint_knows_the_loop_that_sets_the_thousands_apart_and_not_another_third() {
    let loop_of_the_four = "    for (at, digit) in digits.chars().enumerate() {\n        if at > 0 && (digits.len() - at).is_multiple_of(3) {\n            out.push(',');\n        }\n        out.push(digit);\n    }";
    assert_eq!(hand_made_groupings(loop_of_the_four), 1);
    assert_eq!(hand_made_groupings(&format!("{loop_of_the_four}\n{loop_of_the_four}")), 2);
    let old_style = "if (digits.len() - at) % 3 == 0 {\n    grouped.push_str(\",\");\n}";
    assert_eq!(hand_made_groupings(old_style), 1);
    let by_language = "if ix > 0 && (digits.len() - ix).is_multiple_of(3) {\n    out.push(match lang {\n        Lang::En => ',',\n        Lang::Ru => '\\u{a0}',\n    });\n}";
    assert_eq!(hand_made_groupings(by_language), 1);
    // A third that pushes no comma is no count, and a comma that is not pushed for a third is a list.
    assert_eq!(hand_made_groupings("let third = at.is_multiple_of(3);\nout.push('x');\nout.push('y');\nout.push('z');\nout.push(',');"), 0);
    assert_eq!(hand_made_groupings("names.push(',');"), 0);
}

#[test]
fn only_diff_thousands_sets_the_thousands_of_a_number_apart_in_the_program() {
    let root = crate::testkit::tree::root();
    let mut files = Vec::new();
    sources(&root.join("src"), &mut files);
    let mut found: Vec<(String, usize)> = Vec::new();
    for file in files {
        let name = file.strip_prefix(root).unwrap_or(&file).to_string_lossy().replace('\\', "/");
        if name.ends_with("chat_ui/tests/one_count.rs") {
            continue;
        }
        let Ok(text) = std::fs::read_to_string(&file) else { continue };
        let copies = hand_made_groupings(&text);
        if copies > 0 {
            found.push((name, copies));
        }
    }
    // MENDED to the new fact: the one loop is `i18n::grouped` now (it moved from `diff.rs`, which asks it for the language of the window), and it pushes the comma of the language that writes one.
    let mut wanted: Vec<(String, usize)> = vec![("src/i18n.rs".to_string(), 1)];
    wanted.extend(OWED.iter().map(|(file, _)| (file.to_string(), 1)));
    wanted.sort();
    assert_eq!(
        found, wanted,
        "`diff::thousands` is the one way to write a count (a number from 1,000 up has its commas); a count of tokens, bytes or MiB that comes as a `u64` goes in as `as usize`. A second loop of the kind is a second way, and a file of the table OWED with no loop is to be taken out of it"
    );
}

#[test]
fn the_handoff_says_how_long_the_message_it_cut_was_with_the_commas_of_every_count() {
    use crate::handoff::{Brief, DEFAULT_LIMIT, Extras, HandoffMode, Origin};
    for (length, said) in [(999_usize, "999"), (1_000, "1,000"), (1_234, "1,234"), (12_345, "12,345"), (1_234_567, "1,234,567")] {
        let brief = Brief { origin: Origin::default(), goal: "g".into(), asked: vec!["g".into()], asks: 1, touched: Vec::new(), plan: Vec::new(), last: "l".into(), last_len: length };
        for mode in [HandoffMode::Full, HandoffMode::SummaryAndDiff] {
            let text = brief.to_markdown_for(mode, &Extras::default(), DEFAULT_LIMIT);
            let line = format!("- the last message is cut ({said} characters in all)\n");
            assert!(text.contains(&line), "{mode:?}, {length}: {line:?} is not in\n{text}");
        }
    }
    // A message that was kept whole says nothing of its length.
    let whole = Brief { origin: Origin::default(), goal: "g".into(), asked: vec!["g".into()], asks: 1, touched: Vec::new(), plan: Vec::new(), last: "l".into(), last_len: 1 };
    assert!(!whole.to_markdown_for(HandoffMode::Full, &Extras::default(), DEFAULT_LIMIT).contains("characters in all"));
}

#[test]
fn a_row_of_the_table_of_owed_copies_still_has_its_copy() {
    let root = crate::testkit::tree::root();
    for (file, why) in OWED {
        let text = std::fs::read_to_string(root.join(file)).unwrap_or_default();
        assert_eq!(hand_made_groupings(&text), 1, "{file} has no copy of its own any more, so its row of OWED goes ({why})");
    }
}
