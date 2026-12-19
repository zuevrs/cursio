//! A Thread whose answers name files, on a folder that is slow and not silent (`stuck_disk::slow_disk`): the frames that read the words wait one moment for it and go on, the chips come when the folder has said
//! (the Thread is drawn again by itself, `late_links`), what was drawn is not drawn back and forth with the disk while the folder is asked again, and typing and the wheel go on while a question is out. What a
//! frame waited for the disk is read from `WAITED_HERE`, which is what the foreground gave to the folder and nothing of its own work. The folder is a real one that could be read at once. No agent runs.

use super::draft_stash::write;
use super::mentions_and_drafts::a_project;
use super::message_time::{Boxes, boxes, pass, settle, size_to, tell, user};
use super::sticky_ground_glass::wheel;
use super::*;
use crate::chat::Event;
use crate::stuck_disk::PATIENCE;
use crate::testkit::stuck_disk::{PATIENCE_QUICK, QUICK_HERE, WAITED_HERE, WAITED_LATE_HERE, slow_disk, until_said};
use std::time::{Duration, Instant};

fn waited() -> Duration {
    WAITED_HERE.with(std::cell::Cell::get)
}

/// What of it was waited for the files that the Thread names (`stuck_disk::files_among`): the other looks that a frame makes at the same folder (its repository, its rules) wait a blink of their own, and
/// are no work of the links.
fn waited_for_links() -> Duration {
    WAITED_LATE_HERE.with(std::cell::Cell::get)
}

/// An answer that is there whole, as a Thread that is opened again has it: no word of it is paced, so the words are read once, on the thread that draws, and again when the folder has said something.
pub(super) fn said_whole(text: &str) -> Event {
    Event::Said { text: text.into(), fresh: false }
}

/// The names of the chips of files that the Thread draws.
pub(super) fn chips(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Vec<String> {
    boxes(cx, handle).keys().filter(|name| name.starts_with("chat-file-chip-")).cloned().collect()
}

/// The box of the last of the answers that are drawn.
fn last_answer(found: &Boxes) -> (f32, f32, f32, f32) {
    let rows = found.iter().filter_map(|(name, at)| Some((name.strip_prefix("chat-said-")?.parse::<usize>().ok()?, *at)));
    rows.max_by_key(|(ix, _)| *ix).map(|(_, at)| at).expect("an answer is drawn")
}

/// Time goes by for what the Thread waits for, and the Thread is drawn: the late answer of the folder is heard by the frame that comes after it.
pub(super) fn hear_the_folder(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, folder: &Path, times: u64) {
    until_said("chip", folder, times);
    cx.executor().advance_clock(Duration::from_millis(300));
    cx.run_until_parked();
    pass(cx, handle, view, 100);
    pass(cx, handle, view, 100);
}

#[gpui_kit::test]
fn an_answer_that_names_files_on_a_slow_share_is_drawn_without_waiting_for_it_and_gets_its_chips_in_the_place_of_its_code(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
    let dir = a_project("links-slow-window");
    terminal.update(cx, |terminal, _| terminal.cwd = Some(dir.clone()));
    size_to(cx, handle, 860.0, 760.0);
    pass(cx, handle, &view, 2_000);
    QUICK_HERE.with(|quick| quick.set(PATIENCE_QUICK));
    let slow = slow_disk(&dir, Duration::from_millis(400));
    let (began, links_began, clock) = (waited(), waited_for_links(), Instant::now());
    tell(cx, handle, &terminal, &view, vec![user("where is it"), said_whole("It is in `src/lib.rs` and `README.md`, not in `missing.rs`.")]);
    pass(cx, handle, &view, 1_000);
    let (all, took, wall) = (waited() - began, waited_for_links() - links_began, clock.elapsed());
    let first = last_answer(&boxes(cx, handle));
    eprintln!("slow share, an answer that names three files: the frames waited {took:?} for the files it names ({all:?} for every look at the disk, {wall:?} on the clock), the answer is {first:?} before the chips");
    assert!(chips(cx, handle).is_empty(), "no folder had answered in the moment: the words are code for now: {:?}", chips(cx, handle));
    assert!(took < crate::testkit::slack_below(PATIENCE, Duration::from_millis(400)), "the frames of the answer waited {took:?} for the files it names, on a folder that answers in 400 ms: one moment is all that they give it");
    hear_the_folder(cx, handle, &view, &dir, 1);
    hear_the_folder(cx, handle, &view, &dir, 2);
    let names = chips(cx, handle);
    assert_eq!(names, ["chat-file-chip-README.md", "chat-file-chip-lib.rs"], "the files that are there are chips once the folder has said so, and the one that is not stays code");
    let after = last_answer(&boxes(cx, handle));
    eprintln!("the answer is {after:?} with the chips");
    assert!((after.1 - first.1).abs() < 1.0 && (after.3 - first.3).abs() < 1.0, "the row of the answer is where it was and as high: {first:?} before the chips, {after:?} after");
    drop(slow);
}

#[gpui_kit::test]
fn what_was_drawn_stays_as_it_was_while_a_slow_share_is_asked_again_and_typing_and_the_wheel_wait_for_none_of_it(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
    let dir = a_project("links-slow-stale");
    terminal.update(cx, |terminal, _| terminal.cwd = Some(dir.clone()));
    size_to(cx, handle, 860.0, 760.0);
    pass(cx, handle, &view, 2_000);
    // A Thread of many answers that name files that are there and files that are not, drawn while the folder answers in time: each is a chip or code as the folder said.
    let mut told = Vec::new();
    for n in 0..12 {
        told.push(user(&format!("question {n}")));
        told.push(said_whole(&format!("Answer {n} reads `src/lib.rs` and `README.md`, and not `gone_{n}.rs`.")));
    }
    tell(cx, handle, &terminal, &view, told);
    pass(cx, handle, &view, 1_000);
    let drawn = chips(cx, handle);
    assert!(drawn.contains(&"chat-file-chip-lib.rs".to_string()), "the files that are there are chips while the folder answers in time: {drawn:?}");
    // The folder slows down: what it said is told as it said it while it is asked again, and what it never said is not known.
    QUICK_HERE.with(|quick| quick.set(PATIENCE_QUICK));
    let slow = slow_disk(&dir, Duration::from_millis(300));
    tell(cx, handle, &terminal, &view, vec![user("one more"), said_whole("And `src/lib.rs`, and `README.md`, and `new_one.rs`.")]);
    pass(cx, handle, &view, 1_000);
    let still = chips(cx, handle);
    assert!(drawn.iter().all(|name| still.contains(name)), "the chips that were drawn stay chips while the slow folder is asked again: {drawn:?} then {still:?}");
    assert!(!still.contains(&"chat-file-chip-gone_0.rs".to_string()) && !still.contains(&"chat-file-chip-new_one.rs".to_string()), "and the code of files that are not there stays code: {still:?}");
    // Typing and the wheel, with a question out for the folder: no frame waits for it.
    let (began, links_began, clock) = (waited(), waited_for_links(), Instant::now());
    for at in 1..=20 {
        write(cx, handle, &view, &"a word ".repeat(at));
    }
    for step in 0..20 {
        cx.update_window(handle, |_, window, cx| wheel(window, cx, if step % 2 == 0 { 120.0 } else { -60.0 })).unwrap();
        settle(cx, handle);
    }
    let (all, took, wall) = (waited() - began, waited_for_links() - links_began, clock.elapsed());
    eprintln!("slow share, twenty keys and twenty turns of the wheel: the frames waited {took:?} for the files that the Thread names ({all:?} for every look at the disk, {wall:?} on the clock)");
    assert!(took < crate::testkit::slack_below(PATIENCE, Duration::from_millis(300)), "typing and the wheel waited {took:?} for the files of a folder that answers in 300 ms");
    drop(slow);
}

#[gpui_kit::test]
fn a_press_on_a_link_to_a_file_of_a_slow_share_waits_one_moment_at_the_most_and_shows_the_file_once_the_share_has_said_it_is_there(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
    let dir = a_project("links-slow-press");
    terminal.update(cx, |terminal, _| terminal.cwd = Some(dir.clone()));
    size_to(cx, handle, 860.0, 760.0);
    pass(cx, handle, &view, 2_000);
    let opened = std::rc::Rc::new(std::cell::RefCell::new(Vec::<PathBuf>::new()));
    let listening = opened.clone();
    cx.update(|cx| {
        cx.subscribe(&view, move |_, event: &ChatEvent, _| {
            if let ChatEvent::OpenFile(path) = event {
                listening.borrow_mut().push(path.clone());
            }
        })
        .detach()
    });
    QUICK_HERE.with(|quick| quick.set(PATIENCE_QUICK));
    let slow = slow_disk(&dir, Duration::from_millis(400));
    let (began, links_began, clock) = (waited(), waited_for_links(), Instant::now());
    let pressed = view.update(cx, |view, cx| view.open_linked_file("src/lib.rs", cx));
    let (all, took, wall) = (waited() - began, waited_for_links() - links_began, clock.elapsed());
    eprintln!("slow share, a press on a link to a file: the press waited {took:?} for the file ({all:?} for every look at the disk, {wall:?} on the clock) and {}", if pressed { "showed the file" } else { "left it to the link" });
    assert!(!pressed && opened.borrow().is_empty(), "a share that has not said that the file is there is not asked to show it: {:?}", opened.borrow());
    assert!(took < crate::testkit::slack_below(PATIENCE, Duration::from_millis(400)), "a press waited {took:?} for a folder that answers in 400 ms: one moment is all that it gives it");
    until_said("chip", &dir, 1);
    let pressed = view.update(cx, |view, cx| view.open_linked_file("src/lib.rs", cx));
    assert!(pressed, "the share has said that the file is there, and a press on the link shows it");
    assert_eq!(*opened.borrow(), [dir.join("src/lib.rs")]);
    drop(slow);
}
