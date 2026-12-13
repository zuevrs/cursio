//! A completion taken after letters that are more than one byte, more than one UTF-16 unit or more than one char (an emoji, a family, a letter with its accent apart, a flag, a right-to-left mark): the words
//! are counted in bytes and the editor in UTF-16 units, so a word that is written over a range worked out for the one by the count of the other lands in the wrong place, and the x of its chip takes the wrong
//! letters with it. What stands in front of the `@` must be what stood there.

use super::*;
use crate::chat_ui::window_tests::mentions_and_drafts::a_project;

/// What a person has written before the `@`.
const FRONTS: [&str; 6] = [
    "\u{1f600}",
    "\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}\u{200d}\u{1f466}",
    "e\u{301}",
    "\u{41f}\u{440}\u{438}\u{432}\u{435}\u{442}",
    "\u{1f1f7}\u{1f1fa}",
    "\u{202e}abc",
];

#[gpui_kit::test]
fn a_file_taken_after_odd_letters_is_written_over_the_at_and_the_x_of_its_chip_takes_only_the_chip(cx: &mut TestAppContext) {
    for front in FRONTS {
        let (_guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
        let dir = a_project("offers-odd-letters");
        terminal.update(cx, |terminal, _| terminal.cwd = Some(dir.clone()));
        cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.add_text(&format!("{front} @"), window, cx))).unwrap();
        cx.run_until_parked();
        let rows = cx.update(|cx| view.read(cx).offers().map(|(rows, _)| rows)).unwrap_or_else(|| panic!("{front:?}: the offers are open at the `@`"));
        let at = rows.iter().position(|row| row == "README.md").unwrap_or_else(|| panic!("{front:?}: the file is offered: {rows:?}"));
        cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.offer_accept(Some(at), window, cx))).unwrap();
        cx.run_until_parked();
        let draft = cx.update(|cx| view.read(cx).draft(cx));
        assert_eq!(draft, format!("{front} @README.md "), "{front:?}: the chosen file takes the place of the `@` and the letters before it stay");
        // The x of the chip: it begins where the `@` was, which is counted in bytes by the field and in UTF-16 units by the editor.
        let start = front.len() + 1;
        cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.chip_take_out(start, window, cx))).unwrap();
        cx.run_until_parked();
        let draft = cx.update(|cx| view.read(cx).draft(cx));
        assert_eq!(draft.trim_end(), front, "{front:?}: the x takes the chip and none of the letters before it: {draft:?}");
    }
}
