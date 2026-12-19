//! `Edit` of a message that waits for its moment, and `Put in field` on the card of a message that may not have arrived, when a file that went with the message is in a folder that stops answering (a share
//! that went away, a disk that does not wake). Both put the words back and attach the files again as a person attaches them, and attaching leaves out a file whose folder does not answer, with a note, while the press
//! had already let go of the only record that held that file. So such a press is turned away as `Send now` and `Send again` are: the Thread says which file is not answering, nothing is changed (not the field, the
//! files, the draft, the book, and not the file of the book under any key of the Thread) and nothing is sent, and the same press after the folder is back puts all of it, once, in the order that the message had.
//! A file that the disk says is gone is another thing and holds nothing back: the words come without it, as they did. The stand-in for the folder is a question that is out for the place that attaching asks under
//! (`stuck_disk::hold_out`); the files are real ones that could be read at once, so a window that attaches them all the same is the one that fails. No agent runs, and nothing is sent that a test does not say;
//! the clock is the number that the test hands to the look.

use super::composer_and_bar::setting;
use super::send_recovery::{all_notes, said_count, send_with};
use super::*;
use crate::later_kept;
use crate::send_later::{Held, Later};
use crate::sends_kept;
use crate::stuck_disk::{PATIENCE, place_of};
use crate::testkit::stuck_disk::{WAITED_HERE, hold_out, until_back};
use std::time::Duration;

/// The moment that the test's clock begins at.
const NOW: i64 = 1_800_000_000;

/// What the agent says of the settings that the message was written under: the model and the mode.
fn settings(model: &str, mode: &str) -> Event {
    Event::Settings { items: vec![setting("model", "Model", "model", model, model), setting("mode", "Mode", "mode", mode, mode)] }
}

/// A window over a Thread whose agent is up and has said its settings, with the state folder of this test.
fn thread(cx: &mut TestAppContext, label: &str) -> (PathBuf, impl Sized + use<>, WindowGuard, AnyWindowHandle, Entity<Terminal>, Entity<ChatView>) {
    let drafts = crate::testkit::scrollsave::use_test_draft_dir(label);
    forget_told();
    let (guard, handle, terminal, view) = chat_window(cx, true, vec![settings("sonnet", "default")]);
    (drafts.path().to_path_buf(), drafts, guard, handle, terminal, view)
}

/// The person writes `words` in the field and sets them for the moment that `when` says, at `now`: what the palette's answer does.
fn set_for(view: &Entity<ChatView>, words: &str, when: &str, now: i64, window: &mut Window, cx: &mut App) -> Result<(), String> {
    view.update(cx, |view, cx| {
        view.composer.update(cx, |input, cx| input.set_value(words, window, cx));
        view.later_choose(when, now, window, cx).map(|_| ())
    })
}

/// The window's tick at `now`, for this Thread.
fn look(view: &Entity<ChatView>, now: i64, cx: &mut App) {
    view.update(cx, |view, cx| view.later_look(now, cx));
}

/// The ticks of a window that is awake, a minute apart, from `from` up to but not including `to`.
fn ticks(view: &Entity<ChatView>, from: i64, to: i64, cx: &mut App) {
    for now in (from..to).step_by(60) {
        look(view, now, cx);
    }
}

/// Why the message that waits is held, if it is.
fn held(view: &Entity<ChatView>, cx: &App) -> Option<Held> {
    view.read(cx).later_item().and_then(|later| later.held().cloned())
}

/// How long the thread that draws has waited for folders in all (`stuck_disk::WAITED_HERE`).
fn waited() -> Duration {
    WAITED_HERE.with(std::cell::Cell::get)
}

/// More than the looks of a test take at folders that answer, and never as much as a look would wait for a folder that is out (`PATIENCE`): what waited for such a folder is told from what did not.
fn quick() -> Duration {
    crate::testkit::slack_below(Duration::from_secs(1), PATIENCE)
}

/// Two folders of this test's own, `away` (the one that will stop answering) and `here`: no other test asks under a place of theirs.
fn two_folders(name: &str) -> (PathBuf, PathBuf) {
    let outer = crate::testkit::scratch::fresh(name);
    let (away, here) = (outer.join("away"), outer.join("here"));
    std::fs::create_dir_all(&away).unwrap();
    std::fs::create_dir_all(&here).unwrap();
    (away, here)
}

fn made(folder: &Path, name: &str) -> PathBuf {
    let file = folder.join(name);
    std::fs::write(&file, format!("the words of {name}")).unwrap();
    file
}

/// What goes to the agent for a file: its path, as the message kept it.
fn path_text(file: &Path) -> String {
    file.to_str().unwrap().to_string()
}

/// A message set for the moment, in 30 minutes, with `files` that were attached to it, and the window ticking up to (not into) the moment.
fn waiting_with(view: &Entity<ChatView>, files: &[PathBuf], window: &mut Window, cx: &mut App) {
    view.update(cx, |view, cx| view.attach(files, cx));
    set_for(view, "read both", "in 30m", NOW, window, cx).expect("it is set");
    ticks(view, NOW, NOW + 1800, cx);
}

/// What the files of the Thread hold of the message that waits, under each of its keys: what a window that came up next would find.
fn in_files(view: &Entity<ChatView>, state: &Path, cx: &App) -> Vec<Later> {
    view.read(cx).draft_keys_all(cx).iter().flat_map(|key| later_kept::read_in(state, std::slice::from_ref(key))).collect()
}

/// How many times the Thread has said that the file `name` is not answering.
fn said_silent(terminal: &Entity<Terminal>, name: &str, cx: &App) -> usize {
    all_notes(terminal, cx).iter().filter(|text| text.contains(name) && text.ends_with("is not answering.")).count()
}

/// The ids of what the card would offer in this window, oldest first.
fn cards(terminal: &Entity<Terminal>, view: &Entity<ChatView>, cx: &App) -> Vec<String> {
    let now = view.read(cx).who_now(cx);
    terminal.read(cx).sends_for_test().offered(&now).into_iter().map(|sent| sent.trace.id.clone()).collect()
}

/// A press on `Edit` over three files, the one in the middle in a folder that stops answering after the message was set: the press is turned away with that file named and changes nothing, and the press
/// after the folder is back puts all of it, once, in the order that the message had. `is_held` says whether the message waits for its moment or was held at it.
fn edit_when_a_folder_is_out_and_when_it_is_back(cx: &mut TestAppContext, label: &str, is_held: bool) {
    let (state, _drafts, _guard, handle, terminal, view) = thread(cx, label);
    let (away, here) = two_folders(label);
    let (first, silent, last) = (made(&here, "first.md"), made(&away, "spec.md"), made(&here, "last.md"));
    let paths = [path_text(&first), path_text(&silent), path_text(&last)];
    cx.update_window(handle, |_, window, cx| {
        waiting_with(&view, &[first.clone(), silent.clone(), last.clone()], window, cx);
        if is_held {
            // The person switched the agent to another model after the message was written: it is held at its moment, and its files are well.
            terminal.update(cx, |terminal, cx| terminal.hears(&[settings("opus", "default")], cx));
            look(&view, NOW + 1800, cx);
            assert_eq!(held(&view, cx), Some(Held::Model));
        }
    })
    .unwrap();
    let message = cx.update(|cx| view.read(cx).later_item().cloned()).expect("the message is set");
    // The folder of one file stops answering after the message was set.
    let place = place_of("attach", &away);
    let release = hold_out(&place);
    cx.update_window(handle, |_, window, cx| {
        // Something else is written in the field: it is the person's, and Edit neither takes it away nor leaves half of the message beside it.
        view.update(cx, |view, cx| view.composer.update(cx, |input, cx| input.set_value("another thought", window, cx)));
        let before = waited();
        view.update(cx, |view, cx| view.later_edit(&message.id, window, cx));
        assert!(waited() - before < quick(), "the press waited for none of the folder that does not answer: {:?}", waited() - before);
        assert_eq!(view.read(cx).later_item(), Some(&message), "the message is as it was, with every file, and waits or is held as it did");
        assert_eq!(view.read(cx).draft(cx), "another thought", "no word of the message came into the field");
        assert!(view.update(cx, |view, _| view.attached()).is_empty(), "and none of its files: the ones that answer were not put on without the one that does not");
        assert_eq!(said_silent(&terminal, "spec.md", cx), 1, "the Thread says which file is not answering: {:?}", all_notes(&terminal, cx));
        assert_eq!(said_count(), 0, "nothing was sent");
        let kept = in_files(&view, &state, cx);
        assert_eq!(kept.len(), view.read(cx).draft_keys_all(cx).len(), "the file of the message is still there under every key of the Thread");
        assert!(kept.iter().all(|later| later.id == message.id && later.files == message.files && later.held() == message.held()), "and holds the message as it was: {kept:?}");
        if is_held {
            assert!(view.update(cx, |view, cx| view.later_strip(false, cx)).is_some(), "the card of the held message is still over the field");
        } else {
            assert!(view.update(cx, |view, cx| view.later_waiting_strip(false, cx)).is_some(), "the line that says when it goes is still over the field");
        }
    })
    .unwrap();
    release.send(()).unwrap();
    until_back(&place);
    // The folder answers: the same press puts the words once, after what was written, with all three files in their order.
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| view.later_edit(&message.id, window, cx));
        assert_eq!(view.read(cx).draft(cx), "another thought\n\nread both", "the words come once, after what was written");
        assert_eq!(view.update(cx, |view, _| view.attached()), paths, "and every file, in the order that the message had them, the one that did not answer where it stood");
        assert!(view.read(cx).later_item().is_none(), "the message is let go of now that the field has it");
        assert!(in_files(&view, &state, cx).is_empty(), "and so is its file, under every key");
        assert_eq!(said_silent(&terminal, "spec.md", cx), 1, "nothing more was said of the file");
        // A press that comes after, and the moments after it, find nothing and change nothing.
        view.update(cx, |view, cx| view.later_edit(&message.id, window, cx));
        ticks(&view, NOW + 1800, NOW + 3600, cx);
        assert_eq!(view.read(cx).draft(cx), "another thought\n\nread both");
        assert_eq!(view.update(cx, |view, _| view.attached()).len(), 3, "no file is on the row twice");
        assert_eq!(said_count(), 0, "nothing was sent");
    })
    .unwrap();
}

#[gpui_kit::test]
fn edit_of_a_message_that_waits_with_a_file_in_a_folder_that_does_not_answer_changes_nothing_and_puts_all_of_it_once_when_the_folder_is_back(cx: &mut TestAppContext) {
    edit_when_a_folder_is_out_and_when_it_is_back(cx, "later-edit-waits", false);
}

#[gpui_kit::test]
fn edit_of_a_held_message_with_a_file_in_a_folder_that_does_not_answer_changes_nothing_and_puts_all_of_it_once_when_the_folder_is_back(cx: &mut TestAppContext) {
    edit_when_a_folder_is_out_and_when_it_is_back(cx, "later-edit-held", true);
}

#[gpui_kit::test]
fn a_message_whose_edit_was_turned_away_still_goes_at_its_moment_whole_and_once(cx: &mut TestAppContext) {
    let (_state, _drafts, _guard, handle, _terminal, view) = thread(cx, "later-edit-due");
    let (away, here) = two_folders("later-edit-due");
    let (silent, fine) = (made(&away, "spec.md"), made(&here, "notes.md"));
    let paths = [path_text(&silent), path_text(&fine)];
    cx.update_window(handle, |_, window, cx| waiting_with(&view, &[silent.clone(), fine.clone()], window, cx)).unwrap();
    let place = place_of("attach", &away);
    let release = hold_out(&place);
    cx.update_window(handle, |_, window, cx| {
        let id = view.read(cx).later_item().map(|later| later.id.clone()).expect("the message waits");
        view.update(cx, |view, cx| view.later_edit(&id, window, cx));
        assert_eq!(view.read(cx).draft(cx), "", "the turned away press put no part of the words in the field");
        // The moment comes: the message is the same one, and it goes with all its words and both files, as it would have without the press.
        look(&view, NOW + 1800, cx);
        let told = said_so();
        assert!(matches!(told.as_slice(), [chat::Input::Say { text, files }] if text == "read both" && files == &paths), "{told:?}");
        ticks(&view, NOW + 1860, NOW + 3600, cx);
        assert_eq!(said_count(), 1, "and once");
        assert!(view.read(cx).later_item().is_none());
    })
    .unwrap();
    release.send(()).unwrap();
    until_back(&place);
}

#[gpui_kit::test]
fn a_message_whose_edit_was_turned_away_is_found_once_by_the_windows_after_it_and_edited_once_when_the_folder_is_back(cx: &mut TestAppContext) {
    let drafts = crate::testkit::scrollsave::use_test_draft_dir("later-edit-restart");
    let (away, here) = two_folders("later-edit-restart");
    let (silent, fine) = (made(&away, "spec.md"), made(&here, "notes.md"));
    let paths = [path_text(&silent), path_text(&fine)];
    let place = place_of("attach", &away);
    // The first window sets the message and the folder stops answering: the press on Edit is turned away. Then the window ends, as one that is killed does.
    forget_told();
    let (message, release) = {
        let (_guard, handle, terminal, view) = chat_window(cx, true, vec![settings("sonnet", "default")]);
        cx.update_window(handle, |_, window, cx| {
            waiting_with(&view, &[silent.clone(), fine.clone()], window, cx);
            let message = view.read(cx).later_item().cloned().expect("the message is set");
            let release = hold_out(&place);
            view.update(cx, |view, cx| view.later_edit(&message.id, window, cx));
            assert_eq!(view.read(cx).later_item(), Some(&message), "turned away");
            assert_eq!(view.read(cx).draft(cx), "");
            assert_eq!(said_silent(&terminal, "spec.md", cx), 1);
            (message, release)
        })
        .unwrap()
    };
    // The next window comes up over the same keys while the folder is still out: it finds the message once, as it was, and the press is turned away there too.
    forget_told();
    {
        let (_guard, handle, terminal, view) = chat_window(cx, true, vec![settings("sonnet", "default")]);
        cx.update_window(handle, |_, window, cx| {
            view.update(cx, |view, cx| view.sync(cx));
            assert_eq!(view.read(cx).later_item().map(|later| (later.id.as_str(), later.files.len(), later.is_waiting())), Some((message.id.as_str(), 2, true)), "the message that was set is found, as it was");
            view.update(cx, |view, cx| view.later_edit(&message.id, window, cx));
            assert!(view.read(cx).later_item().is_some(), "turned away again");
            assert_eq!((view.read(cx).draft(cx).as_str(), view.update(cx, |view, _| view.attached())), ("", Vec::<String>::new()), "and nothing is in the field");
            assert_eq!(said_silent(&terminal, "spec.md", cx), 1);
            assert_eq!(said_count(), 0);
        })
        .unwrap();
    }
    release.send(()).unwrap();
    until_back(&place);
    // The folder is back and the window after it finds the message once, and the press puts the words and both files once.
    forget_told();
    {
        let (_guard, handle, _terminal, view) = chat_window(cx, true, vec![settings("sonnet", "default")]);
        cx.update_window(handle, |_, window, cx| {
            view.update(cx, |view, cx| view.sync(cx));
            view.update(cx, |view, cx| view.later_edit(&message.id, window, cx));
            assert_eq!(view.read(cx).draft(cx), "read both");
            assert_eq!(view.update(cx, |view, _| view.attached()), paths);
            assert!(view.read(cx).later_item().is_none());
            assert!(in_files(&view, drafts.path(), cx).is_empty(), "its file is let go of under every key");
            assert_eq!(said_count(), 0);
        })
        .unwrap();
    }
    // The window after that finds no message to bring back: it was edited once.
    forget_told();
    let (_guard, handle, _terminal, view) = chat_window(cx, true, vec![settings("sonnet", "default")]);
    cx.update_window(handle, |_, _, cx| {
        view.update(cx, |view, cx| view.sync(cx));
        assert!(view.read(cx).later_item().is_none(), "nothing of it comes back from its file");
        ticks(&view, NOW + 1800, NOW + 3600, cx);
        assert_eq!(said_count(), 0);
    })
    .unwrap();
}

#[gpui_kit::test]
fn put_in_field_on_the_card_of_a_message_with_a_file_in_a_folder_that_does_not_answer_keeps_the_card_and_puts_all_of_it_once_when_the_folder_is_back(cx: &mut TestAppContext) {
    let drafts = crate::testkit::scrollsave::use_test_draft_dir("later-edit-card");
    let (away, here) = two_folders("later-edit-card");
    let (first, silent) = (made(&here, "first.md"), made(&away, "spec.md"));
    let paths = [path_text(&first), path_text(&silent)];
    forget_told();
    {
        let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
        cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| send_with(view, "read both", &[&first, &silent], window, cx))).unwrap();
    }
    // The window that ended left a card for the message that may not have arrived.
    forget_told();
    let (_guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.sync(cx))).unwrap();
    let records = |view: &Entity<ChatView>, cx: &App| -> usize {
        view.read(cx).draft_keys_all(cx).iter().map(|key| sends_kept::read_in(drafts.path(), std::slice::from_ref(key)).len()).sum()
    };
    let place = place_of("attach", &away);
    let release = hold_out(&place);
    let id = cx.update(|cx| cards(&terminal, &view, cx)).first().cloned().expect("the window that ended left a card");
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| view.composer.update(cx, |input, cx| input.set_value("another thought", window, cx)));
        let kept = records(&view, cx);
        assert!(kept > 0, "the file holds the record");
        let before = waited();
        view.update(cx, |view, cx| view.unsent_put_back(&id, window, cx));
        assert!(waited() - before < quick(), "the press waited for none of the folder that does not answer: {:?}", waited() - before);
        assert_eq!(cards(&terminal, &view, cx), [id.clone()], "the card stays");
        assert_eq!(records(&view, cx), kept, "and so does the record in its file");
        assert_eq!(view.read(cx).draft(cx), "another thought", "no word of the message came into the field");
        assert!(view.update(cx, |view, _| view.attached()).is_empty(), "and none of its files");
        assert_eq!(said_silent(&terminal, "spec.md", cx), 1, "the Thread says which file is not answering: {:?}", all_notes(&terminal, cx));
        assert_eq!(said_count(), 0, "nothing was sent");
    })
    .unwrap();
    release.send(()).unwrap();
    until_back(&place);
    // The folder answers: the same press puts the words once, after what was written, with both files in their order, and the card goes.
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| view.unsent_put_back(&id, window, cx));
        assert_eq!(view.read(cx).draft(cx), "another thought\n\nread both");
        assert_eq!(view.update(cx, |view, _| view.attached()), paths);
        assert!(cards(&terminal, &view, cx).is_empty(), "the message is in the field, and the card goes");
        assert_eq!(records(&view, cx), 0, "and so does its record in the file");
        view.update(cx, |view, cx| view.unsent_put_back(&id, window, cx));
        assert_eq!(view.read(cx).draft(cx), "another thought\n\nread both", "a second press finds nothing");
        assert_eq!(view.update(cx, |view, _| view.attached()).len(), 2);
        assert_eq!(said_count(), 0, "nothing was sent");
    })
    .unwrap();
}

#[gpui_kit::test]
fn edit_of_a_message_whose_file_is_gone_for_real_puts_the_words_and_the_other_files_back_and_names_the_file_that_is_gone(cx: &mut TestAppContext) {
    let (state, _drafts, _guard, handle, terminal, view) = thread(cx, "later-edit-gone");
    let (_away, here) = two_folders("later-edit-gone");
    let (lost, kept) = (made(&here, "lost.md"), made(&here, "kept.md"));
    cx.update_window(handle, |_, window, cx| {
        waiting_with(&view, &[lost.clone(), kept.clone()], window, cx);
        // The disk says that the file is not there: that is known, and it is no reason to keep the words from the person.
        std::fs::remove_file(&lost).unwrap();
        let id = view.read(cx).later_item().map(|later| later.id.clone()).expect("the message waits");
        view.update(cx, |view, cx| view.later_edit(&id, window, cx));
        assert_eq!(view.read(cx).draft(cx), "read both");
        assert_eq!(view.update(cx, |view, _| view.attached()), [path_text(&kept)], "the file that is there comes back, and the one that is gone does not");
        assert!(view.read(cx).later_item().is_none(), "the message is the person's again");
        assert!(in_files(&view, &state, cx).is_empty());
        let told = all_notes(&terminal, cx);
        assert!(told.iter().any(|note| note.contains("lost.md") && note.contains("was not attached")), "the file that is gone is named: {told:?}");
        assert!(!told.iter().any(|note| note.ends_with("is not answering.")), "and no folder is said not to answer: {told:?}");
    })
    .unwrap();
}
