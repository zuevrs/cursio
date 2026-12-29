//! What a program asks on its screen is read off the screen's text, and that text is a stranger's: an agent's dialog with any letters in it, a screen
//! that is cut where the pane ended, a number that is too long for a `usize`, a cursor mark with nothing after it, a row of buttons in a box of one
//! column. The reader may say there is no question, never panic. Each door is given what a stranger might print (`mutate::run`) and the options that
//! come out are answered for every number of option there is, and for ones that are not.

use super::*;
use crate::testkit::mutate::{self, INPUTS};

/// Screens as the programs draw them, and the cuts of them that a narrow pane or a late read gives.
const SCREENS: &[&str] = &[
    "╭────────────────────╮\n│ Do you want to proceed? │\n│ ❯ 1. Yes               │\n│   2. No (esc)          │\n╰────────────────────╯\n",
    " Do you want to proceed?\n ❯ 1. Yes\n   2. Yes, and don't ask again\n   3. No\n\n Esc to cancel\n",
    "  Would you like to run the following command?\n\n  $ cargo test\n\n› 1. Yes, proceed (y)\n  2. No (esc)\n\n  Press enter to confirm or esc to cancel\n",
    " Allow tool: bash\n  \u{f054} Approve\n    Deny\n \u{2191}/\u{2193} navigate  \u{f0311} select  \u{f12b7} cancel\n",
    "  Permission required\n  \u{1}Allow once\u{2}   Allow always   Reject\n",
    "Overwrite the file? [y/n] ",
    "  Do you trust the contents of this directory?\n  1) Yes, continue\n  2) No, quit\n",
    "  ☐ red  ☑ green  ☐ blue\n  Submit\n  Question 1 of 3\n",
    "❯ 99999999999999999999. a\n  100. b\n  3.14 c\n  4. \n  -1. d\n",
    "❯\n›\n>\n❯ 1.\n❯ 1. \n  1.x\n│\n││\n",
];

/// The fixtures that real runs left: the screens of an agent that asked a trust question or a permission.
fn corpus() -> Vec<Vec<u8>> {
    let mut all: Vec<Vec<u8>> = SCREENS.iter().map(|screen| screen.as_bytes().to_vec()).collect();
    for fixture in [
        include_str!("../vendors/fixtures/grok_trust_first.txt"),
        include_str!("../vendors/fixtures/grok_answered.txt"),
        include_str!("../vendors/fixtures/draft_claude_permission.txt"),
        include_str!("../vendors/fixtures/draft_codex_approval.txt"),
        include_str!("../vendors/fixtures/draft_claude_menu.txt"),
        include_str!("../vendors/fixtures/draft_codex_menu.txt"),
    ] {
        all.push(fixture.as_bytes().to_vec());
    }
    all
}

/// Everything that the module does with a screen: the question, the way to answer each of its options, the words around it.
fn read(screen: &str) {
    let _ = plain(screen);
    let _ = is_shell_echo(screen);
    let _ = tick(screen);
    let _ = says_the_question(screen, screen);
    let _ = says_the_question(screen, "");
    for line in screen.lines() {
        let _ = is_shell_echo(line);
        let _ = tick(line);
    }
    if let Some(menu) = find(screen) {
        for option in (0..menu.options.len() + 2).chain([usize::MAX, usize::MAX / 2]) {
            let _ = answer(&menu, option);
            let _ = leaves_it_open(&menu, option);
        }
        for press in answer(&menu, 0) {
            let _ = press.bytes(true);
        }
    }
}

#[test]
fn a_screen_that_a_stranger_wrote_is_a_menu_or_nothing_and_never_a_panic() {
    let given = mutate::run("menu", &corpus(), INPUTS / 2, 0x3e11, |input| read(&String::from_utf8_lossy(input)));
    assert!(given >= INPUTS / 2);
}

#[test]
fn a_screen_cut_at_every_letter_and_a_screen_of_one_letter_are_read() {
    for screen in corpus().iter().map(|bytes| String::from_utf8_lossy(bytes).into_owned()) {
        let letters: Vec<usize> = screen.char_indices().map(|(at, _)| at).collect();
        for at in letters.into_iter().step_by(3) {
            read(&screen[..at]);
            read(&screen[at..]);
        }
    }
    for letter in ["❯", "›", "1", "9", ".", ")", "│", "\u{1}", "\u{2}", "é", "日", "👨\u{200d}👩\u{200d}👧", "\u{301}", "\0", "\r", "\u{85}", "\u{2028}"] {
        read(letter);
        read(&letter.repeat(300));
        read(&format!("{letter}\n{letter}\n{letter}"));
        read(&format!("❯ {letter}\n  {letter}. {letter}\n"));
        read(&format!("❯ 1. {letter}\n  2. {letter}\n{letter}\n"));
    }
}

#[test]
fn a_very_long_screen_is_read_in_a_time_that_a_screen_of_that_size_deserves() {
    let screen: String = (0..2000).map(|n| format!("  {}. option number {n} with some words after it\n", n % 100)).collect();
    mutate::within_cpu("a screen of two thousand options", 1, || read(&screen));
    let wide = format!("❯ 1. {}\n  2. no\n", "я".repeat(200_000));
    mutate::within_cpu("a row of two hundred thousand letters", 1, || read(&wide));
}
