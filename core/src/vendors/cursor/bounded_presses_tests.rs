//! What `is_grok_here` says is read from memory (`Twins`): the disk is asked on a thread of its own, one question at a time, about once a minute. A window that reads it while the disk does not answer is
//! held for the one first look, for a moment, and for nothing after that; an answer that is old is read as it was while the next is asked for. The disk that does not answer is a question that sleeps
//! for seconds.

use super::*;
use crate::testkit::{slack_below, slack_for};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

/// How long the stand-in disk holds a question before it says that the two names are one file.
const HELD_FOR: Duration = Duration::from_secs(3);

/// How long the first read is told to wait for the first look: a moment, which is the code's own.
const MOMENT: Duration = Duration::from_millis(300);

fn nobody() {}

/// A memory of its own, which lives as long as the test binary does: a thread of the question may outlive the test.
fn memory(changed: fn()) -> &'static Twins {
    Box::leak(Box::new(Twins::new(changed)))
}

fn poll_until(mut done: impl FnMut() -> bool) {
    let until = Instant::now() + slack_for(Duration::from_secs(30));
    while !done() {
        assert!(Instant::now() < until, "what the test waits for never came");
        std::thread::sleep(Duration::from_millis(10));
    }
}

static HELD_ASKED: AtomicUsize = AtomicUsize::new(0);
static HELD_TOLD: AtomicUsize = AtomicUsize::new(0);

fn holds_then_says_yes() -> bool {
    HELD_ASKED.fetch_add(1, Ordering::SeqCst);
    std::thread::sleep(HELD_FOR);
    true
}

fn held_told() {
    HELD_TOLD.fetch_add(1, Ordering::SeqCst);
}

#[test]
fn a_disk_that_does_not_answer_holds_the_first_read_for_a_moment_and_no_read_after_it() {
    let twins = memory(held_told);
    let began = Instant::now();
    let first = twins.read(holds_then_says_yes, MOMENT);
    let later: Vec<bool> = (0..50).map(|_| twins.read(holds_then_says_yes, MOMENT)).collect();
    let took = began.elapsed();
    assert!(took < slack_below(Duration::from_secs(2), HELD_FOR), "fifty-one reads waited {took:?} for a disk that holds a question for {HELD_FOR:?}");
    assert!(!first && later.iter().all(|same| !same), "while nothing is known the two names are two programs");
    assert_eq!(HELD_ASKED.load(Ordering::SeqCst), 1, "one question is out, and the reads that came while it was out asked nothing");
    poll_until(|| twins.read(holds_then_says_yes, MOMENT));
    poll_until(|| HELD_TOLD.load(Ordering::SeqCst) >= 1);
    assert_eq!(HELD_TOLD.load(Ordering::SeqCst), 1, "the windows are told once that the answer is not what they read");
    assert_eq!(HELD_ASKED.load(Ordering::SeqCst), 1, "the answer that came is the one question: it is kept for a minute");
}

static WELL_TOLD: AtomicUsize = AtomicUsize::new(0);

fn well_told() {
    WELL_TOLD.fetch_add(1, Ordering::SeqCst);
}

fn says_yes() -> bool {
    true
}

#[test]
fn a_disk_that_is_well_gives_the_first_read_its_answer_and_the_windows_are_told_of_it_once() {
    let twins = memory(well_told);
    let in_time = crate::os_exec::dirs_within();
    assert!(twins.read(says_yes, in_time), "the first read waits for the first look, and the disk is well");
    poll_until(|| WELL_TOLD.load(Ordering::SeqCst) >= 1);
    assert!((0..10).all(|_| twins.read(says_yes, in_time)), "what was found is read from memory");
    assert_eq!(WELL_TOLD.load(Ordering::SeqCst), 1, "a yes that is the first thing known is told once, and a read of the same is no news");
}

static ASKING_THREAD: std::sync::Mutex<Option<std::thread::ThreadId>> = std::sync::Mutex::new(None);

fn names_its_thread() -> bool {
    *ASKING_THREAD.lock().unwrap() = Some(std::thread::current().id());
    true
}

#[test]
fn the_question_is_asked_on_a_thread_of_its_own_and_never_on_the_thread_that_reads() {
    let twins = memory(nobody);
    assert!(twins.read(names_its_thread, crate::os_exec::dirs_within()));
    let asked_on = ASKING_THREAD.lock().unwrap().expect("the question was asked");
    assert_ne!(asked_on, std::thread::current().id(), "the window's thread does not wait on a disk");
}

static OLD_RUNNING: AtomicUsize = AtomicUsize::new(0);
static OLD_MOST: AtomicUsize = AtomicUsize::new(0);
static OLD_ASKED: AtomicUsize = AtomicUsize::new(0);

/// Says yes the first time and no after, holds each question for a little while, and counts how many are out at once.
fn says_yes_once_and_counts() -> bool {
    let running = OLD_RUNNING.fetch_add(1, Ordering::SeqCst) + 1;
    OLD_MOST.fetch_max(running, Ordering::SeqCst);
    let first = OLD_ASKED.fetch_add(1, Ordering::SeqCst) == 0;
    std::thread::sleep(Duration::from_millis(50));
    OLD_RUNNING.fetch_sub(1, Ordering::SeqCst);
    first
}

#[test]
fn an_old_answer_is_read_as_it_was_while_the_next_is_asked_for_one_question_at_a_time() {
    // The memory keeps what it found for no time, so that every read finds the answer old.
    let twins: &'static Twins = Box::leak(Box::new(Twins::new(nobody).remembering(Duration::ZERO)));
    let in_time = crate::os_exec::dirs_within();
    assert!(twins.read(says_yes_once_and_counts, in_time), "the first look is waited for, and says yes");
    assert!(twins.read(says_yes_once_and_counts, in_time), "an answer that is old is still the answer that is read, and the next is asked for on its own thread");
    for _ in 0..200 {
        twins.read(says_yes_once_and_counts, in_time);
    }
    poll_until(|| !twins.read(says_yes_once_and_counts, in_time));
    assert_eq!(OLD_MOST.load(Ordering::SeqCst), 1, "one question is out at a time, however often the answer is read");
}

#[test]
fn a_program_that_no_folder_has_answered_for_is_not_known_yet_and_no_file_is_looked_at() {
    let said = known_of(crate::agents::Seen::NotKnownYet, |_| panic!("a program that nobody found has no line to look for"));
    assert_eq!(said, Known::NotYet, "not known yet is no kind, and it is not kept as one");
}

#[test]
fn a_program_that_every_folder_says_is_not_there_is_of_no_kind_and_that_is_kept() {
    let said = known_of(crate::agents::Seen::Missing, |_| panic!("a program that is not there has no line to look for"));
    assert_eq!(said, Known::Is(ProgramKind::Unknown));
}

#[test]
fn a_program_with_a_line_kept_is_what_the_line_says_and_one_without_is_asked_in_the_background() {
    let program = PathBuf::from("/usr/local/bin/cursor-agent");
    let kept = known_of(crate::agents::Seen::At(program.clone()), |file| {
        assert_eq!(file, program.as_path(), "the line is looked for the program that was found");
        Some(Some(ProgramKind::Unified))
    });
    assert_eq!(kept, Known::Is(ProgramKind::Unified));
    let none = known_of(crate::agents::Seen::At(program.clone()), |_| Some(None));
    assert_eq!(none, Known::Ask(program));
}

#[test]
fn a_file_of_lines_that_does_not_answer_leaves_the_kind_not_known_yet_and_the_program_is_not_run() {
    let said = known_of(crate::agents::Seen::At(PathBuf::from("/usr/local/bin/cursor-agent")), |_| None);
    assert_eq!(said, Known::NotYet, "the program is not asked while the file that keeps its line has not answered");
}

#[test]
fn the_look_at_the_kept_line_is_held_for_a_blink_by_a_folder_that_does_not_answer_and_not_after() {
    let folder = kept_in().parent().expect("the file of lines is in a folder").to_path_buf();
    let place = crate::stuck_disk::place_of("cursor_program", &folder);
    let release = crate::testkit::stuck_disk::hold_out(&place);
    let began = Instant::now();
    for _ in 0..20 {
        assert_eq!(kept_line_within(Path::new("/usr/local/bin/cursor-agent")), None, "a folder that does not answer says nothing");
    }
    let took = began.elapsed();
    assert!(took < slack_for(Duration::from_secs(2)), "twenty looks waited {took:?} for a folder that does not answer");
    drop(release);
    crate::testkit::stuck_disk::until_back(&place);
}
