//! A queued message that is taken back into the field to be changed shares nothing with what was written there before it came: the draft, the files that stand with it and the place of its caret are
//! held apart, the field has the message's own words and its own files, and what is told to the agent is what the field holds and nothing else. Send tells the changed message once, with its own
//! files alone, at the place it had, and the draft is in the field again with its files and its caret; Cancel and Escape put the message back as it was told and the draft as it was; a change that the
//! link did not take leaves both where they are. No agent runs: the program of the pane is told by hand, and what the window told it is read from `said_so`; the keys are pressed through the
//! window as a hand presses them.

use std::cell::Cell;
use std::rc::Rc;

use super::edit_and_revert::{click_named, drawn_at};
use super::held_messages::{hear, on_its_way, say, up};
use super::link_rule;
use super::*;
use crate::chat::{Event, Input};

/// The paths of `files`, as the program is told them.
fn names(files: &[&PathBuf]) -> Vec<String> {
    files.iter().map(|file| file.to_str().unwrap().to_string()).collect()
}

/// A turn at work and three follow-ups that wait behind it, the second of them with `second` going along.
fn three_wait(second: &[&PathBuf]) -> Vec<Event> {
    let user = |text: &str, queued: bool, files: Vec<String>| Event::User { text: text.into(), queued, files };
    vec![
        user("Running turn", false, Vec::new()),
        Event::Working { doing: Some("Inspecting".into()), secs: 3 },
        user("one", true, Vec::new()),
        user("two", true, names(second)),
        user("three", true, Vec::new()),
    ]
}

/// A message told as one that waits: its words, and the files that go along.
fn said(text: &str, files: &[&PathBuf]) -> Input {
    Input::Say { text: text.into(), files: names(files) }
}

/// The move that puts a message that was told last of the three that wait back in the second place. MENDED to the new fact: it names the words that were told (`queue_put_back`), where it
/// used to name none and moved the places alone.
fn back_to_second(text: &str) -> Input {
    Input::QueueMove { from: 2, to: 1, text: Some(text.into()) }
}

/// What a person has written and not sent: `words`, the caret at the byte `caret`, and `files` standing with them.
fn write_draft(window: &mut Window, cx: &mut App, view: &Entity<ChatView>, words: &str, caret: usize, files: &[&PathBuf]) {
    view.update(cx, |view, cx| {
        view.attach(&files.iter().map(|file| (*file).clone()).collect::<Vec<_>>(), cx);
        view.composer.update(cx, |input, cx| {
            input.set_value(words, window, cx);
            input.set_selected_range(caret..caret, cx);
        });
        view.empty = words.trim().is_empty();
    });
}

/// The field has these words in it, and its flag of being empty is set as its change would set it (`set_value` makes no change that the view hears).
fn rewrite(window: &mut Window, cx: &mut App, view: &Entity<ChatView>, words: &str) {
    view.update(cx, |view, cx| {
        view.composer.update(cx, |input, cx| input.set_value(words, window, cx));
        view.empty = words.trim().is_empty();
    });
}

/// Where the caret of the field is, as a byte of its words.
fn caret(view: &Entity<ChatView>, cx: &App) -> usize {
    view.read(cx).composer.read(cx).cursor()
}

/// A key, pressed with the keyboard in the field, and what the field tells of it let through to the window.
fn press_in_the_field(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, key: &str) {
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| window.focus(&view.focus, cx));
        window.press(key, cx);
    })
    .unwrap();
    cx.run_until_parked();
}

/// The window with a draft of `words` (the caret at `at`) and `files` in it, one message taken out of the queue to be changed, and nothing told since: the field has the message's words.
fn changing_two(
    cx: &mut TestAppContext,
    link_up: bool,
    second: &[&PathBuf],
    words: &str,
    at: usize,
    files: &[&PathBuf],
) -> (WindowGuard, AnyWindowHandle, Entity<Terminal>, Entity<ChatView>) {
    let (guard, handle, terminal, view) = chat_window(cx, link_up, three_wait(second));
    cx.update_window(handle, |_, window, cx| {
        let _ = drawn_at(window, cx, 900.0);
        write_draft(window, cx, &view, words, at, files);
        view.update(cx, |view, cx| view.queue_edit(1, "two".into(), names(second), window, cx));
        assert!(view.read(cx).editing_what_was_said(), "the message was taken back");
        forget_told();
    })
    .unwrap();
    (guard, handle, terminal, view)
}

#[gpui_kit::test]
fn a_changed_message_is_sent_with_its_own_file_alone_and_the_draft_comes_back_with_its_file_and_its_caret(cx: &mut TestAppContext) {
    let (a, b) = (a_file("apart-send-a.txt"), a_file("apart-send-b.txt"));
    let (_guard, handle, _terminal, view) = chat_window(cx, true, three_wait(&[&b]));
    cx.update_window(handle, |_, window, cx| {
        let _ = drawn_at(window, cx, 900.0);
        write_draft(window, cx, &view, "half a thought", 4, &[&a]);
        forget_told();
        view.update(cx, |view, cx| view.queue_edit(1, "two".into(), names(&[&b]), window, cx));
        assert_eq!(said_so(), vec![Input::Unqueue { at: 1, text: "two".into() }], "the message is taken out of the queue, and nothing else is told");
        assert_eq!(view.read(cx).draft(cx), "two", "the field has the words of the message");
        assert_eq!(view.read(cx).attached(), names(&[&b]), "and its file, and not the file of the draft");
        // A person types after the words, as the caret stands at their end.
        window.input(" changed", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, _, cx| assert_eq!(view.read(cx).draft(cx), "two changed")).unwrap();
    forget_told();
    press_in_the_field(cx, handle, &view, "enter");
    assert_eq!(
        said_so(),
        vec![said("two changed", &[&b]), back_to_second("two changed")],
        "told once, with the file of the message alone, and moved to the second place where it stood"
    );
    cx.update_window(handle, |_, window, cx| {
        assert!(!view.read(cx).editing_what_was_said(), "the session ends with the send");
        assert_eq!(view.read(cx).draft(cx), "half a thought", "the field has the words it had");
        assert_eq!(view.read(cx).attached(), names(&[&a]), "and the file it had, and not the file of the message");
        assert_eq!(caret(&view, cx), 4, "the caret stands where it stood");
        assert!(!view.read(cx).empty, "the field is not taken for an empty one");
        let after = drawn_at(window, cx, 900.0);
        assert!(!after.contains_key("chat-edit-banner"), "no banner is left: {:?}", names_with(&after, "chat-edit"));
        assert!(after.contains_key("chat-file-0") && !after.contains_key("chat-file-1"), "one card of a file: {:?}", names_with(&after, "chat-file"));
    })
    .unwrap();
}

#[gpui_kit::test]
fn escape_puts_the_message_back_as_it_was_told_with_its_own_file_and_gives_the_draft_back_with_its_file_and_its_caret(cx: &mut TestAppContext) {
    let (a, b) = (a_file("apart-escape-a.txt"), a_file("apart-escape-b.txt"));
    let (_guard, handle, _terminal, view) = changing_two(cx, true, &[&b], "half a thought", 4, &[&a]);
    cx.update_window(handle, |_, window, cx| {
        assert_eq!(view.read(cx).attached(), names(&[&b]), "the file of the draft is not in the field of the message");
        rewrite(window, cx, &view, "two, but not the same");
    })
    .unwrap();
    press_in_the_field(cx, handle, &view, "escape");
    assert_eq!(said_so(), vec![said("two", &[&b]), back_to_second("two")], "told as it was: its own words and its own file, and moved to where it stood");
    cx.update_window(handle, |_, _, cx| {
        assert!(!view.read(cx).editing_what_was_said());
        assert_eq!(view.read(cx).draft(cx), "half a thought");
        assert_eq!(view.read(cx).attached(), names(&[&a]), "the draft has its own file and none of the message's");
        assert_eq!(caret(&view, cx), 4);
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_message_that_had_no_file_is_sent_with_none_and_the_file_of_the_draft_stays_with_the_draft(cx: &mut TestAppContext) {
    let a = a_file("apart-nofile-a.txt");
    let (_guard, handle, _terminal, view) = changing_two(cx, true, &[], "half a thought", 4, &[&a]);
    cx.update_window(handle, |_, window, cx| {
        assert!(view.read(cx).attached().is_empty(), "nothing goes along with a message that had no file: {:?}", view.read(cx).attached());
        rewrite(window, cx, &view, "two, changed");
    })
    .unwrap();
    press_in_the_field(cx, handle, &view, "enter");
    assert_eq!(said_so(), vec![said("two, changed", &[]), back_to_second("two, changed")], "no file is told with it");
    cx.update_window(handle, |_, _, cx| {
        assert_eq!(view.read(cx).draft(cx), "half a thought");
        assert_eq!(view.read(cx).attached(), names(&[&a]));
        assert_eq!(caret(&view, cx), 4);
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_draft_of_a_file_alone_is_in_the_field_again_after_the_message_is_sent(cx: &mut TestAppContext) {
    let (a, b) = (a_file("apart-alone-a.txt"), a_file("apart-alone-b.txt"));
    let (_guard, handle, _terminal, view) = changing_two(cx, true, &[&b], "", 0, &[&a]);
    cx.update_window(handle, |_, _, cx| {
        assert_eq!(view.read(cx).draft(cx), "two");
        assert_eq!(view.read(cx).attached(), names(&[&b]), "the field of the message has its file alone");
    })
    .unwrap();
    press_in_the_field(cx, handle, &view, "enter");
    assert_eq!(said_so(), vec![said("two", &[&b]), back_to_second("two")], "the file of the draft does not go with the message");
    cx.update_window(handle, |_, _, cx| {
        assert_eq!(view.read(cx).draft(cx), "", "no words come back: there were none");
        assert_eq!(view.read(cx).attached(), names(&[&a]), "the file of the draft comes back");
        assert!(view.read(cx).empty, "the field has no words");
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_draft_of_a_file_alone_is_in_the_field_again_after_the_change_is_cancelled(cx: &mut TestAppContext) {
    let (a, b) = (a_file("apart-alone-cancel-a.txt"), a_file("apart-alone-cancel-b.txt"));
    let (_guard, handle, _terminal, view) = changing_two(cx, true, &[&b], "", 0, &[&a]);
    press_in_the_field(cx, handle, &view, "escape");
    assert_eq!(said_so(), vec![said("two", &[&b]), back_to_second("two")], "the message is told as it was, with its own file alone");
    cx.update_window(handle, |_, _, cx| {
        assert!(!view.read(cx).editing_what_was_said());
        assert_eq!(view.read(cx).draft(cx), "");
        assert_eq!(view.read(cx).attached(), names(&[&a]));
    })
    .unwrap();
}

#[gpui_kit::test]
fn eight_files_of_the_draft_leave_room_for_the_file_of_the_message_and_all_eight_come_back(cx: &mut TestAppContext) {
    let eight: Vec<PathBuf> = (0..MOST_FILES).map(|n| a_file(&format!("apart-eight-{n}.txt"))).collect();
    let all: Vec<&PathBuf> = eight.iter().collect();
    let b = a_file("apart-eight-b.txt");
    let (_guard, handle, _terminal, view) = chat_window(cx, true, three_wait(&[&b]));
    cx.update_window(handle, |_, window, cx| {
        let _ = drawn_at(window, cx, 900.0);
        write_draft(window, cx, &view, "half a thought", 4, &all);
        assert_eq!(view.read(cx).attached(), names(&all), "the draft holds the most that a message may carry");
        view.update(cx, |view, cx| view.queue_edit(1, "two".into(), names(&[&b]), window, cx));
        assert_eq!(view.read(cx).attached(), names(&[&b]), "the file of the message fits, and none of the eight is in its field");
        forget_told();
        rewrite(window, cx, &view, "two, changed");
    })
    .unwrap();
    press_in_the_field(cx, handle, &view, "enter");
    assert_eq!(said_so(), vec![said("two, changed", &[&b]), back_to_second("two, changed")], "none of the eight goes with it");
    cx.update_window(handle, |_, _, cx| {
        assert_eq!(view.read(cx).attached(), names(&all), "all eight are back, in their order");
        assert_eq!(view.read(cx).draft(cx), "half a thought");
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_file_that_the_draft_and_the_message_both_hold_is_two_things_and_taking_it_off_the_message_leaves_it_with_the_draft(cx: &mut TestAppContext) {
    let (shared, a) = (a_file("apart-shared.txt"), a_file("apart-shared-a.txt"));
    let (_guard, handle, _terminal, view) = changing_two(cx, true, &[&shared], "half a thought", 4, &[&a, &shared]);
    cx.update_window(handle, |_, window, cx| {
        assert_eq!(view.read(cx).attached(), names(&[&shared]), "the message has the file that it had, and not the other file of the draft");
        // The card of the file is pressed, and the file is taken off the message.
        let _ = drawn_at(window, cx, 900.0);
        click_named(window, cx, "chat-file-0");
        assert!(view.read(cx).attached().is_empty(), "the file is off the message: {:?}", view.read(cx).attached());
        rewrite(window, cx, &view, "two, without it");
    })
    .unwrap();
    press_in_the_field(cx, handle, &view, "enter");
    assert_eq!(said_so(), vec![said("two, without it", &[]), back_to_second("two, without it")], "the message goes without the file");
    cx.update_window(handle, |_, _, cx| {
        assert_eq!(view.read(cx).attached(), names(&[&a, &shared]), "and the draft has both its files, in their order");
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_shared_file_that_stays_on_the_message_goes_with_it_once_and_stays_with_the_draft_too(cx: &mut TestAppContext) {
    let (shared, a) = (a_file("apart-both.txt"), a_file("apart-both-a.txt"));
    let (_guard, handle, _terminal, view) = changing_two(cx, true, &[&shared], "half a thought", 4, &[&shared, &a]);
    cx.update_window(handle, |_, window, cx| {
        assert_eq!(view.read(cx).attached(), names(&[&shared]));
        rewrite(window, cx, &view, "two, changed");
    })
    .unwrap();
    press_in_the_field(cx, handle, &view, "enter");
    assert_eq!(said_so(), vec![said("two, changed", &[&shared]), back_to_second("two, changed")], "the file goes once, and the other file of the draft does not go");
    cx.update_window(handle, |_, _, cx| {
        assert_eq!(view.read(cx).attached(), names(&[&shared, &a]), "the draft has the file still, and its other one");
    })
    .unwrap();
}

#[gpui_kit::test]
fn files_taken_off_and_put_on_while_a_message_is_changed_touch_the_message_alone_and_the_draft_has_what_it_had(cx: &mut TestAppContext) {
    let (a, b, c) = (a_file("apart-edit-a.txt"), a_file("apart-edit-b.txt"), a_file("apart-edit-c.txt"));
    let (_guard, handle, _terminal, view) = changing_two(cx, true, &[&b], "half a thought", 4, &[&a]);
    cx.update_window(handle, |_, window, cx| {
        let _ = drawn_at(window, cx, 900.0);
        click_named(window, cx, "chat-file-0");
        assert!(view.read(cx).attached().is_empty(), "the file of the message is off it");
        view.update(cx, |view, cx| view.attach(std::slice::from_ref(&c), cx));
        assert_eq!(view.read(cx).attached(), names(&[&c]), "another file is on it, and the file of the draft is not in the field");
        rewrite(window, cx, &view, "two, with another file");
    })
    .unwrap();
    press_in_the_field(cx, handle, &view, "enter");
    assert_eq!(said_so(), vec![said("two, with another file", &[&c]), back_to_second("two, with another file")], "it goes with the file that is on it now");
    cx.update_window(handle, |_, _, cx| {
        assert_eq!(view.read(cx).attached(), names(&[&a]), "the draft has its file and no other");
        assert_eq!(view.read(cx).draft(cx), "half a thought");
    })
    .unwrap();
}

#[gpui_kit::test]
fn cancel_after_the_files_were_taken_off_and_put_on_puts_the_message_back_with_the_files_it_had(cx: &mut TestAppContext) {
    let (a, b, c) = (a_file("apart-cancel-a.txt"), a_file("apart-cancel-b.txt"), a_file("apart-cancel-c.txt"));
    let (_guard, handle, _terminal, view) = changing_two(cx, true, &[&b], "half a thought", 4, &[&a]);
    cx.update_window(handle, |_, window, cx| {
        let _ = drawn_at(window, cx, 900.0);
        click_named(window, cx, "chat-file-0");
        view.update(cx, |view, cx| view.attach(std::slice::from_ref(&c), cx));
        let open = drawn_at(window, cx, 900.0);
        assert!(open.contains_key("chat-edit-cancel"), "{:?}", names_with(&open, "chat-edit"));
        click_named(window, cx, "chat-edit-cancel");
    })
    .unwrap();
    assert_eq!(said_so(), vec![said("two", &[&b]), back_to_second("two")], "the message is told as it was, with its own file, and not with the one that was put on");
    cx.update_window(handle, |_, _, cx| {
        assert!(!view.read(cx).editing_what_was_said());
        assert_eq!(view.read(cx).attached(), names(&[&a]), "the draft has its file, and neither of the others");
        assert_eq!(view.read(cx).draft(cx), "half a thought");
        assert_eq!(caret(&view, cx), 4);
    })
    .unwrap();
}

// ---- the link: what did not go is not lost, and nothing is told again by itself ------------------------------------------------------------------------

/// A link that takes every command while its switch is set and none while it is not. The pane is a session that is let go of, so the switch is all there is to the link.
fn link_you_can_break() -> (Rc<Cell<bool>>, impl Drop) {
    let switch = Rc::new(Cell::new(true));
    let rule = Rc::clone(&switch);
    (switch, link_rule::follow(move |_| rule.get()))
}

#[gpui_kit::test]
fn a_send_that_the_link_did_not_take_keeps_the_changed_message_with_its_file_and_the_draft_apart_and_the_next_press_tells_it_once(cx: &mut TestAppContext) {
    let (a, b) = (a_file("apart-link-a.txt"), a_file("apart-link-b.txt"));
    let (link, _link) = link_you_can_break();
    let (_guard, handle, terminal, view) = changing_two(cx, false, &[&b], "half a thought", 4, &[&a]);
    cx.update_window(handle, |_, window, cx| {
        rewrite(window, cx, &view, "two, changed");
        link.set(false);
    })
    .unwrap();
    press_in_the_field(cx, handle, &view, "enter");
    assert_eq!(said_so(), vec![said("two, changed", &[&b])], "told, and it did not go: nothing is moved after it");
    cx.update_window(handle, |_, window, cx| {
        assert!(view.read(cx).editing_what_was_said(), "the session stands");
        assert_eq!(view.read(cx).draft(cx), "two, changed", "with the changed words in the field");
        assert_eq!(view.read(cx).attached(), names(&[&b]), "and the file of the message alone");
        assert_eq!(notes(&terminal, cx), [NOT_SENT_RECONNECTING], "and the Thread says that it did not go");
        let open = drawn_at(window, cx, 900.0);
        assert!(open.contains_key("chat-edit-banner"), "the banner stands: {:?}", names_with(&open, "chat-edit"));
    })
    .unwrap();
    // Nothing is told by itself while the link is mended and drawn again.
    forget_told();
    link.set(true);
    cx.update_window(handle, |_, window, cx| {
        let _ = drawn_at(window, cx, 900.0);
    })
    .unwrap();
    cx.run_until_parked();
    assert!(said_so().is_empty(), "nothing is sent again by itself: {:?}", said_so());
    press_in_the_field(cx, handle, &view, "enter");
    assert_eq!(said_so(), vec![said("two, changed", &[&b]), back_to_second("two, changed")], "the press tells it once, with its own file, and puts it where it stood");
    cx.update_window(handle, |_, _, cx| {
        assert!(!view.read(cx).editing_what_was_said());
        assert_eq!(view.read(cx).draft(cx), "half a thought");
        assert_eq!(view.read(cx).attached(), names(&[&a]));
        assert_eq!(caret(&view, cx), 4);
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_send_that_the_link_did_not_take_and_then_a_cancel_put_back_the_message_as_it_was_told_and_the_draft_as_it_was(cx: &mut TestAppContext) {
    let (a, b) = (a_file("apart-linkcancel-a.txt"), a_file("apart-linkcancel-b.txt"));
    let (link, _link) = link_you_can_break();
    let (_guard, handle, _terminal, view) = changing_two(cx, false, &[&b], "half a thought", 4, &[&a]);
    cx.update_window(handle, |_, window, cx| {
        rewrite(window, cx, &view, "two, changed");
        link.set(false);
    })
    .unwrap();
    press_in_the_field(cx, handle, &view, "enter");
    cx.update_window(handle, |_, _, cx| {
        assert!(view.read(cx).editing_what_was_said());
        assert_eq!(view.read(cx).attached(), names(&[&b]));
    })
    .unwrap();
    link.set(true);
    forget_told();
    cx.update_window(handle, |_, window, cx| {
        let _ = drawn_at(window, cx, 900.0);
        click_named(window, cx, "chat-edit-cancel");
    })
    .unwrap();
    assert_eq!(said_so(), vec![said("two", &[&b]), back_to_second("two")], "the first words of the message, with its file alone, and moved to its place: the changed words are not told");
    cx.update_window(handle, |_, _, cx| {
        assert!(!view.read(cx).editing_what_was_said());
        assert_eq!(view.read(cx).draft(cx), "half a thought");
        assert_eq!(view.read(cx).attached(), names(&[&a]));
        assert_eq!(caret(&view, cx), 4);
    })
    .unwrap();
}

// ---- the keyboard ------------------------------------------------------------------------------------------------------------------------------------

/// The window with the app's keys bound and the keyboard in the field, drawn once, and nothing told yet.
fn opened(cx: &mut TestAppContext, said: Vec<Event>) -> (WindowGuard, AnyWindowHandle, Entity<Terminal>, Entity<ChatView>) {
    let (guard, handle, terminal, view) = chat_window(cx, true, said);
    cx.update(crate::app::bind_keys);
    cx.update_window(handle, |_, window, cx| {
        let field = view.read(cx).focus.clone();
        window.focus(&field, cx);
        drawn_at(window, cx, 900.0);
    })
    .unwrap();
    forget_told();
    (guard, handle, terminal, view)
}

/// A key, and the frames that follow it.
fn key(cx: &mut TestAppContext, handle: AnyWindowHandle, keys: &str) {
    cx.update_window(handle, |_, window, cx| {
        window.press(keys, cx);
        drawn_again(window, cx)
    })
    .unwrap();
    cx.run_until_parked();
}

#[gpui_kit::test]
fn walking_to_a_line_with_the_arrows_changing_it_and_pressing_return_sends_it_alone_and_leaves_the_draft_as_it_was(cx: &mut TestAppContext) {
    let (a, b) = (a_file("apart-keys-a.txt"), a_file("apart-keys-b.txt"));
    let (_guard, handle, _terminal, view) = opened(cx, three_wait(&[&b]));
    // The caret stands at the start of the words, where Up goes into the lines that wait.
    cx.update_window(handle, |_, window, cx| write_draft(window, cx, &view, "half a thought", 0, &[&a])).unwrap();
    key(cx, handle, "up");
    key(cx, handle, "up");
    key(cx, handle, "right");
    cx.update_window(handle, |_, window, cx| {
        assert!(view.read(cx).editing_what_was_said(), "Right takes the line back to be changed");
        assert_eq!(view.read(cx).draft(cx), "two");
        assert_eq!(view.read(cx).attached(), names(&[&b]), "with its own file and not the file of the draft");
        assert_eq!(said_so(), vec![Input::Unqueue { at: 1, text: "two".into() }]);
        window.input(" more", cx);
    })
    .unwrap();
    cx.run_until_parked();
    forget_told();
    key(cx, handle, "enter");
    assert_eq!(said_so(), vec![said("two more", &[&b]), back_to_second("two more")], "told once with its own file alone and put back in the second place");
    cx.update_window(handle, |_, _, cx| {
        assert!(!view.read(cx).editing_what_was_said());
        assert_eq!(view.read(cx).draft(cx), "half a thought");
        assert_eq!(view.read(cx).attached(), names(&[&a]));
        assert_eq!(caret(&view, cx), 0, "the caret is at the start, where it was when the key went into the lines");
    })
    .unwrap();
}

#[gpui_kit::test]
fn undo_in_the_field_of_a_message_does_not_bring_back_the_words_of_the_draft(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = changing_two(cx, true, &[], "half a thought", 4, &[]);
    press_in_the_field(cx, handle, &view, if cfg!(target_os = "macos") { "cmd-z" } else { "ctrl-z" });
    cx.update_window(handle, |_, _, cx| assert_eq!(view.read(cx).draft(cx), "two", "the words of the draft are not among what was typed in the field of the message")).unwrap();
}

// ---- what waits for the agent, and what was put aside --------------------------------------------------------------------------------------------------

#[gpui_kit::test]
fn a_message_that_waits_for_the_agent_is_told_with_its_own_file_alone_and_the_draft_comes_back(cx: &mut TestAppContext) {
    let (a, b) = (a_file("apart-held-a.txt"), a_file("apart-held-b.txt"));
    let (_guard, handle, terminal, view) = chat_window(cx, true, on_its_way());
    forget_told();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        // The first message of a Thread that begins is a row of the conversation; the places below are those of the lines of the strip.
        for words in ["row", "one"] {
            say(&view, words, window, cx);
        }
        view.update(cx, |view, cx| view.attach(std::slice::from_ref(&b), cx));
        say(&view, "two", window, cx);
        say(&view, "three", window, cx);
        write_draft(window, cx, &view, "half a thought", 4, &[&a]);
        view.update(cx, |view, cx| view.queue_edit(1, "two".into(), names(&[&b]), window, cx));
        assert_eq!(view.read(cx).held_words(), ["row", "one", "three"]);
        assert_eq!(view.read(cx).attached(), names(&[&b]), "the file of the message alone is in the field");
        rewrite(window, cx, &view, "two, changed");
        view.update(cx, |view, cx| view.send(window, cx));
        assert!(!view.read(cx).editing_what_was_said());
        assert_eq!(view.read(cx).held_words(), ["row", "one", "three", "two, changed"], "it waits for the agent with the others");
        assert_eq!(view.read(cx).draft(cx), "half a thought");
        assert_eq!(view.read(cx).attached(), names(&[&a]), "the draft has its file, and the file of the message waits with the message");
        assert_eq!(caret(&view, cx), 4);
    })
    .unwrap();
    hear(cx, handle, &terminal, vec![up()]);
    let told: Vec<Input> = said_so().into_iter().filter(|input| matches!(input, Input::Say { .. })).collect();
    assert_eq!(
        told,
        vec![said("row", &[]), said("one", &[]), said("three", &[]), said("two, changed", &[&b])],
        "told in their order, each once, and the file of the draft goes with none of them"
    );
}

#[gpui_kit::test]
fn a_draft_that_was_put_aside_stays_aside_and_the_draft_of_the_field_is_what_comes_back_after_the_send(cx: &mut TestAppContext) {
    let (a, b) = (a_file("apart-aside-a.txt"), a_file("apart-aside-b.txt"));
    let (_guard, handle, _terminal, view) = changing_two(cx, true, &[&b], "half a thought", 4, &[&a]);
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, _| view.stash = Some(crate::chat_ui::draft_stash::Stash { text: "put aside".into(), chips: Vec::new(), files: Vec::new(), ..Default::default() }));
        rewrite(window, cx, &view, "two, changed");
    })
    .unwrap();
    press_in_the_field(cx, handle, &view, "enter");
    cx.update_window(handle, |_, _, cx| {
        assert_eq!(view.read(cx).draft(cx), "half a thought", "the field has the draft it had, and what was put aside did not come over it");
        assert_eq!(view.read(cx).attached(), names(&[&a]));
        assert_eq!(view.read(cx).stash.as_ref().map(|stash| stash.text.as_str()), Some("put aside"), "what was put aside is still there, as it was");
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_draft_that_was_put_aside_comes_back_after_the_send_where_the_field_had_nothing_before_the_message(cx: &mut TestAppContext) {
    let b = a_file("apart-aside-empty-b.txt");
    let (_guard, handle, _terminal, view) = changing_two(cx, true, &[&b], "", 0, &[]);
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, _| view.stash = Some(crate::chat_ui::draft_stash::Stash { text: "put aside".into(), chips: Vec::new(), files: Vec::new(), ..Default::default() }));
        rewrite(window, cx, &view, "two, changed");
    })
    .unwrap();
    press_in_the_field(cx, handle, &view, "enter");
    cx.update_window(handle, |_, _, cx| {
        assert_eq!(view.read(cx).draft(cx), "put aside", "the field had nothing to give back, so what was put aside comes back as after any send");
        assert!(view.read(cx).stash.is_none());
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_draft_that_is_saved_while_a_message_is_changed_holds_the_draft_and_the_message_and_loses_neither(cx: &mut TestAppContext) {
    let (a, b) = (a_file("apart-saved-a.txt"), a_file("apart-saved-b.txt"));
    let (_guard, handle, _terminal, view) = changing_two(cx, true, &[&b], "half a thought", 4, &[&a]);
    cx.update_window(handle, |_, _, cx| {
        let saved = view.read(cx).draft_now(cx);
        assert_eq!(saved.text, "half a thought\n\ntwo", "a window that closes in the middle of the change finds the draft in front of the message in the field again");
        assert_eq!(saved.files, names(&[&a, &b]), "and the files of both, the draft's first");
    })
    .unwrap();
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.cancel_edit(window, cx))).unwrap();
    cx.update_window(handle, |_, _, cx| {
        let saved = view.read(cx).draft_now(cx);
        assert_eq!((saved.text.as_str(), saved.files), ("half a thought", names(&[&a])), "and with the change over, the draft alone is what is saved");
    })
    .unwrap();
}

// ---- a window that ends in the middle of a change, at the most that a message carries -----------------------------------------------------------------------

/// A saved draft now keeps the boundary with the message being edited. When the two no longer fit together, the entire draft comes back aside and the message keeps its own file.
fn a_window_that_ends_in_the_middle_of_a_change(cx: &mut TestAppContext, held: usize, label: &str) {
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir(label);
    let draft: Vec<PathBuf> = (0..held).map(|n| a_file(&format!("{label}-{n}.txt"))).collect();
    let draft_files: Vec<&PathBuf> = draft.iter().collect();
    let b = a_file(&format!("{label}-b.txt"));
    let (_guard, handle, terminal, view) = changing_two(cx, true, &[&b], "half a thought", 4, &draft_files);
    cx.update(|cx| view.read(cx).draft_save_now(cx));
    // The window that comes after this one: its field is new, and nothing is being changed in it.
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.edit_session = None;
            view.files.clear();
            view.composer.update(cx, |input, cx| input.set_value("", window, cx));
            view.draft_keys.clear();
            view.draft_edited = false;
            view.empty = true;
            view.draft_restore(window, cx);
        })
    })
    .unwrap();
    let saved: Vec<&PathBuf> = draft.iter().chain(std::iter::once(&b)).collect();
    cx.update_window(handle, |_, _, cx| {
        let field = view.read(cx);
        if saved.len() > MOST_FILES {
            let aside = field.stash.as_ref().expect("the draft is kept separately when the two would overflow");
            assert_eq!(aside.text, "half a thought");
            assert_eq!(aside.files.iter().map(|file| file.path.clone()).collect::<Vec<_>>(), names(&draft_files));
            assert_eq!(field.draft(cx), "two");
            assert_eq!(field.attached(), names(&[&b]));
        } else {
            assert!(field.stash.is_none());
            assert_eq!(field.draft(cx), "half a thought\n\ntwo", "the words of both, the draft first");
            assert_eq!(field.attached(), names(&saved), "all files, the draft's first");
        }
        let told: Vec<String> = terminal
            .read(cx)
            .chat()
            .expect("a conversation")
            .items
            .iter()
            .filter_map(|item| match item {
                Item::Note { text, .. } => Some(text.clone()),
                _ => None,
            })
            .collect();
        assert!(told.is_empty(), "the saved draft is read without a note: {told:?}");
    })
    .unwrap();
}

#[gpui_kit::test]
fn saving_a_queue_edit_keeps_the_displaced_drafts_chip_after_a_multibyte_stash(cx: &mut TestAppContext) {
    use crate::scrollsave::SavedChip;
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir("apart-chips");
    let (_guard, handle, _terminal, view) = chat_window(cx, true, three_wait(&[]));
    let chip = SavedChip { start: 0, end: 6, id: "file:alpha".into(), label: "alpha".into() };
    cx.update_window(handle, |_, window, cx| {
        let _ = drawn_at(window, cx, 900.0);
        view.update(cx, |view, cx| {
            view.stash = Some(crate::chat_ui::draft_stash::Stash { text: "ещё".into(), ..Default::default() });
            let content = crate::chat_ui::prompt_chips::restored("@alpha here", std::slice::from_ref(&chip));
            view.composer.update(cx, |input, cx| input.set_value(content, window, cx));
            view.empty = false;
            view.queue_edit(1, "two".into(), Vec::new(), window, cx);
        });
        let saved = view.read(cx).draft_now(cx);
        assert_eq!(saved.text, "ещё\n\n@alpha here\n\ntwo");
        let offset = "ещё\n\n".len();
        assert_eq!(saved.chips, vec![SavedChip { start: offset, end: offset + 6, ..chip }]);
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_restart_keeps_all_eight_files_aside_and_the_queued_messages_file_in_the_field(cx: &mut TestAppContext) {
    a_window_that_ends_in_the_middle_of_a_change(cx, MOST_FILES, "apart-restart-nine");
}

#[gpui_kit::test]
fn seven_files_of_the_draft_and_the_file_of_the_message_are_all_eight_in_the_field_after_a_restart(cx: &mut TestAppContext) {
    a_window_that_ends_in_the_middle_of_a_change(cx, MOST_FILES - 1, "apart-restart-eight");
}

// ---- names of files as a person on Windows has them ----------------------------------------------------------------------------------------------------

#[gpui_kit::test]
fn files_with_a_space_brackets_and_cyrillic_letters_in_their_names_stay_with_their_own_message_and_draft_when_a_change_did_not_go_and_goes_once_on_the_next_press(cx: &mut TestAppContext) {
    let (a, b) = (a_file("черновик (1).txt"), a_file("сообщение \u{2014} два.txt"));
    let (link, _link) = link_you_can_break();
    let (_guard, handle, terminal, view) = changing_two(cx, false, &[&b], "half a thought", 4, &[&a]);
    cx.update_window(handle, |_, window, cx| {
        assert_eq!(view.read(cx).attached(), names(&[&b]), "the field has the file of the message, named as it is, and not the file of the draft");
        rewrite(window, cx, &view, "two, changed");
        link.set(false);
    })
    .unwrap();
    press_in_the_field(cx, handle, &view, "enter");
    assert_eq!(said_so(), vec![said("two, changed", &[&b])], "told with the file of the message, and it did not go");
    cx.update_window(handle, |_, window, cx| {
        assert!(view.read(cx).editing_what_was_said(), "the session stands");
        assert_eq!(view.read(cx).attached(), names(&[&b]), "with the file of the message alone");
        assert_eq!(notes(&terminal, cx), [NOT_SENT_RECONNECTING], "and the Thread says that it did not go");
        let _ = drawn_at(window, cx, 900.0);
    })
    .unwrap();
    forget_told();
    link.set(true);
    cx.run_until_parked();
    assert!(said_so().is_empty(), "nothing is sent again by itself: {:?}", said_so());
    press_in_the_field(cx, handle, &view, "enter");
    assert_eq!(said_so(), vec![said("two, changed", &[&b]), back_to_second("two, changed")], "the press tells it once, with its own file, and puts it where it stood");
    cx.update_window(handle, |_, _, cx| {
        assert!(!view.read(cx).editing_what_was_said());
        assert_eq!(view.read(cx).draft(cx), "half a thought");
        assert_eq!(view.read(cx).attached(), names(&[&a]), "the draft has its own file, named as it is");
        assert_eq!(caret(&view, cx), 4, "and its caret");
    })
    .unwrap();
}

#[gpui_kit::test]
fn an_unavailable_attachment_survives_edit_and_a_stale_row_cannot_replace_it(cx: &mut TestAppContext) {
    let path = a_file("queued-unmounted.txt");
    let missing = path.with_extension("unmounted");
    let (_guard, handle, _terminal, view) = chat_window(cx, true, three_wait(&[&missing]));
    cx.update_window(handle, |_, window, cx| {
        let _ = drawn_at(window, cx, 900.0);
        forget_told();
        view.update(cx, |view, cx| view.queue_edit(1, "two".into(), names(&[&path]), window, cx));
        assert!(said_so().is_empty());
        assert!(!view.read(cx).editing_what_was_said());
        view.update(cx, |view, cx| view.queue_edit(1, "two".into(), names(&[&missing]), window, cx));
        assert_eq!(view.read(cx).attached(), names(&[&missing]));
        assert!(view.read(cx).is_missing(missing.to_str().unwrap()));
        forget_told();
        view.update(cx, |view, cx| view.send(window, cx));
        assert!(said_so().is_empty());
        assert!(view.read(cx).editing_what_was_said());
        view.update(cx, |view, cx| view.cancel_edit(window, cx));
        assert_eq!(said_so(), [said("two", &[&missing]), back_to_second("two")]);
        assert!(view.read(cx).attached().is_empty());
    }).unwrap();
}
