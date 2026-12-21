//! A message of two comments on different passages of an answer, with two pictures that stand in its words (`placing.rs`, `view_cite.rs`): the words come back into the field with each picture where
//! it stood and each comment on its own passage, and they keep their places through the x on a picture and Undo, a paragraph that is moved with its picture, a Thread that is put back in its pane,
//! a draft that is read again and a file that is not there any more. The labels count the pictures where they stand, whichever way the words got there, and both chips go back to their passages from the
//! field and from the message that was sent. No agent runs: the Thread is told by hand, what the window says to it is read with `said_so`, and the files are in a folder of this run's own.

use super::at_citations::{back_in_the_field, chips, comment, made_of, place_of, quote};
use super::draft_stash::{field, thread_of, write};
use super::format_keys::{select, undo};
use super::send_recovery::{all_notes, said_count};
use super::stash_overflow::{said, send};
use super::*;
use crate::chat_ui::thread_refs::passages;
use crate::inline_media;
use crate::scrollsave;
use gpui_kit::component::input::{Cut, Paste, Redo};
use std::ops::Range;

const PNG: [u8; 4] = [0x89, b'P', b'N', b'G'];

/// A chip is as long as the word that it stands for in the field.
const CHIP: usize = inline_media::CHIP_WORDS.len();

/// What the agent said: four paragraphs, the last two the same, so that the two comments are on two places that are told apart.
const ANSWER: &str = "The answer is forty-two.\n\nThe second paragraph says forty-two again.\n\nSame line.\n\nSame line.";

/// The words of the message before its pictures are put in: three paragraphs, and a picture is to stand after each of the first two.
const WORDS: &str = "Compare\n\nthen\n\nand decide.";

/// A picture in a folder of this run's own. `tail` makes two pictures of one name two different files.
fn shot(dir: &Path, name: &str, tail: u8) -> PathBuf {
    let path = dir.join(name);
    std::fs::write(&path, [PNG[0], PNG[1], PNG[2], PNG[3], tail]).unwrap();
    path
}

fn text(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

/// The chips of the field that name a file: where each stands, and the file.
fn places(cx: &mut TestAppContext, view: &Entity<ChatView>) -> Vec<(Range<usize>, String)> {
    cx.update(|cx| view.read(cx).placed_chips(cx).into_iter().map(|place| (place.range, place.path)).collect())
}

/// What the field says to the agent now: its words with a label where a picture stands, and the files in the order that the labels count.
fn said_now(cx: &mut TestAppContext, view: &Entity<ChatView>) -> inline_media::Said {
    cx.update(|cx| {
        let view = view.read(cx);
        view.said_now(&view.draft(cx), cx)
    })
}

/// The files that no chip of the words names, which the row over the field holds, as their places among the files.
fn in_the_row(cx: &mut TestAppContext, view: &Entity<ChatView>) -> Vec<usize> {
    cx.update(|cx| view.read(cx).unplaced(cx))
}

/// What the field holds: its words, where its pictures stand, the files that go along in the order they were put in, and what it says to the agent.
fn state(cx: &mut TestAppContext, view: &Entity<ChatView>) -> (String, Vec<(Range<usize>, String)>, Vec<String>, inline_media::Said) {
    (field(cx, view), places(cx, view), chips(cx, view), said_now(cx, view))
}

/// The caret is put at `at`, as a click does, without touching the words.
fn caret_to(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, at: usize) {
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.composer.update(cx, |input, cx| input.set_selected_range(at..at, cx)))).unwrap();
}

/// The picture `path` is dropped on the field with the caret at `at`: it stands there.
fn put_picture(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, at: usize, path: &PathBuf) {
    caret_to(cx, handle, view, at);
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.drop_paths(std::slice::from_ref(path), window, cx))).unwrap();
    cx.run_until_parked();
}

/// The Thread with the answer above, in a window that is tall enough to hold what a message that is sent adds to it, with the keyboard in the field.
fn opened(cx: &mut TestAppContext) -> (WindowGuard, AnyWindowHandle, Entity<Terminal>, Entity<ChatView>) {
    let said = vec![
        Event::Hello { who: "Claude Code".into(), cwd: "/w".into(), ready: true, session: Some("s1".into()) },
        Event::User { text: "Plan the move".into(), queued: false, files: Vec::new() },
        Event::Said { text: ANSWER.into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
    ];
    let made = thread_of(cx, said, true);
    cx.update_window(made.1, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(1400.0)));
        window.bounds_changed(cx);
        let _ = frames_of(window, cx);
    })
    .unwrap();
    made
}

/// The window of the scene, and what the scene put in the field.
struct Scene {
    _guard: WindowGuard,
    handle: AnyWindowHandle,
    terminal: Entity<Terminal>,
    view: Entity<ChatView>,
    /// The two pictures, in the order that they stand in the words.
    pictures: [String; 2],
    /// The two passages that are commented, as the files of their chips, in the order that they were put in.
    cites: [String; 2],
}

/// Two passages of the answer are quoted, each with a comment of its own, and the words of the field have a picture after the first paragraph and one after the second.
fn scene(cx: &mut TestAppContext, name: &str) -> Scene {
    let dir = crate::testkit::scratch::fresh(name);
    let (first, second) = (shot(&dir, "first.png", 1), shot(&dir, "second.png", 2));
    let (guard, handle, terminal, view) = opened(cx);
    quote(cx, handle, &view, "forty-two", 0.1);
    quote(cx, handle, &view, "Same line.", 0.97);
    comment(cx, handle, 0, "first comment");
    comment(cx, handle, 1, "second comment");
    back_in_the_field(cx, handle, &view);
    write(cx, handle, &view, WORDS);
    put_picture(cx, handle, &view, WORDS.find("\n\n").unwrap(), &first);
    let after_then = field(cx, &view).find("then").unwrap() + "then".len();
    put_picture(cx, handle, &view, after_then, &second);
    let held = chips(cx, &view);
    assert_eq!(held.len(), 4, "two chips of passages and two pictures: {held:?}");
    Scene { _guard: guard, handle, terminal, view, pictures: [text(&first), text(&second)], cites: [held[0].clone(), held[1].clone()] }
}

impl Scene {
    /// The words as the field holds them, with the chip of each picture where it stands.
    fn words(&self) -> String {
        let chip = inline_media::CHIP_WORDS;
        format!("Compare{chip}\n\nthen{chip}\n\nand decide.")
    }

    /// The files in the order that they were put in: the passages first, then the pictures.
    fn files(&self) -> Vec<String> {
        self.cites.iter().chain(self.pictures.iter()).cloned().collect()
    }

    /// Where the two pictures stand in `words`.
    fn places(&self) -> Vec<(Range<usize>, String)> {
        vec![(7..7 + CHIP, self.pictures[0].clone()), (13 + CHIP..13 + 2 * CHIP, self.pictures[1].clone())]
    }

    /// What is told to the agent when the field is sent as it stands: a label where each picture stands, the pictures in the order of the labels, then the passages.
    fn told(&self) -> (String, Vec<String>) {
        let text = format!("Compare{}\n\nthen{}\n\nand decide.", inline_media::label(1), inline_media::label(2));
        (text, vec![self.pictures[0].clone(), self.pictures[1].clone(), self.cites[0].clone(), self.cites[1].clone()])
    }

    fn state(&self, cx: &mut TestAppContext) -> (String, Vec<(Range<usize>, String)>, Vec<String>, inline_media::Said) {
        state(cx, &self.view)
    }

    fn send(&self, cx: &mut TestAppContext) {
        send(cx, self.handle, &self.view);
        cx.run_until_parked();
    }

    /// The pointer on the x of the picture `path`.
    fn x_on(&self, cx: &mut TestAppContext, path: &str) {
        cx.update_window(self.handle, |_, window, cx| self.view.update(cx, |view, cx| view.detach_placed(path, window, cx))).unwrap();
        cx.run_until_parked();
    }
}

/// The Thread that takes the place of the one that is put back in its pane (a switch of the agent, a restart) is a new one: what the old one held is not in it, and it is given the copy that was
/// read from the old one (`carry_over`).
fn put_in_a_new_thread(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>) {
    let carry = cx.update(|cx| view.read(cx).carry_over(cx));
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.files.clear();
            view.missing = super::super::draft_missing::Missing::default();
            view.composer.update(cx, |input, cx| input.set_value("", window, cx));
            view.empty = true;
            view.restore_after_restart(carry, None, window, cx);
        })
    })
    .unwrap();
    cx.run_until_parked();
}

/// What the Thread does when it comes up and reads its draft again, after a window before it ended: it knows nothing of the field it had, and finds the draft under its keys.
fn comes_up_again(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>) {
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.files.clear();
            view.missing = super::super::draft_missing::Missing::default();
            view.composer.update(cx, |input, cx| input.set_value("", window, cx));
            view.empty = true;
            view.draft_edited = false;
            view.draft_keys.clear();
            view.draft_restore(window, cx);
        })
    })
    .unwrap();
    cx.run_until_parked();
}

/// A press of the pointer on the chip of the passage `path` in the field: the list is taken to the passage, which is lit where it was said, and Back puts it where it was. `nth` is which of the paragraphs
/// that say the same words is the one lit.
fn goes_to_its_passage(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, path: &str, nth: usize) {
    cx.update(|cx| view.update(cx, |view, cx| view.jump_to_cite(path, cx)));
    cx.run_until_parked();
    cx.update(|cx| {
        let view = view.read(cx);
        assert_eq!(view.lit_item(), Some(1), "the answer that holds the passage is lit");
        assert_eq!(view.hit_nth(), nth, "and it is the paragraph that the comment was on");
        assert!(view.cite_returns(), "Back has somewhere to put the list");
    });
    assert!(cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.cite_back(window, cx))).unwrap(), "Back was this one's");
}

#[gpui_kit::test]
fn a_message_of_two_comments_and_two_pictures_comes_back_to_the_field_with_each_in_its_place_and_goes_again_as_it_went(cx: &mut TestAppContext) {
    let s = scene(cx, "cited-pictures-back");
    assert_eq!(s.state(cx).0, s.words());
    assert_eq!(s.state(cx).1, s.places(), "each picture stands after its own paragraph");
    assert_eq!(s.state(cx).2, s.files());
    assert_eq!(in_the_row(cx, &s.view), [0, 1], "the row over the field holds the passages and no picture: a picture is drawn once");
    forget_told();
    s.send(cx);
    assert_eq!(said(), [s.told()], "one message: a label where each picture stands, the pictures in the order of the labels and the passages after them");
    assert!(field(cx, &s.view).is_empty() && chips(cx, &s.view).is_empty(), "and the field has none of it left");
    // The arrow up brings the message back: the words, the pictures where they stood and the passages.
    let brought = cx.update_window(s.handle, |_, window, cx| s.view.update(cx, |view, cx| view.recall_step(true, window, cx))).unwrap();
    assert!(brought, "the arrow up is the history's while the field has nothing in it");
    assert_eq!(s.state(cx).0, s.words());
    assert_eq!(s.state(cx).1, s.places(), "the pictures are in their places again, as chips and not as words");
    assert_eq!(s.state(cx).2, s.files(), "with every file that went along");
    assert_eq!(in_the_row(cx, &s.view), [0, 1]);
    // Sent again, it is told as it was told the first time.
    forget_told();
    s.send(cx);
    assert_eq!(said(), [s.told()], "the same words, the same numbers and the same order of files");
}

#[gpui_kit::test]
fn the_x_on_the_first_picture_numbers_the_second_as_the_first_and_undo_gives_back_the_picture_in_its_place(cx: &mut TestAppContext) {
    let s = scene(cx, "cited-pictures-x");
    let before = s.state(cx);
    s.x_on(cx, &s.pictures[0]);
    let chip = inline_media::CHIP_WORDS;
    assert_eq!(field(cx, &s.view), format!("Compare\n\nthen{chip}\n\nand decide."), "the first picture is off the words");
    assert_eq!(chips(cx, &s.view), [s.cites[0].clone(), s.cites[1].clone(), s.pictures[1].clone()], "and off the files");
    let told = said_now(cx, &s.view);
    assert_eq!(told.text, format!("Compare\n\nthen{}\n\nand decide.", inline_media::label(1)), "the second picture is the first one now");
    assert_eq!(told.files, [s.pictures[1].clone(), s.cites[0].clone(), s.cites[1].clone()]);
    // Undo gives the picture back: its chip is in the words again, and the file is among the files again, in the place that it had.
    undo(cx, s.handle);
    assert_eq!(s.state(cx), before, "the words, both pictures in their places, the order of the files and what the agent is told are what they were");
    assert_eq!(in_the_row(cx, &s.view), [0, 1], "and the row does not draw the picture a second time");
    forget_told();
    s.send(cx);
    assert_eq!(said(), [s.told()], "the message goes with both pictures, numbered where they stand");
}

#[gpui_kit::test]
fn two_pictures_taken_off_by_their_x_come_back_one_by_one_in_the_order_of_their_files(cx: &mut TestAppContext) {
    let s = scene(cx, "cited-pictures-x-twice");
    let before = s.state(cx);
    s.x_on(cx, &s.pictures[0]);
    s.x_on(cx, &s.pictures[1]);
    assert_eq!(chips(cx, &s.view), s.cites.to_vec(), "only the passages are left");
    assert_eq!(field(cx, &s.view), "Compare\n\nthen\n\nand decide.");
    undo(cx, s.handle);
    assert_eq!(chips(cx, &s.view), [s.cites[0].clone(), s.cites[1].clone(), s.pictures[1].clone()], "the second picture is the first to come back");
    assert_eq!(places(cx, &s.view).len(), 1);
    undo(cx, s.handle);
    assert_eq!(s.state(cx), before, "and the first after it: everything is as it was");
}

#[gpui_kit::test]
fn a_picture_whose_file_went_while_it_was_off_comes_back_as_the_card_of_a_file_that_is_not_there_and_the_message_does_not_go(cx: &mut TestAppContext) {
    let s = scene(cx, "cited-pictures-x-gone");
    s.x_on(cx, &s.pictures[0]);
    std::fs::remove_file(&s.pictures[0]).unwrap();
    undo(cx, s.handle);
    assert_eq!(s.state(cx).1, s.places(), "the chip is in its place");
    assert_eq!(chips(cx, &s.view), s.files(), "so is the card, among the files where the file was");
    assert!(cx.update(|cx| s.view.read(cx).is_missing(&s.pictures[0])), "and it says that the file is not there");
    forget_told();
    s.send(cx);
    assert_eq!(said_count(), 0, "nothing was said to the agent: the message does not go without the picture");
    assert_eq!(s.state(cx).0, s.words(), "the words, the chips and the files stay as they were");
    let told: Vec<String> = cx.update(|cx| all_notes(&s.terminal, cx)).into_iter().filter(|line| line.contains("first.png")).collect();
    assert_eq!(told.len(), 1, "and the picture is named: {told:?}");
}

#[gpui_kit::test]
fn a_paragraph_that_is_moved_takes_its_picture_with_it_and_the_labels_count_the_pictures_where_they_stand_now(cx: &mut TestAppContext) {
    let s = scene(cx, "cited-pictures-move");
    // The first paragraph, with its picture and the break after it, is cut.
    let words = field(cx, &s.view);
    let first = words.find("then").unwrap();
    cx.update(|cx| select(&s.view, 0..first, cx));
    dispatch_action(cx, s.handle, Box::new(Cut));
    let chip = inline_media::CHIP_WORDS;
    assert_eq!(field(cx, &s.view), format!("then{chip}\n\nand decide."));
    assert_eq!(in_the_row(cx, &s.view), [0, 1, 2], "its picture is in the row while the paragraph is out of the words");
    // And it is pasted in front of the last one.
    let last = field(cx, &s.view).find("and decide.").unwrap();
    caret_to(cx, s.handle, &s.view, last);
    dispatch_action(cx, s.handle, Box::new(Paste));
    assert_eq!(field(cx, &s.view), format!("then{chip}\n\nCompare{chip}\n\nand decide."), "the paragraph is where it was put");
    assert_eq!(
        places(cx, &s.view),
        [(4..4 + CHIP, s.pictures[1].clone()), (13 + CHIP..13 + 2 * CHIP, s.pictures[0].clone())],
        "and its picture is a picture in it, after the paragraph that was before it"
    );
    assert_eq!(in_the_row(cx, &s.view), [0, 1], "no picture is in the row");
    let end = last + "Compare".len() + CHIP + 2;
    assert_eq!(cx.update(|cx| s.view.read(cx).composer.read(cx).selected_range()), end..end, "the caret is where the paste left it, after the paragraph, and not after the chip in it");
    let told = said_now(cx, &s.view);
    assert_eq!(told.text, format!("then{}\n\nCompare{}\n\nand decide.", inline_media::label(1), inline_media::label(2)), "the labels count the pictures from the first to the last where they stand");
    assert_eq!(told.files, [s.pictures[1].clone(), s.pictures[0].clone(), s.cites[0].clone(), s.cites[1].clone()], "and the files are in the order of the labels");
    forget_told();
    s.send(cx);
    assert_eq!(said(), [(told.text, told.files)], "that is what goes");
}

#[gpui_kit::test]
fn a_paragraph_that_is_pasted_with_its_picture_goes_by_one_undo_and_comes_back_by_one_redo_and_the_next_undo_is_the_one_of_the_cut(cx: &mut TestAppContext) {
    let s = scene(cx, "cited-pictures-move-undo");
    let start = s.state(cx);
    let words = field(cx, &s.view);
    cx.update(|cx| select(&s.view, 0..words.find("then").unwrap(), cx));
    dispatch_action(cx, s.handle, Box::new(Cut));
    let cut = s.state(cx);
    let last = field(cx, &s.view).find("and decide.").unwrap();
    caret_to(cx, s.handle, &s.view, last);
    dispatch_action(cx, s.handle, Box::new(Paste));
    let pasted = s.state(cx);
    assert_eq!(pasted.1.len(), 2, "the paragraph came with its picture, as a chip in it");
    // One Undo takes the paragraph away with the chip in it, and no word that says `[Attachment]` is left: the field is as the cut left it, and the picture is in the row.
    undo(cx, s.handle);
    assert_eq!(s.state(cx), cut, "the paragraph and its chip are gone by one press");
    assert_eq!(in_the_row(cx, &s.view), [0, 1, 2]);
    // One Redo gives them back, and the chip is the picture again.
    dispatch_action(cx, s.handle, Box::new(Redo));
    assert_eq!(s.state(cx), pasted, "the paragraph is back with its picture by one press");
    assert_eq!(in_the_row(cx, &s.view), [0, 1]);
    // The Undo after that takes the paragraph again, and the one after it is the field's own: the cut is taken back, with its chip.
    undo(cx, s.handle);
    assert_eq!(s.state(cx), cut);
    undo(cx, s.handle);
    assert_eq!(s.state(cx), start, "the next Undo gives back what the cut took");
}

#[gpui_kit::test]
fn a_letter_that_is_typed_after_a_paste_is_what_undo_takes_back_and_not_the_chips_of_the_paste(cx: &mut TestAppContext) {
    let s = scene(cx, "cited-pictures-move-letter");
    let words = field(cx, &s.view);
    cx.update(|cx| select(&s.view, 0..words.find("then").unwrap(), cx));
    dispatch_action(cx, s.handle, Box::new(Cut));
    let last = field(cx, &s.view).find("and decide.").unwrap();
    caret_to(cx, s.handle, &s.view, last);
    dispatch_action(cx, s.handle, Box::new(Paste));
    let pasted = s.state(cx);
    cx.update_window(s.handle, |_, window, cx| s.view.update(cx, |view, cx| view.composer.update(cx, |input, cx| input.insert("x", window, cx)))).unwrap();
    cx.run_until_parked();
    assert!(field(cx, &s.view).contains('x'), "the letter is in the words");
    undo(cx, s.handle);
    assert_eq!(s.state(cx), pasted, "the letter is taken back, and the paragraph keeps its picture");
}

#[gpui_kit::test]
fn words_with_no_picture_in_them_that_are_cut_and_pasted_are_words_and_so_are_other_words_than_the_ones_that_were_cut(cx: &mut TestAppContext) {
    let s = scene(cx, "cited-pictures-plain-paste");
    let chip = inline_media::CHIP_WORDS;
    // The last paragraph has no picture in it: cut and pasted at the start it is words, and both pictures are chips where they were.
    let words = field(cx, &s.view);
    let last = words.find("and decide.").unwrap();
    cx.update(|cx| select(&s.view, last..words.len(), cx));
    dispatch_action(cx, s.handle, Box::new(Cut));
    caret_to(cx, s.handle, &s.view, 0);
    dispatch_action(cx, s.handle, Box::new(Paste));
    assert_eq!(field(cx, &s.view), format!("and decide.Compare{chip}\n\nthen{chip}\n\n"));
    assert_eq!(places(cx, &s.view).len(), 2, "both pictures are chips still");
    assert_eq!(in_the_row(cx, &s.view), [0, 1], "and none is in the row");
    // The first paragraph, with its picture, is cut, and other words are on the clipboard when the paste comes: they are pasted as they are, and no picture is put in them.
    let words = field(cx, &s.view);
    let from = words.find("Compare").unwrap();
    cx.update(|cx| select(&s.view, from..from + "Compare".len() + CHIP + 2, cx));
    dispatch_action(cx, s.handle, Box::new(Cut));
    cx.update(|cx| cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string("other words".to_string())));
    caret_to(cx, s.handle, &s.view, 0);
    dispatch_action(cx, s.handle, Box::new(Paste));
    assert_eq!(field(cx, &s.view), format!("other wordsand decide.then{chip}\n\n"));
    assert_eq!(places(cx, &s.view), [(26..26 + CHIP, s.pictures[1].clone())], "the picture that stood in the words that were cut is in none of the words that were pasted");
    assert_eq!(in_the_row(cx, &s.view), [0, 1, 2], "it is in the row, and goes along as a file");
}

#[gpui_kit::test]
fn a_thread_that_is_put_back_in_its_pane_has_the_words_with_both_pictures_where_they_stood(cx: &mut TestAppContext) {
    let s = scene(cx, "cited-pictures-restart");
    let before = s.state(cx);
    put_in_a_new_thread(cx, s.handle, &s.view);
    assert_eq!(s.state(cx), before, "the words, the pictures in their places, the passages and what the agent is told");
    assert_eq!(in_the_row(cx, &s.view), [0, 1], "and no picture in the row");
    // The pictures that came with it are in the first message that goes, numbered where they stand.
    forget_told();
    s.send(cx);
    assert_eq!(said(), [s.told()]);
}

#[gpui_kit::test]
fn a_draft_that_is_read_again_has_the_words_with_both_pictures_and_both_passages_and_the_chips_go_to_their_places(cx: &mut TestAppContext) {
    let drafts = crate::testkit::scrollsave::use_test_draft_dir("cited-pictures-reopen");
    let s = scene(cx, "cited-pictures-reopen");
    let before = s.state(cx);
    cx.update(|cx| s.view.read(cx).draft_save_now(cx));
    let keys = cx.update(|cx| s.view.read(cx).current_draft_keys(cx));
    let kept = scrollsave::read_chat_draft_in(drafts.path(), &keys).expect("the draft was kept");
    assert_eq!(kept.files, s.files(), "every file is in the draft, in the order they were put in");
    assert_eq!(kept.chips.len(), 2, "and so are the places of the two pictures");
    comes_up_again(cx, s.handle, &s.view);
    assert_eq!(s.state(cx), before, "the Thread that reads it has the field as it was");
    assert_eq!(in_the_row(cx, &s.view), [0, 1]);
    // Both chips go to their own passage, from the field.
    goes_to_its_passage(cx, s.handle, &s.view, &s.cites[0], 0);
    goes_to_its_passage(cx, s.handle, &s.view, &s.cites[1], 1);
    assert_eq!(made_of(&s.cites[1]).cited.comment, "second comment", "each chip has the comment that it had");
    // A window that ends after the draft was read, before anything was written, leaves the draft on the disk as it was, and the next one reads it whole.
    assert_eq!(scrollsave::read_chat_draft_in(drafts.path(), &keys), Some(kept.clone()), "the draft is as it was kept");
    comes_up_again(cx, s.handle, &s.view);
    assert_eq!(s.state(cx), before, "read a second time, it is the same field");
    assert_eq!(scrollsave::read_chat_draft_in(drafts.path(), &keys), Some(kept), "and it is on the disk, whole");
}

#[gpui_kit::test]
fn a_draft_with_a_picture_whose_file_is_gone_keeps_the_chip_and_the_card_and_the_message_goes_when_the_file_is_back(cx: &mut TestAppContext) {
    let drafts = crate::testkit::scrollsave::use_test_draft_dir("cited-pictures-gone");
    let s = scene(cx, "cited-pictures-gone");
    let before = s.state(cx);
    cx.update(|cx| s.view.read(cx).draft_save_now(cx));
    let keys = cx.update(|cx| s.view.read(cx).current_draft_keys(cx));
    let first = PathBuf::from(&s.pictures[0]);
    let bytes = std::fs::read(&first).unwrap();
    std::fs::remove_file(&first).unwrap();
    comes_up_again(cx, s.handle, &s.view);
    assert_eq!(s.state(cx).0, before.0, "the words come back whole");
    assert_eq!(s.state(cx).1, s.places(), "both chips are in their places");
    assert_eq!(chips(cx, &s.view), s.files(), "every file is among the files, the one that is not there in its place");
    cx.update(|cx| {
        let view = s.view.read(cx);
        assert!(view.is_missing(&s.pictures[0]) && !view.is_missing(&s.pictures[1]), "the card of the first says that its file is not there, and the other is a file");
    });
    // A letter written after it saves the draft with the chip and the path of the file that is not there: a window that ends then loses neither.
    cx.update_window(s.handle, |_, window, cx| s.view.update(cx, |view, cx| view.composer.update(cx, |input, cx| input.insert(" more", window, cx)))).unwrap();
    cx.update(|cx| s.view.read(cx).draft_save_now(cx));
    let saved = scrollsave::read_chat_draft_in(drafts.path(), &keys).expect("the draft was kept");
    assert_eq!(saved.files, s.files(), "the draft keeps the path of the file that is not there");
    assert_eq!(saved.chips.len(), 2, "and the places of both pictures");
    // The message does not go while the file is not there, and says which it is.
    forget_told();
    s.send(cx);
    assert_eq!(said_count(), 0, "nothing was said to the agent");
    let named: Vec<String> = cx.update(|cx| all_notes(&s.terminal, cx)).into_iter().filter(|line| line.contains("first.png")).collect();
    assert_eq!(named.len(), 1, "the file is named: {named:?}");
    // The file is back, and the same press sends the message whole.
    std::fs::write(&first, bytes).unwrap();
    s.send(cx);
    let sent = said();
    assert_eq!(sent.len(), 1, "the message went once the file was back: {sent:?}");
    assert_eq!(sent[0].1, s.told().1, "with the pictures in the order of the labels and the passages after them");
    assert!(sent[0].0.contains(&inline_media::label(1)) && sent[0].0.contains(&inline_media::label(2)), "and a label where each picture stands: {:?}", sent[0].0);
}

#[gpui_kit::test]
fn the_x_on_the_card_of_a_picture_that_is_not_there_takes_its_chip_out_of_the_words_and_the_second_picture_is_the_first(cx: &mut TestAppContext) {
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir("cited-pictures-gone-x");
    let s = scene(cx, "cited-pictures-gone-x");
    cx.update(|cx| s.view.read(cx).draft_save_now(cx));
    std::fs::remove_file(&s.pictures[0]).unwrap();
    comes_up_again(cx, s.handle, &s.view);
    s.x_on(cx, &s.pictures[0]);
    cx.update(|cx| assert!(!s.view.read(cx).is_missing(&s.pictures[0]), "the card is off and the field says nothing of a file that is not there"));
    assert_eq!(chips(cx, &s.view), [s.cites[0].clone(), s.cites[1].clone(), s.pictures[1].clone()]);
    forget_told();
    s.send(cx);
    let sent = said();
    assert_eq!(sent.len(), 1, "the message goes: {sent:?}");
    assert_eq!(sent[0].0, format!("Compare\n\nthen{}\n\nand decide.", inline_media::label(1)), "with the picture that is there, numbered as the first");
    assert_eq!(sent[0].1, [s.pictures[1].clone(), s.cites[0].clone(), s.cites[1].clone()]);
}

/// The message as the agent tells it back into the Thread, and where it stands among the items.
fn told_back(cx: &mut TestAppContext, terminal: &Entity<Terminal>, view: &Entity<ChatView>, message: &(String, Vec<String>)) -> usize {
    cx.update(|cx| {
        terminal.update(cx, |terminal, cx| terminal.hears(&[Event::User { text: message.0.clone(), queued: false, files: message.1.clone() }], cx));
        view.update(cx, |view, cx| view.sync(cx));
    });
    cx.run_until_parked();
    cx.update(|cx| terminal.read(cx).chat().expect("a Thread").items.iter().rposition(|item| matches!(item, Item::User { .. }))).expect("the message is there")
}

/// A press of the pointer on the file `at` of the message `ix` that was sent.
fn press_sent_chip(cx: &mut TestAppContext, handle: AnyWindowHandle, ix: usize, at: usize) {
    cx.update_window(handle, |_, window, cx| super::edit_and_revert::click_named(window, cx, &format!("user-file-{}", ix * 100 + at))).unwrap();
    cx.run_until_parked();
}

#[gpui_kit::test]
fn both_chips_of_the_message_that_was_sent_go_back_to_their_own_passage_after_a_paragraph_was_moved(cx: &mut TestAppContext) {
    let s = scene(cx, "cited-pictures-sent-jumps");
    // A paragraph is moved with its picture, and the message goes.
    let words = field(cx, &s.view);
    cx.update(|cx| select(&s.view, 0..words.find("then").unwrap(), cx));
    dispatch_action(cx, s.handle, Box::new(Cut));
    let last = field(cx, &s.view).find("and decide.").unwrap();
    caret_to(cx, s.handle, &s.view, last);
    dispatch_action(cx, s.handle, Box::new(Paste));
    forget_told();
    s.send(cx);
    let sent = said();
    assert_eq!(sent.len(), 1, "{sent:?}");
    let ix = told_back(cx, &s.terminal, &s.view, &sent[0]);
    let at = |path: &str| sent[0].1.iter().position(|file| file == path).expect("the passage went with the message");
    // The chip of the second passage first: the list is taken to the second of the paragraphs that say the same, and it is lit where it was said.
    press_sent_chip(cx, s.handle, ix, at(&s.cites[1]));
    cx.update(|cx| {
        let view = s.view.read(cx);
        assert_eq!((view.lit_item(), view.hit_nth()), (Some(1), 1), "the answer is lit at the last paragraph");
        assert!(view.cite_returns(), "Back has somewhere to put the list");
    });
    assert!(cx.update_window(s.handle, |_, window, cx| s.view.update(cx, |view, cx| view.cite_back(window, cx))).unwrap(), "Back was this one's");
    cx.update_window(s.handle, |_, window, cx| assert!(s.view.read(cx).focus.is_focused(window), "the keyboard is in the field again")).unwrap();
    press_sent_chip(cx, s.handle, ix, at(&s.cites[0]));
    cx.update(|cx| assert_eq!((s.view.read(cx).lit_item(), s.view.read(cx).hit_nth()), (Some(1), 0), "and the first goes to the first"));
    // Nothing of this was said to the agent: the only message that went is the one that was sent.
    assert_eq!(said_count(), 1);
}

#[gpui_kit::test]
fn after_the_thread_began_again_each_chip_asks_the_window_for_the_place_in_the_reply_that_it_was_picked_in(cx: &mut TestAppContext) {
    let s = scene(cx, "cited-pictures-restarted-session");
    let places_before = [place_of(cx, &s.terminal, &s.cites[0]), place_of(cx, &s.terminal, &s.cites[1])];
    assert_eq!(places_before[0], passages::Place::At { item: 1, part: 0, parts: 1 });
    assert_eq!(places_before[1], passages::Place::At { item: 1, part: 3, parts: 1 });
    let items = cx.update(|cx| s.terminal.read(cx).chat().expect("a Thread").items.clone());
    // The Thread begins again in another session: the answer is not in it, and the chips are still in the field.
    let again = [
        Event::Reset,
        Event::Hello { who: "Claude Code".into(), cwd: "/w".into(), ready: true, session: Some("s2".into()) },
        Event::User { text: "Another start".into(), queued: false, files: Vec::new() },
    ];
    cx.update(|cx| s.terminal.update(cx, |terminal, cx| terminal.hears(&again, cx)));
    let heard = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    let hear = heard.clone();
    let _subscription = cx.update(|cx| {
        cx.subscribe(&s.view, move |_, event: &ChatEvent, _| {
            if let ChatEvent::QuoteSource { session, anchor, .. } = event {
                hear.borrow_mut().push((session.clone(), anchor.clone()));
            }
        })
    });
    for path in &s.cites {
        cx.update(|cx| s.view.update(cx, |view, cx| view.jump_to_cite(path, cx)));
    }
    let heard = heard.borrow().clone();
    assert_eq!(heard.len(), 2, "each chip asked the window to show its reply: {}", heard.len());
    assert!(heard.iter().all(|(session, _)| session == "s1"), "the reply of the session that said it");
    // The place that each asked for is the paragraph that it was picked in, in the reply as it was said.
    assert_eq!(passages::place_in(&items, &heard[0].1), places_before[0]);
    assert_eq!(passages::place_in(&items, &heard[1].1), places_before[1]);
}

#[gpui_kit::test]
fn the_whole_round_of_two_comments_and_two_pictures_in_the_order_that_it_is_made_leaves_each_picture_in_its_place(cx: &mut TestAppContext) {
    let drafts = crate::testkit::scrollsave::use_test_draft_dir("cited-pictures-round");
    let s = scene(cx, "cited-pictures-round");
    let chip = inline_media::CHIP_WORDS;
    // The message goes, and the arrow up brings it back into the field.
    forget_told();
    s.send(cx);
    assert_eq!(said(), [s.told()]);
    let brought = cx.update_window(s.handle, |_, window, cx| s.view.update(cx, |view, cx| view.recall_step(true, window, cx))).unwrap();
    assert!(brought, "the arrow up is the history's while the field has nothing in it");
    let before = s.state(cx);
    assert_eq!(before.0, s.words());
    assert_eq!(before.1, s.places(), "both pictures are where they were");
    // The x on the first picture, and Undo.
    s.x_on(cx, &s.pictures[0]);
    undo(cx, s.handle);
    assert_eq!(s.state(cx), before, "Undo gives the picture back where it stood");
    // The first paragraph is moved behind the second, with its picture.
    let words = field(cx, &s.view);
    cx.update(|cx| select(&s.view, 0..words.find("then").unwrap(), cx));
    dispatch_action(cx, s.handle, Box::new(Cut));
    let last = field(cx, &s.view).find("and decide.").unwrap();
    caret_to(cx, s.handle, &s.view, last);
    dispatch_action(cx, s.handle, Box::new(Paste));
    let moved = s.state(cx);
    assert_eq!(moved.0, format!("then{chip}\n\nCompare{chip}\n\nand decide."));
    assert_eq!(moved.1, [(4..4 + CHIP, s.pictures[1].clone()), (13 + CHIP..13 + 2 * CHIP, s.pictures[0].clone())], "each picture is after its own paragraph");
    // The Thread is put back in its pane, as a switch of the agent does, and its words are read again from the draft, as a window that comes later has them.
    put_in_a_new_thread(cx, s.handle, &s.view);
    assert_eq!(s.state(cx), moved, "the Thread that takes the place has the field as it was");
    cx.update(|cx| s.view.read(cx).draft_save_now(cx));
    let keys = cx.update(|cx| s.view.read(cx).current_draft_keys(cx));
    let kept = scrollsave::read_chat_draft_in(drafts.path(), &keys).expect("the draft was kept");
    assert_eq!(kept.chips.len(), 2, "the places of both pictures are in the draft");
    comes_up_again(cx, s.handle, &s.view);
    assert_eq!(s.state(cx), moved, "and so has the Thread that reads the draft");
    // Both chips go to their own passage.
    goes_to_its_passage(cx, s.handle, &s.view, &s.cites[0], 0);
    goes_to_its_passage(cx, s.handle, &s.view, &s.cites[1], 1);
    // And the message goes with the pictures numbered where they stand now.
    forget_told();
    s.send(cx);
    let numbered = format!("then{}\n\nCompare{}\n\nand decide.", inline_media::label(1), inline_media::label(2));
    assert_eq!(said(), [(numbered, vec![s.pictures[1].clone(), s.pictures[0].clone(), s.cites[0].clone(), s.cites[1].clone()])]);
}

#[gpui_kit::test]
fn the_arrow_of_a_sent_message_brings_each_picture_back_as_a_chip_where_it_stood_and_the_x_on_the_first_numbers_the_second_as_the_first(cx: &mut TestAppContext) {
    let s = scene(cx, "cited-pictures-arrow");
    forget_told();
    s.send(cx);
    let sent = said();
    assert_eq!(sent, [s.told()]);
    let ix = told_back(cx, &s.terminal, &s.view, &sent[0]);
    cx.update_window(s.handle, |_, window, cx| s.view.update(cx, |view, cx| view.revert_to_here(ix, false, window, cx))).unwrap();
    cx.run_until_parked();
    // The words are in the field with a chip where each picture stood, and no label that counts the pictures of a message that was said once.
    let back = s.state(cx);
    assert_eq!(back.0, s.words(), "the words of the message, each picture where it stood");
    assert_eq!(back.1, s.places(), "as chips, which the field counts where they stand");
    assert_eq!(back.2, s.told().1, "with the files of the message in the order that it told them");
    assert_eq!(in_the_row(cx, &s.view), [2, 3], "the row holds the passages and no picture");
    assert_eq!((back.3.text.clone(), back.3.files.clone()), s.told(), "and said again as it is, it is what was said");
    let end = back.0.len();
    assert_eq!(cx.update(|cx| s.view.read(cx).composer.read(cx).selected_range()), end..end, "the caret is at the end of the words");
    // The x on the first picture: the second is the first one now.
    s.x_on(cx, &s.pictures[0]);
    let told = said_now(cx, &s.view);
    assert_eq!(told.text, format!("Compare\n\nthen{}\n\nand decide.", inline_media::label(1)), "the second picture is numbered as the first");
    assert_eq!(told.files, [s.pictures[1].clone(), s.cites[0].clone(), s.cites[1].clone()]);
    // Undo gives the first back where it stood, and the message goes as it went the first time.
    undo(cx, s.handle);
    assert_eq!(s.state(cx), back);
    forget_told();
    s.send(cx);
    assert_eq!(said(), [s.told()]);
}

#[gpui_kit::test]
fn the_arrow_of_a_sent_message_over_a_draft_gives_its_chips_to_the_thread_that_takes_the_pane_and_undo_gives_the_draft_back(cx: &mut TestAppContext) {
    let s = scene(cx, "cited-pictures-arrow-restart");
    forget_told();
    s.send(cx);
    let sent = said();
    let ix = told_back(cx, &s.terminal, &s.view, &sent[0]);
    write(cx, s.handle, &s.view, "my draft");
    cx.update_window(s.handle, |_, window, cx| s.view.update(cx, |view, cx| view.revert_to_here(ix, false, window, cx))).unwrap();
    cx.run_until_parked();
    let back = s.state(cx);
    assert_eq!(back.0, s.words());
    assert_eq!(back.1, s.places());
    // The pane puts a new Thread in the place of this one, which is what the arrow asks of the window: it is given the words with their chips, the draft that was put aside and the files.
    put_in_a_new_thread(cx, s.handle, &s.view);
    assert_eq!(s.state(cx), back, "the Thread that takes the place has the field as the arrow left it");
    assert_eq!(in_the_row(cx, &s.view), [2, 3], "and no picture is in the row");
    // One Undo takes the words of the message away, with the chips that took a step each to be written, and gives the draft back.
    undo(cx, s.handle);
    assert_eq!(field(cx, &s.view), "my draft", "the draft that the arrow put aside is back");
    // And one Redo gives the words back with both pictures in them.
    dispatch_action(cx, s.handle, Box::new(Redo));
    assert_eq!(s.state(cx), back, "the words of the message are back, each picture where it stood");
}

#[gpui_kit::test]
fn the_x_on_a_picture_in_the_box_that_edits_a_sent_message_is_undone_and_redone_with_its_label_and_the_files_keep_the_numbers_of_the_labels(cx: &mut TestAppContext) {
    let s = scene(cx, "cited-pictures-box");
    forget_told();
    s.send(cx);
    let sent = said();
    let ix = told_back(cx, &s.terminal, &s.view, &sent[0]);
    assert!(cx.update_window(s.handle, |_, window, cx| s.view.update(cx, |view, cx| view.open_edit(ix, window, cx))).unwrap(), "the box is open on the message");
    // The window is drawn with the box in it, so that the keys go to its words.
    let frame = |cx: &mut TestAppContext| {
        cx.update_window(s.handle, |_, window, cx| {
            let _ = frames_of(window, cx);
        })
        .unwrap()
    };
    frame(cx);
    // What the box holds: its words, and the files that go along with them.
    let in_the_box = |cx: &mut TestAppContext| -> (String, Vec<String>) {
        cx.update(|cx| {
            let edit = s.view.read(cx).editing.as_ref().expect("the box is open");
            (edit.field.read(cx).value().to_string(), edit.files.clone())
        })
    };
    let before = in_the_box(cx);
    assert_eq!(before, s.told(), "the words as they were said, and every file that went along");
    // The x on the first picture takes its file off and its label out of the words: the second picture is the first one now.
    cx.update(|cx| s.view.update(cx, |view, cx| view.edit_drop(0, cx)));
    cx.run_until_parked();
    let off = in_the_box(cx);
    assert_eq!(off.0, format!("Compare\n\nthen{}\n\nand decide.", inline_media::label(1)), "the label of the picture is out of the words");
    assert_eq!(off.1, [s.pictures[1].clone(), s.cites[0].clone(), s.cites[1].clone()], "and the file is off the box");
    // Undo gives the label back, and the file with it where it was: each label names the file that it named.
    frame(cx);
    undo(cx, s.handle);
    assert_eq!(in_the_box(cx), before, "the words and the files are as they were said");
    // Redo takes the label out again, and the file with it.
    frame(cx);
    dispatch_action(cx, s.handle, Box::new(Redo));
    assert_eq!(in_the_box(cx), off);
    // A letter that is typed after the x leaves the files as they are, and so does the Undo that takes it back: only the words of the x bring its file.
    cx.update_window(s.handle, |_, window, cx| {
        s.view.update(cx, |view, cx| {
            let field = view.editing.as_ref().expect("the box is open").field.clone();
            field.update(cx, |input, cx| input.insert(" and more", window, cx));
        })
    })
    .unwrap();
    cx.run_until_parked();
    assert_eq!(in_the_box(cx).1, off.1, "the files stay as they are under words that are not those of the x");
    frame(cx);
    undo(cx, s.handle);
    assert_eq!(in_the_box(cx), off, "the letters are taken back, and the file is still off");
    frame(cx);
    undo(cx, s.handle);
    assert_eq!(in_the_box(cx), before, "and the next Undo is the one of the x");
}

/// A letter typed at the start of the field, where no chip stands.
fn type_letter(cx: &mut TestAppContext, s: &Scene, letter: &str) {
    caret_to(cx, s.handle, &s.view, 0);
    cx.update_window(s.handle, |_, window, cx| s.view.update(cx, |view, cx| view.composer.update(cx, |input, cx| input.insert(letter, window, cx)))).unwrap();
    cx.run_until_parked();
}

#[gpui_kit::test]
fn the_x_on_a_picture_in_the_words_is_undone_and_redone_and_the_file_goes_off_again_with_its_chip_and_not_into_the_row(cx: &mut TestAppContext) {
    let s = scene(cx, "cited-pictures-x-redo");
    let start = s.state(cx);
    s.x_on(cx, &s.pictures[0]);
    let off = s.state(cx);
    assert_eq!(off.2, [s.cites[0].clone(), s.cites[1].clone(), s.pictures[1].clone()], "the picture is off the files with its chip");
    undo(cx, s.handle);
    assert_eq!(s.state(cx), start, "Undo gives back the chip, the file in its place and the numbers of the labels");
    // Redo takes the chip out of the words again, and the file goes off with it: the row has no thumbnail of a picture that the message does not have.
    dispatch_action(cx, s.handle, Box::new(Redo));
    assert_eq!(s.state(cx), off, "the words, the place of the other picture, the files and what the agent is told are as the x left them");
    assert_eq!(in_the_row(cx, &s.view), [0, 1], "and no file of a picture that is not in the words is left in the row");
    // Undo and Redo go on as often as they are pressed, and each Undo gives the picture back in its place.
    undo(cx, s.handle);
    assert_eq!(s.state(cx), start);
    dispatch_action(cx, s.handle, Box::new(Redo));
    assert_eq!(s.state(cx), off);
    assert_eq!(in_the_row(cx, &s.view), [0, 1]);
    // The message that goes now has one picture, and it is the first.
    forget_told();
    s.send(cx);
    assert_eq!(
        said(),
        [(format!("Compare\n\nthen{}\n\nand decide.", inline_media::label(1)), vec![s.pictures[1].clone(), s.cites[0].clone(), s.cites[1].clone()])],
        "the picture that was taken off is not told to the agent"
    );
}

#[gpui_kit::test]
fn a_letter_typed_after_the_undo_of_an_x_makes_the_redo_the_fields_own_and_the_picture_stays_with_its_chip(cx: &mut TestAppContext) {
    let s = scene(cx, "cited-pictures-x-redo-letter");
    let start = s.state(cx);
    s.x_on(cx, &s.pictures[0]);
    undo(cx, s.handle);
    assert_eq!(s.state(cx), start);
    type_letter(cx, &s, "x");
    assert!(field(cx, &s.view).contains('x'), "the letter is in the words");
    let typed = s.state(cx);
    assert_eq!(typed.1.len(), 2, "both pictures stand in the words");
    dispatch_action(cx, s.handle, Box::new(Redo));
    assert_eq!(s.state(cx), typed, "the field has no step to give back, and the picture is not taken off behind the letter");
    assert_eq!(in_the_row(cx, &s.view), [0, 1]);
}

#[gpui_kit::test]
fn a_draft_saved_after_the_redo_of_an_x_has_no_file_of_the_picture_and_reads_again_as_the_field_was_and_another_thread_keeps_its_own(cx: &mut TestAppContext) {
    let drafts = crate::testkit::scrollsave::use_test_draft_dir("cited-pictures-x-redo-reopen");
    let s = scene(cx, "cited-pictures-x-redo-reopen");
    let keys = cx.update(|cx| s.view.read(cx).current_draft_keys(cx));
    let theirs = vec!["another-thread-of-the-window".to_string()];
    assert!(!keys.contains(&theirs[0]));
    scrollsave::write_chat_draft_in(drafts.path(), &theirs, &scrollsave::ChatDraft { text: "words of another Thread".into(), ..Default::default() }).unwrap();
    s.x_on(cx, &s.pictures[0]);
    let off = s.state(cx);
    undo(cx, s.handle);
    dispatch_action(cx, s.handle, Box::new(Redo));
    assert_eq!(s.state(cx), off, "the field is as the x left it");
    cx.update(|cx| s.view.read(cx).draft_save_now(cx));
    let kept = scrollsave::read_chat_draft_in(drafts.path(), &keys).expect("the draft was kept");
    assert_eq!(kept.files, off.2, "the draft has the files that the field has, and not the file of the picture that was taken off");
    assert_eq!(kept.chips.len(), 1, "and the place of the picture that is left");
    comes_up_again(cx, s.handle, &s.view);
    assert_eq!(s.state(cx), off, "the Thread that reads it has the field as the Redo left it");
    assert_eq!(in_the_row(cx, &s.view), [0, 1]);
    assert_eq!(scrollsave::read_chat_draft_in(drafts.path(), &theirs).map(|draft| draft.text), Some("words of another Thread".to_string()), "the draft of another Thread is as it was");
}

#[gpui_kit::test]
fn the_x_on_a_card_of_the_row_is_undone_and_redone_with_both_pictures_where_they_stand_and_a_letter_makes_the_redo_the_fields_own(cx: &mut TestAppContext) {
    let s = scene(cx, "cited-pictures-row-x-redo");
    let start = s.state(cx);
    cx.update(|cx| s.view.update(cx, |view, cx| view.detach(0, cx)));
    cx.run_until_parked();
    let off = s.state(cx);
    assert_eq!(off.2, [s.cites[1].clone(), s.pictures[0].clone(), s.pictures[1].clone()], "the first passage is off the files");
    assert_eq!(off.1, s.places(), "and both pictures stand where they stood");
    undo(cx, s.handle);
    assert_eq!(s.state(cx), start, "Undo gives the card back in its place");
    // Redo takes the card off again, as the x did, and does not leave it in the row.
    dispatch_action(cx, s.handle, Box::new(Redo));
    assert_eq!(s.state(cx), off);
    undo(cx, s.handle);
    assert_eq!(s.state(cx), start, "and the Undo after it gives it back once more");
    // A letter typed after the Undo is the last step: the Redo is the field's own, and the card stays.
    type_letter(cx, &s, "x");
    let typed = s.state(cx);
    dispatch_action(cx, s.handle, Box::new(Redo));
    assert_eq!(s.state(cx), typed, "the card is not taken off behind the letter");
}

#[gpui_kit::test]
fn the_x_on_a_picture_in_the_words_and_then_the_x_on_a_card_are_undone_and_redone_in_the_order_that_they_were_made(cx: &mut TestAppContext) {
    let s = scene(cx, "cited-pictures-x-both-redo");
    let start = s.state(cx);
    s.x_on(cx, &s.pictures[0]);
    let picture_off = s.state(cx);
    cx.update(|cx| s.view.update(cx, |view, cx| view.detach(0, cx)));
    cx.run_until_parked();
    let both_off = s.state(cx);
    assert_eq!(both_off.2, [s.cites[1].clone(), s.pictures[1].clone()], "the first passage and the first picture are off the files");
    // Undo gives back the card first, and the picture after it: the order that they went in, the other way round.
    undo(cx, s.handle);
    assert_eq!(s.state(cx), picture_off);
    undo(cx, s.handle);
    assert_eq!(s.state(cx), start);
    // Redo takes them off in the order that they were taken off: the picture, and the card after it. Neither stays in the row.
    dispatch_action(cx, s.handle, Box::new(Redo));
    assert_eq!(s.state(cx), picture_off);
    dispatch_action(cx, s.handle, Box::new(Redo));
    assert_eq!(s.state(cx), both_off);
    assert_eq!(in_the_row(cx, &s.view), [0], "only the second passage is in the row, and the picture that is left stands in the words");
}

#[gpui_kit::test]
fn the_card_of_a_picture_whose_file_went_is_taken_off_again_by_redo_and_comes_back_by_undo_while_the_file_is_not_there(cx: &mut TestAppContext) {
    let s = scene(cx, "cited-pictures-x-redo-gone");
    s.x_on(cx, &s.pictures[0]);
    let off = s.state(cx);
    std::fs::remove_file(&s.pictures[0]).unwrap();
    undo(cx, s.handle);
    assert!(cx.update(|cx| s.view.read(cx).is_missing(&s.pictures[0])), "the card says that the file is not there");
    dispatch_action(cx, s.handle, Box::new(Redo));
    assert_eq!(s.state(cx), off, "Redo takes the chip and the card off again");
    assert!(!cx.update(|cx| s.view.read(cx).is_missing(&s.pictures[0])), "and the card of a file that is not there goes with it: the message has nothing to wait for");
    undo(cx, s.handle);
    assert_eq!(s.state(cx).1, s.places(), "Undo gives the chip back");
    assert!(cx.update(|cx| s.view.read(cx).is_missing(&s.pictures[0])), "with the card, as the file is still not there");
}

#[gpui_kit::test]
fn go_back_to_here_over_a_message_whose_picture_file_went_keeps_the_words_and_both_chips_and_the_message_does_not_go_without_the_file(cx: &mut TestAppContext) {
    let s = scene(cx, "cited-pictures-back-gone");
    forget_told();
    s.send(cx);
    let sent = said();
    assert_eq!(sent, [s.told()]);
    let ix = told_back(cx, &s.terminal, &s.view, &sent[0]);
    // The file of the first picture goes while the message stands in the Thread.
    let first = PathBuf::from(&s.pictures[0]);
    let bytes = std::fs::read(&first).unwrap();
    std::fs::remove_file(&first).unwrap();
    cx.update_window(s.handle, |_, window, cx| s.view.update(cx, |view, cx| view.revert_to_here(ix, false, window, cx))).unwrap();
    cx.run_until_parked();
    let back = s.state(cx);
    assert_eq!(back.0, s.words(), "the words of the message come back whole");
    assert_eq!(back.1, s.places(), "with a chip where each picture stood, the one whose file went as well");
    assert_eq!(back.2, s.told().1, "and every file of the message in the order that it told them, the one that is not there in its place");
    cx.update(|cx| {
        let view = s.view.read(cx);
        assert!(view.is_missing(&s.pictures[0]) && !view.is_missing(&s.pictures[1]), "the card of the first says that its file is not there, and the other is a file");
    });
    assert_eq!(in_the_row(cx, &s.view), [2, 3], "the row holds the passages and no picture: the card of a picture stands in the words");
    // The pane puts a new Thread in the place of this one, which is what Go back to here asks of the window: it is given the words, the chips and the files, and the file that is not there goes on as a card.
    put_in_a_new_thread(cx, s.handle, &s.view);
    assert_eq!(s.state(cx), back, "the Thread that takes the place has the field as it was left, the chip of the picture whose file went as well");
    cx.update(|cx| {
        let view = s.view.read(cx);
        assert!(view.is_missing(&s.pictures[0]) && !view.is_missing(&s.pictures[1]), "and the card of the first still says that its file is not there");
    });
    assert_eq!(in_the_row(cx, &s.view), [2, 3], "and the row holds no picture");
    // The message does not go while the file is not there, and the file is named by the card and not by a word that it was not attached.
    forget_told();
    s.send(cx);
    assert_eq!(said_count(), 0, "nothing was said to the agent");
    let named: Vec<String> = cx.update(|cx| all_notes(&s.terminal, cx)).into_iter().filter(|line| line.contains("first.png")).collect();
    assert_eq!(named.len(), 1, "the file is named once: {named:?}");
    assert_eq!(s.state(cx), back, "and the words, the chips and the files stay as they were");
    // The file is back, and the same press sends the message as it went the first time.
    std::fs::write(&first, bytes).unwrap();
    s.send(cx);
    assert_eq!(said(), [s.told()], "the message goes whole once the file is back");
}

#[gpui_kit::test]
fn an_old_draft_with_the_chips_of_two_pictures_and_no_file_for_them_has_the_chips_in_their_places_and_a_card_for_the_file_that_is_gone(cx: &mut TestAppContext) {
    let drafts = crate::testkit::scrollsave::use_test_draft_dir("cited-pictures-old-draft");
    let dir = crate::testkit::scratch::fresh("cited-pictures-old-draft");
    let (gone, kept) = (shot(&dir, "gone.png", 1), shot(&dir, "kept.png", 2));
    let (_guard, handle, terminal, view) = opened(cx);
    let chip = inline_media::CHIP_WORDS;
    let words = format!("One{chip}\n\ntwo{chip}\n\nend");
    let (at_gone, at_kept) = (3..3 + CHIP, 8 + CHIP..8 + 2 * CHIP);
    // A draft that an earlier build kept: the chip of each picture is in it, and no file.
    let saved_chip = |at: Range<usize>, path: &PathBuf| scrollsave::SavedChip { start: at.start, end: at.end, id: inline_media::token_id(&text(path)), label: chip.to_string() };
    let old = scrollsave::ChatDraft { text: words.clone(), chips: vec![saved_chip(at_gone.clone(), &gone), saved_chip(at_kept.clone(), &kept)], ..Default::default() };
    let keys = cx.update(|cx| view.read(cx).current_draft_keys(cx));
    scrollsave::write_chat_draft_in(drafts.path(), &keys, &old).unwrap();
    // The file of the first picture is gone when the draft is read.
    let bytes = std::fs::read(&gone).unwrap();
    std::fs::remove_file(&gone).unwrap();
    comes_up_again(cx, handle, &view);
    assert_eq!(field(cx, &view), words, "the words come back as they were kept");
    assert_eq!(places(cx, &view), [(at_gone, text(&gone)), (at_kept, text(&kept))], "with the chip of each picture where it stood");
    assert_eq!(chips(cx, &view), [text(&gone), text(&kept)], "and a file behind each chip, the one that is not there as a card, in the order of the chips");
    cx.update(|cx| {
        let view = view.read(cx);
        assert!(view.is_missing(&text(&gone)) && !view.is_missing(&text(&kept)), "the card says that the file is not there, and the picture that is there is a file");
    });
    // The next save keeps the path of the file that is not there, so that the card is there when the draft is read again.
    cx.update(|cx| view.read(cx).draft_save_now(cx));
    let kept_now = scrollsave::read_chat_draft_in(drafts.path(), &keys).expect("the draft was kept");
    assert_eq!(kept_now.files, [text(&gone), text(&kept)]);
    assert_eq!(kept_now.chips.len(), 2);
    // The message does not go while the file is not there, and names it.
    forget_told();
    send(cx, handle, &view);
    cx.run_until_parked();
    assert_eq!(said_count(), 0, "nothing was said to the agent");
    let named: Vec<String> = cx.update(|cx| all_notes(&terminal, cx)).into_iter().filter(|line| line.contains("gone.png")).collect();
    assert_eq!(named.len(), 1, "the file is named: {named:?}");
    // The file is back, and the same press sends the words with a label where each picture stands.
    std::fs::write(&gone, bytes).unwrap();
    send(cx, handle, &view);
    cx.run_until_parked();
    assert_eq!(said(), [(format!("One{}\n\ntwo{}\n\nend", inline_media::label(1), inline_media::label(2)), vec![text(&gone), text(&kept)])]);
}
