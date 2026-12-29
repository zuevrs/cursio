//! What the window reads of folders that may not answer (`Kept`): a reader is never held by a question, there is one question out for a table at a time, a PATH that changed has no answers of the old one,
//! and what is swapped in asks for one repaint. The folder is a stand-in whose question is held until the test lets it go, which is what a share that is gone does.

use super::kept::{Kept, MOST};
use crate::testkit::slack_for;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::{Duration, Instant};

/// What a table's question does in a test: it notes what it was asked, is held while the test says so, and answers `value` for every key (as it was when the question began), or nothing.
struct Stand {
    questions: Mutex<Vec<Vec<String>>>,
    in_flight: AtomicUsize,
    most_in_flight: AtomicUsize,
    held: AtomicBool,
    silent: AtomicBool,
    fails_once: AtomicBool,
    value: AtomicUsize,
    swaps: AtomicUsize,
}

impl Stand {
    const fn new() -> Stand {
        Stand {
            questions: Mutex::new(Vec::new()),
            in_flight: AtomicUsize::new(0),
            most_in_flight: AtomicUsize::new(0),
            held: AtomicBool::new(false),
            silent: AtomicBool::new(false),
            fails_once: AtomicBool::new(false),
            value: AtomicUsize::new(1),
            swaps: AtomicUsize::new(0),
        }
    }

    fn ask(&self, wanted: &[(String, Option<usize>)]) -> Vec<Option<usize>> {
        let value = self.value.load(Ordering::SeqCst);
        let silent = self.silent.load(Ordering::SeqCst);
        // Counted as out before it is counted as asked: a test that has seen the question asked has seen it out.
        let now = self.in_flight.fetch_add(1, Ordering::SeqCst) + 1;
        self.most_in_flight.fetch_max(now, Ordering::SeqCst);
        self.questions.lock().unwrap().push(wanted.iter().map(|(key, _)| key.clone()).collect());
        // Held for as long as the test says, and no longer than a hang.
        let until = Instant::now() + slack_for(Duration::from_secs(30));
        while self.held.load(Ordering::SeqCst) && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(5));
        }
        self.in_flight.fetch_sub(1, Ordering::SeqCst);
        if self.fails_once.swap(false, Ordering::SeqCst) {
            panic!("the stand-in question fails");
        }
        wanted.iter().map(|_| (!silent).then_some(value)).collect()
    }

    fn hold(&self) {
        self.held.store(true, Ordering::SeqCst);
    }

    fn let_go(&self) {
        self.held.store(false, Ordering::SeqCst);
    }

    fn asked(&self) -> usize {
        self.questions.lock().unwrap().len()
    }

    fn keys_of_questions(&self) -> Vec<Vec<String>> {
        self.questions.lock().unwrap().clone()
    }

    fn swaps(&self) -> usize {
        self.swaps.load(Ordering::SeqCst)
    }

    fn most_at_once(&self) -> usize {
        self.most_in_flight.load(Ordering::SeqCst)
    }
}

/// How long a stand-in table says that an answer is fresh: long enough that no question is made for being old, whatever a loaded machine stalls for. A test that wants a question says `ask_again`.
const KEPT_LONG: Duration = Duration::from_secs(3600);

/// A table of its own with a stand of its own: the tables are statics, and tests run side by side.
macro_rules! stand_in {
    ($name:ident) => {
        mod $name {
            use super::*;
            pub static STAND: Stand = Stand::new();
            fn ask(wanted: &[(String, Option<usize>)]) -> Vec<Option<usize>> {
                STAND.ask(wanted)
            }
            fn swapped() {
                STAND.swaps.fetch_add(1, Ordering::SeqCst);
            }
            pub static TABLE: Kept<String, String, usize> = Kept::new(ask, swapped).remembering(KEPT_LONG);
        }
    };
}

fn named(name: &str) -> String {
    name.to_string()
}

/// Waits for a state, with a deadline that only ends a hang.
fn until_true(what: &str, mut ready: impl FnMut() -> bool) {
    let until = Instant::now() + slack_for(Duration::from_secs(30));
    while !ready() {
        assert!(Instant::now() < until, "never came about: {what}");
        std::thread::sleep(Duration::from_millis(5));
    }
}

stand_in!(held_question);

#[test]
fn a_reader_is_not_held_by_a_question_that_is_out_and_has_the_answer_when_it_comes_in() {
    use held_question::{STAND, TABLE};
    STAND.hold();
    let path = named("path");
    let began = Instant::now();
    let mut heard = Vec::new();
    for _ in 0..50 {
        heard.push(TABLE.read(&path, &named("claude")));
    }
    let took = began.elapsed();
    until_true("the question is out", || STAND.asked() == 1);
    assert!(heard.iter().all(Option::is_none), "nothing is known before the first answer, and a reader is told so: {heard:?}");
    assert_eq!(STAND.most_at_once(), 1, "the reader left while the question was still out");
    assert!(took < slack_for(Duration::from_millis(500)), "fifty reads of a table whose question is held took {took:?}");
    STAND.let_go();
    until_true("the answer is swapped in", || TABLE.read(&path, &named("claude")) == Some(1));
    until_true("the swap told the window", || STAND.swaps() == 1);
}

stand_in!(one_question);

#[test]
fn two_readers_of_one_key_in_a_frame_make_one_question_and_two_keys_are_never_asked_at_once() {
    use one_question::{STAND, TABLE};
    STAND.hold();
    let path = named("path");
    // The ended card and the band of the same Thread, in one frame.
    assert_eq!(TABLE.read(&path, &named("claude")), None);
    assert_eq!(TABLE.read(&path, &named("claude")), None);
    until_true("the question is out", || STAND.asked() == 1);
    // Another key comes while it is out: it waits for it.
    assert_eq!(TABLE.read(&path, &named("codex")), None);
    assert_eq!(STAND.asked(), 1, "a key that came while a question was out did not start a second one");
    STAND.let_go();
    until_true("both are answered", || TABLE.read(&path, &named("claude")).is_some() && TABLE.read(&path, &named("codex")).is_some());
    assert_eq!(STAND.keys_of_questions(), vec![vec![named("claude")], vec![named("codex")]], "the one key was asked once, and the other after it");
    assert_eq!(STAND.most_at_once(), 1, "never two questions out for a table");
}

stand_in!(other_path);

#[test]
fn a_path_that_changed_has_none_of_the_answers_of_the_old_one_and_a_late_answer_is_not_taken_for_the_new() {
    use other_path::{STAND, TABLE};
    let (old, new) = (named("path-one"), named("path-two"));
    STAND.hold();
    assert_eq!(TABLE.read(&old, &named("claude")), None);
    until_true("the question for the old path is out", || STAND.asked() == 1);
    // The window's PATH changed while it was out, and its question began with the old truth.
    assert_eq!(TABLE.read(&new, &named("claude")), None);
    STAND.value.store(2, Ordering::SeqCst);
    STAND.let_go();
    until_true("the new path is answered", || TABLE.read(&new, &named("claude")).is_some());
    assert_eq!(TABLE.read(&new, &named("claude")), Some(2), "what was asked of the old folders is no answer for these");
    until_true("the swap of the new path told the window", || STAND.swaps() >= 1);
    assert_eq!(STAND.swaps(), 1, "the answer that was dropped asked for no repaint");
    assert_eq!(TABLE.read(&old, &named("claude")), None, "the old path has nothing kept: its answers went when the path moved");
}

stand_in!(repaint);

#[test]
fn a_swap_asks_for_one_repaint_however_many_keys_it_brings_and_an_answer_that_says_the_same_asks_for_none() {
    use repaint::{STAND, TABLE};
    let path = named("path");
    STAND.hold();
    assert_eq!(TABLE.read(&path, &named("claude")), None);
    until_true("the first question is out", || STAND.asked() == 1);
    // Two more come in the same frame while it is out: one question asks them both.
    assert_eq!(TABLE.read(&path, &named("codex")), None);
    assert_eq!(TABLE.read(&path, &named("pi")), None);
    STAND.let_go();
    until_true("all three are answered", || ["claude", "codex", "pi"].iter().all(|name| TABLE.read(&path, &named(name)).is_some()));
    until_true("both swaps told the window", || STAND.swaps() >= 2);
    assert_eq!(STAND.keys_of_questions(), vec![vec![named("claude")], vec![named("codex"), named("pi")]]);
    assert_eq!(STAND.swaps(), 2, "one repaint for each swap, and not one for each key");
    // The folders are asked again and say what they said: nothing changed, the window is not asked to draw.
    TABLE.ask_again();
    assert_eq!(TABLE.read(&path, &named("claude")), Some(1), "an old answer is handed back at once while the next is asked");
    until_true("the second round is asked", || STAND.asked() == 3);
    until_true("the second round is over", || STAND.in_flight.load(Ordering::SeqCst) == 0);
    std::thread::sleep(Duration::from_millis(20));
    assert_eq!(STAND.swaps(), 2, "an answer that is the same as the kept one swaps nothing in");
}

stand_in!(silent_folder);

#[test]
fn a_question_that_gets_no_answer_for_a_key_leaves_what_was_kept_for_it() {
    use silent_folder::{STAND, TABLE};
    let path = named("path");
    assert_eq!(TABLE.read(&path, &named("claude")), None);
    until_true("the first answer is in", || TABLE.read(&path, &named("claude")) == Some(1));
    until_true("the swap told the window", || STAND.swaps() == 1);
    // A folder of the PATH stops answering: the question says nothing, and the program is not missing for it.
    STAND.silent.store(true, Ordering::SeqCst);
    STAND.value.store(9, Ordering::SeqCst);
    TABLE.ask_again();
    assert_eq!(TABLE.read(&path, &named("claude")), Some(1));
    until_true("the silent question is asked and over", || STAND.asked() == 2 && STAND.in_flight.load(Ordering::SeqCst) == 0);
    std::thread::sleep(Duration::from_millis(20));
    assert_eq!(TABLE.read(&path, &named("claude")), Some(1), "no answer is no change");
    assert_eq!(STAND.swaps(), 1);
}

stand_in!(fails);

#[test]
fn a_question_that_fails_is_asked_again_and_does_not_end_the_asking_for_good() {
    use fails::{STAND, TABLE};
    let path = named("path");
    STAND.fails_once.store(true, Ordering::SeqCst);
    assert_eq!(TABLE.read(&path, &named("claude")), None);
    until_true("the answer comes at the second question", || TABLE.read(&path, &named("claude")) == Some(1));
    assert!(STAND.asked() >= 2, "the question that failed was asked again");
}

stand_in!(first_look);

#[test]
fn the_first_look_waits_for_the_answer_a_moment_and_no_longer_and_a_late_one_comes_in_after() {
    use first_look::{STAND, TABLE};
    let path = named("path");
    let claude = vec![named("claude")];
    // A quick question is answered before the first frame.
    TABLE.first(&path, &claude, slack_for(Duration::from_secs(10)));
    assert_eq!(TABLE.read(&path, &named("claude")), Some(1), "what answered in time is read in the first frame");
    // A folder that holds the question is left behind.
    STAND.hold();
    STAND.value.store(2, Ordering::SeqCst);
    let other = named("path-two");
    let began = Instant::now();
    TABLE.first(&other, &claude, Duration::from_millis(50));
    let took = began.elapsed();
    assert_eq!(TABLE.read(&other, &named("claude")), None, "not known yet is what the first frame reads of it");
    until_true("the held question is out", || STAND.in_flight.load(Ordering::SeqCst) == 1);
    assert!(took < slack_for(Duration::from_secs(5)), "the first look waited {took:?} for a held question");
    STAND.let_go();
    until_true("the late answer comes in", || TABLE.read(&other, &named("claude")) == Some(2));
}

stand_in!(crowded);

#[test]
fn a_table_keeps_no_more_keys_than_its_most_and_forgets_the_one_read_longest_ago() {
    use crowded::TABLE;
    let path = named("path");
    for number in 0..MOST + 40 {
        TABLE.read(&path, &format!("program-{number}"));
    }
    assert_eq!(TABLE.keys_kept(), MOST);
    // The last that was read is still there: a read of it is no new key.
    TABLE.read(&path, &format!("program-{}", MOST + 39));
    assert_eq!(TABLE.keys_kept(), MOST);
}

stand_in!(read_first);

#[test]
fn keys_that_were_never_asked_are_waited_for_once_together_and_after_that_read_from_memory() {
    use read_first::{STAND, TABLE};
    let path = named("path");
    let both = vec![named("claude"), named("codex")];
    // The first read of keys waits for their answer: a place that judges from it for good is not given "not yet".
    assert_eq!(TABLE.read_or_first(&path, &both, slack_for(Duration::from_secs(10))), vec![Some(1), Some(1)]);
    assert_eq!(STAND.keys_of_questions(), vec![both.clone()], "both keys were asked in one question");
    assert_eq!(TABLE.read_or_first(&path, &both, slack_for(Duration::from_secs(10))), vec![Some(1), Some(1)]);
    assert_eq!(STAND.asked(), 1, "what was asked about is read from memory");
    // Keys whose question is held are waited for a moment, once; the reads after it do not wait again.
    STAND.hold();
    let more = vec![named("pi"), named("gemini")];
    let began = Instant::now();
    let heard: Vec<_> = (0..20).map(|_| TABLE.read_or_first(&path, &more, Duration::from_millis(50))).collect();
    let took = began.elapsed();
    assert!(heard.iter().all(|each| each.iter().all(Option::is_none)), "a held question has no answer yet: {heard:?}");
    assert!(took < slack_for(Duration::from_secs(1)), "twenty reads waited {took:?} for a held question");
    STAND.let_go();
    until_true("the late answers come in", || more.iter().all(|key| TABLE.read(&path, key) == Some(1)));
}
