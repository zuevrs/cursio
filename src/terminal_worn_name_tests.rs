//! A pane that took the place of the other form of its session goes on wearing the name that form had (build225 item 3, his hand check C123: the agent's own
//! screen said `π > zuevrs`, the Thread of the same session said `omp`, and the name changed at every switch). It keeps it while the program or the agent says
//! only what every session of that agent says (`tabs::is_default_title`), takes the first title that is a name, and keeps that one; a shell that is in front
//! again, and a pane that never switched, go by the program's word as they always did. The shapes of the titles are the ones that the real agents were
//! recorded to say (`tabs/default_title_tests.rs`); the window's side of it, a switch both ways, is in `workspace/switch_name_tests.rs`.

use super::*;
use crate::config::TabTitle;
use crate::theme::{Appearance, Theme};
use crate::wire::PaneInfo;
use crate::testkit::wire::pane_info_for_test;
use gpui_kit::{AppContext as _, Entity, TestAppContext};

fn pane(id: u32, cx: &mut TestAppContext) -> (Session, Entity<Terminal>) {
    let session = Session::connect(false).expect("a server inside the test");
    session.close();
    let info = PaneInfo { scrollback: 100, ..pane_info_for_test(id) };
    let palette = Theme::new(Appearance::Dark).term;
    let terminal = cx.update(|cx| cx.new(|cx| Terminal::attach(&session, &info, palette, cx)));
    session.unregister(id);
    (session, terminal)
}

/// What the pane is called now.
fn called(terminal: &Entity<Terminal>, cx: &mut TestAppContext) -> String {
    cx.update(|cx| terminal.read(cx).heading())
}

/// The program in front of the pane is `program`, in `folder`; the pane wears `worn` (when it does), and the program says `titles`, one after the other: what the
/// pane is called after each.
fn after(cx: &mut TestAppContext, id: u32, program: &str, folder: &str, worn: Option<&str>, titles: &[&str]) -> Vec<String> {
    let (_session, terminal) = pane(id, cx);
    let path = format!("/tmp/{folder}");
    cx.update(|cx| {
        terminal.update(cx, |terminal, cx| {
            terminal.info_is(program, Some(&path), None, cx);
            if let Some(worn) = worn {
                terminal.wears(worn.to_string());
            }
        })
    });
    titles
        .iter()
        .map(|title| {
            cx.update(|cx| terminal.update(cx, |terminal, cx| terminal.title_is(title, cx)));
            called(&terminal, cx)
        })
        .collect()
}

#[gpui_kit::test]
fn omp_on_its_screen_is_called_by_the_name_it_wore_until_it_says_a_name(cx: &mut TestAppContext) {
    // The Thread said `omp`, or the screen said `π > zuevrs` before: either is what the person saw, and the mark, the spinner and the folder change nothing.
    for (id, worn) in [(71, "π > work-c103-omp-110"), (72, "omp")] {
        let called = after(cx, id, "omp", "work-c103-omp-110", Some(worn), &["π >", "π > work-c103-omp-110", "π ⠋ work-c103-omp-110", "π ⠙ work-c103-omp-110"]);
        assert_eq!(called, vec![worn; 4], "worn {worn:?}: what omp says of every session is not a new name");
    }
    // A name of the session is one: it is the name from then on, and it stays when the title is taken away or goes back to the mark.
    let called = after(cx, 73, "omp", "work-c103-omp-110", Some("omp"), &["π > Printed: OAK-79", "π ⠋ work-c103-omp-110", ""]);
    assert_eq!(called, vec!["π > Printed: OAK-79"; 3], "the first title that is a name, and the name the person last saw stays");
}

#[gpui_kit::test]
fn claude_code_on_its_screen_is_called_by_the_name_it_wore_until_it_says_a_name(cx: &mut TestAppContext) {
    let called = after(cx, 74, "claude", "work-c103-claude-110", Some("Claude Code"), &["✳ Claude Code", "◐ Claude Code", "◑ Claude Code"]);
    assert_eq!(called, vec!["Claude Code"; 3], "the Thread said `Claude Code`, and the mark and the spinner of the screen are not a name");
    let called = after(cx, 75, "claude", "work-c103-claude-110", Some("Claude Code"), &["✳ Claude Code", "✳ PONG reply test", "◑ PONG reply test", "✳ Claude Code"]);
    assert_eq!(called, vec!["Claude Code", "✳ PONG reply test", "◑ PONG reply test", "◑ PONG reply test"], "a session that has a name is called by it, and that is the name from then on");
}

#[gpui_kit::test]
fn codex_on_its_screen_is_called_by_the_name_it_wore_until_it_says_a_name(cx: &mut TestAppContext) {
    // Codex says its folder as its title: the Thread said `Codex`, and the folder is what every Codex session says.
    let called = after(cx, 76, "codex", "work-c103-codex-110", Some("Codex"), &["work-c103-codex-110", "⠸ work-c103-codex-110", "codex"]);
    assert_eq!(called, vec!["Codex"; 3]);
    let called = after(cx, 77, "codex", "work-c103-codex-110", Some("Codex"), &["⠇ work-c103-codex-110", "Reply with PONG | work-c103-codex-110"]);
    assert_eq!(called, vec!["Codex", "Reply with PONG | work-c103-codex-110"]);
}

#[gpui_kit::test]
fn opencode_on_its_screen_is_called_by_the_name_it_wore_until_it_says_a_name(cx: &mut TestAppContext) {
    let called = after(cx, 78, "opencode", "zuevrs", Some("OpenCode"), &["OpenCode", "opencode"]);
    assert_eq!(called, vec!["OpenCode"; 2]);
    let called = after(cx, 79, "opencode", "zuevrs", Some("OpenCode"), &["OpenCode", "OC | PONG reply test"]);
    assert_eq!(called, vec!["OpenCode", "OC | PONG reply test"]);
}

#[gpui_kit::test]
fn a_pane_that_never_switched_and_a_shell_that_is_in_front_again_go_by_the_programs_word(cx: &mut TestAppContext) {
    // Nothing is worn: each form is called by what its program says, as it always was.
    let called = after(cx, 80, "omp", "zuevrs", None, &["π > zuevrs", "π ⠋ zuevrs"]);
    assert_eq!(called, vec!["π > zuevrs", "π ⠋ zuevrs"]);
    // The agent is gone and the shell is back: a shell's `cd` is the program's word and stays, and the name that the agent wore is not the shell's.
    let called = after(cx, 81, "zsh", "proj", Some("π > zuevrs"), &["", "~/proj", "zuevrs@mac: ~/proj"]);
    assert_eq!(called, vec!["proj", "~/proj", "zuevrs@mac: ~/proj"], "no agent holds the pane: the folder, then what the shell sets");
}

#[gpui_kit::test]
fn the_name_worn_stays_where_the_program_titles_are_not_looked_at_and_a_blank_name_is_not_worn(cx: &mut TestAppContext) {
    let (_session, terminal) = pane(82, cx);
    cx.update(|cx| {
        terminal.update(cx, |terminal, cx| {
            terminal.info_is("claude", Some("/tmp/zuevrs"), None, cx);
            terminal.wears("Claude Code".to_string());
            terminal.tab_title = TabTitle::Generated;
            terminal.title_is("✳ PONG reply test", cx);
        })
    });
    assert_eq!(called(&terminal, cx), "Claude Code", "under `generated` the program's title is not looked at, so no title is a name");
    cx.update(|cx| {
        terminal.update(cx, |terminal, _| {
            terminal.tab_title = TabTitle::Shell;
            terminal.wears("   ".to_string());
        })
    });
    assert_eq!(called(&terminal, cx), "✳ PONG reply test", "a name of blanks is no name worn: the program's word is what the pane says");
}
