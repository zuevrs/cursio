//! The words of a field come back whole after a restart, however many the field holds. A field holds up to a megabyte as text where ⇧⌘V asked for the words as they are, and a draft kept
//! sixty-four KiB of them: the rest of what was pasted was gone at the next start, and nothing was said (the limit itself is `scrollsave::DRAFT_MAX_BYTES`).

use super::*;

/// `count` lines of about fifty letters each, the number first so that a cut shows where it fell.
fn lines_of(count: usize) -> String {
    (1..=count).map(|n| format!("{n:05} the quick brown fox jumps over the lazy dog\n")).collect()
}

#[gpui_kit::test]
fn words_pasted_as_they_are_come_back_whole_in_the_draft_of_the_next_start(cx: &mut TestAppContext) {
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir("draft-big-words");
    let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
    let text = lines_of(6_000);
    cx.update_window(handle, |_, window, cx| {
        crate::app::bind_keys(cx);
        view.update(cx, |view, cx| window.focus(&view.focus, cx));
        cx.write_to_clipboard(ClipboardItem::new_string(text.clone()));
        window.press("cmd-shift-v", cx);
    })
    .unwrap();
    cx.run_until_parked();
    let held = cx.update(|cx| view.read(cx).draft(cx));
    assert!(held == text, "the field holds {} of the {} bytes that were pasted as they are", held.len(), text.len());
    cx.update(|cx| view.read(cx).draft_save_now(cx));
    // The next start: a field with nothing in it reads what was kept.
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.composer.update(cx, |input, cx| input.set_value("", window, cx));
            view.draft_keys.clear();
            view.draft_edited = false;
            view.empty = true;
            view.draft_restore(window, cx);
        })
    })
    .unwrap();
    let back = cx.update(|cx| view.read(cx).draft(cx));
    assert!(back == text, "{} of {} bytes came back", back.len(), text.len());
}
