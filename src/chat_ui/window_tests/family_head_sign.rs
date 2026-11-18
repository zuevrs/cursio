//! The head of the card of the agents has no sign before its words (his A992, H2 A): a helper is no git branch, and the card is the open state of the tab `Agents N`, which
//! says what it holds. The words begin at the card's padding, where a branch of 12 points and the gap after it stood before them (they move left by 12 points and the
//! gap). A real window of GPUI's test context; the window is told the panes by hand and no agent runs.

use super::composer_and_bar::frames_of;
use super::foot_ask_opens::{asking, listen, say, size_to, working};
use super::*;

const SHORT: [&str; 3] = ["Allow once", "Always allow", "Reject"];

#[gpui_kit::test]
fn the_words_of_the_head_begin_at_the_padding_of_the_card_with_no_sign_before_them(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
    cx.update_window(handle, |_, window, cx| {
        let told = listen(&view, cx);
        size_to(window, cx, 900.0);
        say(&told, vec![working(4, "builder"), asking(5, "reviewer", "Run cargo test?", &SHORT)]);
        view.update(cx, |_, cx| cx.notify());
        // The question of a helper opens the card by itself, so no press is made.
        let boxes = frames_of(window, cx);
        let (pill, words) = (boxes["chat-family-pill"], boxes["chat-family-words"]);
        let padding = crate::design::card::PAD;
        assert!(
            (words.0 - (pill.0 + padding)).abs() <= 0.5,
            "the words of the head begin at the padding of the card, {padding} points in, and no sign stands before them: {words:?} in {pill:?}"
        );
    })
    .unwrap();
}
