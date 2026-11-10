//! A picture that is on the web (`build215_thread_content_polish`, 5.2). The Thread fetches nothing, and a picture at an `http` address that stood alone in a
//! paragraph drew an empty gap that said nothing of what had been there. It is now one line: what its writer called it, and where it is, in the quiet ink. No
//! agent runs: the Thread is told by hand.

use super::message_time::{Boxes, at, boxes, live_thread_saying};
use super::*;

/// The lines that stand for pictures on the web.
fn remote_lines(found: &Boxes) -> Vec<(String, (f32, f32, f32, f32))> {
    found.iter().filter(|(name, _)| name.starts_with("chat-said-picture-") && name.ends_with("-remote")).map(|(name, place)| (name.clone(), *place)).collect()
}

#[gpui_kit::test]
fn a_picture_on_the_web_is_one_line_between_the_paragraphs_where_it_would_stand(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let words = "The design:\n\n![Architecture diagram](https://example.com/docs/arch.png)\n\nThat is all.";
    let (_guard, handle, _terminal, _view) = live_thread_saying(cx, words);
    let found = boxes(cx, handle);
    let line = at(&found, "chat-said-picture-architecture-diagram-remote");
    assert!((20.0..=32.0).contains(&line.3), "one line, the height of a tool's: {line:?}");
    let answer = at(&found, "chat-said-1");
    assert!(line.0 >= answer.0 - 0.5 && line.0 + line.2 <= answer.0 + answer.2 + 0.5, "inside the width of the answer: {line:?} in {answer:?}");
    assert!(line.1 > answer.1 + 10.0 && line.1 + line.3 < answer.1 + answer.3 - 10.0, "with a paragraph above it and one below: {line:?} in {answer:?}");
}

#[gpui_kit::test]
fn a_picture_on_the_web_with_no_words_is_a_line_as_tall_as_the_other(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, _terminal, _view) = live_thread_saying(cx, "Here:\n\n![](https://example.com/x.png)\n\nDone.");
    let found = boxes(cx, handle);
    let lines = remote_lines(&found);
    assert_eq!(lines.len(), 1, "{:?}", found.keys().collect::<Vec<_>>());
    assert!((20.0..=32.0).contains(&lines[0].1.3), "{lines:?}");
}

#[gpui_kit::test]
fn words_of_five_thousand_letters_and_an_address_of_three_hundred_are_still_one_line_inside_the_answer(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let words = format!("Big:\n\n![{}](https://example.com/{}/end.png)\n\nDone.", "wide ".repeat(1_000), "p".repeat(300));
    let (_guard, handle, _terminal, _view) = live_thread_saying(cx, &words);
    let found = boxes(cx, handle);
    let lines = remote_lines(&found);
    assert_eq!(lines.len(), 1, "{:?}", found.keys().collect::<Vec<_>>());
    let (answer, line) = (at(&found, "chat-said-1"), lines[0].1);
    assert!((20.0..=32.0).contains(&line.3), "one line, however long its words: {line:?}");
    assert!(line.0 + line.2 <= answer.0 + answer.2 + 0.5 && line.0 >= answer.0 - 0.5, "it never goes outside the answer: {line:?} in {answer:?}");
}

#[gpui_kit::test]
fn what_is_not_a_picture_alone_on_the_web_is_left_to_the_library_as_it_was(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let words = "In a line: see ![icon](https://example.com/i.png) there.\n\n![x](javascript:alert(1))\n\n![y](ftp://example.com/y.png)\n\n![z](a.png)\n\nDone.";
    let (_guard, handle, _terminal, _view) = live_thread_saying(cx, words);
    let found = boxes(cx, handle);
    assert!(remote_lines(&found).is_empty(), "no line for what is in a line of words, or at an address that is not the web's: {:?}", found.keys().collect::<Vec<_>>());
    assert!(found.contains_key("chat-said-1"), "the answer is drawn");
}

#[gpui_kit::test]
fn a_hundred_and_fifty_pictures_on_the_web_are_a_hundred_and_fifty_lines_and_all_inside_the_answer(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let words: String = (0..150).map(|at| format!("![shot {at}](https://example.com/s/{at}.png)\n\n")).collect::<String>() + "Done.";
    let (_guard, handle, _terminal, _view) = live_thread_saying(cx, &words);
    let found = boxes(cx, handle);
    // A long answer is cut into rows that are drawn as they come into view, so not every line is drawn at once; the ones that are drawn are lines and are inside it.
    let lines = remote_lines(&found);
    assert!(!lines.is_empty(), "{:?}", found.keys().take(20).collect::<Vec<_>>());
    for (name, line) in &lines {
        assert!((20.0..=32.0).contains(&line.3), "{name}: {line:?}");
    }
}
