//! A hands-free call in which the agent works a window that the person lent, for two orders in a row, and the second order is first lost to the recognizer: it showed the words for about six seconds
//! and, asked for its last words, said none after three and a half more, as a live call's did. What was shown is kept in sight as text and is sent by nothing (not the beats, not what the lost talk
//! tells late, not a stop that is the window's); the window is held back from nobody and keeps the lease that the person gave, with the authority it was given; the person says the order again and it
//! goes once, in the place of the words that were kept; the agent works the window a second time, once; and the person's spoken stop is the window's: it is taken back, nothing is sent to the agent
//! for it, and nothing is pressed after it. The engine is the real one with stand-ins for the microphone, the voice and the clock. Two of the tests have the controller of the window that is the rig's
//! (`attended::rig::ALONE`), and in the first of them the second press is of a button that only the person's own hand may allow; the third has the real station of window control over a stand-in for
//! the platform (`Isolated`), where the agent's calls go through the relay and what was asked of the platform is counted. Not run here: a real recognizer that restarts inside a talk, a real voice, a native window.

use super::gear::ScratchConfig;
use super::joinflow::messages_told;
use super::screen_words::{Installed, named};
use super::*;
use crate::screen::attended::{Authority, Grant};
use crate::screen::attended_ui as share;
use crate::testkit::screen::attended::{ALONE, Rig as Screen};
use crate::testkit::screen::attended_host::Isolated;
use crate::unpoisoned::Locked as _;
use crate::voice::turns::{KeptWhy, Mode};

/// What the recognizer tells of the first order as it goes: the time since the person began, and the words so far.
const ORDER_AS_HEARD: [(u64, &str); 2] = [(200, "run the"), (700, WORDS)];
/// The second order: eighty characters, as many as the words of the live call that came to nothing.
const SECOND: &str = "now press the delete button in the toolbar and then tell me what the window says";
/// What the recognizer tells of it when the person says it again.
const SECOND_AS_HEARD: [(u64, &str); 3] = [(200, "now press the delete"), (900, "now press the delete button in the toolbar"), (1700, SECOND)];
const SECOND_REPLY: &str = "Delete was pressed. The window is empty.";
/// What the person says to take the window back.
const STOP: &str = "stop";

/// The call begins hands-free, the first order goes once, the agent looks at the lent window and presses Save, its reply is said once, and the call listens again. The instant that it was left at.
fn first_order_worked(s: &Scene, cx: &mut TestAppContext, screen: &Screen, thread: &str, grant: &Grant) -> u64 {
    s.begin(cx, true);
    assert_eq!((s.snapshot(cx).mode, s.phase(cx), s.mic.borrow().opened.len()), (Mode::HandsFree, Phase::Listening, 1), "it listens at once, with a microphone of its own");
    let went = s.speaks_free(cx, 500, &ORDER_AS_HEARD, WORDS, 40_000);
    assert_eq!(spoken(), vec![WORDS.to_string()], "the first order went once");
    s.line_says(cx, Outcome::Heard);
    s.at(cx, went + 400);
    assert_eq!(s.phase(cx), Phase::Waiting, "the agent is at work");
    let seen = screen.look(thread, grant);
    assert_eq!(seen["ok"], true, "{seen}");
    let saved = screen.click(thread, grant, &seen["frame"], "Save");
    assert_eq!(saved["ok"], true, "the agent works the window that was lent: {saved}");
    s.a_turn(cx, AGENTS[1].1, WORDS, REPLY);
    s.at(cx, went + 700);
    assert_eq!(s.phase(cx), Phase::Speaking, "the reply is being said");
    assert_eq!(s.heard_aloud(), vec![REPLY.to_string()], "the reply of the agent, all of it, once");
    s.voice_ends(cx, went + 5000);
    s.beats_until(cx, went + 5100, went + 7000);
    assert_eq!((s.phase(cx), s.mic.borrow().opened.len()), (Phase::Listening, 2), "the microphone is open again for the person's turn");
    went + 7000
}

/// The recognizer shows the second order a word at a time for about six seconds, the person goes quiet, the call asks for its last words, and the recognizer takes three and a half seconds to say
/// none. The instant that it said none at.
fn second_order_lost(s: &Scene, cx: &mut TestAppContext, from: u64) -> u64 {
    let capture = s.mic.borrow().last();
    let words: Vec<&str> = SECOND.split(' ').collect();
    let mut at = from;
    for number in 0..words.len() {
        at = from + 400 * (number as u64 + 1);
        s.hears(&words[..=number].join(" "));
        s.at(cx, at);
    }
    while !s.mic.borrow().stopped.contains(&capture) {
        at += 100;
        assert!(at < from + 20_000, "the recognizer was asked for its last words");
        s.at(cx, at);
    }
    let asked = at;
    while at < asked + 3600 {
        at += 100;
        s.at(cx, at);
    }
    s.mic.borrow_mut().events.push(MicEvent::Heard(capture, Heard::Said(String::new())));
    at += 100;
    s.at(cx, at);
    at
}

#[gpui_kit::test]
fn a_second_order_lost_after_the_window_was_worked_is_said_again_and_worked_once_and_a_spoken_stop_takes_the_window_back(cx: &mut TestAppContext) {
    let _alone = ALONE.locked();
    let s = scene(cx, "Codex", true);
    let _config = ScratchConfig::held();
    let screen = Screen::new();
    let _installed = Installed::by(&screen);
    // Pressing Delete is a step that only the person's own hand may allow.
    screen.needs_approval_for(&["Delete"]);
    let thread = named(&s, cx, PANE);
    let grant = screen.grant_for(&thread, Authority::Do, 600_000);
    let lent = || screen.controller.lease_facts(&thread).map(|facts| (facts.id, facts.authority, facts.paused));
    let given = lent();
    assert_eq!(given.as_ref().map(|facts| facts.1), Some(Authority::Do), "the person lent the window for working");
    let questions = || screen.told().iter().filter(|event| matches!(event, crate::screen::attended::Event::Approval { .. })).count();

    // 1. The first order goes once, the agent presses Save, the reply is said once, and the call listens again.
    let listening = first_order_worked(&s, cx, &screen, &thread, &grant);
    assert_eq!(screen.fake.clicks(), ["Save"], "one press, for one order");

    // 2. The second order is lost: its words were shown and none were said in full. They are kept in sight as text that is not a phrase, nothing is sent or pressed for them, the window is held back from
    // nobody, and the lease is as it was given.
    let second = s.mic.borrow().last();
    let ended = second_order_lost(&s, cx, listening);
    let kept = s.snapshot(cx).kept.map(|kept| (kept.text, kept.why));
    assert_eq!(kept, Some((SECOND.to_string(), KeptWhy::Partial)), "what was shown is kept as text to write over, and none of it as a phrase that was said");
    assert_eq!(spoken(), vec![WORDS.to_string()], "nothing was sent for the second order: {:?}", spoken());
    assert_eq!(screen.fake.clicks(), ["Save"], "and nothing was pressed for it");
    assert_eq!(lent(), given, "the lease is the one that was given, with the authority it was given, and it is not held back");
    assert_eq!(screen.fake.pauses(), 0, "a talk that came to nothing holds the window back from nobody");
    s.beats_until(cx, ended + 100, ended + 400);
    assert_eq!((s.phase(cx), s.mic.borrow().opened.len()), (Phase::Listening, 3), "the call listens again, and the words stay in sight");
    // What the talk that was lost tells late is nobody's, however whole it is.
    s.mic.borrow_mut().events.push(MicEvent::Heard(second, Heard::Said(SECOND.to_string())));
    s.beats_until(cx, ended + 500, ended + 3000);
    assert_eq!(spoken(), vec![WORDS.to_string()], "a late callback of the lost talk sends nothing: {:?}", spoken());
    let kept = s.snapshot(cx).kept.map(|kept| (kept.text, kept.why));
    assert_eq!(kept, Some((SECOND.to_string(), KeptWhy::Partial)), "and the words that were kept are as they were");

    // 3. The person says the order again: it goes once, whole, in the place of the words that were kept, and saying it presses nothing by itself.
    let again = s.speaks_free(cx, ended + 3200, &SECOND_AS_HEARD, SECOND, ended + 40_000);
    assert_eq!(spoken(), vec![WORDS.to_string(), SECOND.to_string()], "the order that was said again went once, and the words that were lost went with nothing");
    assert!(s.snapshot(cx).kept.is_none(), "nothing of the lost words is kept beside a phrase that was said in full");
    assert_eq!(screen.fake.clicks(), ["Save"], "the words press nothing: the agent does");
    assert_eq!(lent(), given, "and the lease is still as it was given");

    // 4. The agent works the window for it: Delete is asked of the person however often the agent asks, once; the person's own hand allows it, and it is pressed once.
    s.line_says(cx, Outcome::Heard);
    s.at(cx, again + 400);
    assert_eq!(s.phase(cx), Phase::Waiting, "the agent is at work");
    let seen = screen.look(&thread, &grant);
    assert_eq!(seen["ok"], true, "{seen}");
    for _ in 0..2 {
        let asked = screen.click(&thread, &grant, &seen["frame"], "Delete");
        assert_eq!(asked["code"], "needs_approval", "{asked}");
    }
    assert_eq!(questions(), 1, "the person is asked once");
    assert_eq!(screen.fake.clicks(), ["Save"], "and nothing is pressed while they have not said yes");
    let question = screen.question().expect("the person is asked");
    screen.controller.approve(&thread, &question).expect("the person's own yes is taken");
    let done = screen.click(&thread, &grant, &seen["frame"], "Delete");
    assert_eq!(done["ok"], true, "{done}");
    assert_eq!(screen.fake.clicks(), ["Save", "Delete"], "each order was worked once");
    s.a_turn(cx, AGENTS[1].1, SECOND, SECOND_REPLY);
    s.at(cx, again + 700);
    assert_eq!(s.phase(cx), Phase::Speaking, "the second reply is being said");
    assert_eq!(s.heard_aloud(), vec![REPLY.to_string(), SECOND_REPLY.to_string()], "each reply once, in its turn");
    s.voice_ends(cx, again + 5000);
    s.beats_until(cx, again + 5100, again + 7000);
    assert_eq!((s.phase(cx), s.mic.borrow().opened.len()), (Phase::Listening, 4), "the microphone is open again for the person's turn");
    assert_eq!(lent(), given, "the lease is as it was given after both orders, and nothing the person said changed what it allows");

    // 5. The person says stop: it is the window's, and it is no message for the agent. The window is taken back, nothing is pressed after it, and the call listens as after any talk.
    let over = s.speaks_free(cx, again + 7500, &[(200, STOP)], STOP, again + 15_000);
    assert_eq!(spoken(), vec![WORDS.to_string(), SECOND.to_string()], "the stop was for the window and is no message for the agent: {:?}", spoken());
    assert_eq!(screen.controller.lease_of(&thread), None, "the window was taken back");
    let late = screen.look(&thread, &grant);
    assert_eq!(late["code"], "revoked", "what the agent held is nothing now: {late}");
    assert_eq!(screen.controller.lease_facts(&thread), None, "and nothing was lent in its place");
    s.beats_until(cx, over + 100, over + 3000);
    assert_eq!(s.phase(cx), Phase::Listening, "it listens again, as after any talk");
    assert_eq!(screen.fake.clicks(), ["Save", "Delete"], "nothing was pressed after the stop, and nothing twice");
    assert_eq!(questions(), 1, "the person was asked once in all, and gave one yes");
    let mine = Some(synthetic_session(&s.who, s.number * 10 + PANE));
    assert_eq!(messages_told(), vec![(mine.clone(), WORDS.to_string()), (mine, SECOND.to_string())], "two messages in all, to the Thread of the call, once each");
    assert_eq!((s.stops_told(), s.answers_told()), (0, 0), "the agent was never stopped or answered by the call");
}

#[gpui_kit::test]
fn a_stop_that_the_window_takes_leaves_the_words_of_a_lost_second_order_in_sight_and_sends_nothing(cx: &mut TestAppContext) {
    let _alone = ALONE.locked();
    let s = scene(cx, "Codex", true);
    let _config = ScratchConfig::held();
    let screen = Screen::new();
    let _installed = Installed::by(&screen);
    let thread = named(&s, cx, PANE);
    let grant = screen.grant_for(&thread, Authority::Do, 600_000);
    let listening = first_order_worked(&s, cx, &screen, &thread, &grant);
    let ended = second_order_lost(&s, cx, listening);
    s.beats_until(cx, ended + 100, ended + 400);
    let kept = s.snapshot(cx).kept.map(|kept| (kept.text, kept.why));
    assert_eq!(kept, Some((SECOND.to_string(), KeptWhy::Partial)), "what was shown is kept as text to write over");

    // The person takes the window back with a word that is the window's: it is no message, and what waits in sight is where it was.
    let over = s.speaks_free(cx, ended + 500, &[(200, STOP)], STOP, ended + 8000);
    assert_eq!(screen.controller.lease_of(&thread), None, "the window was taken back");
    assert_eq!(spoken(), vec![WORDS.to_string()], "the stop is no message for the agent, and the words that were lost are not sent with it: {:?}", spoken());
    let kept = s.snapshot(cx).kept.map(|kept| (kept.text, kept.why));
    assert_eq!(kept, Some((SECOND.to_string(), KeptWhy::Partial)), "the words that were lost are still in sight, and still only text");
    assert_eq!(s.phase(cx), Phase::Listening, "the call listens again, as after any talk");
    s.beats_until(cx, over + 100, over + 4000);
    assert_eq!(spoken().len(), 1, "nothing sends them later");
    assert_eq!(screen.fake.clicks(), ["Save"], "and nothing was pressed after the first order");

    // The order that is said again still goes once, as a message and not as a step of the window that is not lent any more.
    let again = s.speaks_free(cx, over + 4200, &SECOND_AS_HEARD, SECOND, over + 40_000);
    assert!(again < over + 40_000, "the order that was said again went");
    assert_eq!(spoken(), vec![WORDS.to_string(), SECOND.to_string()], "it went once, whole");
    assert!(s.snapshot(cx).kept.is_none(), "and nothing of the lost words is kept beside it");
    assert_eq!(screen.fake.clicks(), ["Save"], "the window that is not lent is pressed by nobody");
    assert_eq!((s.stops_told(), s.answers_told()), (0, 0), "the agent was never stopped or answered by the call");
}

#[gpui_kit::test]
fn over_the_station_a_second_order_lost_after_the_window_was_worked_is_worked_once_when_said_again_and_the_right_to_work_is_the_persons_alone(cx: &mut TestAppContext) {
    // The station holds the one controller of the process, so it is made before the window's lock is taken and is let go of last.
    let station = Isolated::new(PANE);
    let s = scene(cx, "Claude Code", true);
    let _config = ScratchConfig::held();
    let thread = named(&s, cx, PANE);
    station.up(&thread);
    station.go(&thread);
    // The right to work the window is the person's own press: the call never gives it and never asks for it.
    station.press(share::Intent::Access(share::Reach::Work));
    assert!(station.lists_the_tool(), "the client of the agent is offered the tool under the yes that the person gave");
    let lease = station.lease_of(&thread).expect("the window is lent");
    let armed = station.leases_armed_to_work();
    assert_eq!(armed.last(), Some(&lease), "the platform was armed to work the window for the yes that is lent");

    // 1. The first order goes at once, since the client has the tool; the agent looks and presses Save through the relay, and the reply is said.
    s.begin(cx, true);
    assert_eq!((s.snapshot(cx).mode, s.phase(cx)), (Mode::HandsFree, Phase::Listening), "the call listens from its first moment");
    let went = s.speaks_free(cx, 500, &ORDER_AS_HEARD, WORDS, 40_000);
    assert_eq!(spoken(), vec![WORDS.to_string()], "the first order went once");
    s.line_says(cx, Outcome::Heard);
    s.at(cx, went + 400);
    assert_eq!(s.phase(cx), Phase::Waiting, "the agent is at work");
    let (looked, was_error) = station.looks();
    assert!(!was_error, "{looked}");
    let (pressed, was_error) = station.presses_save(&looked);
    assert!(!was_error, "the agent works the window that the person lent: {pressed}");
    assert_eq!(station.acts_made().len(), 1, "one press, for one order");
    s.a_turn(cx, Agent::Claude, WORDS, REPLY);
    s.at(cx, went + 700);
    assert_eq!(s.phase(cx), Phase::Speaking, "the reply is being said");
    assert_eq!(s.heard_aloud(), vec![REPLY.to_string()], "the reply of the agent, all of it, once");
    s.voice_ends(cx, went + 5000);
    s.beats_until(cx, went + 5100, went + 7000);
    assert_eq!(s.phase(cx), Phase::Listening, "the microphone is open again for the person's turn");

    // 2. The second order is lost: kept in sight as text, nothing sent or pressed for it, and the yes of the window is as it was: the same lease, offered the tool, armed to work for the person's press alone.
    let second = s.mic.borrow().last();
    let ended = second_order_lost(&s, cx, went + 7000);
    let kept = s.snapshot(cx).kept.map(|kept| (kept.text, kept.why));
    assert_eq!(kept, Some((SECOND.to_string(), KeptWhy::Partial)), "what was shown is kept as text to write over, and none of it as a phrase that was said");
    assert_eq!(spoken(), vec![WORDS.to_string()], "nothing was sent for the second order: {:?}", spoken());
    assert_eq!(station.acts_made().len(), 1, "and nothing was pressed for it");
    assert_eq!(station.lease_of(&thread), Some(lease.clone()), "the window is lent under the yes that was given");
    assert!(station.offered(&thread), "and the client still has the tool under it");
    assert_eq!(station.leases_armed_to_work(), armed, "nothing the person said gave the right to work to any yes");
    s.beats_until(cx, ended + 100, ended + 400);
    assert_eq!(s.phase(cx), Phase::Listening, "the call listens again, and the words stay in sight");
    s.mic.borrow_mut().events.push(MicEvent::Heard(second, Heard::Said(SECOND.to_string())));
    s.beats_until(cx, ended + 500, ended + 3000);
    assert_eq!(spoken(), vec![WORDS.to_string()], "a late callback of the lost talk sends nothing: {:?}", spoken());

    // 3. The person says the order again: it goes once, at once, and the agent presses Save once for it.
    let again = s.speaks_free(cx, ended + 3200, &SECOND_AS_HEARD, SECOND, ended + 40_000);
    assert_eq!(spoken(), vec![WORDS.to_string(), SECOND.to_string()], "the order that was said again went once, whole");
    assert!(s.snapshot(cx).kept.is_none(), "nothing of the lost words is kept beside a phrase that was said in full");
    assert_eq!(station.acts_made().len(), 1, "saying it pressed nothing by itself");
    s.line_says(cx, Outcome::Heard);
    s.at(cx, again + 400);
    assert_eq!(s.phase(cx), Phase::Waiting, "the agent is at work");
    let (looked, was_error) = station.looks();
    assert!(!was_error, "{looked}");
    let (pressed, was_error) = station.presses_save(&looked);
    assert!(!was_error, "{pressed}");
    let acts = station.acts_made();
    assert_eq!(acts.len(), 2, "each order was worked once");
    assert!(acts.iter().all(|act| act["selector"]["ref"] == 2 && act["action"] == "press"), "both were the one press that the person lent the window for: {acts:?}");
    s.a_turn(cx, Agent::Claude, SECOND, SECOND_REPLY);
    s.at(cx, again + 700);
    assert_eq!(s.heard_aloud(), vec![REPLY.to_string(), SECOND_REPLY.to_string()], "each reply once, in its turn");
    s.voice_ends(cx, again + 5000);
    s.beats_until(cx, again + 5100, again + 7000);
    assert_eq!(s.phase(cx), Phase::Listening, "the microphone is open again for the person's turn");

    // 4. The person says stop: it is the window's and no message for the agent. The yes is taken back, the agent's next look is refused, and nothing was pressed after it or twice.
    let over = s.speaks_free(cx, again + 7500, &[(200, STOP)], STOP, again + 15_000);
    assert_eq!(spoken(), vec![WORDS.to_string(), SECOND.to_string()], "the stop was for the window and is no message for the agent: {:?}", spoken());
    station.polls();
    assert_eq!(station.lease_of(&thread), None, "the window was taken back");
    let (after, was_error) = station.looks();
    assert!(was_error, "what the agent held is nothing now: {after}");
    s.beats_until(cx, over + 100, over + 3000);
    assert_eq!(s.phase(cx), Phase::Listening, "it listens again, as after any talk");
    assert_eq!(station.acts_made().len(), 2, "nothing was pressed after the stop, and nothing twice");
    assert_eq!(station.leases_armed_to_work(), armed, "the right to work was given by the person's press and by nothing that was said");
    let mine = Some(synthetic_session(&s.who, s.number * 10 + PANE));
    assert_eq!(messages_told(), vec![(mine.clone(), WORDS.to_string()), (mine, SECOND.to_string())], "two messages in all, to the Thread of the call, once each");
    assert_eq!((s.stops_told(), s.answers_told()), (0, 0), "the agent was never stopped or answered by the call");
}
