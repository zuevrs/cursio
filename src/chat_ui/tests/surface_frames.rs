//! The frames that dock above the Thread's field and the arrival they share (build168, s9, from the study of surfaces `research39`): the ask card is a card of the table, with
//! the ring and the tight shadow of one; the selection bar is a list of step 1 with the corner of a control; a tray comes up eight points
//! from clear, over 150 ms, and is where it is when it is done. Pure: the boxes are read from what they were told, no window. (The test of the offers list's frame, a list of step 1
//! with the corner of a popup, is deleted: the list is Cursor's small popover now, with its own corner, and the test fixed the look of the old one.)

use crate::chat_ui::{ask_card, cursor, motion};
use crate::design::{self, frame_check::{assert_corner, assert_frame, assert_room, themes, told}};
use crate::theme::contrast;

/// The ask card has the corner and room of the anatomy of a card, the fill of the field under it, and then the shadow of a card (`design::CARD`: the tight one) and the ONE ring after
/// it, which is the table's 12 per cent of the text into the card's own fill and never a fainter line than the Thread's outline over that fill (the line that tells the card
/// from the pane in a Light look). It had the ring and no shadow.
#[test]
fn the_ask_card_has_a_ring_and_the_shadow_of_a_card_in_every_scheme() {
    for (name, theme) in themes() {
        let style = told(&mut ask_card::frame(theme, 7));
        assert_corner(&style, design::Form::Panel.corner().points(), name);
        assert_room(&style, (design::card::PAD, design::card::PAD, design::card::PAD, design::card::PAD), name);
        assert_eq!(style.background, Some(gpui_kit::Fill::from(ask_card::ground(theme))), "{name}: the fill is the field's, which is no rung of the ladder");
        let mut wanted = design::CARD.shadow.of(&theme);
        wanted.push(design::edge_ring(ask_card::ring(theme)));
        assert_eq!(style.box_shadow, Some(wanted), "{name}: the shadow of a card, and the one ring after it");
        let (ring, outline, ground) = (ask_card::ring(theme), ask_card::edge(theme), ask_card::ground(theme));
        assert!(contrast(ring, ground) >= contrast(outline, ground), "{name}: the ring ({}) reads no worse than the outline it had ({})", contrast(ring, ground), contrast(outline, ground));
    }
}

/// The selection bar is a list of step 1 too: its actions stand `BAR_PAD` in from the edge, the corner is a control's, the ring is the table's and the shadow the tight one.
#[test]
fn the_selection_bar_is_a_list_of_step_one_in_every_scheme() {
    assert_eq!(crate::chat_ui::selection::BAR_PAD, design::POP.list().pad.down, "the bar's room is the list's");
    for (name, theme) in themes() {
        let style = told(&mut cursor::bar_frame(&theme));
        assert_frame(&style, &theme, design::POP.list(), name);
        assert_room(&style, (4.0, 4.0, 4.0, 4.0), name);
    }
}

/// A tray comes up from eight points below and from clear, and when it is done it is where it is and whole; the box in the flow is moved by an offset of the drawing, which takes
/// no room.
#[test]
fn a_tray_comes_up_eight_points_from_clear_and_is_where_it_is_when_it_is_done() {
    use gpui_kit::{Styled as _, div};
    let begins = told(&mut motion::tray_step(div(), 0.0, motion::lowered));
    assert_eq!(begins.opacity, Some(0.0), "clear when it starts");
    assert_eq!(begins.position, Some(gpui_kit::Position::Relative), "moved by the drawing, not by its room");
    assert_eq!(begins.inset.top, Some(crate::scale::px(8.0).into()), "eight points below its place");
    let ends = told(&mut motion::tray_step(div(), 1.0, motion::lowered));
    assert_eq!(ends.opacity, Some(1.0), "whole when it is done");
    assert_eq!(ends.inset.top, Some(crate::scale::px(0.0).into()), "and in its place");
    let half = told(&mut motion::tray_step(div(), 0.5, motion::lowered));
    let (clear, below) = design::motion::TRAY_IN.at(0.5);
    assert_eq!(half.opacity, Some(clear), "on the curve of the table");
    assert_eq!(half.inset.top, Some(crate::scale::px(below).into()));
    assert!(clear > 0.5 && below < 4.0, "an out curve is more than half of the way at half of the time: {clear} {below}");
    // A box that is anchored at its foot is lowered by taking from its margin: the offers list says it.
    let list = told(&mut motion::tray_step(div().mb(crate::scale::px(20.0)), 0.0, |list, below| list.mb(crate::scale::px(20.0 - below))));
    assert_eq!(list.margin.bottom, Some(crate::scale::px(12.0).into()));
}

/// A popover (the list of `@` and `/`, Cursor's typeahead, which is no tray) comes up from a little below its place and from clear, and is where it is and whole when it is done; it is quicker
/// than a tray and rises less, and what it lowers is its margin, so nothing under it moves.
#[test]
fn a_popover_comes_up_from_clear_and_is_where_it_is_when_it_is_done_and_is_quicker_than_a_tray() {
    use gpui_kit::{Styled as _, div};
    let lower = |list: gpui_kit::Div, below: f32| list.mb(crate::scale::px(20.0 - below));
    let (_, below) = design::motion::POP_IN.at(0.0);
    assert!(below > 0.0 && below < design::motion::TRAY_IN.at(0.0).1, "it rises a little, and less than a tray does: {below}");
    let begins = told(&mut motion::pop_step(div().mb(crate::scale::px(20.0)), 0.0, lower));
    assert_eq!(begins.opacity, Some(0.0), "clear when it starts");
    assert_eq!(begins.margin.bottom, Some(crate::scale::px(20.0 - below).into()), "lowered by taking from its margin");
    let ends = told(&mut motion::pop_step(div().mb(crate::scale::px(20.0)), 1.0, lower));
    assert_eq!(ends.opacity, Some(1.0), "whole when it is done");
    assert_eq!(ends.margin.bottom, Some(crate::scale::px(20.0).into()), "and in its place");
    assert!(design::motion::POP_IN.motion.time < design::motion::TRAY_IN.motion.time, "a popover is quicker than a tray");
}
