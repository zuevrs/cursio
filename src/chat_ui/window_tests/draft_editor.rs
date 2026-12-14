//! Control-G in the field of a Thread (`chat_ui::view_editor`): the words of the field are handed to the window for the person's editor; what the editor leaves comes back into the field; every other end is
//! ONE quiet line and the field as it was. No editor runs here: the window's end of it (the shell, the file, the tab) is `workspace::draft_edit_tests`, and these windows carry the chord through the app's own keys.

use super::draft_stash::{field, in_the_field, key, write};
use super::menus_and_slash::quiet_notes;
use super::*;
use crate::draft_editor::Ended;
use std::cell::RefCell;
use std::rc::Rc;

type Asked = Rc<RefCell<Vec<String>>>;

/// What the Thread asks of the window for an editor, in the order it was asked: the words of the field each time.
fn editor_asked(cx: &mut TestAppContext, view: &Entity<ChatView>) -> (Asked, gpui_kit::Subscription) {
    let asked: Asked = Rc::new(RefCell::new(Vec::new()));
    let kept = asked.clone();
    let listening = cx.update(|cx| {
        cx.subscribe(view, move |_, event: &ChatEvent, _| {
            if let ChatEvent::EditDraft(words) = event {
                kept.borrow_mut().push(words.clone());
            }
        })
    });
    (asked, listening)
}

fn ended(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, how: Ended) {
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.draft_from_editor(how, window, cx))).unwrap();
    cx.run_until_parked();
}

fn notes(cx: &mut TestAppContext, view: &Entity<ChatView>) -> Vec<String> {
    let terminal = cx.update(|cx| view.read(cx).terminal.clone());
    cx.update(|cx| quiet_notes(&terminal, cx))
}

#[cfg(unix)]
#[gpui_kit::test]
fn control_g_hands_the_words_of_the_field_to_the_window_for_each_press_and_changes_nothing_itself(cx: &mut TestAppContext) {
    let (_guard, handle, view) = in_the_field(cx, "Claude Code");
    let (asked, _listening) = editor_asked(cx, &view);
    write(cx, handle, &view, "some words\nand more");
    key(cx, handle, "ctrl-g");
    assert_eq!(*asked.borrow(), ["some words\nand more"], "the words, as they stand in the field");
    assert_eq!(field(cx, &view), "some words\nand more", "the field keeps them until the editor is done");
    // An empty field is a draft to begin in the editor, and a second press asks again: the window knows whether an editor is open.
    write(cx, handle, &view, "");
    key(cx, handle, "ctrl-g");
    assert_eq!(*asked.borrow(), ["some words\nand more", ""]);
}

#[gpui_kit::test]
fn the_words_the_editor_leaves_take_the_place_of_the_words_that_were_handed_over(cx: &mut TestAppContext) {
    let (_guard, handle, view) = in_the_field(cx, "Claude Code");
    write(cx, handle, &view, "first draft");
    ended(cx, handle, &view, Ended::Edited { text: "second draft\nwith two lines".into(), was: "first draft".into() });
    assert_eq!(field(cx, &view), "second draft\nwith two lines");
    assert!(notes(cx, &view).is_empty(), "an editor that ended well says nothing");
    // Words that the editor emptied leave the field empty, and a field that was emptied meanwhile takes what came back.
    ended(cx, handle, &view, Ended::Edited { text: String::new(), was: "second draft\nwith two lines".into() });
    assert_eq!(field(cx, &view), "");
    ended(cx, handle, &view, Ended::Edited { text: "from the editor".into(), was: "an older draft".into() });
    assert_eq!(field(cx, &view), "from the editor");
}

#[gpui_kit::test]
fn a_field_that_was_changed_while_the_editor_was_open_keeps_its_words_and_the_edited_words_follow(cx: &mut TestAppContext) {
    let (_guard, handle, view) = in_the_field(cx, "Claude Code");
    write(cx, handle, &view, "typed meanwhile  ");
    ended(cx, handle, &view, Ended::Edited { text: "edited words".into(), was: "what the file was made from".into() });
    assert_eq!(field(cx, &view), "typed meanwhile\n\nedited words", "no words are lost: both are there, the older first");
}

#[gpui_kit::test]
fn words_that_the_editor_did_not_change_do_nothing(cx: &mut TestAppContext) {
    let (_guard, handle, view) = in_the_field(cx, "Claude Code");
    write(cx, handle, &view, "typed since");
    ended(cx, handle, &view, Ended::Edited { text: "same".into(), was: "same".into() });
    assert_eq!(field(cx, &view), "typed since", "the editor changed nothing, so the field is not touched");
}

#[gpui_kit::test]
fn every_other_end_is_one_quiet_line_that_is_its_own_and_the_field_is_as_it_was(cx: &mut TestAppContext) {
    let (_guard, handle, view) = in_the_field(cx, "Claude Code");
    write(cx, handle, &view, "kept as it is");
    let mut lines = Vec::new();
    for how in [Ended::NoEditor, Ended::Unwritten("the disk is full".into()), Ended::Failed, Ended::Away] {
        let before = notes(cx, &view);
        ended(cx, handle, &view, how.clone());
        let after = notes(cx, &view);
        assert_eq!(after.len(), before.len() + 1, "{how:?}: one line");
        let line = after.last().cloned().unwrap();
        assert!(!lines.contains(&line), "{how:?}: a line of its own: {line}");
        if let Ended::Unwritten(why) = &how {
            assert!(line.contains(why.as_str()), "the cause is said: {line}");
        }
        lines.push(line);
        assert_eq!(field(cx, &view), "kept as it is", "{how:?}");
    }
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_thread_on_another_computer_says_so_and_asks_for_no_editor(cx: &mut TestAppContext) {
    let (_guard, handle, view) = in_the_field(cx, "Claude Code");
    view.update(cx, |view, _| view.machine = Some("Studio".to_string()));
    let (asked, _listening) = editor_asked(cx, &view);
    write(cx, handle, &view, "words");
    let before = notes(cx, &view).len();
    key(cx, handle, "ctrl-g");
    assert!(asked.borrow().is_empty(), "no file of this Mac and no editor of this Mac for a Thread that is elsewhere");
    assert_eq!(notes(cx, &view).len(), before + 1, "one line says it");
    assert_eq!(field(cx, &view), "words");
}

/// Windows has no login shell to ask for the editor, so Control-G is no key of the field there (`ChatView::edit_draft_key`): no editor is asked for, a Thread on another computer is not told either, the field keeps its
/// words and the key goes on. The two tests above hold what Unix does, where the key is taken.
#[cfg(windows)]
#[gpui_kit::test]
fn control_g_asks_for_no_editor_on_windows_whether_the_thread_is_here_or_on_another_computer(cx: &mut TestAppContext) {
    let (_guard, handle, view) = in_the_field(cx, "Claude Code");
    let (asked, _listening) = editor_asked(cx, &view);
    write(cx, handle, &view, "some words\nand more");
    let before = notes(cx, &view).len();
    key(cx, handle, "ctrl-g");
    assert!(asked.borrow().is_empty(), "no login shell to ask for an editor: the key asks for none");
    assert_eq!(notes(cx, &view).len(), before, "and says nothing");
    assert_eq!(field(cx, &view), "some words\nand more");
    view.update(cx, |view, _| view.machine = Some("Studio".to_string()));
    key(cx, handle, "ctrl-g");
    assert!(asked.borrow().is_empty(), "a Thread on another computer asks for none either");
    assert_eq!(notes(cx, &view).len(), before, "and is not told that it cannot: the key is not taken");
    assert_eq!(field(cx, &view), "some words\nand more");
}
