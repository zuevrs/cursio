//! When the Agents page looks again at what is installed (`catalogue_page::look_due` and `shell_due`): the end of a command asks for a look unless one was just made, and the person's
//! shell, which reads every startup file that person has, is not asked again within ten seconds of its last answer. What each look finds is `window_tests/agents_look_again.rs`.

use super::*;
use catalogue_page::{look_due, shell_due};
use std::time::{Duration, Instant};

#[test]
fn the_end_of_a_command_asks_for_a_look_only_when_none_was_made_a_moment_ago() {
    let began = Instant::now();
    let at = |millis: u64| began + Duration::from_millis(millis);
    assert!(look_due(None, at(0)), "no look was made yet");
    assert!(!look_due(Some(began), at(0)), "one was made this moment: a run of short commands is one look");
    assert!(!look_due(Some(began), at(1000)));
    assert!(look_due(Some(began), at(1600)), "after a second and a half the next end asks again");
    assert!(!look_due(Some(at(5000)), at(0)), "a clock that is behind its last look is no reason to look");
}

#[test]
fn the_persons_shell_is_asked_the_first_time_and_again_only_after_ten_seconds() {
    let began = Instant::now();
    let at = |secs: u64| began + Duration::from_secs(secs);
    assert!(shell_due(None, at(0)), "it was never asked");
    assert!(!shell_due(Some(began), at(3)), "its last answer is three seconds old");
    assert!(!shell_due(Some(began), at(9)));
    assert!(shell_due(Some(began), at(10)), "ten seconds on, an install that a version manager made known to the shell is looked for");
}
