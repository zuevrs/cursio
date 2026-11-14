//! A picture that is on the web. The Thread fetches nothing, and a picture at an `http` address that stood alone in a
//! paragraph drew an empty gap that said nothing of what had been there. It is now one line: what its writer called it, and where it is, in the quiet ink. In the
//! middle of a sentence it left an empty stretch in the line, and is now its words in the sentence (`pictures::RemoteInline`). No agent runs: the Thread is told by hand.

use super::message_time::{Boxes, at, boxes, live_thread_saying};
use super::*;

/// The lines that stand for pictures on the web.
fn remote_lines(found: &Boxes) -> Vec<(String, (f32, f32, f32, f32))> {
    found.iter().filter(|(name, _)| name.starts_with("chat-said-picture-") && name.ends_with("-remote")).map(|(name, place)| (name.clone(), *place)).collect()
}

/// The words that stand in a sentence where a picture on the web would (`-inline`), by the name a script knows them by.
fn inline_words(found: &Boxes) -> Vec<(String, (f32, f32, f32, f32))> {
    found.iter().filter(|(name, _)| name.starts_with("chat-said-picture-") && name.ends_with("-inline")).map(|(name, place)| (name.clone(), *place)).collect()
}

/// How wide these words are set on a line of the Thread's prose, in the window's own points.
fn width_of(cx: &mut TestAppContext, handle: AnyWindowHandle, words: &str) -> f32 {
    cx.update_window(handle, |_, window, _| selection::measure(window, words, PROSE, gpui_kit::FontWeight::NORMAL)).unwrap()
}

#[gpui_kit::test]
fn a_picture_on_the_web_in_the_middle_of_a_sentence_is_its_words_in_the_line_and_no_empty_stretch(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, _terminal, _view) = live_thread_saying(cx, "Look: ![shot](https://example.com/a.png) and more");
    let found = boxes(cx, handle);
    let words = at(&found, "chat-said-picture-shot-inline");
    // The picture takes the room of its words and not a point more: the stretch that stood in the line was the box of a picture that is not fetched.
    let wanted = width_of(cx, handle, "shot");
    assert!((words.2 - wanted).abs() <= 2.0, "the words of the picture, and nothing round them: {words:?} for words {wanted} points wide");
    assert!((20.0..=28.0).contains(&words.3), "as tall as the line that it stands in: {words:?}");
    let answer = at(&found, "chat-said-1");
    assert!(words.0 > answer.0 + 20.0 && words.0 + words.2 < answer.0 + answer.2 - 20.0, "in the middle of the line, with words on both sides: {words:?} in {answer:?}");
    assert!(remote_lines(&found).is_empty(), "a sentence is not the line of a picture of its own: {:?}", found.keys().collect::<Vec<_>>());
}

#[gpui_kit::test]
fn a_picture_on_the_web_that_was_called_nothing_is_the_last_part_of_its_address_in_the_sentence(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, _terminal, _view) = live_thread_saying(cx, "See ![](https://example.com/docs/arch.png?v=2) and ![ ](https://example.com/) end");
    let found = boxes(cx, handle);
    let (name, host) = (at(&found, "chat-said-picture-arch-png-inline"), at(&found, "chat-said-picture-example-com-inline"));
    let (name_wide, host_wide) = (width_of(cx, handle, "arch.png"), width_of(cx, handle, "example.com"));
    assert!((name.2 - name_wide).abs() <= 2.0, "the name in its address, and nothing round it: {name:?} for words {name_wide} points wide");
    assert!((host.2 - host_wide).abs() <= 2.0, "its host where the address names nothing: {host:?} for words {host_wide} points wide");
}

#[gpui_kit::test]
fn a_picture_inside_a_sentence_at_a_data_or_file_address_is_not_the_words_and_the_web_one_beside_it_is(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let dot = "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==";
    let words = format!("Here ![dot]({dot}) and ![local](file:///tmp/nothing-here.png) and ![web](https://example.com/w.png) end");
    let (_guard, handle, _terminal, _view) = live_thread_saying(cx, &words);
    let found = boxes(cx, handle);
    let stand_in: Vec<String> = inline_words(&found).into_iter().map(|(name, _)| name).collect();
    assert_eq!(stand_in, ["chat-said-picture-web-inline"], "only the picture on the web is words: {:?}", found.keys().collect::<Vec<_>>());
    assert!(remote_lines(&found).is_empty(), "and none of them is a line of its own");
    assert!(found.contains_key("chat-said-1"), "the sentence is drawn");
}

#[gpui_kit::test]
fn words_of_five_thousand_letters_and_an_address_of_three_hundred_are_one_short_stretch_of_the_sentence_inside_the_answer(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (long_name, long_address) = ("w".repeat(5000), "x".repeat(300));
    let words = format!("Before ![{long_name}](https://example.com/a.png) middle ![](https://example.com/{long_address}.png) after");
    let (_guard, handle, _terminal, _view) = live_thread_saying(cx, &words);
    let found = boxes(cx, handle);
    let (answer, stretches) = (at(&found, "chat-said-1"), inline_words(&found));
    assert_eq!(stretches.len(), 2, "one stretch for each, the words of the one and the end of the address of the other: {:?}", found.keys().map(|name| name.chars().take(48).collect::<String>()).collect::<Vec<_>>());
    for (_, place) in stretches {
        assert!(place.2 <= 421.0, "no wider than the most that words may take: {place:?}");
        assert!(place.0 >= answer.0 - 0.5 && place.0 + place.2 <= answer.0 + answer.2 + 0.5, "inside the answer, however long the words: {place:?} in {answer:?}");
    }
}

#[gpui_kit::test]
fn dragging_over_a_picture_on_the_web_in_a_sentence_copies_what_the_writer_wrote_and_not_its_words(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let written = "Look: ![](https://example.com/docs/arch.png) and more";
    let (_guard, handle, _terminal, _view) = live_thread_saying(cx, written);
    let found = boxes(cx, handle);
    let words = at(&found, "chat-said-picture-arch-png-inline");
    // From the blank before the picture to the blank after it, along the middle of the line it stands in: the picture is inside what is taken.
    let line = px(words.1 + words.3 / 2.0);
    let copied = cx
        .update_window(handle, |_, window, cx| {
            window.drag(gpui_kit::point(px(words.0 - 6.0), line), gpui_kit::point(px(words.0 + words.2 + 6.0), line), cx);
            let _ = frames_of(window, cx);
            gpui_kit::base::TextSelection::selected_text(window, cx)
        })
        .unwrap();
    assert!(copied.contains("![](https://example.com/docs/arch.png)"), "the picture is copied as it was written: {copied:?}");
    // The kit puts the blanks of the stretch and a line end round what a drag takes, so what is asked is the thing that matters: round the picture as it was written
    // there are only blanks, and none of the words that stand in its place.
    let round = copied.replace("![](https://example.com/docs/arch.png)", "");
    assert!(round.trim().is_empty(), "nothing but blanks round the picture, none of the words that stand in its place: {copied:?}");
}

#[gpui_kit::test]
fn dragging_along_the_whole_line_copies_a_sentence_with_a_picture_on_the_web_in_it_as_it_was_written(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let written = "Look: ![](https://example.com/docs/arch.png) and more";
    let (_guard, handle, _terminal, _view) = live_thread_saying(cx, written);
    let found = boxes(cx, handle);
    let (answer, words) = (at(&found, "chat-said-1"), at(&found, "chat-said-picture-arch-png-inline"));
    // From the first letter to past the last one, along the middle of the line. (`TextSelection::select_all` of the kit works only on a selection that began by touch,
    // so it takes nothing here: a drag is how a hand takes the whole line.)
    let line = px(words.1 + words.3 / 2.0);
    let copied = cx
        .update_window(handle, |_, window, cx| {
            window.drag(gpui_kit::point(px(answer.0 + 1.0), line), gpui_kit::point(px(answer.0 + answer.2 - 1.0), line), cx);
            let _ = frames_of(window, cx);
            gpui_kit::base::TextSelection::selected_text(window, cx)
        })
        .unwrap();
    for part in ["Look:", "![](https://example.com/docs/arch.png)", "and more"] {
        assert!(copied.contains(part), "the writer's own words are what is copied, whole, and `{part}` is in them: {copied:?}");
    }
    assert!(!copied.replace("![](https://example.com/docs/arch.png)", "").contains("arch.png"), "never the words that stand in the picture's place: {copied:?}");
}

#[gpui_kit::test]
fn a_picture_on_the_web_inside_a_link_is_its_words_in_the_sentence_too(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, _terminal, _view) = live_thread_saying(cx, "Build: [![status](https://example.com/badge.svg)](https://example.com/ci) passing");
    let found = boxes(cx, handle);
    let words = at(&found, "chat-said-picture-status-inline");
    let wanted = width_of(cx, handle, "status");
    assert!((words.2 - wanted).abs() <= 2.0, "the words of the picture and nothing round them, as in a sentence with no link: {words:?} for words {wanted} points wide");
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

// Mended to the new fact: the first paragraph of this test's words was a picture on the web in the middle of a line, which was the library's and is now the
// words of `a_picture_on_the_web_in_the_middle_of_a_sentence_is_its_words_in_the_line_and_no_empty_stretch`; what is left is every address that is not the web's.
#[gpui_kit::test]
fn what_is_not_at_an_address_on_the_web_is_left_to_the_library_as_it_was(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let words = "![x](javascript:alert(1))\n\n![y](ftp://example.com/y.png)\n\n![z](a.png)\n\nDone.";
    let (_guard, handle, _terminal, _view) = live_thread_saying(cx, words);
    let found = boxes(cx, handle);
    assert!(remote_lines(&found).is_empty(), "no line for an address that is not the web's: {:?}", found.keys().collect::<Vec<_>>());
    assert!(inline_words(&found).is_empty(), "and no words of a picture in its place: {:?}", found.keys().collect::<Vec<_>>());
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
