//! The words that an edited message says again, and the question that is typed in the card of a side, go to the agent as they were written, as a message does (`indent_kept.rs`): the blank lines round
//! them are gone and the spaces that begin the first line of words are kept (`view_draft::with_indent`). `trim` took those spaces off on these two ways and left them on the lines under, so a block
//! pasted in from the middle of a file went with its first line out of line with the rest. No agent runs: the Thread and the side are told by hand.

use super::edit_and_revert::{click_named, the_edit_of};
use super::side::{drawn, hello, open, side_hears, thread};
use super::*;
use crate::chat::Input;
use std::cell::RefCell;
use std::rc::Rc;

/// A block as it comes out of the middle of a file, with the blank lines that the copy took round it.
const BLOCK: &str = "\n    def total(items):\n        return sum(items)\n\n";
/// What goes of it: the blank lines are gone, and the four spaces of the first line stay.
const SENT: &str = "    def total(items):\n        return sum(items)";

type Said = Option<(String, Vec<String>)>;

/// What each `RestartFrom` of the Thread said again, from now on.
fn said_again(cx: &mut TestAppContext, view: &Entity<ChatView>) -> Rc<RefCell<Vec<Said>>> {
    let restarts: Rc<RefCell<Vec<Said>>> = Default::default();
    let recorded = restarts.clone();
    cx.update(|cx| {
        cx.subscribe(view, move |_, event: &ChatEvent, _| {
            if let ChatEvent::RestartFrom { say, .. } = event {
                recorded.borrow_mut().push(say.clone());
            }
        })
        .detach();
    });
    restarts
}

/// The box that edits the message `ix` is open with the block written in it.
fn editing_the_block(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, ix: usize) {
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        window.bounds_changed(cx);
        let _ = frames_of(window, cx);
        click_named(window, cx, &format!("msg-box-{ix}"));
        assert!(the_edit_of(view, cx).is_some_and(|(at, _, _)| at == ix), "the box of the message is open");
        view.update(cx, |view, cx| {
            let field = view.editing.as_ref().expect("the box is open").field.clone();
            field.update(cx, |field, cx| field.set_value(BLOCK.to_string(), window, cx));
        });
    })
    .expect("the window is open");
}

#[gpui_kit::test]
fn the_words_that_the_send_of_an_edit_box_says_again_keep_the_indent_of_their_first_line(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, three_turns(false));
    let restarts = said_again(cx, &view);
    editing_the_block(cx, handle, &view, 3);
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.send_edit(window, cx))).expect("the window is open");
    assert_eq!(restarts.borrow().as_slice(), &[Some((SENT.to_string(), Vec::new()))], "the words go again with their four spaces and without the blank lines round them");
}

#[gpui_kit::test]
fn the_words_that_an_answer_about_the_files_says_again_keep_the_indent_of_their_first_line(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, three_turns(false));
    let restarts = said_again(cx, &view);
    editing_the_block(cx, handle, &view, 3);
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.edit_answer(3, false, false, window, cx))).expect("the window is open");
    assert_eq!(restarts.borrow().as_slice(), &[Some((SENT.to_string(), Vec::new()))], "the answer says what is in the box now, with the indent of its first line");
}

fn press(cx: &mut TestAppContext, handle: AnyWindowHandle, keys: &str) {
    cx.update_window(handle, |_, window, cx| {
        window.press(keys, cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
}

fn type_in_the_side(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, words: &str) {
    cx.update_window(handle, |_, window, cx| {
        let field = view.read(cx).side_field(cx).expect("the card has a field");
        field.update(cx, |field, cx| field.set_value(words.to_string(), window, cx));
        window.render_frame(cx);
    })
    .expect("the window is open");
}

#[gpui_kit::test]
fn a_question_typed_in_the_card_of_a_side_goes_with_the_indent_of_its_first_line(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view, standing) = thread(cx, true);
    assert!(open(cx, handle, &view));
    side_hears(cx, &standing, hello("s2"));
    drawn(cx, handle, &view, 860.0, 700.0);
    forget_told();
    type_in_the_side(cx, handle, &view, BLOCK);
    press(cx, handle, "enter");
    assert_eq!(said_so(), [Input::Say { text: SENT.into(), files: Vec::new() }], "the question goes with its four spaces and without the blank lines round it");
}

#[gpui_kit::test]
fn a_slash_after_an_indent_in_the_card_of_a_side_is_still_no_question(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view, standing) = thread(cx, true);
    assert!(open(cx, handle, &view));
    side_hears(cx, &standing, hello("s2"));
    drawn(cx, handle, &view, 860.0, 700.0);
    forget_told();
    type_in_the_side(cx, handle, &view, "   /init");
    press(cx, handle, "enter");
    assert!(said_so().is_empty(), "a command goes to nobody, with an indent before it or none: {:?}", said_so());
}
