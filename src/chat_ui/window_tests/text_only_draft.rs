//! The window's side of a picture that a model refused because it reads text only (b797; C73: real omp, a picture, the provider's raw 400). What the
//! engine tells, and when, is `acp/tests/text_only_model.rs`: the plain line of the footer, and the words and the file given back as a Stop gives
//! back what waited. Here the words are in the field and the picture is on it again, to be sent once more, the footer says the line whole with the
//! way to try again, and the window has not refused the picture as it came back: it was not told that the agent takes none, for the agent does.

use super::*;

const LINE: &str = "The model omp is using reads text only, so the picture did not go";

#[gpui_kit::test]
fn a_refused_picture_comes_back_to_the_field_with_its_words_and_the_footer_says_the_model_reads_text_only(cx: &mut TestAppContext) {
    let shot = a_file("square.png").to_string_lossy().into_owned();
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![Event::User { text: "what is in it".into(), queued: false, files: vec![shot.clone()] }]);
    cx.update_window(handle, |_, _window, cx| {
        terminal.update(cx, |terminal, cx| {
            terminal.hears(
                &[
                    Event::Done { how: How::Failed, words: format!("it failed: {LINE}"), secs: 2 },
                    Event::QueueDropped { part: None, texts: vec!["what is in it".into()], files: vec![vec![shot.clone()]] },
                ],
                cx,
            );
            cx.notify();
        });
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, _window, cx| {
        view.read_with(cx, |view, cx| {
            assert_eq!(view.draft(cx), "what is in it", "the words are in the field to be sent again");
            assert_eq!(view.attached(), std::slice::from_ref(&shot), "the picture is on the field again");
            assert_eq!(view.errors_describe(cx), [format!("error 1: {LINE} | Try again")], "the footer says the line whole, with no `more` behind it");
            let lines = view.terminal.read(cx).chat().expect("a conversation").describe();
            assert!(!lines.iter().any(|line| line.starts_with("note")), "the window did not refuse its own picture as it came back: {lines:?}");
        });
    })
    .unwrap();
}

#[gpui_kit::test]
fn what_was_typed_while_the_turn_failed_stays_and_the_words_that_came_back_follow_it(cx: &mut TestAppContext) {
    let shot = a_file("square.png").to_string_lossy().into_owned();
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![Event::User { text: "what is in it".into(), queued: false, files: vec![shot.clone()] }]);
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.composer.update(cx, |input, cx| input.set_value("and the colours", window, cx));
            view.empty = false;
        });
        terminal.update(cx, |terminal, cx| {
            terminal.hears(
                &[
                    Event::Done { how: How::Failed, words: format!("it failed: {LINE}"), secs: 2 },
                    Event::QueueDropped { part: None, texts: vec!["what is in it".into()], files: vec![vec![shot.clone()]] },
                ],
                cx,
            );
            cx.notify();
        });
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, _window, cx| {
        view.read_with(cx, |view, cx| {
            assert_eq!(view.draft(cx), "and the colours\n\nwhat is in it", "what was typed stays, and what came back follows it");
            assert_eq!(view.attached(), std::slice::from_ref(&shot));
        });
    })
    .unwrap();
}
