//! The first message of a Thread that is to work in a worktree stays in the field while the worktree is made or held, and the field is the person's meanwhile (`isolation`): what was written in it after
//! the press is theirs when the Thread goes on, and the words that were pressed are the message and are not left in the field.

use super::*;

/// The field of the Thread holds `words`.
fn written(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, words: &str) {
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| view.composer.update(cx, |input, cx| input.set_value(words.to_string(), window, cx)));
    })
    .unwrap();
}

#[gpui_kit::test]
fn what_was_written_after_the_press_is_told_and_what_was_pressed_is_not(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
    written(cx, handle, &view, "fix the build");
    cx.update(|cx| assert_eq!(view.read(cx).written_since_press(cx), None, "nothing was pressed, so nothing is told"));
    cx.update(|cx| view.update(cx, |view, _| view.first_pressed = Some("fix the build".to_string())));
    cx.update(|cx| assert_eq!(view.read(cx).written_since_press(cx), None, "the field is as it was when it was pressed"));
    written(cx, handle, &view, "fix the build, and run the tests");
    cx.update(|cx| {
        assert_eq!(view.read(cx).written_since_press(cx).as_deref(), Some("fix the build, and run the tests"), "what the field holds now is theirs");
    });
    written(cx, handle, &view, "  ");
    cx.update(|cx| assert_eq!(view.read(cx).written_since_press(cx), None, "a field with nothing in it has nothing to keep"));
}

#[gpui_kit::test]
fn a_thread_that_goes_on_leaves_its_field_to_what_was_written_after_the_press(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
    // Nothing was written since the press: the words in the field are the message, which is held, and the field is empty.
    written(cx, handle, &view, "fix the build");
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.first_message_goes_on("fix the build".into(), Vec::new(), None, window, cx))).unwrap();
    cx.update(|cx| assert_eq!(view.read(cx).draft(cx), "", "the words that were pressed do not stay in the field"));
    // Words were written after the press: they are in the field of the Thread that goes on.
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| view.first_message_goes_on("fix the build".into(), Vec::new(), Some("and run the tests".to_string()), window, cx))
    })
    .unwrap();
    cx.update(|cx| assert_eq!(view.read(cx).draft(cx), "and run the tests", "what was written after the press is kept"));
}
