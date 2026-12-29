//! The folders of a PATH are asked together and waited for a moment in all (`asked_of_dirs`): a folder on a share that is gone must hold the window for that moment and no longer, the folders that are
//! well must be heard from whatever it does, and a question made after the slow folder answered must see it. The folders are named, not made: the lookup that is asked of each is a stand-in.

use super::{asked_of_dirs, dirs_that_answer, questions_out};
use crate::testkit::{slack_below, slack_for};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// Folders of a stand-in PATH by their names, under a root that is the test's own: the questions that are out for a folder are kept for the whole run (`questions_out`), and tests that run side by
/// side must not be held by each other's folders.
fn folders(root: &str, names: &[&str]) -> Vec<PathBuf> {
    names.iter().map(|name| PathBuf::from("/folders-of-a-path").join(root).join(name)).collect()
}

/// A folder named `stuck` whose lookup is not answered until the test says that the folder is back, and every other folder answers at once. The lookups of `stuck` are counted.
struct Share {
    is_back: AtomicBool,
    held: Mutex<Receiver<()>>,
    let_go: Mutex<std::sync::mpsc::Sender<()>>,
    lookups_of_stuck: AtomicUsize,
}

impl Share {
    fn new() -> Arc<Share> {
        let (let_go, held) = channel();
        Arc::new(Share { is_back: AtomicBool::new(false), held: Mutex::new(held), let_go: Mutex::new(let_go), lookups_of_stuck: AtomicUsize::new(0) })
    }

    /// The share answers again: a lookup that it was holding returns, and a new one is not held.
    fn comes_back(&self) {
        self.is_back.store(true, Ordering::SeqCst);
        let _ = self.let_go.lock().unwrap().send(());
    }

    fn lookups(&self) -> usize {
        self.lookups_of_stuck.load(Ordering::SeqCst)
    }
}

/// The lookup that a question is given: `true` for a folder that answered.
fn asker(share: &Arc<Share>) -> impl Fn(&Path) -> bool + Send + Sync + 'static {
    let share = share.clone();
    move |dir: &Path| {
        if dir.ends_with("stuck") {
            share.lookups_of_stuck.fetch_add(1, Ordering::SeqCst);
            if !share.is_back.load(Ordering::SeqCst) {
                let _ = share.held.lock().unwrap().recv();
            }
        }
        true
    }
}

/// Waits for a state, with a deadline that only ends a hang.
fn until_true(what: &str, mut ready: impl FnMut() -> bool) {
    let until = Instant::now() + slack_for(Duration::from_secs(30));
    while !ready() {
        assert!(Instant::now() < until, "never came about: {what}");
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn a_folder_that_holds_its_lookup_for_seconds_is_left_out_and_the_others_answer_in_under_a_second() {
    let dirs = folders("slow-one-left-out", &["bin", "stuck", "local", "tools"]);
    let began = Instant::now();
    let said = asked_of_dirs(&dirs, slack_for(Duration::from_millis(250)), |dir: &Path| {
        if dir.ends_with("stuck") {
            std::thread::sleep(Duration::from_secs(3));
        }
        dir.file_name().unwrap().to_string_lossy().to_string()
    });
    let took = began.elapsed();
    assert!(took < slack_below(Duration::from_secs(1), Duration::from_secs(3)), "the call waited for the folder that does not answer: {took:?}");
    let named = |name: &str| Some(name.to_string());
    assert_eq!(said, vec![named("bin"), None, named("local"), named("tools")], "the folder that did not answer has nothing, and each of the others has what it said");
}

#[test]
fn folders_that_all_answer_give_every_answer_in_their_order_and_a_folder_named_twice_is_asked_once() {
    let mut dirs: Vec<PathBuf> = (0..40).map(|number| PathBuf::from("/folders-of-a-path/all-answer").join(format!("folder-{number}"))).collect();
    dirs.insert(5, dirs[1].clone());
    let lookups = Arc::new(AtomicUsize::new(0));
    let counted = lookups.clone();
    let said = asked_of_dirs(&dirs, slack_for(Duration::from_secs(10)), move |dir: &Path| {
        counted.fetch_add(1, Ordering::SeqCst);
        dir.to_path_buf()
    });
    assert_eq!(said, dirs.iter().cloned().map(Some).collect::<Vec<_>>(), "every folder has its own answer, in the order that they were given");
    assert_eq!(lookups.load(Ordering::SeqCst), 40, "a folder that is in the list twice is looked at once");
    assert_eq!(dirs_that_answer(&dirs, slack_for(Duration::from_secs(10)), |_dir: &Path| {}), dirs, "the folders that answered are all of them, as they were");
    assert!(asked_of_dirs(&[], slack_for(Duration::from_secs(1)), |_dir: &Path| true).is_empty(), "no folder, no answer");
}

#[test]
fn a_question_made_after_the_slow_folder_answered_sees_it_and_nothing_was_kept_of_the_first() {
    let share = Share::new();
    let dirs = folders("asked-again", &["bin", "stuck", "tools"]);
    let first = asked_of_dirs(&dirs, slack_for(Duration::from_millis(500)), asker(&share));
    assert_eq!(first, vec![Some(true), None, Some(true)], "the share that does not answer has nothing for this answer");
    share.comes_back();
    until_true("the lookup that was held returns and its question is no longer out", || !questions_out().contains_key(&dirs[1]));
    let second = asked_of_dirs(&dirs, slack_for(Duration::from_secs(10)), asker(&share));
    assert_eq!(second, vec![Some(true), Some(true), Some(true)], "the next question asks the folder again, and it is heard");
    assert_eq!(share.lookups(), 2, "the folder was asked once for each question");
}

#[test]
fn a_folder_that_still_holds_an_earlier_question_is_not_asked_again_so_that_no_thread_piles_up() {
    let share = Share::new();
    let dirs = folders("not-asked-twice", &["bin", "stuck"]);
    let within = slack_for(Duration::from_millis(500));
    let first = asked_of_dirs(&dirs, within, asker(&share));
    assert_eq!(first, vec![Some(true), None]);
    until_true("the lookup of the folder that does not answer has begun", || share.lookups() == 1);
    // The question has been out for longer than a question waits, and a second one would be held by the folder as well.
    std::thread::sleep(within * 2);
    let again = asked_of_dirs(&dirs, within, asker(&share));
    assert_eq!(again, vec![Some(true), None], "it has nothing for this answer too, and the others are heard");
    assert_eq!(share.lookups(), 1, "the folder that holds the first question was asked a second time");
    share.comes_back();
    until_true("the question that was out is let go", || !questions_out().contains_key(&dirs[1]));
    let last = asked_of_dirs(&dirs, slack_for(Duration::from_secs(10)), asker(&share));
    assert_eq!(last, vec![Some(true), Some(true)], "once it is back it is asked, and heard");
    assert_eq!(share.lookups(), 2);
}

#[test]
fn the_folders_that_answered_a_look_are_named_in_their_order_and_the_one_that_did_not_is_left_out() {
    let dirs = folders("named-in-order", &["bin", "stuck", "local", "tools"]);
    let began = Instant::now();
    let answered = dirs_that_answer(&dirs, slack_for(Duration::from_millis(250)), |dir: &Path| {
        if dir.ends_with("stuck") {
            std::thread::sleep(Duration::from_secs(3));
        }
    });
    let took = began.elapsed();
    assert!(took < slack_below(Duration::from_secs(1), Duration::from_secs(3)), "the call waited for the folder that does not answer: {took:?}");
    assert_eq!(answered, folders("named-in-order", &["bin", "local", "tools"]));
}

#[test]
fn a_computer_whose_folders_all_answer_searches_for_programs_in_the_same_folders_as_it_always_did() {
    assert_eq!(crate::agents::search_dirs_within(), crate::agents::search_dirs(), "no folder is left out where every one is well");
}
