//! The files that a Thread names, on a share that answers long after the Thread has stopped looking for it (`stuck_disk::held_disk`: the share says what it has when the test lets it, and not after a time that a
//! made clock can be set against): the Thread is drawn when the share has answered and not at the next key; the folders that the agent has besides its own are heard as the Thread's own is, and a folder that the
//! Thread has left is not; and the reader stands where he stood, in the answer that gets its chips, and in the one that he comes back to after they came. No folder is asked about a path that nothing names, and
//! no frame waits for the share. The folder is a real one that could be read at once, and no agent runs.

use super::links_responsive::{chips, hear_the_folder, said_whole};
use super::mentions_and_drafts::a_project;
use super::message_time::{Boxes, boxes, pass, settle, size_to, tell, user};
use super::more_folders_at::told;
use super::*;
use crate::chat::{Event, Item};
use crate::stuck_disk::{PATIENCE, is_out};
use crate::testkit::stuck_disk::{ASKED_LATE_HERE, PATIENCE_QUICK, QUICK_HERE, WAITED_LATE_HERE, held_disk, said_of, slow_disk, until_said};
use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

/// A Thread in a window of 860 by `height` whose agent works in a project of its own, with the wait for a folder held to one moment, as the frames of the app hold it.
fn a_thread_in(cx: &mut TestAppContext, name: &str, height: f32) -> (WindowGuard, AnyWindowHandle, Entity<Terminal>, Entity<ChatView>, PathBuf) {
    let (guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
    let dir = a_project(name);
    terminal.update(cx, |terminal, _| terminal.cwd = Some(dir.clone()));
    size_to(cx, handle, 860.0, height);
    pass(cx, handle, &view, 2_000);
    QUICK_HERE.with(|quick| quick.set(PATIENCE_QUICK));
    (guard, handle, terminal, view, dir)
}

/// How many times the Thread is told to draw itself from here on. A frame that the test draws by hand is a `notify` too, so a test that asks whether something told the Thread draws no frame between.
fn count_draws(cx: &mut TestAppContext, view: &Entity<ChatView>) -> Rc<Cell<usize>> {
    let drawn = Rc::new(Cell::new(0));
    let counting = drawn.clone();
    cx.update(|cx| cx.observe(view, move |_, _| counting.set(counting.get() + 1)).detach());
    drawn
}

/// The thread of the disk wakes the window's task when a share has said what it has, which the scheduler of the test platform calls "not deterministic" unless it is told that a real thread is meant to be here.
fn hear_the_disk(cx: &mut TestAppContext) -> super::super::late_links::HearsTheDisk {
    cx.executor().allow_parking();
    super::super::late_links::hear_the_disk_in_this_test()
}

fn asked_late() -> usize {
    ASKED_LATE_HERE.with(Cell::get)
}

/// Fourteen turns: a question, and an answer of two paragraphs, the first of which names two files that are there and one that is not. Far more rows than the window holds.
fn a_long_thread() -> Vec<Event> {
    let mut told = Vec::new();
    for n in 0..14 {
        told.push(user(&format!("question {n}")));
        told.push(said_whole(&format!("It is in `src/lib.rs` and `README.md`, not in `gone_{n}.rs`.\n\n{}", "A second paragraph that names no file. ".repeat(12))));
    }
    told
}

/// The place in the log of each answer of the Thread.
fn answers_of(cx: &mut TestAppContext, terminal: &Entity<Terminal>) -> Vec<usize> {
    cx.update(|cx| {
        let log = terminal.read(cx).chat().expect("a conversation");
        log.items.iter().enumerate().filter(|(_, item)| matches!(item, Item::Said(_))).map(|(at, _)| at).collect()
    })
}

/// The reader is `into` points into the item `item`: the list is put that far into its row and drawn until what eases in has come. A turn of the wheel does not do it: the list works a wheel
/// turn out from the place that the last frame drew, so one that comes before the next frame takes the reader back to where that frame left him, at the end of the Thread.
fn read_in(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, item: usize, into: f32) {
    cx.update(|cx| {
        let row = view.read(cx).list_row_of(item).expect("a row for the item");
        view.update(cx, |view, cx| view.list.update(cx, |list, cx| list.scroll_to_item_at(row, into, cx)));
    });
    pass(cx, handle, view, 2_000);
}

/// Where the reader stands: the item at the top of the list and how far into it, and the boxes of the rows that are in view.
struct Stand {
    top: (usize, f32),
    rows: Boxes,
}

fn standing(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>) -> Stand {
    let rows: Boxes = boxes(cx, handle).into_iter().filter(|(name, _)| name.starts_with("msg-box-") || name.starts_with("chat-said-")).collect();
    let top = cx.update(|cx| {
        let top = view.read(cx).list.read(cx).logical_scroll_top();
        (top.item_ix, f32::from(top.offset_in_item))
    });
    Stand { top, rows }
}

/// The reader is where he was, to the half of a point, with the same rows in view and each of them where and as large as it was.
fn assert_where_he_was(before: &Stand, after: &Stand, when: &str) {
    assert_eq!(before.top.0, after.top.0, "{when}: another item is at the top of the list");
    assert!((before.top.1 - after.top.1).abs() < 0.5, "{when}: the list stood {} points into the item and stands {}", before.top.1, after.top.1);
    assert_eq!(before.rows.keys().collect::<Vec<_>>(), after.rows.keys().collect::<Vec<_>>(), "{when}: other rows are in view");
    for (name, was) in &before.rows {
        let now = after.rows[name];
        assert!(
            (was.0 - now.0).abs() < 1.0 && (was.1 - now.1).abs() < 1.0 && (was.2 - now.2).abs() < 1.0 && (was.3 - now.3).abs() < 1.0,
            "{when}: {name} was {was:?} and is {now:?}"
        );
    }
}

/// The share has said what it has: time goes by for what the Thread waits for and the Thread is drawn, a few times, for the questions that an answer that names many files makes one after the other.
fn hear_everything(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, folder: &Path) {
    for _ in 0..8 {
        hear_the_folder(cx, handle, view, folder, 1);
    }
}

#[gpui_kit::test]
fn a_share_that_answers_long_after_the_thread_has_stopped_looking_draws_the_thread_when_it_answers_and_not_at_the_next_key(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let _hears = hear_the_disk(cx);
    let (_guard, handle, terminal, view, dir) = a_thread_in(cx, "links-late-idle", 760.0);
    let share = held_disk("chip", &dir);
    let (began, waited) = (asked_late(), WAITED_LATE_HERE.with(Cell::get));
    tell(cx, handle, &terminal, &view, vec![user("where is it"), said_whole("It is in `src/lib.rs`.")]);
    pass(cx, handle, &view, 1_000);
    let waited = WAITED_LATE_HERE.with(Cell::get) - waited;
    assert!(chips(cx, handle).is_empty(), "the share has said nothing in the moment: the words are code for now");
    assert!(waited < crate::testkit::slack_below(PATIENCE, Duration::from_secs(1)), "the frames of the first reply waited {waited:?} for a share that does not answer: one moment is all they give it");
    assert_eq!(asked_late() - began, 1, "one file is named, and the share was asked about it once");
    // The Thread looks at the share as often as it will, a dozen times in the first half minute, and then it stops. The share is still out.
    for _ in 0..16 {
        cx.executor().advance_clock(Duration::from_secs(6));
        cx.run_until_parked();
        pass(cx, handle, &view, 100);
    }
    assert!(is_out("chip", &dir), "the share has not said anything yet");
    assert!(cx.update(|cx| view.read(cx).link_polls_are_spent()), "the Thread has looked as many times as it will, and no look is on its way");
    // Nobody types and no frame is drawn by hand. The share answers now, and the Thread is told by the answer.
    let drawn = count_draws(cx, &view);
    cx.run_until_parked();
    let quiet = drawn.get();
    let before = asked_late();
    share.let_go();
    until_said("chip", &dir, 1);
    cx.run_until_parked();
    assert!(drawn.get() > quiet, "the share said it and nothing told the Thread: it would be drawn at the next key, and the chip would come with the wheel");
    settle(cx, handle);
    assert_eq!(chips(cx, handle), ["chat-file-chip-lib.rs"], "the file is a chip once the share has said that it is there");
    assert_eq!(asked_late(), before, "and the share was not asked anything for the answer that came: what it said is what the words are read with");
}

#[gpui_kit::test]
fn a_file_of_a_folder_that_the_agent_has_besides_its_own_is_a_chip_when_that_folder_has_said_it_is_there(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (own, other) = (a_project("links-late-own"), a_project("links-late-other"));
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![told(&[&other])]);
    terminal.update(cx, |terminal, _| terminal.cwd = Some(own.clone()));
    size_to(cx, handle, 860.0, 760.0);
    pass(cx, handle, &view, 2_000);
    QUICK_HERE.with(|quick| quick.set(PATIENCE_QUICK));
    let slow = slow_disk(&other, Duration::from_millis(400));
    let named = other.join("src/lib.rs").display().to_string();
    tell(cx, handle, &terminal, &view, vec![user("where is it"), said_whole(&format!("It is in `{named}`."))]);
    pass(cx, handle, &view, 1_000);
    assert!(chips(cx, handle).is_empty(), "the other folder has said nothing in the moment: the words are code for now");
    hear_the_folder(cx, handle, &view, &other, 1);
    assert_eq!(chips(cx, handle), ["chat-file-chip-lib.rs"], "the folder that the agent has besides its own said it, and its file is a chip, as the Thread's own folder's would be");
    drop(slow);
}

#[gpui_kit::test]
fn the_thread_is_told_by_the_folder_it_is_in_when_that_says_something_late_and_no_more_by_one_it_has_left(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let _hears = hear_the_disk(cx);
    let (_guard, handle, terminal, view, first) = a_thread_in(cx, "links-late-left", 760.0);
    let second = a_project("links-late-in");
    let (old_share, new_share) = (held_disk("chip", &first), held_disk("chip", &second));
    tell(cx, handle, &terminal, &view, vec![user("where is it"), said_whole("It is in `src/lib.rs`.")]);
    pass(cx, handle, &view, 1_000);
    assert!(is_out("chip", &first), "the first folder was asked about the file and has not said");
    // The Thread goes on in another folder: its words are read there, and the first folder is no longer one that it draws from.
    terminal.update(cx, |terminal, _| terminal.cwd = Some(second.clone()));
    pass(cx, handle, &view, 1_000);
    assert!(is_out("chip", &second), "the words are read in the folder that the Thread is in now, and it has not said either");
    let heard = cx.update(|cx| view.read(cx).link_folders_heard());
    assert!(heard.contains(&second) && !heard.contains(&first), "the Thread is told by the folder that it is in and not by the one that it left: {heard:?}");
    let drawn = count_draws(cx, &view);
    cx.run_until_parked();
    let quiet = drawn.get();
    old_share.let_go();
    until_said("chip", &first, 1);
    new_share.let_go();
    until_said("chip", &second, 1);
    cx.run_until_parked();
    assert!(drawn.get() > quiet, "the folder that the Thread is in said its words, and the Thread was told");
    settle(cx, handle);
    assert_eq!(chips(cx, handle), ["chat-file-chip-lib.rs"], "the chip is the one that the folder of the Thread said");
}

#[gpui_kit::test]
fn chips_that_come_late_into_the_answer_that_is_read_move_neither_the_place_in_it_nor_anything_in_view(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, terminal, view, dir) = a_thread_in(cx, "links-late-read", 700.0);
    let share = held_disk("chip", &dir);
    tell(cx, handle, &terminal, &view, a_long_thread());
    pass(cx, handle, &view, 1_000);
    assert!(chips(cx, handle).is_empty(), "the share has said nothing yet: every file is code");
    // The reader is in the answer of the seventh turn, a little way into it: the line that names the files is over the top of the list, and what he reads is the paragraph after it.
    let answers = answers_of(cx, &terminal);
    read_in(cx, handle, &view, answers[6], 40.0);
    let before = standing(cx, handle, &view);
    assert!(before.top.1 > 0.0, "the reader is a little way into an item: {:?}", before.top);
    assert!(before.rows.contains_key(&format!("chat-said-{}", answers[6])), "the answer that he reads is in view: {:?}", before.rows.keys().collect::<Vec<_>>());
    share.let_go();
    hear_everything(cx, handle, &view, &dir);
    let names = chips(cx, handle);
    assert!(names.contains(&"chat-file-chip-lib.rs".to_string()) && names.contains(&"chat-file-chip-README.md".to_string()), "the files that are there are chips in the rows that are in view: {names:?}");
    assert!(!names.contains(&"chat-file-chip-gone_7.rs".to_string()), "and the one that is not stays code: {names:?}");
    assert_where_he_was(&before, &standing(cx, handle, &view), "when the chips came");
}

#[gpui_kit::test]
fn chips_that_come_late_while_the_reader_is_elsewhere_are_there_when_he_comes_back_to_the_place_he_left(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, terminal, view, dir) = a_thread_in(cx, "links-late-away", 700.0);
    let share = held_disk("chip", &dir);
    tell(cx, handle, &terminal, &view, a_long_thread());
    pass(cx, handle, &view, 1_000);
    let answers = answers_of(cx, &terminal);
    read_in(cx, handle, &view, answers[2], 40.0);
    let left = standing(cx, handle, &view);
    assert!(left.rows.contains_key(&format!("chat-said-{}", answers[2])), "the answer that he reads is in view: {:?}", left.rows.keys().collect::<Vec<_>>());
    // He goes to the end of the Thread, and the share says what it has while he is there: the answer that he left is far out of view.
    read_in(cx, handle, &view, answers[13], 0.0);
    share.let_go();
    hear_everything(cx, handle, &view, &dir);
    let there = standing(cx, handle, &view);
    assert!(!there.rows.contains_key(&format!("chat-said-{}", answers[2])), "the answer that he left is not in view while he is at the end: {:?}", there.rows.keys().collect::<Vec<_>>());
    assert!(!chips(cx, handle).is_empty(), "the rows at the end are drawn with their chips");
    // He comes back to the place he left: the same row, the same way into it, and every row where it was, with the chips that came while he was away.
    read_in(cx, handle, &view, answers[2], 40.0);
    let back = standing(cx, handle, &view);
    let names = chips(cx, handle);
    assert!(names.contains(&"chat-file-chip-lib.rs".to_string()) && names.contains(&"chat-file-chip-README.md".to_string()), "the answers that he comes back to have their chips: {names:?}");
    assert_where_he_was(&left, &back, "when he came back");
}

#[gpui_kit::test]
fn a_late_answer_for_words_that_a_newer_message_has_followed_leaves_the_reader_where_he_is_and_asks_the_disk_for_no_path_that_no_message_names(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let _hears = hear_the_disk(cx);
    let (_guard, handle, terminal, view, dir) = a_thread_in(cx, "links-late-newer", 700.0);
    let share = held_disk("chip", &dir);
    tell(cx, handle, &terminal, &view, a_long_thread());
    pass(cx, handle, &view, 1_000);
    let answers = answers_of(cx, &terminal);
    read_in(cx, handle, &view, answers[8], 40.0);
    assert!(is_out("chip", &dir), "the share was asked about the files of the rows that were drawn, and has not said");
    let (before, asked) = (standing(cx, handle, &view), asked_late());
    // A direct send now takes the reader to the end (motion::goes_to_end). A fresh answer from the
    // agent must leave the reader in place, both on arrival and when the share eventually responds.
    let notes = Event::Said { text: "The notes are in `README.md` and `docs/more.md`, which is not there.".into(), fresh: true };
    tell(cx, handle, &terminal, &view, vec![notes]);
    assert!(answers_of(cx, &terminal).len() > answers.len(), "a separate answer arrived");
    pass(cx, handle, &view, 1_000);
    assert_eq!(asked_late(), asked, "a share that is out is asked nothing more: what the newer message names waits for the next question");
    assert_where_he_was(&before, &standing(cx, handle, &view), "when the newer message came");
    // The share says what it has, for the question that it was asked before the newer message was there.
    share.let_go();
    hear_everything(cx, handle, &view, &dir);
    let names = chips(cx, handle);
    assert!(names.contains(&"chat-file-chip-lib.rs".to_string()) && names.contains(&"chat-file-chip-README.md".to_string()), "the rows that he reads have their chips: {names:?}");
    assert_where_he_was(&before, &standing(cx, handle, &view), "when the share answered for the words that he reads");
    // The newer message is read with what the share says of its files, and only of those that it names.
    let latest = *answers_of(cx, &terminal).last().expect("the newer answer");
    read_in(cx, handle, &view, latest, 0.0);
    hear_everything(cx, handle, &view, &dir);
    let names = chips(cx, handle);
    assert!(names.contains(&"chat-file-chip-README.md".to_string()), "the newer message has the chip of the file that it names and that is there: {names:?}");
    assert!(!names.contains(&"chat-file-chip-more.md".to_string()), "and the one that is not there stays code: {names:?}");
    let said = said_of("chip", &dir);
    assert!(said.iter().any(|path| path.ends_with("src/lib.rs")) && said.iter().any(|path| path.ends_with("README.md")), "the files of the rows that were drawn were asked about: {said:?}");
    let named = |path: &Path| {
        path.starts_with(&dir) && (path.ends_with("src/lib.rs") || path.ends_with("README.md") || path.ends_with("docs/more.md") || (0..14).any(|n| path.ends_with(format!("gone_{n}.rs"))))
    };
    assert!(said.iter().all(|path| named(path.as_path())), "the disk was asked about a path that no message of the Thread names: {said:?}");
}

#[gpui_kit::test]
fn words_that_name_a_file_outside_every_folder_of_the_agent_ask_no_disk_and_the_file_inside_is_asked_once(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let _hears = hear_the_disk(cx);
    let (_guard, handle, terminal, view, dir) = a_thread_in(cx, "links-late-foreign", 760.0);
    let share = held_disk("chip", &dir);
    // A share that is not a folder of the agent: the stand-in holds anything that is asked of it, and nothing is there to ask.
    let foreign = PathBuf::from("/Volumes/cursio-foreign-share");
    let _far = held_disk("chip", &foreign);
    let began = asked_late();
    let words = "See `src/lib.rs`, `/Volumes/cursio-foreign-share/report.rs`, `../outside.rs`, `~/notes.md` and `//cursio-host/share/a.rs`.";
    tell(cx, handle, &terminal, &view, vec![user("where is it"), said_whole(words)]);
    pass(cx, handle, &view, 1_000);
    assert_eq!(asked_late() - began, 1, "the file of the folder is asked about once, and the others lie outside every folder that the agent has");
    assert!(!is_out("chip", &foreign), "no question is out for the share that the words name");
    share.let_go();
    hear_everything(cx, handle, &view, &dir);
    assert_eq!(chips(cx, handle), ["chat-file-chip-lib.rs"], "the file of the folder is a chip, and the others stay code");
    let said = said_of("chip", &dir);
    assert!(said.len() == 1 && said[0].ends_with("src/lib.rs"), "the folder was asked about the one file that lies in it: {said:?}");
    assert!(said_of("chip", &foreign).is_empty(), "and the share was asked nothing");
}
