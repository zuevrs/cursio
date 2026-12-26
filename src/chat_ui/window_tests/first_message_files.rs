//! The files of the first message of a Thread that is to work in a worktree go with the message, and no others: the card of the field takes a drop while the worktree is made, though the field takes
//! no words, and a file that was attached after the press is the person's, as the words they wrote after it are (`first_message_goes_on`, `first_message_field`).

use super::*;

#[gpui_kit::test]
fn a_file_that_was_dropped_on_the_field_after_the_press_stays_on_it_when_the_thread_goes_on(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
    let dir = crate::testkit::scratch::dir("first-message-files");
    let (pressed, late) = (dir.join("pressed.md"), dir.join("late.md"));
    for path in [&pressed, &late] {
        std::fs::write(path, "x").unwrap();
    }
    let named = |path: &std::path::Path| path.to_string_lossy().into_owned();
    // The first message and its file are pressed, and while the worktree is made a second file is dropped on the field.
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.composer.update(cx, |input, cx| input.set_value("fix the build", window, cx));
            view.attach(&[pressed.clone()], cx);
            view.first_pressed = Some("fix the build".to_string());
            view.attach(&[late.clone()], cx);
        })
    })
    .unwrap();
    assert_eq!(cx.update(|cx| view.read(cx).attached()), [named(&pressed), named(&late)]);

    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| view.first_message_goes_on("fix the build".into(), vec![named(&pressed)], None, window, cx))
    })
    .unwrap();

    cx.update(|cx| {
        let view = view.read(cx);
        assert_eq!(view.draft(cx), "", "the words that were pressed are the message and are not left in the field");
        assert_eq!(view.attached(), [named(&late)], "the file that was pressed went with the message; the one that was dropped after is the person's and stays on the field");
        assert_eq!(view.held, [crate::chat_ui::held::Held { owner: view.who_now(cx), words: "fix the build".into(), files: vec![named(&pressed)] }], "and only the pressed file is the message's");
    });
}

#[gpui_kit::test]
fn the_files_of_the_message_that_was_pressed_are_not_left_on_the_field_of_the_thread_that_goes_on(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
    let dir = crate::testkit::scratch::dir("first-message-files-pressed");
    let pressed = dir.join("pressed.md");
    std::fs::write(&pressed, "x").unwrap();
    let named = pressed.to_string_lossy().into_owned();
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.composer.update(cx, |input, cx| input.set_value("fix the build", window, cx));
            view.attach(&[pressed.clone()], cx);
            view.first_pressed = Some("fix the build".to_string());
        })
    })
    .unwrap();

    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.first_message_goes_on("fix the build".into(), vec![named.clone()], Some("and run the tests".to_string()), window, cx))).unwrap();

    cx.update(|cx| {
        let view = view.read(cx);
        assert_eq!(view.draft(cx), "and run the tests", "what was written after the press is kept");
        assert!(view.attached().is_empty(), "the new Thread is not given the file twice: {:?}", view.attached());
    });
}
