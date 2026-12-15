//! The line after the last row of a Thread at work, as data with no window (`design18_thread_alive`): what it says in each moment, where it
//! may stand and where it may not, when it comes and when it takes new words, how it fades in and what room it keeps, and when it asks for a
//! frame. `window_tests::live_line` draws it.

use crate::chat::{ChatLog, Event, Item, Retrying, Tool, ToolState};
use crate::chat_ui::live_line::{Facts, HOLD, Live, QUIET_FROM, ROOM, Standing, doing_of, facts as facts_of_log, quiet_words, says_the_same_time, words, writing};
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
        purpose: None,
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
fn a_thought_that_was_the_last_word_is_thinking_and_what_is_between_the_calls_says_what_the_turn_knows() {
    // MENDED to the new fact (fix450, his A937c: «у нас везде пишет только working?»): the three turns that said nothing here (a message just sent, an answer
    // that comes, a call that ended) said `Working`, and each now says what the turn knows (the section below pins each state with its own cases).
    let thinking = vec![user(), tool("read", "Read a.rs", ToolState::Done), Item::Thought("hm".into())];
    assert_eq!(doing_of(&thinking).as_deref(), Some("Thinking"));
    assert_eq!(doing_of(&[user()]).as_deref(), Some("Planning next moves"), "just sent: nothing has come since the message");
    // MENDED to the new fact (b2493, his A987a «Writing нет»): an answer that comes said `Writing`, and now it says no word: the text is the sign that the agent works.
    assert_eq!(doing_of(&[user(), Item::Said("here".into())]), None, "an answer that comes: the agent writes, and the line is silent");
    assert_eq!(doing_of(&[user(), tool("read", "Read a.rs", ToolState::Done)]).as_deref(), Some("Planning next moves"), "a call that ended is no call that goes on");
    assert_eq!(doing_of(&[]), None);
}

#[test]
fn a_call_of_an_earlier_turn_is_not_what_the_agent_does() {
    let items = vec![user(), tool("read", "Read a.rs", ToolState::Running), user()];
    // MENDED to the new fact (fix450): the turn that is at work began at the last message and nothing has come since, so it says that (it said `Working`).
    // The point of the test stands: the call of the turn before is not what the agent does.
    assert_eq!(doing_of(&items).as_deref(), Some("Planning next moves"), "the turn that is at work began at the last message");
}

#[test]
fn a_step_of_a_helper_is_not_what_the_agent_does() {
    let mut child = tool("read", "Read inner.rs", ToolState::Running);
    if let Item::Tool(tool) = &mut child {
        tool.parent = Some("t1".into());
    }
    assert_eq!(doing_of(&[user(), child]), None, "the helper's own steps are in its row, not in the line");
}

// ---- what the turn knows where no call goes on and no thought is the last word (fix450, his A937c) ---------------------------------------
//
// `Working` was all that the line had to say between the calls and before the first word, where Cursor and the others say what the turn is at: the
// words are `Planning next moves` (nothing has come since the message, or the last row is the result of a call and none goes on), no word at all where the last
// row is the agent's own text (it said `Writing` until b2493: the text is the sign), and `Working` only for a turn that is none of these. All are plain data over the
// items of the Thread.

#[test]
fn a_message_that_has_just_been_sent_has_the_agent_planning_its_next_moves() {
    assert_eq!(doing_of(&[user()]).as_deref(), Some("Planning next moves"), "nothing has come since the message");
    // Messages that went before it, whole turns of them, are not what the turn at work is at.
    let earlier = vec![user(), tool("read", "Read a.rs", ToolState::Done), Item::Said("done".into()), user()];
    assert_eq!(doing_of(&earlier).as_deref(), Some("Planning next moves"), "the turn that is at work began at the last message");
    // The verb is the word that shimmers and the rest stands quiet beside it, as with every other words of the line.
    let line = words(true, doing_of(&[user()]).as_deref(), 2).expect("the agent is at work");
    assert_eq!((line.verb.as_str(), line.rest.as_str(), line.time), ("Planning", "next moves", None));
}

#[test]
fn a_call_that_ended_with_no_other_row_after_it_has_the_agent_planning_its_next_moves() {
    // However the call ended: its result is the last row and no call goes on.
    for state in [ToolState::Done, ToolState::Failed, ToolState::Stopped] {
        let items = vec![user(), tool("read", "Read a.rs", state)];
        assert_eq!(doing_of(&items).as_deref(), Some("Planning next moves"), "{state:?}");
    }
    let two = vec![user(), tool("read", "Read a.rs", ToolState::Done), tool("execute", "cargo test", ToolState::Done)];
    assert_eq!(doing_of(&two).as_deref(), Some("Planning next moves"), "the last of several results is the one that counts");
    // The same after text that the agent said before the call: the call's result is the last row.
    let after_text = vec![user(), Item::Said("Let me look.".into()), tool("read", "Read a.rs", ToolState::Done)];
    assert_eq!(doing_of(&after_text).as_deref(), Some("Planning next moves"));
}

#[test]
fn the_agents_own_text_as_the_last_row_has_no_word_and_the_turn_is_writing() {
    // MENDED to the new fact (b2493, his A987a «Writing нет»): this said `Writing` for each of these turns. The line says no word while the answer streams (Cursor draws no
    // status then: the text is the sign), so `doing_of` has none, and `writing` says that it is the text that tells the work.
    let text = vec![user(), Item::Said("Here is".into())];
    assert_eq!(doing_of(&text), None);
    assert!(writing(&text));
    // The text is the last row whatever came before it, a call that ended or a thought.
    let after_a_call = vec![user(), tool("read", "Read a.rs", ToolState::Done), Item::Said("It reads".into())];
    assert_eq!(doing_of(&after_a_call), None);
    assert!(writing(&after_a_call));
    let after_a_thought = vec![user(), Item::Thought("hm".into()), Item::Said("So".into())];
    assert_eq!(doing_of(&after_a_thought), None);
    assert!(writing(&after_a_thought));
    // Where something else is the last row, or a call goes on, the agent is not writing: those keep their own words.
    assert!(!writing(&[user()]), "a message just sent: the agent plans");
    assert!(!writing(&[user(), tool("read", "Read a.rs", ToolState::Done)]), "a call that ended: the agent plans");
    assert!(!writing(&[user(), Item::Thought("hm".into())]), "a thought is the last word: the agent thinks");
    assert!(!writing(&[user(), Item::Said("Let me look.".into()), tool("read", "Read a.rs", ToolState::Running)]), "a call that goes on says what it does");
    assert!(!writing(&[]));
}

#[test]
fn a_turn_that_is_none_of_these_is_working() {
    let note = Item::Note { text: "the folder changed".into(), bad: false };
    for (what, items) in [
        ("a plan that was told last", vec![user(), Item::Plan(Vec::new())]),
        ("a note that was told last", vec![user(), tool("read", "Read a.rs", ToolState::Done), note]),
    ] {
        assert_eq!(doing_of(&items), None, "{what}: the turn knows no more than that the agent is at work");
    }
    // And a line that is given no words says it: `Working` is what `words` makes of none.
    let line = words(true, None, 2).expect("the agent is at work");
    assert_eq!((line.verb.as_str(), line.rest.as_str()), ("Working", ""));
    // Calls and thoughts keep their own words, which are not these.
    assert_eq!(doing_of(&[user(), tool("read", "Read a.rs", ToolState::Running)]).as_deref(), Some("Reading a.rs"));
    assert_eq!(doing_of(&[user(), Item::Thought("hm".into())]).as_deref(), Some("Thinking"));
}

#[test]
fn a_message_that_waits_to_be_sent_is_no_part_of_the_turn_and_a_call_that_goes_on_is_never_planning() {
    let waiting = || Item::User { text: "and this too".into(), queued: true, files: Vec::new() };
    // What the person wrote while the agent works waits at the end of the list, where the log keeps it until the turn is over (`ChatLog::tail`): the last
    // thing of the turn is what came before it.
    // MENDED to the new fact (b2493): the text that came before the message that waits is still the last word, and it says no word (it said `Writing`).
    assert_eq!(doing_of(&[user(), Item::Said("here".into()), waiting()]), None);
    assert!(writing(&[user(), Item::Said("here".into()), waiting()]));
    assert_eq!(doing_of(&[user(), tool("read", "Read a.rs", ToolState::Done), waiting(), waiting()]).as_deref(), Some("Planning next moves"));
    assert_eq!(doing_of(&[user(), waiting()]).as_deref(), Some("Planning next moves"), "nothing has come since the message that began the turn");
    // A call that goes on is never planning, with a message that waits under it or not.
    let running = vec![user(), tool("execute", "cargo test", ToolState::Running), waiting()];
    assert_ne!(doing_of(&running).as_deref(), Some("Planning next moves"), "the call that goes on is what the agent does");
    assert!(!writing(&running), "and it is no writing either");
}

/// A Thread of an agent that is up and at work on a message, and what the engine told with `Working` last (none, or its own words).
fn at_work_told(told: Option<&str>) -> ChatLog {
    let mut log = ChatLog::default();
    log.apply(Event::Hello { who: "Claude Code".into(), cwd: "/w".into(), ready: true, session: None });
    log.apply(Event::User { text: "go".into(), queued: false, files: Vec::new() });
    log.apply(Event::Started);
    log.apply(Event::Working { doing: told.map(str::to_string), secs: 0 });
    log
}

#[test]
fn the_engines_own_words_for_a_stop_on_its_way_and_for_a_compaction_are_not_called_planning_or_writing() {
    // The facts of a Thread say what the items say, and for a turn whose message has just been sent that is the new words.
    assert_eq!(facts_of_log(&at_work_told(None), false, None).expect("the line may stand").doing.as_deref(), Some("Planning next moves"));
    // What the engine told of the call that began (its title) is no word of the turn's own: it stays with the pill, and the line says what the items say.
    assert_eq!(facts_of_log(&at_work_told(Some("Read a.rs")), false, None).expect("the line may stand").doing.as_deref(), Some("Planning next moves"));
    // A stop that is on its way and a compaction of the context are the engine's own words, which the pill says: the line does not call them planning,
    // and says `Working` as it did.
    for told in [crate::chat::CANCELLING, "Compacting context\u{2026}"] {
        let facts = facts_of_log(&at_work_told(Some(told)), false, None).expect("the line may stand");
        assert_eq!(facts.doing, None, "{told}");
    }
    // A thought that is the last word is `Thinking` all the same: only the two new states give way to the engine's own words.
    let mut thinking = at_work_told(Some(crate::chat::CANCELLING));
    thinking.apply(Event::Thought { text: "hm".into() });
    assert_eq!(facts_of_log(&thinking, false, None).expect("the line may stand").doing.as_deref(), Some("Thinking"));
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
fn a_call_that_lasts_gives_the_line_its_words_after_the_words_that_stand_have_stood_for_twelve_hundred_milliseconds() {
    // MENDED to the new fact (b2491, his A987a, Cursor's `minHoldMs`): the hold is 1200 ms from the frame in which the words that stand came in (the line came at 300 ms, so the
    // call's words take their place at 1500 ms); it was 300 ms, counted from the frame that first saw the call's words. The point of the test stands: the new words wait.
    assert_eq!(HOLD, Duration::from_millis(1200), "Cursor's minHoldMs");
    let (mut live, t0) = (Live::default(), Instant::now());
    let quiet = facts(None, 0);
    let reading = facts(Some("Reading src/a.rs"), 0);
    live.lay(Some(&quiet), t0, true);
    live.lay(Some(&quiet), at(t0, 300), true);
    let held = live.lay(Some(&reading), at(t0, 400), true);
    assert_eq!(held.line.unwrap().line.verb, "Working", "the words are held for 1200 ms");
    assert!(held.frames, "and the frame that ends the hold is asked for");
    assert_eq!(live.lay(Some(&reading), at(t0, 700), true).line.unwrap().line.verb, "Working", "300 ms are no longer enough");
    assert_eq!(live.lay(Some(&reading), at(t0, 1499), true).line.unwrap().line.verb, "Working");
    let shown = live.lay(Some(&reading), at(t0, 1500), true).line.unwrap();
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
fn the_end_is_up_from_the_first_frame_of_the_turn_and_falls_once_when_it_goes() {
    // MENDED to the new fact: the end rose once when the line came, 300 ms in, and fell once when it went; the room is there in the turn's first frame now (the end moves in that frame for the
    // message that began the turn anyway), so it only falls, once, when the turn ends: one move in all, and no wobble.
    let (mut live, t0) = (Live::default(), Instant::now());
    let said = facts(None, 0);
    let mut rooms = Vec::new();
    for ms in (0..3000).step_by(10) {
        let now = at(t0, ms);
        rooms.push(live.lay(if ms < 1500 { Some(&said) } else { None }, now, true).room);
    }
    assert_eq!(rooms[0], ROOM, "the room is there in the first frame, before the line has come: {rooms:?}");
    let first_fall = rooms.iter().position(|room| *room < ROOM).expect("it falls when the turn ends");
    assert!(rooms[..first_fall].iter().all(|room| *room == ROOM), "no move until the turn ends: {rooms:?}");
    assert!(rooms[first_fall - 1..].windows(2).all(|pair| pair[1] <= pair[0]), "it falls once and does not come back, no wobble between: {rooms:?}");
    assert!(rooms.iter().all(|room| (0.0..=ROOM).contains(room)), "never more than the box and never less than none: {rooms:?}");
    assert_eq!(rooms.last().copied(), Some(0.0), "and it is gone");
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
    Facts { news, ..facts(doing, secs) }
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
fn the_quiet_words_count_the_silence_from_a_minute_on() {
    assert_eq!(QUIET_FROM, 60);
    assert_eq!(quiet_words(59), None, "under a minute is no silence worth a sentence");
    for secs in [60, 65, 125, 600] {
        let said = quiet_words(secs).expect("a minute of silence is said");
        assert!(said.contains(&crate::elapsed::took_secs(secs)), "the time is said as the time of a turn is said everywhere: {said}");
    }
}

#[test]
fn a_line_says_nothing_of_a_silence_until_a_minute_has_gone() {
    let (mut live, t0) = (Live::default(), Instant::now());
    up_at(&mut live, t0, &heard(None, 0, 3));
    for ms in [301, 30_000, 59_999] {
        assert_eq!(quiet_of(&mut live, &heard(None, ms / 1000, 3), at(t0, ms)), None, "{ms} ms");
    }
    assert_eq!(quiet_of(&mut live, &heard(None, 60, 3), at(t0, 60_000)), quiet_words(60));
}

#[test]
fn the_silence_counts_as_the_time_does_and_is_never_held() {
    let (mut live, t0) = (Live::default(), Instant::now());
    up_at(&mut live, t0, &heard(None, 0, 3));
    let mut said = Vec::new();
    for secs in 60..=64 {
        let shown = live.lay(Some(&heard(None, secs, 3)), at(t0, secs * 1000), true).line.unwrap().line;
        // Mended to the new fact: a turn that has told nothing since it began has one number for its time and its silence, and the line says it once, in the silence (it said `1m` and `no word for 1m`).
        assert_eq!(shown.time, None, "{secs} s: the time of the turn is the silence, said once: {shown:?}");
        said.push(shown.quiet.clone().unwrap());
    }
    assert_eq!(said[0], quiet_words(60).unwrap());
    assert_eq!(said[4], quiet_words(64).unwrap(), "each second says its own number, in the frame it is told in");
    assert!(said.windows(2).all(|pair| pair[0] != pair[1]), "{said:?}");
}

#[test]
fn a_time_is_left_out_only_where_the_silence_says_the_same_number() {
    assert!(says_the_same_time(70, Some(70)));
    assert!(says_the_same_time(71, Some(70)), "the frame that first saw the silence comes up to a second after the turn began");
    assert!(!says_the_same_time(100, Some(70)), "a turn that told something first has two numbers");
    assert!(!says_the_same_time(70, None), "no silence is said, so nothing is said twice");
}

#[test]
fn a_turn_that_told_something_before_it_went_silent_says_its_time_and_its_silence_as_the_two_numbers_they_are() {
    let (mut live, t0) = (Live::default(), Instant::now());
    up_at(&mut live, t0, &heard(None, 30, 3));
    let shown = live.lay(Some(&heard(None, 100, 3)), at(t0, 70_000), true).line.unwrap().line;
    assert_eq!(shown.time.as_deref(), Some("1m 40s"), "{shown:?}");
    assert_eq!(shown.quiet, quiet_words(70), "{shown:?}");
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
    assert_eq!(quiet_of(&mut live, &heard(None, 70, 7), at(t0, 70_000)), quiet_words(70));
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
fn the_silence_of_a_turn_that_plans_or_writes_is_said_as_it_is_for_one_that_works() {
    // fix450: the line says `Planning next moves` where it said `Working`, and the notice of a silent agent is for it too: it is for every line that says no more than that the
    // agent is at work, and for no line that says what a call or a thought is at.
    {
        let words = "Planning next moves";
        let (mut live, t0) = (Live::default(), Instant::now());
        up_at(&mut live, t0, &heard(Some(words), 0, 3));
        assert_eq!(quiet_of(&mut live, &heard(Some(words), 59, 3), at(t0, 59_000)), None, "{words}: not before a minute");
        assert_eq!(quiet_of(&mut live, &heard(Some(words), 60, 3), at(t0, 60_000)), quiet_words(60), "{words}");
        assert_eq!(quiet_of(&mut live, &heard(Some(words), 61, 4), at(t0, 61_000)), None, "{words}: anything told takes the notice away in that frame");
    }
    // MENDED to the new fact (b2493): the agent's own text was `Writing` here and the notice was said over it as for the others; the line is silent under the text now (`Facts::writes`)
    // and keeps its room, and the notice of a silent minute is the one thing it may still say there: it comes in its own frame at a minute and goes in the frame that anything is told.
    let (mut live, t0) = (Live::default(), Instant::now());
    let writes = |secs, news| Facts { writes: true, ..heard(None, secs, news) };
    live.lay(Some(&writes(0, 3)), t0, true);
    let laid = live.lay(Some(&writes(0, 3)), at(t0, 300), true);
    assert!(laid.line.is_none() && laid.quiet, "the text says the work: no line: {laid:?}");
    let kept = live.lay(Some(&writes(1, 3)), at(t0, 2000), true);
    assert!(kept.line.is_none() && kept.quiet && kept.room == ROOM, "and the room that the line would have is kept, so that nothing moves when it speaks: {kept:?}");
    assert!(live.lay(Some(&writes(59, 3)), at(t0, 59_000), true).line.is_none(), "not before a minute");
    let notice = live.lay(Some(&writes(60, 3)), at(t0, 60_000), true).line.expect("a silence that a text cannot say is said by the line");
    assert_eq!(notice.line.quiet, quiet_words(60));
    assert!(live.lay(Some(&writes(61, 4)), at(t0, 61_000), true).line.is_none(), "anything told takes the notice away in that frame, and the text says the work again");
    // The verb `Writing` is the word of a call that writes a file, which is a call's own words and no silence.
    let (mut live, t0) = (Live::default(), Instant::now());
    up_at(&mut live, t0, &heard(Some("Writing src/a.rs"), 0, 3));
    assert_eq!(quiet_of(&mut live, &heard(Some("Writing src/a.rs"), 100, 3), at(t0, 100_000)), None, "a call that goes on says what it does: that is not silence");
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
    live.lay(Some(&stepped(2)), t0, false);
    live.lay(Some(&stepped(2)), at(t0, 300), false);
    // Mended to the new fact: the agent told something ten seconds in, so the time of the turn and the silence are two numbers (a silence from the turn's first second is one, said once).
    live.lay(Some(&stepped(3)), at(t0, 10_000), false);
    let shown = live.lay(Some(&stepped(3)), at(t0, 70_000), false).line.unwrap().line;
    assert_eq!(shown.time.as_deref(), Some("1m 10s"), "the real clock of the turn is not moved by a script: the stepped one is read");
    assert_eq!(shown.quiet, quiet_words(60));
    let unstepped = live.lay(Some(&heard(None, 0, 3)), at(t0, 70_001), false).line.unwrap().line;
    assert_eq!(unstepped.time, None, "a clock that is not stepped says what the turn told, and the quiet words are counted on the frames");
}
