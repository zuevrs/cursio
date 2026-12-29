//! A hands-free conversation from the composer to the line that it leaves, in a Thread that is lent a window while it goes on, and the conversation that follows it in the same Thread. The engine
//! is the real one, the microphone, the voice and the clock are stand-ins, and the screen control is the rig's: nothing is heard, said aloud, shown or sent to an agent. What is looked at all the way is
//! that each phrase reaches the agent of THIS Thread once and whole, that a word that is the window's is never a message, that a reply is read once however its turn ends, that the button that cuts the
//! voice is not the one that stops the agent, that the strip says the stage that the conversation is in, and that nothing a call heard, said or was told after its end comes back into the one after it.
//!
//! The path is walked to its end whatever a step finds, and every place where it did not go as it should is told together at the end (`Gaps`): one run says all that is wrong, not the first of it.

use super::gear::ScratchConfig;
use super::*;
use crate::chat::{Item, call_note};
use crate::screen::attended::{Authority, install, thread_name};
use crate::testkit::screen::attended::{ALONE, Rig as Screen, uninstall};
use crate::unpoisoned::Locked as _;
use crate::voice::turns::{Mode, Snapshot};

/// The first phrase of the call, and what the recognizer tells of it as it goes: the time since the person began, and the words so far. The pause between "and" and "then" is longer than the one
/// that ends a phrase, and the person goes on after it.
const FIRST: &str = "run the tests and then the lint";
const FIRST_AS_HEARD: [(u64, &str); 4] = [(200, "run the tests"), (700, "run the tests and"), (2800, "run the tests and then"), (3300, FIRST)];
const SECOND: &str = "now the docs please";
const SECOND_AS_HEARD: [(u64, &str); 2] = [(200, "now the docs"), (900, SECOND)];
const SECOND_REPLY: &str = "The docs are fine.";
const THIRD: &str = "check the build";
const THIRD_AS_HEARD: [(u64, &str); 2] = [(200, "check the"), (700, THIRD)];
const THIRD_REPLY: &str = "The build is clean.";
/// What a person types in the field of the Thread before the call and leaves there: the call never touches it.
const DRAFT: &str = "a note of my own";

/// The places where a path did not go as it should, each with where it was, told together when the path is over.
struct Gaps {
    who: String,
    found: Vec<String>,
    /// How things stood after each step, for whoever reads a gap.
    trail: Vec<String>,
}

impl Gaps {
    fn of(who: &str) -> Gaps {
        Gaps { who: who.to_string(), found: Vec::new(), trail: Vec::new() }
    }

    /// How things stand after `step`.
    fn stood(&mut self, step: &str, how: String) {
        self.trail.push(format!("{}: after {step}: {how}", self.who));
    }

    /// `got` is `wanted`, or the gap is written down with `what` it was about.
    fn same<T: PartialEq + std::fmt::Debug>(&mut self, got: T, wanted: T, what: &str) {
        if got != wanted {
            self.found.push(format!("{}: {what}: got {got:?}, wanted {wanted:?}", self.who));
        }
    }

    fn holds(&mut self, ok: bool, what: &str) {
        if !ok {
            self.found.push(format!("{}: {what}", self.who));
        }
    }

    fn end(self) {
        assert!(self.found.is_empty(), "the path has {} gaps:\n{}\n\nhow it stood:\n{}", self.found.len(), self.found.join("\n"), self.trail.join("\n"));
    }
}

impl Scene {
    /// The person asks at the composer of the Thread for a conversation, at `ms`: its wave, or the menu of its right button, tells the window by this event, and the window begins one in the way that was
    /// asked for (`WorkspaceEvent::Converse`).
    fn asks_at_the_composer(&self, cx: &mut TestAppContext, ms: u64, hands_free: bool) {
        self.set_time(ms);
        self.go_to(cx, PANE);
        cx.update(|cx| {
            let local = self.o.shell.read(cx).local();
            local.update(cx, |_, cx| cx.emit(WorkspaceEvent::Converse { pane: PANE, hands_free }));
        });
    }

    /// The window beats every 100 ms from `from` to `to`, as it does while a conversation lasts.
    pub(super) fn beats_until(&self, cx: &mut TestAppContext, from: u64, to: u64) {
        let mut at = from;
        while at <= to {
            self.at(cx, at);
            at += 100;
        }
    }

    /// The person speaks to a conversation that listens by itself, from `from` on: the recognizer tells the words so far as `pieces` say (the time since `from`, and the words) and gives its last words,
    /// `last`, when it is asked for them. The window beats every 100 ms until the words have gone to a Thread or `until` has come. The instant it stopped at.
    pub(super) fn speaks_free(&self, cx: &mut TestAppContext, from: u64, pieces: &[(u64, &str)], last: &str, until: u64) -> u64 {
        let Some(capture) = self.mic.borrow().opened.last().copied() else { return from };
        let before = spoken().len();
        let (mut told, mut given, mut at) = (0, false, from);
        while at <= until {
            while told < pieces.len() && from + pieces[told].0 <= at {
                self.hears(pieces[told].1);
                told += 1;
            }
            self.at(cx, at);
            if !given && self.mic.borrow().stopped.contains(&capture) {
                given = true;
                self.said(last);
            }
            if spoken().len() > before {
                return at;
            }
            at += 100;
        }
        at
    }

    /// One line of how things stand: the seat, the stage, the stage that the strip draws, and how many microphones, sayings and messages there have been.
    fn glance(&self, cx: &mut TestAppContext) -> String {
        let (seat, stage, strip) = (self.seat_is(cx), self.standing(cx).map(|call| call.phase), self.strip_stage(cx));
        format!("seat {seat:?}, stage {stage:?}, strip {strip:?}, microphones {}, sayings {}, messages {}", self.mic.borrow().opened.len(), self.voice.borrow().said.len(), spoken().len())
    }

    /// The conversation as it stands, if one is going.
    fn standing(&self, cx: &mut TestAppContext) -> Option<Snapshot> {
        self.o.shell.read_with(cx, |shell, _| shell.call_snapshot())
    }

    /// The stage that the strip of the Thread draws, which is what the conversation told it at its last beat or press.
    fn strip_stage(&self, cx: &mut TestAppContext) -> Option<Phase> {
        match self.strip_in(cx, PANE)?.what {
            What::Call { snapshot } => Some(snapshot.phase),
            _ => None,
        }
    }

    /// The row that the text button of the strip takes the Thread to now: where the words of the conversation that is on begin.
    fn text_button_row(&self, cx: &mut TestAppContext) -> Option<usize> {
        self.o.shell.read_with(cx, |shell, cx| {
            let chat = shell.local().read(cx).voice_chat_to_stop(PANE)?;
            chat.read(cx).call_text_row(cx)
        })
    }

    /// The Thread says what became of the message that the conversation gave it, where there is one that it has not yet said of.
    fn line_hears_the_words(&self, cx: &mut TestAppContext) -> bool {
        let handed = self.followed(cx).is_some();
        if handed {
            self.line_says(cx, Outcome::Heard);
        }
        handed
    }
}

/// The controller of a share is the host's until this is dropped, whatever the test came to.
struct Shared;

impl Shared {
    fn by(screen: &Screen) -> Shared {
        assert!(install(screen.controller.clone()).is_ok(), "no other controller was installed");
        Shared
    }
}

impl Drop for Shared {
    fn drop(&mut self) {
        uninstall();
    }
}

/// What the screen control calls the Thread of `pane`.
fn name_of(s: &Scene, cx: &mut TestAppContext, pane: PaneId) -> String {
    s.o.shell.read_with(cx, |shell, cx| {
        let chat = shell.local().read(cx).voice_chat_to_stop(pane).expect("the pane has a Thread");
        thread_name(chat.entity_id().as_u64())
    })
}

/// The row of the Thread that says `words` as a message of the person.
fn row_of(rows: &[Item], words: &str) -> Option<usize> {
    rows.iter().position(|item| matches!(item, Item::User { text, .. } if text == words))
}

/// Where each line that a call left in the Thread of `PANE` goes back to, asked three ways that must agree: by the name that the Thread gave the row when the call ended, by what the line itself holds
/// (which is what a Thread that is opened again has), and by what the button of the Thread asks when it is pressed.
fn way_back_of(s: &Scene, cx: &mut TestAppContext) -> Vec<(Option<usize>, Option<usize>, Option<usize>)> {
    s.o.shell.read_with(cx, |shell, cx| {
        let workspace = shell.local();
        let (Some(chat), Some(terminal)) = (workspace.read(cx).voice_chat_to_stop(PANE), workspace.read(cx).terminal_of(PANE)) else { return Vec::new() };
        let Some(log) = terminal.read(cx).chat() else { return Vec::new() };
        log.items
            .iter()
            .enumerate()
            .filter_map(|(note, item)| {
                let Item::Note { text, bad: false } = item else { return None };
                call_note::read(text)?;
                Some((log.call_start_of(note), call_note::opening(text).and_then(|opening| call_note::first_row(&log.items, note, opening)), chat.read(cx).call_start(note, cx)))
            })
            .collect()
    })
}

/// Every message of the person that was told to an agent since the scene began, with the conversation of the Thread that told it (the session its agent said it is), in the order they were told.
pub(super) fn messages_told() -> Vec<(Option<String>, String)> {
    ChatView::said_by_threads()
        .into_iter()
        .filter_map(|(session, input)| match input {
            Input::Say { text, .. } => Some((session, text.strip_prefix(&voice_message("")).expect("voice directive").to_owned())),
            _ => None,
        })
        .collect()
}

/// How many messages each call said, as the lines that the calls left say it.
fn counts(s: &Scene, cx: &mut TestAppContext) -> Vec<usize> {
    s.ended_in(cx, PANE).iter().map(|ended| ended.messages).collect()
}

/// The whole path, with the agent that the Thread has: the composer asks for a hands-free call, a phrase with a pause inside it goes once, a window is lent while the agent works, its reply (which
/// ends in a plan) is read once, the button cuts the voice and the microphone comes back, the window's own word is no message, a second phrase goes once, the Thread is left and the call ends, the
/// line that it leaves goes back to the first phrase, and what the call is told late changes nothing in the call that follows.
fn the_whole_path(cx: &mut TestAppContext, who: &str, agent: Agent) {
    let _alone = ALONE.locked();
    let s = scene(cx, who, true);
    let _config = ScratchConfig::held();
    s.thread(cx, OTHER);
    let mut g = Gaps::of(who);
    let (mine, theirs) = (synthetic_session(who, s.number * 10 + PANE), synthetic_session(who, s.number * 10 + OTHER));
    let after_cut = crate::voice::turns::Config::default().timing.after_cut.as_millis() as u64;
    s.writes(cx, PANE, DRAFT);

    // 1. The composer asks for a hands-free conversation: it listens from its first moment, and no key was held.
    s.asks_at_the_composer(cx, 0, true);
    g.same(s.seat_is(cx), Some(PANE), "1. the call is held in the Thread that asked");
    g.same(s.standing(cx).map(|call| (call.mode, call.phase)), Some((Mode::HandsFree, Phase::Listening)), "1. it listens at once, hands-free");
    g.same(s.mic.borrow().opened.len(), 1, "1. one microphone was opened, with no key held");
    g.same(s.strip_stage(cx), Some(Phase::Listening), "1. the strip says so");
    let first_call = s.standing(cx).map(|call| call.call);

    g.stood("1", s.glance(cx));
    // 2. The first phrase, with a pause inside it, goes once and whole, and the beats that come after it send nothing.
    let went = s.speaks_free(cx, 500, &FIRST_AS_HEARD, FIRST, 40_000);
    g.same(spoken(), vec![FIRST.to_string()], "2. the phrase with a pause in it is one message, whole");
    g.same(s.standing(cx).map(|call| call.phase), Some(Phase::Sending), "2. the line has not yet said that it took the words");
    g.same(s.strip_stage(cx), Some(Phase::Sending), "2. the strip says so");
    s.beats_until(cx, went + 100, went + 300);
    g.same(spoken().len(), 1, "2. beats do not send it again");
    g.holds(s.line_hears_the_words(cx), "2. the Thread was handed the words and is followed");
    s.at(cx, went + 400);
    g.same(s.standing(cx).map(|call| call.phase), Some(Phase::Waiting), "2. the agent is at work");

    g.stood("2", s.glance(cx));
    // 3. The person lends a window to the Thread while the agent is at work.
    let screen = Screen::new();
    let _shared = Shared::by(&screen);
    let thread = name_of(&s, cx, PANE);
    let grant = screen.grant_for(&thread, Authority::Do, 600_000);
    g.holds(screen.look(&thread, &grant)["ok"] == true, "3. the agent has the window");

    g.stood("3", s.glance(cx));
    // 4. The agent answers, and its turn ends in a plan: the reply is read once, whole, and the plan is no part of it. The text button of the strip leads to the first phrase.
    let plan = fixtures::beside_the_words().remove(0).1;
    s.agent_says(cx, PANE, fixtures::with_rows_before_the_end(fixtures::turn_of(agent, FIRST, REPLY), &plan));
    s.at(cx, went + 700);
    g.same(s.standing(cx).map(|call| call.phase), Some(Phase::Speaking), "4. the reply is being said");
    g.same(s.heard_aloud(), vec![REPLY.to_string()], "4. the reply of the agent, all of it, and nothing of its plan");
    s.beats_until(cx, went + 800, went + 1000);
    g.same(s.heard_aloud().len(), 1, "4. it is said once");
    g.same(s.strip_stage(cx), Some(Phase::Speaking), "4. the strip says so");
    let rows = s.rows(cx, PANE);
    g.same(s.text_button_row(cx), row_of(&rows, FIRST), "4. the text button goes to where the call's own words begin");

    g.stood("4", s.glance(cx));
    // 5. Nothing is listened to while the voice is said: only the buttons can cut it. The button cuts it, the agent is not stopped by it, and the microphone comes back after a moment.
    let opened = s.mic.borrow().opened.len();
    g.same(opened, 1, "5. the microphone is shut while the voice is said");
    let voice = s.voice.borrow().said.last().map(|said| said.0);
    let cut_at = went + 1100;
    s.press(cx, cut_at, CallPanelEvent::StopSpeaking);
    g.holds(voice.is_some_and(|voice| s.voice.borrow().stopped.contains(&voice)), "5. the button cut the voice");
    g.same(s.stops_told(), 0, "5. the button that cuts the voice does not stop the agent");
    g.same(s.mic.borrow().opened.len(), opened, "5. the room still rings, so the microphone waits a moment");
    g.same(s.strip_stage(cx), s.standing(cx).map(|call| call.phase), "5. the strip says what the call is doing");
    if let Some(voice) = voice {
        s.voice.borrow_mut().ended.push((voice, Spoke::Cut));
    }
    s.at(cx, cut_at + after_cut + 50);
    g.same(s.standing(cx).map(|call| call.phase), Some(Phase::Listening), "5. it listens again, as it was asked to");
    g.same(s.mic.borrow().opened.len(), opened + 1, "5. with a microphone opened for it");
    g.same(s.heard_aloud().len(), 1, "5. the reply that was cut is not said again");
    g.same(spoken().len(), 1, "5. and nothing of the cut was taken for a phrase");

    g.stood("5", s.glance(cx));
    // 6. A word that is the window's own is carried out and is no message for the agent: the window is taken back.
    let t = cut_at + after_cut + 150;
    let over = s.speaks_free(cx, t, &[(200, "stop")], "stop", t + 8000);
    g.same(spoken().len(), 1, "6. the stop was for the window and is no message for the agent");
    g.same(screen.controller.lease_of(&thread), None, "6. the window was taken back");
    let code = screen.look(&thread, &grant)["code"].clone();
    g.holds(code == "revoked", &format!("6. what the agent held is nothing now: {code}"));
    g.same(s.standing(cx).map(|call| call.phase), Some(Phase::Listening), "6. it listens again, as after any talk");

    g.stood("6", s.glance(cx));
    // 7. The person lends the window again and says a second phrase to the agent, which is at rest: it goes once, to this Thread, and it is the order that sets the agent to work, so the window is not held
    // back from it and the agent works the window with that order at once. MENDED TO THE NEW FACT: this step said that the window was held back by the first words of an order to an agent at rest, which
    // they no longer do (the hold is for a person who speaks over an agent at work, and `screen_words` pins it: a real interruption, and what holds it, on its own).
    let grant = screen.grant_for(&thread, Authority::Do, 600_000);
    let held_before = screen.fake.pauses();
    let went2 = s.speaks_free(cx, over + 200, &SECOND_AS_HEARD, SECOND, over + 40_000);
    g.same(spoken(), vec![FIRST.to_string(), SECOND.to_string()], "7. the second phrase went once, whole");
    let seen = screen.look(&thread, &grant);
    g.holds(seen["ok"] == true, &format!("7. the first order after the go holds the window back from nobody: {}", seen["code"]));
    let worked = screen.click(&thread, &grant, &seen["frame"], "Save");
    g.holds(worked["ok"] == true, &format!("7. and the agent works the window with it: {}", worked["code"]));
    g.same(screen.fake.pauses(), held_before, "7. nothing told the window to hold back");
    g.holds(s.line_hears_the_words(cx), "7. the Thread was handed the second phrase and is followed");
    s.at(cx, went2 + 300);
    g.same(s.standing(cx).map(|call| call.phase), Some(Phase::Waiting), "7. the agent is at work again");
    s.agent_says(cx, PANE, fixtures::turn_of(agent, SECOND, SECOND_REPLY));
    s.at(cx, went2 + 600);
    g.same(s.heard_aloud(), vec![REPLY.to_string(), SECOND_REPLY.to_string()], "7. each reply is read once, in its turn");
    let speech = s.voice.borrow().said.last().map(|said| said.0);
    if let Some(speech) = speech {
        s.voice.borrow_mut().ended.push((speech, Spoke::Finished));
    }
    s.beats_until(cx, went2 + 2500, went2 + 4000);
    g.same(s.standing(cx).map(|call| call.phase), Some(Phase::Listening), "7. the microphone is open again for the person's turn");
    g.same(s.strip_stage(cx), Some(Phase::Listening), "7. the strip says so");

    g.stood("7", s.glance(cx));
    // 8. The person leaves the Thread: the call stands still and lets go of the microphone, and what the recognizer is late with is nobody's. The call ends while the person is away.
    let open = s.mic.borrow().opened.last().copied();
    let left_at = went2 + 4200;
    s.go_to(cx, OTHER);
    s.at(cx, left_at);
    g.same(s.standing(cx).map(|call| call.phase), Some(Phase::Paused(Pause::Inactive)), "8. it stands still while its Thread is not in front");
    g.holds(open.is_some_and(|open| s.mic.borrow().cancelled.contains(&open)), "8. and lets go of the microphone");
    if let Some(open) = open {
        s.mic.borrow_mut().events.push(MicEvent::Heard(open, Heard::Said("and one more thing".into())));
        s.mic.borrow_mut().events.push(MicEvent::Heard(open, Heard::Said(SECOND_REPLY.into())));
    }
    s.at(cx, left_at + 100);
    g.same(spoken().len(), 2, "8. what was heard late is no phrase");
    g.same(s.standing(cx).map(|call| call.phase), Some(Phase::Paused(Pause::Inactive)), "8. and it is no asking to go on");
    s.press(cx, left_at + 200, CallPanelEvent::End);
    g.same(s.seat_is(cx), None, "8. the call is over");
    s.go_to(cx, PANE);
    g.holds(s.strip_in(cx, PANE).is_none(), "8. its strip went with it");

    g.stood("8", s.glance(cx));
    // 9. The transcript: one line, which says how many messages were said and goes back to the first phrase, the one with the pause inside it, however it is asked.
    let rows = s.rows(cx, PANE);
    let (first, second) = (row_of(&rows, FIRST), row_of(&rows, SECOND));
    g.holds(first.is_some() && first < second, "9. the rows are as they were said");
    g.same(counts(&s, cx), vec![2], "9. two messages were said in the call");
    g.same(way_back_of(&s, cx), vec![(first, first, first)], "9. the line goes back to the first phrase");
    let draft = s.draft_in(cx, PANE);
    g.holds(draft.contains(DRAFT), &format!("9. what the person had written is where it was: {draft:?}"));
    g.holds(!draft.contains(FIRST) && !draft.contains(SECOND), &format!("9. and none of what was said went into it: {draft:?}"));

    g.stood("9", s.glance(cx));
    // 10. What the call is told after its end: the recognizer's last words and the voice heard back, the voice that says it is done, the agent that works on. None of it is anybody's.
    let (late_voice, mics, said) = (s.voice.borrow().said.last().map(|said| said.0), s.mic.borrow().opened.len(), s.voice.borrow().said.len());
    if let Some(open) = open {
        s.mic.borrow_mut().events.push(MicEvent::Heard(open, Heard::Said("and one more thing".into())));
        s.mic.borrow_mut().events.push(MicEvent::Heard(open, Heard::Said(SECOND_REPLY.into())));
    }
    if let Some(late_voice) = late_voice {
        s.voice.borrow_mut().ended.push((late_voice, Spoke::Finished));
    }
    s.agent_says(cx, PANE, fixtures::turn_of(agent, "and one more thing", "Late."));
    s.at(cx, left_at + 400);
    s.at(cx, left_at + 500);
    g.same((spoken().len(), s.voice.borrow().said.len(), s.mic.borrow().opened.len()), (2, said, mics), "10. a call that is over sends nothing, says nothing and listens to nothing");

    g.stood("10", s.glance(cx));
    // 11. The next call, in the same Thread and the same way: it is a call of its own, it is not told what the first was late with, and its phrase goes once.
    s.asks_at_the_composer(cx, left_at + 600, true);
    g.same(s.standing(cx).map(|call| call.phase), Some(Phase::Listening), "11. the next call listens from its first moment");
    g.holds(s.standing(cx).map(|call| call.call) != first_call, "11. it is another call");
    g.same(s.mic.borrow().opened.len(), mics + 1, "11. one microphone was opened for it");
    s.beats_until(cx, left_at + 700, left_at + 900);
    g.same(s.standing(cx).map(|call| call.phase), Some(Phase::Listening), "11. what the first call was late with changed nothing");
    g.same((spoken().len(), s.voice.borrow().said.len()), (2, said), "11. nothing was sent or said for it");
    g.same(s.strip_stage(cx), Some(Phase::Listening), "11. the strip says what this call does, and not what the one before it did");
    let went3 = s.speaks_free(cx, left_at + 1000, &THIRD_AS_HEARD, THIRD, left_at + 40_000);
    g.same(spoken(), vec![FIRST.to_string(), SECOND.to_string(), THIRD.to_string()], "11. its phrase went once");
    g.holds(s.line_hears_the_words(cx), "11. the Thread was handed the phrase and is followed");
    s.at(cx, went3 + 300);
    s.agent_says(cx, PANE, fixtures::turn_of(agent, THIRD, THIRD_REPLY));
    s.at(cx, went3 + 600);
    g.same(s.heard_aloud(), vec![REPLY.to_string(), SECOND_REPLY.to_string(), THIRD_REPLY.to_string()], "11. its reply is read once");
    let rows = s.rows(cx, PANE);
    g.same(s.text_button_row(cx), row_of(&rows, THIRD), "11. its text button goes to its own first words and never to the call before it");
    s.press(cx, went3 + 1500, CallPanelEvent::End);

    g.stood("11", s.glance(cx));
    // 12. Both lines stand, each to its own first phrase, and every message went to the Thread of the call and to no other.
    let rows = s.rows(cx, PANE);
    let (first, third) = (row_of(&rows, FIRST), row_of(&rows, THIRD));
    g.same(counts(&s, cx), vec![2, 1], "12. each call counts its own messages");
    g.same(way_back_of(&s, cx), vec![(first, first, first), (third, third, third)], "12. each line goes back to the first phrase of its own call");
    let told = messages_told();
    g.same(told.iter().map(|(_, text)| text.as_str()).collect::<Vec<_>>(), vec![FIRST, SECOND, THIRD], "12. three messages, once each");
    g.holds(told.iter().all(|(session, _)| session.as_deref() == Some(mine.as_str())), &format!("12. every one went to the Thread of the call: {told:?}"));
    g.holds(told.iter().all(|(session, _)| session.as_deref() != Some(theirs.as_str())), "12. none went to the other Thread");
    g.same((s.stops_told(), s.answers_told()), (0, 0), "12. the agent was never stopped or answered by the conversation");
    g.stood("12", s.glance(cx));
    g.end();
}

#[gpui_kit::test]
fn a_hands_free_call_goes_from_the_composer_through_a_shared_window_to_its_line_with_claude_code(cx: &mut TestAppContext) {
    the_whole_path(cx, AGENTS[0].0, AGENTS[0].1);
}

#[gpui_kit::test]
fn a_hands_free_call_goes_from_the_composer_through_a_shared_window_to_its_line_with_codex(cx: &mut TestAppContext) {
    the_whole_path(cx, AGENTS[1].0, AGENTS[1].1);
}

#[gpui_kit::test]
fn a_hands_free_call_goes_from_the_composer_through_a_shared_window_to_its_line_with_omp(cx: &mut TestAppContext) {
    the_whole_path(cx, AGENTS[2].0, AGENTS[2].1);
}

#[gpui_kit::test]
fn a_call_ended_while_its_reply_is_read_and_begun_again_at_once_is_not_told_what_the_first_was_late_with(cx: &mut TestAppContext) {
    let s = scene(cx, "Codex", true);
    let _config = ScratchConfig::held();
    let mut g = Gaps::of("Codex");
    s.asks_at_the_composer(cx, 0, true);
    let first_capture = s.mic.borrow().opened.last().copied();
    let went = s.speaks_free(cx, 500, &[(200, WORDS)], WORDS, 30_000);
    g.holds(s.line_hears_the_words(cx), "the Thread was handed the words and is followed");
    s.at(cx, went + 200);
    s.a_turn(cx, Agent::Codex, WORDS, REPLY);
    s.at(cx, went + 500);
    g.same(s.standing(cx).map(|call| call.phase), Some(Phase::Speaking), "the reply is being said");
    let voice = s.voice.borrow().said.last().map(|said| said.0);

    // The person ends the call over the reply and asks for another at once, in the same way.
    s.press(cx, went + 700, CallPanelEvent::End);
    g.holds(voice.is_some_and(|voice| s.voice.borrow().stopped.contains(&voice)), "the end cuts the voice");
    g.same(s.seat_is(cx), None, "the call is over");
    s.asks_at_the_composer(cx, went + 800, true);
    g.same(s.standing(cx).map(|call| call.phase), Some(Phase::Listening), "the next call listens from its first moment");
    let (opened, said) = (s.mic.borrow().opened.len(), s.voice.borrow().said.len());

    // The voice of the first call says that it is done, and its recognizer is late with its last words and with the reply as it heard it back: no news for the call that is on.
    if let Some(voice) = voice {
        s.voice.borrow_mut().ended.push((voice, Spoke::Finished));
    }
    if let Some(first_capture) = first_capture {
        s.mic.borrow_mut().events.push(MicEvent::Heard(first_capture, Heard::Said(REPLY.into())));
        s.mic.borrow_mut().events.push(MicEvent::Heard(first_capture, Heard::Said(WORDS.into())));
    }
    s.beats_until(cx, went + 900, went + 1200);
    g.same(s.standing(cx).map(|call| call.phase), Some(Phase::Listening), "the call that is on is still listening");
    g.same((spoken(), s.mic.borrow().opened.len(), s.voice.borrow().said.len()), (vec![WORDS.to_string()], opened, said), "nothing was sent, read or opened for what was late");
    g.same(s.strip_stage(cx), Some(Phase::Listening), "the strip says what the call that is on does");

    // Its own phrase goes once, and the one line that it leaves counts that one message only.
    let went2 = s.speaks_free(cx, went + 1500, &SECOND_AS_HEARD, SECOND, went + 40_000);
    g.same(spoken(), vec![WORDS.to_string(), SECOND.to_string()], "the phrase of the next call went once");
    g.holds(s.line_hears_the_words(cx), "the Thread was handed the phrase and is followed");
    s.at(cx, went2 + 300);
    s.a_turn(cx, Agent::Codex, SECOND, SECOND_REPLY);
    s.at(cx, went2 + 600);
    g.same(s.heard_aloud(), vec![REPLY.to_string(), SECOND_REPLY.to_string()], "the reply of the next call is read once");
    s.press(cx, went2 + 900, CallPanelEvent::End);
    g.same(counts(&s, cx), vec![1, 1], "each call left a line that counts its own message");
    g.end();
}

#[gpui_kit::test]
fn a_phrase_that_waits_to_go_when_the_call_ends_is_never_sent_by_the_call_that_follows(cx: &mut TestAppContext) {
    let s = scene(cx, "Claude Code", true);
    let _config = ScratchConfig::held();
    let mut g = Gaps::of("Claude Code");
    s.asks_at_the_composer(cx, 0, true);
    let first_capture = s.mic.borrow().opened.last().copied();
    s.hears(WORDS);
    s.beats_until(cx, 100, 2000);
    g.same(s.standing(cx).map(|call| call.phase), Some(Phase::Pending), "the phrase waits to go, with the time to cancel it");

    // The person ends the call and asks for another in the same Thread: the phrase that waited is nobody's, whenever its time was to come, and whatever the recognizer says of it late.
    s.press(cx, 2200, CallPanelEvent::End);
    g.same(s.seat_is(cx), None, "the call is over");
    s.asks_at_the_composer(cx, 2300, true);
    g.same(s.standing(cx).map(|call| call.phase), Some(Phase::Listening), "the next call listens from its first moment");
    if let Some(capture) = first_capture {
        s.mic.borrow_mut().events.push(MicEvent::Heard(capture, Heard::Said(WORDS.into())));
    }
    s.beats_until(cx, 2400, 9000);
    g.same(spoken(), Vec::<String>::new(), "what waited to go when the call ended was not sent by it, nor by the one after it");
    g.same(s.standing(cx).map(|call| call.phase), Some(Phase::Listening), "the next call goes on listening");

    // The next call's own phrase goes once.
    let went = s.speaks_free(cx, 9100, &SECOND_AS_HEARD, SECOND, 49_000);
    g.same(spoken(), vec![SECOND.to_string()], "its phrase went once");
    g.holds(s.line_hears_the_words(cx), "the Thread was handed the phrase and is followed");
    s.press(cx, went + 500, CallPanelEvent::End);
    g.same(s.ended_in(cx, PANE).last().map(|ended| ended.messages), Some(1), "the line of the last call counts its one message");
    g.end();
}

#[gpui_kit::test]
fn a_message_that_the_line_answers_after_its_call_ended_is_not_taken_for_the_next_calls(cx: &mut TestAppContext) {
    let s = scene(cx, "Codex", true);
    let _config = ScratchConfig::held();
    let mut g = Gaps::of("Codex");
    s.asks_at_the_composer(cx, 0, true);
    let went = s.speaks_free(cx, 500, &[(200, WORDS)], WORDS, 30_000);
    let old = s.followed(cx);
    g.holds(old.is_some(), "the Thread was handed the words and is followed");

    // The person ends the call before the line has said what became of the message, and asks for another: its phrase goes, and is a message of its own.
    s.press(cx, went + 300, CallPanelEvent::End);
    s.asks_at_the_composer(cx, went + 600, true);
    let went2 = s.speaks_free(cx, went + 800, &SECOND_AS_HEARD, SECOND, went + 40_000);
    g.same(spoken(), vec![WORDS.to_string(), SECOND.to_string()], "the phrase of the next call went once");
    let new = s.followed(cx);
    g.holds(new.is_some() && new != old, "the second phrase is followed as a message of its own");

    // Late, the line says that the first message never left: it was the first call's, and the second is not refused for it.
    if let Some(old) = old {
        s.o.shell.update(cx, |shell, cx| {
            let terminal = shell.local().read(cx).terminal_of(PANE).expect("the pane is there");
            terminal.update(cx, |terminal, cx| terminal.hears_the_line_say(old, Outcome::NotSent, cx));
        });
        cx.run_until_parked();
    }
    s.beats_until(cx, went2 + 100, went2 + 400);
    g.same(s.standing(cx).map(|call| call.phase), Some(Phase::Sending), "what the line said of the first message is no word about the second");
    g.holds(s.followed(cx).is_some(), "the second message is still waited for");
    g.holds(s.line_hears_the_words(cx), "the line then says that it took the second");
    s.at(cx, went2 + 700);
    g.same(s.standing(cx).map(|call| call.phase), Some(Phase::Waiting), "the agent is at work on it");
    s.a_turn(cx, Agent::Codex, SECOND, SECOND_REPLY);
    s.at(cx, went2 + 1000);
    g.same(s.heard_aloud(), vec![SECOND_REPLY.to_string()], "its reply is read once");
    s.press(cx, went2 + 1300, CallPanelEvent::End);
    g.same(counts(&s, cx), vec![1, 1], "each call counts its one message");
    g.end();
}
