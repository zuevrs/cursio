//! Lines pasted into the draft, and a draft that comes back. The lines are the bytes that were pasted wherever the caret is (in a block of code, a list item, a quote: nothing is indented
//! or continued for them) and one undo takes a paste back whole; and a draft that was saved and restored has no step of undo that would take its words away. No agent runs.

use super::code_keys::{after, code_window};
use super::format_keys::{undo, words};
use super::*;
use crate::testkit::chords;

/// The keyboard is in the field, `text` is on the clipboard and the system's paste is pressed.
fn paste(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, text: &str) {
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| window.focus(&view.focus, cx));
        cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string(text.to_string()));
        window.press(&chords::secondary("v"), cx);
    })
    .unwrap();
    cx.run_until_parked();
}

#[gpui_kit::test]
fn lines_pasted_where_the_caret_is_are_the_pasted_bytes_in_code_in_a_list_and_in_a_quote_and_one_undo_takes_them_back(cx: &mut TestAppContext) {
    let pasted = "one\n\ttwo   \n  three\n- four\n> five";
    for (draft, anchor) in [("```sh\n    cd src\n```", "cd src"), ("- item", "item"), ("> quoted", "quoted"), ("1. first", "first"), ("plain words", "plain")] {
        let caret = after(draft, anchor);
        let (_guard, handle, view) = code_window(cx, draft, caret..caret);
        paste(cx, handle, &view, pasted);
        assert_eq!(words(&view, cx), format!("{}{pasted}{}", &draft[..caret], &draft[caret..]), "{draft:?}: the lines are the pasted bytes and nothing is begun or indented for them");
        undo(cx, handle);
        assert_eq!(words(&view, cx), draft, "{draft:?}: one undo takes the paste back whole");
    }
}

#[gpui_kit::test]
fn undo_after_a_draft_came_back_has_none_of_its_words_to_take_away(cx: &mut TestAppContext) {
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir("format-paste-restore");
    let text = "**one** two\n> q\n```rs\nfn a() {\n\tb();\n}\n```\n- last";
    let (_guard, handle, view) = code_window(cx, text, text.len()..text.len());
    cx.update(|cx| view.read(cx).draft_save_now(cx));
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.composer.update(cx, |input, cx| input.set_value("", window, cx));
            view.draft_keys.clear();
            view.draft_edited = false;
            view.empty = true;
            view.draft_restore(window, cx);
        });
        let _ = frames_of(window, cx);
    })
    .unwrap();
    assert_eq!(words(&view, cx), text, "the same words come back");
    undo(cx, handle);
    assert_eq!(words(&view, cx), text, "and a key of undo has no step of them to take away");
}
