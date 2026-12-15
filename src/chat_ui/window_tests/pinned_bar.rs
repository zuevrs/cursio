//! The bar that pins the message being answered to the top of the conversation (`cursor::pinned_card`): what scrolls under it is covered up to the
//! top of the list, and not only under the card (T2-8: half a line of the answer showed in the eight points of air over the card). The
//! test platform draws no picture, so what a person sees there is read from the boxes: the ground the card stands on, drawn over the list
//! (it is a later child of it than the rows) from its top to the foot of the card; the pictures of the scenes say the rest.

use super::*;
use crate::probe;

/// A conversation of long answers, so that at most places the list is scrolled somewhere in the middle of an answer.
fn long_answers(turns: usize) -> Vec<Event> {
    let mut said = Vec::new();
    for turn in 0..turns {
        said.push(Event::User { text: format!("Prompt number {turn}: please do the thing"), queued: false, files: Vec::new() });
        said.push(Event::Said { text: format!("Answer {turn}\n\n{}", "A line of the answer, which goes on a little.\n\n".repeat(24)), fresh: true });
        said.push(Event::Done { how: How::Fine, words: "done".into(), secs: 1 });
    }
    said
}

/// Frames until the list has settled, then the boxes of the last one.
fn frames(window: &mut Window, cx: &mut App) -> std::collections::BTreeMap<String, (f32, f32, f32, f32)> {
    for _ in 0..3 {
        window.render_frame(cx);
    }
    probe::forget();
    window.render_frame(cx);
    boxes_drawn()
}

#[gpui_kit::test]
fn the_ground_of_the_pinned_bar_covers_the_list_from_its_top_to_the_foot_of_the_card_at_every_place_it_is_scrolled_to(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, long_answers(5));
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(520.0)));
        window.bounds_changed(cx);
        let rows = view.read(cx).list.read(cx).item_count();
        let (mut pinned, mut pushed) = (0, 0);
        for row in 0..rows {
            view.update(cx, |view, cx| view.list.update(cx, |list, cx| list.scroll_to_item(row, cx)));
            let boxes = frames(window, cx);
            let Some(card) = boxes.get("chat-sticky-prompt").copied() else { continue };
            pinned += 1;
            let (list, stand) = (boxes["chat-transcript"], boxes["chat-sticky-ground"]);
            // What the card stands on starts at the top of the list and goes to the foot of the card, as wide as the card: nothing of the
            // list that scrolls under the card, or in the air over it, is left uncovered.
            assert!((stand.1 - list.1).abs() < 0.5, "row {row}: the ground starts where the list does: {stand:?} {list:?}");
            assert!(stand.1 + stand.3 >= card.1 + card.3 - 0.5, "row {row}: and reaches the foot of the card: {stand:?} {card:?}");
            assert!(stand.0 <= card.0 + 0.5 && stand.0 + stand.2 >= card.0 + card.2 - 0.5, "row {row}: and is as wide as the card: {stand:?} {card:?}");
            // The card keeps eight points of air from the top of the list, and that air is on the ground too. Mended to the new fact: the next message pushes the card up as it comes
            // (`stand::pin_of`), and a card that is up from its air has a message under its foot, the one that pushes it.
            if card.1 - list.1 >= 6.0 {
                assert!(card.1 - list.1 <= 10.0, "row {row}: the card has its air over it: {card:?} {list:?}");
            } else {
                pushed += 1;
                let foot = card.1 + card.3;
                assert!(
                    boxes.iter().any(|(name, at)| name.starts_with("msg-box-") && at.1 >= foot - 0.5 && at.1 <= list.1 + list.3),
                    "row {row}: a card that is up from its air is pushed by the message that comes up under its foot: {card:?} {list:?}"
                );
            }
        }
        assert!(pinned >= 8, "the bar was pinned at {pinned} of {rows} places: the test looked at too few");
        assert!(pushed >= 1, "no card was pushed up by the message after it, at any of {rows} places: the test looked at too few");
    })
    .unwrap();
}
