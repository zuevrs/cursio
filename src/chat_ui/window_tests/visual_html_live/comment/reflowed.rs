//! A comment pick whose page is laid out again between the click and the picture (`visual::comment`). The part of the page that is taken is the box that the click found the element in, so it is the
//! element's only where the page is as it was: the page says where the element is NOW when it answers about its fields (`picker::decode_seen`), and the height that it last told is looked at again
//! when the picture comes. The web view is the system's and a test cannot lay a page out, so the stand-in of `visual_html_live` says what a page that was laid out again would say, at the moment
//! that a test chooses. What these read is that a page that moved gets no picture, asked for or kept, by the way of a picture that could not be made (what was hidden is given back, the Thread says
//! so once, the chip and the words stay), that a page that did not move gets the part that the click found, that a person can click or press again after a refusal, and that what comes for a pick
//! that is over is none of anything.

use super::interrupted::{a_whole_pick, counts, end_message, latest_nonce, picture, told_since};
use super::*;

/// Where the click of `click_message` found the button, as the page says it again: the box (10, 20, 200 by 40) and the window (800 by 200).
const CLICKED: [f64; 6] = [10.0, 20.0, 200.0, 40.0, 800.0, 200.0];

/// The same button, 44 points lower: a page that was laid out again.
const LOWER: [f64; 6] = [10.0, 64.0, 200.0, 40.0, 800.0, 200.0];

/// The part of the page that the click's box covers, which is what the picture is asked for.
const PART: [f64; 4] = [10.0, 20.0, 200.0, 40.0];

/// What the page says after the mask, with where the element that was clicked last is now: `place` is its box and the size of the window.
fn masked_at(nonce: &str, hidden: bool, place: [f64; 6]) -> String {
    json!({"k": "masked", "nonce": nonce, "ok": hidden, "box": place}).to_string()
}

/// A pick that is begun and clicked on the button: the page is asked about its fields, and its word is what is waited for. Shift is held at the click when `shift` says so.
fn clicked(cx: &mut TestAppContext, handle: AnyWindowHandle, stub: &seam::Stub, key: inline::Key, id: usize, shift: bool) -> String {
    press(cx, handle, &pill_of(id));
    let nonce = latest_nonce(stub);
    hear(cx, handle, stub, key, Said::Picked(click_message(&nonce, shift)));
    nonce
}

/// The page tells that it is `height` tall, and its card is put again where it drew its place.
fn grown(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, stub: &seam::Stub, key: inline::Key, height: f64) {
    hear(cx, handle, stub, key, Said::Beat { height, refused: 0, last: None });
    frame(cx, handle, view);
    frame(cx, handle, view);
}

#[gpui_kit::test]
fn a_page_that_says_the_clicked_element_is_somewhere_else_gets_no_picture_and_the_chip_and_the_words_stay(cx: &mut TestAppContext) {
    let (_guard, handle, view, stub, _standing, key, id) = card_and_field(cx, "Look.", 5);
    // A picture that was kept before: it, the chip of its element and the words are what a refusal must not touch.
    a_whole_pick(cx, handle, &stub, key, id, 1);
    let words = words_of(cx, &view);
    let nonce = clicked(cx, handle, &stub, key, id, false);
    assert_eq!(annotations(cx, &view), [1, 2], "the element is a chip from the click");
    let (sent, asked) = counts(&stub);
    // The page was laid out again after the click: the button is 44 points lower than where the click found it.
    hear(cx, handle, &stub, key, Said::Picked(masked_at(&nonce, true, LOWER)));
    assert_eq!(counts(&stub).1, asked, "no picture is asked for: the part that the click found the button in is of something else now");
    assert_eq!(told_since(&stub, sent), [picker::SHOT_UNMASK, picker::STOP], "what was hidden is given back, and the page is told to stop pointing");
    assert!(!inline::picking(key), "a click without Shift ends the pick");
    assert_eq!(annotations(cx, &view), [1, 2], "the element stays a chip");
    assert_eq!(pictures_in_words(cx, &view), 1, "with no picture of its own: the one that was kept before is the only one");
    assert_eq!(notes_of(cx, &view).len(), 1, "the Thread says that there is no picture: {:?}", notes_of(cx, &view));
    assert_eq!(words_of(cx, &view), words, "and the words are as they were");
    // A picture that comes anyway is none of a pick that is over.
    hear(cx, handle, &stub, key, Said::Shot(Some(picture(2))));
    assert_eq!(pictures_in_words(cx, &view), 1, "no picture of a page that moved is kept");
    assert_eq!(counts(&stub), (sent + 2, asked), "and nothing more is asked of the page");
}

#[gpui_kit::test]
fn a_refused_picture_with_shift_held_leaves_the_page_pointed_at_and_another_click_goes_through_and_escape_ends_it(cx: &mut TestAppContext) {
    let (_guard, handle, view, stub, _standing, key, id) = card_and_field(cx, "Look.", 5);
    let nonce = clicked(cx, handle, &stub, key, id, true);
    let (sent, asked) = counts(&stub);
    hear(cx, handle, &stub, key, Said::Picked(masked_at(&nonce, true, LOWER)));
    assert_eq!(told_since(&stub, sent), [picker::SHOT_UNMASK], "what was hidden is given back, and the page is not told to stop: Shift is held");
    assert_eq!(counts(&stub).1, asked, "no picture was asked for");
    assert!(inline::picking(key), "the page is still pointed at");
    assert_eq!((annotations(cx, &view), pictures_in_words(cx, &view), notes_of(cx, &view).len()), (vec![1], 0, 1));
    // The click again, on the page as it is now: its own box is the part that is taken, and its picture is kept.
    hear(cx, handle, &stub, key, Said::Picked(click_message(&nonce, true)));
    hear(cx, handle, &stub, key, Said::Picked(masked_at(&nonce, true, CLICKED)));
    assert_eq!(*stub.shots.borrow(), [(key, PART)], "the part that the second click found the button in is asked for, once");
    hear(cx, handle, &stub, key, Said::Shot(Some(picture(1))));
    assert_eq!(pictures_in_words(cx, &view), 1, "and its picture is kept");
    assert_eq!(annotations(cx, &view), [1, 2], "each click is a chip");
    assert_eq!(notes_of(cx, &view).len(), 1, "the Thread said it once");
    assert!(inline::picking(key), "Shift is held: the page is pointed at still");
    let (sent, _) = counts(&stub);
    hear(cx, handle, &stub, key, Said::Picked(end_message(&nonce)));
    assert!(!inline::picking(key), "Escape in the page ends it");
    assert_eq!(told_since(&stub, sent), [picker::STOP], "nothing was hidden by then");
}

#[gpui_kit::test]
fn a_refused_picture_without_shift_ends_the_pick_and_a_new_press_of_the_pill_goes_through(cx: &mut TestAppContext) {
    let (_guard, handle, view, stub, _standing, key, id) = card_and_field(cx, "Look.", 5);
    let nonce = clicked(cx, handle, &stub, key, id, false);
    hear(cx, handle, &stub, key, Said::Picked(masked_at(&nonce, true, LOWER)));
    assert!(!inline::picking(key), "the pick is over");
    assert_eq!((annotations(cx, &view), pictures_in_words(cx, &view), notes_of(cx, &view).len()), (vec![1], 0, 1));
    // The pill is free: a pick that follows is a pick of its own, on its own word.
    a_whole_pick(cx, handle, &stub, key, id, 1);
    assert_eq!(pictures_in_words(cx, &view), 1, "its picture stands in the words");
    assert_eq!(annotations(cx, &view), [1, 2], "and each pick's element is a chip");
    assert_eq!(notes_of(cx, &view).len(), 1, "the Thread said it once");
    assert_eq!(*stub.shots.borrow(), [(key, PART)], "only the second pick asked for a picture");
}

#[gpui_kit::test]
fn a_page_that_says_any_number_of_the_box_or_the_window_is_not_what_the_click_found_gets_no_picture(cx: &mut TestAppContext) {
    let (_guard, handle, view, stub, _standing, key, id) = card_and_field(cx, "Look.", 5);
    let moves = [
        ("left", [13.0, 20.0, 200.0, 40.0, 800.0, 200.0]),
        ("top", [10.0, 23.0, 200.0, 40.0, 800.0, 200.0]),
        ("width", [10.0, 20.0, 203.0, 40.0, 800.0, 200.0]),
        ("height", [10.0, 20.0, 200.0, 36.0, 800.0, 200.0]),
        ("the element is not in the page any more", [0.0, 0.0, 0.0, 0.0, 800.0, 200.0]),
        ("the window is narrower", [10.0, 20.0, 200.0, 40.0, 640.0, 200.0]),
        ("the window is taller", [10.0, 20.0, 200.0, 40.0, 800.0, 300.0]),
    ];
    for (what, place) in moves {
        let nonce = clicked(cx, handle, &stub, key, id, false);
        hear(cx, handle, &stub, key, Said::Picked(masked_at(&nonce, true, place)));
        assert!(stub.shots.borrow().is_empty(), "no picture is asked for: {what}");
        assert!(!inline::picking(key), "the pick is over: {what}");
    }
    assert_eq!(pictures_in_words(cx, &view), 0);
    assert_eq!(annotations(cx, &view).len(), moves.len(), "each click is a chip");
    assert_eq!(notes_of(cx, &view).len(), moves.len(), "and the Thread says so each time");
    // A page that stands still goes through after all of them.
    a_whole_pick(cx, handle, &stub, key, id, 1);
    assert_eq!(pictures_in_words(cx, &view), 1);
}

#[gpui_kit::test]
fn a_page_that_moves_a_little_of_its_own_still_gets_the_picture_of_the_part_that_the_click_found(cx: &mut TestAppContext) {
    let (_guard, handle, view, stub, _standing, key, id) = card_and_field(cx, "Look.", 5);
    let nonce = clicked(cx, handle, &stub, key, id, false);
    // Within a couple of points on each number: what a page that moves of its own does in the moments between a click and a picture.
    hear(cx, handle, &stub, key, Said::Picked(masked_at(&nonce, true, [11.5, 21.5, 201.5, 38.5, 800.0, 200.0])));
    assert_eq!(*stub.shots.borrow(), [(key, PART)], "the part that the click found the button in is asked for, and not the box that the page says now");
    hear(cx, handle, &stub, key, Said::Shot(Some(picture(1))));
    assert_eq!(pictures_in_words(cx, &view), 1);
    assert!(notes_of(cx, &view).is_empty(), "nothing was refused");
}

#[gpui_kit::test]
fn a_page_that_says_the_element_is_where_it_was_gets_its_picture_though_its_height_changed_since_the_click(cx: &mut TestAppContext) {
    let (_guard, handle, view, stub, _standing, key, id) = card_and_field(cx, "Look.", 5);
    let nonce = clicked(cx, handle, &stub, key, id, false);
    // Something under the button grew: the page is taller, and the button is where the click found it. What the page says of the element is what counts, and the height is what is left for a page
    // that cannot say.
    grown(cx, handle, &view, &stub, key, 320.0);
    hear(cx, handle, &stub, key, Said::Picked(masked_at(&nonce, true, CLICKED)));
    assert_eq!(*stub.shots.borrow(), [(key, PART)], "the picture is asked for");
    hear(cx, handle, &stub, key, Said::Shot(Some(picture(1))));
    assert_eq!(pictures_in_words(cx, &view), 1, "and kept: the page is as tall as it was when it was asked");
    assert!(notes_of(cx, &view).is_empty(), "nothing was refused");
}

#[gpui_kit::test]
fn a_page_that_changes_height_after_it_said_where_the_element_is_gets_no_picture_when_it_comes_and_a_click_again_goes_through(cx: &mut TestAppContext) {
    let (_guard, handle, view, stub, _standing, key, id) = card_and_field(cx, "Look.", 5);
    let nonce = clicked(cx, handle, &stub, key, id, true);
    hear(cx, handle, &stub, key, Said::Picked(masked_at(&nonce, true, CLICKED)));
    assert_eq!(stub.shots.borrow().len(), 1, "the picture was asked for");
    let (sent, asked) = counts(&stub);
    // The page is laid out again while the picture is made: the picture may be of the page after, and the part that was asked for is of something else there.
    grown(cx, handle, &view, &stub, key, 320.0);
    hear(cx, handle, &stub, key, Said::Shot(Some(picture(1))));
    assert_eq!(pictures_in_words(cx, &view), 0, "the picture is let go of");
    assert_eq!(told_since(&stub, sent), [picker::SHOT_UNMASK], "what was hidden is given back, and the page is not told to stop: Shift is held");
    assert_eq!((annotations(cx, &view), notes_of(cx, &view).len()), (vec![1], 1), "the chip stays and the Thread says that there is no picture");
    assert!(inline::picking(key), "the page is pointed at still");
    // The page has settled at its new height: the click again is of that page, and its picture is kept.
    hear(cx, handle, &stub, key, Said::Picked(click_message(&nonce, true)));
    hear(cx, handle, &stub, key, Said::Picked(masked_at(&nonce, true, CLICKED)));
    assert_eq!(counts(&stub).1, asked + 1, "the picture is asked for again");
    hear(cx, handle, &stub, key, Said::Shot(Some(picture(2))));
    assert_eq!(pictures_in_words(cx, &view), 1, "and kept");
    assert_eq!(annotations(cx, &view), [1, 2]);
}

#[gpui_kit::test]
fn a_page_that_tells_the_same_height_again_is_not_a_page_that_moved(cx: &mut TestAppContext) {
    let (_guard, handle, view, stub, _standing, key, id) = card_and_field(cx, "Look.", 5);
    let nonce = clicked(cx, handle, &stub, key, id, false);
    // A page that cannot say where the element is is told by its height, and this one is as tall as it was.
    grown(cx, handle, &view, &stub, key, 200.0);
    hear(cx, handle, &stub, key, Said::Picked(masked_message(&nonce, true)));
    assert_eq!(*stub.shots.borrow(), [(key, PART)], "the picture is asked for");
    grown(cx, handle, &view, &stub, key, 200.0);
    hear(cx, handle, &stub, key, Said::Shot(Some(picture(1))));
    assert_eq!(pictures_in_words(cx, &view), 1, "and kept");
    assert!(notes_of(cx, &view).is_empty());
}

#[gpui_kit::test]
fn a_page_that_could_not_measure_the_element_is_told_by_its_height(cx: &mut TestAppContext) {
    let (_guard, handle, view, stub, _standing, key, id) = card_and_field(cx, "Look.", 5);
    let no_place = |nonce: &str| json!({"k": "masked", "nonce": nonce, "ok": true, "box": null}).to_string();
    // As tall as it was: its word is taken as it was before.
    let nonce = clicked(cx, handle, &stub, key, id, false);
    hear(cx, handle, &stub, key, Said::Picked(no_place(&nonce)));
    assert_eq!(*stub.shots.borrow(), [(key, PART)]);
    hear(cx, handle, &stub, key, Said::Shot(Some(picture(1))));
    assert_eq!(pictures_in_words(cx, &view), 1);
    // Taller than it was at the click: there is nothing to say that it did not move under the part, and no picture is asked for.
    let nonce = clicked(cx, handle, &stub, key, id, false);
    grown(cx, handle, &view, &stub, key, 320.0);
    hear(cx, handle, &stub, key, Said::Picked(no_place(&nonce)));
    assert_eq!(stub.shots.borrow().len(), 1, "no second picture was asked for");
    assert_eq!((pictures_in_words(cx, &view), notes_of(cx, &view).len()), (1, 1), "the Thread says that there is no picture for it");
    assert_eq!(annotations(cx, &view), [1, 2]);
}

#[gpui_kit::test]
fn a_card_that_is_pushed_down_by_another_growing_above_it_is_not_a_page_laid_out_again(cx: &mut TestAppContext) {
    let (_guard, handle, view, stub, _standing) = start(cx, 2);
    let boxes = two_frames(cx, handle, &view);
    let mut cards: Vec<(usize, f32)> = named_like(&boxes, "chat-visual-page-").iter().filter_map(|name| Some((name.rsplit('-').next()?.parse().ok()?, boxes[name].1))).collect();
    cards.sort_by(|one, other| one.1.total_cmp(&other.1));
    assert_eq!(cards.len(), 2, "two cards: {:?}", named_like(&boxes, "chat-visual"));
    let ((above, _), (below, was)) = (cards[0], cards[1]);
    let key_of = |id: usize| stub.opened.borrow().iter().copied().find(|key| key.card == id).unwrap_or_else(|| panic!("the view of card {id}"));
    let (key_above, key_below) = (key_of(above), key_of(below));
    cx.update_window(handle, |_, window, cx| say(&view, "Look.", 5..5, window, cx)).unwrap();
    let nonce = clicked(cx, handle, &stub, key_below, below, false);
    // The card above grows, and the card below is pushed down with its page laid out as it was: where the card is in the window is not where the element is in the page.
    grown(cx, handle, &view, &stub, key_above, 320.0);
    let after = frame(cx, handle, &view);
    let page = format!("chat-visual-page-{below}");
    assert!((after[&page].1 - was).abs() > 50.0, "the card was moved: {was} then {:?}", after[&page]);
    assert_eq!((after[&page].2, after[&page].3), (boxes[&page].2, boxes[&page].3), "and its page is as big as it was");
    hear(cx, handle, &stub, key_below, Said::Picked(masked_at(&nonce, true, CLICKED)));
    assert_eq!(*stub.shots.borrow(), [(key_below, PART)], "the picture is asked for");
    hear(cx, handle, &stub, key_below, Said::Shot(Some(picture(1))));
    assert_eq!(pictures_in_words(cx, &view), 1, "and kept");
    assert!(notes_of(cx, &view).is_empty(), "nothing was refused");
}

#[gpui_kit::test]
fn a_word_about_where_the_element_is_that_comes_after_the_pick_ended_changes_nothing(cx: &mut TestAppContext) {
    let (_guard, handle, view, stub, _standing, key, id) = card_and_field(cx, "Look.", 5);
    let nonce = clicked(cx, handle, &stub, key, id, false);
    // A second press of the pill ends the pick while the page is asked about its fields.
    let (before, _) = counts(&stub);
    press(cx, handle, &pill_of(id));
    assert!(!inline::picking(key));
    assert_eq!(told_since(&stub, before), [picker::SHOT_UNMASK, picker::STOP], "what was hidden was given back, and the page was told to stop");
    let (sent, asked) = counts(&stub);
    // What the page says after, that the button moved or that it did not, and the picture, are none of a pick that is over.
    hear(cx, handle, &stub, key, Said::Picked(masked_at(&nonce, true, LOWER)));
    hear(cx, handle, &stub, key, Said::Picked(masked_at(&nonce, true, CLICKED)));
    hear(cx, handle, &stub, key, Said::Shot(Some(picture(1))));
    assert_eq!(counts(&stub), (sent, asked), "nothing is asked of the page or given back for it");
    assert!(notes_of(cx, &view).is_empty(), "and the Thread says nothing: the person ended the pick");
    assert_eq!((pictures_in_words(cx, &view), annotations(cx, &view)), (0, vec![1]), "the chip of what was clicked stays");
}

#[gpui_kit::test]
fn a_second_press_of_the_pill_ends_a_pick_that_a_refusal_left_on(cx: &mut TestAppContext) {
    let (_guard, handle, view, stub, _standing, key, id) = card_and_field(cx, "Look.", 5);
    let nonce = clicked(cx, handle, &stub, key, id, true);
    hear(cx, handle, &stub, key, Said::Picked(masked_at(&nonce, true, LOWER)));
    assert!(inline::picking(key), "Shift was held: the page is pointed at");
    let (sent, asked) = counts(&stub);
    press(cx, handle, &pill_of(id));
    assert!(!inline::picking(key), "a second press ends it");
    assert_eq!(told_since(&stub, sent), [picker::STOP], "the fields were given back at the refusal, so only the pointing is ended");
    hear(cx, handle, &stub, key, Said::Shot(Some(picture(1))));
    assert_eq!(counts(&stub), (sent + 1, asked), "and what comes after asks for nothing");
    assert_eq!((pictures_in_words(cx, &view), annotations(cx, &view), notes_of(cx, &view).len()), (0, vec![1], 1));
}
