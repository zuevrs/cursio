//! What the rows of Claude Code's and Codex's own screens say that a person chose on them (`session_picks_screen`).
//!
//! The screens are put together row for row as the real ones were drawn (Claude Code 2.1.295 and Codex 0.166.0 at 110 by 34, a start with nothing sent): the header, the blank rows, the box
//! and its rules, so that a reader that looks in the wrong place finds a word that is not there. A word is a hint for a screen that sent nothing, so the tests also say where the same
//! words are NOT read (the middle of a screen, a menu over the rows, another agent). No agent runs.

use super::session_picks::{Found, Pick};
use super::session_picks_screen::{fill, read};
use crate::chat::{Choose, Setting};
use crate::sessions::Product;
use std::cell::Cell;

/// The rows under the box of Claude Code's start, as a press of Shift+Tab walks them: the first is `auto`, and the screen gives the id the Thread's list has for each.
const MODES: [(&str, &str); 4] = [
    ("  ⏵⏵ auto mode on (shift+tab to cycle) · ← for agents", "auto"),
    ("  ⏸ manual mode on · ← for agents", "default"),
    ("  ⏵⏵ accept edits on (shift+tab to cycle) · ← for agents", "acceptEdits"),
    ("  ⏸ plan mode on (shift+tab to cycle) · ← for agents", "plan"),
];

fn pick(word: &str) -> Option<Pick> {
    Some(Pick::Is(word.to_string()))
}

/// The level's row above Claude Code's box: on the right of the screen.
fn level_row(word: &str) -> String {
    format!("{:>110}", format!("◈ {word} · /effort"))
}

/// Claude Code's start in 34 rows: the header, blank rows, `above` the box, the box with `typed` rows in it, a blank row and the mode row `foot` as the last.
fn claude(above: &str, typed: &[&str], foot: &str) -> String {
    let rule = "─".repeat(110);
    let mut rows: Vec<String> = ["", "  ▐▛███▛█   Claude Code v2.1.295", " ▝▜██████▀  deepseek-official · API Usage Billing", "  ▝▝   ▝▝   /private/tmp/live/work-c103-claude-110"].map(String::from).into();
    let box_and_foot: Vec<String> = [above.to_string(), rule.clone()].into_iter().chain(typed.iter().map(|row| row.to_string())).chain([rule, String::new(), foot.to_string()]).collect();
    while rows.len() + box_and_foot.len() < 34 {
        rows.push(String::new());
    }
    rows.extend(box_and_foot);
    rows.join("\n")
}

/// Codex's start in 34 rows: the banner, blank rows, the box, a blank row, the `status` row and under it the `hint` row (which a screen with words typed in the box does not have).
fn codex(status: &str, hint: Option<&str>) -> String {
    let mut rows: Vec<String> = ["", "  >_ OpenAI Codex (v0.166.0)", "     /private/tmp/live/work-c103-codex-110"].map(String::from).into();
    let tail: Vec<String> = ["› Ask Codex to do anything".to_string(), String::new(), status.to_string()].into_iter().chain(hint.map(String::from)).collect();
    while rows.len() + tail.len() < 34 {
        rows.push(String::new());
    }
    rows.extend(tail);
    rows.join("\n")
}

const CODEX_HINT: &str = "  ← for agents · ? for shortcuts";

fn choice(value: &str) -> Choose {
    Choose { value: value.to_string(), name: value.to_string(), note: String::new(), group: String::new() }
}

fn option(id: &str, category: &str, current: &str, values: &[&str]) -> Setting {
    Setting { id: id.to_string(), name: id.to_string(), category: category.to_string(), current: current.to_string(), choices: values.iter().map(|value| choice(value)).collect(), note: String::new() }
}

// ---- Claude Code ---------------------------------------------------------------------------------------------------------------------

#[test]
fn the_mode_row_under_claudes_box_gives_the_mode_in_the_words_the_thread_has_for_it() {
    for (row, id) in MODES {
        assert_eq!(read(Product::Claude, &claude("", &["❯"], row)), Found { mode: pick(id), ..Found::default() }, "{row}");
    }
    // Words typed in the box take the hint off the end of the row, and the mode is the same; so does a row or two that the screen keeps under it.
    let typed = "  ⏸ plan mode on (shift+tab to cycle)";
    assert_eq!(read(Product::Claude, &claude("", &["❯ half typed words"], typed)).mode, pick("plan"));
    assert_eq!(read(Product::Claude, &format!("{}\n  2 background tasks\n", claude("", &["❯"], typed))).mode, pick("plan"));
    assert_eq!(read(Product::Claude, &format!("{}\n  2 background tasks\n  press down to manage them\n", claude("", &["❯"], typed))).mode, pick("plan"), "the room is for two rows under it");
    // The words are the choices of the Thread's own list: laid over a Thread that held another mode they name its `auto`, `default`, `acceptEdits` and `plan`.
    let held = [option("mode", "mode", "default", &["default", "acceptEdits", "plan", "auto"])];
    for (row, id) in MODES {
        let found = read(Product::Claude, &claude("", &["❯"], row));
        assert_eq!(found.over(&held)[0].current, id, "{row}");
    }
}

#[test]
fn the_level_above_claudes_box_is_read_when_it_is_one_of_its_five_and_the_model_never_is() {
    for word in ["low", "medium", "high", "xhigh", "max"] {
        let found = read(Product::Claude, &claude(&level_row(word), &["❯"], MODES[0].0));
        assert_eq!(found, Found { effort: pick(word), mode: pick("auto"), ..Found::default() }, "{word}");
    }
    // The row as a shorter screen draws it, with a prompt of several wrapped rows between it and the mode.
    let wrapped = ["❯ alpha bravo charlie delta echo foxtrot golf hotel india juliet", "  kilo lima mike november oscar papa quebec romeo sierra tango", "  oscar papa quebec romeo sierra tango"];
    assert_eq!(read(Product::Claude, &claude("      ◈ high · /effort", &wrapped, MODES[0].0)).effort, pick("high"));
    // A word that is none of the five (Claude's own `auto` setting, a word of a later version) is not a level to ask the Thread for.
    for word in ["auto", "ultra", "Max level", ""] {
        assert_eq!(read(Product::Claude, &claude(&level_row(word), &["❯"], MODES[0].0)).effort, None, "{word:?}");
    }
    // The header names the model by its display name: it is never read.
    assert_eq!(read(Product::Claude, &claude(&level_row("max"), &["❯"], MODES[0].0)).model, None);
}

#[test]
fn a_claude_screen_with_no_such_rows_says_nothing() {
    // The hint of a box with two rows in it stands where the level was; a footer that is the old one; no screen; a mode that is not read.
    let two_rows = claude("                                                                                        ctrl+g to edit in Vim", &["❯ first line of two", "  second line of two"], "  ? for shortcuts");
    for screen in [two_rows, claude("", &["❯"], "  ? for shortcuts"), String::new(), claude("", &["❯"], "  ⏵⏵ bypass permissions on (shift+tab to cycle) · ← for agents"), claude("", &["❯"], "  ⏸ plan mode off")] {
        assert_eq!(read(Product::Claude, &screen), Found::default(), "{screen}");
    }
}

#[test]
fn the_same_words_in_the_middle_of_a_screen_are_not_the_screens_own_rows() {
    // An answer that quotes both rows, a screen's height above the box, with the real footer under the box and no level row.
    let quoted = ["  The status row reads:", "  ⏸ plan mode on (shift+tab to cycle) · ← for agents", "  and above the box:", &level_row("low")];
    let answer: Vec<String> = quoted.iter().map(|row| row.to_string()).chain((1..=20).map(|n| format!("  line {n} of the answer"))).collect();
    let mut rows: Vec<&str> = answer.iter().map(String::as_str).collect();
    let rule = "─".repeat(110);
    rows.extend([rule.as_str(), "❯", rule.as_str(), "", MODES[0].0]);
    assert_eq!(read(Product::Claude, &rows.join("\n")), Found { mode: pick("auto"), ..Found::default() });
    // And with the footer gone (a menu is over the box), what is left of the quote is not a footer either.
    rows.truncate(rows.len() - 5);
    assert_eq!(read(Product::Claude, &rows.join("\n")), Found::default());
}

// ---- Codex ---------------------------------------------------------------------------------------------------------------------------

#[test]
fn codexs_status_row_gives_the_level_after_the_models_name_and_never_the_model() {
    for word in ["low", "medium", "high", "xhigh", "ultra"] {
        let status = format!("  GPT-6.1-Sol {word} · /private/tmp/live/work-footer-codex");
        assert_eq!(read(Product::Codex, &codex(&status, Some(CODEX_HINT))), Found { effort: pick(word), ..Found::default() }, "{word}");
    }
    // A folder under the person's home, and a model whose name has more than one word.
    assert_eq!(read(Product::Codex, &codex("  GPT-6.1 Sol  medium · ~/work/cursio", Some(CODEX_HINT))).effort, pick("medium"));
    // The first screen of a start says `default` where nothing was chosen: that is no level to ask for. A row that says a title after the folder, or that has no folder, is not the shape.
    for status in ["  GPT-6.1-Sol default · /private/tmp/live/work-footer-codex", "  GPT-6.1-Sol ultra · /private/tmp/live/work-c103-codex-110 · Reply with PONG", "  GPT-6.1-Sol ultra", "  GPT-6.1-Sol ultra · reasoning"] {
        assert_eq!(read(Product::Codex, &codex(status, Some(CODEX_HINT))), Found::default(), "{status}");
    }
    // It is the row ABOVE the hint of the last row: with no hint under it (words typed in the box), or the rows the other way round, nothing is read.
    let status = "  GPT-6.1-Sol ultra · /private/tmp/live/work-footer-codex";
    assert_eq!(read(Product::Codex, &codex(status, None)), Found::default());
    assert_eq!(read(Product::Codex, &format!("{CODEX_HINT}\n{status}")), Found::default());
}

#[test]
fn a_codex_screen_that_shows_its_model_list_says_nothing() {
    // The menu `/model` opens: the levels are in its rows, none of them is the status row, and the status row is under it no more.
    let list = "  Select Model and Effort\n  Switch between models and the reasoning effort of the one you pick\n\n› 1. GPT-6.1-Sol (current)  Latest model, ultra by default\n  2. GPT-6.1-Terra\n\n  Press enter to select reasoning effort, or esc to dismiss.";
    assert_eq!(read(Product::Codex, list), Found::default());
    let levels = "  Select Reasoning Level for GPT-6.1-Sol\n\n  1. low\n  2. medium\n  3. high\n› 4. ultra (current)\n\n  Press enter to confirm or esc to go back to model selection.";
    assert_eq!(read(Product::Codex, levels), Found::default());
}

#[test]
fn only_claude_code_and_codex_screens_are_read() {
    let screens = [claude(&level_row("max"), &["❯"], MODES[0].0), codex("  GPT-6.1-Sol ultra · /private/tmp/live/work-footer-codex", Some(CODEX_HINT))];
    for product in [Product::Omp, Product::Pi, Product::Cursor, Product::OpenCode, Product::Gemini, Product::Dsh] {
        for screen in &screens {
            assert_eq!(read(product, screen), Found::default(), "{product:?}");
        }
    }
    // Claude's rows say nothing on Codex's screen, and Codex's say nothing on Claude's: each agent is read by its own shape.
    assert_eq!(read(Product::Codex, &screens[0]), Found::default());
    assert_eq!(read(Product::Claude, &screens[1]), Found::default());
}

// ---- laid under the files ------------------------------------------------------------------------------------------------------------

#[test]
fn a_kind_a_file_said_stays_the_files_and_the_screen_fills_the_rest() {
    let screen = || Some(claude(&level_row("max"), &["❯"], MODES[0].0));
    // Nothing from files: both words of the screen.
    let found = fill(Found::default(), Product::Claude, screen);
    assert_eq!(found, Found { effort: pick("max"), mode: pick("auto"), ..Found::default() });
    // A mode that a file ran with, and a level that a file named, are not taken from the screen; the kind that is left is.
    let files = Found { mode: Some(Pick::Ran("plan".to_string())), ..Found::default() };
    assert_eq!(fill(files, Product::Claude, screen), Found { effort: pick("max"), mode: Some(Pick::Ran("plan".to_string())), ..Found::default() });
    let files = Found { effort: pick("low"), model: pick("opus"), named: vec![("effort".to_string(), "high".to_string())], ..Found::default() };
    let filled = fill(files, Product::Claude, screen);
    assert_eq!(filled, Found { effort: pick("low"), model: pick("opus"), mode: pick("auto"), named: vec![("effort".to_string(), "high".to_string())] });
}

#[test]
fn the_screen_is_asked_for_only_where_it_can_be_read_and_something_is_left_to_fill() {
    let asked = Cell::new(0);
    let screen = || {
        asked.set(asked.get() + 1);
        Some(claude(&level_row("max"), &["❯"], MODES[0].0))
    };
    // Another agent's screen, and a Claude pane whose files said both kinds: not asked.
    assert_eq!(fill(Found::default(), Product::Cursor, screen), Found::default());
    let both = Found { effort: pick("high"), mode: pick("plan"), ..Found::default() };
    assert_eq!(fill(both.clone(), Product::Claude, screen), both);
    assert_eq!(asked.get(), 0);
    // A screen that is not at rest (scrolled back, folded: it has no text to give) fills nothing.
    assert_eq!(fill(Found::default(), Product::Claude, || None), Found::default());
    fill(Found::default(), Product::Codex, screen);
    assert_eq!(asked.get(), 1);
}
