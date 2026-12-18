//! What the Thread tells the sheet that edits a look of its parts (`window_spots`): the words of an answer are the text of the look, whether the answer is one row (the usual one) or a row for each of its
//! blocks (the one that is longer than a row holds, `SPLIT_BYTES`), so is the name of the model in its chip, and the card of a failed turn keeps its colours, as the card of a question does. The sheet itself is `theme_editor_ui/from_window.rs`;
//! here is only what the Thread says where it is pressed, read at the middle of the part from one frame that is drawn with the sheet open.

use super::strip_narrow::{boxes, size_to, turns};
use super::*;
use crate::chat::{Event, How};
use crate::theme::custom::spots::{self, Owner};

/// One frame of the window with a sheet open over it, at 760 points: the box of `name` in it, and what the sheet is told is drawn at the middle of that box.
fn told_at_the_middle_of(cx: &mut TestAppContext, handle: AnyWindowHandle, name: &str) -> ((f32, f32, f32, f32), Option<Owner>) {
    size_to(cx, handle, 760.0, 900.0);
    // What the frames of the settling recorded is of the layout as it was moving.
    crate::window_spots::take();
    cx.update_window(handle, |_, window, cx| window.render_frame(cx)).unwrap();
    let (x, y, w, h) = *boxes(cx, handle).get(name).unwrap_or_else(|| panic!("{name} is drawn"));
    let window = cx.update_window(handle, |_, window, _| window.window_handle().window_id().as_u64()).unwrap();
    let seen: Vec<spots::Spot> = crate::window_spots::take().into_iter().map(|seen| seen.spot).collect();
    ((x, y, w, h), spots::at(&seen, window, x + w / 2.0, y + h / 2.0).map(|spot| spot.owner))
}

#[gpui_kit::test]
fn an_answer_that_is_one_row_tells_the_sheet_that_its_words_are_the_text(cx: &mut TestAppContext) {
    let _watch = crate::window_spots::Watch::begin();
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, turns(1, 3));
    let (answer, owner) = told_at_the_middle_of(cx, handle, "chat-said-1");
    assert_eq!(owner, Some(Owner::TEXT), "the answer {answer:?} is the text of the look");
}

#[gpui_kit::test]
fn an_answer_that_is_a_row_for_each_block_tells_the_sheet_the_same(cx: &mut TestAppContext) {
    let _watch = crate::window_spots::Watch::begin();
    let said = turns(1, 30);
    let long = said.iter().any(|event| matches!(event, Event::Said { text, .. } if text.len() > crate::chat_ui::code_blocks::SPLIT_BYTES));
    assert!(long, "the answer is longer than a row holds");
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, said);
    let (first_block, owner) = told_at_the_middle_of(cx, handle, "chat-said-1");
    assert_eq!(owner, Some(Owner::TEXT), "the first block of the answer {first_block:?} is the text of the look");
}

#[gpui_kit::test]
fn the_name_of_the_model_tells_the_sheet_that_it_is_the_text_of_the_look(cx: &mut TestAppContext) {
    let _watch = crate::window_spots::Watch::begin();
    let said = vec![
        Event::User { text: "hello".into(), queued: false, files: Vec::new() },
        Event::Said { text: "Done.".into(), fresh: true },
        Event::Settings { items: vec![super::composer_and_bar::setting("model", "Model", "model", "sonnet", "Opus 4.5")] },
        Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
    ];
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, said);
    let (name, owner) = told_at_the_middle_of(cx, handle, "chat-model-name");
    assert_eq!(owner, Some(Owner::TEXT), "the name {name:?} in the chip of the model is words in the text of the look, as the words of an answer are, and no ground");
}

#[gpui_kit::test]
fn a_window_that_no_sheet_is_open_over_has_no_marks_in_an_answer(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, turns(1, 3));
    let (answer, owner) = told_at_the_middle_of(cx, handle, "chat-said-1");
    assert_eq!(owner, None, "nobody edits a look, so the frame of {answer:?} makes no marks");
}

#[gpui_kit::test]
fn the_card_of_a_failed_turn_keeps_its_colours_for_the_sheet_that_edits_a_look(cx: &mut TestAppContext) {
    let _watch = crate::window_spots::Watch::begin();
    let said = vec![
        Event::User { text: "deploy to staging".into(), queued: false, files: Vec::new() },
        Event::Started,
        Event::Done { how: How::Failed, words: "it failed: Connection reset by peer [request_id: req_019abcdef01]".into(), secs: 192 },
    ];
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, said);
    let (card, owner) = told_at_the_middle_of(cx, handle, "chat-error-card");
    assert_eq!(owner, Some(Owner::Kept), "a press in the card {card:?} is a press on what went wrong, which keeps its colours");
}
