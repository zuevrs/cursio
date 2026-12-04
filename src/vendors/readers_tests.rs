//! What the readers of the WHOLE screen say on the real screens (`fix203` t4; the 98 screens of seven newer agents were put beside the 44 on 2026-12-04). `draft_frame` reads the agent's box; three others look at the screen as it
//! is and are asked by the rail, the server and the window: `menu::find` (is a choice asked?), `agent_sense::seen` (is the agent at work, or asking?) and
//! `server::stops_on` (did the person stop it?). Each test is the table of one reader: what it says on every capture, and what it should say. Where the two
//! differ the gap is NAMED here (`KNOWN_GAPS`), so a later change that mends it is a red line over a fact to be taken off the list, never a silent change.

use super::draft_frame;
use super::real_screens_tests::{Screen, SCREENS};
use crate::agent_sense::{self, Seen};
use crate::menu::{self, Kind};

/// The screens that have words typed in the box of an agent whose card has a frame with a mark: where a reader of the box and a reader of the whole screen
/// must agree on what the words are. A box of bars (OpenCode, b4734) has no mark; its own table is `draft_frame_bar_tests`.
fn typed_in_a_frame() -> impl Iterator<Item = &'static Screen> {
    SCREENS.iter().filter(|screen| matches!(screen.state, "typed" | "typed_after_answer") && screen.frame().is_some_and(|frame| !frame.marks.is_empty()))
}

/// `screen` with the words that were typed in its box put as `words`, padded with spaces to the width of the words that stood there: a box with an edge at its
/// right (Droid, Grok) is read only where each row is as wide as the box, and the row of a box without one loses nothing by the spaces.
fn typed_as(screen: &Screen, words: &str) -> String {
    let typed = screen.typed.expect("a screen with typed words");
    assert!(screen.text.contains(typed), "{}", screen.label());
    screen.text.replace(typed, &format!("{words:<width$}", width = typed.chars().count()))
}

/// Whether the capture is a screen of the agent AT WORK. The rest are at the box (empty, typed, answered); omp's `working` file is the exception that is not
/// one: its text is the `answered` file's byte for byte, the capture was taken after the turn was over (its raw stream agrees).
fn at_work(screen: &Screen) -> bool {
    screen.state == "working" && screen.key != "omp"
}

/// The captures that are at work and that `seen` does not see. Claude Code 2.1.295 draws `· Dilly-dallying…` or `✢ Julienning…`
/// (a sign, one verb picked from the program's own long list, an ellipsis) over the hint line of the box and says nothing of how to stop it, in these
/// captures taken in the first seconds of the turn: `seen` is built on the LINE THAT SAYS HOW TO STOP THE AGENT (`agent_sense::INTERRUPT`) and the words of
/// an ask, and it is not meant to know a verb (the rule is no list of verbs: the program has about two hundred, and changes them). Where it matters, Claude
/// Code says how it is through its hooks. A later capture (after five seconds, where the row may gain `(5s · esc to interrupt)`) is owed.
/// Of the seven agents captured on 2026-12-04: Grok draws `⠙ Waiting for response… 2.9s` with `[stop]` and `Ctrl+c:cancel` under it, Hermes Agent
/// `── ⠧ Working… · 2s ──` over `enter interrupt · tab queue · ctrl+c stop`, and pi `── ⠹ Working ──` with no word that says how to stop: none of those
/// is a phrase of `agent_sense::INTERRUPT`, and no verb is added to it for them. Antigravity's capture at 110 columns was taken before the agent had drawn
/// its work row (the screen is the empty box); at 70 columns it has `⣟ Generating...` and `esc to cancel` and is seen. The last number is the columns.
const KNOWN_GAPS: &[(&str, &str, usize)] = &[
    ("claude", "working", 110),
    ("claude", "working", 70),
    ("grok", "working", 110),
    ("grok", "working", 70),
    ("hermes", "working", 110),
    ("hermes", "working", 70),
    ("pi", "working", 110),
    ("pi", "working", 70),
    ("antigravity", "working", 110),
];

/// The captures that `menu::find` takes for a choice although the agent is at work and nothing is asked: Gemini CLI's `Tips for getting started:` with
/// four numbered tips (`1. Create GEMINI.md files ...`) stay on the screen while it thinks, and a numbered list with a question over it is a list.
const MENU_GAPS: &[(&str, &str)] = &[("gemini", "working")];

#[test]
fn no_real_screen_is_a_menu() {
    let mut gaps = 0;
    for screen in SCREENS {
        let found = menu::find(screen.text).map(|menu| (menu.kind, menu.question));
        if MENU_GAPS.contains(&(screen.key, screen.state)) {
            assert!(found.is_some(), "{}: the gap is mended, take it off MENU_GAPS", screen.label());
            gaps += 1;
        } else {
            assert!(found.is_none(), "{}: {found:?}", screen.label());
        }
    }
    // Gemini CLI's working screens at 110 and 70 columns.
    assert_eq!(gaps, 2);
}

#[test]
fn seen_says_working_on_the_screens_that_have_the_line_that_stops_the_agent_and_on_no_other() {
    let mut gaps = 0;
    for screen in SCREENS {
        let should = at_work(screen).then_some(Seen::Working);
        let says = agent_sense::seen(screen.text);
        if KNOWN_GAPS.contains(&(screen.key, screen.state, screen.columns)) {
            assert_eq!(says, None, "{}: the gap is mended, take it off KNOWN_GAPS", screen.label());
            assert_eq!(should, Some(Seen::Working), "{}", screen.label());
            gaps += 1;
        } else {
            assert_eq!(says, should, "{}", screen.label());
        }
    }
    // Claude Code's working screens at both widths, those of Grok, Hermes Agent and pi, and Antigravity's at 110 columns.
    assert_eq!(gaps, 9);
    // The ten that carry a line that says how to stop: Codex's `esc to interrupt` at both widths, OpenCode's `esc interrupt`, Droid's `Press ESC to stop`,
    // Gemini CLI's `esc to cancel, 2s` and Devin's `esc twice to interrupt` at both widths, and Antigravity's `esc to cancel` at 70 columns.
    let seen_working: Vec<String> = SCREENS.iter().filter(|screen| agent_sense::seen(screen.text) == Some(Seen::Working)).map(Screen::label).collect();
    assert_eq!(seen_working.len(), 10, "{seen_working:?}");
}

#[test]
fn what_claude_code_draws_at_work_is_a_row_over_the_hint_line_and_no_line_that_stops_it() {
    for screen in SCREENS.iter().filter(|screen| screen.key == "claude" && screen.state == "working") {
        let rows: Vec<&str> = screen.text.lines().filter(|row| !row.trim().is_empty()).collect();
        let hint = rows.iter().position(|row| row.contains("/effort")).expect("the hint line");
        let spinner = rows[hint - 1].trim();
        assert!(spinner.ends_with('\u{2026}'), "{}: {spinner:?}", screen.label());
        let lower = screen.text.to_lowercase();
        assert!(!lower.contains("interrupt") && !lower.contains("esc to"), "{}", screen.label());
    }
}

#[test]
fn no_line_of_a_real_screen_says_that_the_user_stopped_the_agent() {
    // None of the captures is a turn that was stopped: they are empty, typed, answered or at work. The words that `stops_on` counts are the ones that
    // the agents' own sources and the older captures had; none of them was seen on a real 2026-11-05 screen, and a capture of Escape is owed.
    for screen in SCREENS {
        assert_eq!(crate::server::stops_on(screen.text), 0, "{}", screen.label());
    }
    assert_eq!(crate::server::stops_on("\u{23bf}  Interrupted by user\n"), 1);
}

/// Whether the card's box has a mark that `draft_frame::marks` gives to the readers of the screen, which only a mark that is not ASCII is. A plain `>` or ` >` is not (Droid,
/// Gemini CLI, Antigravity): a program's own question may begin with it (`> Install the packages? (y/n)`), so a reader of the screen cannot take it for a box's. Claude Code has
/// both (its `\u{276f}` and the plain one of its older look), and is known by the first.
fn has_a_known_mark(screen: &Screen) -> bool {
    screen.frame().is_some_and(|frame| frame.marks.iter().any(|mark| !mark.is_ascii()))
}

#[test]
fn a_question_typed_after_the_mark_of_a_box_is_words_and_never_a_menu() {
    for screen in typed_in_a_frame().filter(|screen| has_a_known_mark(screen)) {
        for words in ["Continue? (y/n)", "Overwrite the file (yes/no)?", "Remove it? [y/N]", "Apply the patch [yes/no]:"] {
            let text = typed_as(screen, words);
            assert!(menu::find(&text).is_none(), "{} with {words:?}", screen.label());
        }
    }
    // The three whose mark is a plain `>`: the same words read as a question that a program asks (a named gap, not mended: `menu.rs` is the reader's, and
    // a `>` before a question is how a program's own prompt looks). A change that mends it is a red line here.
    let plain: Vec<&Screen> = typed_in_a_frame().filter(|screen| !has_a_known_mark(screen)).collect();
    assert_eq!(plain.len(), 12, "Droid, Gemini CLI and Antigravity, typed and typed after an answer, at both widths");
    for screen in plain {
        for words in ["Continue? (y/n)", "Overwrite the file (yes/no)?", "Remove it? [y/N]", "Apply the patch [yes/no]:"] {
            let text = typed_as(screen, words);
            assert_eq!(menu::find(&text).map(|menu| menu.kind), Some(Kind::YesNo), "{} with {words:?}", screen.label());
        }
    }
    // What a program asks has no mark in front of it, and is still a question.
    for line in ["Continue? (y/n)", "Overwrite the file (yes/no)?", "Remove it? [y/N]", "> Install the packages? (y/n)"] {
        assert_eq!(menu::find(line).map(|menu| menu.kind), Some(Kind::YesNo), "{line}");
    }
    // A mark that no card has is not one (the plain `>` of Claude Code's older look is left out of `draft_frame::marks`, and `> Install ... (y/n)` is
    // a program's own question): a shell prompt of another kind keeps its question.
    assert_eq!(menu::find("% rm -i old\nrm: remove old? (y/n)\n").map(|menu| menu.kind), Some(Kind::YesNo));
}

#[test]
fn a_numbered_first_row_after_the_mark_is_a_choice_to_both_readers() {
    // The box's mark is a menu's cursor too (`❯ 1. Yes`), and nothing on the screen but a question above the rows tells the two apart: so
    // words typed as `1. first` and `2. second` read as a choice by the reader of the screen, as the reader of the box takes such a first row for a
    // choice and gives no words (`draft_frame::is_numbered`). The two agree; it is not mended (`Seen, not mended`: a capture of each agent's real
    // permission card is owed, to see what its choice has that a box has not).
    // Devin's mark `❭` is not one of the cursors of `menu::find` (`menu::CURSORS`; its question of trust is read apart), so there its box refuses the numbered
    // row and the reader of the screen sees no list: the cautious side of the gap, named here, not mended. No real permission card of Devin was captured.
    let mut apart = 0;
    for screen in typed_in_a_frame().filter(|screen| screen.frame().is_some_and(|frame| !frame.ghost)) {
        let frame = screen.frame().expect("a frame");
        assert!(draft_frame::read(frame, &typed_as(screen, "first thing"), screen.columns).is_some(), "{}", screen.label());
        let text = typed_as(screen, "1. first thing\n  2. second thing");
        assert_eq!(draft_frame::read(frame, &text, screen.columns), None, "{}", screen.label());
        if screen.key == "devin" {
            assert_eq!(menu::find(&text).map(|menu| menu.kind), None, "{}: the gap is mended, take it off", screen.label());
            apart += 1;
        } else {
            assert_eq!(menu::find(&text).map(|menu| menu.kind), Some(Kind::List), "{}", screen.label());
        }
    }
    assert_eq!(apart, 4, "Devin's typed and typed-after-answer screens at both widths");
}
