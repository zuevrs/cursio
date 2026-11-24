//! The room for the word on a tab that hugs its title is read from the width of the title as it is set, and not from how many letters it has (b3918): a title of wide letters takes the room of more,
//! and with the same count of letters it leaves none for the word where a title of narrow letters leaves enough. The rules of room as numbers are `tab_words.rs`.

use super::popover_kit::spots;
use super::tab_announce_tests::{asks, open, pass, FIRST};
use gpui_kit::TestAppContext;

#[gpui_kit::test]
fn two_titles_of_the_same_count_of_letters_have_not_the_same_room_for_the_word_when_one_is_wide_and_one_is_narrow(cx: &mut TestAppContext) {
    let scene = open(cx, true, 3);
    // Six letters each. The narrow ones are `i`; the wide ones are emoji, which the text system of the test platform sets twice as wide, as a screen sets a CJK letter (its own sets every letter of the
    // basic plane as wide as any other, so a CJK title could not tell the two apart here).
    let (narrow, wide) = ("i".repeat(6), "\u{1F600}".repeat(6));
    assert_eq!(narrow.chars().count(), wide.chars().count(), "the same count of letters");
    cx.update(|cx| {
        scene.view.update(cx, |ws, cx| {
            ws.tabs[1].name = Some(narrow);
            ws.tabs[2].name = Some(wide);
            cx.notify();
        })
    });
    asks(cx, &scene, FIRST + 1, "Which branch?");
    asks(cx, &scene, FIRST + 2, "Which branch?");
    // The line that a tab says stands in the place of its title for five seconds; after them the titles are back, each with its word where there is room for it.
    pass(cx, &scene, 6000);
    let drawn: Vec<String> = spots(cx, scene.handle, "tab-words-").into_keys().collect();
    assert_eq!(drawn, ["tab-words-1"], "the tab of the narrow title has its word and the tab of the wide one has none: the same count of letters is not the same room");
}
