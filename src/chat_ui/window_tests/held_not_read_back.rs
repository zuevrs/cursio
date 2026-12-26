//! What waits for the agent stands in the strip over the field and is saved with the draft (`with_held`), so that a window that is gone before the agent is up finds it in the
//! field again. The view that holds it does not read that draft back into its own field: a key that comes up while the words wait (the session's, given to the pane late) read the
//! saved words into the empty field, and when they were told they stood in it still, as if they had not been sent. Words that wait for the options of a fork or of a Thread that came
//! back from the agent's own screen (`Terminal::picks_wait`) wait long enough for a key to come up in between.

use super::*;
use crate::scrollsave;

#[gpui_kit::test]
fn a_draft_saved_with_the_words_that_wait_is_not_read_back_into_the_field_of_the_view_that_holds_them(cx: &mut TestAppContext) {
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir("held-not-read-back");
    let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        view.update(cx, |view, cx| {
            // The words are said and wait; the field is emptied and the draft is saved with them.
            view.hold("what waits".to_string(), Vec::new(), cx);
            view.clear_field(window, cx);
            // A key that this view has not looked for a draft under comes up, and the look at the drafts is made.
            view.draft_keys.clear();
            view.draft_restore(window, cx);
            assert_eq!(view.draft(cx), "", "the words wait in the strip: they are not in the field as well");
            assert_eq!(view.held_words(), ["what waits"], "and they still wait");
        });
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_draft_is_read_back_again_once_nothing_waits_and_the_field_is_empty(cx: &mut TestAppContext) {
    let drafts = crate::testkit::scrollsave::use_test_draft_dir("held-read-back-after");
    let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
    let keys = cx.update(|cx| view.read(cx).current_draft_keys(cx));
    scrollsave::write_chat_draft_in(drafts.path(), &keys, &scrollsave::ChatDraft { text: "what was typed before".into(), ..Default::default() }).unwrap();
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.hold("what waits".to_string(), Vec::new(), cx);
            view.draft_keys.clear();
            view.draft_edited = false;
            view.empty = true;
            view.draft_restore(window, cx);
            assert_eq!(view.draft(cx), "", "nothing is read while words wait");
            // The words went: the look at the drafts is made again and finds what a window before this one left.
            view.give_up_held();
            view.draft_restore(window, cx);
            assert_eq!(view.draft(cx), "what was typed before", "the saved draft comes back to the field as it did");
        });
    })
    .unwrap();
}
