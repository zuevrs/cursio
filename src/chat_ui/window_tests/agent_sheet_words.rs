//! The words of a count on the settings sheet: one line is `1 line` and one byte `1 byte`, never `1 lines`. A rule file of a line, or a
//! settings file that is nearly empty, is the small file that shows the slip, and a person has such a file the day they begin.

use super::agent_sheet::{open, said, thread_of};
use super::*;
use crate::agent_sheet::test_home::TestHome;

/// A window is one at a time (`WindowGuard` holds the lock of the probes' table until it is dropped), so each state has a test of its own.
#[gpui_kit::test]
fn one_line_and_one_byte_are_said_in_the_singular(cx: &mut TestAppContext) {
    // A Codex file of one byte (a new line is a valid TOML file, with one line) and a rule file of one line.
    let home = TestHome::new("sheet-singular");
    home.write(".codex/config.toml", "\n");
    home.write("project/AGENTS.md", "Use tabs.\n");
    let (_guard, handle, _terminal, view) = thread_of(cx, "Codex", &home);
    open(cx, handle, &view);
    let one = said(cx, handle, &view);
    assert!(one.contains("file ~/.codex/config.toml found 1 byte 1 line |"), "one byte and one line, in the singular:\n{one}");
    assert!(one.contains("AGENTS.md (1 line)"), "a rule file of one line:\n{one}");
    assert!(!one.contains("1 lines") && !one.contains("1 bytes"), "no `1 lines` or `1 bytes` anywhere:\n{one}");
}

#[gpui_kit::test]
fn two_of_each_and_more_are_said_in_the_plural(cx: &mut TestAppContext) {
    let home = TestHome::new("sheet-plural");
    home.write(".codex/config.toml", "\n\n");
    home.write("project/AGENTS.md", "Use tabs.\nRun the tests.\n");
    let (_guard, handle, _terminal, view) = thread_of(cx, "Codex", &home);
    open(cx, handle, &view);
    let two = said(cx, handle, &view);
    assert!(two.contains("found 2 bytes 2 lines |"), "{two}");
    assert!(two.contains("AGENTS.md (2 lines)"), "{two}");
}

#[test]
fn the_card_of_the_file_says_the_same_words_as_the_report() {
    let theme = Theme::new(Appearance::Dark);
    let (words, _) = crate::chat_ui::agent_sheet::state_words(&crate::agent_sheet::FileState::Found { bytes: 1, lines: 1 }, "Codex", &theme);
    assert_eq!(words, "1 byte \u{b7} 1 line");
    let (words, _) = crate::chat_ui::agent_sheet::state_words(&crate::agent_sheet::FileState::Found { bytes: 480, lines: 20 }, "Codex", &theme);
    assert_eq!(words, "480 bytes \u{b7} 20 lines");
}
