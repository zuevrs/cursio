//! A login shell that was too slow to answer is told apart from one that had nothing to say (b5886). A shell with a heavy startup file (a version manager, a prompt that fetches) can take more
//! than the six seconds that it was given when the Mac has just started or is busy, and the ask read that as an answer of nothing: the Agents page, the first screen and the search then took the
//! person's agents for missing. A shell that is not done is now `Err` with the word `TimedOut`, is asked once more with half a minute, and where it stays silent what was known is kept. The
//! shells here are programs of the test's own that end at once when they are run with no word (the first run that a program is given), and sleep when they are asked.

#[cfg(unix)]
use super::*;
#[cfg(unix)]
use crate::testkit::scratch::Scratch;
#[cfg(unix)]
use crate::testkit::{slack_below, stage};

/// A shell of the test's own, staged whole and run once with no word (the system holds back the first run of a program it has not seen).
#[cfg(unix)]
fn staged(path: &Path, body: &str) -> PathBuf {
    let program = stage::executable(path, body);
    stage::first_run(&program);
    program
}

/// A shell that has not answered when its time is out.
#[cfg(unix)]
const SLOW: &str = "#!/bin/sh\n[ $# -eq 0 ] && exit 0\nsleep 20\n";

#[cfg(unix)]
fn names() -> Vec<String> {
    ["agent-one", "agent-two"].map(String::from).to_vec()
}

#[cfg(unix)]
fn set(words: &[&str]) -> HashSet<String> {
    words.iter().map(|word| word.to_string()).collect()
}

#[cfg(unix)]
#[test]
fn a_shell_that_sleeps_past_its_time_gave_no_answer_and_one_with_nothing_to_say_gave_an_empty_one() {
    let scratch = Scratch::new("login-shell-silence");
    let dir = scratch.create().to_path_buf();
    let slow = staged(&dir.join("slow"), SLOW);
    let quiet = staged(&dir.join("quiet"), "#!/bin/sh\nexit 0\n");
    let started = Instant::now();
    let silent = login_shell_answer(&slow, "ignored", Duration::from_millis(700));
    assert_eq!(silent.as_ref().map_err(|none| none.why), Err(Why::TimedOut), "a shell that was not done in its time is no answer, and not an answer of nothing: {silent:?}");
    assert!(started.elapsed() < slack_below(Duration::from_secs(10), Duration::from_secs(20)), "it was ended and not waited for: {:?}", started.elapsed());
    assert_eq!(login_shell_answer(&quiet, "ignored", Duration::from_secs(5)), Ok(String::new()), "a shell that ended by itself with nothing to say answered with nothing");
    let missing = login_shell_answer(&dir.join("no-such-shell"), "ignored", Duration::from_secs(1));
    assert_eq!(missing.map_err(|none| none.why), Err(Why::NotStarted), "a shell that does not start is a third thing");
    // The callers that read a word and not a verdict are as they were: nothing for a silence.
    assert_eq!(login_shell_output(&slow, "ignored", Duration::from_millis(500)), "");
}

#[cfg(unix)]
#[test]
fn a_shell_that_was_not_done_is_asked_once_more_and_what_it_names_the_second_time_is_found() {
    let scratch = Scratch::new("login-shell-second-ask");
    let dir = scratch.create().to_path_buf();
    let mark = dir.join("asked-once");
    // The first ask makes the mark and sleeps; the second finds the mark and answers at once (the system had the startup files by then).
    let body = format!("#!/bin/sh\n[ $# -eq 0 ] && exit 0\nif [ -e '{m}' ]; then echo cursio-agent:agent-one; exit 0; fi\n: > '{m}'\nsleep 20\n", m = mark.display());
    let shell = staged(&dir.join("sh"), &body);
    let started = Instant::now();
    let has = ask_shell_patiently(&shell, &names(), Duration::from_millis(700), Duration::from_secs(10));
    assert!(has.complete(), "the second ask ended by the shell's own word: {has:?}");
    assert_eq!(has.found, set(&["agent-one"]), "what the shell has is found and what it has not is not");
    assert!(mark.exists(), "the first ask was made, and was not done in its time");
    assert!(started.elapsed() < slack_below(Duration::from_secs(10), Duration::from_secs(20)), "the first ask was ended at its time: {:?}", started.elapsed());
}

#[cfg(unix)]
#[test]
fn a_shell_that_is_not_done_either_time_is_told_as_silent_and_what_was_known_is_kept() {
    let scratch = Scratch::new("login-shell-silent-twice");
    let dir = scratch.create().to_path_buf();
    let slow = staged(&dir.join("sh"), SLOW);
    let started = Instant::now();
    let has = ask_shell_patiently(&slow, &names(), Duration::from_millis(500), Duration::from_millis(700));
    assert_eq!(has.unanswered, Some(Why::TimedOut), "{has:?}");
    assert!(!has.complete() && has.found.is_empty(), "it said nothing before it was ended: {has:?}");
    assert!(started.elapsed() < slack_below(Duration::from_secs(10), Duration::from_secs(20)), "both asks were ended at their times: {:?}", started.elapsed());
    let known = set(&["agent-one"]);
    assert_eq!(has.over(&known), known, "a silence is no word that the agent was taken away");
    // A shell that ended by itself said it all: what it does not name is gone. One that was ended in the middle of its list adds what it did say.
    assert_eq!(ShellHas::answered(set(&["agent-two"])).over(&known), set(&["agent-two"]));
    let partial = ShellHas { found: set(&["agent-two"]), unanswered: Some(Why::TimedOut), ..ShellHas::default() };
    assert_eq!(partial.over(&known), set(&["agent-one", "agent-two"]));
}

#[cfg(unix)]
#[test]
fn a_shell_that_does_not_start_is_not_asked_a_second_time() {
    let scratch = Scratch::new("login-shell-not-started");
    let dir = scratch.create().to_path_buf();
    let started = Instant::now();
    let has = ask_shell_patiently(&dir.join("no-such-shell"), &names(), Duration::from_secs(1), Duration::from_secs(30));
    assert_eq!(has.unanswered, Some(Why::NotStarted), "{has:?}");
    assert!(started.elapsed() < slack_below(Duration::from_secs(5), Duration::from_secs(20)), "there was no second ask to wait for: {:?}", started.elapsed());
}

#[cfg(unix)]
#[test]
fn a_program_is_found_through_a_shell_that_was_slow_the_first_time_as_the_list_of_agents_finds_it() {
    let scratch = Scratch::new("login-shell-has-slow");
    let dir = scratch.create().to_path_buf();
    let mark = dir.join("asked-once");
    // The first ask makes the mark and sleeps, as a shell with a heavy startup does on a Mac that has just started; the second finds the mark and answers.
    let body = format!("#!/bin/sh\n[ $# -eq 0 ] && exit 0\nif [ -e '{m}' ]; then echo cursio-agent:agent-one; exit 0; fi\n: > '{m}'\nsleep 20\n", m = mark.display());
    let shell = staged(&dir.join("sh"), &body);
    assert!(shell_has_within(&shell, "agent-one", Duration::from_millis(700), Duration::from_secs(10)), "the second ask found it");
    assert!(mark.exists(), "the first ask was made and was not done in its time");
    // One that has not got it is not found, and one that never answers has none (what was known of it is the caller's to keep).
    std::fs::create_dir_all(dir.join("quiet")).unwrap();
    std::fs::create_dir_all(dir.join("slow")).unwrap();
    let quiet = staged(&dir.join("quiet").join("sh"), "#!/bin/sh\n[ $# -eq 0 ] && exit 0\nexit 0\n");
    assert!(!shell_has_within(&quiet, "agent-one", Duration::from_secs(5), Duration::from_secs(5)));
    let slow = staged(&dir.join("slow").join("sh"), SLOW);
    assert!(!shell_has_within(&slow, "agent-one", Duration::from_millis(400), Duration::from_millis(500)));
}
