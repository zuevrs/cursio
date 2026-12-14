//! The look at a shell before a pane is started with it is bounded: a shell on a disk that does not answer is the person's own word, and it is started as it was said, as it was before there was a check;
//! the thread that asks is held for a moment and not for the half minute that a plain look at the file would hold it, and a look that is still out is not made a second time. The disk that does not
//! answer is a look that sleeps for seconds.

use super::can_be_started_by;
use crate::testkit::slack_below;
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

/// How long the stand-in disk holds a look before it answers.
const HELD_FOR: Duration = Duration::from_secs(3);

/// How long the code is told to wait: a moment, which is the code's own.
const MOMENT: Duration = Duration::from_millis(300);

static HELD_LOOKS: AtomicUsize = AtomicUsize::new(0);

fn holds_then_says_no(_shell: &Path) -> bool {
    HELD_LOOKS.fetch_add(1, Ordering::SeqCst);
    std::thread::sleep(HELD_FOR);
    false
}

#[test]
fn a_shell_on_a_disk_that_does_not_answer_is_started_as_it_was_said_and_the_look_is_not_made_twice() {
    let shell = Path::new("/bounded-presses-share/gone/zsh");
    let began = Instant::now();
    let first = can_be_started_by(shell, MOMENT, holds_then_says_no);
    // The first look has now been out for longer than the moment that it was given.
    std::thread::sleep(Duration::from_millis(100));
    let second = can_be_started_by(shell, MOMENT, holds_then_says_no);
    let took = began.elapsed();
    assert!(took < slack_below(Duration::from_secs(2), HELD_FOR), "two presses waited {took:?} for a disk that holds a look for {HELD_FOR:?}");
    assert!(first && second, "a look that did not come back leaves the shell as it was said");
    assert_eq!(HELD_LOOKS.load(Ordering::SeqCst), 1, "a look that is out is not made a second time");
}

static BARE_LOOKS: AtomicUsize = AtomicUsize::new(0);

fn counts_and_says_no(_shell: &Path) -> bool {
    BARE_LOOKS.fetch_add(1, Ordering::SeqCst);
    false
}

#[test]
fn a_bare_name_is_left_to_whoever_starts_it_and_a_look_that_comes_back_in_time_is_believed() {
    let in_time = crate::os_exec::dirs_within();
    assert!(can_be_started_by(Path::new("zsh"), in_time, counts_and_says_no), "a name with no folder in it is looked for on the PATH by whoever starts it");
    assert_eq!(BARE_LOOKS.load(Ordering::SeqCst), 0, "no look is made at a bare name");
    assert!(!can_be_started_by(Path::new("/bounded-presses-share/there/no-shell"), in_time, |_| false), "a file that cannot be run is no shell");
    assert!(can_be_started_by(Path::new("/bounded-presses-share/there/a-shell"), in_time, |_| true), "a file that can be run is");
}
