//! What the readers of the WHOLE screen say on the 44 real screens (`fix203` t4). `draft_frame` reads the agent's box; three others look at the screen as it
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

/// `screen` with the words that were typed in its box put as `words`.
fn typed_as(screen: &Screen, words: &str) -> String {
    let typed = screen.typed.expect("a screen with typed words");
    assert!(screen.text.contains(typed), "{}", screen.label());
    screen.text.replace(typed, words)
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
const KNOWN_GAPS: &[(&str, &str)] = &[("claude", "working")];

#[test]
fn no_real_screen_is_a_menu() {
    for screen in SCREENS {
        let found = menu::find(screen.text).map(|menu| (menu.kind, menu.question));
        assert!(found.is_none(), "{}: {found:?}", screen.label());
    }
}

#[test]
fn seen_says_working_on_the_screens_that_have_the_line_that_stops_the_agent_and_on_no_other() {
    let mut gaps = 0;
    for screen in SCREENS {
        let should = at_work(screen).then_some(Seen::Working);
        let says = agent_sense::seen(screen.text);
        if KNOWN_GAPS.contains(&(screen.key, screen.state)) {
            assert_eq!(says, None, "{}: the gap is mended, take it off KNOWN_GAPS", screen.label());
            assert_eq!(should, Some(Seen::Working), "{}", screen.label());
            gaps += 1;
        } else {
            assert_eq!(says, should, "{}", screen.label());
        }
    }
    // Claude Code's working screens at 110 and 70 columns.
    assert_eq!(gaps, 2);
    // The three that carry a line that says how to stop: Codex's `esc to interrupt` at both widths, OpenCode's `esc interrupt`.
    let seen_working: Vec<String> = SCREENS.iter().filter(|screen| agent_sense::seen(screen.text) == Some(Seen::Working)).map(Screen::label).collect();
    assert_eq!(seen_working.len(), 3, "{seen_working:?}");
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
    // None of the captures is a turn that was stopped: the 44 are empty, typed, answered or at work. The words that `stops_on` counts are the ones that
    // the agents' own sources and the older captures had; none of them was seen on a real 2026-11-05 screen, and a capture of Escape is owed.
    for screen in SCREENS {
        assert_eq!(crate::server::stops_on(screen.text), 0, "{}", screen.label());
    }
    assert_eq!(crate::server::stops_on("\u{23bf}  Interrupted by user\n"), 1);
}

#[test]
fn a_question_typed_after_the_mark_of_a_box_is_words_and_never_a_menu() {
    for screen in typed_in_a_frame() {
        for words in ["Continue? (y/n)", "Overwrite the file (yes/no)?", "Remove it? [y/N]", "Apply the patch [yes/no]:"] {
            let text = typed_as(screen, words);
            assert!(menu::find(&text).is_none(), "{} with {words:?}", screen.label());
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
    for screen in typed_in_a_frame().filter(|screen| screen.frame().is_some_and(|frame| !frame.ghost)) {
        let frame = screen.frame().expect("a frame");
        assert!(draft_frame::read(frame, &typed_as(screen, "first thing"), screen.columns).is_some(), "{}", screen.label());
        let text = typed_as(screen, "1. first thing\n  2. second thing");
        assert_eq!(draft_frame::read(frame, &text, screen.columns), None, "{}", screen.label());
        assert_eq!(menu::find(&text).map(|menu| menu.kind), Some(Kind::List), "{}", screen.label());
    }
}
