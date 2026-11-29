//! A frame that floats comes from `elevated`, and a new one written by hand fails here.
//!
//! What floats (a menu, a card, a tip, a sheet) is one of three steps of `design.rs` (`POP`, `CARD`, `SHEET`), and `Surface::elevated` hands out the whole frame of a step: the corner,
//! the fill of what floats, the shadow of the step, the one ring after it and the room inside. A box that says `.tone(.., Tone::Floating)` with a corner of a form (`.shaped(..)`) within four lines of it
//! writes that frame again by hand, and a frame written again drifts from the steps: a shadow said twice, a ring said in one place and left out
//! in another, a room that stands off the ladder. This test reads the program for such boxes (`.sheet_tone(..)` counts as well: it is the same fill
//! with the far shadow of a sheet). A file that still draws one has a row in `FRAMES` with how many and why it stays, a new one fails, and a row that says more than its file has fails
//! too: the table only gets shorter, as the one of `capsule_tests.rs` does. The two files that make a frame for the rest to ask for (`HOME`) are not read, and nor are the unit tests
//! of a file (`programs`).
//!
//! It is a grep and cannot see everything: a frame that is made in a helper and given its tone as an argument (`design::card::frame(theme, tone)`) says no `Floating` where it is drawn,
//! and a corner that stands more than four lines from its tone is not the same box to it.

use super::*;
use std::collections::{BTreeMap, BTreeSet};

/// The files that make a frame once, for the rest to ask for: the steps and `elevated` (`design.rs`), and the card's own frame and its sheet (`design/card.rs`).
const HOME: &[&str] = &["src/design.rs", "src/design/card.rs"];

/// How near a corner must stand to the tone, in lines, to be the same box's.
const NEAR: usize = 4;

/// The calls that give a box the corner of a form. A capsule form is a pill and is read by `capsule_tests.rs`.
const CORNER_CALLS: &[&str] = &[".shaped(", ".shaped_in(", ".shaped_top(", ".shaped_bottom(", ".shaped_left(", ".shaped_right(", ".rounded_by("];

/// What a pill says in the place of a corner of the rungs: a line with one of these is a capsule, and is not read here.
const CAPSULE_NAMES: &[&str] = &["Form::Round", "Form::Press", "Form::Switch", "Form::Plate", "Corner::CAPSULE", "in_plate()"];

/// Every file that makes a floating frame by hand: its path, how many, and why it stays. A file has one row; a new frame is taken from its step instead (`.elevated(&theme, design::POP)`,
/// `CARD` or `SHEET`), and a frame that is mended to one takes a number off its row.
const FRAMES: &[(&str, usize, &str)] = &[
    ("src/chat_ui.rs", 1, "the card that shows an attached picture beside the pointer is a tip of its own, with its gap and corner said by hand"),
    ("src/design/gallery.rs", 3, "the design gallery draws a sample rail, a sample menu and a sample popover by hand and does not ask the steps for them"),
    // Mended to the new fact of the rail's plate (build275 and build276): the capsule and the card are the plate's now, and only the bubble of the tip is made here.
    ("src/rail_ui.rs", 1, "the bubble of the rail's tip says its corner from the rail's own anatomy and takes no step"),
    ("src/settings_ui/customize.rs", 1, "the menu of scopes in the customize sheet says its ring and its shadow by hand beside the tone"),
    ("src/tsp_view.rs", 3, "a sheet, a question and a toast that are drawn from the nodes a program's own screen sent, each with its own corner"),
    ("src/view.rs", 3, "the question, the paste confirmation and the notice of a link that stand over a pane say their corner by hand"),
    ("src/view/app_link.rs", 1, "the sheet that asks before a link opens another program says its corner and its room by hand"),
    ("src/widgets.rs", 1, "`card`, the plain floating card that the settings and the welcome ask for and that `card_of` takes a step on"),
    ("src/workspace/browser_view.rs", 2, "the two bars of the browser that float over the page, one at its top and one at its foot, each with a corner of its own"),
    ("src/workspace/browser_view/annotating.rs", 1, "the one-line hint over the page while an element is picked says its corner and its room by hand, as the browser's two bars do"),
    ("src/workspace/card/ship_view.rs", 1, "the sheet that drops from the head of Ship has round lower corners only, which `elevated` does not say"),
    ("src/workspace/files_choice.rs", 1, "the bar over the files that sends the chosen ones to an agent says its corner and its room by hand"),
    ("src/workspace/panes.rs", 1, "the card of actions over a selection in a pane says its corner and its room by hand"),
    ("src/workspace/park/ghost.rs", 1, "what follows the pointer while a pane is carried has the height and the corner of a chip of its own"),
];

/// The line (from 1) of each floating frame that a program makes by hand: a `.tone(.., Tone::Floating)` or a `.sheet_tone(..)` with a corner call within `NEAR` lines before or after it.
/// A line of comment is not read.
fn hand_made_frames(text: &str) -> Vec<usize> {
    let lines: Vec<&str> = text.lines().collect();
    let in_code = |line: usize| !lines[line - 1].trim_start().starts_with("//");
    let corners: Vec<usize> = (1..=lines.len()).filter(|&line| in_code(line) && CORNER_CALLS.iter().any(|call| lines[line - 1].contains(call)) && !CAPSULE_NAMES.iter().any(|name| lines[line - 1].contains(name))).collect();
    let mut tones = Vec::new();
    for (at, _) in text.match_indices(".tone(") {
        let line = line_of(text, at);
        if in_code(line) && argument(text, at + ".tone".len(), 1).is_some_and(|tone| tone.ends_with("Tone::Floating")) {
            tones.push(line);
        }
    }
    for (at, _) in text.match_indices(".sheet_tone(") {
        let line = line_of(text, at);
        if in_code(line) {
            tones.push(line);
        }
    }
    tones.sort_unstable();
    tones.retain(|&line| corners.iter().any(|&corner| corner.abs_diff(line) <= NEAR));
    tones
}

/// How many floating frames each file makes by hand, for the files that make any, but for `HOME`.
fn frames_by_file(programs: &[(String, String)]) -> BTreeMap<String, usize> {
    programs
        .iter()
        .filter(|(path, _)| !HOME.contains(&path.as_str()))
        .filter_map(|(path, text)| {
            let drawn = hand_made_frames(text).len();
            (drawn > 0).then(|| (path.clone(), drawn))
        })
        .collect()
}

/// What is wrong between the frames that the files make by hand and the table that says them.
fn faults(found: &BTreeMap<String, usize>, table: &[(&str, usize, &str)]) -> Vec<String> {
    let mut faults = Vec::new();
    let mut seen = BTreeSet::new();
    for (path, said, reason) in table {
        if !seen.insert(*path) {
            faults.push(format!("{path} has two rows"));
        }
        if reason.split_whitespace().count() < 5 {
            faults.push(format!("{path}: the reason is not in words: {reason:?}"));
        }
        let drawn = found.get(*path).copied().unwrap_or(0);
        if *said > drawn {
            faults.push(format!("{path}: the row says {said} frames and the file makes {drawn} by hand: mend the table down"));
        }
        if *said < drawn {
            faults.push(format!("{path}: the file makes {drawn} floating frames by hand and the row says {said}: a new one takes its step (`.elevated(&theme, design::POP)`, `CARD` or `SHEET`)"));
        }
    }
    for (path, drawn) in found {
        if !seen.contains(path.as_str()) {
            faults.push(format!(
                "{path} makes {drawn} floating frame(s) by hand and no row says so: take the step of what floats (`.elevated(&theme, design::POP)`, `CARD` or `SHEET`) in place of a tone and a corner of its own"
            ));
        }
    }
    faults
}

#[test]
fn a_floating_frame_comes_from_its_step_and_every_one_made_by_hand_is_in_the_table_and_the_table_only_gets_shorter() {
    let found = frames_by_file(&programs_with(true));
    let faults = faults(&found, FRAMES);
    assert!(faults.is_empty(), "the floating frames made by hand are not as the table says:\n{}", faults.join("\n"));
}

/// A new menu written the way the steps were made to end: its corner, its fill of what floats and its room said by hand.
const NEW_MENU: &str = "\
fn new_menu(theme: &Theme) -> Div {
    div()
        .flex()
        .flex_col()
        .p(px(6.0))
        .shaped(Form::Control)
        .tone(&theme, Tone::Floating)
        .child(row)
}
";

/// The same menu asking its step for the frame.
const FROM_ITS_STEP: &str = "\
fn the_same_menu(theme: &Theme) -> Div {
    div().flex().flex_col().elevated(&theme, design::POP).child(row)
}
";

#[test]
fn a_new_frame_written_by_hand_fails_the_table_and_one_taken_from_its_step_does_not() {
    let program = |text: &str| vec![("src/new_menu.rs".to_string(), text.to_string())];
    let found = frames_by_file(&program(NEW_MENU));
    assert_eq!(found.get("src/new_menu.rs"), Some(&1), "the corner and the tone of the new menu are one frame made by hand: {found:?}");
    let fault = faults(&found, &[]);
    assert!(
        fault.len() == 1 && fault[0].starts_with("src/new_menu.rs makes 1 floating frame(s) by hand and no row says so"),
        "a frame that no row says must fail with its file's name: {fault:?}"
    );
    // A row that says it and why is as the table says; a row that says one frame too many, or too few, or says it twice, or says it in no words, is not.
    let row = ("src/new_menu.rs", 1, "a menu that waits for its step");
    assert!(faults(&found, &[row]).is_empty());
    assert!(faults(&found, &[("src/new_menu.rs", 2, row.2)])[0].contains("mend the table down"));
    assert!(faults(&found, &[("src/new_menu.rs", 0, row.2)])[0].contains("a new one takes its step"));
    assert!(faults(&found, &[row, row])[0].contains("has two rows"));
    assert!(faults(&found, &[("src/new_menu.rs", 1, "later")])[0].contains("the reason is not in words"));
    assert!(faults(&BTreeMap::new(), &[row])[0].contains("mend the table down"), "a row for a file that makes none is a fault: the table only gets shorter");
    // The same menu from its step makes none, and the files that make a frame for the rest are not read.
    assert!(frames_by_file(&program(FROM_ITS_STEP)).is_empty());
    for home in HOME {
        assert!(frames_by_file(&[(home.to_string(), NEW_MENU.to_string())]).is_empty(), "{home} makes frames for the rest to ask for");
    }
}

#[test]
fn the_grep_for_frames_reads_a_tone_and_a_corner_within_four_lines_in_any_form_and_leaves_the_rest() {
    let frames = hand_made_frames;
    assert_eq!(frames("div().shaped(Form::Control).tone(&theme, Tone::Floating);"), vec![1], "a frame said in one line");
    assert_eq!(
        frames("div()\n    .tone(\n        &theme,\n        design::Tone::Floating,\n    )\n    .shaped_bottom(Form::Card);"),
        vec![2],
        "a call wrapped over four lines, the tone named by its path, a corner of the lower side only"
    );
    assert_eq!(frames("div().shaped(Form::Panel).sheet_tone(theme);"), vec![1], "the fill of a sheet is the same fill");
    // What is not a frame made by hand.
    assert!(frames("div().shaped(Form::Control).tone(&theme, Tone::Raised);").is_empty(), "not what floats");
    assert!(frames("div().shaped(Form::Control).hover_tone(&theme, Tone::Floating);").is_empty(), "a hover is no frame");
    assert!(frames("div().shaped(Form::Press).tone(&theme, Tone::Floating);").is_empty(), "a pill is read by the table of capsules");
    assert!(
        frames("// div().shaped(Form::Control).tone(&theme, Tone::Floating) is said here in words\n/// and .shaped(Form::Control) with .sheet_tone(theme)").is_empty(),
        "a comment"
    );
    assert!(frames("div().elevated(&theme, design::POP).shaped(Form::Control);").is_empty(), "the call of the step itself");
    assert!(frames("").is_empty());
    // How near: the tone is on line 6, and a corner four lines before it or after it is the same box; five is another.
    let corner_on = |line: usize| {
        let mut lines = ["    .flex()"; 11];
        lines[5] = "    .tone(&theme, Tone::Floating)";
        lines[line - 1] = "    .shaped(Form::Control)";
        lines.join("\n")
    };
    assert_eq!(frames(&corner_on(2)), vec![6], "four lines before the tone");
    assert_eq!(frames(&corner_on(10)), vec![6], "four lines after the tone");
    assert!(frames(&corner_on(1)).is_empty(), "five lines before the tone is another box");
    assert!(frames(&corner_on(11)).is_empty(), "five lines after the tone is another box");
}
