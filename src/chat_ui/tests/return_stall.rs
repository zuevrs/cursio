//! A Thread whose turn was at work when the computer came back (`returns`) counts the agent's silence from the return and says that the computer is back, for as long as the agent has told nothing
//! since. After `RETURNED_FOR` it offers the one press that a stalled stream has (`Stop and send again`) where nothing would be lost by it, and leaves a call that is open alone. The rule is a pure function
//! of the seconds, whether a call is open and the kinds of the tools that ran (`live_line::return_stall`); the rest is the log read into the line's facts and the line over time.

use super::waits_for_person::thread_of;
use crate::chat::{ChatLog, Event, Retrying};
use crate::chat_ui::live_line::{
    Facts, Live, LiveLine, QUIET_FROM, RETURNED_FOR, STALL_FROM, facts as facts_of_log, no_word_since_return_words, return_stall, returned_words, silent_words,
};
use std::time::{Duration, Instant};

fn at(base: Instant, ms: u64) -> Instant {
    base + Duration::from_millis(ms)
}

fn began(id: &str, title: &str, kind: &str) -> Event {
    Event::ToolBegan { id: id.into(), title: title.into(), kind: kind.into(), parent: None, agent: None, args: None }
}

fn thought(text: &str) -> Event {
    Event::Thought { text: text.into() }
}

fn facts_in(log: &ChatLog) -> Facts {
    Facts { steady: false, stepped: false, ..facts_of_log(log, false, None).expect("the line may stand over a Thread at work") }
}

/// The facts of a Thread whose turn was at work when the computer came back: the count of the agent's news that was told then is the count it is at now.
fn back_in(log: &ChatLog) -> Facts {
    let facts = facts_in(log);
    Facts { returned: Some(facts.news), ..facts }
}

/// The line `secs` seconds after the frame that saw the count of the agent's news as it is now.
fn line_after(facts: &Facts, tries: Option<Retrying>, secs: u64) -> LiveLine {
    let (mut live, t0) = (Live::default(), Instant::now());
    live.lay_with(Some(facts), tries, t0, true);
    live.lay_with(Some(facts), tries, at(t0, 300), true);
    live.lay_with(Some(facts), tries, at(t0, secs * 1000), true).line.expect("the line is up").line
}

const TOOL_RUNNING: &str = "a tool is still running";
const CHANGED: &str = "this turn has changed files";

// ---- the rule ----------------------------------------------------------------------------------------------------------------------

#[test]
fn the_wait_after_a_return_has_two_halves_and_the_press_comes_only_in_the_second_where_nothing_would_be_lost() {
    assert!(RETURNED_FOR < STALL_FROM, "the press is offered sooner than for a stream that has only gone quiet");
    for (what, call_open, kinds) in [("no tool", false, vec![]), ("a call that is open", true, vec!["execute"]), ("an edit", false, vec!["edit"])] {
        let first = return_stall(0, call_open, &kinds).unwrap_or_else(|| panic!("{what}: the line says that the computer is back"));
        assert_eq!((first.words, first.offer, first.why), (Some(returned_words()), false, None), "{what}: nothing is offered in the first moments");
        let last = return_stall(RETURNED_FOR - 1, call_open, &kinds).expect("still the first half");
        assert_eq!((last.offer, last.why), (false, None), "{what}: a second short of it");
    }
    let looked = return_stall(RETURNED_FOR, false, &["read", "search"]).expect("the second half");
    assert_eq!((looked.words, looked.offer, looked.why), (Some(no_word_since_return_words()), true, None), "a turn that only looked: the press is offered");
    let none = return_stall(RETURNED_FOR, false, &[]).expect("the second half");
    assert!(none.offer, "a turn that ran no tool");
    let open = return_stall(RETURNED_FOR + 600, true, &["execute"]).expect("a call that is open is said to be");
    assert_eq!((open.words, open.offer, open.why.as_deref()), (None, false, Some(TOOL_RUNNING)), "a long command is left alone, however long it takes, and the line says why there is no press");
    let changed = return_stall(RETURNED_FOR, false, &["read", "edit"]).expect("a turn that changed files");
    assert_eq!((changed.offer, changed.why.as_deref()), (false, Some(CHANGED)), "a turn that changed files is not offered the press");
}

// ---- the line over time ------------------------------------------------------------------------------------------------------------

#[test]
fn the_line_says_that_the_computer_is_back_and_the_stop_stands_beside_it_and_nothing_is_offered_in_the_first_moments() {
    let log = thread_of("Claude", vec![thought("Let me think about the parser.")]);
    let line = line_after(&back_in(&log), None, 5);
    assert_eq!(line.quiet, Some(returned_words()), "the computer is back, and the agent is waited for");
    assert!(line.stop && !line.again && line.why.is_none(), "the Stop is the person's, and no press that sends anything stands yet");
}

#[test]
fn after_the_first_half_minute_a_quiet_stream_is_offered_the_press_that_a_stalled_one_has_and_the_words_count_no_stall() {
    let log = thread_of("Claude", vec![thought("Let me think about the parser.")]);
    let line = line_after(&back_in(&log), None, RETURNED_FOR);
    assert_eq!(line.quiet, Some(no_word_since_return_words()));
    assert!(line.stop && line.again, "the Stop and the person's press stand together");
    let still = line_after(&back_in(&log), None, STALL_FROM + 60);
    assert_eq!((still.quiet, still.again), (Some(no_word_since_return_words()), true), "and the words stay for as long as the silence does");
}

#[test]
fn a_call_that_is_open_after_a_return_is_never_offered_a_press_and_the_line_says_why() {
    let log = thread_of("Claude", vec![began("c", "cargo test --release", "execute")]);
    let line = line_after(&back_in(&log), None, RETURNED_FOR + 120);
    assert!(!line.again, "a build that goes on after the computer came back is a build that goes on");
    assert_eq!(line.why.as_deref(), Some(TOOL_RUNNING));
}

#[test]
fn a_word_of_the_agent_ends_the_notice_of_the_return_in_the_frame_that_hears_it() {
    let log = thread_of("Claude", vec![thought("Let me think about the parser.")]);
    let facts = back_in(&log);
    let (mut live, t0) = (Live::default(), Instant::now());
    live.lay(Some(&facts), t0, true);
    live.lay(Some(&facts), at(t0, 300), true);
    let said = live.lay(Some(&facts), at(t0, 40_000), true).line.expect("the line is up").line;
    assert!(said.quiet.is_some() && said.again, "the notice and the press, forty seconds after the return");
    let heard = Facts { news: facts.news + 1, ..facts };
    let line = live.lay(Some(&heard), at(t0, 40_100), true).line.expect("the line is still up").line;
    assert_eq!((line.quiet, line.again, line.why), (None, false, None), "the next word of the agent takes the words and the press away");
}

#[test]
fn the_silence_is_counted_from_the_return_and_not_from_the_last_word_before_the_sleep() {
    // A message that nothing answered says `Planning next moves`, a verb that the notice of a quiet agent may stand beside from the minute.
    let log = thread_of("Claude", Vec::new());
    let (facts, t0) = (facts_in(&log), Instant::now());
    let mut live = Live::default();
    live.lay(Some(&facts), t0, true);
    live.lay(Some(&facts), at(t0, 300), true);
    let slept = live.lay(Some(&facts), at(t0, (QUIET_FROM + 40) * 1000), true).line.expect("the line is up").line;
    assert!(slept.quiet.is_some(), "a minute and more of silence before the return");
    live.forget_silence();
    let back = Facts { returned: Some(facts.news), ..facts };
    let first = live.lay(Some(&back), at(t0, (QUIET_FROM + 40) * 1000 + 100), true).line.expect("the line is up").line;
    assert_eq!(first.quiet, Some(returned_words()), "the count began anew with the return");
    let later = live.lay(Some(&back), at(t0, (QUIET_FROM + 40 + RETURNED_FOR) * 1000 + 200), true).line.expect("the line is up").line;
    assert_eq!(later.quiet, Some(no_word_since_return_words()));
}

#[test]
fn what_has_words_of_its_own_keeps_them_over_the_notice_of_a_return() {
    let log = thread_of("Claude", vec![thought("Let me think about the parser.")]);
    let facts = back_in(&log);
    let silent = Facts { silent: Some(70), ..facts.clone() };
    assert_eq!(line_after(&silent, None, 5).quiet, Some(silent_words(70)), "the engine told the silence: its words are the line's");
    let again = Some(Retrying { attempt: 1, of: 3, left: Some(8) });
    assert_eq!(line_after(&facts, again, 5).quiet, None, "a turn that is sent again says that, and not that the computer is back");
    let steady = Facts { steady: true, ..facts.clone() };
    assert_eq!(line_after(&steady, None, 5).quiet, None, "a run of pictures has no time to count it on");
}

#[test]
fn a_start_and_a_turn_that_asks_have_no_return_to_say() {
    let log = thread_of("Claude", vec![thought("Let me think about the parser.")]);
    let facts = Facts { start: true, ..facts_in(&log) };
    assert_eq!(facts.returned(Some(3)).returned, None, "a start has no turn to be in");
    assert_eq!(facts_in(&log).returned(Some(3)).returned, Some(3));
}
