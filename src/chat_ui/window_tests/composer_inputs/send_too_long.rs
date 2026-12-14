//! A message that is more than the program can take as one command (`chat::too_long_to_say`: half of what its decoder holds) is not sent: the words stay in the field to be cut or
//! attached, and the Thread says why, where the program would drop them and tell nobody. ⇧⌘V is how so many words come into the field as words (⌘V keeps them as a file under a chip).

use super::*;

/// `count` lines of fifty bytes each, the number first so that a cut shows where it fell.
fn lines_of(count: usize) -> String {
    (1..=count).map(|n| format!("{n:05} the quick brown fox jumps over the lazy dog\n")).collect()
}

#[gpui_kit::test]
fn words_too_long_for_one_message_are_not_sent_and_stay_in_the_field_with_a_line_that_says_why(cx: &mut TestAppContext) {
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir("send-too-long");
    let (_guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
    // 4,500 lines are 225 KB: words for the field (a megabyte and ten thousand lines are the most), and more than half of the 256 KiB that one command holds.
    let text = lines_of(4_500);
    cx.update_window(handle, |_, window, cx| {
        crate::app::bind_keys(cx);
        view.update(cx, |view, cx| window.focus(&view.focus, cx));
        cx.write_to_clipboard(ClipboardItem::new_string(text.clone()));
        window.press("cmd-shift-v", cx);
    })
    .unwrap();
    cx.run_until_parked();
    assert!(cx.update(|cx| view.read(cx).draft(cx)) == text, "the words are in the field");
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.send(window, cx))).unwrap();
    cx.run_until_parked();
    assert!(cx.update(|cx| view.read(cx).draft(cx)) == text, "what was not sent is still in the field");
    assert!(cx.update(|cx| view.read(cx).files.is_empty()), "and no chip was made of it behind the person's back");
    let said = cx.update(|cx| notes(&terminal, cx));
    assert!(said.iter().any(|note| note == crate::reasons::Reason::NotSentTooLong.at(crate::reasons::Spot::Note)), "the Thread says why nothing went, and what to do: {said:?}");
}
