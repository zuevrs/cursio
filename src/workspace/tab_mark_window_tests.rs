//! The Go-to list's row of a Thread's tab (fix182 t4, b720): it wears the mark of its agent and not the Terminal's glyph. The words of the list
//! and the picture of a row are `palette::tab_mark_tests`; this is what the window gives the list. Nothing here starts an agent.

use super::limit_continue_window_tests::*;
use crate::palette::Choice;
use gpui_kit::TestAppContext;

#[gpui_kit::test]
fn the_row_of_a_thread_wears_the_mark_of_its_agent(cx: &mut TestAppContext) {
    let _store = no_accounts("tab-mark-thread");
    let scene = at_its_failure_after(cx, "tab-mark-thread", "Codex", &[("Codex", crate::testkit::PROGRAM_HERE)], false, Some("say hello"), "it failed: x");
    let entries = cx.update(|cx| scene.ws.read(cx).tab_entries(cx));
    let row = entries.iter().find(|entry| matches!(entry.choice, Choice::Tab(0))).unwrap_or_else(|| panic!("the Thread's tab is listed: {} rows", entries.len()));
    assert_eq!(row.logo, crate::mark::auto_logo("Codex"), "the mark of its agent");
    assert!(row.logo.is_some(), "and some mark it is");
}
