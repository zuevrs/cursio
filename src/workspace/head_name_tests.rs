//! The name in the head of a pane where its room is short (`header_fit`, `build158_thread_narrow_rules`, Pack 3 of the study `research34`): the name of a
//! door has room for its caret as well as its words (`golden_empty_turn_410` drew `Claude C…`: the head counted the words and not the caret after them),
//! and a name that has room for less than three letters is not drawn, so that the tile stands alone (picture 18 of the study: `C…` at 140 points).

use super::agent_door_tests::{begins_a_thread, window_of};
use super::pane_view::{header_fit, Buttons, ChipFit, HeaderChips, NAME_BORROW, NAME_CARET, NAME_LETTER};
use super::popover_kit::spots;
use super::*;
use crate::testkit::agent_sheet::test_home::TestHome;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::TestAppContext;

/// What the fit counts for the words of a name of `letters` letters, as `header_fit_with` does.
fn words(letters: usize) -> f32 {
    (letters as f32 * NAME_LETTER + 5.0).clamp(30.0, 96.0)
}

/// The heads that these tests look at: the name as a plain label and as a door, the head of a Thread with every piece it has, and a name that is one
/// letter long.
fn heads() -> [(&'static str, HeaderChips); 4] {
    [
        ("a plain name of eleven letters", HeaderChips { heading_chars: 11, ..Default::default() }),
        ("a door's name of eleven letters", HeaderChips { heading_chars: 11, door: true, ..Default::default() }),
        (
            "the head of a Thread with every piece",
            HeaderChips { heading_chars: 11, door: true, form: true, find: true, zoomable: true, folder_chars: 16, branch_chars: 4, sentence_chars: 40, ..Default::default() },
        ),
        ("a name of one letter", HeaderChips { heading_chars: 1, ..Default::default() }),
    ]
}

#[test]
fn a_name_of_one_letter_is_not_drawn() {
    // The narrowest pane that the layout makes keeps the tile, the `...` and the close button, and of its 140 points 22 are left: the name was held at 36 and
    // drawn as one letter and an ellipsis (`C…`). With no room for three letters it is not drawn, and the tile stands alone.
    for (name, head) in heads().into_iter().take(3) {
        let narrowest = header_fit(crate::layout::MIN_PANE, head);
        assert_eq!(narrowest.buttons, Buttons::Folded, "{name}: the head has given up what it could: {narrowest:?}");
        assert_eq!(narrowest.name, ChipFit::Hidden, "{name}: {narrowest:?}");
    }
    // It comes back as soon as three letters of it fit, and stays: a pane never has a name and then none as it widens. What is left for the name at the
    // narrowest head is the width less 118 (the padding, the tile, three gaps and the two buttons: the `LEAST` of the head's own tests), the words
    // stand 7 points in from its edge and three letters are 22.2 points: 148 for a plain label, and 157 for a door, whose caret takes 16 instead of 7.
    // These numbers move with the table of the head (`PAD`, `TILE`, `GAP`, the buttons).
    for ((name, head), expected) in heads().into_iter().take(3).zip([148, 157, 157]) {
        let first = (crate::layout::MIN_PANE as i32..1400).find(|width| header_fit(*width as f32, head).name == ChipFit::Full).expect("a wide pane has the name");
        assert_eq!(first, expected, "{name}: the name comes at {first} points");
        for width in first..1400 {
            assert_eq!(header_fit(width as f32, head).name, ChipFit::Full, "{name}: the name went again at {width} points, after it came at {first}");
        }
    }
}

#[test]
fn a_name_that_is_short_is_drawn_where_it_fits() {
    // The least that a name needs is three letters or all of its own, whichever is less: a name of one letter has room at the narrowest pane.
    let (_, one) = heads()[3];
    assert_eq!(header_fit(crate::layout::MIN_PANE, one).name, ChipFit::Full, "a name of one letter fits at the narrowest pane");
    // The names that are long have it where they always had it: at every width that is wide enough for the name and the pieces of the head.
    let (_, long) = heads()[0];
    assert_eq!(header_fit(400.0, long).name, ChipFit::Full);
    assert_eq!(header_fit(1200.0, long).name, ChipFit::Full);
}

#[test]
fn the_name_of_a_door_has_room_for_its_caret_as_well_as_its_words() {
    // The head that is full gives up a piece (the sign of Find first) before it cuts a name that a door has after it a caret of 16 points: at 410 the
    // Thread of `golden_empty_turn_410` had `Claude C…`, 9 of 11 letters, because the room of the words alone was counted. From the width at which a
    // head with nothing left to give has room for the words and the caret, the name has both.
    for (name, head) in heads().into_iter().filter(|(_, head)| head.door) {
        let bare = words(head.heading_chars) + NAME_CARET;
        for width in (260..1400).map(|width| width as f32) {
            let fit = header_fit(width, head);
            assert!(fit.heading_max >= bare, "{name} at {width}: the name has {} points, its words {} and its caret {NAME_CARET}: {fit:?}", fit.heading_max, words(head.heading_chars));
        }
    }
    // A name that is a plain label has no caret to keep room for, and the head of it is as it always was: its words and no more (the narrowest head that
    // holds them whole is 205 points).
    let (_, plain) = heads()[0];
    assert!(header_fit(210.0, plain).heading_max >= words(plain.heading_chars));
    assert!(header_fit(210.0, plain).heading_max < words(plain.heading_chars) + NAME_CARET);
}

#[test]
fn a_name_at_the_edge_of_its_room_takes_some_of_the_quiet_lines_before_it_is_cut() {
    // A head that stopped giving pieces up at the edge of what it counted for the name drew `Cod…` for `Codex` with most of the head clear: the words of a name are a few
    // points off the average that a letter is counted at, and the line of the folder and the branch is clear at rest. While the head keeps that line, the name has
    // `NAME_BORROW` of room beyond what it was counted; a door's name has it beyond its caret.
    for door in [false, true] {
        let head = HeaderChips { heading_chars: 5, door, folder_chars: 5, branch_chars: 4, ..Default::default() };
        let counted = words(head.heading_chars) + if door { NAME_CARET } else { 0.0 };
        let mut with_a_line = 0;
        for width in (crate::layout::MIN_PANE as usize)..1400 {
            let fit = header_fit(width as f32, head);
            if fit.folder == ChipFit::Hidden && fit.branch == ChipFit::Hidden {
                continue;
            }
            with_a_line += 1;
            assert!(fit.heading_max >= counted + NAME_BORROW - 0.01, "door {door} at {width}: the name has {} points, counted {counted} and {NAME_BORROW} more: {fit:?}", fit.heading_max);
        }
        assert!(with_a_line > 100, "door {door}: the head keeps its line over a good many widths ({with_a_line})");
    }
}

/// What the head of the pane `id` draws of its name: the element that is picked up by, and the caret of a door inside it.
fn drawn_of_the_name(cx: &mut TestAppContext, handle: gpui_kit::AnyWindowHandle, id: PaneId) -> (bool, bool, f32) {
    cx.update_window(handle, |_, window, cx| {
        window.bounds_changed(cx);
        window.render_frame(cx);
        window.render_frame(cx);
    })
    .unwrap();
    let boxes = spots(cx, handle, "pane-head-");
    (boxes.contains_key(&format!("pane-head-name-{id}")), boxes.contains_key(&format!("pane-head-door-{id}")), boxes[&format!("pane-head-{id}")][2])
}

#[gpui_kit::test]
fn the_head_of_the_narrowest_pane_has_no_caret_and_the_pane_can_still_be_picked_up_by_it(cx: &mut TestAppContext) {
    let home = TestHome::new("head-name-narrow");
    let (_guard, handle, ws) = window_of(cx, &home, &[(71, "cursio")], false);
    begins_a_thread(&ws, 71, "Claude Code", &home, cx);
    // A Thread that has said nothing of what it can change has no foot row: the head is the door, with its caret, in a pane that has the room for it.
    let (name, caret, pane) = drawn_of_the_name(cx, handle, 71);
    assert_eq!((name, caret), (true, true), "the name is a door with its caret in a pane of {pane} points");
    cx.update_window(handle, |_, window, _| window.resize(gpui_kit::size(gpui_kit::px(crate::layout::MIN_PANE), gpui_kit::px(700.0)))).unwrap();
    let (name, caret, pane) = drawn_of_the_name(cx, handle, 71);
    assert!(pane <= crate::layout::MIN_PANE + 0.5, "the pane is the narrowest that the layout makes: {pane} points");
    // The name is still the door by the window's rule and the element that the pane is picked up by is still drawn (its probe names are what scripts
    // press), but its words and its caret are not: the tile stands alone in the head.
    assert!(cx.update(|cx| ws.read(cx).head_name_is_door(71, cx)));
    assert!(name, "the element of the name is drawn, for a pane is picked up by it");
    assert!(!caret, "and the caret of a door that has no words before it is not");
}
