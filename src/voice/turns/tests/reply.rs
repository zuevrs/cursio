//! What is read of an agent's turn: only the last visible reply, for each of omp, Codex and Claude Code, as the Thread is told it. The events are the
//! ones each adapter tells in the order it tells them (`fixtures`).

use super::fixtures::*;
use super::super::*;
use crate::chat::{Event, How as Ended, Step, StepStatus};

const ASKED: &str = "fix the parser";
const REPLY: &str = "The fix is in the parser. Nothing else changed.";

fn turn() -> TurnId {
    TurnId::new(Call(1), 1)
}

fn tap() -> ReplyTap {
    let mut tap = ReplyTap::new();
    tap.arm(turn(), ASKED);
    tap
}

fn run(tap: &mut ReplyTap, events: &[Event]) -> Vec<Seen> {
    events.iter().flat_map(|event| tap.observe(event)).collect()
}

fn said(text: &str, fresh: bool) -> Event {
    Event::Said { text: text.into(), fresh }
}

fn user(text: &str, queued: bool) -> Event {
    Event::User { text: text.into(), queued, files: Vec::new() }
}

#[test]
fn each_agent_has_its_last_visible_reply_read_and_nothing_else() {
    for agent in AGENTS {
        let mut tap = tap();
        let seen = run(&mut tap, &turn_of(agent, ASKED, REPLY));
        assert_eq!(
            seen,
            vec![Seen::Took { turn: turn(), queued: false }, Seen::Replied { turn: turn(), text: REPLY.into() }],
            "{agent:?}"
        );
        assert!(!tap.armed(), "{agent:?}: what is told after the turn is nobody's reply");
    }
}

#[test]
fn what_the_agent_says_on_the_way_is_not_part_of_the_reply() {
    // Each of these is told by one of the adapters before the reply; none is read.
    for agent in AGENTS {
        let mut tap = tap();
        let seen = run(&mut tap, &turn_of(agent, ASKED, REPLY));
        let Some(Seen::Replied { text, .. }) = seen.last() else { panic!("{agent:?}: {seen:?}") };
        for way in ["I will look at the project first", "The tests need a build", "Checking the diff", "Looking at it", "3 tools mounted", "wants the tests run"] {
            assert!(!text.contains(way), "{agent:?} read {way:?}");
        }
    }
}

#[test]
fn a_message_that_an_adapter_tells_twice_is_read_once() {
    let mut tap = tap();
    let seen = run(
        &mut tap,
        &[user(ASKED, false), Event::Started, said("The finding is in the parser.", true), said("The finding is in the parser.", true), done(Ended::Fine)],
    );
    assert_eq!(seen[1], Seen::Replied { turn: turn(), text: "The finding is in the parser.".into() });
}

#[test]
fn a_streamed_message_that_is_told_whole_at_its_end_is_read_once() {
    let mut tap = tap();
    let seen = run(
        &mut tap,
        &[user(ASKED, false), Event::Started, said("The fix is ", true), said("in the parser.", false), said("The fix is in the parser.", true), done(Ended::Fine)],
    );
    assert_eq!(seen[1], Seen::Replied { turn: turn(), text: "The fix is in the parser.".into() });
}

// Mended to the new fact; it was `a_thought_a_tool_and_a_plan_clear_what_came_before_and_are_never_read`. A plan no longer clears the words before it by itself (see
// `what_is_told_beside_the_last_words_does_not_take_them_away`), so the name says what is still so: none of them is read, and the words after them are the reply. Its events and result stand.
#[test]
fn the_words_after_a_thought_a_tool_and_a_plan_are_the_reply_and_none_of_them_is_read() {
    let mut tap = tap();
    let mut events = vec![user(ASKED, false), Event::Started, said("Before the tool.", true)];
    events.extend(tool("cargo"));
    events.push(Event::Thought { text: "Hidden thought.".into() });
    events.push(Event::Plan { steps: Vec::new() });
    events.push(said("After.", true));
    events.push(Event::Note { text: "A log line of the adapter.".into(), bad: false });
    events.push(done(Ended::Fine));
    let seen = run(&mut tap, &events);
    assert_eq!(seen[1], Seen::Replied { turn: turn(), text: "After.".into() });
}

#[test]
fn what_is_told_beside_the_last_words_does_not_take_them_away() {
    // The engine tells the plan that it held back while the turn was at work only when the turn ends, after the agent's last words, and the adapters tell the card of a helper and the
    // update of the agent's own list in the same place. None of them is something that the agent did after it spoke: the reply was dropped, and the call went quiet.
    for agent in AGENTS {
        for (what, rows) in beside_the_words() {
            let mut tap = tap();
            let seen = run(&mut tap, &with_rows_before_the_end(turn_of(agent, ASKED, REPLY), &rows));
            assert_eq!(
                seen,
                vec![Seen::Took { turn: turn(), queued: false }, Seen::Replied { turn: turn(), text: REPLY.into() }],
                "{agent:?}, {what}"
            );
            assert!(!tap.armed(), "{agent:?}, {what}");
        }
    }
}

#[test]
fn words_after_a_row_beside_them_are_the_reply_and_the_words_before_it_are_not() {
    for (what, rows) in beside_the_words() {
        for fresh in [true, false] {
            let mut events = vec![user(ASKED, false), Event::Started, said("Before it.", true)];
            events.extend(rows.iter().cloned());
            events.push(said("After it.", fresh));
            events.push(done(Ended::Fine));
            let seen = run(&mut tap(), &events);
            assert_eq!(seen[1], Seen::Replied { turn: turn(), text: "After it.".into() }, "{what}, fresh {fresh}");
            // And a row after those words sets them aside in their turn: they are what is read, and the first words are not.
            events.pop();
            events.extend(rows.iter().cloned());
            events.push(done(Ended::Fine));
            let seen = run(&mut tap(), &events);
            assert_eq!(seen[1], Seen::Replied { turn: turn(), text: "After it.".into() }, "{what}, fresh {fresh}, and a row after them");
        }
    }
}

#[test]
fn a_message_with_no_words_in_it_after_the_answer_leaves_the_answer_to_be_read() {
    // A message of white space is nothing to the Thread (the hand-off and the slash commands look past it to the last message that has words): the call does the same.
    for blank in ["\n", "  ", "\n\n \n"] {
        let mut events = vec![user(ASKED, false), Event::Started, said(REPLY, true), said(blank, true), done(Ended::Fine)];
        let seen = run(&mut tap(), &events);
        assert_eq!(seen[1], Seen::Replied { turn: turn(), text: REPLY.into() }, "{blank:?}");
        // With a row beside the words between them, the same.
        events.insert(3, Event::Plan { steps: vec![Step { what: "Fix the parser".into(), status: StepStatus::Done }] });
        let seen = run(&mut tap(), &events);
        assert_eq!(seen[1], Seen::Replied { turn: turn(), text: REPLY.into() }, "{blank:?}, and a plan between");
        // Words that come after the blank message are the reply, whether or not they are marked as a new one.
        for fresh in [true, false] {
            let events = [user(ASKED, false), Event::Started, said(REPLY, true), said(blank, true), said("Then more.", fresh), done(Ended::Fine)];
            let seen = run(&mut tap(), &events);
            assert_eq!(seen[1], Seen::Replied { turn: turn(), text: "Then more.".into() }, "{blank:?}, then words, fresh {fresh}");
        }
        // And a tool after it takes the answer away, as it does where no blank message came.
        let mut events = vec![user(ASKED, false), Event::Started, said(REPLY, true), said(blank, true)];
        events.extend(tool("cargo"));
        events.push(done(Ended::Fine));
        let seen = run(&mut tap(), &events);
        assert_eq!(seen.last(), Some(&Seen::Ended { turn: turn(), how: How::Empty }), "{blank:?}, and a tool after it");
    }
}

#[test]
fn what_the_agent_does_itself_after_its_words_still_takes_them_away() {
    // The agent's own tool, a question and a try again are steps of the turn: what it said before one of them was not the end of it, whether or not a plan was told in between.
    let own: Vec<(&str, Vec<Event>)> =
        vec![("a tool", tool("cargo").to_vec()), ("a question", vec![ask(1), answered(1)]), ("a try again", vec![Event::Retrying { attempt: 1, of: 3, left: Some(2) }])];
    let plan = Event::Plan { steps: vec![Step { what: "Fix the parser".into(), status: StepStatus::Doing }] };
    for (what, rows) in own {
        for plan_between in [false, true] {
            let mut tap = tap();
            let mut events = vec![user(ASKED, false), Event::Started, said("I will check it.", true)];
            if plan_between {
                events.push(plan.clone());
            }
            events.extend(rows.iter().cloned());
            events.push(done(Ended::Fine));
            let seen = run(&mut tap, &events);
            assert_eq!(seen.last(), Some(&Seen::Ended { turn: turn(), how: How::Empty }), "{what}, a plan between: {plan_between}");
            assert!(!seen.iter().any(|seen| matches!(seen, Seen::Replied { .. })), "{what}, a plan between: {plan_between}: {seen:?}");
        }
    }
}

#[test]
fn a_plan_with_no_words_before_it_or_after_it_leaves_nothing_to_read() {
    let mut tap = tap();
    let plan = Event::Plan { steps: vec![Step { what: "Fix the parser".into(), status: StepStatus::Done }] };
    let seen = run(&mut tap, &[user(ASKED, false), Event::Started, plan, said("   ", true), done(Ended::Fine)]);
    assert_eq!(seen.last(), Some(&Seen::Ended { turn: turn(), how: How::Empty }), "{seen:?}");
}

#[test]
fn a_turn_that_is_stopped_after_its_words_and_a_plan_has_no_reply() {
    for (ended, how) in [(Ended::Stopped, How::Stopped), (Ended::Failed, How::Failed)] {
        for (what, rows) in beside_the_words() {
            let mut tap = tap();
            let mut events = vec![user(ASKED, false), Event::Started, said("Nearly all of it.", true)];
            events.extend(rows);
            events.push(done(ended));
            let seen = run(&mut tap, &events);
            assert_eq!(seen.last(), Some(&Seen::Ended { turn: turn(), how }), "{how:?}, {what}");
            assert!(!seen.iter().any(|seen| matches!(seen, Seen::Replied { .. })), "{how:?}, {what}");
        }
    }
}

#[test]
fn words_with_no_message_of_ours_before_them_are_no_reply() {
    // A turn that the agent begins itself, and a history that is told again from the beginning.
    let mut tap = ReplyTap::new();
    let seen = run(&mut tap, &[Event::Started, said("I noticed a file change.", true), done(Ended::Fine)]);
    assert!(seen.is_empty(), "{seen:?}");
    let seen = run(&mut tap, &turn_of(Agent::Claude, "an old question", "An old answer."));
    assert!(seen.is_empty(), "{seen:?}");
}

#[test]
fn a_replay_of_the_history_after_a_message_is_never_taken_for_its_turn() {
    for told_again in [
        Event::Reset,
        Event::Hello { who: "agent".into(), cwd: String::new(), ready: true, session: None },
        Event::Resumed { loaded: true, told: 12 },
        Event::Truncated { keep: 3 },
        Event::Loading { total: 40 },
    ] {
        let mut tap = tap();
        let seen = run(&mut tap, &[told_again.clone()]);
        assert_eq!(seen, vec![Seen::Lost { turn: turn(), why: Lost::Told }], "{told_again:?}");
        // The old turns that follow, with the very same words, are history.
        let seen = run(&mut tap, &turn_of(Agent::Codex, ASKED, "The old reply."));
        assert!(seen.is_empty(), "{told_again:?}: {seen:?}");
    }
}

#[test]
fn the_agent_going_away_ends_the_wait() {
    let mut tap = tap();
    let mut events = vec![user(ASKED, false), Event::Started, said("Half of it.", true)];
    events.push(Event::Over);
    let seen = run(&mut tap, &events);
    assert_eq!(seen.last(), Some(&Seen::Lost { turn: turn(), why: Lost::Over }));
    assert!(!seen.iter().any(|seen| matches!(seen, Seen::Replied { .. })));
}

#[test]
fn a_turn_that_was_stopped_or_failed_has_no_reply() {
    for (ended, how) in [(Ended::Stopped, How::Stopped), (Ended::Failed, How::Failed)] {
        let mut tap = tap();
        let seen = run(&mut tap, &[user(ASKED, false), Event::Started, said("Part of an answer.", true), done(ended)]);
        assert_eq!(seen.last(), Some(&Seen::Ended { turn: turn(), how }), "{how:?}");
        assert!(!seen.iter().any(|seen| matches!(seen, Seen::Replied { .. })), "{how:?}");
    }
}

#[test]
fn a_turn_that_ends_well_and_says_nothing_has_nothing_to_read() {
    let mut tap = tap();
    let mut events = vec![user(ASKED, false), Event::Started];
    events.extend(tool("cargo"));
    events.push(done(Ended::Fine));
    let seen = run(&mut tap, &events);
    assert_eq!(seen.last(), Some(&Seen::Ended { turn: turn(), how: How::Empty }));
}

#[test]
fn a_message_that_waits_behind_a_turn_is_followed_when_it_begins() {
    let mut tap = tap();
    let events = [
        // The agent was at work on its own when the words went in.
        Event::Started,
        said("The agent's own words.", true),
        user(ASKED, true),
        said("More of the agent's own words.", true),
        done(Ended::Fine),
        // Ours is promoted: the Thread shows it as a turn at the start of the next.
        Event::Started,
        said("The reply to it.", true),
        done(Ended::Fine),
    ];
    let seen = run(&mut tap, &events);
    assert_eq!(
        seen,
        vec![Seen::Took { turn: turn(), queued: true }, Seen::Replied { turn: turn(), text: "The reply to it.".into() }],
        "what the other turn said is no reply to ours"
    );
}

#[test]
fn a_queued_message_that_is_taken_out_is_no_longer_waited_for() {
    let mut tap = tap();
    let seen = run(&mut tap, &[Event::Started, user(ASKED, true), Event::Unqueued { at: 0 }]);
    assert_eq!(seen.last(), Some(&Seen::Lost { turn: turn(), why: Lost::Unqueued }));
    assert!(!tap.armed());
}

#[test]
fn the_turn_of_someone_elses_message_before_ours_is_not_ours() {
    let mut tap = tap();
    let seen = run(
        &mut tap,
        &[
            user("an unrelated message typed by hand", false),
            Event::Started,
            said("Its reply.", true),
            done(Ended::Fine),
            user(ASKED, false),
            Event::Started,
            said("Our reply.", true),
            done(Ended::Fine),
        ],
    );
    assert_eq!(seen, vec![Seen::Took { turn: turn(), queued: false }, Seen::Replied { turn: turn(), text: "Our reply.".into() }]);
}

#[test]
fn another_message_that_begins_a_turn_in_the_middle_of_ours_ends_the_wait() {
    let mut tap = tap();
    let seen = run(&mut tap, &[user(ASKED, false), Event::Started, said("Begun.", true), user("a second message", false)]);
    assert_eq!(seen.last(), Some(&Seen::Lost { turn: turn(), why: Lost::Interleaved }));
}

#[test]
fn the_words_that_the_thread_echoes_may_have_a_note_before_them() {
    let mut tap = tap();
    let seen = run(&mut tap, &[user("Notes of the project.\n\nfix  the parser", false), Event::Started, said("Fixed.", true), done(Ended::Fine)]);
    assert_eq!(seen[1], Seen::Replied { turn: turn(), text: "Fixed.".into() });
}

#[test]
fn a_question_of_the_agent_is_told_as_one_and_is_never_part_of_the_reply() {
    let mut tap = tap();
    let events = [
        user(ASKED, false),
        Event::Started,
        said("I need to run the tests.", true),
        ask(1),
        ask(2),
        answered(1),
        answered(2),
        said("They passed.", true),
        done(Ended::Fine),
    ];
    let seen = run(&mut tap, &events);
    assert_eq!(
        seen,
        vec![
            Seen::Took { turn: turn(), queued: false },
            Seen::Asks { turn: turn(), open: true },
            Seen::Asks { turn: turn(), open: false },
            Seen::Replied { turn: turn(), text: "They passed.".into() },
        ],
        "the title of a question is not a reply, and a question waits until all of them are answered"
    );
}

#[test]
fn a_turn_that_ends_with_a_question_open_says_that_it_does_not() {
    let mut tap = tap();
    let seen = run(&mut tap, &[user(ASKED, false), Event::Started, ask(1), done(Ended::Stopped)]);
    assert_eq!(seen[1], Seen::Asks { turn: turn(), open: true });
    assert_eq!(seen[2], Seen::Asks { turn: turn(), open: false });
    assert_eq!(seen[3], Seen::Ended { turn: turn(), how: How::Stopped });
}

#[test]
fn arming_again_lets_go_of_the_wait_before() {
    let mut tap = tap();
    let second = TurnId::new(Call(1), 2);
    tap.arm(second, "another message");
    let seen = run(&mut tap, &[user("another message", false), Event::Started, said("Its reply.", true), done(Ended::Fine)]);
    assert_eq!(seen, vec![Seen::Took { turn: second, queued: false }, Seen::Replied { turn: second, text: "Its reply.".into() }]);
}

#[test]
fn nothing_is_told_once_the_wait_is_let_go() {
    let mut tap = tap();
    tap.disarm();
    assert!(run(&mut tap, &turn_of(Agent::Claude, ASKED, REPLY)).is_empty());
}

#[test]
fn the_start_of_a_turn_without_the_echo_of_our_words_is_no_start_of_ours() {
    // The Thread was asked to take the words and has not shown them: a turn that begins anyway belongs to someone else.
    let mut tap = tap();
    let seen = run(&mut tap, &[Event::Started, said("Not ours.", true), done(Ended::Fine)]);
    assert!(seen.is_empty(), "{seen:?}");
    assert!(tap.armed());
}
