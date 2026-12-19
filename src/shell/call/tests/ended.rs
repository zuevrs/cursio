//! What a spoken conversation leaves in its Thread when it ends (`chat::call_note`: one line of the Thread, with how long it went and how many messages were said in it, which the Thread draws with
//! the way back to them), and what it says aloud, once, of a helper that the Thread's own agent started and that stopped for the person or is done (`Workspace::voice_helper_news`). The engine is
//! the real one with stand-ins for the microphone, the voice and the clock; the Thread is the pane's stand-in whose program tells what an agent tells. Nothing is sent to an agent or run.

use super::*;
use crate::chat::Item;
use crate::chat::call_note::{self, Ended};
use crate::wire::AgentState;

/// A helper of the Thread's agent says how it stopped, as the engine tells it to the Thread.
fn report(helper: u32, name: &str, state: AgentState, said: &str) -> Event {
    Event::Report { pane: helper, name: name.into(), state, said: said.into() }
}

impl Scene {
    /// The rows of the Thread of `pane`, as the Thread keeps them.
    pub(super) fn rows(&self, cx: &mut TestAppContext, pane: PaneId) -> Vec<Item> {
        self.o.shell.read_with(cx, |shell, cx| {
            shell.local().read(cx).terminal_of(pane).and_then(|terminal| terminal.read(cx).chat().map(|log| log.items.iter().cloned().collect())).unwrap_or_default()
        })
    }

    /// The calls that ended in the Thread of `pane`, as its rows say them.
    pub(super) fn ended_in(&self, cx: &mut TestAppContext, pane: PaneId) -> Vec<Ended> {
        self.rows(cx, pane)
            .iter()
            .filter_map(|item| match item {
                Item::Note { text, bad: false } => call_note::read(text),
                _ => None,
            })
            .collect()
    }

    /// Everything that the voice was asked to say so far.
    pub(super) fn heard_aloud(&self) -> Vec<String> {
        self.voice.borrow().said.iter().map(|(_, text, _)| text.clone()).collect()
    }

    /// The person writes in the field of the Thread of `pane`.
    pub(super) fn writes(&self, cx: &mut TestAppContext, pane: PaneId, words: &str) {
        let words = words.to_string();
        ask(cx, &self.o, move |shell, window, cx| {
            let chat = shell.local().read(cx).voice_chat_to_stop(pane).expect("the Thread of the pane is there");
            chat.update(cx, |chat, cx| chat.type_text(&words, window, cx));
        });
    }

    /// What stands in the field of the Thread of `pane`.
    pub(super) fn draft_in(&self, cx: &mut TestAppContext, pane: PaneId) -> String {
        self.o.shell.read_with(cx, |shell, cx| shell.local().read(cx).voice_chat_to_stop(pane).map(|chat| chat.read(cx).draft(cx)).unwrap_or_default())
    }

    /// A whole turn of the conversation: the person says `WORDS`, the Thread takes them, the agent answers, and the voice has said the answer.
    fn a_turn_is_said(&self, cx: &mut TestAppContext, agent: Agent) {
        self.talk(cx, 1000, 2500, WORDS);
        self.line_says(cx, Outcome::Heard);
        self.at(cx, 2700);
        self.a_turn(cx, agent, WORDS, REPLY);
        self.at(cx, 3000);
        self.voice_ends(cx, 9000);
    }
}

// ---- the line that the end leaves

#[gpui_kit::test]
fn the_end_leaves_one_line_in_the_same_thread_with_how_long_it_went_and_how_many_messages_were_said(cx: &mut TestAppContext) {
    let s = scene(cx, "Codex", true);
    s.begin(cx, false);
    s.a_turn_is_said(cx, Agent::Codex);
    let before = s.rows(cx, PANE);
    assert!(before.iter().any(|item| matches!(item, Item::User { text, .. } if text == WORDS)), "what was said is a row of the Thread, as it always was");
    assert!(s.ended_in(cx, PANE).is_empty(), "nothing ended yet");
    s.press(cx, 65_000, CallPanelEvent::End);
    let after = s.rows(cx, PANE);
    assert_eq!(after.len(), before.len() + 1, "one line was put, and nothing else was touched");
    assert_eq!(&after[..before.len()], &before[..], "what was said stays where it was");
    assert_eq!(s.ended_in(cx, PANE), vec![Ended { secs: 65, messages: 1 }], "how long it went, and how many messages the person said in it");
    assert!(matches!(after.last(), Some(Item::Note { bad: false, .. })), "the line is at the end of the Thread");
    assert_eq!(s.seat_is(cx), None);
}

#[gpui_kit::test]
fn what_the_person_wrote_in_the_field_before_the_call_is_there_after_the_end(cx: &mut TestAppContext) {
    let s = scene(cx, "Claude Code", true);
    s.writes(cx, PANE, "a thought that is not finished");
    let draft = s.draft_in(cx, PANE);
    assert!(draft.contains("not finished"), "the field holds what was written: {draft:?}");
    s.begin(cx, false);
    s.a_turn_is_said(cx, Agent::Claude);
    s.press(cx, 30_000, CallPanelEvent::End);
    assert_eq!(s.draft_in(cx, PANE), draft, "the end touches nothing of the field");
    assert_eq!(s.ended_in(cx, PANE).len(), 1);
}

#[gpui_kit::test]
fn a_call_that_said_nothing_leaves_how_long_it_went_and_no_messages(cx: &mut TestAppContext) {
    let s = scene(cx, "Claude Code", true);
    s.begin(cx, false);
    s.at(cx, 4000);
    s.press(cx, 9000, CallPanelEvent::End);
    assert_eq!(s.ended_in(cx, PANE), vec![Ended { secs: 9, messages: 0 }]);
}

#[gpui_kit::test]
fn a_pause_and_a_silence_are_part_of_how_long_it_went_and_leave_no_messages(cx: &mut TestAppContext) {
    let s = scene(cx, "Codex", true);
    s.begin(cx, true);
    s.at(cx, 1000);
    // The microphone hears nothing for longer than a listening waits, then the person pauses the call, and it stands still for a minute.
    s.at(cx, 40_000);
    s.press(cx, 41_000, CallPanelEvent::Pause);
    s.at(cx, 90_000);
    assert!(matches!(s.phase(cx), Phase::Paused(Pause::Person)), "{:?}", s.phase(cx));
    s.press(cx, 101_000, CallPanelEvent::End);
    assert_eq!(s.ended_in(cx, PANE), vec![Ended { secs: 101, messages: 0 }], "the time of a call is the time from its beginning to its end, whatever it did between");
}

#[gpui_kit::test]
fn a_call_that_never_began_leaves_no_line(cx: &mut TestAppContext) {
    // The explanation of a first call, answered with Not now: nothing began, so nothing ended.
    let s = scene(cx, "Claude Code", false);
    s.begin(cx, false);
    s.press(cx, 100, CallPanelEvent::NotNow);
    assert!(s.ended_in(cx, PANE).is_empty(), "a call that never began leaves no line");
}

#[gpui_kit::test]
fn a_call_that_is_ended_twice_leaves_one_line(cx: &mut TestAppContext) {
    // The strip's End, and a Close that came late: the first is the end.
    let s = scene(cx, "Claude Code", true);
    s.begin(cx, false);
    s.press(cx, 5000, CallPanelEvent::End);
    s.press(cx, 6000, CallPanelEvent::End);
    s.press(cx, 7000, CallPanelEvent::Close);
    assert_eq!(s.ended_in(cx, PANE), vec![Ended { secs: 5, messages: 0 }]);
}

#[gpui_kit::test]
fn the_line_is_left_in_the_thread_of_the_call_whichever_thread_is_in_front(cx: &mut TestAppContext) {
    let s = scene(cx, "Codex", true);
    s.thread(cx, OTHER);
    s.begin(cx, false);
    s.go_to(cx, OTHER);
    s.at(cx, 3000);
    s.press(cx, 8000, CallPanelEvent::End);
    assert_eq!(s.ended_in(cx, PANE).len(), 1, "the Thread that the call was held with has the line");
    assert!(s.ended_in(cx, OTHER).is_empty(), "and the one that was in front when it ended has none");
}

#[gpui_kit::test]
fn a_thread_that_was_closed_first_is_left_no_line_and_no_other_thread_takes_it(cx: &mut TestAppContext) {
    let s = scene(cx, "Claude Code", true);
    s.thread(cx, OTHER);
    s.begin(cx, false);
    ask(cx, &s.o, |shell, window, cx| {
        shell.local().update(cx, |workspace, cx| workspace.close_pane_of_test(PANE, window, cx));
    });
    s.at(cx, 800);
    assert!(matches!(s.phase(cx), Phase::Ended(End::ThreadClosed)), "{:?}", s.phase(cx));
    s.press(cx, 2000, CallPanelEvent::End);
    assert!(s.ended_in(cx, OTHER).is_empty(), "the line of a call is nobody else's");
    assert_eq!(s.seat_is(cx), None);
}

// ---- what is said aloud of a helper

#[gpui_kit::test]
fn a_helper_that_finishes_or_asks_is_said_once_by_the_call_and_nothing_that_is_said_answers_anything(cx: &mut TestAppContext) {
    let s = scene(cx, "Codex", true);
    s.begin(cx, false);
    s.agent_says(cx, PANE, vec![report(90, "builder", AgentState::Done, "Settings page written")]);
    s.at(cx, 700);
    let first = s.heard_aloud();
    assert!(first.len() == 1 && first[0].starts_with("builder") && first[0].contains("Settings page written"), "its end is said, with its words: {first:?}");
    assert_eq!(s.phase(cx), Phase::Speaking);
    // Beats that go by say nothing more of it, however many.
    s.at(cx, 1300);
    s.at(cx, 2000);
    s.voice_ends(cx, 3000);
    s.at(cx, 4000);
    assert_eq!(s.heard_aloud().len(), 1, "once");
    // Another helper that stops for the person is another event: its question is said, and answered on the screen only.
    s.agent_says(cx, PANE, vec![report(91, "reviewer", AgentState::Waiting, "Run the tests?")]);
    s.at(cx, 5000);
    let both = s.heard_aloud();
    assert!(both.len() == 2 && both[1].starts_with("reviewer") && both[1].contains("Run the tests?"), "its question is said, with its words: {both:?}");
    s.voice_ends(cx, 6000);
    s.at(cx, 7000);
    assert_eq!(s.answers_told(), 0, "nothing was answered, allowed or refused by what was said");
    assert_eq!(s.stops_told(), 0);
}

#[gpui_kit::test]
fn what_the_helpers_said_before_the_call_and_what_a_helper_of_another_thread_says_are_not_news(cx: &mut TestAppContext) {
    let s = scene(cx, "Codex", true);
    s.thread(cx, OTHER);
    s.agent_says(cx, PANE, vec![report(90, "builder", AgentState::Done, "Old news")]);
    s.begin(cx, false);
    s.at(cx, 700);
    s.at(cx, 1300);
    assert!(s.heard_aloud().is_empty(), "what stood in the Thread when the call began is not told as news: {:?}", s.heard_aloud());
    s.agent_says(cx, OTHER, vec![report(95, "stranger", AgentState::Done, "Done over there")]);
    s.at(cx, 2000);
    s.at(cx, 2600);
    assert!(s.heard_aloud().is_empty(), "a helper of another Thread is never told into this call: {:?}", s.heard_aloud());
    s.agent_says(cx, PANE, vec![report(91, "reviewer", AgentState::Done, "Reviewed")]);
    s.at(cx, 3200);
    let told = s.heard_aloud();
    assert!(told.len() == 1 && told[0].starts_with("reviewer") && told[0].contains("Reviewed"), "and the helper of this Thread is: {told:?}");
}

#[gpui_kit::test]
fn a_helper_that_was_stopped_and_one_that_is_still_at_work_are_not_told(cx: &mut TestAppContext) {
    let s = scene(cx, "Claude Code", true);
    s.begin(cx, false);
    s.agent_says(cx, PANE, vec![report(90, "builder", AgentState::Working, "Looking at the files"), report(91, "fixer", AgentState::Done, "Stopped by the user")]);
    s.at(cx, 700);
    s.at(cx, 1300);
    assert!(s.heard_aloud().is_empty(), "{:?}", s.heard_aloud());
}

#[gpui_kit::test]
fn a_pause_lets_go_of_what_a_helper_says_and_it_is_not_said_when_the_call_goes_on(cx: &mut TestAppContext) {
    let s = scene(cx, "Codex", true);
    s.begin(cx, false);
    s.press(cx, 100, CallPanelEvent::Pause);
    s.agent_says(cx, PANE, vec![report(90, "builder", AgentState::Done, "Done while paused")]);
    s.at(cx, 700);
    s.at(cx, 1300);
    assert!(s.heard_aloud().is_empty(), "a call that stands still says nothing");
    s.press(cx, 1500, CallPanelEvent::Resume);
    s.at(cx, 2100);
    s.at(cx, 2700);
    assert!(s.heard_aloud().is_empty(), "and what came while it stood still is not said as news when it goes on: {:?}", s.heard_aloud());
    // It is not deaf for good: what comes after is told.
    s.agent_says(cx, PANE, vec![report(91, "tester", AgentState::Done, "Green")]);
    s.at(cx, 3300);
    assert_eq!(s.heard_aloud().len(), 1);
}

#[gpui_kit::test]
fn the_end_says_nothing_of_a_helper_that_finishes_after_it(cx: &mut TestAppContext) {
    let s = scene(cx, "Codex", true);
    s.begin(cx, false);
    s.press(cx, 500, CallPanelEvent::End);
    s.agent_says(cx, PANE, vec![report(90, "builder", AgentState::Done, "Too late")]);
    s.at(cx, 1500);
    s.at(cx, 2500);
    assert!(s.heard_aloud().is_empty(), "a call that is over has no voice: {:?}", s.heard_aloud());
}

#[gpui_kit::test]
fn a_thread_that_is_left_under_the_call_does_not_get_a_helpers_words_late(cx: &mut TestAppContext) {
    let s = scene(cx, "Codex", true);
    s.thread(cx, OTHER);
    // The conversation that stands still when its Thread is left is the hands-free one that is listening (`Machine::focused`); a talk by the key has no microphone open behind the person's back and goes on.
    s.begin(cx, true);
    s.press(cx, 500, CallPanelEvent::Listen);
    s.go_to(cx, OTHER);
    s.at(cx, 700);
    assert_eq!(s.phase(cx), Phase::Paused(Pause::Inactive), "the call stands still while its Thread is not in front");
    s.agent_says(cx, PANE, vec![report(90, "builder", AgentState::Done, "Done while away")]);
    s.at(cx, 1300);
    assert!(s.rows(cx, PANE).iter().any(|item| matches!(item, Item::Report { .. })), "what the helper told is in the Thread, on the screen");
    s.go_to(cx, PANE);
    s.at(cx, 1900);
    assert_eq!(s.phase(cx), Phase::Paused(Pause::Inactive), "coming back is no asking to go on: it stands still until the person resumes it");
    s.press(cx, 2000, CallPanelEvent::Resume);
    s.at(cx, 2600);
    s.at(cx, 3200);
    assert!(s.heard_aloud().is_empty(), "what came while the person was elsewhere is on the screen, and is not said when they are back: {:?}", s.heard_aloud());
}
