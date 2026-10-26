//! The arrow up in an empty field brings back the last message that was sent, with the files that went along with it (b220). The words came back and
//! the files did not: a picture and a question was a question alone, and the person had to find the picture and attach it again.

use super::*;

fn paths(files: &[&PathBuf]) -> Vec<String> {
    files.iter().map(|file| file.to_str().unwrap().to_string()).collect()
}

/// Puts `files` on the field of `view`, writes `words` in it and sends them, as a person does.
fn send_with(view: &mut ChatView, words: &str, files: &[&PathBuf], window: &mut Window, cx: &mut Context<ChatView>) {
    view.attach(&files.iter().map(|file| (*file).clone()).collect::<Vec<_>>(), cx);
    view.composer.update(cx, |input, cx| input.set_value(words, window, cx));
    view.send(window, cx);
    assert_eq!((view.draft(cx).as_str(), view.attached()), ("", Vec::<String>::new()), "what was sent has left the field");
}

#[gpui_kit::test]
fn the_arrow_up_brings_back_the_files_that_went_with_the_message_and_the_arrow_down_takes_them_away_again(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
    let (shot, note) = (a_file("recall-shot.png"), a_file("recall-note.md"));
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            send_with(view, "what is in these", &[&shot, &note], window, cx);
            assert!(view.recall_step(true, window, cx), "the arrow up is the history's in an empty field");
            assert_eq!(view.draft(cx), "what is in these");
            assert_eq!(view.attached(), paths(&[&shot, &note]), "the files come back with the words, in the order that they went");
            assert!(view.recall_step(false, window, cx), "the arrow down goes forward again");
            assert_eq!(view.draft(cx), "");
            assert!(view.attached().is_empty(), "the field is as it was before the arrow up: what the arrow brought is gone from it");
            assert!(!view.recall_step(false, window, cx), "and the arrow down is the editor's again");
        });
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_message_of_files_alone_is_brought_back_too(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
    let shot = a_file("recall-alone.png");
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            send_with(view, "", &[&shot], window, cx);
            assert!(view.recall_step(true, window, cx), "files alone were sent: they are what comes back");
            assert_eq!((view.draft(cx).as_str(), view.attached()), ("", paths(&[&shot])));
            assert!(view.recall_step(false, window, cx));
            assert!(view.attached().is_empty());
        });
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_arrows_walk_the_messages_and_each_brings_its_own_files(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
    let (one, two) = (a_file("recall-one.txt"), a_file("recall-two.txt"));
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            send_with(view, "first", &[&one], window, cx);
            send_with(view, "second", &[&two], window, cx);
            send_with(view, "third", &[], window, cx);
            let at = |view: &ChatView, cx: &App| (view.draft(cx), view.attached());
            assert!(view.recall_step(true, window, cx));
            assert_eq!(at(view, cx), ("third".to_string(), vec![]), "a message with no file brings none");
            assert!(view.recall_step(true, window, cx));
            assert_eq!(at(view, cx), ("second".to_string(), paths(&[&two])));
            assert!(view.recall_step(true, window, cx));
            assert_eq!(at(view, cx), ("first".to_string(), paths(&[&one])), "the file of the message before replaces the one that came with this");
            assert!(view.recall_step(true, window, cx), "at the oldest the arrow stays");
            assert_eq!(at(view, cx), ("first".to_string(), paths(&[&one])));
            assert!(view.recall_step(false, window, cx));
            assert_eq!(at(view, cx), ("second".to_string(), paths(&[&two])));
            assert!(view.recall_step(false, window, cx));
            assert!(view.recall_step(false, window, cx));
            assert_eq!(at(view, cx), (String::new(), vec![]), "past the last the field is empty, as it was");
        });
    })
    .unwrap();
}

#[gpui_kit::test]
fn what_the_person_attached_stays_while_the_arrows_bring_files_and_take_them_away(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
    let (old, own, later) = (a_file("recall-old.txt"), a_file("recall-own.txt"), a_file("recall-later.txt"));
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            send_with(view, "old question", &[&old], window, cx);
            // A file of the field's own is on it when the arrow brings the message back: the files of the message come on top of it.
            view.attach(std::slice::from_ref(&own), cx);
            assert!(view.recall_step(true, window, cx));
            assert_eq!((view.draft(cx).as_str(), view.attached()), ("old question", paths(&[&own, &old])));
            // One that is attached after it came back is the person's as well.
            view.attach(std::slice::from_ref(&later), cx);
            assert!(view.recall_step(false, window, cx));
            assert_eq!(view.draft(cx), "");
            assert_eq!(view.attached(), paths(&[&own, &later]), "only what the arrow brought is taken away");
        });
    })
    .unwrap();
}

#[gpui_kit::test]
fn what_was_brought_back_and_left_with_escape_is_the_fields_own(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
    let old = a_file("recall-escape.txt");
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            send_with(view, "old question", &[&old], window, cx);
            assert!(view.recall_step(true, window, cx));
            assert!(view.recall_leave(cx), "Escape leaves what was brought back where it is");
            assert!(!view.recall_step(false, window, cx), "the arrows are the editor's now");
            assert_eq!((view.draft(cx).as_str(), view.attached()), ("old question", paths(&[&old])), "the words and the file stay");
        });
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_file_that_is_gone_is_left_out_and_the_arrows_still_walk_the_messages(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
    let (kept, gone) = (a_file("recall-kept.txt"), a_file("recall-gone.txt"));
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            send_with(view, "one", &[&kept], window, cx);
            send_with(view, "two", &[&gone], window, cx);
            std::fs::remove_file(&gone).unwrap();
            assert!(view.recall_step(true, window, cx));
            assert_eq!((view.draft(cx).as_str(), view.attached()), ("two", Vec::<String>::new()), "the words come back, the file is not there to attach");
            assert!(view.recall_step(true, window, cx), "and what is left of it does not hold the arrow");
            assert_eq!((view.draft(cx).as_str(), view.attached()), ("one", paths(&[&kept])));
        });
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_message_said_again_and_one_of_the_conversation_come_back_with_their_files(cx: &mut TestAppContext) {
    let (old, again, late) = (a_file("recall-history.txt"), a_file("recall-again.txt"), a_file("recall-late.txt"));
    // The messages that the conversation already had when the window was made, and one that comes into it after.
    let said = vec![Event::User { text: "from the history".into(), queued: false, files: paths(&[&old]) }];
    let (_guard, handle, terminal, view) = chat_window(cx, true, said);
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            assert!(view.recall_step(true, window, cx));
            assert_eq!((view.draft(cx).as_str(), view.attached()), ("from the history", paths(&[&old])));
            assert!(view.recall_step(false, window, cx));
            // Words and files that are told again are one message.
            view.say_again("once more".into(), paths(&[&again]), cx);
            assert!(view.recall_step(true, window, cx));
            assert_eq!((view.draft(cx).as_str(), view.attached()), ("once more", paths(&[&again])));
            assert!(view.recall_step(false, window, cx));
        });
        terminal.update(cx, |terminal, cx| {
            terminal.hears(&[Event::User { text: "told by another window".into(), queued: false, files: paths(&[&late]) }], cx)
        });
        view.update(cx, |view, cx| {
            view.sync(cx);
            assert!(view.recall_step(true, window, cx));
            assert_eq!((view.draft(cx).as_str(), view.attached()), ("told by another window", paths(&[&late])));
        });
    })
    .unwrap();
}
