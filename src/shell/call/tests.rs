//! The window around a spoken conversation, with the turns of the three agents told as each adapter tells them. The microphone and the voice are stand-ins that say what they were asked and
//! hear what the test says; the clock is the test's, so that a conversation is told exactly the instant the test chooses. Nothing is heard, said aloud, asked of the system, sent to an agent
//! or run: the panes are stand-ins whose programs tell what an agent tells.

use super::super::settings_window_tests::{Opened, ask, bring_the_first_window_forward, opened};
use super::*;
use crate::chat::{Event, Input};
use crate::chat_ui::{ChatView, forget_spoken, spoken};
use crate::speech::Heard;
use crate::voice::turns::tests::fixtures::{self, MicState, VoiceState};
use crate::voice::turns::{Agent, End, MicEvent, Pause, Spoke};
use gpui_kit::TestAppContext;
use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::atomic::{AtomicU32, Ordering};

/// The Thread that a conversation is held with, and another that it is not.
const PANE: PaneId = 61;
const OTHER: PaneId = 62;
/// What the person says, and what the agent answers in two sentences, which each adapter tells in the pieces that are its own.
const WORDS: &str = "run the tests";
const REPLY: &str = "The suite is green. Two files changed.";
const AGENTS: [(&str, Agent); 3] = [("Claude Code", Agent::Claude), ("Codex", Agent::Codex), ("omp", Agent::Omp)];

/// The session that the stand-in of `who` names for Thread `n`. A Thread is tied to its assistant by this name, and a conversation may be made only of the characters
/// that `assistants::binding::plain` lets through, so the name of the agent goes in as letters and digits (the session for `Claude Code` has no space in it). The same call makes the
/// session that a test expects, so that the two cannot part.
fn synthetic_session(who: &str, n: u32) -> String {
    let agent: String = who.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect();
    format!("voice-call-{agent}-{n}")
}

fn hello(who: &str, n: u32) -> Event {
    Event::Hello { who: who.into(), cwd: format!("/w/voice-call/{n}"), ready: true, session: Some(synthetic_session(who, n)) }
}

/// A window with a Thread in it, stand-ins for the devices, and the time the test chooses.
struct Scene {
    o: Opened,
    mic: Rc<RefCell<MicState>>,
    voice: Rc<RefCell<VoiceState>>,
    now: Rc<Cell<Instant>>,
    t0: Instant,
    folder: PathBuf,
    who: String,
    number: u32,
    _link: Box<dyn std::any::Any>,
}

/// The window has a Thread of `who` in pane `PANE`, is in front, and a conversation that begins in it finds the stand-ins and no other. `intro_seen`: the explanation of the first
/// conversation was read before, as it is for every one that comes after it.
fn scene(cx: &mut TestAppContext, who: &str, intro_seen: bool) -> Scene {
    static NUMBER: AtomicU32 = AtomicU32::new(1);
    let number = NUMBER.fetch_add(1, Ordering::Relaxed);
    forget_spoken();
    ChatView::forget_told();
    let link: Box<dyn std::any::Any> = Box::new(crate::terminal::pretend_link_up());
    let o = opened(cx);
    bring_the_first_window_forward(cx, &o);
    let folder = crate::testkit::scratch::fresh("voice-call");
    if intro_seen {
        call::mark_intro_seen_in(&folder);
    }
    let (turns, mic, voice) = fixtures::devices();
    let t0 = Instant::now();
    let now = Rc::new(Cell::new(t0));
    o.shell.update(cx, |shell, _| {
        shell.talk.devices = Some(turns);
        shell.talk.folder = Some(folder.clone());
        shell.talk.clock = Some(now.clone());
    });
    let scene = Scene { o, mic, voice, now, t0, folder, who: who.to_string(), number, _link: link };
    scene.thread(cx, PANE);
    scene
}

impl Scene {
    /// A Thread of the same agent in `pane`, in a tab of its own.
    fn thread(&self, cx: &mut TestAppContext, pane: PaneId) {
        let events = [Event::Reset, hello(&self.who, self.number * 10 + pane)];
        ask(cx, &self.o, move |shell, window, cx| {
            shell.local().update(cx, |workspace, cx| workspace.thread_for_test(pane, &events, window, cx));
        });
    }

    fn set_time(&self, ms: u64) {
        self.now.set(self.t0 + Duration::from_millis(ms));
    }

    /// The person asked at the microphone's menu, which is the Thread's own: the Thread is in front.
    fn begin(&self, cx: &mut TestAppContext, hands_free: bool) {
        self.set_time(0);
        self.go_to(cx, PANE);
        ask(cx, &self.o, move |shell, window, cx| {
            let workspace = shell.local();
            shell.begin_call(&workspace, PANE, hands_free, window, cx);
        });
    }

    /// The person goes to the Thread of `pane`: its tab is in front and the keyboard is in it.
    fn go_to(&self, cx: &mut TestAppContext, pane: PaneId) {
        ask(cx, &self.o, move |shell, window, cx| {
            shell.local().update(cx, |workspace, cx| {
                workspace.voice_show(pane, window, cx);
            })
        });
    }

    /// What the Thread of `pane` was given to show of the conversation, if anything.
    fn strip_in(&self, cx: &mut TestAppContext, pane: PaneId) -> Option<Model> {
        self.o.shell.read_with(cx, |shell, cx| {
            let chat = shell.local().read(cx).voice_chat_to_stop(pane)?;
            chat.read(cx).call().cloned()
        })
    }

    /// Time goes on to `ms`, and the window looks after the conversation as it does at each beat.
    fn at(&self, cx: &mut TestAppContext, ms: u64) {
        self.set_time(ms);
        ask(cx, &self.o, |shell, window, cx| {
            let now = shell.call_clock();
            shell.call_tick_at(now, window, cx);
        });
    }

    /// The person presses something on the panel.
    fn press(&self, cx: &mut TestAppContext, ms: u64, event: CallPanelEvent) {
        self.set_time(ms);
        ask(cx, &self.o, move |shell, window, cx| shell.call_panel_does(&event, window, cx));
    }

    /// The key of dictation goes down or comes up, which is the person's turn to talk while a conversation has it.
    fn key(&self, cx: &mut TestAppContext, ms: u64, down: bool) {
        self.set_time(ms);
        ask(cx, &self.o, move |shell, window, cx| shell.voice_key(down, window, cx));
    }

    /// The recognizer of the capture that was opened last hears these words so far.
    fn hears(&self, words: &str) {
        let id = self.mic.borrow().last();
        self.mic.borrow_mut().events.push(MicEvent::Heard(id, Heard::Words(words.to_string())));
    }

    /// The same recognizer says its last words.
    fn said(&self, words: &str) {
        let id = self.mic.borrow().last();
        self.mic.borrow_mut().events.push(MicEvent::Heard(id, Heard::Said(words.to_string())));
    }

    /// The key is held from `from` to `to`, and the recognizer hears `words` and says them when it is asked for its last. Whatever was handed to the Thread is in `spoken()` after it.
    fn talk(&self, cx: &mut TestAppContext, from: u64, to: u64, words: &str) {
        self.key(cx, from, true);
        self.hears(words);
        self.at(cx, from + 400);
        self.key(cx, to, false);
        self.said(words);
        self.at(cx, to + 100);
    }

    /// What the program of the pane tells.
    fn agent_says(&self, cx: &mut TestAppContext, pane: PaneId, events: Vec<Event>) {
        self.o.shell.update(cx, |shell, cx| {
            let terminal = shell.local().read(cx).terminal_of(pane).expect("the pane is there");
            terminal.update(cx, |terminal, cx| {
                terminal.hears(&events, cx);
                cx.notify();
            });
        });
        cx.run_until_parked();
    }

    /// The message that the Thread was handed and has not yet said what became of.
    fn followed(&self, cx: &mut TestAppContext) -> Option<Attempt> {
        self.o.shell.read_with(cx, |shell, _| shell.talk.seat.as_ref().and_then(|seat| seat.followed.as_ref().map(|followed| followed.attempt)))
    }

    /// The line says what became of the message that the conversation gave it.
    fn line_says(&self, cx: &mut TestAppContext, outcome: Outcome) {
        let attempt = self.followed(cx).expect("words were handed to the Thread");
        self.o.shell.update(cx, |shell, cx| {
            let terminal = shell.local().read(cx).terminal_of(PANE).expect("the pane is there");
            terminal.update(cx, |terminal, cx| terminal.hears_the_line_say(attempt, outcome, cx));
        });
        cx.run_until_parked();
    }

    fn snapshot(&self, cx: &mut TestAppContext) -> Snapshot {
        self.o.shell.read_with(cx, |shell, _| shell.call_snapshot()).expect("a conversation is going")
    }

    fn phase(&self, cx: &mut TestAppContext) -> Phase {
        self.snapshot(cx).phase
    }

    fn model(&self, cx: &mut TestAppContext) -> Model {
        self.o.shell.read_with(cx, |shell, _| shell.call_panel_model()).expect("the panel was given what it draws")
    }

    fn seat_is(&self, cx: &mut TestAppContext) -> Option<PaneId> {
        self.o.shell.read_with(cx, |shell, _| shell.talk.seat.as_ref().map(|seat| seat.pane))
    }

    /// A question or a permission waits in the Thread for the person.
    fn an_ask_waits(&self, cx: &mut TestAppContext, pane: PaneId) -> bool {
        self.o.shell.read_with(cx, |shell, cx| {
            shell.local().read(cx).terminal_of(pane).is_some_and(|terminal| terminal.read(cx).chat().is_some_and(|log| log.asked().is_some()))
        })
    }

    /// The voice has said all that it was given.
    fn voice_ends(&self, cx: &mut TestAppContext, ms: u64) {
        let id = self.voice.borrow().last();
        self.voice.borrow_mut().ended.push((id, Spoke::Finished));
        self.at(cx, ms);
    }

    /// A turn of the agent, whole, to the pane: what its adapter tells for these words.
    fn a_turn(&self, cx: &mut TestAppContext, agent: Agent, asked: &str, reply: &str) {
        self.agent_says(cx, PANE, fixtures::turn_of(agent, asked, reply));
    }

    /// How many times the Thread was told to stop what it does.
    fn stops_told(&self) -> usize {
        ChatView::said_so().iter().filter(|input| matches!(input, Input::Cancel)).count()
    }

    /// What the Thread was told in answer to a question, or a word for one: nothing of the sort is ever said by a conversation.
    fn answers_told(&self) -> usize {
        ChatView::said_so().iter().filter(|input| matches!(input, Input::Answer { .. } | Input::Pick { .. } | Input::Reply { .. })).count()
    }
}

// ---- a whole turn, with each of the three agents ------------------------------------------------------------------------------------------------

/// The key is held and let go, the words go to the Thread once, the Thread takes them, the agent works and answers in its own pieces, and the answer is said aloud once, in full. After it
/// the microphone is not opened again by itself.
fn a_whole_turn(cx: &mut TestAppContext, who: &str, agent: Agent) {
    let s = scene(cx, who, true);
    assert!(s.o.shell.read_with(cx, |shell, cx| shell.local().read(cx).voice_target(PANE, cx).is_ok()), "{who}: the Thread can be talked with");
    s.begin(cx, false);
    assert!(s.mic.borrow().opened.is_empty() && s.mic.borrow().asked == 0, "{who}: beginning a conversation opens nothing and asks the system for nothing");
    assert_eq!(s.phase(cx), Phase::Idle, "{who}");
    s.talk(cx, 1000, 2500, WORDS);
    assert_eq!(spoken(), vec![WORDS.to_string()], "{who}: what was said went to the Thread, once");
    assert_eq!(s.phase(cx), Phase::Sending, "{who}: the line has not yet said that it took them");
    s.line_says(cx, Outcome::Heard);
    s.at(cx, 2700);
    assert_eq!(s.phase(cx), Phase::Waiting, "{who}: the agent is at work");
    s.a_turn(cx, agent, WORDS, REPLY);
    s.at(cx, 3000);
    assert_eq!(s.phase(cx), Phase::Speaking, "{who}");
    assert_eq!(s.voice.borrow().said.len(), 1, "{who}: the answer is said once");
    assert_eq!(s.voice.borrow().said[0].1, REPLY, "{who}: and it is the answer of the agent, all of it, and nothing of its work");
    // Beats that come while it is said say nothing more, and send nothing.
    s.at(cx, 3500);
    s.at(cx, 4000);
    assert_eq!(s.voice.borrow().said.len(), 1, "{who}");
    s.voice_ends(cx, 9000);
    assert_eq!(s.phase(cx), Phase::Idle, "{who}: it is the person's turn, and the microphone is shut");
    s.at(cx, 20_000);
    assert_eq!(s.mic.borrow().opened.len(), 1, "{who}: push to talk does not listen again by itself");
    assert_eq!(spoken().len(), 1, "{who}: one message in all");
    let told = ChatView::said_so();
    assert!(matches!(told.as_slice(), [Input::Say { text, files }] if text == WORDS && files.is_empty()), "{who}: the Thread was told these words and nothing else: {told:?}");
}

#[gpui_kit::test]
fn a_turn_with_claude_code_goes_out_once_and_its_answer_is_said_once(cx: &mut TestAppContext) {
    a_whole_turn(cx, AGENTS[0].0, AGENTS[0].1);
}

#[gpui_kit::test]
fn a_turn_with_codex_goes_out_once_and_its_answer_is_said_once(cx: &mut TestAppContext) {
    a_whole_turn(cx, AGENTS[1].0, AGENTS[1].1);
}

#[gpui_kit::test]
fn a_turn_with_omp_goes_out_once_and_its_answer_is_said_once(cx: &mut TestAppContext) {
    a_whole_turn(cx, AGENTS[2].0, AGENTS[2].1);
}

#[gpui_kit::test]
fn the_strip_tells_the_agent_and_the_thread_it_is_tied_to_stands_in_that_thread_only_and_goes_with_the_end(cx: &mut TestAppContext) {
    let s = scene(cx, "Codex", true);
    s.thread(cx, OTHER);
    s.begin(cx, false);
    let model = s.model(cx);
    assert!(!model.agent.is_empty(), "the agent is named");
    assert!(!model.thread.is_empty(), "the Thread is named");
    assert!(model.computer.is_empty(), "it runs on this Mac");
    assert_eq!(s.strip_in(cx, PANE).as_ref(), Some(&model), "the Thread of the conversation was given what it draws");
    assert_eq!(s.strip_in(cx, OTHER), None, "and no other Thread was");
    s.press(cx, 500, CallPanelEvent::End);
    assert_eq!(s.strip_in(cx, PANE), None, "the strip went with the end");
    assert_eq!(s.seat_is(cx), None);
}

// ---- the first conversation, and one that cannot be held -------------------------------------------------------------------------------------------

#[gpui_kit::test]
fn the_first_conversation_says_what_it_does_with_the_voice_before_any_microphone_is_asked_for(cx: &mut TestAppContext) {
    let s = scene(cx, "Claude Code", false);
    s.begin(cx, false);
    assert!(matches!(s.model(cx).what, What::Intro { .. }), "the explanation comes first");
    assert!(!call::intro_seen_in(&s.folder), "it is not marked as read until it was");
    // Nothing that is pressed while it is up begins a talk.
    s.press(cx, 100, CallPanelEvent::TalkDown);
    s.press(cx, 200, CallPanelEvent::TalkUp);
    assert!(s.mic.borrow().opened.is_empty() && s.mic.borrow().asked == 0, "no microphone was opened or asked for");
    s.press(cx, 300, CallPanelEvent::Begin);
    assert!(call::intro_seen_in(&s.folder), "it was read once");
    assert!(matches!(s.model(cx).what, What::Call { .. }), "the conversation is on");
    assert!(s.mic.borrow().opened.is_empty() && s.mic.borrow().asked == 0, "the answer to the explanation does not listen either");
    s.press(cx, 400, CallPanelEvent::End);
    // The next one does not explain again.
    s.begin(cx, false);
    assert!(matches!(s.model(cx).what, What::Call { .. }), "no explanation the second time");
}

#[gpui_kit::test]
fn not_now_on_the_first_explanation_ends_it_and_it_comes_again(cx: &mut TestAppContext) {
    let s = scene(cx, "Claude Code", false);
    s.begin(cx, false);
    s.press(cx, 100, CallPanelEvent::NotNow);
    assert_eq!(s.seat_is(cx), None, "nothing is held");
    assert!(!call::intro_seen_in(&s.folder), "it was not read");
    s.begin(cx, false);
    assert!(matches!(s.model(cx).what, What::Intro { .. }), "it is shown again");
    assert!(s.mic.borrow().opened.is_empty() && s.mic.borrow().asked == 0);
}

#[gpui_kit::test]
fn a_thread_of_an_agent_that_has_no_conversation_is_told_so_and_nothing_begins(cx: &mut TestAppContext) {
    let s = scene(cx, "Gemini CLI", true);
    s.begin(cx, false);
    assert_eq!(s.seat_is(cx), None, "no conversation was begun");
    assert!(s.o.shell.read_with(cx, |shell, _| shell.talk.turns.is_none()), "no devices were taken");
    let said = s.o.shell.read_with(cx, |shell, cx| shell.local().read(cx).notice_text_for_test());
    assert!(said.is_some_and(|text| text.contains("Gemini CLI")), "the person is told, with the name of the agent");
    assert!(s.mic.borrow().opened.is_empty() && s.mic.borrow().asked == 0);
}

// ---- dictation, and the Thread that the conversation is tied to --------------------------------------------------------------------------------------

#[gpui_kit::test]
fn dictation_is_not_begun_beside_a_conversation_and_the_key_is_the_conversations(cx: &mut TestAppContext) {
    let s = scene(cx, "Claude Code", true);
    s.begin(cx, false);
    // A tap on `Dictate` is refused while the conversation has the key.
    ask(cx, &s.o, |shell, window, cx| shell.command(Command::Dictate, window, cx));
    assert_eq!(s.phase(cx), Phase::Idle);
    assert!(s.o.shell.read_with(cx, |shell, _| !shell.voice.has_the_microphone() && !shell.voice.listening()), "dictation was not begun");
    assert!(s.mic.borrow().opened.is_empty());
    // The key held is the person's turn to talk in the conversation, and not a dictation.
    s.key(cx, 1000, true);
    assert_eq!(s.phase(cx), Phase::Listening);
    assert!(s.o.shell.read_with(cx, |shell, _| !shell.voice.has_the_microphone()), "dictation does not have the microphone");
    assert_eq!(s.mic.borrow().opened.len(), 1);
    s.key(cx, 1050, false);
    assert_eq!(s.phase(cx), Phase::Idle, "a key let go at once is a tap and no speech");
    assert!(spoken().is_empty());
}

#[gpui_kit::test]
fn another_thread_in_front_does_not_take_the_conversation_and_listens_to_nothing_while_it_is_there(cx: &mut TestAppContext) {
    let s = scene(cx, "Claude Code", true);
    s.thread(cx, OTHER);
    s.begin(cx, false);
    // The person goes to the other Thread: the conversation stays where it began, and the microphone is not opened for a key that is held where the strip is not in front.
    s.go_to(cx, OTHER);
    s.at(cx, 200);
    assert_eq!(s.seat_is(cx), Some(PANE), "it is not moved to the Thread in front");
    assert_eq!(s.strip_in(cx, OTHER), None, "the Thread in front is shown nothing of it");
    s.key(cx, 300, true);
    s.key(cx, 400, false);
    assert!(s.mic.borrow().opened.is_empty(), "nothing is listened to where the person cannot see that it is");
    // The agent of the other Thread answers a whole turn: the conversation never heard of it.
    s.agent_says(cx, OTHER, fixtures::claude_turn("tell me more", "Another answer."));
    s.at(cx, 600);
    assert!(s.voice.borrow().said.is_empty(), "nothing of another Thread is said");
    // Back at its Thread, what is said goes to the Thread it is tied to.
    s.go_to(cx, PANE);
    s.at(cx, 900);
    s.talk(cx, 1500, 3000, WORDS);
    let by_threads = ChatView::said_by_threads();
    let session = synthetic_session("Claude Code", s.number * 10 + PANE);
    assert!(
        matches!(by_threads.as_slice(), [(Some(of), Input::Say { text, .. })] if *of == session && text == WORDS),
        "the words went to the Thread of the conversation: {by_threads:?}"
    );
    assert_eq!(s.seat_is(cx), Some(PANE));
}

#[gpui_kit::test]
fn a_hands_free_conversation_whose_thread_is_left_stands_still_until_the_person_is_back_and_resumes_it(cx: &mut TestAppContext) {
    let s = scene(cx, "Codex", true);
    s.thread(cx, OTHER);
    s.begin(cx, true);
    s.press(cx, 1000, CallPanelEvent::Listen);
    let id = s.mic.borrow().last();
    s.go_to(cx, OTHER);
    s.at(cx, 1200);
    assert_eq!(s.phase(cx), Phase::Paused(Pause::Inactive), "it stands still while its Thread is not in front");
    assert!(s.mic.borrow().cancelled.contains(&id), "and lets go of the microphone");
    s.go_to(cx, PANE);
    s.at(cx, 1400);
    assert_eq!(s.phase(cx), Phase::Paused(Pause::Inactive), "it does not go on by itself");
    assert_eq!(s.mic.borrow().opened.len(), 1);
    s.press(cx, 1500, CallPanelEvent::Resume);
    s.at(cx, 1700);
    assert_eq!(s.phase(cx), Phase::Listening, "the person resumed it");
}

// ---- what waits on the screen is answered on the screen -------------------------------------------------------------------------------------------

/// The agent asks for leave and the person holds the key: nothing is listened for, nothing is sent, and the question is not answered by anything that is said.
fn a_permission_waits(cx: &mut TestAppContext, who: &str) {
    let s = scene(cx, who, true);
    s.begin(cx, false);
    s.agent_says(cx, PANE, vec![Event::Started, fixtures::ask(7)]);
    s.at(cx, 1000);
    assert!(s.snapshot(cx).ask_waits, "{who}: the conversation knows that a question waits on the screen");
    // The key is held: nothing is listened for, because nothing that is said could go.
    s.key(cx, 1500, true);
    s.key(cx, 2500, false);
    assert!(s.mic.borrow().opened.is_empty(), "{who}: the microphone was not opened over a question that waits");
    assert!(spoken().is_empty(), "{who}");
    assert_eq!(s.answers_told(), 0, "{who}: nothing answered it");
    assert!(s.an_ask_waits(cx, PANE), "{who}: it waits for the person");
}

#[gpui_kit::test]
fn a_permission_that_waits_is_never_answered_by_what_is_said_to_claude_code(cx: &mut TestAppContext) {
    a_permission_waits(cx, AGENTS[0].0);
}

#[gpui_kit::test]
fn a_permission_that_waits_is_never_answered_by_what_is_said_to_codex(cx: &mut TestAppContext) {
    a_permission_waits(cx, AGENTS[1].0);
}

#[gpui_kit::test]
fn a_permission_that_waits_is_never_answered_by_what_is_said_to_omp(cx: &mut TestAppContext) {
    a_permission_waits(cx, AGENTS[2].0);
}

#[gpui_kit::test]
fn a_yes_said_while_a_permission_is_asked_is_kept_and_not_sent_even_when_it_is_sent_again(cx: &mut TestAppContext) {
    let s = scene(cx, "Codex", true);
    s.begin(cx, false);
    s.key(cx, 1000, true);
    s.hears("yes allow it");
    s.at(cx, 1200);
    // The agent asks while the person is talking.
    s.agent_says(cx, PANE, vec![Event::Started, fixtures::ask(8)]);
    s.at(cx, 1600);
    s.key(cx, 2000, false);
    s.said("yes allow it");
    s.at(cx, 2100);
    assert!(spoken().is_empty(), "the words did not go");
    assert_eq!(s.answers_told(), 0, "and the permission was not answered");
    assert!(s.an_ask_waits(cx, PANE), "it still waits for the person");
    assert!(s.snapshot(cx).kept.is_some(), "the words are kept for the person");
    s.press(cx, 2500, CallPanelEvent::Resend);
    assert!(spoken().is_empty(), "sent again, they still do not go while the question waits");
    assert_eq!(s.answers_told(), 0);
    assert!(s.an_ask_waits(cx, PANE));
}

#[gpui_kit::test]
fn words_that_the_thread_cannot_take_stay_with_the_person_and_go_once_when_they_are_sent_again(cx: &mut TestAppContext) {
    let s = scene(cx, "Claude Code", true);
    s.begin(cx, false);
    s.key(cx, 1000, true);
    s.hears(WORDS);
    s.at(cx, 1400);
    // The agent starts work of its own while the person talks.
    s.agent_says(cx, PANE, vec![Event::Started, Event::Working { doing: Some("thinking".into()), secs: 0 }]);
    s.at(cx, 1700);
    s.key(cx, 2000, false);
    s.said(WORDS);
    s.at(cx, 2100);
    assert!(spoken().is_empty(), "the words did not go to an agent at work");
    let kept = s.snapshot(cx).kept;
    assert!(kept.is_some_and(|kept| kept.text == WORDS), "they are kept, as they were said");
    assert!(matches!(s.model(cx).what, What::Call { ref snapshot, .. } if snapshot.kept.is_some()), "and the panel offers them again");
    // The agent is done; the person sends them again, which is a message of its own and goes once.
    s.agent_says(cx, PANE, vec![fixtures::done(crate::chat::How::Fine)]);
    s.at(cx, 3000);
    s.press(cx, 3100, CallPanelEvent::Resend);
    assert_eq!(spoken(), vec![WORDS.to_string()], "sent once");
    s.press(cx, 3200, CallPanelEvent::Resend);
    s.at(cx, 3500);
    assert_eq!(spoken().len(), 1, "a second press of it sends nothing: nothing is kept any more");
}

#[gpui_kit::test]
fn kept_words_that_the_person_lets_go_are_gone_and_never_sent(cx: &mut TestAppContext) {
    let s = scene(cx, "Claude Code", true);
    s.begin(cx, false);
    s.key(cx, 1000, true);
    s.hears(WORDS);
    s.at(cx, 1400);
    s.agent_says(cx, PANE, vec![Event::Started, Event::Working { doing: None, secs: 0 }]);
    s.at(cx, 1700);
    s.key(cx, 2000, false);
    s.said(WORDS);
    s.at(cx, 2100);
    assert!(s.snapshot(cx).kept.is_some());
    s.press(cx, 2200, CallPanelEvent::Discard);
    assert!(s.snapshot(cx).kept.is_none());
    s.agent_says(cx, PANE, vec![fixtures::done(crate::chat::How::Fine)]);
    s.at(cx, 6000);
    assert!(spoken().is_empty(), "nothing goes after the person let the words go");
}

// ---- a different run of the agent, a closed Thread, a window that is left ----------------------------------------------------------------------------

/// The agent's program ends while its answer is waited for, and a new one in the pane tells the same words and an answer: that answer is not said, the words are not sent again, and
/// nothing comes back by itself.
fn another_run(cx: &mut TestAppContext, who: &str, agent: Agent) {
    let s = scene(cx, who, true);
    s.begin(cx, false);
    s.talk(cx, 1000, 2500, WORDS);
    s.line_says(cx, Outcome::Heard);
    s.at(cx, 2700);
    assert_eq!(s.phase(cx), Phase::Waiting, "{who}");
    s.agent_says(cx, PANE, vec![Event::Over]);
    s.at(cx, 3000);
    assert!(matches!(s.phase(cx), Phase::Paused(Pause::ReplyLost | Pause::Target)), "{who}: the conversation stands still: {:?}", s.phase(cx));
    let mut events = vec![Event::Reset, hello(who, 1000 + s.number)];
    events.extend(fixtures::turn_of(agent, WORDS, REPLY));
    s.agent_says(cx, PANE, events);
    s.at(cx, 4000);
    assert!(s.voice.borrow().said.is_empty(), "{who}: an answer of a run that was not spoken to is not said");
    assert_eq!(spoken().len(), 1, "{who}: the words were not sent again");
    // The person resumes it: the voice has nothing to say, and nothing is sent.
    s.press(cx, 5000, CallPanelEvent::Resume);
    s.at(cx, 6000);
    assert!(s.voice.borrow().said.is_empty(), "{who}");
    assert_eq!(spoken().len(), 1, "{who}");
}

#[gpui_kit::test]
fn an_answer_of_another_run_of_claude_code_is_not_said_and_the_words_are_not_sent_again(cx: &mut TestAppContext) {
    another_run(cx, AGENTS[0].0, AGENTS[0].1);
}

#[gpui_kit::test]
fn an_answer_of_another_run_of_codex_is_not_said_and_the_words_are_not_sent_again(cx: &mut TestAppContext) {
    another_run(cx, AGENTS[1].0, AGENTS[1].1);
}

#[gpui_kit::test]
fn an_answer_of_another_run_of_omp_is_not_said_and_the_words_are_not_sent_again(cx: &mut TestAppContext) {
    another_run(cx, AGENTS[2].0, AGENTS[2].1);
}

#[gpui_kit::test]
fn an_agent_that_is_replaced_in_the_pane_stops_the_conversation_from_listening(cx: &mut TestAppContext) {
    let s = scene(cx, "Claude Code", true);
    s.begin(cx, false);
    // The Thread that was talked with becomes another agent's: the pane keeps its number, and the run is not the one that was begun with.
    s.agent_says(cx, PANE, vec![Event::Reset, hello("Codex", 5000 + s.number)]);
    s.at(cx, 1000);
    assert!(matches!(s.phase(cx), Phase::Paused(Pause::Target)), "it stands still: {:?}", s.phase(cx));
    s.press(cx, 1500, CallPanelEvent::Resume);
    s.at(cx, 2000);
    assert!(matches!(s.phase(cx), Phase::Paused(Pause::Target)), "it is not carried over to the new agent: {:?}", s.phase(cx));
    assert_eq!(s.seat_is(cx), Some(PANE), "and it is still tied to the Thread it began with");
    assert!(s.mic.borrow().opened.is_empty());
}

#[gpui_kit::test]
fn closing_the_thread_ends_the_conversation(cx: &mut TestAppContext) {
    let s = scene(cx, "Claude Code", true);
    s.begin(cx, false);
    s.key(cx, 500, true);
    let id = s.mic.borrow().last();
    ask(cx, &s.o, |shell, window, cx| {
        shell.local().update(cx, |workspace, cx| workspace.close_pane_of_test(PANE, window, cx));
    });
    s.at(cx, 800);
    assert!(matches!(s.phase(cx), Phase::Ended(End::ThreadClosed)), "{:?}", s.phase(cx));
    assert!(s.mic.borrow().cancelled.contains(&id), "the microphone was let go of");
}

#[gpui_kit::test]
fn a_script_is_told_what_the_call_is_doing_while_it_is_on_and_nothing_after(cx: &mut TestAppContext) {
    let s = scene(cx, "Codex", true);
    let said = |cx: &mut TestAppContext| s.o.shell.read_with(cx, |shell, cx| shell.describe(cx));
    assert!(!said(cx).contains("call: "), "no call, no line");
    s.begin(cx, false);
    let text = said(cx);
    assert!(text.contains("call: Codex, ") && text.contains("Idle"), "{text}");
    s.key(cx, 500, true);
    assert!(said(cx).contains("Listening"), "{}", said(cx));
    s.press(cx, 900, CallPanelEvent::End);
    assert!(!said(cx).contains("call: "), "the call is over");
}

#[gpui_kit::test]
fn leaving_the_window_stops_the_listening_and_coming_back_does_not_begin_it(cx: &mut TestAppContext) {
    let s = scene(cx, "Claude Code", true);
    s.begin(cx, false);
    s.key(cx, 1000, true);
    let id = s.mic.borrow().last();
    s.o.shell.update(cx, |shell, _| shell.visible = false);
    s.at(cx, 1200);
    assert!(s.mic.borrow().cancelled.contains(&id), "nothing is listened to behind the person's back");
    assert_eq!(s.phase(cx), Phase::Idle);
    s.o.shell.update(cx, |shell, _| shell.visible = true);
    s.at(cx, 1400);
    s.at(cx, 9000);
    assert_eq!(s.mic.borrow().opened.len(), 1, "it does not listen again by itself");
    assert!(spoken().is_empty());
}

#[gpui_kit::test]
fn a_window_that_the_app_counts_as_not_in_front_is_not_listened_behind(cx: &mut TestAppContext) {
    let s = scene(cx, "Claude Code", true);
    s.begin(cx, false);
    s.key(cx, 1000, true);
    let id = s.mic.borrow().last();
    // What a script says of the window (`active no`) is what the call goes by, as the rest of the app does, and not only the system's word.
    crate::notify::pretend_active(Some(false));
    s.at(cx, 1200);
    crate::notify::pretend_active(None);
    assert!(s.mic.borrow().cancelled.contains(&id), "nothing is listened to behind the person's back");
    assert_eq!(s.phase(cx), Phase::Idle);
}

#[gpui_kit::test]
fn hands_free_that_loses_the_window_waits_to_be_resumed(cx: &mut TestAppContext) {
    let s = scene(cx, "Codex", true);
    s.begin(cx, true);
    s.press(cx, 1000, CallPanelEvent::Listen);
    let id = s.mic.borrow().last();
    s.o.shell.update(cx, |shell, _| shell.visible = false);
    s.at(cx, 1200);
    assert_eq!(s.phase(cx), Phase::Paused(Pause::Inactive));
    assert!(s.mic.borrow().cancelled.contains(&id));
    s.o.shell.update(cx, |shell, _| shell.visible = true);
    s.at(cx, 1400);
    assert_eq!(s.phase(cx), Phase::Paused(Pause::Inactive), "it does not go on by itself");
    assert_eq!(s.mic.borrow().opened.len(), 1);
    s.press(cx, 1500, CallPanelEvent::Resume);
    s.at(cx, 1700);
    assert_eq!(s.phase(cx), Phase::Listening, "the person resumed it");
    assert_eq!(s.mic.borrow().opened.len(), 2);
}

#[gpui_kit::test]
fn the_mac_going_to_sleep_pauses_the_conversation_and_lets_go_of_the_microphone(cx: &mut TestAppContext) {
    let s = scene(cx, "omp", true);
    s.begin(cx, false);
    s.key(cx, 1000, true);
    let id = s.mic.borrow().last();
    ask(cx, &s.o, |shell, _, cx| shell.call_slept(cx));
    assert_eq!(s.phase(cx), Phase::Paused(Pause::Sleep));
    assert!(s.mic.borrow().cancelled.contains(&id));
}

// ---- the end, and the two stops --------------------------------------------------------------------------------------------------------------

#[gpui_kit::test]
fn end_lets_go_of_the_microphone_before_anything_else_and_what_comes_late_changes_nothing(cx: &mut TestAppContext) {
    let s = scene(cx, "Codex", true);
    s.begin(cx, false);
    s.key(cx, 1000, true);
    let id = s.mic.borrow().last();
    s.hears(WORDS);
    s.at(cx, 1400);
    s.press(cx, 1500, CallPanelEvent::End);
    assert!(s.mic.borrow().cancelled.contains(&id), "the capture is cancelled by the end itself");
    assert!(s.mic.borrow().stopped.is_empty(), "the last words are not waited for");
    assert_eq!(s.seat_is(cx), None);
    s.said(WORDS);
    s.at(cx, 1700);
    s.at(cx, 9000);
    assert!(spoken().is_empty(), "nobody is left to hear it");
    assert_eq!(s.mic.borrow().opened.len(), 1);
}

#[gpui_kit::test]
fn closing_the_window_lets_go_of_the_microphone(cx: &mut TestAppContext) {
    let s = scene(cx, "Codex", true);
    s.begin(cx, true);
    s.press(cx, 1000, CallPanelEvent::Listen);
    let id = s.mic.borrow().last();
    s.o.shell.update(cx, |shell, cx| shell.call_quit(cx));
    assert!(s.mic.borrow().cancelled.contains(&id));
    assert_eq!(s.seat_is(cx), None);
}

#[gpui_kit::test]
fn the_voices_stop_is_not_the_threads_stop(cx: &mut TestAppContext) {
    let s = scene(cx, "Claude Code", true);
    s.begin(cx, false);
    s.talk(cx, 1000, 2500, WORDS);
    s.line_says(cx, Outcome::Heard);
    s.at(cx, 2700);
    // The agent is at work: the Thread's own Stop is a press of its own, and the voice has nothing to stop.
    let mut turn = fixtures::claude_turn(WORDS, REPLY);
    let done = turn.pop().expect("a turn ends");
    turn.push(Event::Working { doing: Some("thinking".into()), secs: 1 });
    s.agent_says(cx, PANE, turn);
    s.at(cx, 3000);
    assert_eq!(s.phase(cx), Phase::Waiting);
    s.press(cx, 3100, CallPanelEvent::StopTask);
    assert_eq!(s.stops_told(), 1, "the Thread was told to stop");
    assert!(s.voice.borrow().stopped.is_empty(), "the voice was not touched");
    assert_eq!(s.phase(cx), Phase::Waiting, "the conversation goes on waiting for what the agent says of it");
    // It ends, and the answer is said; stopping the voice stops that and tells the Thread nothing.
    s.agent_says(cx, PANE, vec![done]);
    s.at(cx, 3500);
    let id = s.voice.borrow().last();
    s.press(cx, 3600, CallPanelEvent::StopSpeaking);
    assert!(s.voice.borrow().stopped.contains(&id), "the voice stopped");
    assert_eq!(s.stops_told(), 1, "and the Thread was told nothing more");
}

// ---- how a conversation begins ------------------------------------------------------------------------------------------------------------------

#[gpui_kit::test]
fn a_conversation_that_was_not_asked_to_be_hands_free_is_push_to_talk_and_nothing_opens_the_microphone(cx: &mut TestAppContext) {
    let s = scene(cx, "Codex", true);
    s.begin(cx, false);
    let shown = s.snapshot(cx);
    assert_eq!(shown.mode, Mode::PushToTalk, "the key that is held is the person's turn");
    assert!(s.mic.borrow().opened.is_empty(), "no microphone is opened by beginning");
    // A key that is held is a turn, and one that is let go sends it: a hands-free conversation would have ignored the key coming up.
    s.key(cx, 1000, true);
    assert_eq!(s.phase(cx), Phase::Listening);
    s.key(cx, 1700, false);
    assert_ne!(s.phase(cx), Phase::Listening, "the key coming up ends the turn");
}

#[gpui_kit::test]
fn a_conversation_that_was_asked_to_be_hands_free_is_so_from_its_first_moment(cx: &mut TestAppContext) {
    let s = scene(cx, "Codex", true);
    s.begin(cx, true);
    assert_eq!(s.snapshot(cx).mode, Mode::HandsFree);
}

#[gpui_kit::test]
fn a_conversation_that_was_asked_to_be_hands_free_listens_from_its_first_moment_with_no_key_held(cx: &mut TestAppContext) {
    let s = scene(cx, "Codex", true);
    s.begin(cx, true);
    let shown = s.snapshot(cx);
    assert_eq!((shown.mode, shown.phase), (Mode::HandsFree, Phase::Listening), "no press of the button is waited for");
    assert_eq!(s.mic.borrow().opened.len(), 1, "the microphone was opened for it");
    // What is said goes after its pause, as in every hands-free conversation, and nothing was pressed or held.
    s.hears(WORDS);
    s.at(cx, 1500);
    s.at(cx, 2800);
    assert_eq!(s.phase(cx), Phase::Pending);
    s.at(cx, 4900);
    s.said(WORDS);
    s.at(cx, 5000);
    assert_eq!(spoken(), vec![WORDS.to_string()]);
    assert_eq!(s.mic.borrow().opened.len(), 1, "one microphone for all of it");
}

#[gpui_kit::test]
fn the_hands_free_row_over_a_conversation_by_the_key_that_is_on_makes_it_listen_by_itself(cx: &mut TestAppContext) {
    let s = scene(cx, "Codex", true);
    s.begin(cx, false);
    assert!(s.mic.borrow().opened.is_empty(), "by the key, nothing listens");
    // The person asks for it hands-free, from the menu of the same Thread: the conversation that is on is not begun again, and it is the one that listens.
    s.set_time(500);
    ask(cx, &s.o, |shell, window, cx| {
        let workspace = shell.local();
        shell.begin_call(&workspace, PANE, true, window, cx);
    });
    let shown = s.snapshot(cx);
    assert_eq!((shown.mode, shown.phase), (Mode::HandsFree, Phase::Listening));
    assert_eq!(s.mic.borrow().opened.len(), 1);
}

// ---- hands-free ---------------------------------------------------------------------------------------------------------------------------------

/// Hands-free, listening, and what was said is waiting out its pause: at 2.8 s.
fn a_phrase_that_waits(cx: &mut TestAppContext, who: &str) -> Scene {
    let s = scene(cx, who, true);
    s.begin(cx, true);
    s.press(cx, 1000, CallPanelEvent::Listen);
    assert_eq!(s.phase(cx), Phase::Listening);
    s.hears(WORDS);
    s.at(cx, 1500);
    s.at(cx, 2800);
    let shown = s.snapshot(cx);
    assert_eq!(shown.phase, Phase::Pending, "the phrase waits");
    assert_eq!(shown.words, WORDS, "and it is shown");
    assert!(shown.grace_left.is_some(), "with the time that is left to cancel it");
    assert!(spoken().is_empty());
    s
}

#[gpui_kit::test]
fn a_phrase_that_waits_to_go_can_be_cancelled_and_then_nothing_goes(cx: &mut TestAppContext) {
    let s = a_phrase_that_waits(cx, "Claude Code");
    let id = s.mic.borrow().last();
    s.press(cx, 3000, CallPanelEvent::CancelPhrase);
    assert!(s.mic.borrow().cancelled.contains(&id), "the microphone was let go of");
    assert_eq!(s.phase(cx), Phase::Idle);
    s.at(cx, 9000);
    assert!(spoken().is_empty(), "nothing goes when its time was to come");
    assert_eq!(s.mic.borrow().opened.len(), 1);
}

/// A press of the key over a phrase that waits drops it, whether the key is set to be held or to be pressed twice: hands-free answers each press itself, and a press never means "let go" there.
fn a_press_of_the_key_drops_what_waits(cx: &mut TestAppContext, mode: crate::config::VoiceMode) {
    let s = a_phrase_that_waits(cx, "Claude Code");
    s.o.shell.update(cx, |shell, _| shell.config.voice.mode = mode);
    let id = s.mic.borrow().last();
    s.key(cx, 3000, true);
    s.key(cx, 3100, false);
    assert!(s.mic.borrow().cancelled.contains(&id), "{mode:?}: the microphone was let go of");
    assert_eq!(s.phase(cx), Phase::Idle, "{mode:?}");
    s.at(cx, 9000);
    assert!(spoken().is_empty(), "{mode:?}: nothing goes when its time was to come");
}

#[gpui_kit::test]
fn a_press_of_the_key_drops_what_waits_when_the_key_is_held_to_talk(cx: &mut TestAppContext) {
    a_press_of_the_key_drops_what_waits(cx, crate::config::VoiceMode::Hold);
}

#[gpui_kit::test]
fn a_press_of_the_key_drops_what_waits_when_the_key_is_pressed_to_begin_and_to_end(cx: &mut TestAppContext) {
    a_press_of_the_key_drops_what_waits(cx, crate::config::VoiceMode::Toggle);
}

#[gpui_kit::test]
fn speech_that_goes_on_keeps_the_phrase_from_going(cx: &mut TestAppContext) {
    let s = a_phrase_that_waits(cx, "Codex");
    // The person goes on talking before the pause is out: what waited is not sent, and the new phrase begins to wait.
    s.hears("run the tests and then the lint");
    s.at(cx, 3600);
    assert_eq!(s.phase(cx), Phase::Listening, "it listens again");
    s.at(cx, 4900);
    assert!(spoken().is_empty(), "the first phrase did not go when its pause was over");
    s.at(cx, 5000);
    let shown = s.snapshot(cx);
    assert_eq!(shown.phase, Phase::Pending);
    assert_eq!(shown.words, "run the tests and then the lint", "what waits is the whole of what was said");
    assert!(spoken().is_empty());
}

#[gpui_kit::test]
fn a_phrase_that_is_left_goes_once_whatever_comes_late(cx: &mut TestAppContext) {
    let s = a_phrase_that_waits(cx, "Claude Code");
    // The pause is out: the recognizer is asked for its last words, and they go as one message.
    s.at(cx, 4900);
    assert_eq!(s.phase(cx), Phase::Finalizing);
    s.said(WORDS);
    s.at(cx, 5000);
    assert_eq!(spoken(), vec![WORDS.to_string()]);
    // A beat, a second final of the same talk, a press of the key and a Thread that is told again from its start send nothing more.
    s.at(cx, 5500);
    s.said(WORDS);
    s.at(cx, 6000);
    s.key(cx, 6100, true);
    s.key(cx, 6200, false);
    s.agent_says(cx, PANE, vec![Event::Reset, hello("Claude Code", 7000 + s.number)]);
    s.at(cx, 7000);
    s.at(cx, 20_000);
    assert_eq!(spoken().len(), 1, "one message in all: {:?}", spoken());
    assert_eq!(s.mic.borrow().opened.len(), 1, "nothing was listened to again");
}

#[gpui_kit::test]
fn hands_free_listens_again_after_the_answer_was_said_and_not_before(cx: &mut TestAppContext) {
    let s = a_phrase_that_waits(cx, "Codex");
    s.at(cx, 4900);
    s.said(WORDS);
    s.at(cx, 5000);
    s.line_says(cx, Outcome::Heard);
    s.at(cx, 5200);
    s.a_turn(cx, Agent::Codex, WORDS, REPLY);
    s.at(cx, 5500);
    assert_eq!(s.phase(cx), Phase::Speaking);
    assert_eq!(s.mic.borrow().opened.len(), 1, "the microphone is shut while the voice speaks");
    s.voice_ends(cx, 9000);
    assert_eq!(s.mic.borrow().opened.len(), 1, "and for a moment after it, for the room still rings with it");
    s.at(cx, 9900);
    assert_eq!(s.mic.borrow().opened.len(), 2, "then it listens, as it was asked to");
    assert_eq!(s.phase(cx), Phase::Listening);
}

#[gpui_kit::test]
fn a_hands_free_conversation_that_the_person_turns_off_listens_no_more(cx: &mut TestAppContext) {
    let s = scene(cx, "Codex", true);
    // The gear's choice is the way of the next conversation and is written to the settings, so the file is a scratch one here (`gear::ScratchConfig`).
    let _config = gear::ScratchConfig::held();
    s.begin(cx, true);
    s.press(cx, 1000, CallPanelEvent::Listen);
    let id = s.mic.borrow().last();
    s.press(cx, 1500, CallPanelEvent::HandsFree(false));
    assert!(s.mic.borrow().cancelled.contains(&id), "what was being listened to is let go");
    s.at(cx, 9000);
    assert_eq!(s.mic.borrow().opened.len(), 1, "it listens only when the key is held now");
    assert_eq!(s.phase(cx), Phase::Idle);
}

mod follow_up;
mod switching;
mod editing;
mod windows;
mod windows_late;
mod local_choice;
#[cfg(target_os = "macos")]
mod mac_language;
mod retry;
mod paused;
mod strip;
mod handed;
mod carried;
mod timer;
mod gear;
mod call_mode;
mod ended;
mod unsent_at_end;
mod spoken_end;
mod quit_asks;
mod close_asks;
mod first_message;
mod handover;
mod task_reply;
mod settings_way;
mod screen_words;
mod joinflow;
mod lost_input;
mod first_words_left;
mod tool_ready;
mod second_order;
mod press_by_voice;

#[cfg(target_os = "macos")]
#[gpui_kit::test]
fn the_codex_preview_cannot_open_devices_in_a_test_or_send_a_draft(cx: &mut TestAppContext) {
    use crate::codex_bridge::subscription::Stage;
    let s = scene(cx, "codex", false);
    s.begin(cx, true);
    ask(cx, &s.o, |shell, _, cx| {
        let target = shell.local().read(cx).voice_target(PANE, cx).unwrap();
        shell.talk.direct = Some(direct::Direct::new(target.binding));
        shell.call_refresh(shell.call_clock(), cx);
    });
    assert!(matches!(s.strip_in(cx, PANE).unwrap().what, What::Direct { stage: Stage::Offer, history: false, window: false, .. }));
    s.press(cx, 50, CallPanelEvent::Direct);
    assert!(matches!(s.strip_in(cx, PANE).unwrap().what, What::Direct { stage: Stage::Failed, .. }));
    assert!(s.followed(cx).is_none());
    s.press(cx, 60, CallPanelEvent::Begin);
    assert!(matches!(s.strip_in(cx, PANE).unwrap().what, What::Intro { .. }));
    s.press(cx, 70, CallPanelEvent::NotNow);
    assert_eq!(s.seat_is(cx), None);
}
