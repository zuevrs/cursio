//! What a press of the window asks of the person's home and of the folders of the PATH is bounded: a home that does not answer is left unread for the one answer, and the question that is still out is
//! not asked a second time, so that no press waits for a disk that is gone and none adds a thread each time it is pressed; a program that nobody has asked about is waited for a moment, once, and is
//! never said to be missing because the folders were silent. The disk that does not answer is a read that sleeps for seconds.

use super::kept_programs::stand_in::{DeadFolder, HELD_FOR};
use super::kept_programs::{Seen, kept_find_or_first_within};
use super::*;
#[cfg(unix)]
use crate::testkit::scratch::Scratch;
use crate::testkit::{slack_below, slack_for};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

/// How long the code is told to wait: a moment, which is the code's own.
const MOMENT: Duration = Duration::from_millis(300);

const LATE: &str = "/bounded-presses-late-folder";

static HOME_READS: AtomicUsize = AtomicUsize::new(0);

fn reads_for_seconds(_place: &Path) -> Vec<PathBuf> {
    HOME_READS.fetch_add(1, Ordering::SeqCst);
    std::thread::sleep(HELD_FOR);
    vec![PathBuf::from(LATE)]
}

#[test]
fn a_home_that_does_not_answer_leaves_a_press_with_the_names_and_is_asked_once() {
    let home = PathBuf::from("/bounded-presses-home/that/does-not-answer");
    let began = Instant::now();
    let first = search_dirs_asked_of(Some(home.clone()), MOMENT, reads_for_seconds);
    // The question has now been out for longer than the moment that it was given, and the next press finds it so.
    std::thread::sleep(Duration::from_millis(100));
    let second = search_dirs_asked_of(Some(home), MOMENT, reads_for_seconds);
    let took = began.elapsed();
    assert!(took < slack_below(Duration::from_secs(2), HELD_FOR), "two presses waited {took:?} for a home that holds a read for {HELD_FOR:?}");
    let late = PathBuf::from(LATE);
    assert!(!first.contains(&late) && !second.contains(&late), "what did not come back in time is not taken");
    assert_eq!(HOME_READS.load(Ordering::SeqCst), 1, "a question that is out is not asked a second time");
}

#[test]
fn a_home_that_answers_in_time_gives_what_it_read() {
    let home = PathBuf::from("/bounded-presses-home/that/answers");
    let said = vec![PathBuf::from("/bounded-presses-read-folder")];
    let read = said.clone();
    let got = search_dirs_asked_of(Some(home), crate::os_exec::dirs_within(), move |_| read.clone());
    assert_eq!(got, said);
}

#[cfg(unix)]
#[test]
fn a_home_that_is_not_asked_names_the_folders_that_need_no_look_and_the_asked_list_has_them_all() {
    let home = Scratch::new("bounded-presses-names");
    home.create();
    std::fs::write(home.path().join(".npmrc"), "prefix=${HOME}/tools/npm\n").unwrap();
    let version_bin = home.path().join(".nvm/versions/node/v22.11.0/bin");
    std::fs::create_dir_all(&version_bin).unwrap();
    let prefix_bin = home.path().join("tools/npm/bin");
    let asked = home_dirs_by(home.path(), &|_| None, true);
    let named = home_dirs_by(home.path(), &|_| None, false);
    assert!(asked.contains(&prefix_bin) && asked.contains(&version_bin), "the home that is read says where npm puts a program and which versions of Node there are: {asked:?}");
    assert!(!named.contains(&prefix_bin) && !named.contains(&version_bin), "nothing is read from a home that is not asked: {named:?}");
    assert!(named.contains(&home.path().join(".local/bin")), "the usual folders are named without a look: {named:?}");
    assert!(named.iter().all(|dir| asked.contains(dir)), "what is named without a look is among the folders of the full look");
}

#[test]
fn a_program_that_nobody_asked_about_is_waited_for_a_moment_once_and_is_not_missing_while_the_folders_are_silent() {
    const AGENT: &str = "bounded-presses-dead-folder-agent";
    let _dead = DeadFolder::in_path();
    let began = Instant::now();
    let first = kept_find_or_first_within(AGENT, MOMENT);
    let later: Vec<Seen> = (0..20).map(|_| kept_find_or_first_within(AGENT, MOMENT)).collect();
    let took = began.elapsed();
    assert!(took < slack_below(Duration::from_secs(2), HELD_FOR), "twenty-one reads waited {took:?} for a folder that holds its question for {HELD_FOR:?}");
    assert_eq!(first, Seen::NotKnownYet, "the folders did not answer in the moment that was given");
    assert!(later.iter().all(|seen| *seen == Seen::NotKnownYet), "the wait is paid once: {later:?}");
    assert!(!first.is_missing(), "a program that the folders have not answered for is never said to be missing");
    let until = Instant::now() + slack_for(Duration::from_secs(30));
    while kept_find_or_first_within(AGENT, MOMENT) == Seen::NotKnownYet {
        assert!(Instant::now() < until, "the answer of the folders never came in");
        std::thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(kept_find_or_first_within(AGENT, MOMENT), Seen::Missing, "the folders answered, and none has it");
}
