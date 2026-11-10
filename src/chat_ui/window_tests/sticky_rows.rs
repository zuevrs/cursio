//! The card that sticks to the top of the Thread is no row of the list (`cursor::sticky_card`): the record of the rows that were drawn (`Spans::note_part`) has no
//! row for it, a selection that is dragged up under it is the answer's words that it passed, and the find counts the words of the message once.

use super::follow_and_line::{drawn, pass};
use super::prompt_walk::{long_turns, messages};
use super::*;

#[gpui_kit::test]
fn the_card_that_sticks_is_no_row_for_the_rows_a_selection_dragged_under_it_nor_the_find(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, long_turns(8));
    let boxes = drawn(cx, handle, &view);
    let ours = messages(cx, &view);
    let card = boxes.get("chat-sticky-prompt").copied().expect("the last message sticks over its answer");
    let (answer, items) = cx.update(|cx| {
        let log = view.read(cx).terminal.read(cx).chat().expect("a Thread");
        ((ours[7]..log.items.len()).find(|&ix| matches!(log.items[ix], Item::Said(..))).expect("the last message has its answer"), log.items.len())
    });

    // The rows that were drawn are items of the Thread, in order, each once: the card is not among them.
    let rows = cx.update(|cx| view.read(cx).spans.borrow().rows().to_vec());
    assert!(!rows.is_empty() && rows.windows(2).all(|pair| pair[0].0 < pair[1].0), "each item has one record, in order: {rows:?}");
    assert!(rows.iter().all(|row| row.0 < items), "and every record is an item of the Thread: {rows:?} of {items}");

    // A selection dragged from the last line in sight up to the middle of the card: the words of the answer between them are selected, and the card's own words are
    // not among them. The list stays at its end and the card stays up.
    // The answer is cut into a row for each block, and only the first of them has a name, which is out of sight: its last line is found in the record of the rows.
    let (_, _, bottom) = rows.iter().copied().find(|row| row.0 == answer).expect("the answer is drawn");
    let from = bottom - 12.0;
    cx.update_window(handle, |_, window, cx| {
        window.drag(gpui_kit::point(px(120.0), px(from)), gpui_kit::point(px(card.0 + card.2 / 2.0), px(card.1 + card.3 / 2.0)), cx);
        assert!(gpui_kit::base::TextSelection::has_selection(window, cx), "the words of the answer are selected on the way up");
    })
    .unwrap();
    pass(70);
    let after = drawn(cx, handle, &view);
    let text = cx.update(|cx| view.read(cx).picked.as_ref().map(|picked| picked.text.clone()).unwrap_or_default());
    assert!(text.contains("A line of the answer"), "the bar holds the answer's words: {text:?}");
    assert!(!text.contains("message 7"), "and not the card's: {text:?}");
    assert!(after.contains_key("chat-sticky-prompt"), "the card is still up");
    assert!(cx.update(|cx| view.read(cx).list.read(cx).is_following_tail()), "and the list is still at its end");

    // The find: the words of the message are in ONE place, the message, and not a second time in the card. It asks for no scroll, as the keys here would not, so
    // that the card stays where it is.
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.open_find(window, cx);
            view.find_update(false, cx, |find, items| find.ask(items, "message 7"));
        })
    })
    .unwrap();
    assert_eq!(cx.update(|cx| view.read(cx).find.count()), 1, "the card's words are not a match of their own");
    assert_eq!(cx.update(|cx| view.read(cx).find.item()), Some(ours[7]), "and the match is the message");
}
