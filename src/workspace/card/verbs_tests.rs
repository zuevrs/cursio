//! One voice for taking a row out of the list (his A1396, «где то все решается закрытием крестика. где то через кнопку архива»): a tab is CLOSED and a session is ARCHIVED, and every surface that
//! says so takes its words from the one table of `row_verbs.rs`. The tests call the surfaces themselves, so that a surface that says it in a word of its own is found; they are of which words
//! stand where, never of how anything looks.

use super::*;
use crate::row_verbs::{ARCHIVE, ARCHIVE_KEEPS, CLOSE_KEEPS, CLOSE_TAB, UNARCHIVE};

#[test]
fn a_session_is_archived_by_one_word_on_its_button_its_tip_and_its_menu() {
    assert_eq!(archive_word(false), ARCHIVE, "the line of the menu");
    assert_eq!(archive_word(true), UNARCHIVE, "and the line that takes it back");
    assert_eq!(archive_tip(false), (ARCHIVE, Some(ARCHIVE_KEEPS)), "the tip is the verb, and under it that the session is kept");
    assert_eq!(archive_tip(true), (UNARCHIVE, None), "a session that is put away says only how to take it back");
}

#[test]
fn a_tab_is_closed_by_one_word_on_its_menu_its_palette_and_what_its_cross_leaves_behind() {
    let items = crate::workspace::sidebar::tab_menu_items(false, false, false, true);
    let close = items.iter().find(|(_, name, _)| *name == "close").expect("the menu of a tab has its close");
    assert_eq!(close.0, CLOSE_TAB);
    assert_eq!(crate::palette::Command::CloseTab.title(), CLOSE_TAB);
    assert_eq!(crate::workspace::tab_select::cross_hint(1), Some(CLOSE_KEEPS), "a tab with an agent says where its session goes");
    assert_eq!(crate::workspace::tab_select::cross_hint(0), None, "a shell leaves no session behind");
}
