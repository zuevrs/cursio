//! A past message of his words is a card with the box's fill and no edge (his A930b: build306 took the whole box off a past message, and he said that the card stays, with its
//! fill and without the line round it). Read here from what the window painted (`Window::painted_quads`: what a person sees, since the test platform draws no picture) and from
//! the boxes that are drawn: at rest the card's own fill is painted under the words of a message (`user_box::ground`, one solid colour), the pointer on one that can be edited
//! fills it with `user_box::card_pointed` and no more, the room of the row is the room that the box's padding gave (so no height moved), a message that is cut is as high as it
//! was at 410 and 900 points, and the cut ends the way the pane allows (`user_box::Cut`) on the card's fill: at the whole third line with `Show more` under it where the pane
//! lets the desktop through, which is every plain look, and with a fade where its card is whole. The edge of a box is a shadow, which the platform keeps to itself, so that its
//! absence is pinned by the lint of the source at the end. The file keeps the name it had while the message was unframed. No agent runs: the Thread is told by hand.

use super::composer_and_bar::a_message_of_lines;
use super::edit_and_revert::{click_named, the_edit_of};
use super::message_time::{Boxes, at, boxes, middle, move_to, size_to};
use super::*;
use crate::chat::{Event, How};
use crate::chat_ui::cards::{message_corner, strip_facts};
use crate::chat_ui::user_box;

/// A window of the look of a card that is whole, so that the pane has a colour of its own (no plain look has: its card is a part of itself).
fn solid_card(theme: Theme) -> Theme {
    Theme { card: gpui_kit::Hsla { a: 1.0, ..theme.card }, ..theme }
}

/// What the window painted at a point, as the screen has it: the solid quads that cover it, as `(left, top, width, height, colour)` in points, the window's own ground
/// (the quad as big as the window, which the kit's root paints under everything) left out.
fn painted_at(window: &Window, x: f32, y: f32) -> Vec<(f32, f32, f32, f32, gpui_kit::Hsla)> {
    let scale = window.scale_factor();
    let points = |pixels: gpui_kit::ScaledPixels| f64::from(pixels) as f32 / scale;
    let size = window.viewport_size();
    let (wide, high) = (f32::from(size.width), f32::from(size.height));
    let mut found = Vec::new();
    for quad in window.painted_quads() {
        let (left, top) = (points(quad.bounds.origin.x), points(quad.bounds.origin.y));
        let (width, height) = (points(quad.bounds.size.width), points(quad.bounds.size.height));
        let is_the_windows = left <= 0.5 && top <= 0.5 && width >= wide - 0.5 && height >= high - 0.5;
        if is_the_windows || x < left || x >= left + width || y < top || y >= top + height {
            continue;
        }
        if let Some(fill) = quad.background.as_solid() {
            found.push((left, top, width, height, fill));
        }
    }
    found
}

/// Whether two colours are one colour, as the screen has them: each channel within half a level of eight bits.
fn same(a: gpui_kit::Hsla, b: gpui_kit::Hsla) -> bool {
    let (a, b) = (a.to_rgb(), b.to_rgb());
    [(a.r, b.r), (a.g, b.g), (a.b, b.b), (a.a, b.a)].iter().all(|(one, other)| (one - other).abs() <= 0.5 / 255.0)
}

/// Whether a painted quad is the box `card` filled with `fill`, give or take a point.
fn is_the_fill(quad: (f32, f32, f32, f32, gpui_kit::Hsla), card: (f32, f32, f32, f32), fill: gpui_kit::Hsla) -> bool {
    let (left, top, width, height, colour) = quad;
    same(colour, fill) && (left - card.0).abs() <= 1.0 && (top - card.1).abs() <= 1.0 && (width - card.2).abs() <= 1.0 && (height - card.3).abs() <= 1.0
}

/// The gradients that the window painted inside `card` and as wide as it is: a fade has one, as high as `user_box::FADE`.
fn fades_in(window: &Window, card: (f32, f32, f32, f32)) -> Vec<(f32, f32, f32, f32)> {
    let scale = window.scale_factor();
    let points = |pixels: gpui_kit::ScaledPixels| f64::from(pixels) as f32 / scale;
    window
        .painted_quads()
        .into_iter()
        .filter(|quad| quad.background.as_solid().is_none())
        .map(|quad| (points(quad.bounds.origin.x), points(quad.bounds.origin.y), points(quad.bounds.size.width), points(quad.bounds.size.height)))
        .filter(|&(left, top, width, height)| {
            (height - user_box::FADE).abs() <= 0.5 && (width - card.2).abs() <= 2.0 && left >= card.0 - 1.0 && top >= card.1 - 1.0 && top + height <= card.1 + card.3 + 1.0
        })
        .collect()
}

fn painted(cx: &mut TestAppContext, handle: AnyWindowHandle, x: f32, y: f32) -> Vec<(f32, f32, f32, f32, gpui_kit::Hsla)> {
    cx.update_window(handle, |_, window, _| painted_at(window, x, y)).unwrap()
}

fn faded(cx: &mut TestAppContext, handle: AnyWindowHandle, card: (f32, f32, f32, f32)) -> Vec<(f32, f32, f32, f32)> {
    cx.update_window(handle, |_, window, _| fades_in(window, card)).unwrap()
}

fn turn(words: &str) -> Vec<Event> {
    vec![Event::User { text: words.into(), queued: false, files: Vec::new() }, Event::Said { text: "Done.".into(), fresh: true }, Event::Done { how: How::Fine, words: "done".into(), secs: 1 }]
}

/// Two turns: his words are the items 0 and 3.
fn two_turns(first: &str) -> Vec<Event> {
    let mut said = turn(first);
    said.extend(turn("and the tests"));
    said
}

/// Three places of a box that no word stands on: the strip over the words, the strip under them and the margin at the left, away from the corners.
fn bare_places(card: (f32, f32, f32, f32)) -> [(&'static str, f32, f32); 3] {
    [("the strip over the words", card.0 + card.2 / 2.0, card.1 + 3.0), ("the strip under them", card.0 + card.2 / 2.0, card.1 + card.3 - 3.0), ("the margin at the left", card.0 + 3.0, card.1 + card.3 / 2.0)]
}

/// Whether the card has `fill` under it at each of its bare places (the box of the row, painted with that colour, among what covers the place).
fn is_filled_with(cx: &mut TestAppContext, handle: AnyWindowHandle, card: (f32, f32, f32, f32), fill: gpui_kit::Hsla) -> Result<(), String> {
    for (what, x, y) in bare_places(card) {
        let over = painted(cx, handle, x, y);
        if !over.iter().any(|quad| is_the_fill(*quad, card, fill)) {
            return Err(format!("no fill {fill:?} of the box {card:?} at {what} ({x:.0}, {y:.0}): {over:?}"));
        }
    }
    Ok(())
}

#[gpui_kit::test]
fn a_past_message_of_one_line_has_the_fill_of_the_box_at_rest_and_no_more_and_the_card_tone_under_the_pointer_and_the_height_it_had(cx: &mut TestAppContext) {
    // Mended to the new fact (his A930b): build306 left a past message no fill at rest and washed its row see-through under the pointer; he said that the card stays, with its
    // fill and without the edge. At rest the box's own tone is painted under the words, one solid colour in the box of the row and nothing else; under the pointer the same box
    // is filled with the tone that the wash makes of it (`card_pointed`), which replaces the fill and does not lie on it.
    let (_guard, handle, _terminal, view) = chat_window(cx, true, two_turns("fix the build"));
    let theme = cx.read(|cx| view.read(cx).theme);
    let (ground, lit) = (user_box::ground(&theme), user_box::card_pointed(&theme));
    assert!(!same(ground, lit), "the lit tone is a step from the tone at rest");
    size_to(cx, handle, 860.0, 760.0);
    move_to(cx, handle, 2.0, 2.0);
    let found = boxes(cx, handle);
    let card = at(&found, "msg-box-0");
    // The row keeps the room that the padding of the box gave: a line of the prose and the padding at the top and the foot, as it did.
    assert!((card.3 - (2.0 * S2 + PROSE * PROSE_LINE)).abs() <= 1.0, "a message of one line keeps the height that its box had: {card:?}");
    for (what, x, y) in bare_places(card) {
        let over = painted(cx, handle, x, y);
        assert_eq!(over.len(), 1, "at rest one thing is painted at {what} of his message ({x:.0}, {y:.0}), the fill of its box: {over:?}");
        assert_eq!(over[0].4.a, 1.0, "the fill is one solid colour, so that nothing of the pane shines through the card: {over:?}");
        assert!(is_the_fill(over[0], card, ground), "at rest it is the box's own tone, in the box of the row and no other: {over:?} for {card:?} and {ground:?}");
    }
    // The pointer on it: the card is filled with the tone that the wash makes of its fill, solid, in the same box, and nothing else is painted (the edge is no part of it).
    let (x, y) = middle(card);
    move_to(cx, handle, x, y);
    for (what, at_x, at_y) in bare_places(card) {
        let over = painted(cx, handle, at_x, at_y);
        assert_eq!(over.len(), 1, "the pointer on his message paints one thing at {what}: {over:?}");
        assert_eq!(over[0].4.a, 1.0, "lit it is still one solid colour: {over:?}");
        assert!(is_the_fill(over[0], card, lit), "the card is lit with `card_pointed`, in the box of the row and no other: {over:?} for {card:?} and {lit:?}");
    }
    assert_eq!(boxes(cx, handle)["msg-box-0"], card, "the pointer moves nothing: the card is as high and as wide as it was");
    move_to(cx, handle, 2.0, 2.0);
    for (what, x, y) in bare_places(card) {
        let over = painted(cx, handle, x, y);
        assert!(over.len() == 1 && is_the_fill(over[0], card, ground), "the pointer is gone, and the card is its fill again at {what}: {over:?}");
    }
}

#[gpui_kit::test]
fn the_corner_of_every_message_of_his_is_clear_until_the_pointer_is_on_its_row_and_stands_in_the_row_all_the_same(cx: &mut TestAppContext) {
    // Mended to the new fact (his A933g): the corner stood for good on the message that began the last turn that is over and came with the pointer on every other; it comes with the
    // pointer on all of them now, and stays in sight while a question is under the message. Mended again to the new fact (the corner fades in and out, `cards::Pointed`'s way): its opacity is
    // no longer the one that the element is given but the fade's, which the window records (`pointed_corner.rs` reads it drawn, at rest, at 50 ms and at 110 ms), so what is held here is whether
    // the corner is asked to fade.
    let (_guard, handle, _terminal, view) = chat_window(cx, true, two_turns("fix the build"));
    size_to(cx, handle, 860.0, 760.0);
    let found = boxes(cx, handle);
    cx.read(|cx| {
        let weak = view.downgrade();
        let theme = view.read(cx).theme;
        for (ix, words) in [(0, "fix the build"), (3, "and the tests")] {
            let item = Item::User { text: words.into(), queued: false, files: Vec::new() };
            let facts = strip_facts(ix, &item, &weak, cx).expect("facts");
            assert!(facts.can_edit, "message {ix}: the agent is quiet, a press edits it");
            let corner = message_corner(ix, &facts, false, theme, &weak, cx);
            assert!(corner.fades, "message {ix}: the corner is clear until the pointer is on the row, whichever turn it began");
            let asked = message_corner(ix, &facts, true, theme, &weak, cx);
            assert!(!asked.fades, "message {ix}: a question under the message keeps its corner in sight");
        }
    });
    for ix in [0, 3] {
        let (card, copy) = (at(&found, &format!("msg-box-{ix}")), at(&found, &format!("msg-copy-{ix}")));
        // In the row, whether or not it is shown: it stays in the layout, so that the row has its height with or without it, at the right and on the line.
        assert!(copy.0 >= card.0 + card.2 / 2.0 && copy.0 + copy.2 <= card.0 + card.2 + 0.5, "message {ix}: Copy is at the right of its row: {copy:?} in {card:?}");
        assert!(copy.1 >= card.1 - 0.5 && copy.1 + copy.3 <= card.1 + card.3 + 0.5, "message {ix}: and inside it: {copy:?} in {card:?}");
    }
}

fn a_cut_thread() -> Vec<Event> {
    vec![Event::User { text: a_message_of_lines(40), queued: false, files: Vec::new() }, Event::Said { text: "Done.".into(), fresh: true }, Event::Done { how: How::Fine, words: "done".into(), secs: 1 }]
}

/// The boxes of the cut message at a width, when it is cut.
fn cut_at(cx: &mut TestAppContext, handle: AnyWindowHandle, width: f32) -> Boxes {
    size_to(cx, handle, width, 900.0);
    boxes(cx, handle)
}

#[gpui_kit::test]
fn where_the_pane_is_see_through_a_cut_message_ends_at_its_whole_third_line_with_show_more_under_it_as_high_as_it_was_at_410_and_900_points(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, a_cut_thread());
    let theme = cx.read(|cx| view.read(cx).theme);
    assert!(theme.pane_is_see_through(), "the window of the test is of a plain look, whose card is a part of itself");
    assert_eq!(user_box::cut_of(&Theme::new(Appearance::Dark)), user_box::Cut::Foot);
    for width in [410.0f32, 900.0] {
        let found = cut_at(cx, handle, width);
        let (card, fold) = (at(&found, "msg-box-0"), at(&found, "msg-fold-0"));
        assert!((card.3 - (2.0 * S2 + user_box::CUT_HEIGHT)).abs() <= 1.0, "at {width}: cut it is as high as it was, 3.5 lines of words and the padding: {card:?}");
        // Show more is a button of the row under the third line: the room of the half line that is not shown and the padding, at the text edge.
        assert!((fold.3 - STRIP).abs() <= 1.0 && fold.3 >= crate::controls::HIT, "at {width}: a button as high as a button is: {fold:?}");
        assert!((fold.1 + fold.3 - (card.1 + card.3)).abs() <= 1.0, "at {width}: it stands at the foot of the message: {fold:?} in {card:?}");
        assert!(fold.1 >= card.1 + S2 + user_box::CUT_WHOLE - 5.0, "at {width}: under the three whole lines, not over a fourth: {fold:?} in {card:?}");
        assert!((fold.0 + S2 - (card.0 + user_box::TEXT_IN)).abs() <= 1.0, "at {width}: its words begin at the text edge: {fold:?} in {card:?}");
        assert!(fold.2 < card.2 / 2.0, "at {width}: a button of the row and not the whole message: {fold:?} in {card:?}");
        // The corner stands in the same row, at the right, and nothing fades.
        for name in ["msg-copy-0", "msg-revert-0"] {
            let one = at(&found, name);
            assert!(one.1 >= fold.1 - 1.0 && one.1 + one.3 <= fold.1 + fold.3 + 1.0 && one.0 >= fold.0 + fold.2, "at {width}: {name} is in the foot, right of Show more: {one:?} and {fold:?}");
        }
        assert!(faded(cx, handle, card).is_empty(), "at {width}: the cut is at a whole line and nothing fades");
        // The foot is in the card, on its fill: the cut ends on the box's own tone.
        if let Err(said) = is_filled_with(cx, handle, card, user_box::ground(&theme)) {
            panic!("at {width}: the cut message stands on its fill: {said}");
        }
    }
}

#[gpui_kit::test]
fn show_more_opens_the_message_in_its_place_and_says_show_less_and_a_press_on_the_words_edits_it(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, a_cut_thread());
    // As tall as the Thread is when the message is open, so that the list does not move under the presses.
    size_to(cx, handle, 860.0, 2_000.0);
    let cut = boxes(cx, handle);
    let shut = at(&cut, "msg-box-0");
    cx.update_window(handle, |_, window, cx| {
        click_named(window, cx, "msg-fold-0");
        assert_eq!(the_edit_of(&view, cx), None, "Show more opens the message in its place, it opens no box that edits");
        assert!(view.read(cx).is_open(&user_box::key(0), false), "the message is open");
    })
    .unwrap();
    let open = boxes(cx, handle);
    let (card, fold) = (at(&open, "msg-box-0"), at(&open, "msg-fold-0"));
    assert!(card.3 > shut.3 + 1.0, "open, the message shows more than it did cut: {card:?} was {shut:?}");
    assert!((fold.1 + fold.3 - (card.1 + card.3)).abs() <= 1.0, "Show less is at the foot of the open message: {fold:?} in {card:?}");
    cx.update_window(handle, |_, window, cx| {
        click_named(window, cx, "msg-fold-0");
        assert!(!view.read(cx).is_open(&user_box::key(0), false), "Show less cuts it again");
    })
    .unwrap();
    let again = boxes(cx, handle);
    assert!((at(&again, "msg-box-0").3 - shut.3).abs() <= 1.0, "cut again it is as high as it was");
    cx.update_window(handle, |_, window, cx| {
        click_named(window, cx, "msg-box-0");
        assert!(the_edit_of(&view, cx).is_some_and(|(ix, ..)| ix == 0), "a press on the words opens the box that edits the message, as it did");
    })
    .unwrap();
}

#[gpui_kit::test]
fn where_the_pane_has_a_colour_of_its_own_a_cut_message_fades_into_its_fill_as_high_as_it_was_and_is_itself_the_press_target(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, a_cut_thread());
    let theme = solid_card(Theme::new(Appearance::Dark));
    assert_eq!(user_box::cut_of(&theme), user_box::Cut::Fade);
    cx.update(|cx| view.update(cx, |view, cx| view.set_theme(theme, cx)));
    for width in [410.0f32, 900.0] {
        let found = cut_at(cx, handle, width);
        let (card, fold) = (at(&found, "msg-box-0"), at(&found, "msg-fold-0"));
        assert!((card.3 - (2.0 * S2 + user_box::CUT_HEIGHT)).abs() <= 1.0, "at {width}: cut it is as high as it was: {card:?}");
        assert!((fold.0 - card.0).abs() <= 0.5 && (fold.1 - card.1).abs() <= 0.5 && (fold.2 - card.2).abs() <= 0.5 && (fold.3 - card.3).abs() <= 0.5, "at {width}: the message is its own press target: {fold:?} for {card:?}");
        let fades = faded(cx, handle, card);
        assert_eq!(fades.len(), 1, "at {width}: one fade, over the half line: {fades:?}");
        let (_, top, _, height) = fades[0];
        assert!((top + height - (card.1 + card.3 - S2)).abs() <= 1.0, "at {width}: it ends where the padding under the words begins: {fades:?} in {card:?}");
        // The fade runs into the card's own fill, which stands under it whole.
        if let Err(said) = is_filled_with(cx, handle, card, user_box::ground(&theme)) {
            panic!("at {width}: the faded message stands on its fill: {said}");
        }
    }
    // A press on it edits the message (the agent is quiet), as it did.
    cx.update_window(handle, |_, window, cx| {
        click_named(window, cx, "msg-fold-0");
        assert!(the_edit_of(&view, cx).is_some_and(|(ix, ..)| ix == 0), "a press on the message opens the box that edits it");
    })
    .unwrap();
}

#[test]
fn the_row_of_a_message_says_a_fill_and_no_edge_for_its_words_and_neither_for_the_pictures_that_stand_alone() {
    // Mended to the new fact (his A930b): it said that a past message names neither the box's tone nor its edge. The words have the box's fill again and still no edge. The edge of a
    // box is a shadow, which the platform does not paint into what a test reads, so the source of the row is read for it (`edit_row`, the box that edits, and the pinned prompt are
    // the cards that have the edge). A row of pictures that stands alone is no card: it names no fill at all.
    let source = crate::testkit::tree::read("src/chat_ui/rows.rs");
    let from = source.find("pub(super) fn user_row(").expect("the row of a message of his");
    let to = from + source[from..].find("\n/// Where a press of the pointer began").expect("what comes after it");
    let row = &source[from..to];
    let split = row.find("let alone = alone_row.map(").expect("the row of the pictures that stand alone");
    let end = split + row[split..].find("\n}\n").expect("the end of the row");
    let (words, alone) = (&row[..split], &row[split..end]);
    for painted in [".edged(", "user_box::edge", "user_box::pointed"] {
        assert!(!words.contains(painted) && !alone.contains(painted), "the row of a message of his names `{painted}`: a past message has the box's fill and no edge (his A930b)");
    }
    for wanted in ["user_box::ground(&theme)", ".bg(ground)", "user_box::card_pointed(&theme)"] {
        assert!(words.contains(wanted), "the card of his words does not name `{wanted}`: it is filled with the box's tone, and lit with the one that the wash makes of it");
    }
    for painted in [".bg(", "user_box::ground", "user_box::card_pointed"] {
        assert!(!alone.contains(painted), "the row of pictures that stand alone names `{painted}`: it is no card (his A909a)");
    }
}
