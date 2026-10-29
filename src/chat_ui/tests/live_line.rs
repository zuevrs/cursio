//! The line after the last row of a Thread at work, as data with no window (`design18_thread_alive`): what it says in each moment, where it
//! may stand and where it may not, when it comes and when it takes new words, how it fades in and what room it keeps, and when it asks for a
//! frame. `window_tests::live_line` draws it.

use crate::chat::{Item, Retrying, Tool, ToolState};
use crate::chat_ui::live_line::{Facts, Live, QUIET_FROM, ROOM, Standing, doing_of, quiet_words, words};
use std::time::{Duration, Instant};

fn at(base: Instant, ms: u64) -> Instant {
    base + Duration::from_millis(ms)
}

fn facts(doing: Option<&str>, secs: u64) -> Facts {
    Facts { doing: doing.map(str::to_string), secs, ..Facts::default() }
}

fn steady(doing: Option<&str>) -> Facts {
    Facts { steady: true, ..facts(doing, 0) }
}

fn tool(kind: &str, title: &str, state: ToolState) -> Item {
    Item::Tool(Tool {
        id: title.into(),
        title: title.into(),
        kind: kind.into(),
        state,
        details: Vec::new(),
        whole: Vec::new(),
        parent: None,
        agent: None,
        args: None,
    })
}

fn user() -> Item {
    Item::User { text: "go".into(), queued: false, files: Vec::new() }
}

// ---- what it says -----------------------------------------------------------------------------------------------------------------

#[test]
fn it_says_working_where_the_agent_says_nothing() {
    let line = words(true, None, 2).expect("an agent at work has a line");
    assert_eq!((line.verb.as_str(), line.rest.as_str(), line.time), ("Working", "", None));
}

#[test]
fn it_says_the_verb_and_what_it_is_done_to() {
    for (doing, verb, rest) in [
        ("Reading src/main.rs", "Reading", "src/main.rs"),
        ("Running cargo test --release acp::wire", "Running", "cargo test --release acp::wire"),
        ("Searching for \"SessionInfo\" src/", "Searching", "for \"SessionInfo\" src/"),
        ("Editing src/chat.rs", "Editing", "src/chat.rs"),
    ] {
        let line = words(true, Some(doing), 3).unwrap();
        assert_eq!((line.verb.as_str(), line.rest.as_str()), (verb, rest), "{doing}");
    }
}

#[test]
fn a_verb_alone_is_the_whole_line() {
    let line = words(true, Some("Thinking"), 3).unwrap();
    assert_eq!((line.verb.as_str(), line.rest.as_str()), ("Thinking", ""));
}

#[test]
fn a_doing_with_no_words_in_it_is_working() {
    for doing in ["", "   ", "\t\n "] {
        let line = words(true, Some(doing), 3).unwrap();
        assert_eq!((line.verb.as_str(), line.rest.as_str()), ("Working", ""), "{doing:?}");
    }
}

#[test]
fn nothing_is_said_where_the_agent_is_not_at_work() {
    assert_eq!(words(false, Some("Reading src/main.rs"), 99), None);
    assert_eq!(words(false, None, 0), None);
}

#[test]
fn what_a_call_is_done_to_is_cut_at_two_hundred_chars() {
    let long = format!("Reading {}", "src/".repeat(100));
    let line = words(true, Some(&long), 1).unwrap();
    assert_eq!(line.rest.chars().count(), 200, "a path of 400 chars is cut to 200");
    assert!(line.rest.starts_with("src/src/"));
    let short = "Reading ".to_string() + &"x".repeat(200);
    assert_eq!(words(true, Some(&short), 1).unwrap().rest.chars().count(), 200, "200 are the most and are kept whole");
}

#[test]
fn a_cut_never_comes_in_the_middle_of_a_flag_a_family_or_a_letter_with_its_accents() {
    // A family of emoji is five chars joined with zero-width joiners: the cut at 200 would fall inside it, so it goes whole or not at all.
    let family = "\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}";
    let line = words(true, Some(&format!("Reading {}{family}", "x".repeat(198))), 1).unwrap();
    assert_eq!(line.rest, "x".repeat(198), "the family does not fit in what is left of the 200 and goes whole");
    // A flag is two chars; the verb's cut at 24 would fall between them.
    let flag = "\u{1f1fa}\u{1f1f8}";
    let line = words(true, Some(&format!("{}{flag} rest", "v".repeat(23))), 1).unwrap();
    assert_eq!(line.verb, "v".repeat(23));
    // A letter with its accents (e + 3 combining marks) is one cluster of four chars.
    let accented = "e\u{301}\u{302}\u{303}";
    let line = words(true, Some(&format!("Reading {}{accented}", "y".repeat(198))), 1).unwrap();
    assert_eq!(line.rest, "y".repeat(198), "a letter apart from its accents is not what a person wrote");
}

#[test]
fn how_long_shows_from_ten_seconds() {
    for secs in [0, 1, 9] {
        assert_eq!(words(true, None, secs).unwrap().time, None, "{secs} s says no time");
    }
    assert_eq!(words(true, None, 10).unwrap().time.as_deref(), Some("10s"));
    assert_eq!(words(true, None, 14).unwrap().time.as_deref(), Some("14s"));
    assert_eq!(words(true, None, 75).unwrap().time, Some(crate::elapsed::took_secs(75)), "a longer wait is said as the fold line says it");
}

// ---- where it may stand -----------------------------------------------------------------------------------------------------------

fn at_work() -> Standing {
    Standing { working: true, ready: true, ..Standing::default() }
}

#[test]
fn it_stands_while_the_agent_is_at_work_and_nothing_else_says_so_or_asks() {
    assert!(at_work().stands());
}

#[test]
fn it_does_not_stand_over_a_thread_at_rest_a_finished_one_a_question_a_retry_a_lost_pane_or_an_agent_that_is_starting() {
    assert!(!Standing { working: false, ..at_work() }.stands(), "a Thread at rest has no line");
    assert!(!Standing { over: true, ..at_work() }.stands(), "a conversation that is over has none");
    assert!(!Standing { asked: true, ..at_work() }.stands(), "the card over the field asks: nothing else says anything");
    assert!(!Standing { retrying: true, ..at_work() }.stands(), "the pill already says that the provider is limiting requests");
    assert!(!Standing { link_down: true, ..at_work() }.stands(), "a pane that is veiled says that it is");
    assert!(!Standing { ready: false, ..at_work() }.stands(), "an agent that is starting says that in the pill");
}

#[test]
fn what_the_agent_does_is_the_call_that_goes_on_in_the_words_of_the_cards() {
    let read = vec![user(), tool("read", "Read src/main.rs", ToolState::Running)];
    assert_eq!(doing_of(&read).as_deref(), Some("Reading src/main.rs"));
    let run = vec![user(), tool("execute", "cargo test", ToolState::Running)];
    assert_eq!(doing_of(&run).as_deref(), Some("Running cargo test"));
    let two = vec![user(), tool("read", "Read a.rs", ToolState::Running), tool("read", "Read b.rs", ToolState::Running)];
    assert_eq!(doing_of(&two).as_deref(), Some("Reading 2 files"), "two at once are said as the cards say them");
}

#[test]
fn a_thought_that_was_the_last_word_is_thinking_and_the_rest_is_nothing_to_say() {
    let thinking = vec![user(), tool("read", "Read a.rs", ToolState::Done), Item::Thought("hm".into())];
    assert_eq!(doing_of(&thinking).as_deref(), Some("Thinking"));
    assert_eq!(doing_of(&[user()]), None, "just sent: nothing said");
    assert_eq!(doing_of(&[user(), Item::Said("here".into())]), None, "an answer that comes: nothing to say of it");
    assert_eq!(doing_of(&[user(), tool("read", "Read a.rs", ToolState::Done)]), None, "a call that ended is no call that goes on");
    assert_eq!(doing_of(&[]), None);
}

#[test]
fn a_call_of_an_earlier_turn_is_not_what_the_agent_does() {
    let items = vec![user(), tool("read", "Read a.rs", ToolState::Running), user()];
    assert_eq!(doing_of(&items), None, "the turn that is at work began at the last message");
}

#[test]
fn a_step_of_a_helper_is_not_what_the_agent_does() {
    let mut child = tool("read", "Read inner.rs", ToolState::Running);
    if let Item::Tool(tool) = &mut child {
        tool.parent = Some("t1".into());
    }
    assert_eq!(doing_of(&[user(), child]), None, "the helper's own steps are in its row, not in the line");
}

// ---- when it comes, changes and goes ------------------------------------------------------------------------------------------------

#[test]
fn it_comes_three_hundred_milliseconds_after_the_stretch_of_work_began_and_not_before() {
    let (mut live, t0) = (Live::default(), Instant::now());
    let said = facts(None, 0);
    for ms in [0, 100, 299] {
        let laid = live.lay(Some(&said), at(t0, ms), true);
        assert!(laid.line.is_none(), "not yet at {ms} ms");
        assert!(laid.frames, "a frame is asked for while it waits to come ({ms} ms)");
    }
    let shown = live.lay(Some(&said), at(t0, 300), true).line.expect("there at 300 ms");
    assert_eq!((shown.line.verb.as_str(), shown.alpha), ("Working", 0.0), "it comes in with nothing of it seen yet");
}

#[test]
fn it_fades_in_over_a_hundred_and_fifty_milliseconds() {
    let (mut live, t0) = (Live::default(), Instant::now());
    let said = facts(None, 0);
    live.lay(Some(&said), t0, true);
    live.lay(Some(&said), at(t0, 300), true);
    let half = live.lay(Some(&said), at(t0, 375), true).line.unwrap().alpha;
    assert!((0.45..=0.55).contains(&half), "half way in at 75 ms of 150: {half}");
    let whole = live.lay(Some(&said), at(t0, 450), true);
    assert_eq!(whole.line.unwrap().alpha, 1.0);
}

#[test]
fn where_motion_is_not_wanted_it_comes_whole_and_asks_for_nothing_once_it_is_there() {
    let (mut live, t0) = (Live::default(), Instant::now());
    let said = facts(Some("Reading a.rs"), 0);
    assert!(live.lay(Some(&said), t0, false).frames, "the wait of 300 ms is not motion and is waited for");
    let laid = live.lay(Some(&said), at(t0, 300), false);
    assert_eq!(laid.line.as_ref().map(|shown| shown.alpha), Some(1.0), "no fade");
    assert_eq!(laid.room, ROOM, "no move of the room: a step");
    assert!(!laid.frames, "nothing moves, so no frame is asked for: {laid:?}");
}

#[test]
fn a_thread_at_rest_asks_for_no_frame_and_keeps_no_room() {
    let (mut live, t0) = (Live::default(), Instant::now());
    for ms in [0, 16, 500, 60_000] {
        let laid = live.lay(None, at(t0, ms), true);
        assert_eq!((laid.line, laid.room, laid.frames), (None, 0.0, false), "{ms} ms");
    }
}

#[test]
fn a_line_that_stands_still_asks_for_no_frame() {
    let (mut live, t0) = (Live::default(), Instant::now());
    let said = facts(Some("Reading a.rs"), 0);
    live.lay(Some(&said), t0, true);
    live.lay(Some(&said), at(t0, 300), true);
    // The fade is 150 ms and the room moves over the room's own time: after a second both are done.
    let laid = live.lay(Some(&said), at(t0, 1300), true);
    assert_eq!(laid.room, ROOM);
    assert!(!laid.frames, "the shimmer asks for its own frames; the line asks for none: {laid:?}");
}

#[test]
fn it_goes_in_the_frame_in_which_the_thread_says_it_may_not_stand() {
    let (mut live, t0) = (Live::default(), Instant::now());
    let said = facts(None, 0);
    live.lay(Some(&said), t0, true);
    assert!(live.lay(Some(&said), at(t0, 400), true).line.is_some());
    let gone = live.lay(None, at(t0, 401), true);
    assert!(gone.line.is_none(), "gone at once, with no fade out");
}

#[test]
fn a_new_stretch_of_work_waits_for_its_own_three_hundred_milliseconds() {
    let (mut live, t0) = (Live::default(), Instant::now());
    let said = facts(None, 0);
    live.lay(Some(&said), t0, true);
    assert!(live.lay(Some(&said), at(t0, 400), true).line.is_some());
    live.lay(None, at(t0, 500), true);
    assert!(live.lay(Some(&said), at(t0, 600), true).line.is_none(), "the question was answered and the agent goes on: the line waits again");
    assert!(live.lay(Some(&said), at(t0, 900), true).line.is_some());
}

#[test]
fn a_call_that_is_over_in_a_blink_does_not_change_the_words() {
    let (mut live, t0) = (Live::default(), Instant::now());
    let quiet = facts(None, 0);
    live.lay(Some(&quiet), t0, true);
    live.lay(Some(&quiet), at(t0, 300), true);
    // A call begins at 400 ms and is over at 500: the words never changed.
    for (ms, now) in [(400, facts(Some("Reading a.rs"), 0)), (450, facts(Some("Reading a.rs"), 0)), (500, quiet.clone()), (900, quiet.clone())] {
        let shown = live.lay(Some(&now), at(t0, ms), true).line.unwrap();
        assert_eq!(shown.line.verb, "Working", "{ms} ms");
    }
}

#[test]
fn a_call_that_lasts_gives_the_line_its_words_after_they_have_stood_for_three_hundred_milliseconds() {
    let (mut live, t0) = (Live::default(), Instant::now());
    let quiet = facts(None, 0);
    let reading = facts(Some("Reading src/a.rs"), 0);
    live.lay(Some(&quiet), t0, true);
    live.lay(Some(&quiet), at(t0, 300), true);
    let held = live.lay(Some(&reading), at(t0, 400), true);
    assert_eq!(held.line.unwrap().line.verb, "Working", "the words are held for 300 ms");
    assert!(held.frames, "and the frame that ends the hold is asked for");
    assert_eq!(live.lay(Some(&reading), at(t0, 699), true).line.unwrap().line.verb, "Working");
    let shown = live.lay(Some(&reading), at(t0, 700), true).line.unwrap();
    assert_eq!((shown.line.verb.as_str(), shown.line.rest.as_str()), ("Reading", "src/a.rs"));
}

#[test]
fn the_time_is_not_held_it_counts() {
    let (mut live, t0) = (Live::default(), Instant::now());
    live.lay(Some(&facts(None, 8)), t0, true);
    live.lay(Some(&facts(None, 9)), at(t0, 300), true);
    assert_eq!(live.lay(Some(&facts(None, 9)), at(t0, 301), true).line.unwrap().line.time, None);
    assert_eq!(live.lay(Some(&facts(None, 10)), at(t0, 302), true).line.unwrap().line.time.as_deref(), Some("10s"), "at once, with no hold");
}

// ---- the room ------------------------------------------------------------------------------------------------------------------------

#[test]
fn the_room_is_the_box_of_the_line_once_it_is_there_and_none_once_it_is_gone() {
    let (mut live, t0) = (Live::default(), Instant::now());
    let said = facts(None, 0);
    live.lay(Some(&said), t0, true);
    live.lay(Some(&said), at(t0, 300), true);
    assert_eq!(live.lay(Some(&said), at(t0, 2000), true).room, ROOM);
    live.lay(None, at(t0, 2100), true);
    assert_eq!(live.lay(None, at(t0, 4000), true).room, 0.0);
}

#[test]
fn the_end_rises_once_when_the_line_comes_and_falls_once_when_it_goes() {
    let (mut live, t0) = (Live::default(), Instant::now());
    let said = facts(None, 0);
    let mut rooms = Vec::new();
    for ms in (0..3000).step_by(10) {
        let now = at(t0, ms);
        rooms.push(live.lay(if ms < 1500 { Some(&said) } else { None }, now, true).room);
    }
    let mut turns = 0;
    let mut rising = None;
    for pair in rooms.windows(2) {
        let (from, to) = (pair[0], pair[1]);
        if to == from {
            continue;
        }
        let now_rising = to > from;
        if rising.is_some_and(|before| before != now_rising) {
            turns += 1;
        }
        rising = Some(now_rising);
    }
    assert_eq!(turns, 1, "one rise and one fall, no wobble between: {rooms:?}");
    assert!(rooms.iter().all(|room| (0.0..=ROOM).contains(room)), "never more than the box and never less than none: {rooms:?}");
    assert_eq!(rooms.iter().cloned().fold(0.0, f32::max), ROOM);
}

#[test]
fn where_motion_is_not_wanted_the_room_is_a_step() {
    let (mut live, t0) = (Live::default(), Instant::now());
    let said = facts(None, 0);
    live.lay(Some(&said), t0, false);
    assert_eq!(live.lay(Some(&said), at(t0, 300), false).room, ROOM);
    assert_eq!(live.lay(None, at(t0, 400), false).room, 0.0);
}

#[test]
fn a_run_of_pictures_has_the_line_at_the_first_frame_with_the_words_of_that_frame() {
    let (mut live, t0) = (Live::default(), Instant::now());
    let laid = live.lay(Some(&steady(Some("Reading src/a.rs"))), t0, false);
    let shown = laid.line.expect("no wait of 300 ms in a run that is not stepped: what a picture shows must not depend on how long a script took");
    assert_eq!((shown.line.verb.as_str(), shown.line.rest.as_str(), shown.alpha), ("Reading", "src/a.rs", 1.0));
    assert!(!laid.frames, "nothing is waited for, so no frame is asked");
    assert_eq!(laid.room, ROOM, "and the room is there with it");
}

#[test]
fn a_run_of_pictures_takes_new_words_in_the_next_frame_and_none_is_held() {
    let (mut live, t0) = (Live::default(), Instant::now());
    live.lay(Some(&steady(None)), t0, false);
    let laid = live.lay(Some(&steady(Some("Running cargo test"))), at(t0, 1), false);
    assert_eq!(laid.line.expect("the line stands").line.verb, "Running");
    assert!(!laid.frames);
    assert!(live.lay(None, at(t0, 2), false).line.is_none(), "and it goes with the turn, as everywhere");
}

#[test]
fn a_clock_that_is_stepped_by_hand_counts_the_waits_as_it_did() {
    let (mut live, t0) = (Live::default(), Instant::now());
    assert!(live.lay(Some(&facts(None, 0)), t0, false).line.is_none(), "not steady: the 300 ms are counted");
    assert!(live.lay(Some(&facts(None, 0)), at(t0, 300), false).line.is_some());
}

// ---- an agent that is at work and says nothing for a minute (fix131, r1) ----------------------------------------------------------------

/// A frame's facts for an agent of a card (`Claude Code`) that has told `news` things so far.
fn heard(doing: Option<&str>, secs: u64, news: u64) -> Facts {
    Facts { news, agent: "Claude Code", ..facts(doing, secs) }
}

/// A line that is up and has been seen for a while: the first frame is at `t0`, the line comes 300 ms later.
fn up_at(live: &mut Live, t0: Instant, first: &Facts) {
    live.lay(Some(first), t0, true);
    assert!(live.lay(Some(first), at(t0, 300), true).line.is_some(), "the line is up");
}

fn quiet_of(live: &mut Live, facts: &Facts, now: Instant) -> Option<String> {
    live.lay(Some(facts), now, true).line.expect("the line is up").line.quiet
}

#[test]
fn the_quiet_words_say_whose_silence_it_is_and_for_how_long() {
    assert_eq!(QUIET_FROM, 60);
    assert_eq!(quiet_words("Claude Code", 59), None, "under a minute is no silence worth a sentence");
    assert_eq!(quiet_words("Claude Code", 60).as_deref(), Some("no word from Claude Code for 1m"));
    assert_eq!(quiet_words("Claude Code", 65).as_deref(), Some("no word from Claude Code for 1m 5s"));
    assert_eq!(quiet_words("Codex", 125).as_deref(), Some("no word from Codex for 2m 5s"));
    assert_eq!(quiet_words("Codex", 600).as_deref(), Some("no word from Codex for 10m"), "as the time of a turn is said everywhere");
}

#[test]
fn an_agent_that_has_no_card_is_the_agent() {
    for name in ["", "   "] {
        assert_eq!(quiet_words(name, 70).as_deref(), Some("no word from the agent for 1m 10s"), "{name:?}");
    }
}

#[test]
fn a_line_says_nothing_of_a_silence_until_a_minute_has_gone() {
    let (mut live, t0) = (Live::default(), Instant::now());
    up_at(&mut live, t0, &heard(None, 0, 3));
    for ms in [301, 30_000, 59_999] {
        assert_eq!(quiet_of(&mut live, &heard(None, ms / 1000, 3), at(t0, ms)), None, "{ms} ms");
    }
    assert_eq!(quiet_of(&mut live, &heard(None, 60, 3), at(t0, 60_000)).as_deref(), Some("no word from Claude Code for 1m"));
}

#[test]
fn the_silence_counts_as_the_time_does_and_is_never_held() {
    let (mut live, t0) = (Live::default(), Instant::now());
    up_at(&mut live, t0, &heard(None, 0, 3));
    let mut said = Vec::new();
    for secs in 60..=64 {
        let shown = live.lay(Some(&heard(None, secs, 3)), at(t0, secs * 1000), true).line.unwrap().line;
        said.push((shown.time.clone().unwrap(), shown.quiet.clone().unwrap()));
    }
    assert_eq!(said[0], ("1m".to_string(), "no word from Claude Code for 1m".to_string()));
    assert_eq!(said[4], ("1m 4s".to_string(), "no word from Claude Code for 1m 4s".to_string()), "each second says its own number, in the frame it is told in");
    assert!(said.windows(2).all(|pair| pair[0] != pair[1]), "{said:?}");
}

#[test]
fn it_goes_in_the_frame_in_which_anything_is_told_and_comes_again_a_minute_after() {
    let (mut live, t0) = (Live::default(), Instant::now());
    up_at(&mut live, t0, &heard(None, 0, 3));
    assert!(quiet_of(&mut live, &heard(None, 61, 3), at(t0, 61_000)).is_some(), "a silence that went on");
    assert_eq!(quiet_of(&mut live, &heard(None, 61, 4), at(t0, 61_001)), None, "one more thing was told: gone at once");
    assert_eq!(quiet_of(&mut live, &heard(None, 120, 4), at(t0, 120_000)), None, "a minute is counted from the frame that saw it, not from before");
    assert!(quiet_of(&mut live, &heard(None, 121, 4), at(t0, 121_001)).is_some(), "and the silence is said again a minute after the last word");
}

#[test]
fn the_clock_of_the_turn_is_no_news_so_a_count_that_stands_still_is_a_silence() {
    // The log does not count a beat or the clock of the turn at all (`chat::news_tests`), so what the line sees of an agent that only beats is one
    // count for as long as it likes, while the seconds of the turn go on.
    let (mut live, t0) = (Live::default(), Instant::now());
    up_at(&mut live, t0, &heard(None, 0, 7));
    for secs in (1..=70).step_by(3) {
        quiet_of(&mut live, &heard(None, secs, 7), at(t0, secs * 1000));
    }
    assert_eq!(quiet_of(&mut live, &heard(None, 70, 7), at(t0, 70_000)).as_deref(), Some("no word from Claude Code for 1m 10s"));
}

#[test]
fn a_call_that_goes_on_a_thought_or_a_wait_has_no_quiet_words() {
    let (mut live, t0) = (Live::default(), Instant::now());
    up_at(&mut live, t0, &heard(Some("Reading src/main.rs"), 0, 3));
    assert_eq!(quiet_of(&mut live, &heard(Some("Reading src/main.rs"), 100, 3), at(t0, 100_000)), None, "a tool that runs says what it does: that is not silence");
    assert_eq!(quiet_of(&mut live, &heard(Some("Thinking"), 101, 3), at(t0, 101_000)), None, "an agent that thinks has the verb Thinking");
    assert_eq!(quiet_of(&mut live, &heard(Some("Running cargo test"), 102, 3), at(t0, 102_000)), None);
    let wait = Retrying { attempt: 1, of: 3, left: Some(8) };
    let waiting = live.lay_with(Some(&heard(None, 103, 3)), Some(wait), at(t0, 103_000), true).line.unwrap().line;
    assert_eq!((waiting.verb.as_str(), waiting.stop, waiting.quiet), ("Retrying", true, None), "a wait that has its Stop says its own words");
    let sent = Retrying { attempt: 1, of: 3, left: None };
    let after = live.lay_with(Some(&heard(None, 104, 3)), Some(sent), at(t0, 104_000), true).line.unwrap().line;
    assert_eq!(after.quiet, None, "the try that follows a wait says which try it is, and no more");
    assert!(quiet_of(&mut live, &heard(None, 105, 3), at(t0, 105_000)).is_some(), "once the tries are over a silence that goes on is said again");
}

#[test]
fn a_run_of_pictures_that_is_not_stepped_says_no_quiet_words() {
    let (mut live, t0) = (Live::default(), Instant::now());
    let shown = live.lay(Some(&Facts { steady: true, ..heard(None, 0, 3) }), t0, false).line.unwrap();
    assert_eq!(shown.line.quiet, None);
    let later = live.lay(Some(&Facts { steady: true, ..heard(None, 0, 3) }), at(t0, 90_000), false).line.unwrap();
    assert_eq!(later.line.quiet, None, "such a run has no time to count a minute on");
}

#[test]
fn a_thread_that_stops_standing_forgets_how_long_it_was_quiet() {
    let (mut live, t0) = (Live::default(), Instant::now());
    up_at(&mut live, t0, &heard(None, 0, 3));
    assert!(quiet_of(&mut live, &heard(None, 90, 3), at(t0, 90_000)).is_some());
    live.lay(None, at(t0, 91_000), true);
    live.lay(Some(&heard(None, 92, 3)), at(t0, 92_000), true);
    assert_eq!(quiet_of(&mut live, &heard(None, 93, 3), at(t0, 93_000)), None, "a question was answered and the agent goes on: it has a minute again");
    assert!(quiet_of(&mut live, &heard(None, 152, 3), at(t0, 152_000)).is_some());
}

#[test]
fn a_clock_that_is_stepped_by_hand_counts_the_seconds_of_the_turn_on_it_too() {
    let (mut live, t0) = (Live::default(), Instant::now());
    let stepped = |news| Facts { stepped: true, ..heard(None, 0, news) };
    live.lay(Some(&stepped(3)), t0, false);
    live.lay(Some(&stepped(3)), at(t0, 300), false);
    let shown = live.lay(Some(&stepped(3)), at(t0, 70_000), false).line.unwrap().line;
    assert_eq!(shown.time.as_deref(), Some("1m 10s"), "the real clock of the turn is not moved by a script: the stepped one is read");
    assert_eq!(shown.quiet.as_deref(), Some("no word from Claude Code for 1m 10s"));
    let unstepped = live.lay(Some(&heard(None, 0, 3)), at(t0, 70_001), false).line.unwrap().line;
    assert_eq!(unstepped.time, None, "a clock that is not stepped says what the turn told, and the quiet words are counted on the frames");
}
