//! The Agents page where Cursor Agent and Grok Build are one program: one row for it, the row of Grok Build; where the two names are two programs, a row for each, as before. What
//! the computer says of its two names is what the test says (`forced_twins`), no program is run, and the files are a home of the test's own.

use super::agent_list::{entries_named, home_of, row_of, the_list};
use super::*;
use crate::catalogue::State;
use crate::vendors::VendorId;

/// The Agents page with Claude Code and both cards of the one program in its list.
fn the_page_with_both_cards(cx: &mut TestAppContext, home: &std::path::Path) -> (WindowGuard, Drawn) {
    let names = ["Claude Code", VendorId::Cursor.spec().display_name, VendorId::Grok.spec().display_name];
    let agents = entries_named(&names).into_iter().map(|entry| (entry, State::Ready)).collect();
    let (guard, handle, _view) = the_list(cx, &Config::default(), agents, home);
    (guard, drawn(cx, handle))
}

#[gpui_kit::test]
fn cursor_agent_has_no_row_where_its_program_is_the_one_of_grok_build(cx: &mut TestAppContext) {
    let _same = crate::testkit::vendors::cursor::kind::forced_twins(true);
    let home = home_of("one-program");
    let (_guard, boxes) = the_page_with_both_cards(cx, &home);
    let rows = || boxes.0.keys().filter(|name| name.starts_with("agent-page-row-")).cloned().collect::<Vec<_>>();
    assert!(boxes.has(&row_of(VendorId::Grok.spec().display_name)), "the row of Grok Build stays: {:?}", rows());
    assert!(boxes.has(&row_of("Claude Code")), "an agent of another program is not touched: {:?}", rows());
    assert!(!boxes.has(&row_of(VendorId::Cursor.spec().display_name)), "one program is one row: {:?}", rows());
    let _ = std::fs::remove_dir_all(&home);
}

#[gpui_kit::test]
fn the_page_has_a_row_for_each_card_where_the_two_names_are_two_programs(cx: &mut TestAppContext) {
    let _two = crate::testkit::vendors::cursor::kind::forced_twins(false);
    let home = home_of("two-programs");
    let (_guard, boxes) = the_page_with_both_cards(cx, &home);
    for name in ["Claude Code", VendorId::Cursor.spec().display_name, VendorId::Grok.spec().display_name] {
        assert!(boxes.has(&row_of(name)), "{name} has its row: {:?}", boxes.0.keys().filter(|name| name.starts_with("agent-page-row-")).collect::<Vec<_>>());
    }
    let _ = std::fs::remove_dir_all(&home);
}
