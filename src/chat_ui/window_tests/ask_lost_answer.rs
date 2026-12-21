//! A question that went away while the words of its answer were being written (b2079): the agent took it back, the turn was ended or the
//! window was told it was answered elsewhere. Until now the card went and its field was wiped; now one quiet line stands over the Thread's
//! field with the words kept and two buttons. `Restore answer` puts the words into the field and sends nothing, `Dismiss` lets them go.
//! Never for a secret, never after the person's own Stop or own answer, and never when there were no words.
//!
//! The line is the only place that still holds the files that were attached to the card, so `Restore answer` lets go of the answer only once the field holds it: where a file is in a folder that does not answer, or the
//! files of the field leave no room for them, the press is turned away with nothing changed and the Thread says why, and the press after the folder is back (or room is made) brings the words once and every file. The
//! stand-in for the folder is a question that is out for the place that attaching asks under (`stuck_disk::hold_out`); the files are real ones that could be read at once, so a window that attaches them all the same is
//! the one that fails. No agent runs, and nothing is sent.

use super::ask_attach::{asked, file_of, question};
use super::later_edit_stall::{made, path_text, quick, said_silent, two_folders, waited};
use super::send_recovery::all_notes;
use super::*;
use crate::chat_ui::ask_card::Act;
use crate::stuck_disk::place_of;
use crate::testkit::stuck_disk::{hold_out, until_back};

/// Words typed in the row for words of the card that is up, as the input method types them.
fn type_into_card(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, words: &str) {
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| view.ask.field.update(cx, |field, cx| field.type_text(words, window, cx)));
    })
    .unwrap();
}

/// The agent lets the question go unanswered (its turn went on or it ended): the window is told and the card is synced.
fn goes_away(cx: &mut TestAppContext, handle: AnyWindowHandle, terminal: &Entity<Terminal>, view: &Entity<ChatView>) {
    cx.update_window(handle, |_, window, cx| {
        terminal.update(cx, |terminal, cx| terminal.hears(&[Event::Answered { id: 31, label: None, ok: false }], cx));
        view.update(cx, |view, cx| view.ask_sync(window, cx));
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_question_that_goes_away_gives_the_words_back_in_one_quiet_line_and_restore_puts_them_in_the_field_and_sends_nothing(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = asked(cx, question(true, true, None));
    type_into_card(cx, handle, &view, "fast enough for us");
    goes_away(cx, handle, &terminal, &view);
    cx.update_window(handle, |_, window, cx| {
        let boxes = drawn_at(window, cx, 900.0);
        assert!(boxes.contains_key("chat-ask-lost"), "the line that says the question is gone: {:?}", names_with(&boxes, "chat-ask"));
        assert!(boxes.contains_key("chat-ask-lost-restore"), "its first button: {:?}", names_with(&boxes, "chat-ask-lost"));
        assert!(boxes.contains_key("chat-ask-lost-dismiss"), "its second button: {:?}", names_with(&boxes, "chat-ask-lost"));
        assert!(!boxes.contains_key("chat-ask-1-0"), "the card itself is gone");
        assert_eq!(view.read(cx).draft(cx), "", "the words are held by the line, not put in the field behind the person's back");
        assert_eq!(view.read(cx).ask.field.read(cx).text(), "", "the card's own field is empty again");
        let line = boxes["chat-ask-lost"];
        let field = boxes["chat-field"];
        assert!(line.1 + line.3 <= field.1 + 1.0, "the line stands over the field: line {line:?}, field {field:?}");
        forget_told();
        click_on(window, cx, "chat-ask-lost-restore");
        assert_eq!(view.read(cx).draft(cx), "fast enough for us", "the words are in the field");
        assert!(said_so().is_empty(), "nothing was sent: {:?}", said_so());
        let boxes = drawn_again(window, cx);
        assert!(!boxes.contains_key("chat-ask-lost"), "the line goes with its button: {:?}", names_with(&boxes, "chat-ask"));
    })
    .unwrap();
}

#[gpui_kit::test]
fn dismiss_lets_the_words_go_and_puts_nothing_in_the_field(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = asked(cx, question(true, true, None));
    type_into_card(cx, handle, &view, "never mind");
    goes_away(cx, handle, &terminal, &view);
    cx.update_window(handle, |_, window, cx| {
        drawn_at(window, cx, 900.0);
        click_on(window, cx, "chat-ask-lost-dismiss");
        let boxes = drawn_again(window, cx);
        assert!(!boxes.contains_key("chat-ask-lost"), "the line is gone: {:?}", names_with(&boxes, "chat-ask"));
        assert_eq!(view.read(cx).draft(cx), "", "and the words with it");
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_restore_adds_to_words_that_are_in_the_field_already_and_never_drops_them(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = asked(cx, question(true, true, None));
    type_into_card(cx, handle, &view, "the answer");
    goes_away(cx, handle, &terminal, &view);
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| view.composer.update(cx, |input, cx| input.set_value("something else", window, cx)));
        drawn_at(window, cx, 900.0);
        click_on(window, cx, "chat-ask-lost-restore");
        let draft = view.read(cx).draft(cx);
        assert!(draft.contains("something else") && draft.contains("the answer"), "both are in the field: {draft:?}");
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_question_that_went_with_no_words_written_leaves_no_line(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = asked(cx, question(true, true, None));
    goes_away(cx, handle, &terminal, &view);
    cx.update_window(handle, |_, window, cx| {
        let boxes = drawn_at(window, cx, 900.0);
        assert!(!boxes.contains_key("chat-ask-lost"), "nothing to give back: {:?}", names_with(&boxes, "chat-ask"));
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_blank_that_was_typed_is_no_words(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = asked(cx, question(true, true, None));
    type_into_card(cx, handle, &view, "   ");
    goes_away(cx, handle, &terminal, &view);
    cx.update_window(handle, |_, window, cx| {
        let boxes = drawn_at(window, cx, 900.0);
        assert!(!boxes.contains_key("chat-ask-lost"), "{:?}", names_with(&boxes, "chat-ask"));
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_secret_that_was_typed_is_never_given_back(cx: &mut TestAppContext) {
    let secret = Event::Ask {
        id: 31,
        what: AskKind::Question,
        title: "Token for the registry".into(),
        details: vec![],
        offers: vec![],
        shape: chat::Shape { secret: true, free: Some("Token".into()), kept: true, ..chat::Shape::default() },
    };
    let (_guard, handle, terminal, view) = asked(cx, secret);
    type_into_card(cx, handle, &view, "hunter2-not-a-real-one");
    goes_away(cx, handle, &terminal, &view);
    cx.update_window(handle, |_, window, cx| {
        let boxes = drawn_at(window, cx, 900.0);
        assert!(!boxes.contains_key("chat-ask-lost"), "no line for a secret: {:?}", names_with(&boxes, "chat-ask"));
        assert_eq!(view.read(cx).draft(cx), "", "and none in the field");
        assert_eq!(view.read(cx).ask.field.read(cx).text(), "", "the card's own line is wiped");
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_persons_own_stop_gives_nothing_back(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = asked(cx, question(true, true, None));
    type_into_card(cx, handle, &view, "half an answer");
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.stop_for_test(cx))).unwrap();
    goes_away(cx, handle, &terminal, &view);
    cx.update_window(handle, |_, window, cx| {
        let boxes = drawn_at(window, cx, 900.0);
        assert!(!boxes.contains_key("chat-ask-lost"), "he stopped it himself: {:?}", names_with(&boxes, "chat-ask"));
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_question_that_the_person_answered_leaves_no_line_when_the_agent_closes_it(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = asked(cx, question(true, true, None));
    type_into_card(cx, handle, &view, "the right one, thanks");
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.ask_act(Act::Send, window, cx))).unwrap();
    cx.update_window(handle, |_, window, cx| {
        terminal.update(cx, |terminal, cx| terminal.hears(&[Event::Answered { id: 31, label: Some("the right one, thanks".into()), ok: true }], cx));
        view.update(cx, |view, cx| view.ask_sync(window, cx));
        let boxes = drawn_at(window, cx, 900.0);
        assert!(!boxes.contains_key("chat-ask-lost"), "it was answered: {:?}", names_with(&boxes, "chat-ask"));
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_files_that_went_with_the_words_come_back_on_the_field_with_restore_and_nothing_is_sent(cx: &mut TestAppContext) {
    let dir = crate::testkit::scratch::fresh("ask-lost-files");
    let (first, second) = (file_of(&dir, "left.png", 4), file_of(&dir, "right.png", 8));
    let (_guard, handle, terminal, view) = asked(cx, question(true, true, None));
    type_into_card(cx, handle, &view, "the left one, as in these two");
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.ask_attach(&[first.clone(), second.clone()], cx))).unwrap();
    goes_away(cx, handle, &terminal, &view);
    cx.update_window(handle, |_, window, cx| {
        let boxes = drawn_at(window, cx, 900.0);
        assert!(boxes.contains_key("chat-ask-lost"), "the line that says the question is gone: {:?}", names_with(&boxes, "chat-ask"));
        assert!(view.read(cx).attached().is_empty(), "the files are held by the line, not put on the field behind the person's back");
        forget_told();
        click_on(window, cx, "chat-ask-lost-restore");
        assert_eq!(view.read(cx).draft(cx), "the left one, as in these two", "the words are in the field");
        let want: Vec<String> = [&first, &second].iter().map(|path| path.to_string_lossy().into_owned()).collect();
        assert_eq!(view.read(cx).attached(), want, "and the files are on the field, in the order they were attached");
        assert!(said_so().is_empty(), "nothing was sent: {:?}", said_so());
        let boxes = drawn_again(window, cx);
        assert!(!boxes.contains_key("chat-ask-lost"), "the line goes with its button: {:?}", names_with(&boxes, "chat-ask"));
    })
    .unwrap();
}

#[gpui_kit::test]
fn an_answer_that_was_only_files_is_kept_for_the_line_too_and_restore_puts_the_file_on_the_field(cx: &mut TestAppContext) {
    let dir = crate::testkit::scratch::fresh("ask-lost-files-alone");
    let only = file_of(&dir, "shot.png", 4);
    let (_guard, handle, terminal, view) = asked(cx, question(true, true, None));
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.ask_attach(std::slice::from_ref(&only), cx))).unwrap();
    goes_away(cx, handle, &terminal, &view);
    cx.update_window(handle, |_, window, cx| {
        let boxes = drawn_at(window, cx, 900.0);
        assert!(boxes.contains_key("chat-ask-lost"), "a file is an answer too: {:?}", names_with(&boxes, "chat-ask"));
        click_on(window, cx, "chat-ask-lost-restore");
        assert_eq!(view.read(cx).attached(), [only.to_string_lossy().into_owned()], "the file is on the field");
        assert_eq!(view.read(cx).draft(cx), "", "no words were written, and none are put in the field");
    })
    .unwrap();
}

#[gpui_kit::test]
fn dismiss_lets_the_files_go_with_the_words(cx: &mut TestAppContext) {
    let dir = crate::testkit::scratch::fresh("ask-lost-files-dismissed");
    let only = file_of(&dir, "shot.png", 4);
    let (_guard, handle, terminal, view) = asked(cx, question(true, true, None));
    type_into_card(cx, handle, &view, "never mind");
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.ask_attach(std::slice::from_ref(&only), cx))).unwrap();
    goes_away(cx, handle, &terminal, &view);
    cx.update_window(handle, |_, window, cx| {
        drawn_at(window, cx, 900.0);
        click_on(window, cx, "chat-ask-lost-dismiss");
        let boxes = drawn_again(window, cx);
        assert!(!boxes.contains_key("chat-ask-lost"), "{:?}", names_with(&boxes, "chat-ask"));
        assert!(view.read(cx).attached().is_empty(), "the files are let go with the line");
        assert_eq!(view.read(cx).draft(cx), "");
    })
    .unwrap();
}

/// A question that took `words` and `files` with it when it went: the words are typed in the row for words of its card, the files are attached to it in the order given, and the agent lets it go.
fn went_with(cx: &mut TestAppContext, words: &str, files: &[PathBuf]) -> (WindowGuard, AnyWindowHandle, Entity<Terminal>, Entity<ChatView>) {
    let (guard, handle, terminal, view) = asked(cx, question(true, true, None));
    if !words.is_empty() {
        type_into_card(cx, handle, &view, words);
    }
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.ask_attach(files, cx))).unwrap();
    goes_away(cx, handle, &terminal, &view);
    (guard, handle, terminal, view)
}

/// What the line over the field holds now: the words, and the files in the order they were attached.
fn on_the_line(view: &Entity<ChatView>, cx: &App) -> Option<(String, Vec<String>)> {
    view.read(cx).ask.lost.as_ref().map(|lost| {
        let (words, files) = lost.held();
        (words.to_string(), files.to_vec())
    })
}

/// A file of the answer is in a folder that stops answering after the question went: `Restore answer` is turned away with the file named and changes nothing (not the field, not its files), the line keeps the words and
/// every file, and the press after the folder is back puts the words once and every file, in the order of the card.
#[gpui_kit::test]
fn a_restore_with_a_file_in_a_folder_that_does_not_answer_changes_nothing_and_the_press_when_it_is_back_brings_all_of_it_once(cx: &mut TestAppContext) {
    let (away, here) = two_folders("ask-lost-stall");
    let (first, silent, last) = (made(&here, "first.md"), made(&away, "spec.md"), made(&here, "last.md"));
    let paths = [path_text(&first), path_text(&silent), path_text(&last)];
    let (_guard, handle, terminal, view) = went_with(cx, "all three, as asked", &[first.clone(), silent.clone(), last.clone()]);
    // The folder of one file stops answering: the line is the only place that still holds the file.
    let place = place_of("attach", &away);
    let release = hold_out(&place);
    cx.update_window(handle, |_, window, cx| {
        drawn_at(window, cx, 900.0);
        forget_told();
        let before = waited();
        click_on(window, cx, "chat-ask-lost-restore");
        assert!(waited() - before < quick(), "the press waited for none of the folder that does not answer: {:?}", waited() - before);
        assert_eq!(view.read(cx).draft(cx), "", "no word of the answer came into the field");
        assert!(view.read(cx).attached().is_empty(), "and none of its files: the ones that answer were not put on without the one that does not");
        assert_eq!(said_silent(&terminal, "spec.md", cx), 1, "the Thread says which file is not answering: {:?}", all_notes(&terminal, cx));
        assert_eq!(on_the_line(&view, cx), Some(("all three, as asked".to_string(), paths.to_vec())), "the line keeps the words and every file, in their order");
        let boxes = drawn_again(window, cx);
        assert!(boxes.contains_key("chat-ask-lost"), "and it is still over the field: {:?}", names_with(&boxes, "chat-ask"));
        // A press while the folder is still out is turned away in the same way.
        click_on(window, cx, "chat-ask-lost-restore");
        assert_eq!(view.read(cx).draft(cx), "");
        assert!(view.read(cx).attached().is_empty());
        // ChatLog::say_here keeps consecutive identical refusals in one note. A second press leaves the whole answer on the line, in the same order.
        assert_eq!(said_silent(&terminal, "spec.md", cx), 1, "the same refusal stays one note: {:?}", all_notes(&terminal, cx));
        assert_eq!(on_the_line(&view, cx), Some(("all three, as asked".to_string(), paths.to_vec())), "a retry keeps every word and file");
        assert!(said_so().is_empty(), "nothing was sent: {:?}", said_so());
    })
    .unwrap();
    release.send(()).unwrap();
    until_back(&place);
    // The folder answers: the same press puts the words once and every file, the one that did not answer where it stood.
    cx.update_window(handle, |_, window, cx| {
        drawn_again(window, cx);
        click_on(window, cx, "chat-ask-lost-restore");
        assert_eq!(view.read(cx).draft(cx), "all three, as asked", "the words come once");
        assert_eq!(view.read(cx).attached(), paths, "and every file, in the order they were attached to the card");
        assert!(on_the_line(&view, cx).is_none(), "the line lets go now that the field holds the answer");
        assert_eq!(said_silent(&terminal, "spec.md", cx), 1, "nothing more was said of the file");
        let boxes = drawn_again(window, cx);
        assert!(!boxes.contains_key("chat-ask-lost"), "{:?}", names_with(&boxes, "chat-ask"));
        assert!(said_so().is_empty(), "nothing was sent: {:?}", said_so());
    })
    .unwrap();
}

/// Words and a file of the person's own stand in the field when the press comes, and a file of the answer is in a folder that does not answer: the press is turned away and the field is as it was, with no part of the
/// answer beside it; the press after the folder is back puts the answer after what was written, once, and its files after the person's own.
#[gpui_kit::test]
fn a_restore_onto_a_draft_with_words_and_a_file_leaves_the_draft_as_it_was_while_a_folder_is_out_and_adds_to_it_once_when_it_is_back(cx: &mut TestAppContext) {
    let (away, here) = two_folders("ask-lost-draft");
    let (mine, silent, fine) = (made(&here, "mine.md"), made(&away, "spec.md"), made(&here, "notes.md"));
    let (mine_path, went) = (path_text(&mine), [path_text(&silent), path_text(&fine)]);
    let (_guard, handle, terminal, view) = went_with(cx, "the answer", &[silent.clone(), fine.clone()]);
    cx.update_window(handle, |_, window, cx| {
        // The person went on writing, with a file of their own.
        view.update(cx, |view, cx| {
            view.attach(std::slice::from_ref(&mine), cx);
            view.composer.update(cx, |input, cx| input.set_value("something else", window, cx));
        });
    })
    .unwrap();
    let place = place_of("attach", &away);
    let release = hold_out(&place);
    cx.update_window(handle, |_, window, cx| {
        drawn_at(window, cx, 900.0);
        click_on(window, cx, "chat-ask-lost-restore");
        assert_eq!(view.read(cx).draft(cx), "something else", "the person's words are as they were, with no part of the answer beside them");
        assert_eq!(view.read(cx).attached(), [mine_path.clone()], "and so are their files");
        assert_eq!(said_silent(&terminal, "spec.md", cx), 1, "the Thread says which file is not answering: {:?}", all_notes(&terminal, cx));
        assert_eq!(on_the_line(&view, cx), Some(("the answer".to_string(), went.to_vec())), "the line keeps the answer, whole");
    })
    .unwrap();
    release.send(()).unwrap();
    until_back(&place);
    cx.update_window(handle, |_, window, cx| {
        drawn_again(window, cx);
        click_on(window, cx, "chat-ask-lost-restore");
        assert_eq!(view.read(cx).draft(cx), "something else\n\nthe answer", "the answer comes once, after what was written");
        let mut all = vec![mine_path.clone()];
        all.extend(went.iter().cloned());
        assert_eq!(view.read(cx).attached(), all, "its files stand after the person's own, each once");
        assert!(on_the_line(&view, cx).is_none(), "the line lets go");
        assert_eq!(said_silent(&terminal, "spec.md", cx), 1, "nothing more was said of the file");
    })
    .unwrap();
}

/// The field holds so many files that the ones of the answer have no room (`MOST_FILES`): the press is turned away in the same way, the Thread says so once and the line keeps the answer; where room is made the same
/// press brings the words and every file, once, after the files that stood in the field.
#[gpui_kit::test]
fn a_restore_where_the_files_of_the_field_leave_no_room_for_the_ones_of_the_answer_changes_nothing_and_brings_all_of_it_once_there_is_room(cx: &mut TestAppContext) {
    let (_away, here) = two_folders("ask-lost-room");
    let (left, right) = (made(&here, "left.md"), made(&here, "right.md"));
    let own: Vec<PathBuf> = (0..MOST_FILES - 1).map(|n| made(&here, &format!("own-{n}.md"))).collect();
    let own_paths: Vec<String> = own.iter().map(|file| path_text(file)).collect();
    let (_guard, handle, terminal, view) = went_with(cx, "both of these", &[left.clone(), right.clone()]);
    cx.update_window(handle, |_, window, cx| {
        // The field holds one file short of the most that a message carries, and a thought of its own.
        view.update(cx, |view, cx| {
            view.attach(&own, cx);
            view.composer.update(cx, |input, cx| input.set_value("another thought", window, cx));
        });
        assert_eq!(view.read(cx).attached(), own_paths, "the field holds its own files");
        drawn_at(window, cx, 900.0);
        let notes = all_notes(&terminal, cx).len();
        click_on(window, cx, "chat-ask-lost-restore");
        assert_eq!(view.read(cx).draft(cx), "another thought", "no word of the answer came into the field");
        assert_eq!(view.read(cx).attached(), own_paths, "and none of its files: the one that would have had room was not put on without the one that would not");
        assert_eq!(all_notes(&terminal, cx).len(), notes + 1, "the Thread says so once: {:?}", all_notes(&terminal, cx));
        assert_eq!(on_the_line(&view, cx), Some(("both of these".to_string(), vec![path_text(&left), path_text(&right)])), "the line keeps the answer, whole");
        assert!(said_so().is_empty(), "nothing was sent: {:?}", said_so());
        // A file is taken off the field: there is room for the two of the answer now, and the same press brings them.
        view.update(cx, |view, cx| view.detach(0, cx));
        drawn_again(window, cx);
        click_on(window, cx, "chat-ask-lost-restore");
        assert_eq!(view.read(cx).draft(cx), "another thought\n\nboth of these", "the answer comes once, after what was written");
        let mut all = own_paths[1..].to_vec();
        all.extend([path_text(&left), path_text(&right)]);
        assert_eq!(view.read(cx).attached(), all, "every file of the answer, after the ones that stood in the field");
        assert!(on_the_line(&view, cx).is_none(), "the line lets go");
        assert_eq!(all_notes(&terminal, cx).len(), notes + 1, "nothing more was said");
    })
    .unwrap();
}

/// A file that is on the field already is the field's own and is not put on again, and a press that comes after the answer is in the field, as the second click of a double click does before the line is drawn
/// again, finds no line and changes nothing: the words are in the field once and each file once.
#[gpui_kit::test]
fn a_restore_puts_no_file_on_the_field_twice_and_a_second_press_finds_nothing_to_restore(cx: &mut TestAppContext) {
    let dir = crate::testkit::scratch::fresh("ask-lost-twice");
    let (left, right) = (file_of(&dir, "left.png", 4), file_of(&dir, "right.png", 8));
    let (left_path, right_path) = (path_text(&left), path_text(&right));
    let (_guard, handle, terminal, view) = went_with(cx, "the left one, as in these two", &[left.clone(), right.clone()]);
    cx.update_window(handle, |_, window, cx| {
        // The person attached one of the two to their own message in the meantime.
        view.update(cx, |view, cx| view.attach(std::slice::from_ref(&right), cx));
        drawn_at(window, cx, 900.0);
        click_on(window, cx, "chat-ask-lost-restore");
        assert_eq!(view.read(cx).attached(), [right_path.clone(), left_path.clone()], "each file once: the one that stood there, and the one that came");
        assert_eq!(view.read(cx).draft(cx), "the left one, as in these two");
        assert!(on_the_line(&view, cx).is_none(), "the line lets go");
        let notes = all_notes(&terminal, cx).len();
        view.update(cx, |view, cx| view.lost_restore(window, cx));
        assert_eq!(view.read(cx).draft(cx), "the left one, as in these two", "the words are in the field once");
        assert_eq!(view.read(cx).attached(), [right_path, left_path], "and each file once");
        assert_eq!(all_notes(&terminal, cx).len(), notes, "and the Thread said nothing");
        let boxes = drawn_again(window, cx);
        assert!(!boxes.contains_key("chat-ask-lost-restore"), "{:?}", names_with(&boxes, "chat-ask"));
    })
    .unwrap();
}

/// A folder that answered when the press asked about the files and stops answering before attaching reads its file (the press asks first, `lost_restore`): attaching leaves the file out and says so, and the line keeps
/// that file alone, with no words, because the words are in the field already. The press after the folder is back brings the file and not the words again.
#[gpui_kit::test]
fn a_file_left_out_because_its_folder_stopped_answering_stays_on_the_line_alone_and_the_next_press_brings_it_without_the_words(cx: &mut TestAppContext) {
    let (away, here) = two_folders("ask-lost-late");
    let (first, silent, last) = (made(&here, "first.md"), made(&away, "spec.md"), made(&here, "last.md"));
    let (first_path, silent_path, last_path) = (path_text(&first), path_text(&silent), path_text(&last));
    let (_guard, handle, terminal, view) = went_with(cx, "all three, as asked", &[first.clone(), silent.clone(), last.clone()]);
    let place = place_of("attach", &away);
    let release = hold_out(&place);
    cx.update_window(handle, |_, window, cx| {
        // What the press does once it has asked about the files and every folder has answered.
        let lost = view.read(cx).ask.lost.clone().expect("the line holds the answer");
        view.update(cx, |view, cx| view.lost_hand_over(lost, window, cx));
        assert_eq!(view.read(cx).draft(cx), "all three, as asked", "the words came, once");
        assert_eq!(view.read(cx).attached(), [first_path.clone(), last_path.clone()], "and the files that answer");
        assert!(all_notes(&terminal, cx).iter().any(|note| note == "spec.md was not attached: it took too long"), "attaching says which file it left out: {:?}", all_notes(&terminal, cx));
        assert_eq!(on_the_line(&view, cx), Some((String::new(), vec![silent_path.clone()])), "the file that did not come stays on the line, alone: the words are in the field");
        let boxes = drawn_again(window, cx);
        assert!(boxes.contains_key("chat-ask-lost"), "and the line is still over the field: {:?}", names_with(&boxes, "chat-ask"));
    })
    .unwrap();
    release.send(()).unwrap();
    until_back(&place);
    cx.update_window(handle, |_, window, cx| {
        drawn_again(window, cx);
        click_on(window, cx, "chat-ask-lost-restore");
        assert_eq!(view.read(cx).draft(cx), "all three, as asked", "the words are not put in again");
        assert_eq!(view.read(cx).attached(), [first_path, last_path, silent_path], "the file joins the others");
        assert!(on_the_line(&view, cx).is_none(), "the line lets go");
    })
    .unwrap();
}

/// A file that is gone since is no folder that may answer later: it is told as attaching tells it, the rest comes and the line goes, as it did before the line held anything back for a folder that is out.
#[gpui_kit::test]
fn a_restore_leaves_out_a_file_that_is_gone_with_a_note_and_brings_the_rest_and_the_line_goes(cx: &mut TestAppContext) {
    let dir = crate::testkit::scratch::fresh("ask-lost-gone");
    let (gone, kept) = (file_of(&dir, "gone.md", 4), file_of(&dir, "kept.md", 4));
    let (_guard, handle, terminal, view) = went_with(cx, "these two", &[gone.clone(), kept.clone()]);
    std::fs::remove_file(&gone).unwrap();
    cx.update_window(handle, |_, window, cx| {
        drawn_at(window, cx, 900.0);
        click_on(window, cx, "chat-ask-lost-restore");
        assert_eq!(view.read(cx).draft(cx), "these two", "the words come");
        assert_eq!(view.read(cx).attached(), [path_text(&kept)], "and the file that is there");
        let told = all_notes(&terminal, cx);
        assert!(told.iter().any(|note| note.contains("gone.md") && note.contains("was not attached") && note.contains("it is not there")), "the file that is gone is named, with why: {told:?}");
        assert!(on_the_line(&view, cx).is_none(), "nothing that the person can mend is waiting, so the line lets go");
    })
    .unwrap();
}
