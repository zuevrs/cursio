//! A message that waits for its moment, with a file in a folder that stops answering (a share that went away, a disk that does not wake): the tick of the window that looks at the moment, the frames that draw
//! the card of a held message and the press on `Send now` do not wait for that folder, and say nothing of its file that the disk did not say. The stand-in for the folder is a question that is out for the place
//! that the look asks under and does not come back (`stuck_disk::hold_out`); a window that reads the file all the same is the one that fails, so the file is DELETED for real where the old read would have
//! said so (or is a real one that could be read at once, where the press must not take it for granted), and the guard must not take the silence of the folder for that. The files of another folder keep
//! their say: a file that is gone or has changed next to the silent one still holds the message, and a message whose files are all well goes once, with all of them. No agent runs, and nothing is sent that a
//! test does not say; the clock is the number that the test hands to the look.

use super::composer_and_bar::setting;
use super::send_recovery::{all_notes, said_count};
use super::*;
use crate::send_later::Held;
use crate::stuck_disk::{PATIENCE, place_of};
use crate::testkit::stuck_disk::{WAITED_HERE, hold_out, until_back};
use std::time::Duration;

/// The moment that the test's clock begins at.
const NOW: i64 = 1_800_000_000;

/// What the agent says of the settings that the message was written under: the model and the mode.
fn settings(model: &str, mode: &str) -> Event {
    Event::Settings { items: vec![setting("model", "Model", "model", model, model), setting("mode", "Mode", "mode", mode, mode)] }
}

/// A window over a Thread whose agent is up and has said its settings, and the state folder of this test.
fn thread(cx: &mut TestAppContext, label: &str) -> (impl Sized + use<>, WindowGuard, AnyWindowHandle, Entity<Terminal>, Entity<ChatView>) {
    let drafts = crate::testkit::scrollsave::use_test_draft_dir(label);
    forget_told();
    let (guard, handle, terminal, view) = chat_window(cx, true, vec![settings("sonnet", "default")]);
    (drafts, guard, handle, terminal, view)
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

/// The name of the message that waits.
fn id_of(view: &Entity<ChatView>, cx: &App) -> String {
    view.read(cx).later_item().map(|later| later.id.clone()).expect("a message waits")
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

/// A message set for the moment, in 30 minutes, with `files` that were attached to it, and the window ticking up to the moment.
fn waiting_with(view: &Entity<ChatView>, files: &[PathBuf], window: &mut Window, cx: &mut App) {
    view.update(cx, |view, cx| view.attach(files, cx));
    set_for(view, "read both", "in 30m", NOW, window, cx).expect("it is set");
    ticks(view, NOW, NOW + 1800, cx);
}

#[gpui_kit::test]
fn a_message_whose_file_is_in_a_folder_that_does_not_answer_is_said_at_its_moment_with_all_its_files_and_the_tick_waits_for_none_of_it(cx: &mut TestAppContext) {
    let (_drafts, _guard, handle, _terminal, view) = thread(cx, "later-stall-due");
    let (away, here) = two_folders("later-stall-due");
    let (silent, fine) = (made(&away, "spec.md"), made(&here, "notes.md"));
    let paths = [path_text(&silent), path_text(&fine)];
    let place = place_of("later-due", &away);
    let release = hold_out(&place);
    cx.update_window(handle, |_, window, cx| {
        waiting_with(&view, &[silent.clone(), fine.clone()], window, cx);
        let id = id_of(&view, cx);
        // The folder of one file stopped answering, and its file is gone for real: nothing says so, and the tick does not wait to hear.
        std::fs::remove_file(&silent).unwrap();
        let before = waited();
        look(&view, NOW + 1800, cx);
        assert!(waited() - before < quick(), "the tick waited for none of the folder that does not answer: {:?}", waited() - before);
        let told = said_so();
        assert!(matches!(told.as_slice(), [chat::Input::Say { text, files }] if text == "read both" && files == &paths), "a folder that does not answer has not said that the file is gone: the message goes, once, with both files: {told:?}");
        assert!(view.read(cx).later_item().is_none(), "and it is the Thread's own message now");
        // The same moment looked at again, the moments after it, and a cancel that comes late tell nothing more.
        look(&view, NOW + 1800, cx);
        ticks(&view, NOW + 1860, NOW + 3600, cx);
        view.update(cx, |view, cx| view.later_cancel(&id, cx));
        assert_eq!(said_count(), 1, "the message is said once");
    })
    .unwrap();
    release.send(()).unwrap();
    until_back(&place);
}

#[gpui_kit::test]
fn a_message_is_set_with_a_file_whose_folder_does_not_answer_without_waiting_and_goes_with_that_file_once_the_folder_has_answered(cx: &mut TestAppContext) {
    let (_drafts, _guard, handle, _terminal, view) = thread(cx, "later-stall-set");
    let (away, here) = two_folders("later-stall-set");
    let (silent, fine) = (made(&away, "spec.md"), made(&here, "notes.md"));
    let paths = [path_text(&silent), path_text(&fine)];
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| view.attach(&[silent.clone(), fine.clone()], cx));
        // The folder of one file stops answering after the file was attached, and the message is set then: the file goes with it as one that was not heard of (no size and no time), and nothing waits for it.
        let place = place_of("mark", &away);
        let release = hold_out(&place);
        let before = waited();
        set_for(&view, "read both", "in 30m", NOW, window, cx).expect("it is set");
        assert!(waited() - before < quick(), "setting the message waited for none of the folder that does not answer: {:?}", waited() - before);
        let later = view.read(cx).later_item().cloned().expect("it waits");
        assert_eq!(later.files.iter().map(|file| file.path.clone()).collect::<Vec<_>>(), paths, "both files went with the message");
        assert_eq!((later.files[0].size, later.files[0].modified), (0, 0), "the file that was not heard of is marked as such");
        assert_ne!((later.files[1].size, later.files[1].modified), (0, 0), "and the file of the folder that answers is marked as it is");
        // The folder answers by the moment: the file is there, and the message goes with both files, once.
        release.send(()).unwrap();
        until_back(&place);
        ticks(&view, NOW, NOW + 1800, cx);
        look(&view, NOW + 1800, cx);
        let told = said_so();
        assert!(matches!(told.as_slice(), [chat::Input::Say { text, files }] if text == "read both" && files == &paths), "{told:?}");
        assert_eq!(held(&view, cx), None);
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_folder_that_does_not_answer_does_not_hide_a_file_that_was_replaced_next_to_it_and_that_file_holds_the_message(cx: &mut TestAppContext) {
    let (_drafts, _guard, handle, _terminal, view) = thread(cx, "later-stall-replaced");
    let (away, here) = two_folders("later-stall-replaced");
    let (silent, fine) = (made(&away, "spec.md"), made(&here, "notes.md"));
    let place = place_of("later-due", &away);
    let release = hold_out(&place);
    cx.update_window(handle, |_, window, cx| {
        waiting_with(&view, &[silent.clone(), fine.clone()], window, cx);
        // The file that is in the folder that answers is another file at the moment; the other one is gone for real, in the folder that does not answer.
        std::fs::write(&fine, "a longer text than the one that was attached").unwrap();
        std::fs::remove_file(&silent).unwrap();
        let before = waited();
        look(&view, NOW + 1800, cx);
        assert!(waited() - before < quick(), "{:?}", waited() - before);
        assert_eq!(held(&view, cx), Some(Held::File { path: path_text(&fine), gone: false }), "the message is held for the file that has changed, and not for the one that the disk did not say anything of");
        assert_eq!(said_count(), 0, "a file that is not what it was is not sent");
        ticks(&view, NOW + 1860, NOW + 3600, cx);
        assert_eq!(said_count(), 0, "and a hold is not looked at again");
    })
    .unwrap();
    release.send(()).unwrap();
    until_back(&place);
}

#[gpui_kit::test]
fn a_file_that_is_gone_still_holds_the_message_as_gone_next_to_a_file_in_a_folder_that_does_not_answer(cx: &mut TestAppContext) {
    let (_drafts, _guard, handle, _terminal, view) = thread(cx, "later-stall-gone");
    let (away, here) = two_folders("later-stall-gone");
    let (silent, lost) = (made(&away, "spec.md"), made(&here, "notes.md"));
    let place = place_of("later-due", &away);
    let release = hold_out(&place);
    cx.update_window(handle, |_, window, cx| {
        waiting_with(&view, &[silent.clone(), lost.clone()], window, cx);
        std::fs::remove_file(&lost).unwrap();
        let before = waited();
        look(&view, NOW + 1800, cx);
        assert!(waited() - before < quick(), "{:?}", waited() - before);
        assert_eq!(held(&view, cx), Some(Held::File { path: path_text(&lost), gone: true }), "the folder that answers says that its file is gone, and the other says nothing");
        assert_eq!(said_count(), 0, "a message whose file is gone is not sent");
    })
    .unwrap();
    release.send(()).unwrap();
    until_back(&place);
}

#[gpui_kit::test]
fn a_message_whose_files_are_in_folders_that_answer_goes_once_with_all_of_them_as_before(cx: &mut TestAppContext) {
    let (_drafts, _guard, handle, _terminal, view) = thread(cx, "later-stall-well");
    let (away, here) = two_folders("later-stall-well");
    let (first, second) = (made(&away, "spec.md"), made(&here, "notes.md"));
    let paths = [path_text(&first), path_text(&second)];
    cx.update_window(handle, |_, window, cx| {
        waiting_with(&view, &[first.clone(), second.clone()], window, cx);
        let before = waited();
        look(&view, NOW + 1800, cx);
        assert!(waited() - before < quick(), "{:?}", waited() - before);
        let told = said_so();
        assert!(matches!(told.as_slice(), [chat::Input::Say { text, files }] if text == "read both" && files == &paths), "{told:?}");
        look(&view, NOW + 1800, cx);
        ticks(&view, NOW + 1860, NOW + 3600, cx);
        assert_eq!(said_count(), 1, "the same moment looked at twice, and every look after it, tell nothing");
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_card_of_a_held_message_is_drawn_without_waiting_for_a_folder_that_does_not_answer_and_a_file_that_is_gone_is_still_told(cx: &mut TestAppContext) {
    let (_drafts, _guard, handle, terminal, view) = thread(cx, "later-stall-frame");
    let (away, here) = two_folders("later-stall-frame");
    let (silent, fine) = (made(&away, "spec.md"), made(&here, "notes.md"));
    let place = place_of("later", &away);
    let release = hold_out(&place);
    cx.update_window(handle, |_, window, cx| {
        waiting_with(&view, &[silent.clone(), fine.clone()], window, cx);
        // The person switched the agent to another model after the message was written: it is held at its moment, and its files are well.
        terminal.update(cx, |terminal, cx| terminal.hears(&[settings("opus", "default")], cx));
        look(&view, NOW + 1800, cx);
        assert_eq!(held(&view, cx), Some(Held::Model));
        let later = view.read(cx).later_item().cloned().expect("it is held");
        // The folder of one file has stopped answering, and its file is gone for real: the frames of the card do not wait for it, and the card still offers `Send now`, as it does for a file that is not known to be gone.
        std::fs::remove_file(&silent).unwrap();
        let before = waited();
        for _ in 0..5 {
            assert!(view.update(cx, |view, cx| view.later_strip(false, cx)).is_some(), "the card over the field is drawn");
        }
        assert!(waited() - before < quick(), "the frames waited for none of the folder that does not answer: {:?}", waited() - before);
        assert!(view.read(cx).later_may_say(&later, cx), "a file whose folder does not answer is no word against the message");
        // The other file is gone, in the folder that answers: that is a word against it, and the silent folder does not take it back.
        std::fs::remove_file(&fine).unwrap();
        assert!(!view.read(cx).later_may_say(&later, cx), "a file that the disk says is gone is not one that can be sent");
        assert!(waited() - before < quick(), "{:?}", waited() - before);
    })
    .unwrap();
    release.send(()).unwrap();
    until_back(&place);
}

#[gpui_kit::test]
fn send_now_on_a_message_whose_file_is_in_a_folder_that_does_not_answer_says_so_and_sends_nothing_until_the_folder_answers(cx: &mut TestAppContext) {
    let (_drafts, _guard, handle, terminal, view) = thread(cx, "later-stall-press");
    let (away, here) = two_folders("later-stall-press");
    let (silent, fine) = (made(&away, "spec.md"), made(&here, "notes.md"));
    let paths = [path_text(&silent), path_text(&fine)];
    let place = place_of("later-asked", &away);
    let release = hold_out(&place);
    cx.update_window(handle, |_, window, cx| {
        waiting_with(&view, &[silent.clone(), fine.clone()], window, cx);
        terminal.update(cx, |terminal, cx| terminal.hears(&[settings("opus", "default")], cx));
        look(&view, NOW + 1800, cx);
        assert_eq!(held(&view, cx), Some(Held::Model));
        let id = id_of(&view, cx);
        // The file is a real one that could be read at once, so a press that reads it all the same is the one that says the message.
        let before = waited();
        view.update(cx, |view, cx| view.later_say_now(&id, cx));
        assert_eq!(said_count(), 0, "a message whose file is not known to be there as it was is not said: it would not be known to be the message");
        assert_eq!(held(&view, cx), Some(Held::Model), "and it stays held, with its files, for the person to say or to edit");
        let said = all_notes(&terminal, cx);
        assert!(said.iter().any(|text| text.contains("spec.md") && text.ends_with("is not answering.")), "the Thread says which file is not answering: {said:?}");
        assert!(waited() - before < quick(), "and the press did not wait for a folder that is out: {:?}", waited() - before);
    })
    .unwrap();
    release.send(()).unwrap();
    until_back(&place);
    // The folder answers, and the files are as they were: the same press says the message, once, with both files.
    cx.update_window(handle, |_, _, cx| {
        let id = id_of(&view, cx);
        view.update(cx, |view, cx| view.later_say_now(&id, cx));
        let told = said_so();
        assert!(matches!(told.as_slice(), [chat::Input::Say { text, files }] if text == "read both" && files == &paths), "{told:?}");
        view.update(cx, |view, cx| view.later_say_now(&id, cx));
        assert_eq!(said_count(), 1, "a second press finds nothing");
        assert!(view.read(cx).later_item().is_none());
    })
    .unwrap();
}
