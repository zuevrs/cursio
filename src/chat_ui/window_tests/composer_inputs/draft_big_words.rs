//! The words of a field come back whole after a restart, however many the field holds. A field holds up to a megabyte as text where ⇧⌘V asked for the words as they are, and a draft kept
//! sixty-four KiB of them: the rest of what was pasted was gone at the next start, and nothing was said (the limit itself is `scrollsave::DRAFT_MAX_BYTES`). Words as many as a field folds over a
//! chip (`FIELD_FOLD_BYTES`) come back as that chip, and the file under it has all of them.

use super::*;

/// `count` lines of about fifty letters each, the number first so that a cut shows where it fell.
fn lines_of(count: usize) -> String {
    (1..=count).map(|n| format!("{n:05} the quick brown fox jumps over the lazy dog\n")).collect()
}

/// What a Thread that has just been opened has of the draft: the empty field is drawn first, as the first frame of a window is, then the draft is read back and three frames are drawn. The words are in
/// the field, or under the chip that so many words come back as (`fold_big_field`): both are all of them.
fn back_after_a_start(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>) -> String {
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.composer.update(cx, |input, cx| input.set_value("", window, cx));
            view.draft_keys.clear();
            view.draft_edited = false;
            view.empty = true;
        });
        window.render_frame(cx);
    })
    .unwrap();
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| view.draft_restore(window, cx));
        for _ in 0..3 {
            window.render_frame(cx);
        }
    })
    .unwrap();
    cx.update(|cx| {
        let view = view.read(cx);
        let under_chips: String = view.files.iter().map(|file| std::fs::read_to_string(&file.path).unwrap_or_default()).collect();
        format!("{}{under_chips}", view.draft(cx))
    })
}

#[gpui_kit::test]
fn words_pasted_as_they_are_come_back_whole_in_the_draft_of_the_next_start(cx: &mut TestAppContext) {
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir("draft-big-words");
    // 1,600 lines are 80 KB: more than a draft kept, and fewer than a field folds. 6,000 lines are 300 KB: more than a field folds, and not so many that ⇧⌘V keeps them as a file.
    for lines in [1_600, 6_000] {
        let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
        let text = lines_of(lines);
        cx.update_window(handle, |_, window, cx| {
            crate::app::bind_keys(cx);
            view.update(cx, |view, cx| window.focus(&view.focus, cx));
            cx.write_to_clipboard(ClipboardItem::new_string(text.clone()));
            window.press("cmd-shift-v", cx);
        })
        .unwrap();
        cx.run_until_parked();
        let held = cx.update(|cx| view.read(cx).draft(cx));
        assert!(held == text, "{lines} lines: the field holds {} of the {} bytes that were pasted as they are", held.len(), text.len());
        cx.update(|cx| view.read(cx).draft_save_now(cx));
        let back = back_after_a_start(cx, handle, &view);
        assert!(back == text, "{lines} lines: {} of {} bytes came back", back.len(), text.len());
    }
}
