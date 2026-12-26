//! A draft whose file is in a folder that stops answering (a share that went away, a disk that does not wake): the keys and the frames of the window do not wait for it, nothing is said of the file that
//! the disk did not say, and the files that answer and the words of the draft are kept. The stand-in for the folder is a question that is out for the place that the look asks under and does not come back
//! (`stuck_disk::hold_out`); a window that reads the file all the same is the one that fails, so the files here are DELETED for real where the old read would have said so, and the guard must not take
//! the silence of the folder for that. A folder that has answered says what is there: a file that is gone is told gone, and the same files are put on again once the folder answers.
//! The card of a question that keeps its answer takes files the same way: the files put on it from a folder that does not answer are said so in the card's own line and the others stay, and the files kept
//! for a question that is come back to are all held and not waited for.
//! No agent runs, and nothing is sent that a test does not say.

use super::ask_attach::{asked, question};
use super::draft_stash::{key, on_a_link, write};
use super::format_keys::{field_with, press, undo};
use super::send_recovery::{all_notes, said_count, send_with};
use super::*;
use crate::stuck_disk::{PATIENCE, place_of};
use crate::testkit::stuck_disk::{WAITED_HERE, hold_out, until_back};
use std::time::Duration;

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

/// What goes along with the next message, by the name of each file.
fn row(cx: &mut TestAppContext, view: &Entity<ChatView>) -> Vec<String> {
    cx.update(|cx| view.read(cx).attached()).iter().map(|path| Path::new(path).file_name().map_or(path.clone(), |name| name.to_string_lossy().into_owned())).collect()
}

/// The window comes up again over the same keys of the same state folder (the first is left as it is, as a window that ends leaves it).
fn comes_up(cx: &mut TestAppContext) -> (WindowGuard, AnyWindowHandle, Entity<Terminal>, Entity<ChatView>) {
    forget_told();
    let (guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.sync(cx))).unwrap();
    (guard, handle, terminal, view)
}

/// The ids of what the card would offer in this window, oldest first.
fn cards(terminal: &Entity<Terminal>, view: &Entity<ChatView>, cx: &App) -> Vec<String> {
    let now = view.read(cx).who_now(cx);
    terminal.read(cx).sends_for_test().offered(&now).into_iter().map(|sent| sent.trace.id.clone()).collect()
}

#[gpui_kit::test]
fn undo_puts_back_a_chip_whose_folder_does_not_answer_and_not_one_that_the_disk_says_is_gone(cx: &mut TestAppContext) {
    let (_guard, handle, view) = field_with(cx, "", 0..0);
    let (away, here) = two_folders("stall-undo");
    let (kept, lost) = (made(&here, "notes.md"), made(&away, "spec.md"));
    cx.update(|cx| view.update(cx, |view, cx| view.attach(&[kept.clone(), lost.clone()], cx)));
    // What was typed a moment ago is not the key that is pressed now: the field has been quiet for a while.
    crate::widgets::advance_clock(Duration::from_millis(400));
    press(cx, handle, "backspace");
    assert_eq!(row(cx, &view), ["notes.md"], "the last chip is off");
    // The file is gone for real, and its folder does not answer: nothing says so, and the key does not wait to hear.
    std::fs::remove_file(&lost).unwrap();
    let place = place_of("undo", &away);
    let release = hold_out(&place);
    let before = waited();
    undo(cx, handle);
    assert_eq!(row(cx, &view), ["notes.md", "spec.md"], "a folder that does not answer has not said that the file is gone: the chip is put back, where it stood");
    assert!(waited() - before < quick(), "and the key waited for none of it: {:?}", waited() - before);
    release.send(()).unwrap();
    until_back(&place);
    // The folder answers now, and says that there is no such file: the same chip, taken off again, is not put back.
    crate::widgets::advance_clock(Duration::from_millis(400));
    press(cx, handle, "backspace");
    assert_eq!(row(cx, &view), ["notes.md"]);
    undo(cx, handle);
    assert_eq!(row(cx, &view), ["notes.md"], "a folder that answers that the file is not there has deleted nothing of the person's, and the chip does not come back");
}

#[gpui_kit::test]
fn files_picked_from_a_folder_that_does_not_answer_say_so_and_the_others_go_on_and_come_when_it_answers(cx: &mut TestAppContext) {
    let (_guard, _handle, terminal, view) = chat_window(cx, true, Vec::new());
    let (away, here) = two_folders("stall-attach");
    let (first, silent, last) = (made(&here, "first.md"), made(&away, "spec.md"), made(&here, "last.md"));
    let place = place_of("attach", &away);
    let release = hold_out(&place);
    let before = waited();
    // The picked file is a real one that could be read at once, so a window that reads it all the same is the one that attaches it.
    cx.update(|cx| view.update(cx, |view, cx| view.attach(&[first.clone(), silent.clone(), last.clone()], cx)));
    assert_eq!(row(cx, &view), ["first.md", "last.md"], "the files that answer go along, the one before the silent file and the one after it");
    assert!(waited() - before < quick(), "and nothing waited for the folder that does not answer: {:?}", waited() - before);
    let said = cx.update(|cx| all_notes(&terminal, cx));
    assert!(said.iter().any(|text| text.contains("spec.md") && text.contains("took too long")), "the Thread says which file did not go, in the words that a read that took too long has: {said:?}");
    release.send(()).unwrap();
    until_back(&place);
    cx.run_until_parked();
    assert_eq!(row(cx, &view), ["first.md", "last.md"], "an answer that comes late puts nothing on the row by itself");
    // The folder answers: the same file is picked again, and goes along.
    cx.update(|cx| view.update(cx, |view, cx| view.attach(std::slice::from_ref(&silent), cx)));
    assert_eq!(row(cx, &view), ["first.md", "last.md", "spec.md"], "the file goes along once the folder has answered");
}

#[gpui_kit::test]
fn a_draft_that_was_put_aside_comes_back_with_the_file_whose_folder_does_not_answer_and_not_with_one_that_the_disk_says_is_gone(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = on_a_link(cx, "Claude Code", true);
    let (away, here) = two_folders("stall-stash");
    let (fine, silent, gone) = (made(&here, "fine.md"), made(&away, "spec.md"), made(&here, "gone.md"));
    cx.update(|cx| view.update(cx, |view, cx| view.attach(&[fine.clone(), silent.clone(), gone.clone()], cx)));
    write(cx, handle, &view, "the long thought");
    key(cx, handle, "ctrl-s");
    assert!(row(cx, &view).is_empty(), "the files are aside with the words");
    // Both files are deleted for real; the folder of one of them does not answer, and the folder of the other says that it is not there.
    std::fs::remove_file(&silent).unwrap();
    std::fs::remove_file(&gone).unwrap();
    let place = place_of("attach", &away);
    let release = hold_out(&place);
    let before = waited();
    key(cx, handle, "ctrl-s");
    assert_eq!(row(cx, &view), ["fine.md", "spec.md"], "the file that answers is put back, so is the one that the disk did not say anything of, and the one that the disk says is gone is not");
    assert_eq!(cx.update(|cx| view.read(cx).draft(cx)), "the long thought", "and the words are as they were");
    assert!(waited() - before < quick(), "and nothing waited for the folder that does not answer: {:?}", waited() - before);
    let told = cx.update(|cx| all_notes(&terminal, cx));
    assert_eq!(told.iter().filter(|text| text.contains("gone.md")).count(), 1, "the file that is gone is told, once: {told:?}");
    assert!(!told.iter().any(|text| text.contains("spec.md")), "and nothing is said of the file that the disk did not say anything of: {told:?}");
    release.send(()).unwrap();
    until_back(&place);
}

#[gpui_kit::test]
fn a_message_whose_file_is_in_a_folder_that_does_not_answer_is_not_said_again_and_holds_no_frame_until_the_folder_answers(cx: &mut TestAppContext) {
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir("stall-card");
    let (away, here) = two_folders("stall-card");
    let (silent, fine) = (made(&away, "spec.md"), made(&here, "notes.md"));
    {
        let (_guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
        cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| send_with(view, "look at these", &[&silent, &fine], window, cx))).unwrap();
        cx.update(|cx| super::send_recovery::line_says(&terminal, super::send_recovery::followed(&terminal, cx)[0], crate::session::Outcome::NotSent, cx));
    }
    let (_guard, handle, terminal, view) = comes_up(cx);
    assert_eq!(cx.update(|cx| cards(&terminal, &view, cx)).len(), 1, "the window that ended left a card");
    // The folder of one file stops answering (the file is a real one, so a press that reads it all the same is the one that says the words again).
    let (frame, press) = (place_of("unsent", &away), place_of("unsent-asked", &away));
    let (frame_out, press_out) = (hold_out(&frame), hold_out(&press));
    cx.update_window(handle, |_, window, cx| {
        let id = cards(&terminal, &view, cx)[0].clone();
        let before = waited();
        assert!(view.update(cx, |view, cx| view.unsent_strip(false, cx)).is_some(), "the card is drawn");
        assert!(waited() - before < quick(), "a frame that draws it waited for none of the folder that does not answer: {:?}", waited() - before);
        view.update(cx, |view, cx| view.unsent_say_again(&id, window, cx));
        assert_eq!(said_count(), 0, "a message whose file is not known to be there as it was is not said again: it would not be known to be the message");
        assert_eq!(cards(&terminal, &view, cx).len(), 1, "and the card stays");
        let said = all_notes(&terminal, cx);
        assert!(said.iter().any(|text| text.contains("spec.md") && text.ends_with("is not answering.")), "the Thread says which file is not answering: {said:?}");
    })
    .unwrap();
    frame_out.send(()).unwrap();
    press_out.send(()).unwrap();
    until_back(&frame);
    until_back(&press);
    // The folder answers, and the file is as it was: the same press says the words once.
    cx.update_window(handle, |_, window, cx| {
        let id = cards(&terminal, &view, cx)[0].clone();
        view.update(cx, |view, cx| view.unsent_say_again(&id, window, cx));
        assert_eq!(said_count(), 1, "once the folder has answered the words are said again, once");
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_message_whose_other_file_is_gone_is_still_not_said_again_once_the_folder_that_did_not_answer_has(cx: &mut TestAppContext) {
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir("stall-gone");
    let (away, here) = two_folders("stall-gone");
    let (kept, lost) = (made(&away, "spec.md"), made(&here, "notes.md"));
    {
        let (_guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
        cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| send_with(view, "look at these", &[&kept, &lost], window, cx))).unwrap();
        cx.update(|cx| super::send_recovery::line_says(&terminal, super::send_recovery::followed(&terminal, cx)[0], crate::session::Outcome::NotSent, cx));
    }
    std::fs::remove_file(&lost).unwrap();
    let (_guard, handle, terminal, view) = comes_up(cx);
    // The other folder does not answer, and the file in the folder that does is gone: the press stops for what it knows, and says which file is not answering.
    let place = place_of("unsent-asked", &away);
    let release = hold_out(&place);
    cx.update_window(handle, |_, window, cx| {
        let id = cards(&terminal, &view, cx)[0].clone();
        view.update(cx, |view, cx| view.unsent_say_again(&id, window, cx));
        assert_eq!(said_count(), 0, "nothing is said again");
        let said = all_notes(&terminal, cx);
        assert!(said.iter().any(|text| text.contains("spec.md") && text.ends_with("is not answering.")), "{said:?}");
    })
    .unwrap();
    release.send(()).unwrap();
    until_back(&place);
    // The folder answers: the file that is there is fine, and the one that is gone is what the card says it is: a file that is gone, which no silence has taken the place of.
    cx.update_window(handle, |_, window, cx| {
        let id = cards(&terminal, &view, cx)[0].clone();
        view.update(cx, |view, cx| view.unsent_say_again(&id, window, cx));
        assert_eq!(said_count(), 0, "a message whose file is gone is not said again, as it never was");
        assert_eq!(cards(&terminal, &view, cx).len(), 1, "and the card stays");
    })
    .unwrap();
}

#[test]
fn copied_pictures_in_a_folder_that_does_not_answer_stay_their_paths_and_nothing_waits_for_them() {
    let (away, here) = two_folders("stall-paste");
    let (silent, fine) = (made(&away, "shot.png"), made(&here, "photo.png"));
    let place = place_of("paste", &away);
    let release = hold_out(&place);
    let before = waited();
    let (pictures, words) = crate::chat_ui::paste_files::sort(vec![silent.clone(), fine.clone()]);
    assert_eq!((pictures, words), (vec![fine.clone()], vec![silent.clone()]), "the picture that is there goes along, and the one in the folder that does not answer stays its path in the words");
    assert!(waited() - before < quick(), "and nothing waited for that folder: {:?}", waited() - before);
    release.send(()).unwrap();
    until_back(&place);
    let (pictures, words) = crate::chat_ui::paste_files::sort(vec![silent.clone(), fine.clone()]);
    assert_eq!((pictures, words), (vec![silent, fine], Vec::<PathBuf>::new()), "once the folder has answered both go along");
}

/// The files on the card of the question, each as it is kept: by its path, as two files may have one name.
fn on_the_card(cx: &mut TestAppContext, view: &Entity<ChatView>) -> Vec<String> {
    cx.update(|cx| view.read(cx).ask.files.paths())
}

/// What the card says next to its field of the files that were refused.
fn card_line(cx: &mut TestAppContext, view: &Entity<ChatView>) -> Option<String> {
    cx.update(|cx| view.read(cx).ask.files.said().map(str::to_string))
}

/// The path as the card keeps it, and as the program is told it.
fn kept_as(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

#[gpui_kit::test]
fn files_put_on_the_card_of_a_question_from_a_folder_that_does_not_answer_are_refused_in_its_line_and_the_picture_of_the_same_name_that_answers_is_kept_and_the_other_comes_when_it_answers(cx: &mut TestAppContext) {
    let (away, here) = two_folders("stall-card");
    // Two pictures of one name in two folders: the path tells them apart. The one in the folder that does not answer is the first of the two that are put on.
    let (far, near) = (made(&away, "shot.png"), made(&here, "shot.png"));
    let (_guard, _handle, _terminal, view) = asked(cx, question(true, true, None));
    let place = place_of("attach", &away);
    let release = hold_out(&place);
    let before = waited();
    // Both are real files that could be read at once, so a card that reads them all the same is the one that holds the far one.
    cx.update(|cx| view.update(cx, |view, cx| view.ask_attach(&[far.clone(), near.clone()], cx)));
    assert_eq!(on_the_card(cx, &view), [kept_as(&near)], "the picture that answers is kept at its own path, and the one in the folder that does not answer is not put in its place");
    assert_eq!(card_line(cx, &view).as_deref(), Some("shot.png was not attached: it took too long"), "the card says which file did not go, in the words that a read that took too long has");
    assert!(waited() - before < quick(), "and nothing waited for the folder that does not answer: {:?}", waited() - before);
    assert!(said_so().is_empty(), "nothing is told while the files are only chosen: {:?}", said_so());
    release.send(()).unwrap();
    until_back(&place);
    cx.run_until_parked();
    assert_eq!(on_the_card(cx, &view), [kept_as(&near)], "an answer that comes late puts nothing on the card by itself");
    // The folder answers: the same picture is put on again, and is the second of the two, each at its own path.
    cx.update(|cx| view.update(cx, |view, cx| view.ask_attach(std::slice::from_ref(&far), cx)));
    assert_eq!(on_the_card(cx, &view), [kept_as(&near), kept_as(&far)], "the picture goes with the answer once the folder has answered, and the one that went before it stays first");
    assert_eq!(card_line(cx, &view), None, "and nothing is said of it");
}

#[test]
fn the_files_kept_for_a_question_that_is_come_back_to_are_all_held_and_nothing_waits_for_the_folder_that_does_not_answer() {
    let (away, here) = two_folders("stall-kept");
    // Two pictures of one name that the program kept for the question, the first in the folder that stops answering.
    let (far, near) = (made(&away, "shot.png"), made(&here, "shot.png"));
    let kept = vec![kept_as(&far), kept_as(&near)];
    let place = place_of("attach", &away);
    let release = hold_out(&place);
    let before = waited();
    // A key or a frame sets the card up again with them (`ask_sync`), and each is looked at once more.
    let card = crate::chat_ui::ask_files::AskFiles::seeded(&kept);
    assert_eq!(card.paths(), kept, "both are held, in the order that the program kept them, each at its own path: a folder that does not answer is no reason to let go of a file");
    assert!(waited() - before < quick(), "and nothing waited for that folder: {:?}", waited() - before);
    release.send(()).unwrap();
    until_back(&place);
}
