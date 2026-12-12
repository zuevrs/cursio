//! A field that holds as many words as `FIELD_FOLD_BYTES` is folded over ONE chip, as a long paste is, before the frame lays them out (`ChatView::fold_big_field`): the field laid out some sixty
//! bytes for each byte of them for as long as they stayed (400 KB held about 25 MB). The words are the file under the chip, byte for byte, and come back into the field by the chip's own press;
//! they stay where the person asked for them as they are (⇧⌘V, the press on the chip), where the Thread is on another computer, and where the fold was refused.

use super::*;
use crate::chat_ui::paste_chip::FIELD_FOLD_BYTES;
use crate::testkit::alloc::{held_now, peak_of};

/// Words of the length asked, with spaces between them, as a paragraph of prose is (no line ends: the whole of it is one line to the field).
fn words(bytes: usize) -> String {
    let unit = "the quick brown fox jumps over the lazy dog and says a few more words about it ";
    let mut text = unit.repeat(bytes / unit.len() + 1);
    text.truncate(bytes);
    text
}

fn frames(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    cx.update_window(handle, |_, window, cx| {
        for _ in 0..3 {
            window.render_frame(cx);
        }
    })
    .expect("the window is open");
}

/// The words are put in the field whole, as a draft that comes back or a message that is taken back is (`set_value` says nothing of it to anybody), and three frames are drawn.
fn put(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, text: &str) {
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| view.composer.update(cx, |input, cx| input.set_value(text.to_string(), window, cx)));
    })
    .expect("the window is open");
    frames(cx, handle);
}

/// What the field holds, and the names of the files that stand as chips over it.
fn state(view: &Entity<ChatView>, cx: &TestAppContext) -> (usize, Vec<String>) {
    view.read_with(cx, |view, cx| (view.draft(cx).len(), view.files.iter().map(|file| file.path.clone()).collect()))
}

#[gpui_kit::test]
fn a_field_that_holds_a_hundred_kb_is_one_chip_over_a_file_by_the_next_frame_and_the_words_are_in_the_file_whole(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
    let text = format!("{}\r\nthe last line, with a \u{1f600}\n", words(FIELD_FOLD_BYTES + 5_000));
    put(cx, handle, &view, &text);
    let (in_field, chips) = state(&view, cx);
    assert_eq!(in_field, 0, "the field is empty");
    assert_eq!(chips.len(), 1, "one chip stands for the words");
    assert_eq!(std::fs::read_to_string(&chips[0]).expect("the file is there"), text, "the words are in the file, byte for byte");
    let (size, lines) = view.read_with(cx, |view, _| (view.files[0].size, view.files[0].lines));
    assert_eq!(size as usize, text.len());
    assert_eq!(lines, Some(2), "and the chip says the lines that there are");
    assert!(view.read_with(cx, |view, _| view.draft_edited), "the draft is the chip's now");
}

#[gpui_kit::test]
fn a_field_a_little_under_the_size_is_left_as_it_is(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
    let text = words(FIELD_FOLD_BYTES - 1_000);
    put(cx, handle, &view, &text);
    let (in_field, chips) = state(&view, cx);
    assert_eq!(in_field, text.len(), "the words stay in the field");
    assert!(chips.is_empty());
}

#[gpui_kit::test]
fn words_that_come_into_the_field_with_a_single_edit_are_folded_too(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
    let text = words(FIELD_FOLD_BYTES + 20_000);
    // A dictation or an input method hands over what it heard as one commit.
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| view.composer.update(cx, |input, cx| input.replace_text_in_range(None, &text, window, cx)));
    })
    .expect("the window is open");
    frames(cx, handle);
    let (in_field, chips) = state(&view, cx);
    assert_eq!((in_field, chips.len()), (0, 1));
    assert_eq!(std::fs::read_to_string(&chips[0]).expect("the file is there"), text);
}

#[gpui_kit::test]
fn the_paste_that_is_asked_for_as_text_stays_in_the_field_until_the_field_is_small_again(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
    let text = words(FIELD_FOLD_BYTES + 5_000);
    cx.update_window(handle, |_, window, cx| {
        crate::app::bind_keys(cx);
        view.update(cx, |view, cx| window.focus(&view.focus, cx));
        cx.write_to_clipboard(ClipboardItem::new_string(text.clone()));
        window.press("cmd-shift-v", cx);
    })
    .expect("the window is open");
    cx.run_until_parked();
    frames(cx, handle);
    let (in_field, chips) = state(&view, cx);
    assert_eq!(in_field, text.len(), "all of it is in the field, as the key asked for");
    assert!(chips.is_empty(), "and no chip");
    // The words go, and then words of that size come again by another way: they are the chip's, as the key was not asked for them.
    put(cx, handle, &view, "");
    put(cx, handle, &view, &text);
    let (in_field, chips) = state(&view, cx);
    assert_eq!((in_field, chips.len()), (0, 1), "the key that asked for text asked for one paste");
}

#[gpui_kit::test]
fn the_press_on_the_chip_that_shows_the_words_in_the_field_is_not_undone_by_the_next_frame(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
    let text = words(FIELD_FOLD_BYTES + 5_000);
    put(cx, handle, &view, &text);
    assert_eq!(state(&view, cx).1.len(), 1, "folded first");
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.show_paste(0, window, cx))).expect("the window is open");
    frames(cx, handle);
    let (in_field, chips) = state(&view, cx);
    assert_eq!(in_field, text.len(), "the words are in the field, as the person asked to see them");
    assert!(chips.is_empty(), "and the chip is gone");
    // They are taken out of the field, and the chip comes for a field that grows again.
    put(cx, handle, &view, "a few words");
    put(cx, handle, &view, &text);
    assert_eq!(state(&view, cx).1.len(), 1);
}

#[gpui_kit::test]
fn words_that_are_a_chip_already_stay_in_the_field_and_are_not_tried_again_at_every_frame(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
    let text = words(FIELD_FOLD_BYTES + 5_000);
    put(cx, handle, &view, &text);
    let first = state(&view, cx).1;
    assert_eq!(first.len(), 1);
    // The same words again: they are the one file (the same words are one file, as the same picture is), and no second chip is made for them.
    put(cx, handle, &view, &text);
    let (in_field, chips) = state(&view, cx);
    assert_eq!(in_field, text.len(), "nothing was lost: the words stay in the field");
    assert_eq!(chips, first, "and no second chip stands for them");
    assert!(view.read_with(cx, |view, _| view.fold_refused), "it is known that they were not folded, and the frames after it ask nothing more");
    frames(cx, handle);
    assert_eq!(state(&view, cx), (text.len(), first));
}

#[gpui_kit::test]
fn the_field_of_a_thread_on_another_computer_keeps_its_words(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
    // A file of this computer is no file of that one: the words are the field's.
    view.update(cx, |view, _| view.local = false);
    let text = words(FIELD_FOLD_BYTES + 5_000);
    put(cx, handle, &view, &text);
    let (in_field, chips) = state(&view, cx);
    assert_eq!(in_field, text.len());
    assert!(chips.is_empty());
}

#[gpui_kit::test]
fn the_chip_that_a_field_became_goes_along_with_the_message_like_the_chip_of_a_paste(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
    let text = words(FIELD_FOLD_BYTES + 5_000);
    forget_told();
    put(cx, handle, &view, &text);
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.composer.update(cx, |input, cx| input.set_value("and what do you say?", window, cx));
            view.send(window, cx);
        });
    })
    .expect("the window is open");
    match said_so().as_slice() {
        [chat::Input::Say { text: said, files }] => {
            assert_eq!(said, "and what do you say?");
            assert_eq!(files.len(), 1, "the one chip goes along");
            assert_eq!(std::fs::read_to_string(&files[0]).expect("the file is there"), text, "and the agent is given the words that the field held");
        }
        other => panic!("one message was said: {other:?}"),
    }
    assert_eq!(state(&view, cx), (0, Vec::new()), "what went is not in the field any more");
}

/// What the field holds for each byte of words of a size that was found to cost the window a good deal, where it keeps them (⇧⌘V's way: what the field did before it folded) and where it folds
/// them over a chip. The numbers are printed and not asserted (a run that shares its process with other tests holds what they hold too); what is asserted is the words. Run alone with
/// `--ignored --nocapture`: it takes minutes in a test build.
#[gpui_kit::test]
#[ignore = "a measure: run alone with --ignored --nocapture"]
fn what_a_field_holds_for_a_message_of_a_hundred_to_four_hundred_kb_kept_as_it_was_and_folded(cx: &mut TestAppContext) {
    for kb in [100_usize, 100, 400] {
        let bytes = kb << 10;
        let text = words(bytes);
        for kept_as_text in [true, false] {
            let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
            frames(cx, handle);
            let base = held_now();
            view.update(cx, |view, _| view.field_as_text = kept_as_text);
            let ((), peak) = peak_of(|| put(cx, handle, &view, &text));
            let held = held_now() - base;
            let (in_field, chips) = state(&view, cx);
            assert_eq!(in_field + chips.len() * bytes, bytes, "the words are in the field or in the one file, never lost");
            eprintln!(
                "MEASURE big field | {kb} KB | {} | holds {:.1} bytes for each byte of the message (at most {:.1}) | field {in_field} bytes, {} chip",
                if kept_as_text { "kept in the field as it was" } else { "folded over a chip" },
                held as f64 / bytes as f64,
                peak as f64 / bytes as f64,
                chips.len(),
            );
        }
    }
}
