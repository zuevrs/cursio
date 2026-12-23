//! A draft that Control-S puts aside is the Thread's of every agent (`chat_ui::draft_stash`), and it shares nothing with the message that is written while it is aside: its words, its chips, where
//! its caret or its selection stood, its files and its offered pictures each stay where they are, a quick reply goes with its own files and none of the draft's, and the draft is in the field again,
//! as it was, once the reply is sent. A reply that the link did not take stays in the field and the draft in the slot; a reply that the line lost after it left comes back by the Up arrow in the
//! emptied field, never sooner and never by itself. No agent runs: what the window says to it is read from `said_so`, and the link is made to refuse on purpose (`link_rule`).

use std::cell::Cell;
use std::ops::Range;
use std::rc::Rc;

use super::draft_stash::{field, in_the_field, key, on_a_link, thread_of, write};
use super::edit_and_revert::drawn_at;
use super::link_rule;
use super::menus_and_slash::write_and_send;
use super::*;
use crate::chat::{Event, Goal, Input};
use crate::session::{Attempt, Outcome};

/// Words that no byte count can fake: two letters that are two bytes, a word of Cyrillic and a picture that is four.
const ODD: &str = "na\u{ef}ve \u{43c}\u{44b}\u{441}\u{43b}\u{44c} \u{1f642} end";

/// The place of the word of Cyrillic in `ODD` that a test selects, as bytes.
fn the_word() -> Range<usize> {
    let word = "\u{43c}\u{44b}\u{441}\u{43b}\u{44c}";
    let from = ODD.find(word).unwrap();
    from..from + word.len()
}

fn say(text: &str, files: &[&PathBuf]) -> Input {
    Input::Say { text: text.into(), files: paths(files) }
}

fn paths(files: &[&PathBuf]) -> Vec<String> {
    files.iter().map(|file| file.to_str().unwrap().to_string()).collect()
}

/// The words in the slot, none where nothing is put aside.
fn aside(cx: &mut TestAppContext, view: &Entity<ChatView>) -> Option<String> {
    cx.update(|cx| view.read(cx).stash.as_ref().map(|stash| stash.text.clone()))
}

/// The paths of the files in the slot.
fn aside_files(cx: &mut TestAppContext, view: &Entity<ChatView>) -> Vec<String> {
    cx.update(|cx| view.read(cx).stash.as_ref().map(|stash| stash.files.iter().map(|file| file.path.clone()).collect()).unwrap_or_default())
}

/// The paths of the pictures in the slot that were offered as their paths.
fn aside_offers(cx: &mut TestAppContext, view: &Entity<ChatView>) -> Vec<String> {
    cx.update(|cx| view.read(cx).stash.as_ref().map(|stash| stash.offers.clone()).unwrap_or_default())
}

/// The paths of the files that go along with what stands in the field.
fn attached(cx: &mut TestAppContext, view: &Entity<ChatView>) -> Vec<String> {
    cx.update(|cx| view.read(cx).attached())
}

/// Where the caret stands, or what is selected, as bytes of the words in the field.
fn selected(cx: &mut TestAppContext, view: &Entity<ChatView>) -> Range<usize> {
    cx.update(|cx| view.read(cx).composer.read(cx).selected_range())
}

/// The id of the card that the Thread is of.
fn card_of(cx: &mut TestAppContext, view: &Entity<ChatView>) -> Option<crate::vendors::VendorId> {
    cx.update(|cx| {
        let term = view.read(cx).terminal.read(cx);
        term.chat().and_then(|log| crate::chat_ui::live_line::card_of(log, term.chat_command())).map(|card| card.id)
    })
}

/// The notes of the window's own that the Thread holds, in order, quiet or red.
fn all_notes(terminal: &Entity<Terminal>, cx: &mut TestAppContext) -> Vec<String> {
    cx.update(|cx| {
        let log = terminal.read(cx).chat().expect("a conversation");
        log.items
            .iter()
            .filter_map(|item| match item {
                Item::Note { text, .. } => Some(text.clone()),
                _ => None,
            })
            .collect()
    })
}

/// Files on the disk of the folder of one test, with their names as their bodies.
fn files_in(dir: &Path, names: &[&str]) -> Vec<PathBuf> {
    names
        .iter()
        .map(|name| {
            let path = dir.join(name);
            std::fs::write(&path, name).unwrap();
            path
        })
        .collect()
}

/// The files go along with what is in the field now, as a person's drop or pick puts them there.
fn attach(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, files: &[PathBuf]) {
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.attach(files, cx))).unwrap();
}

/// The words are in the field with `range` selected, as a person's hand leaves them.
fn write_selecting(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, text: &str, range: Range<usize>) {
    write(cx, handle, view, text);
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.composer.update(cx, |input, cx| input.set_selected_range(range, cx)))).unwrap();
}

/// Whether the keyboard is in the field of the Thread.
fn keyboard_is_in_the_field(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>) -> bool {
    cx.update_window(handle, |_, window, cx| view.read(cx).focus.is_focused(window)).unwrap()
}

/// Whether the key was taken by the Thread when it asked (`stash_key` is what the action of the key calls).
fn taken(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>) -> bool {
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.stash_key(window, cx))).unwrap()
}

/// A link that takes every command while its switch is set and none while it is not.
fn link_you_can_break() -> (Rc<Cell<bool>>, impl Drop) {
    let switch = Rc::new(Cell::new(true));
    let rule = Rc::clone(&switch);
    (switch, link_rule::follow(move |_| rule.get()))
}

/// The messages that the pane follows, oldest first.
fn followed(terminal: &Entity<Terminal>, cx: &mut TestAppContext) -> Vec<Attempt> {
    cx.update(|cx| terminal.read(cx).sends_for_test().attempts())
}

/// What the line says became of the message of `attempt`.
fn line_says(terminal: &Entity<Terminal>, attempt: Attempt, outcome: Outcome, cx: &mut TestAppContext) {
    cx.update(|cx| terminal.update(cx, |terminal, cx| terminal.hears_the_line_say(attempt, outcome, cx)));
}

/// How many messages the window said to the agent since `forget_told`.
fn said_count() -> usize {
    said_so().iter().filter(|input| matches!(input, Input::Say { .. })).count()
}

// ---- the key is every agent's -------------------------------------------------------------------------------------------------------------------------------

#[gpui_kit::test]
fn the_thread_of_every_agent_puts_a_draft_aside_and_brings_it_back_with_its_words_and_its_selection_as_they_stood(cx: &mut TestAppContext) {
    for &id in crate::testkit::vendors::all() {
        let name = id.spec().display_name;
        let (_guard, handle, view) = in_the_field(cx, name);
        assert_eq!(card_of(cx, &view), Some(id), "{name}: the Thread is of the card that this case is for");
        assert!(!taken(cx, handle, &view), "{name}: nothing in the field and nothing aside, and the key is not taken");
        write_selecting(cx, handle, &view, ODD, the_word());
        key(cx, handle, "ctrl-s");
        assert_eq!(field(cx, &view), "", "{name}: the field is empty");
        assert_eq!(aside(cx, &view).as_deref(), Some(ODD), "{name}: and the words are in the slot");
        assert!(keyboard_is_in_the_field(cx, handle, &view), "{name}: the keyboard stays in the field");
        // What has to be said first is said alone, and the draft is in the field again with the word selected that was.
        cx.update_window(handle, |_, window, cx| write_and_send(&view, "first this", window, cx)).unwrap();
        cx.run_until_parked();
        assert_eq!(said_so(), [say("first this", &[])], "{name}: only the new message was said");
        assert_eq!(field(cx, &view), ODD, "{name}: the draft is back");
        assert_eq!(selected(cx, &view), the_word(), "{name}: with what was selected, selected");
        assert_eq!(aside(cx, &view), None, "{name}: and the slot is empty");
        // The key is the way back as well: it puts the draft aside again and, in the emptied field, brings it back.
        key(cx, handle, "ctrl-s");
        assert_eq!((field(cx, &view).as_str(), aside(cx, &view).as_deref()), ("", Some(ODD)), "{name}");
        key(cx, handle, "ctrl-s");
        assert_eq!((field(cx, &view).as_str(), selected(cx, &view)), (ODD, the_word()), "{name}: recalled by the key, as it stood");
        forget_told();
    }
}

#[gpui_kit::test]
fn a_caret_in_the_middle_of_a_draft_stays_there_and_a_second_draft_puts_the_caret_where_its_own_stood(cx: &mut TestAppContext) {
    let (_guard, handle, view) = in_the_field(cx, "Codex");
    write_selecting(cx, handle, &view, "one two three", 4..4);
    key(cx, handle, "ctrl-s");
    key(cx, handle, "ctrl-s");
    assert_eq!((field(cx, &view).as_str(), selected(cx, &view)), ("one two three", 4..4), "a caret that stood in the middle is not sent to the end");
    key(cx, handle, "ctrl-s");
    write_selecting(cx, handle, &view, "four five", 5..9);
    key(cx, handle, "ctrl-s");
    key(cx, handle, "ctrl-s");
    assert_eq!(field(cx, &view), "one two three\n\nfour five");
    let shift = "one two three\n\n".len();
    assert_eq!(selected(cx, &view), shift + 5..shift + 9, "the selection of the newer draft, as far on as the older words went");
}

// ---- a quick reply goes with its own files, and the draft keeps its own ---------------------------------------------------------------------------------------

/// A reply with a file of its own is told alone while a draft with its file is aside, in the Thread of the agent `who`; a link that does not take it leaves the reply and the draft where they
/// are, and once it does the press tells the reply once and the draft is back. One window for each agent, in a test of its own: the kit binds its keys again for every window that a test
/// opens, and a second window of one test would hear a press twice.
fn a_reply_goes_alone_and_a_failed_one_leaves_both_where_they_are(cx: &mut TestAppContext, who: &str) {
    let dir = crate::testkit::scratch::fresh("draft-aside-link");
    let draft_file = files_in(&dir, &["draft.txt"]).remove(0);
    let reply_file = files_in(&dir, &["reply.txt"]).remove(0);
    let (link, _link) = link_you_can_break();
    let (_guard, handle, terminal, view) = on_a_link(cx, who, false);
    assert!(card_of(cx, &view).is_some(), "{who}: a card of its own");
    attach(cx, handle, &view, std::slice::from_ref(&draft_file));
    write_selecting(cx, handle, &view, ODD, the_word());
    key(cx, handle, "ctrl-s");
    assert_eq!((field(cx, &view).as_str(), attached(cx, &view)), ("", Vec::<String>::new()), "{who}: the field and its files are empty");
    assert_eq!((aside(cx, &view).as_deref(), aside_files(cx, &view)), (Some(ODD), paths(&[&draft_file])), "{who}: the draft is in the slot with its file");

    // A reply with a file of its own, which the link does not take: both stay where they are.
    attach(cx, handle, &view, std::slice::from_ref(&reply_file));
    write(cx, handle, &view, "the quick reply");
    link.set(false);
    forget_told();
    key(cx, handle, "enter");
    assert_eq!(said_so(), [say("the quick reply", &[&reply_file])], "{who}: told with its own file and none of the draft's");
    assert_eq!((field(cx, &view).as_str(), attached(cx, &view)), ("the quick reply", paths(&[&reply_file])), "{who}: the reply is in the field with its file");
    assert_eq!((aside(cx, &view).as_deref(), aside_files(cx, &view)), (Some(ODD), paths(&[&draft_file])), "{who}: the draft is in the slot with its file");
    assert_eq!(cx.update(|cx| notes(&terminal, cx)), [NOT_SENT_RECONNECTING], "{who}: and the Thread says that it did not go");

    // The link is mended: nothing is sent by itself, and the press that follows tells the reply once, alone.
    link.set(true);
    forget_told();
    cx.run_until_parked();
    assert!(said_so().is_empty(), "{who}: nothing is sent again by itself: {:?}", said_so());
    key(cx, handle, "enter");
    assert_eq!(said_so(), [say("the quick reply", &[&reply_file])], "{who}: the press tells it once, with its own file");
    assert_eq!((field(cx, &view).as_str(), attached(cx, &view)), (ODD, paths(&[&draft_file])), "{who}: the draft is back with its file");
    assert_eq!(selected(cx, &view), the_word(), "{who}: and its selection");
    assert_eq!(aside(cx, &view), None, "{who}: the slot is empty");
}

#[gpui_kit::test]
fn a_reply_goes_with_its_own_file_alone_and_a_failed_one_leaves_both_where_they_are_in_a_thread_of_claude_code(cx: &mut TestAppContext) {
    a_reply_goes_alone_and_a_failed_one_leaves_both_where_they_are(cx, "Claude Code");
}

#[gpui_kit::test]
fn a_reply_goes_with_its_own_file_alone_and_a_failed_one_leaves_both_where_they_are_in_a_thread_of_codex(cx: &mut TestAppContext) {
    a_reply_goes_alone_and_a_failed_one_leaves_both_where_they_are(cx, "Codex");
}

#[gpui_kit::test]
fn a_reply_goes_with_its_own_file_alone_and_a_failed_one_leaves_both_where_they_are_in_a_thread_of_omp(cx: &mut TestAppContext) {
    a_reply_goes_alone_and_a_failed_one_leaves_both_where_they_are(cx, "omp");
}

#[gpui_kit::test]
fn a_reply_that_the_person_gives_up_after_the_link_failed_leaves_the_draft_to_the_key_that_brings_it_back(cx: &mut TestAppContext) {
    let dir = crate::testkit::scratch::fresh("draft-aside-giveup");
    let draft_file = files_in(&dir, &["draft.txt"]).remove(0);
    let reply_file = files_in(&dir, &["reply.txt"]).remove(0);
    let (link, _link) = link_you_can_break();
    let (_guard, handle, _terminal, view) = on_a_link(cx, "Codex", false);
    attach(cx, handle, &view, std::slice::from_ref(&draft_file));
    write(cx, handle, &view, "the draft");
    key(cx, handle, "ctrl-s");
    attach(cx, handle, &view, std::slice::from_ref(&reply_file));
    write(cx, handle, &view, "the reply");
    link.set(false);
    key(cx, handle, "enter");
    // The person lets the reply go: the words and its file are taken off, and the key is the explicit recall of the draft.
    write(cx, handle, &view, "");
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.detach(0, cx))).unwrap();
    assert_eq!((field(cx, &view).as_str(), attached(cx, &view)), ("", Vec::<String>::new()));
    key(cx, handle, "ctrl-s");
    assert_eq!((field(cx, &view).as_str(), attached(cx, &view)), ("the draft", paths(&[&draft_file])), "the draft is back with its file and nothing of the reply");
    assert_eq!(aside(cx, &view), None);
}

#[gpui_kit::test]
fn a_reply_that_the_line_lost_comes_back_alone_by_the_arrow_once_the_draft_is_aside_and_is_sent_again_only_by_the_person(cx: &mut TestAppContext) {
    let dir = crate::testkit::scratch::fresh("draft-aside-lost");
    let draft_file = files_in(&dir, &["draft.txt"]).remove(0);
    let reply_file = files_in(&dir, &["reply.txt"]).remove(0);
    let (_guard, handle, terminal, view) = on_a_link(cx, "Codex", true);
    attach(cx, handle, &view, std::slice::from_ref(&draft_file));
    write(cx, handle, &view, "the draft");
    key(cx, handle, "ctrl-s");
    attach(cx, handle, &view, std::slice::from_ref(&reply_file));
    write(cx, handle, &view, "the reply");
    forget_told();
    key(cx, handle, "enter");
    assert_eq!(said_so(), [say("the reply", &[&reply_file])]);
    assert_eq!((field(cx, &view).as_str(), attached(cx, &view)), ("the draft", paths(&[&draft_file])), "the draft is back, as after any send");
    // The line says that the reply never left: the field holds the draft, so the reply waits in the book of the pane and the arrow is the editor's.
    let tries = followed(&terminal, cx);
    assert_eq!(tries.len(), 1, "the reply is followed");
    line_says(&terminal, tries[0], Outcome::NotSent, cx);
    assert!(cx.update(|cx| terminal.read(cx).has_lost_send()));
    let brought = cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.recall_step(true, window, cx))).unwrap();
    assert!(!brought, "a field that holds words is the editor's for the arrow");
    assert_eq!((field(cx, &view).as_str(), attached(cx, &view)), ("the draft", paths(&[&draft_file])), "the draft is as it was");
    // The draft goes aside again; in the empty field the arrow brings the reply, with its own file and none of the draft's.
    key(cx, handle, "ctrl-s");
    assert_eq!((aside(cx, &view).as_deref(), aside_files(cx, &view)), (Some("the draft"), paths(&[&draft_file])));
    let brought = cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.recall_step(true, window, cx))).unwrap();
    assert!(brought, "the emptied field gets the reply back");
    assert_eq!((field(cx, &view).as_str(), attached(cx, &view)), ("the reply", paths(&[&reply_file])), "alone, with its own file");
    assert_eq!((aside(cx, &view).as_deref(), aside_files(cx, &view)), (Some("the draft"), paths(&[&draft_file])), "and the draft is where it was put");
    assert_eq!(said_count(), 1, "coming back is not sending: nothing was said again by itself");
    // Return sends it again, once, and then the draft is back.
    key(cx, handle, "enter");
    assert_eq!(said_so(), [say("the reply", &[&reply_file]), say("the reply", &[&reply_file])], "told again by the press, with its own file");
    assert_eq!((field(cx, &view).as_str(), attached(cx, &view), aside(cx, &view)), ("the draft", paths(&[&draft_file]), None));
}

// ---- files: alone, gone, twice, too many ---------------------------------------------------------------------------------------------------------------------

#[gpui_kit::test]
fn a_draft_of_a_file_alone_is_put_aside_and_comes_back_and_a_reply_never_takes_it_along(cx: &mut TestAppContext) {
    let dir = crate::testkit::scratch::fresh("draft-aside-files-alone");
    let kept = files_in(&dir, &["kept.txt"]).remove(0);
    let (_guard, handle, view) = in_the_field(cx, "Cursor Agent");
    attach(cx, handle, &view, std::slice::from_ref(&kept));
    key(cx, handle, "ctrl-s");
    assert_eq!((aside(cx, &view).as_deref(), aside_files(cx, &view)), (Some(""), paths(&[&kept])), "no words, and the file is in the slot");
    assert_eq!(attached(cx, &view), Vec::<String>::new(), "the field has no file");
    cx.update_window(handle, |_, window, cx| write_and_send(&view, "go on", window, cx)).unwrap();
    cx.run_until_parked();
    assert_eq!(said_so(), [say("go on", &[])], "the reply carries no file of the draft");
    assert_eq!((field(cx, &view).as_str(), attached(cx, &view)), ("", paths(&[&kept])), "the file is back");
    // With the file in the field the key puts it aside again, and in a field with nothing it brings it back.
    key(cx, handle, "ctrl-s");
    key(cx, handle, "ctrl-s");
    assert_eq!((field(cx, &view).as_str(), attached(cx, &view), aside(cx, &view)), ("", paths(&[&kept]), None));
}

#[gpui_kit::test]
fn a_file_of_the_draft_that_is_gone_when_the_draft_comes_back_is_told_and_left_out_and_the_rest_comes(cx: &mut TestAppContext) {
    let dir = crate::testkit::scratch::fresh("draft-aside-gone");
    let files = files_in(&dir, &["kept.txt", "gone.txt"]);
    let (_guard, handle, terminal, view) = on_a_link(cx, "Codex", true);
    attach(cx, handle, &view, &files);
    write(cx, handle, &view, "the draft");
    key(cx, handle, "ctrl-s");
    std::fs::remove_file(&files[1]).unwrap();
    cx.update_window(handle, |_, window, cx| write_and_send(&view, "a reply", window, cx)).unwrap();
    cx.run_until_parked();
    assert_eq!(said_so(), [say("a reply", &[])]);
    assert_eq!((field(cx, &view).as_str(), attached(cx, &view)), ("the draft", paths(&[&files[0]])), "the words come back, and the file that is there; not a chip of a file that is gone");
    let told = all_notes(&terminal, cx);
    assert_eq!(told.len(), 1, "one line says what was left out: {told:?}");
    assert!(told[0].contains("gone.txt"), "and it names the file: {told:?}");
}

#[gpui_kit::test]
fn a_file_that_the_draft_and_the_reply_have_both_is_one_file_of_the_draft_when_it_comes_back(cx: &mut TestAppContext) {
    let dir = crate::testkit::scratch::fresh("draft-aside-twice");
    let shared = files_in(&dir, &["shared.txt"]).remove(0);
    let (_guard, handle, view) = in_the_field(cx, "omp");
    attach(cx, handle, &view, std::slice::from_ref(&shared));
    write(cx, handle, &view, "the draft");
    key(cx, handle, "ctrl-s");
    attach(cx, handle, &view, std::slice::from_ref(&shared));
    cx.update_window(handle, |_, window, cx| write_and_send(&view, "the reply", window, cx)).unwrap();
    cx.run_until_parked();
    assert_eq!(said_so(), [say("the reply", &[&shared])], "the reply has the file that it was given");
    assert_eq!(attached(cx, &view), paths(&[&shared]), "the draft has it once");
}

#[gpui_kit::test]
fn a_chip_that_was_taken_off_the_draft_is_not_put_on_the_reply_by_undo(cx: &mut TestAppContext) {
    let dir = crate::testkit::scratch::fresh("draft-aside-undo");
    let files = files_in(&dir, &["one.txt", "two.txt"]);
    let (_guard, handle, view) = in_the_field(cx, "Codex");
    attach(cx, handle, &view, &files);
    write(cx, handle, &view, "the draft");
    // The first file is taken off the draft, and the draft goes aside with the second.
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.detach(0, cx))).unwrap();
    key(cx, handle, "ctrl-s");
    // The reply is given the second file as well, which is what the mark of the taken-off chip waits for to put the first back.
    attach(cx, handle, &view, std::slice::from_ref(&files[1]));
    let put_back = cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.put_back_chip(cx))).unwrap();
    assert!(!put_back, "a chip of the draft is not the reply's to take back");
    assert_eq!(attached(cx, &view), paths(&[&files[1]]), "the reply has the file that it was given and no other");
}

#[gpui_kit::test]
fn more_files_aside_than_a_message_holds_come_back_up_to_the_most_and_the_rest_is_told(cx: &mut TestAppContext) {
    let dir = crate::testkit::scratch::fresh("draft-aside-room");
    let names: Vec<String> = (0..MOST_FILES + 2).map(|n| format!("file-{n}.txt")).collect();
    let files = files_in(&dir, &names.iter().map(String::as_str).collect::<Vec<_>>());
    let (_guard, handle, terminal, view) = on_a_link(cx, "Codex", true);
    let (first, second) = files.split_at(MOST_FILES - 2);
    attach(cx, handle, &view, first);
    key(cx, handle, "ctrl-s");
    attach(cx, handle, &view, second);
    key(cx, handle, "ctrl-s");
    assert_eq!(aside_files(cx, &view).len(), MOST_FILES + 2, "the slot keeps every file that was put in it");
    cx.update_window(handle, |_, window, cx| write_and_send(&view, "hello", window, cx)).unwrap();
    cx.run_until_parked();
    assert_eq!(attached(cx, &view).len(), MOST_FILES, "a message holds no more than the most");
    assert_eq!(
        all_notes(&terminal, cx),
        [format!("2 files were not attached: a message can carry up to {MOST_FILES} files")],
        "the files that had no room are told in one line, as attaching tells them"
    );
}

// ---- one file past the most that a message carries ------------------------------------------------------------------------------------------------------------

/// `count` files, `file-0.txt`, `file-1.txt` and so on, in a folder of one test.
fn numbered_files(label: &str, count: usize) -> Vec<PathBuf> {
    let dir = crate::testkit::scratch::fresh(label);
    let names: Vec<String> = (0..count).map(|n| format!("file-{n}.txt")).collect();
    files_in(&dir, &names.iter().map(String::as_str).collect::<Vec<_>>())
}

/// A draft of `put_aside` files is put aside, and one file more is written after it. First the newer draft is sent as the reply, with its file alone: the older draft is back whole, and every file of it has
/// room, for the reply took its own away. Then the newer draft is put aside with the older one, the slot has `put_aside + 1` files, the older draft's first, and a short reply is sent: the files come back
/// up to the most that a message carries, in the order of the slot, and the one that has no room is told, as attaching it would tell it, and stays aside for the next message.
fn one_file_more_than_was_put_aside(cx: &mut TestAppContext, put_aside: usize, label: &str) {
    let files = numbered_files(label, put_aside + 1);
    let all: Vec<&PathBuf> = files.iter().collect();
    let (older, newer) = files.split_at(put_aside);
    let (_guard, handle, terminal, view) = on_a_link(cx, "Codex", true);
    attach(cx, handle, &view, older);
    write(cx, handle, &view, "the older draft");
    key(cx, handle, "ctrl-s");
    attach(cx, handle, &view, newer);
    forget_told();
    cx.update_window(handle, |_, window, cx| write_and_send(&view, "the newer draft", window, cx)).unwrap();
    cx.run_until_parked();
    assert_eq!(said_so(), [say("the newer draft", &[&files[put_aside]])], "the reply goes with its own file and none of the older draft's");
    assert_eq!(attached(cx, &view), paths(&all[..put_aside]), "every file of the older draft is back, in its order");
    assert_eq!(field(cx, &view), "the older draft", "with its words");
    assert!(all_notes(&terminal, cx).is_empty(), "nothing is told: {:?}", all_notes(&terminal, cx));
    key(cx, handle, "ctrl-s");
    attach(cx, handle, &view, newer);
    write(cx, handle, &view, "the newer draft");
    key(cx, handle, "ctrl-s");
    assert_eq!(aside_files(cx, &view), paths(&all), "the slot keeps every file, the older draft's first");
    forget_told();
    cx.update_window(handle, |_, window, cx| write_and_send(&view, "a short reply", window, cx)).unwrap();
    cx.run_until_parked();
    assert_eq!(said_so(), [say("a short reply", &[])], "the reply goes with no file of either draft");
    let room = all.len().min(MOST_FILES);
    assert_eq!(attached(cx, &view), paths(&all[..room]), "the files come back up to the most that a message holds, in the order of the slot");
    let told = if all.len() > room { vec![format!("1 file was not attached: a message can carry up to {MOST_FILES} files")] } else { Vec::new() };
    assert_eq!(all_notes(&terminal, cx), told, "the file that has no room is told, once, and no other");
    assert_eq!(field(cx, &view), "the older draft\n\nthe newer draft", "the words of both come back, the older first");
    // MENDED to the NEW fact: this said `None` for every size, for the file that had no room was let go of. It is told and it stays aside, in the slot, with no words of its own (they are in the field),
    // and comes with the next message that is sent; where every file had room the slot is empty as it was.
    assert_eq!(aside_files(cx, &view), paths(&all[room..]), "the files that had no room are still aside, in the order of the slot");
    assert_eq!(aside(cx, &view), (all.len() > room).then(String::new), "with no words of their own: the slot is empty where every file had room");
}

/// The older draft is aside with `put_aside` files and the newer one, with a file more, is in the field when the window ends. The window that comes after it reads the saved draft (`with_stash`: the slot first,
/// then the field, the files of both, the slot's first) into a field that is new. Where the files of both are no more than a message carries, the words of both are in the field, and every file, in the order that
/// they were saved in. Where they are more, the draft is read back as the places it was (`draft_front`): the older draft aside again, whole, and the field with its own words and its own file; no file is let go of.
fn one_file_more_than_was_put_aside_at_a_restart(cx: &mut TestAppContext, put_aside: usize, label: &str) {
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir(label);
    let files = numbered_files(label, put_aside + 1);
    let all: Vec<&PathBuf> = files.iter().collect();
    let (older, newer) = files.split_at(put_aside);
    let (_guard, handle, terminal, view) = on_a_link(cx, "Codex", true);
    attach(cx, handle, &view, older);
    write(cx, handle, &view, "the older draft");
    key(cx, handle, "ctrl-s");
    attach(cx, handle, &view, newer);
    write(cx, handle, &view, "the newer draft");
    cx.update(|cx| view.read(cx).draft_save_now(cx));
    // The window that comes after this one: its field is new, and the slot is not saved, only the draft is.
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.stash = None;
            view.files.clear();
            view.composer.update(cx, |input, cx| input.set_value("", window, cx));
            view.draft_keys.clear();
            view.draft_edited = false;
            view.empty = true;
            view.draft_restore(window, cx);
        })
    })
    .unwrap();
    // MENDED to the NEW fact: this said that the file past the most was left out of the field when the window came back, and that the slot was empty. The draft is read back as the places it was
    // (`draft_front`, as `draft_apart_restart` pins for the same state): where the files of both would not all find room the older draft is aside again, whole, and the field has what was its own;
    // where they do, the two are in the field as one and the slot is empty, as it was. No file is let go of for want of room.
    if all.len() > MOST_FILES {
        assert_eq!(field(cx, &view), "the newer draft", "the field has its own words");
        assert_eq!(attached(cx, &view), paths(&all[put_aside..]), "and its own file, none of the older draft's");
        assert_eq!(aside(cx, &view).as_deref(), Some("the older draft"), "the older draft is aside again, whole");
        assert_eq!(aside_files(cx, &view), paths(&all[..put_aside]), "with every file of it, in its order");
    } else {
        assert_eq!(field(cx, &view), "the older draft\n\nthe newer draft", "the words of both, the older first, each once");
        assert_eq!(attached(cx, &view), paths(&all), "every file, in the order that they were saved in");
        assert_eq!(aside(cx, &view), None, "the slot is empty: nothing is in the field and in the slot at once");
    }
    assert!(all_notes(&terminal, cx).is_empty(), "the saved draft is read without a note: {:?}", all_notes(&terminal, cx));
}

#[gpui_kit::test]
fn eight_files_aside_and_one_written_after_them_come_back_as_eight_and_the_ninth_is_told(cx: &mut TestAppContext) {
    one_file_more_than_was_put_aside(cx, MOST_FILES, "draft-aside-nine");
}

#[gpui_kit::test]
fn seven_files_aside_and_one_written_after_them_come_back_as_eight_and_nothing_is_told(cx: &mut TestAppContext) {
    one_file_more_than_was_put_aside(cx, MOST_FILES - 1, "draft-aside-eight");
}

#[gpui_kit::test]
fn eight_files_aside_and_one_in_the_field_come_back_as_two_places_after_a_restart_and_none_is_left_out(cx: &mut TestAppContext) {
    one_file_more_than_was_put_aside_at_a_restart(cx, MOST_FILES, "draft-aside-nine-restart");
}

#[gpui_kit::test]
fn seven_files_aside_and_one_in_the_field_are_all_eight_in_the_field_after_a_restart(cx: &mut TestAppContext) {
    one_file_more_than_was_put_aside_at_a_restart(cx, MOST_FILES - 1, "draft-aside-eight-restart");
}

#[gpui_kit::test]
fn a_picture_that_the_agent_takes_only_as_a_path_is_an_offer_of_the_draft_and_not_of_the_reply(cx: &mut TestAppContext) {
    let dir = crate::testkit::scratch::fresh("draft-aside-offers");
    let shot = dir.join("shot.png");
    std::fs::write(&shot, [0x89, b'P', b'N', b'G']).unwrap();
    let events = vec![
        Event::Hello { who: "Cursor Agent".into(), cwd: "/w".into(), ready: true, session: Some("s-aside-offers".into()) },
        Event::Takes { image: false },
    ];
    let (_guard, handle, _terminal, view) = thread_of(cx, events, true);
    attach(cx, handle, &view, std::slice::from_ref(&shot));
    write(cx, handle, &view, "see this");
    assert_eq!(cx.update(|cx| view.read(cx).path_offers.clone()), paths(&[&shot]), "the picture is offered as its path");
    key(cx, handle, "ctrl-s");
    assert_eq!((aside_offers(cx, &view), cx.update(|cx| view.read(cx).path_offers.len())), (paths(&[&shot]), 0), "the offer went aside with the words");
    cx.update_window(handle, |_, window, cx| write_and_send(&view, "a reply", window, cx)).unwrap();
    cx.run_until_parked();
    assert_eq!((field(cx, &view).as_str(), cx.update(|cx| view.read(cx).path_offers.clone())), ("see this", paths(&[&shot])), "and it is offered again where the words are back");
}

// ---- what is edited has the field to itself -----------------------------------------------------------------------------------------------------------------

/// A turn at work, and three follow-ups that wait behind it.
fn three_wait() -> Vec<Event> {
    let user = |text: &str, queued: bool| Event::User { text: text.into(), queued, files: Vec::new() };
    vec![user("Running turn", false), Event::Working { doing: Some("Inspecting".into()), secs: 3 }, user("one", true), user("two", true), user("three", true)]
}

#[gpui_kit::test]
fn a_queued_message_that_is_changed_has_the_field_to_itself_and_the_draft_that_was_aside_comes_back_after_it_is_sent(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = thread_of(cx, three_wait(), true);
    write(cx, handle, &view, "my draft");
    key(cx, handle, "ctrl-s");
    cx.update_window(handle, |_, window, cx| {
        let _ = drawn_at(window, cx, 900.0);
        view.update(cx, |view, cx| view.queue_edit(0, "one".into(), Vec::new(), window, cx));
        assert!(view.read(cx).editing_what_was_said(), "the message was taken back");
    })
    .unwrap();
    assert_eq!(field(cx, &view), "one", "the field has the message");
    key(cx, handle, "ctrl-s");
    assert_eq!((field(cx, &view).as_str(), aside(cx, &view).as_deref()), ("one", Some("my draft")), "the key is not taken while a message is changed: the slot is as it was");
    write(cx, handle, &view, "one, changed");
    forget_told();
    key(cx, handle, "enter");
    assert_eq!(said_so().iter().filter(|input| **input == say("one, changed", &[])).count(), 1, "the changed message was told once: {:?}", said_so());
    cx.update_window(handle, |_, _, cx| assert!(!view.read(cx).editing_what_was_said(), "the session is over")).unwrap();
    assert_eq!((field(cx, &view).as_str(), aside(cx, &view)), ("my draft", None), "the draft that was aside is in the field");
}

#[gpui_kit::test]
fn a_draft_in_the_field_comes_back_from_a_changed_message_and_the_one_aside_stays_aside(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = thread_of(cx, three_wait(), true);
    write(cx, handle, &view, "aside");
    key(cx, handle, "ctrl-s");
    write(cx, handle, &view, "in the field");
    cx.update_window(handle, |_, window, cx| {
        let _ = drawn_at(window, cx, 900.0);
        view.update(cx, |view, cx| view.queue_edit(0, "one".into(), Vec::new(), window, cx));
    })
    .unwrap();
    write(cx, handle, &view, "one, changed");
    key(cx, handle, "enter");
    assert_eq!((field(cx, &view).as_str(), aside(cx, &view).as_deref()), ("in the field", Some("aside")), "each is where it was before the message came");
}

fn the_goal() -> Vec<Event> {
    vec![
        Event::Hello { who: "omp".into(), cwd: "/tmp/proj".into(), ready: true, session: Some("s-omp".into()) },
        Event::User { text: "go".into(), queued: false, files: Vec::new() },
        Event::Goal { goal: Some(Goal { id: "g-1".into(), objective: "Make the build green".into(), status: "active".into(), actions: None, ..Goal::default() }) },
    ]
}

#[gpui_kit::test]
fn a_goal_that_is_written_again_has_the_field_to_itself_and_the_draft_aside_waits_for_the_key(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = thread_of(cx, the_goal(), true);
    write(cx, handle, &view, "my draft");
    key(cx, handle, "ctrl-s");
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.begin_goal_edit(window, cx))).unwrap();
    assert_eq!(field(cx, &view), "Make the build green", "the objective is in the field");
    key(cx, handle, "ctrl-s");
    assert_eq!((field(cx, &view).as_str(), aside(cx, &view).as_deref()), ("Make the build green", Some("my draft")), "the key is not taken: the objective is no draft");
    let cancelled = cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.cancel_edit(window, cx))).unwrap();
    assert!(cancelled);
    assert_eq!((field(cx, &view).as_str(), aside(cx, &view).as_deref()), ("", Some("my draft")), "the field is as it was and the draft is still aside");
    key(cx, handle, "ctrl-s");
    assert_eq!((field(cx, &view).as_str(), aside(cx, &view)), ("my draft", None), "and the key brings it back");
}

// ---- a restart, and the keyboard somewhere else -------------------------------------------------------------------------------------------------------------

#[gpui_kit::test]
fn a_window_that_closes_with_a_draft_aside_finds_the_words_and_the_files_of_both_in_the_field_once(cx: &mut TestAppContext) {
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir("draft-aside-restart");
    let dir = crate::testkit::scratch::fresh("draft-aside-restart-files");
    let files = files_in(&dir, &["draft.txt", "reply.txt"]);
    let (_guard, handle, view) = in_the_field(cx, "Codex");
    attach(cx, handle, &view, &files[..1]);
    write(cx, handle, &view, ODD);
    key(cx, handle, "ctrl-s");
    attach(cx, handle, &view, &files[1..]);
    write(cx, handle, &view, "half a reply");
    cx.update(|cx| view.read(cx).draft_save_now(cx));
    // A window that comes after this one reads the saved draft: the field is new, and the slot is not saved, only the draft is.
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.stash = None;
            view.files.clear();
            view.composer.update(cx, |input, cx| input.set_value("", window, cx));
            view.draft_keys.clear();
            view.draft_edited = false;
            view.empty = true;
            view.draft_restore(window, cx);
        })
    })
    .unwrap();
    assert_eq!(field(cx, &view), format!("{ODD}\n\nhalf a reply"), "the words of both, the draft first, each once");
    assert_eq!(attached(cx, &view), paths(&[&files[0], &files[1]]), "the files of both, each once");
    assert_eq!(aside(cx, &view), None, "the slot is empty: nothing is in the field and in the slot at once");
}

/// About eighty thousand bytes of lines with letters of two bytes among them, the number of the line first so that a cut shows where it fell: more than a draft kept once (sixty-four KiB), fewer
/// than a field folds over a chip.
fn long_words() -> String {
    (1..=1_200).map(|n| format!("{n:05} na\u{ef}ve \u{43c}\u{44b}\u{441}\u{43b}\u{44c} the quick brown fox jumps over the lazy dog\n")).collect()
}

#[gpui_kit::test]
fn a_long_draft_goes_aside_whole_comes_back_whole_with_its_selection_and_is_kept_whole_for_the_next_start(cx: &mut TestAppContext) {
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir("draft-aside-long");
    let long = long_words();
    assert!(long.len() > 64 * 1024 && long.len() < 100 * 1024, "the words are {} bytes", long.len());
    // The end of the last line is letters of one byte: what is selected there is as asked.
    let last = long.len() - 30..long.len() - 5;
    let (_guard, handle, view) = in_the_field(cx, "Codex");
    write_selecting(cx, handle, &view, &long, last.clone());
    key(cx, handle, "ctrl-s");
    let put_aside = aside(cx, &view).unwrap_or_default();
    assert!(put_aside == long, "{} of {} bytes are in the slot", put_aside.len(), long.len());
    assert_eq!(field(cx, &view), "", "the field is empty");
    // A message that is sent brings the words back, all of them, with what was selected.
    cx.update_window(handle, |_, window, cx| write_and_send(&view, "first this", window, cx)).unwrap();
    cx.run_until_parked();
    let back = field(cx, &view);
    assert!(back == long, "{} of {} bytes came back after the message", back.len(), long.len());
    assert_eq!(selected(cx, &view), last, "with what was selected, selected");
    assert_eq!(aside(cx, &view), None, "the slot is empty");
    // The slot is part of the saved draft, whole: a window that comes after this one finds all the words in the field.
    key(cx, handle, "ctrl-s");
    cx.update(|cx| view.read(cx).draft_save_now(cx));
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.stash = None;
            view.composer.update(cx, |input, cx| input.set_value("", window, cx));
            view.draft_keys.clear();
            view.draft_edited = false;
            view.empty = true;
            view.draft_restore(window, cx);
        })
    })
    .unwrap();
    let found = field(cx, &view);
    assert!(found == long, "{} of {} bytes were found again at the next start", found.len(), long.len());
}

#[gpui_kit::test]
fn the_key_is_the_fields_alone_so_a_draft_stays_aside_while_the_keyboard_is_elsewhere_and_serves_again_when_it_is_back(cx: &mut TestAppContext) {
    let (_guard, handle, view) = in_the_field(cx, "Codex");
    write(cx, handle, &view, "kept");
    key(cx, handle, "ctrl-s");
    cx.update_window(handle, |_, window, cx| window.blur(cx)).unwrap();
    key(cx, handle, "ctrl-s");
    assert_eq!((field(cx, &view).as_str(), aside(cx, &view).as_deref()), ("", Some("kept")), "a press that the field did not hear changes nothing");
    cx.update_window(handle, |_, window, cx| {
        let focus = view.read(cx).focus.clone();
        window.focus(&focus, cx);
        let _ = frames_of(window, cx);
    })
    .unwrap();
    key(cx, handle, "ctrl-s");
    assert_eq!((field(cx, &view).as_str(), aside(cx, &view)), ("kept", None), "back in the field, the key brings the draft");
}

// ---- the keys of a person ----------------------------------------------------------------------------------------------------------------------------------

#[gpui_kit::test]
fn a_command_that_a_person_gave_the_key_in_the_thread_keeps_it_and_one_in_a_place_that_is_not_the_thread_does_not_take_it(cx: &mut TestAppContext) {
    let (_guard, handle, view) = in_the_field(cx, "Codex");
    let ran = Rc::new(Cell::new(0));
    cx.update(|cx| {
        let seen = Rc::clone(&ran);
        cx.on_action(move |_: &crate::actions::ZoomPane, _| seen.set(seen.get() + 1));
        cx.bind_keys([gpui_kit::KeyBinding::new("ctrl-s", crate::actions::ZoomPane, Some("Terminal"))]);
    });
    write(cx, handle, &view, "some words");
    key(cx, handle, "ctrl-s");
    assert_eq!((field(cx, &view).as_str(), aside(cx, &view).as_deref(), ran.get()), ("", Some("some words"), 0), "a key of the Terminal is not a key of the field");
    key(cx, handle, "ctrl-s");
    assert_eq!((field(cx, &view).as_str(), aside(cx, &view)), ("some words", None), "and the key still brings the draft back");
    // A command of the person's own on the key, in the context of the Thread (which holds the field), is theirs: the draft is not put aside and the key goes on to the command.
    cx.update(|cx| cx.bind_keys([gpui_kit::KeyBinding::new("ctrl-s", crate::actions::ZoomPane, Some("Chat"))]));
    write(cx, handle, &view, "more words");
    key(cx, handle, "ctrl-s");
    assert_eq!((field(cx, &view).as_str(), aside(cx, &view), ran.get()), ("more words", None, 1), "the person's command ran, once, and the draft was not put aside by it");
}

// ---- files with the names a person on Windows has ----------------------------------------------------------------------------------------------------------

/// A space, brackets, Cyrillic letters, an em dash, a letter with its accent and a name of the far east: names that a Windows user folder holds and that no shortcut over the bytes of a path survives.
const NAMES_OF_WINDOWS: [&str; 3] = ["Мой отчет (финал) 1.txt", "plan with spaces \u{2014} v2.txt", "Ünïcödé 日本語.txt"];

#[gpui_kit::test]
fn files_of_odd_names_go_aside_and_come_back_after_a_reply_and_after_each_restart_in_their_order_once(cx: &mut TestAppContext) {
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir("draft-aside-odd-names");
    let dir = crate::testkit::scratch::fresh("draft-aside-odd-names-files");
    let files = files_in(&dir, &NAMES_OF_WINDOWS);
    let reply_file = files_in(&dir, &["ответ (1).txt"]).remove(0);
    let (_guard, handle, view) = in_the_field(cx, "Codex");
    attach(cx, handle, &view, &files[..2]);
    write_selecting(cx, handle, &view, ODD, the_word());
    key(cx, handle, "ctrl-s");
    assert_eq!((aside(cx, &view).as_deref(), aside_files(cx, &view)), (Some(ODD), paths(&[&files[0], &files[1]])), "the draft is in the slot with its two files, named as they are");
    // A reply with a file of its own goes alone, and the draft is in the field again with both files in their order and the word selected that was.
    attach(cx, handle, &view, std::slice::from_ref(&reply_file));
    cx.update_window(handle, |_, window, cx| write_and_send(&view, "first this", window, cx)).unwrap();
    cx.run_until_parked();
    assert_eq!(said_so(), [say("first this", &[&reply_file])], "the reply goes with its own file and none of the draft's");
    assert_eq!((field(cx, &view).as_str(), attached(cx, &view)), (ODD, paths(&[&files[0], &files[1]])), "the draft is back with its files");
    assert_eq!(selected(cx, &view), the_word(), "with what was selected, selected");
    // The draft goes aside once more, and a third file is attached to the words that follow it: a restart finds both, and a second restart finds what the first one left, each once.
    key(cx, handle, "ctrl-s");
    attach(cx, handle, &view, &files[2..]);
    write(cx, handle, &view, "half a reply");
    let all = paths(&[&files[0], &files[1], &files[2]]);
    for restart in 1..=2 {
        cx.update(|cx| view.read(cx).draft_save_now(cx));
        cx.update_window(handle, |_, window, cx| {
            view.update(cx, |view, cx| {
                view.stash = None;
                view.files.clear();
                view.composer.update(cx, |input, cx| input.set_value("", window, cx));
                view.draft_keys.clear();
                view.draft_edited = false;
                view.empty = true;
                view.draft_restore(window, cx);
            })
        })
        .unwrap();
        assert_eq!(field(cx, &view), format!("{ODD}\n\nhalf a reply"), "restart {restart}: the words of both, the draft first, each once");
        assert_eq!(attached(cx, &view), all, "restart {restart}: the files of both, in their order, each once, named as they are");
        assert_eq!(aside(cx, &view), None, "restart {restart}: nothing is in the field and in the slot at once");
    }
}

/// Both pastes are within the byte and line limits of Paste as Text. Together they exceed one paste.
fn two_pastes(cx: &mut TestAppContext, put_aside: bool) {
    let drafts = crate::testkit::scrollsave::use_test_draft_dir("two-pastes");
    let (link, _link) = link_you_can_break();
    let (_guard, handle, terminal, view) = on_a_link(cx, "Claude Code", false);
    let first = format!("{}first end", format!("{}\n", "a".repeat(199)).repeat(5000));
    let second = format!("{}second end", format!("{}\n", "b".repeat(199)).repeat(300));
    for (index, text) in [&first, &second].into_iter().enumerate() {
        cx.update(|cx| cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string(text.clone())));
        key(cx, handle, "cmd-shift-v");
        if index == 0 && put_aside {
            key(cx, handle, "ctrl-s");
            assert!(field(cx, &view).is_empty());
        }
    }
    let expected = if put_aside {
        link.set(false);
        forget_told();
        key(cx, handle, "enter");
        assert_eq!(said_so().len(), 1);
        assert!(field(cx, &view) == second);
        assert!(aside(cx, &view).as_ref() == Some(&first));
        format!("{first}\n\n{second}")
    } else {
        let combined = format!("{first}{second}");
        assert!(field(cx, &view) == combined);
        forget_told();
        key(cx, handle, "enter");
        // The input probe records the press before the size check. Only the transport tracks accepted attempts.
        assert_eq!(said_count(), 1);
        assert!(followed(&terminal, cx).is_empty());
        assert!(field(cx, &view) == combined);
        let reason = crate::reasons::Reason::NotSentTooLong.at(crate::reasons::Spot::Note);
        assert!(cx.update(|cx| notes(&terminal, cx)).iter().any(|note| note == reason));
        combined
    };
    let keys = cx.update(|cx| {
        let view = view.read(cx);
        view.draft_save_now(cx);
        view.draft_keys_all(cx)
    });
    let back = crate::scrollsave::read_chat_draft_in(drafts.path(), &keys).unwrap();
    assert!(back.text == expected, "restored {} of {} bytes", back.text.len(), expected.len());
}

#[gpui_kit::test]
fn two_pastes_in_one_field_survive_a_save(cx: &mut TestAppContext) {
    two_pastes(cx, false);
}

#[gpui_kit::test]
fn two_pastes_with_a_draft_put_aside_survive_a_refused_send_and_save(cx: &mut TestAppContext) {
    two_pastes(cx, true);
}
