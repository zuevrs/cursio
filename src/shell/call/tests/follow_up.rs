//! What a person says while the agent is still at work on the last message of the conversation, as the window runs it with each of the three agents' turns: it is kept for them and goes nowhere by
//! itself, and a press of the place they want (behind the turn, or into it where the session of the Thread says it takes a message in) hands them to the Thread once, without a second copy, without
//! stopping the task and without touching the reading of the first reply. Nothing is heard, said aloud or sent to an agent.

use super::*;
use crate::vendors::session_actions::{Action, Said};
use crate::voice::turns::{Kept, KeptWays, KeptWhy, Notice, Refusal};

const MORE: &str = "also check the logs";

/// What the session of each agent's Thread says about a message told while its turn is at work: they all let it wait behind the turn, and Codex and omp take it into the turn too. Claude Code does
/// where its answer says so, and in these Threads it has not answered.
fn places_of(agent: Agent) -> KeptWays {
    KeptWays { resend: false, queue: true, steer: agent != Agent::Claude }
}

/// The message of the conversation is at work in the agent, and the person said something more: it is kept, as it was said. Returns the end of the agent's turn, which is told when a test wants it.
fn kept_beside_a_turn(cx: &mut TestAppContext, who: &str, agent: Agent) -> (Scene, Event) {
    let s = scene(cx, who, true);
    s.begin(cx, false);
    s.talk(cx, 1000, 2500, WORDS);
    s.line_says(cx, Outcome::Heard);
    s.at(cx, 2700);
    let mut told = fixtures::turn_of(agent, WORDS, REPLY);
    let end = told.pop().expect("a turn ends");
    s.agent_says(cx, PANE, told);
    s.at(cx, 3000);
    assert_eq!(s.phase(cx), Phase::Waiting, "{who}: the agent is at work on the message");
    // The person goes on talking while it works: the microphone is open for it, and what comes of it is kept.
    // These manual recovery tests start with a phrase already retained by
    // the engine. A fresh recognition in the shell now takes the live route.
    s.key(cx, 4000, true);
    s.hears(MORE);
    s.at(cx, 4400);
    s.key(cx, 5500, false);
    s.said(MORE);
    s.set_time(5600);
    ask(cx, &s.o, |shell, _, cx| {
        let now = shell.call_clock();
        assert!(shell.talk.turns.as_mut().unwrap().tick(now).is_none());
        shell.call_refresh(now, cx);
    });
    assert_eq!(s.mic.borrow().opened.len(), 2, "{who}: the key was listened to");
    assert_eq!(spoken(), vec![WORDS.to_string()], "{who}: nothing of it went by itself");
    assert_eq!(s.snapshot(cx).kept, Some(Kept { text: MORE.into(), why: KeptWhy::NotSent(Refusal::Busy) }), "{who}");
    assert_eq!(s.snapshot(cx).kept_ways, places_of(agent), "{who}: what is offered is what the session says");
    assert_eq!(s.phase(cx), Phase::Waiting, "{who}: the first message is still what is waited for");
    (s, end)
}

fn kept_for_the_agent(cx: &mut TestAppContext, who: &str, agent: Agent) {
    let (s, end) = kept_beside_a_turn(cx, who, agent);
    // Said again, the words grow: both are the person's, in the order they were said, and still nothing goes.
    s.talk(cx, 7000, 8500, "and the lint");
    assert_eq!(s.snapshot(cx).kept.map(|kept| kept.text), Some(format!("{MORE} and the lint")), "{who}");
    s.at(cx, 30_000);
    assert_eq!(spoken(), vec![WORDS.to_string()], "{who}: time passing sends nothing");
    assert_eq!(s.stops_told(), 0, "{who}: nothing stopped the agent");
    // Its turn ends and its reply is read once; the words are still the person's to place or let go.
    s.agent_says(cx, PANE, vec![end]);
    s.at(cx, 31_000);
    assert_eq!(s.voice.borrow().said.len(), 1, "{who}");
    assert_eq!(s.voice.borrow().said[0].1, REPLY, "{who}");
    assert!(s.snapshot(cx).kept.is_some(), "{who}");
    assert_eq!(spoken(), vec![WORDS.to_string()], "{who}");
}

#[gpui_kit::test]
fn words_said_while_claude_code_works_are_kept_and_go_nowhere_by_themselves(cx: &mut TestAppContext) {
    kept_for_the_agent(cx, AGENTS[0].0, AGENTS[0].1);
}

#[gpui_kit::test]
fn words_said_while_codex_works_are_kept_and_go_nowhere_by_themselves(cx: &mut TestAppContext) {
    kept_for_the_agent(cx, AGENTS[1].0, AGENTS[1].1);
}

#[gpui_kit::test]
fn words_said_while_omp_works_are_kept_and_go_nowhere_by_themselves(cx: &mut TestAppContext) {
    kept_for_the_agent(cx, AGENTS[2].0, AGENTS[2].1);
}

/// The person presses for the place: the Thread is told, once, and the reply to the first message is still read, once.
fn queued_behind_the_turn(cx: &mut TestAppContext, who: &str, agent: Agent) {
    let (s, end) = kept_beside_a_turn(cx, who, agent);
    s.press(cx, 6000, CallPanelEvent::Queue);
    assert_eq!(spoken(), vec![WORDS.to_string(), MORE.to_string()], "{who}: the words went to the Thread, once");
    assert!(s.snapshot(cx).kept.is_none(), "{who}: they are no longer kept");
    // Pressed again, from any of the ways, nothing more goes.
    for event in [CallPanelEvent::Queue, CallPanelEvent::Steer, CallPanelEvent::Resend] {
        s.press(cx, 6010, event);
    }
    assert_eq!(spoken().len(), 2, "{who}: no second copy");
    let told = ChatView::said_so();
    assert!(
        matches!(told.as_slice(), [Input::Say { text: first, .. }, Input::Say { text: more, files }] if first == &voice_message(WORDS) && more == &voice_message(MORE) && files.is_empty()),
        "{who}: two messages, in order, and no steer, no stop: {told:?}"
    );
    // The Thread took them in: they wait behind the turn, as a typed message does.
    s.line_says(cx, Outcome::Heard);
    s.at(cx, 6200);
    assert_eq!(s.phase(cx), Phase::Waiting, "{who}: the first message is still waited for");
    s.agent_says(cx, PANE, vec![Event::User { text: MORE.into(), queued: true, files: Vec::new() }, end]);
    s.at(cx, 7000);
    assert_eq!(s.voice.borrow().said.len(), 1, "{who}: the reply of the first message is said once");
    assert_eq!(s.voice.borrow().said[0].1, REPLY, "{who}");
    assert_eq!(s.stops_told(), 0, "{who}");
    assert!(s.snapshot(cx).kept.is_none(), "{who}: the hand-over was taken, so there is no doubt kept");
}

#[gpui_kit::test]
fn a_press_of_queue_puts_the_kept_words_behind_the_turn_of_claude_code_once(cx: &mut TestAppContext) {
    queued_behind_the_turn(cx, AGENTS[0].0, AGENTS[0].1);
}

#[gpui_kit::test]
fn a_press_of_queue_puts_the_kept_words_behind_the_turn_of_codex_once(cx: &mut TestAppContext) {
    queued_behind_the_turn(cx, AGENTS[1].0, AGENTS[1].1);
}

#[gpui_kit::test]
fn a_press_of_queue_puts_the_kept_words_behind_the_turn_of_omp_once(cx: &mut TestAppContext) {
    queued_behind_the_turn(cx, AGENTS[2].0, AGENTS[2].1);
}

/// A press of Steer: into the turn where the agent takes a message there, and not offered, and not obeyed, where it does not.
fn steered_into_the_turn(cx: &mut TestAppContext, who: &str, agent: Agent) {
    let (s, end) = kept_beside_a_turn(cx, who, agent);
    s.press(cx, 6000, CallPanelEvent::Steer);
    if agent == Agent::Claude {
        assert_eq!(spoken(), vec![WORDS.to_string()], "{who}: no session that did not say it steers is steered, and the words are not queued in its place");
        assert!(s.snapshot(cx).kept.is_some(), "{who}: they are still kept");
        return;
    }
    assert_eq!(spoken(), vec![WORDS.to_string(), MORE.to_string()], "{who}");
    let told = ChatView::said_so();
    assert!(
        matches!(told.as_slice(), [Input::Say { .. }, Input::Say { text, .. }, Input::SendNow { at: 0, text: steered }] if text == &voice_message(MORE) && steered == &voice_message(MORE)),
        "{who}: told as a message that waits, and taken into the turn at its place: {told:?}"
    );
    s.press(cx, 6010, CallPanelEvent::Steer);
    s.press(cx, 6020, CallPanelEvent::Queue);
    assert_eq!(spoken().len(), 2, "{who}: pressed again, it is still one message");
    assert_eq!(ChatView::said_so().len(), 3, "{who}");
    s.line_says(cx, Outcome::Heard);
    s.at(cx, 6200);
    // The agent takes it in and ends the one turn that answers both: its reply is read once.
    s.agent_says(cx, PANE, vec![Event::User { text: MORE.into(), queued: true, files: Vec::new() }, Event::Started, end]);
    s.at(cx, 7000);
    assert_eq!(s.voice.borrow().said.len(), 1, "{who}");
    assert_eq!(s.voice.borrow().said[0].1, REPLY, "{who}");
    assert_eq!(s.stops_told(), 0, "{who}: steering is not a stop");
}

#[gpui_kit::test]
fn a_press_of_steer_is_not_offered_to_claude_code_and_does_nothing(cx: &mut TestAppContext) {
    steered_into_the_turn(cx, AGENTS[0].0, AGENTS[0].1);
}

#[gpui_kit::test]
fn a_press_of_steer_takes_the_kept_words_into_the_turn_of_codex(cx: &mut TestAppContext) {
    steered_into_the_turn(cx, AGENTS[1].0, AGENTS[1].1);
}

#[gpui_kit::test]
fn a_press_of_steer_takes_the_kept_words_into_the_turn_of_omp(cx: &mut TestAppContext) {
    steered_into_the_turn(cx, AGENTS[2].0, AGENTS[2].1);
}

#[gpui_kit::test]
fn a_hand_over_that_the_thread_never_answers_is_a_doubt_that_only_the_person_settles(cx: &mut TestAppContext) {
    let (s, end) = kept_beside_a_turn(cx, "Codex", Agent::Codex);
    s.press(cx, 6000, CallPanelEvent::Steer);
    assert_eq!(spoken().len(), 2);
    // The line never says whether it took them.
    s.at(cx, 20_000);
    let shown = s.snapshot(cx);
    assert_eq!(shown.kept.as_ref().map(|kept| (kept.text.as_str(), kept.why.clone())), Some((MORE, KeptWhy::Uncertain)), "it may or may not have gone");
    assert_eq!(shown.notice, Some(Notice::Uncertain));
    assert_eq!(shown.phase, Phase::Waiting, "the first message goes on being waited for");
    assert_eq!(shown.kept_ways, KeptWays::default(), "while the turn is at work nothing is offered to settle it but letting it go");
    for (ms, event) in [(21_000, CallPanelEvent::Steer), (21_100, CallPanelEvent::Queue), (21_200, CallPanelEvent::Resend)] {
        s.press(cx, ms, event);
    }
    s.at(cx, 40_000);
    assert_eq!(spoken().len(), 2, "no press and no time sent it again");
    // The agent's turn ends, its reply is read, and the doubt is offered back to the person to settle by looking at the Thread: it is sent again only by their press.
    s.agent_says(cx, PANE, vec![end]);
    s.at(cx, 41_000);
    s.voice_ends(cx, 42_000);
    assert_eq!(s.phase(cx), Phase::Idle);
    assert_eq!(s.snapshot(cx).kept_ways, KeptWays { resend: true, ..Default::default() });
    s.at(cx, 60_000);
    assert_eq!(spoken().len(), 2, "still nothing by itself");
    s.press(cx, 61_000, CallPanelEvent::Resend);
    assert_eq!(spoken().len(), 3, "their press sends it, once");
}

/// The person presses a way of the strip that is drawn in the Thread of `pane`, as the strip does it (`Shell::call_pressed`): the conversation takes it only if it is tied to that Thread.
fn press_in(s: &Scene, cx: &mut TestAppContext, ms: u64, pane: PaneId, event: CallPanelEvent) {
    s.set_time(ms);
    ask(cx, &s.o, move |shell, window, cx| {
        let workspace = shell.local();
        shell.call_pressed(&workspace, pane, &event, window, cx);
    });
}

// MENDED TO WHAT THE WINDOW DOES: the pin expected a conversation that stands still (`Paused(Inactive)`) when its Thread is left, and presses that it ignored for that reason, and it never ran
// to the end. A conversation that only waits for the agent has nothing to stop when its Thread is left (`Machine::focused` lets go of a capture that is open or a microphone that is armed, and
// of nothing else), so it goes on waiting; and the strip that asks for a place is drawn in the Thread it is tied to and in no other, so a press from another Thread is nobody's. What the pin
// holds stays, and is checked as the window does it: leaving hands nothing over, by time or by a press, and what was kept is still the person's, with its places, when they are back.
#[gpui_kit::test]
fn words_kept_for_a_turn_at_work_are_not_handed_over_after_the_person_left_the_thread_or_ended_the_conversation(cx: &mut TestAppContext) {
    let (s, _end) = kept_beside_a_turn(cx, "Codex", Agent::Codex);
    s.thread(cx, OTHER);
    s.go_to(cx, OTHER);
    s.at(cx, 6000);
    assert_eq!(s.phase(cx), Phase::Waiting, "a conversation that waits for the agent goes on waiting while its Thread is left");
    for (ms, event) in [(6100, CallPanelEvent::Steer), (6200, CallPanelEvent::Queue)] {
        press_in(&s, cx, ms, OTHER, event);
    }
    s.at(cx, 30_000);
    assert_eq!(spoken().len(), 1, "neither a press from another Thread nor the time hands anything over");
    assert_eq!(s.stops_told(), 0);
    assert_eq!(s.snapshot(cx).kept.map(|kept| kept.text), Some(MORE.to_string()), "the words are still the person's");
    // Back in the Thread the places are offered again, and they stay the person's to ask for; ended, the words are gone with the conversation and nothing was handed over behind their back.
    s.go_to(cx, PANE);
    s.at(cx, 31_000);
    assert_eq!(s.snapshot(cx).kept_ways, places_of(Agent::Codex));
    s.press(cx, 32_000, CallPanelEvent::End);
    for (ms, event) in [(32_100, CallPanelEvent::Steer), (32_200, CallPanelEvent::Queue), (32_300, CallPanelEvent::Resend)] {
        s.press(cx, ms, event);
    }
    s.at(cx, 60_000);
    assert_eq!(spoken().len(), 1);
    assert_eq!(s.stops_told(), 0);
    assert!(s.o.shell.read_with(cx, |shell, _| shell.call_snapshot().is_none()));
}

/// A question that comes after the words were kept takes every place away until it is answered on the screen.
fn question_after_the_words(cx: &mut TestAppContext, who: &str, agent: Agent) {
    let (s, _end) = kept_beside_a_turn(cx, who, agent);
    s.agent_says(cx, PANE, vec![fixtures::ask(7)]);
    s.at(cx, 6000);
    assert!(s.snapshot(cx).ask_waits, "{who}");
    assert_eq!(s.snapshot(cx).kept_ways, KeptWays::default(), "{who}: nothing is offered while the person has a question to answer");
    for (ms, event) in [(6100, CallPanelEvent::Queue), (6200, CallPanelEvent::Steer), (6300, CallPanelEvent::Resend)] {
        s.press(cx, ms, event);
    }
    assert_eq!(spoken(), vec![WORDS.to_string()], "{who}: nothing went over a question that waits");
    assert_eq!(s.answers_told(), 0, "{who}: and nothing answered it");
    assert!(s.an_ask_waits(cx, PANE), "{who}: it still waits for the person");
    assert!(s.snapshot(cx).kept.is_some(), "{who}: the words are kept");
    // Answered on the screen, the places are back, and they are still the person's to ask for.
    s.agent_says(cx, PANE, vec![fixtures::answered(7)]);
    s.at(cx, 7000);
    assert_eq!(s.snapshot(cx).kept_ways, places_of(agent), "{who}");
    assert_eq!(spoken().len(), 1, "{who}");
}

#[gpui_kit::test]
fn a_question_that_comes_after_the_words_were_kept_for_claude_code_takes_every_place_away(cx: &mut TestAppContext) {
    question_after_the_words(cx, AGENTS[0].0, AGENTS[0].1);
}

#[gpui_kit::test]
fn a_question_that_comes_after_the_words_were_kept_for_codex_takes_every_place_away(cx: &mut TestAppContext) {
    question_after_the_words(cx, AGENTS[1].0, AGENTS[1].1);
}

#[gpui_kit::test]
fn a_question_that_comes_after_the_words_were_kept_for_omp_takes_every_place_away(cx: &mut TestAppContext) {
    question_after_the_words(cx, AGENTS[2].0, AGENTS[2].1);
}

#[gpui_kit::test]
fn an_agent_that_says_it_does_not_take_a_message_into_its_turn_is_offered_the_queue_only_and_a_steer_asked_before_that_is_refused(cx: &mut TestAppContext) {
    let (s, _end) = kept_beside_a_turn(cx, "Codex", Agent::Codex);
    assert!(s.snapshot(cx).kept_ways.steer);
    // The agent refuses it, and the person presses before the strip has had a beat to change: the Thread is asked again at the moment it is handed the words, and says no.
    let refuses = Said { run: 1, spoke: true, agent: "codex".into(), refused: vec![Action::Steer], ..Said::default() };
    s.agent_says(cx, PANE, vec![Event::Declared { said: refuses }]);
    s.press(cx, 6000, CallPanelEvent::Steer);
    assert_eq!(spoken(), vec![WORDS.to_string()], "the words did not go into the turn, nor behind it in its place");
    assert!(ChatView::said_so().iter().all(|input| !matches!(input, Input::SendNow { .. } | Input::Cancel)), "{:?}", ChatView::said_so());
    s.at(cx, 6100);
    let shown = s.snapshot(cx);
    assert_eq!(shown.kept.map(|kept| (kept.text, kept.why)), Some((MORE.to_string(), KeptWhy::NotSent(Refusal::Busy))), "they are kept as they were");
    assert_eq!(shown.kept_ways, KeptWays { resend: false, queue: true, steer: false }, "and the places that the agent takes are the ones offered");
    // The queue is still the person's to ask for, and it goes behind the turn as ever.
    s.press(cx, 6200, CallPanelEvent::Queue);
    assert_eq!(spoken(), vec![WORDS.to_string(), MORE.to_string()]);
    assert!(ChatView::said_so().iter().all(|input| !matches!(input, Input::SendNow { .. } | Input::Cancel)));
}

/// The agent's program ends while its answer is waited for, and a new one stands in the pane: nothing is handed to it.
fn after_a_restart(cx: &mut TestAppContext, who: &str, agent: Agent) {
    let (s, _end) = kept_beside_a_turn(cx, who, agent);
    s.agent_says(cx, PANE, vec![Event::Over]);
    s.at(cx, 6000);
    assert!(matches!(s.phase(cx), Phase::Paused(_)), "{who}: it stands still: {:?}", s.phase(cx));
    s.agent_says(cx, PANE, vec![Event::Reset, hello(who, 2000 + s.number)]);
    s.at(cx, 7000);
    for (ms, event) in [(7100, CallPanelEvent::Queue), (7200, CallPanelEvent::Steer), (7300, CallPanelEvent::Resend)] {
        s.press(cx, ms, event);
    }
    s.at(cx, 30_000);
    assert_eq!(spoken(), vec![WORDS.to_string()], "{who}: nothing went to the new run, by a press or by itself");
    assert_eq!(s.stops_told(), 0, "{who}");
    assert_eq!(s.answers_told(), 0, "{who}");
    // The person resumes it: still nothing is sent by that, and nothing of the new run is read aloud.
    s.press(cx, 31_000, CallPanelEvent::Resume);
    s.at(cx, 40_000);
    assert_eq!(spoken(), vec![WORDS.to_string()], "{who}");
    assert!(s.voice.borrow().said.is_empty(), "{who}");
}

#[gpui_kit::test]
fn words_kept_for_claude_code_are_not_handed_to_the_run_that_follows_its_restart(cx: &mut TestAppContext) {
    after_a_restart(cx, AGENTS[0].0, AGENTS[0].1);
}

#[gpui_kit::test]
fn words_kept_for_codex_are_not_handed_to_the_run_that_follows_its_restart(cx: &mut TestAppContext) {
    after_a_restart(cx, AGENTS[1].0, AGENTS[1].1);
}

#[gpui_kit::test]
fn words_kept_for_omp_are_not_handed_to_the_run_that_follows_its_restart(cx: &mut TestAppContext) {
    after_a_restart(cx, AGENTS[2].0, AGENTS[2].1);
}

#[gpui_kit::test]
fn what_the_thread_says_late_of_words_handed_over_beside_a_turn_changes_nothing_after_the_end(cx: &mut TestAppContext) {
    let (s, end) = kept_beside_a_turn(cx, "Codex", Agent::Codex);
    s.press(cx, 6000, CallPanelEvent::Queue);
    let attempt = s.followed(cx).expect("the words were handed over");
    s.press(cx, 6100, CallPanelEvent::End);
    assert!(s.o.shell.read_with(cx, |shell, _| shell.call_snapshot().is_none()));
    // The line answers after the end, and the agent finishes the turn that it was at work on: nobody is listening, and nothing is read or sent.
    s.o.shell.update(cx, |shell, cx| {
        let terminal = shell.local().read(cx).terminal_of(PANE).expect("the pane is there");
        terminal.update(cx, |terminal, cx| terminal.hears_the_line_say(attempt, Outcome::Heard, cx));
    });
    cx.run_until_parked();
    s.agent_says(cx, PANE, vec![Event::User { text: MORE.into(), queued: true, files: Vec::new() }, end]);
    s.at(cx, 9000);
    assert_eq!(spoken(), vec![WORDS.to_string(), MORE.to_string()], "nothing more went");
    assert!(s.voice.borrow().said.is_empty(), "the reply is not read to a conversation that is over");
    assert_eq!(s.stops_told(), 0);
}
