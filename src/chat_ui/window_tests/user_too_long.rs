//! A message of his of more than `user_box::TOO_LONG` characters is not laid out (b3260; Cursor's `tooLong`): its card is one line that says `Message is too long to display` and holds none of
//! the words, it has no cut and no `Show more`, a press on it opens no box that edits it (the box would lay the words out), and its corner, whose Copy has all of the words, is there as it is
//! on every message. A message of a few words beside it is as it was. No agent runs: the Thread is told by hand.

use super::edit_and_revert::{click_named, the_edit_of};
use super::message_time::{at, boxes, size_to};
use super::*;
use crate::chat::{Event, How};
use crate::chat_ui::user_box;

/// One turn of a Thread: what he said, a short answer and the end of the turn.
fn turn(text: String) -> Vec<Event> {
    vec![
        Event::User { text, queued: false, files: Vec::new() },
        Event::Said { text: "Done.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
    ]
}

#[gpui_kit::test]
fn a_message_of_more_than_a_hundred_thousand_characters_is_one_line_that_says_so_and_a_press_on_it_opens_no_box(cx: &mut TestAppContext) {
    let mut said = turn("fix the build".into());
    said.extend(turn("word ".repeat(user_box::TOO_LONG / 5 + 1)));
    let (_guard, handle, _terminal, view) = chat_window(cx, true, said);
    size_to(cx, handle, 860.0, 760.0);
    let found = boxes(cx, handle);
    // The long one (item 3) says it, and the short one (item 0) says nothing of the kind.
    assert!(found.contains_key("msg-toolong-3"), "the long message says that it is too long: {:?}", found.keys().filter(|name| name.starts_with("msg-")).collect::<Vec<_>>());
    assert!(!found.contains_key("msg-toolong-0"), "a message of a few words does not");
    let (card, notice) = (at(&found, "msg-box-3"), at(&found, "msg-toolong-3"));
    assert!(notice.0 >= card.0 - 0.5 && notice.0 + notice.2 <= card.0 + card.2 + 0.5 && notice.1 >= card.1 - 0.5 && notice.1 + notice.3 <= card.1 + card.3 + 0.5, "the notice is in its card: {notice:?} in {card:?}");
    // It is one line, as a message of a few words is: no words of his were set, and the box is not the three and a half lines that a cut one is.
    let short = at(&found, "msg-box-0");
    assert!((card.3 - short.3).abs() < 2.0, "the card is as high as a card of one line: {card:?} for {short:?}");
    assert!(!found.contains_key("msg-fold-3") && !found.contains_key("msg-more-3"), "nothing to cut or to open: {:?}", found.keys().filter(|name| name.starts_with("msg-")).collect::<Vec<_>>());
    // Copy is in its corner, as on every message.
    assert!(found.contains_key("msg-copy-3"), "the corner has Copy: {:?}", found.keys().filter(|name| name.starts_with("msg-")).collect::<Vec<_>>());

    // A press on it edits nothing; the same press on the short message opens the box that edits it.
    cx.update_window(handle, |_, window, cx| click_named(window, cx, "msg-box-3")).unwrap();
    assert_eq!(cx.update(|cx| the_edit_of(&view, cx)), None, "a press on a message that is not laid out opens no box");
    cx.update_window(handle, |_, window, cx| click_named(window, cx, "msg-box-0")).unwrap();
    assert_eq!(cx.update(|cx| the_edit_of(&view, cx)).map(|edit| edit.0), Some(0), "a press on a short one still does");
}
