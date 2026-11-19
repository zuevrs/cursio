//! The list of the updates reads as lines and not as a wall of words (his A1013d, 2026-11-19, reopening A949e, `pack_cards_text_walls_1119`; his picture `8b_updates_card.png`): a row is ONE line of
//! words where its name, its versions and its button fit one (`Claude Code  2.1.2 → 2.1.9  Update` fits the 344 points of the list), and where they do not the versions stand under the name as they
//! did, whole and never cut in the middle; a row that has no button says why in the same line, in three words at most; and when the look was made is the quiet line of the head, not a foot of
//! its own. Every number is read from the drawn boxes (`probe::drawn_of`), never from a string. The windows are GPUI's test platform with the rows given by hand: nothing is started or asked.

use super::language_tests::{at, opened, the_list};
use super::{Action, why_no_button};
use crate::controls::card_kit::{NOTE_LINE, TITLE_LINE};
use crate::update_check::Record;
use crate::workspace::update_rows_tests::{drawn, look, record, three};
use gpui_kit::TestAppContext;

const NEWEST: &str = "0.1.0-alpha.2";

/// The middle of a box, down: where its line is.
fn middle(part: [f32; 4]) -> f32 {
    part[1] + part[3] / 2.0
}

/// Cursio and the three agents of the pictures, with a fourth whose two versions are longer than the room that is left beside its name but fit one line under it (the test platform sets every
/// character 0.6 of its size wide, about 1.4 times the app's face, so the build of a day and a hash, `2026.11.05-86047df`, is more than the room beside the name here and fits it in the app): the list that
/// the owner's picture shows, and a row that cannot have its versions beside its name.
fn long_record() -> Record {
    let mut looks = three();
    looks.push(look("cursor", "2026.11.05", "2026.11.13"));
    record(NEWEST, looks)
}

#[gpui_kit::test]
fn a_row_is_one_line_where_its_name_its_versions_and_its_button_fit_one_and_stacks_where_they_do_not(cx: &mut TestAppContext) {
    let scene = opened(cx, 1440.0, "one_line", long_record());
    let all = crate::workspace::update_rows_tests::boxes(cx, scene.1);
    assert!(drawn(&all, "update-list-row-cursor"), "{:?}", all.keys().collect::<Vec<_>>());
    for key in ["claude", "codex"] {
        let (title, note) = (at(&format!("update-list-{key}-title")), at(&format!("update-list-{key}-note")));
        let (row, press) = (at(&format!("update-list-row-{key}")), at(&format!("update-list-update-{key}")));
        assert!((middle(note) - middle(title)).abs() < 1.0, "{key}: the versions are on the name's line, not under it: {title:?} {note:?}");
        assert!(note[0] >= title[0] + title[2] - 0.5, "{key}: after the name, never over it: {title:?} {note:?}");
        assert!(note[0] + note[2] <= press[0] + 0.5, "{key}: and clear of the button: {note:?} {press:?}");
        assert!((note[3] - NOTE_LINE).abs() < 0.5, "{key}: the versions are one line, whole: {note:?}");
        assert!((title[3] - TITLE_LINE).abs() < 0.5, "{key}: the name is one line: {title:?}");
        assert!((middle(title) - middle(row)).abs() < 1.0, "{key}: the line is in the middle of its row: {title:?} {row:?}");
    }
    // Two long versions beside a name and a button are more than the row has: they go under the name, begin where it begins, and are still one whole line (not cut in the middle, and not wrapped here).
    let (title, note) = (at("update-list-cursor-title"), at("update-list-cursor-note"));
    assert!(note[1] >= title[1] + title[3] - 0.5, "cursor: the long versions stand under the name: {title:?} {note:?}");
    assert!((note[0] - title[0]).abs() < 0.5, "cursor: and begin where the name begins: {title:?} {note:?}");
    assert!((note[3] - NOTE_LINE).abs() < 0.5, "cursor: the versions are one line, whole, and are not cut: {note:?}");
}

#[gpui_kit::test]
fn the_rows_are_of_one_height_whether_they_are_one_line_or_two(cx: &mut TestAppContext) {
    let scene = opened(cx, 1440.0, "one_height", long_record());
    let _ = crate::workspace::update_rows_tests::boxes(cx, scene.1);
    let page = crate::scale::row_height(crate::scale::Row::Listed);
    for key in ["app", "claude", "codex", "gemini", "cursor"] {
        let row = at(&format!("update-list-row-{key}"));
        assert!((row[3] - page).abs() < 0.5, "{key}: a row is the page's own row, {page} points, as one line or as two: {row:?}");
    }
}

#[gpui_kit::test]
fn a_row_without_a_button_says_why_in_the_same_line_in_three_words_at_most(cx: &mut TestAppContext) {
    let (_scene, all) = the_list(cx, 1440.0, "why");
    assert!(!drawn(&all, "update-list-update-gemini"), "Gemini CLI has no line that was verified, so no button: {:?}", all.keys().collect::<Vec<_>>());
    assert!(drawn(&all, "update-list-why-gemini"), "and the word that says why stands in its place: {:?}", all.keys().collect::<Vec<_>>());
    let (why, row, title) = (at("update-list-why-gemini"), at("update-list-row-gemini"), at("update-list-gemini-title"));
    assert!(why[0] > row[0] + row[2] / 2.0 && why[0] + why[2] <= row[0] + row[2] + 0.5, "it is at the right end of its row: {why:?} {row:?}");
    assert!((middle(why) - middle(row)).abs() < 1.0, "in the middle of the row's height, where a button would stand: {why:?} {row:?}");
    assert!((why[3] - NOTE_LINE).abs() < 0.5, "it is ONE line of the quiet size: {why:?}");
    assert!(title[0] + title[2] <= why[0] + 0.5, "and the name is not under it: {title:?} {why:?}");
    for key in ["app", "claude", "codex"] {
        assert!(!drawn(&all, &format!("update-list-why-{key}")), "{key} has its button and says no why");
    }
    let words = why_no_button(&Action::Told { key: "gemini" }).expect("a row that is told says why");
    assert!(words.split_whitespace().count() <= 3, "three words at most: {words:?}");
    assert!(why_no_button(&Action::TypeLine { key: "claude", line: "claude update" }).is_none() && why_no_button(&Action::InWindow).is_none(), "a row with a button says none");
}

#[gpui_kit::test]
fn the_head_holds_when_the_look_was_made_and_the_list_has_no_foot(cx: &mut TestAppContext) {
    let (_scene, all) = the_list(cx, 1440.0, "head_looked");
    assert!(!drawn(&all, "update-list-foot"), "no line of its own is left under the rows: {:?}", all.keys().collect::<Vec<_>>());
    assert!(drawn(&all, "update-list-looked"), "when the look was made is in the head: {:?}", all.keys().collect::<Vec<_>>());
    let (head, title, looked) = (at("update-list-head"), at("update-list-title"), at("update-list-looked"));
    assert!(looked[0] >= head[0] - 0.5 && looked[0] + looked[2] <= head[0] + head[2] + 0.5 && looked[1] >= head[1] - 0.5 && looked[1] + looked[3] <= head[1] + head[3] + 0.5, "inside the head: {looked:?} {head:?}");
    assert!(looked[1] >= title[1] + title[3] - 0.5, "under the title: {title:?} {looked:?}");
    assert!((looked[0] - title[0]).abs() < 0.5, "beginning where the title begins: {title:?} {looked:?}");
    assert!((looked[3] - NOTE_LINE).abs() < 0.5, "ONE quiet line: {looked:?}");
    let (list, rows) = (at("update-list"), ["app", "claude", "codex", "gemini"].map(|key| at(&format!("update-list-row-{key}"))));
    let last = rows[3];
    assert!(list[1] + list[3] <= last[1] + last[3] + 0.5, "the list ends with its last row: {list:?} {last:?}");
}
