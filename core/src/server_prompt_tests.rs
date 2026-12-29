//! `server_prompt::screen_prompt_match` (`fix203` t5): what `Server::explain` says of a pane's screen, on the real screens (the 44 of 2026-11-05 and the 98 of seven newer
//! agents of 2026-12-04) and on the rows of a shell.
//! The last row of a real screen is the agent's own foot (Claude Code's `⏵⏵ auto mode on`, Codex's status row), so the prompt of an agent is the first
//! row of its box, which the cards' frames find (`draft_frame::prompt_row`); the old reading of the last row stays for a shell and for the older looks.

use super::prompt::{screen_prompt_match, AT_REST};
use crate::vendors::draft_frame;
use crate::vendors::real_screens_tests::{Screen, SCREENS};
use std::time::Duration;

/// A pane that has just printed: an agent at work redraws its spinner and its clock, so nothing is a prompt on the strength of its box.
const BUSY: Duration = Duration::from_millis(200);

/// The glyphs that a spinner of braille turns through, as the old reading of `explain` had them.
const SPINNER: &str = "\u{280b}\u{2819}\u{2839}\u{2838}\u{283c}\u{2834}\u{2826}\u{2827}\u{2807}\u{280f}";

fn said(text: &str, columns: usize, quiet: Duration) -> Option<String> {
    screen_prompt_match(text, text, columns, quiet)
}

fn said_of(screen: &Screen, quiet: Duration) -> Option<String> {
    said(screen.text, screen.columns, quiet)
}

#[test]
fn the_box_of_claude_code_codex_and_omp_is_a_prompt_in_every_state_but_work() {
    let mut seen = 0;
    for screen in SCREENS.iter().filter(|screen| matches!(screen.key, "claude" | "codex" | "omp") && screen.state != "working") {
        let says = said_of(screen, AT_REST).unwrap_or_default();
        let row = says.strip_prefix("prompt: ").unwrap_or_else(|| panic!("{}: {says:?}", screen.label()));
        // The row of the mark, never one of the agent's own rows under the box, and the no-break space of Claude Code is a space.
        assert!(draft_frame::marks().iter().any(|mark| row.starts_with(mark)), "{}: {row:?}", screen.label());
        assert!(!row.contains('\u{a0}'), "{}: {row:?}", screen.label());
        if let Some(first) = screen.typed.and_then(|typed| typed.split_whitespace().next()) {
            assert!(row.contains(first), "{}: {row:?}", screen.label());
        }
        seen += 1;
    }
    // Claude Code and Codex: six looks at each of two sizes. omp: five (its `working` file is its answered screen, and goes with the others of that name).
    assert_eq!(seen, 12 + 12 + 5);
}

/// What a pane that has just printed says on the captures where it is more than nothing, and never `prompt`: the spinner that Droid, Gemini CLI, Grok, Hermes Agent and pi
/// turn at work (`explain` reads the glyph of braille in a row). Gemini CLI's four numbered tips over its box were read as a choice (`menu: Tips for getting started:`) until
/// `menu::hints_choosing` left out its line `esc to cancel, 2s`, which says how to stop the turn and not how to choose.
fn busy_says(screen: &Screen) -> Option<&'static str> {
    match (screen.key, screen.state) {
        ("droid" | "gemini" | "grok" | "hermes" | "pi", "working") => Some("spinner"),
        _ => None,
    }
}

#[test]
fn a_screen_that_still_changes_is_not_at_its_prompt() {
    for screen in SCREENS {
        assert_eq!(said_of(screen, BUSY).as_deref(), busy_says(screen), "{}", screen.label());
    }
}

#[test]
fn the_box_of_the_six_newer_agents_with_a_mark_is_a_prompt_at_rest_and_the_box_of_pi_is_none() {
    let mut seen = 0;
    for screen in SCREENS.iter().filter(|screen| matches!(screen.key, "droid" | "grok" | "gemini" | "devin" | "antigravity" | "hermes")) {
        let says = said_of(screen, AT_REST).unwrap_or_default();
        if screen.state == "working" {
            // At work it is a spinner or nothing, and never a prompt: but Antigravity's capture at 110 columns was taken before its work row was drawn,
            // so the screen is the empty box (`vendors::readers_tests`, `KNOWN_GAPS`).
            if (screen.key, screen.columns) == ("antigravity", 110) {
                assert_eq!(says, "prompt: >", "{}", screen.label());
            } else {
                assert!(!says.starts_with("prompt"), "{}: {says:?}", screen.label());
            }
            continue;
        }
        // Where the card has a mark of ASCII (Droid's `>`, Gemini CLI's ` >`, Antigravity's `>`) the row says it as it stands, with no space before it.
        let row = says.strip_prefix("prompt: ").unwrap_or_else(|| panic!("{}: {says:?}", screen.label()));
        assert!(!row.contains('\u{a0}') && !row.starts_with(' '), "{}: {row:?}", screen.label());
        if let Some(first) = screen.typed.and_then(|typed| typed.split_whitespace().next()) {
            assert!(row.contains(first), "{}: {row:?}", screen.label());
        }
        seen += 1;
    }
    // Six agents, six looks at each of two sizes.
    assert_eq!(seen, 6 * 6 * 2);
    // pi has no mark: its box is found by its shape, and the row of a prompt is the row after a mark, so nothing of pi's says `prompt` (at work it says a spinner).
    let mut pi = 0;
    for screen in SCREENS.iter().filter(|screen| screen.key == "pi" && screen.state != "working") {
        assert_eq!(said_of(screen, AT_REST), None, "{}", screen.label());
        pi += 1;
    }
    assert_eq!(pi, 6 * 2);
}

#[test]
fn codex_at_work_is_not_a_prompt_whatever_the_quiet() {
    let mut seen = 0;
    for screen in SCREENS.iter().filter(|screen| screen.key == "codex" && screen.state == "working") {
        assert_eq!(said_of(screen, AT_REST), None, "{}", screen.label());
        seen += 1;
    }
    assert_eq!(seen, 2);
}

#[test]
fn claude_code_at_work_is_held_back_by_the_quiet_only() {
    // Its screen at work says nothing of how to stop it (`vendors::readers_tests`, `KNOWN_GAPS`), so what keeps it from being a prompt is that it still
    // prints. A capture of it with the line that stops it makes `seen` say Working, and this test then wants the first of the two lines to hold at rest too.
    let mut seen = 0;
    for screen in SCREENS.iter().filter(|screen| screen.key == "claude" && screen.state == "working") {
        assert_eq!(said_of(screen, BUSY), None, "{}", screen.label());
        assert!(said_of(screen, AT_REST).is_some_and(|says| says.starts_with("prompt: ")), "{}", screen.label());
        seen += 1;
    }
    assert_eq!(seen, 2);
}

#[test]
fn the_start_screen_of_codex_is_a_prompt_and_its_logo_of_braille_is_no_spinner() {
    let mut logos = 0;
    for screen in SCREENS.iter().filter(|screen| screen.key == "codex" && screen.state == "empty") {
        // The logo of the 110 column screen is drawn with the glyphs that a spinner turns through: the old reading said `spinner` for it.
        if screen.text.chars().any(|ch| SPINNER.contains(ch)) {
            logos += 1;
        }
        let says = said_of(screen, AT_REST).unwrap_or_default();
        assert!(says.starts_with("prompt: ") && says.ends_with("Ask Codex to do anything"), "{}: {says:?}", screen.label());
        assert_eq!(said_of(screen, BUSY), None, "{}", screen.label());
    }
    assert_eq!(logos, 1);
    // A spinner that turns is a glyph of its own in a row: the first, after a word, or after spaces. A glyph with a braille glyph beside it is a picture.
    assert_eq!(said("\u{280b} Thinking\n", 80, BUSY).as_deref(), Some("spinner"));
    assert_eq!(said("done\n  \u{2819} Working\n", 80, BUSY).as_deref(), Some("spinner"));
    assert_eq!(said("Thinking \u{283c}\n", 80, BUSY).as_deref(), Some("spinner"));
    assert_eq!(said("\u{28ff}\u{280b}\u{28ff}\n", 80, BUSY), None);
    assert_eq!(said("\u{280b}\u{2819}\n", 80, BUSY), None);
}

#[test]
fn agents_that_have_no_frame_are_not_read_as_a_prompt_by_their_box() {
    // Cursor Agent's box is not read (`real_screens_tests::CURSOR_WHY`) and OpenCode's is a box of bars with no mark (`Edge::Bar`, b4734), which is never a prompt row
    // (`draft_frame::prompt_row`), so nothing of theirs says `prompt`.
    let mut seen = 0;
    for screen in SCREENS.iter().filter(|screen| matches!(screen.key, "opencode" | "cursor")) {
        assert_eq!(said_of(screen, AT_REST), None, "{}", screen.label());
        seen += 1;
    }
    assert_eq!(seen, 10);
}

#[test]
fn every_mark_of_every_card_is_a_prompt_as_the_last_row_and_a_shell_keeps_its_own_signs() {
    for mark in draft_frame::marks() {
        let row = format!("{mark} fix the parser");
        assert_eq!(said(&format!("a reply\n\n{row}\n"), 80, BUSY), Some(format!("prompt: {row}")), "{mark}");
    }
    // The marks of Codex's live box, of its sent messages and of its older look, and Devin's `\u{276d}`, are among them, and the plain `>` is not (Claude Code's older look, Droid,
    // Antigravity: a shell and a program use it too).
    for mark in ["\u{bb}", "\u{203a}", "\u{258c}", "\u{276f}", "\u{276d}"] {
        assert!(draft_frame::marks().contains(&mark), "{mark}");
    }
    assert!(!draft_frame::marks().contains(&">"));
    assert_eq!(said("out\nuser@host:~/app$\n", 80, BUSY).as_deref(), Some("prompt: user@host:~/app$"));
    assert_eq!(said("out\nhost %\n", 80, BUSY).as_deref(), Some("prompt: host %"));
    assert_eq!(said("out\nirb>\n", 80, BUSY).as_deref(), Some("prompt: irb>"));
    assert_eq!(said("out\nsome words\n", 80, BUSY), None);
    assert_eq!(said("out\n> a quoted line\n", 80, BUSY), None);
}

#[test]
fn the_row_that_is_a_prompt_is_clean_text_and_never_a_choice_of_a_menu() {
    let rule = "\u{2500}".repeat(40);
    // A row that an agent, or a command that it ran, filled with an escape and with a mark that turns the text round: both go, the rest stays.
    let hostile = format!("{rule}\n\u{276f}\u{a0}fix\u{1b}[31m the\u{202e} parser\n{rule}\n  ? for shortcuts\n");
    assert_eq!(draft_frame::prompt_row(&hostile, 80).as_deref(), Some("\u{276f} fix[31m the parser"));
    // A numbered first row is a choice of a menu, as it is for the words, and a pair of rules with no mark between them is no box.
    let choice = format!("{rule}\n\u{276f} 1. Yes\n  2. No\n{rule}\n  ? for shortcuts\n");
    assert_eq!(draft_frame::prompt_row(&choice, 80), None);
    let table = format!("{rule}\na table row\n{rule}\n  ? for shortcuts\n");
    assert_eq!(draft_frame::prompt_row(&table, 80), None);
    assert_eq!(draft_frame::prompt_row("", 80), None);
}

#[test]
fn a_choice_comes_before_the_rest_and_a_stop_comes_last() {
    let menu = "Overwrite the file (yes/no)?\n";
    assert_eq!(said(menu, 80, AT_REST).as_deref(), Some("menu: Overwrite the file (yes/no)?"));
    assert_eq!(said("\u{23bf}  Interrupted by user\n\nsome words\n", 80, AT_REST).as_deref(), Some("interrupted prompt"));
    // A screen with a spinner and a prompt row is at the spinner.
    assert_eq!(said("\u{280b} Working\nuser@host:~$\n", 80, AT_REST).as_deref(), Some("spinner"));
}

#[test]
fn the_box_of_codex_is_a_prompt_with_the_notice_row_under_it_that_codex_0_172_draws_for_a_warning() {
    // The screen that `draft_check.py codex` read on 2026-11-27 (Codex 0.172.0, 110 columns, the words `draft check 4821` typed and not sent): the model row
    // under the box and, at the right of the next row, `(a warning sign) 1 warning · f2 to view`. `explain` said there was no prompt, for the last row was no foot row.
    let notice = format!("{:>109}", "\u{26a0} 1 warning \u{b7} f2 to view");
    let screen = format!(
        "\n  >_ OpenAI Codex (v0.172.0)\n     /work/app\n\n  To get started, describe a task or try one of these commands:\n\n  /init - create a file of rules for \
         Codex\n  /review - review any changes and find issues\n\n\n\u{bb} draft check 4821\n\n  GPT-6.1-Sol ultra \u{b7} /work/app\n{notice}\n"
    );
    assert_eq!(said(&screen, 110, AT_REST).as_deref(), Some("prompt: \u{bb} draft check 4821"));
    // A pane that still prints is not at its prompt, with the notice row or without it.
    assert_eq!(said(&screen, 110, BUSY), None);
}

#[test]
fn the_box_of_gemini_cli_in_true_colour_is_a_prompt_at_rest_empty_typed_and_wrapped() {
    // What `draft_six.py gemini` read on 2026-12-05 (Gemini CLI 0.68.0 in a pane that has `COLORTERM=truecolor`, 110 columns): a band of half blocks over the box and one under it, where the captures
    // of the table have a blank row. `explain` said there was no prompt on any of the three, for the box was not found (`vendors::draft_frame_band_tests`).
    let empty = include_str!("vendors/real_screens/gemini-0.68.0_110x24_truecolor_empty.txt");
    let typed = include_str!("vendors/real_screens/gemini-0.68.0_110x24_truecolor_typed.txt");
    let wrapped = include_str!("vendors/real_screens/gemini-0.68.0_110x24_truecolor_wrapped.txt");
    // An empty box shows the agent's own example sentence, three spaces after the mark as the agent draws it.
    assert_eq!(said(empty, 110, AT_REST).as_deref(), Some("prompt: >   Type your message or @path/to/file"));
    assert_eq!(said(typed, 110, AT_REST).as_deref(), Some("prompt: > draft check 4821"));
    // Forty words over two rows: the prompt is the first row of the box, as it is for every agent.
    let first = said(wrapped, 110, AT_REST).unwrap_or_default();
    assert!(first.starts_with("prompt: > draft check 4821 w01 w02") && first.ends_with(" w20 w21"), "{first:?}");
    // A pane that still prints is not at its prompt.
    for screen in [empty, typed, wrapped] {
        assert_eq!(said(screen, 110, BUSY), None);
    }
}
