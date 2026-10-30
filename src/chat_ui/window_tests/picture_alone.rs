//! A message of a picture and no words (b440; T3 Code #26769) in the window: it can be sent from the field, the agent is told of it as no
//! words and a file, and its row is the picture and nothing that the person did not write. What the agent is sent is `acp/tests/picture_alone.rs`,
//! and so is what a session that is gone back to tells of such a message: the same event, which is why its row is drawn here from one.

use super::*;

/// The window drawn until it settles at 860 points, and the boxes of what is named in it.
fn drawn(window: &mut Window, cx: &mut App) -> std::collections::BTreeMap<String, (f32, f32, f32, f32)> {
    window.resize(gpui_kit::size(px(860.0), px(700.0)));
    window.bounds_changed(cx);
    for _ in 0..3 {
        window.render_frame(cx);
    }
    crate::probe::forget();
    window.render_frame(cx);
    boxes_drawn()
}

#[gpui_kit::test]
fn a_picture_alone_is_sent_from_the_field_as_no_words_and_a_file(cx: &mut TestAppContext) {
    let shot = a_file("picture-alone-sent.png");
    let path = shot.to_str().unwrap().to_string();
    let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
    forget_told();
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.attach(std::slice::from_ref(&shot), cx);
            assert_eq!(view.draft(cx), "", "no words are written");
            view.send(window, cx);
            assert_eq!((view.draft(cx).as_str(), view.attached()), ("", Vec::<String>::new()), "what was sent has left the field");
        });
    })
    .unwrap();
    let told = said_so();
    assert!(matches!(told.as_slice(), [chat::Input::Say { text, files }] if text.is_empty() && files == &vec![path.clone()]), "{told:?}");
}

#[gpui_kit::test]
fn the_row_of_a_picture_alone_is_the_picture_and_has_no_card_of_words(cx: &mut TestAppContext) {
    let shot = a_file("picture-alone-row.png");
    let said = vec![Event::User { text: String::new(), queued: false, files: vec![shot.to_str().unwrap().to_string()] }];
    let (_guard, handle, _terminal, view) = chat_window(cx, true, said);
    cx.update_window(handle, |_, window, cx| {
        let boxes = drawn(window, cx);
        let thumbs = boxes.get("user-file-row-0").copied().unwrap_or_else(|| panic!("the row of the pictures is drawn: {boxes:?}"));
        let picture = boxes.get("user-file-0").copied().unwrap_or_else(|| panic!("the picture is drawn: {boxes:?}"));
        // One small square, in a row that is as high as it is: nothing is drawn under it or beside it that has words in it.
        assert!(picture.2 <= 41.0 && picture.3 <= 41.0, "the picture is a thumbnail: {picture:?}");
        assert!(thumbs.3 <= picture.3 + 1.0, "the row holds the picture and no card of words: {thumbs:?} and {picture:?}");
        let words = boxes.keys().filter(|name| name.starts_with("msg-fold-") || name.starts_with("chat-said-")).collect::<Vec<_>>();
        assert!(words.is_empty(), "nothing says a word for the person or for the agent: {words:?}");
        let text = view.read_with(cx, |view, cx| view.terminal.read(cx).chat().map(|log| log.items.len()));
        assert_eq!(text, Some(1), "the conversation holds the one message and no row of words that was made for it");
    })
    .unwrap();
}
