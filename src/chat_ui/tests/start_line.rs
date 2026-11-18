//! The quiet line that says the agent is on its way up (build81_thread_ready_start, `b3`; the owner's answer A471: a new Thread opens ready), as data
//! with no window: what it says, where it may stand and where it may not, that it comes six seconds after the start began and not before (fix478, his A998d;
//! build240, his A709: two seconds; it came 300 ms after the first frame), that a run of pictures has it from the first frame, and that it is gone in the frame in which the
//! agent is up. `window_tests::start_line` draws it.

use crate::chat::{ChatLog, Event};
use crate::chat_ui::live_line::{Facts, Live, START_AFTER, facts_for_frame, start_facts, start_steady};
use std::time::{Duration, Instant};

fn at(base: Instant, ms: u64) -> Instant {
    base + Duration::from_millis(ms)
}

fn hello(who: &str, ready: bool) -> Event {
    Event::Hello { who: who.into(), cwd: "/w".into(), ready, session: None }
}

/// The log of a Thread whose program has begun and whose agent is not up.
fn starting(who: &str) -> ChatLog {
    let mut log = ChatLog::default();
    log.apply(Event::Reset);
    log.apply(hello(who, false));
    log
}

fn doing(facts: Option<Facts>) -> Option<String> {
    facts.and_then(|facts| facts.doing)
}

#[test]
fn an_agent_on_its_way_has_a_line_in_the_words_that_the_start_has_always_had() {
    let log = starting("Claude Code");
    assert_eq!(doing(start_facts(&log, false, false, None)).as_deref(), Some("Starting Claude Code\u{2026}"));
    // Before the agent has said who it is, the name is the one of the command that began the Thread, and then `the agent`.
    let mut nameless = ChatLog::default();
    nameless.apply(Event::Reset);
    nameless.apply(hello("", false));
    assert_eq!(doing(start_facts(&nameless, false, false, None)).as_deref(), Some("Starting the agent\u{2026}"));
    assert_eq!(doing(start_facts(&nameless, false, false, Some("cursio acp --name \"Codex\" -- codex-acp"))).as_deref(), Some("Starting Codex\u{2026}"));
}

#[test]
fn the_first_install_of_the_adapter_is_named_in_the_same_line_and_counts_only_when_it_takes_a_while() {
    let mut log = starting("Claude Code");
    log.apply(Event::Preparing { who: "Claude Code".into(), secs: 1 });
    assert_eq!(doing(start_facts(&log, false, false, None)).as_deref(), Some("Getting Claude Code ready (first time only)\u{2026}"));
    log.apply(Event::Preparing { who: "Claude Code".into(), secs: 5 });
    assert_eq!(doing(start_facts(&log, false, false, None)).as_deref(), Some("Getting Claude Code ready (first time only)\u{2026} 5s"));
}

#[test]
fn the_line_says_nothing_of_its_own_time_because_the_install_counts_its_seconds_in_its_words() {
    let facts = start_facts(&starting("Codex"), false, false, None).expect("a line");
    assert_eq!(facts.secs, 0, "the working line's `40s` is not for a start");
}

#[test]
fn it_does_not_stand_where_something_else_says_so_or_the_agent_is_up_or_gone_or_not_wanted() {
    let log = starting("Claude Code");
    assert!(start_facts(&log, false, true, None).is_none(), "a card of the room (a session that is asked for) says what goes on");
    assert!(start_facts(&log, true, false, None).is_none(), "a pane that is veiled says that it is");
    let mut up = starting("Claude Code");
    up.apply(hello("Claude Code", true));
    assert!(start_facts(&up, false, false, None).is_none(), "an agent that is up has no start to tell");
    let mut over = starting("Claude Code");
    over.apply(Event::Over);
    assert!(start_facts(&over, false, false, None).is_none(), "a start that ended has the card of a start that failed");
    let agentless = ChatLog { agentless: true, ..ChatLog::default() };
    assert!(start_facts(&agentless, false, false, None).is_none(), "nothing is starting where there is no agent");
    let mut signing_in = starting("Claude Code");
    signing_in.login = true;
    assert!(start_facts(&signing_in, false, false, None).is_none(), "the sign-in has its own card");
}

#[test]
fn an_agent_that_is_woken_has_its_own_note_and_the_line_does_not_say_it_twice() {
    let mut log = starting("Claude Code");
    log.apply(hello("Claude Code", true));
    log.apply(Event::Asleep { on: true });
    log.apply(Event::Asleep { on: false });
    log.apply(hello("Claude Code", false));
    assert!(log.waking, "the engine says that it brings the agent back");
    assert!(start_facts(&log, false, false, None).is_none(), "the note `waking Claude Code` is where that is said");
    log.apply(hello("Claude Code", true));
    assert!(!log.waking);
}

#[test]
fn it_comes_six_seconds_after_the_start_began_and_not_before() {
    // Mended by build240 (his A709, `START_AFTER`): the line of a start comes two seconds after the start began; it came 300 ms after the first frame. Mended again by
    // fix478 (his A998d): six seconds, longer than the starts of his own window (3.6 to 4.7 s), so those say nothing.
    let (mut live, t0) = (Live::default(), Instant::now());
    let facts = facts_for_frame(&starting("Claude Code"), false, false, None);
    for ms in [0, 100, 299, 300, 1_000, 1_999, 2_000, 4_700, 5_999] {
        let laid = live.lay(facts.as_ref(), at(t0, ms), true);
        assert!(laid.line.is_none(), "an agent that is up in less than that shows nothing: not yet at {ms} ms");
        assert!(laid.frames, "a frame is asked for while it waits to come ({ms} ms)");
    }
    let shown = live.lay(facts.as_ref(), at(t0, 6_000), true).line.expect("there at 6 s");
    assert_eq!((shown.line.verb.as_str(), shown.line.rest.as_str()), ("Starting", "Claude Code\u{2026}"));
    assert_eq!(shown.line.time, None, "no time is told");
}

#[test]
fn the_wait_is_counted_from_the_start_and_not_from_the_first_frame_of_a_thread_that_was_not_in_front() {
    // A tab that opened behind another one has its first frame late: the start had gone on by then (`Facts::began_ago`, from `Terminal::start_age`).
    // The window reads the age of the start again for every frame it draws, so each frame here is given its own.
    let (mut live, t0) = (Live::default(), Instant::now());
    let aged = |age: Duration| facts_for_frame(&starting("Claude Code"), false, false, None).map(|facts| facts.began_ago(age));
    assert!(live.lay(aged(START_AFTER - Duration::from_millis(100)).as_ref(), t0, true).line.is_none(), "a tenth of a second short of the quiet into the start: not yet");
    assert!(live.lay(aged(START_AFTER).as_ref(), at(t0, 100), true).line.is_some(), "the quiet into the start, a tenth of a second after the first frame it drew");
    let late = facts_for_frame(&starting("Claude Code"), false, false, None).map(|facts| facts.began_ago(Duration::from_secs(30)));
    assert!(Live::default().lay(late.as_ref(), t0, true).line.is_some(), "a start that is 30 s old has its line in its very first frame");
}

#[test]
fn the_line_of_a_turn_keeps_its_three_hundred_milliseconds() {
    let (mut live, t0) = (Live::default(), Instant::now());
    let mut log = starting("Claude Code");
    log.apply(hello("Claude Code", true));
    log.apply(Event::User { text: "go".into(), queued: false, files: Vec::new() });
    log.apply(Event::Started);
    log.apply(Event::Working { doing: None, secs: 0 });
    let facts = facts_for_frame(&log, false, false, None);
    assert!(live.lay(facts.as_ref(), t0, true).line.is_none(), "not in the first frame of a turn");
    assert!(live.lay(facts.as_ref(), at(t0, 299), true).line.is_none(), "not yet at 299 ms");
    assert!(live.lay(facts.as_ref(), at(t0, 300), true).line.is_some(), "the start's quiet is for a start only: a turn's line comes at 300 ms");
}

#[test]
fn an_agent_that_is_up_before_the_line_has_come_leaves_no_trace_of_it() {
    let (mut live, t0) = (Live::default(), Instant::now());
    let facts = facts_for_frame(&starting("Claude Code"), false, false, None);
    assert!(live.lay(facts.as_ref(), t0, true).line.is_none());
    assert!(live.lay(facts.as_ref(), at(t0, 4_500), true).line.is_none());
    let mut up = starting("Claude Code");
    up.apply(hello("Claude Code", true));
    let laid = live.lay(facts_for_frame(&up, false, false, None).as_ref(), at(t0, 4_800), true);
    assert!(laid.line.is_none() && !laid.frames, "the frame of the hello has no line and asks for none");
    // And the count of the next start begins again (build240: two seconds, not 300 ms; fix478: six seconds).
    let again = facts_for_frame(&starting("Claude Code"), false, false, None);
    assert!(live.lay(again.as_ref(), at(t0, 10_000), true).line.is_none());
    assert!(live.lay(again.as_ref(), at(t0, 15_999), true).line.is_none());
    assert!(live.lay(again.as_ref(), at(t0, 16_000), true).line.is_some());
}

#[test]
fn the_line_goes_in_the_frame_in_which_the_agent_is_up() {
    let (mut live, t0) = (Live::default(), Instant::now());
    let facts = facts_for_frame(&starting("Claude Code"), false, false, None);
    live.lay(facts.as_ref(), t0, true);
    assert!(live.lay(facts.as_ref(), at(t0, 6_400), true).line.is_some());
    let mut up = starting("Claude Code");
    up.apply(hello("Claude Code", true));
    let gone = live.lay(facts_for_frame(&up, false, false, None).as_ref(), at(t0, 6_450), true);
    assert!(gone.line.is_none(), "gone in the very frame in which the agent says that it is up");
}

#[test]
fn a_run_of_pictures_has_it_from_its_first_frame_and_asks_for_no_frame() {
    let (mut live, t0) = (Live::default(), Instant::now());
    let mut facts = start_facts(&starting("Claude Code"), false, false, None).expect("a line");
    facts.steady = true;
    let laid = live.lay(Some(&facts), t0, false);
    let shown = laid.line.expect("the picture has the line in its first frame");
    assert_eq!(shown.line.verb, "Starting");
    assert!(!laid.frames, "and nothing asks for a frame");
}

#[test]
fn a_run_that_a_script_drives_has_the_line_from_its_first_frame_too_unless_it_steps_the_clock() {
    // (a run of pictures, the clock stepped by hand, a script drives the window) -> whether the line is there from the first frame.
    for (pictures, stepped, scripted, want) in [
        (false, false, false, false), // a window that a person uses: it draws every frame, and the line waits six seconds as it was told
        (true, false, false, true),   // a run of pictures that is not stepped
        (false, false, true, true),   // a script: it draws only where a step looks, so a wait counted on drawn frames would come late
        (true, false, true, true),    // the golden check is both
        (false, true, true, false),   // a script that steps the clock: the wait is counted on that clock, which is exact
    ] {
        assert_eq!(start_steady(pictures, stepped, scripted), want, "pictures {pictures}, stepped {stepped}, scripted {scripted}");
    }
}

#[test]
fn the_line_of_an_agent_at_work_is_still_the_work_and_never_the_start() {
    let mut log = starting("Claude Code");
    log.apply(hello("Claude Code", true));
    log.apply(Event::User { text: "go".into(), queued: false, files: Vec::new() });
    log.apply(Event::Started);
    log.apply(Event::Working { doing: None, secs: 3 });
    let facts = facts_for_frame(&log, false, false, None).expect("an agent at work has a line");
    // MENDED to the new fact (fix450, his A937c): a turn whose message has just been sent says what it knows, `Planning next moves`; it said `Working`, which is
    // what `words` still says of a turn that has no words. The point of the test stands: it is the work's line (no start, no seconds of an install) and not the start's.
    assert_eq!(facts.doing.as_deref(), Some("Planning next moves"));
    assert!(!facts.start, "the line of a turn is never the line of a start");
}
