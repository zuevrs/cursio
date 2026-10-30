//! His message that is one long link (b452): its box stays inside the pane at every width a pane has, and the link wraps INSIDE the box, between
//! letters where it has no place to break, instead of running out of the box in one line. A word that has no space or hyphen in it is the one thing that a
//! text layout may refuse to break. The width of the box is fixed by the column (the test of its width is in `composer_and_bar.rs`), so what this adds is the
//! height of the words in it: a link that ran out of its box would leave the box ONE line high, and a narrower box must be the taller. The box is not cut
//! (`user_box::user_fold` counts the lines of the words alone, by the most that the widest column holds, so 300 characters are three lines there and the
//! words that a narrow pane wraps into more are shown whole, as the rule says).

use super::*;
use crate::chat::How;

/// An address of exactly `length` characters, made of what a long one is made of (a path, a query, a token): no space and no hyphen to break at.
fn a_link(length: usize) -> String {
    let mut link = String::from("https://example.com/docs/guide?session=");
    let mut n = 0u32;
    while link.len() < length {
        link.push_str(&format!("{:x}", n.wrapping_mul(2_654_435_761)));
        n += 1;
    }
    link.truncate(length);
    link
}

#[gpui_kit::test]
fn his_message_that_is_one_link_of_300_characters_stays_inside_its_box_in_a_pane_of_300_and_410_points(cx: &mut TestAppContext) {
    let link = a_link(300);
    assert_eq!(link.chars().count(), 300);
    assert!(!link.contains(' ') && !link.contains('-'), "a link with no place to break");
    let said = vec![
        Event::User { text: link, queued: false, files: Vec::new() },
        Event::Said { text: "Opened it.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
    ];
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, said);
    let mut heights = Vec::new();
    for width in [300.0f32, 410.0, 520.0] {
        cx.update_window(handle, |_, window, cx| {
            window.resize(gpui_kit::size(px(width), px(700.0)));
            window.bounds_changed(cx);
            let boxes = frames_of(window, cx);
            let (list, card) = (boxes["chat-transcript"], boxes["msg-box-0"]);
            eprintln!("fix149 b452 at {width}: the box {card:?} in the list {list:?}");
            assert!(card.2 <= list.2 + 0.5, "at {width} points the box of the link ({}) is not wider than the pane's list ({}): {card:?} in {list:?}", card.2, list.2);
            assert!(card.0 >= list.0 - 0.5 && card.0 + card.2 <= list.0 + list.2 + 0.5, "at {width} points the box stands inside the list: {card:?} in {list:?}");
            assert!(card.0 + card.2 <= width + 0.5, "and inside the window: {card:?}");
            // A link that ran out of its box in one line would leave the box one line of the prose high, with its padding.
            assert!(card.3 > 2.0 * PROSE_LINE_DRAWN + 2.0 * S2, "at {width} points the link wraps in the box, which is more than a line high: {card:?}");
            heights.push(card.3);
        })
        .unwrap();
    }
    assert!(heights[0] > heights[1] && heights[1] >= heights[2], "the narrower the box, the more lines the link wraps into: {heights:?} at 300, 410 and 520 points");
}
