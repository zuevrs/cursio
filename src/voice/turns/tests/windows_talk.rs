//! A spoken conversation on Windows from the key to the voice and back, with every device a stand-in and everything between them the real thing: the conversation (`Turns`), the input of Windows
//! (`WindowsInput` over `WindowsMic`, over a PC that has what a test says it has) and the voice of Windows (`WindowsVoice`, over a stand-in for SAPI that says nothing aloud). The window's clock
//! is a stepped one, the threads of a capture and of the voice run in real time, and a test waits for what they were told.
//!
//! What is tried here is that the pieces fit: the three agents, English and Russian, a reply that holds code and a log, a question that waits on the screen, a connection that fails, an account
//! that changes, a microphone that comes and goes, a permission that is taken away, and that nothing is heard while the voice can be. What this cannot say is how a real microphone, a real
//! recognizer and a real voice behave: that is the report's list of what needs the hardware.

use super::super::*;
use super::fixtures::*;
use crate::chat::{Event as Told, How as Ended};
use crate::speech::windows::tests::fake::{Fake, pc, recognizer, wait_until};
use crate::speech::windows::{Event, Mic, Reading, Takes, Trouble, Way, WindowsMic};
use std::sync::Arc;
use std::time::{Duration, Instant};

const REPLY: &str = "The fix is in the parser. Nothing else changed.";
const RUSSIAN: &str = "Исправил разбор. Больше ничего не менялось.";

/// A PC that has a desktop recognizer for Russian as well as for English.
fn pc_with_russian() -> Arc<Fake> {
    let mut facts = pc();
    facts.offline.push(recognizer("MS-1049-80-DESK", &["ru-RU", "ru"], Takes::Dictation));
    Fake::new(facts)
}

/// A conversation, and the person at its window.
struct Talk {
    turns: Turns,
    clock: Clock,
    pc: Arc<Fake>,
    voice: WindowsStandIn,
    agent: Agent,
    /// Milliseconds of the window's own clock, which only moves when the test moves it.
    ms: u64,
}

impl Talk {
    /// A conversation with `agent`, begun the way the window begins one, once the voice has listed what the PC has.
    fn new(agent: Agent, pc: Arc<Fake>, config: Config) -> Talk {
        let (speaker, voice) = WindowsStandIn::new();
        let talk = Talk::over(agent, pc, speaker, voice, config);
        talk.voice.settle();
        talk
    }

    /// The same, over a voice that the test has set up.
    fn over(agent: Agent, pc: Arc<Fake>, speaker: Box<dyn Speaker>, voice: WindowsStandIn, config: Config) -> Talk {
        let mut turns = Turns::new(Box::new(WindowsInput::over(WindowsMic::with(pc.clone()))), speaker);
        let clock = Clock::new();
        turns.start(binding(agent), config, open_look(agent), clock.at(0)).expect("the conversation begins");
        Talk { turns, clock, pc, voice, agent, ms: 0 }
    }

    fn at(&self) -> Instant {
        self.clock.at(self.ms)
    }

    fn jump(&mut self, ms: u64) {
        self.ms += ms;
    }

    fn snap(&self) -> Snapshot {
        self.turns.snapshot(self.at()).expect("a conversation is going")
    }

    /// The window looks at its devices once, a millisecond of its own time after it last did.
    fn look(&mut self) -> Option<Submission> {
        self.ms += 1;
        self.turns.tick(self.clock.at(self.ms))
    }

    /// The window looks at its devices, a millisecond of its own time at a time, until `done` says so or a message is handed over.
    fn until(&mut self, what: &str, mut done: impl FnMut(&Snapshot) -> bool) -> Option<Submission> {
        let mut sent = None;
        let (turns, clock, ms) = (&mut self.turns, &self.clock, &mut self.ms);
        wait_until(what, || {
            *ms += 1;
            sent = sent.take().or_else(|| turns.tick(clock.at(*ms)));
            sent.is_some() || turns.snapshot(clock.at(*ms)).is_some_and(|snapshot| done(&snapshot))
        });
        sent
    }

    /// The window looks until the PC has opened `recognizers` recognizers in all.
    fn until_opened(&mut self, recognizers: usize) {
        let pc = Arc::clone(&self.pc);
        let (turns, clock, ms) = (&mut self.turns, &self.clock, &mut self.ms);
        wait_until("the recognizer is open", || {
            *ms += 1;
            turns.tick(clock.at(*ms));
            pc.opened().len() >= recognizers
        });
    }

    /// The window looks until the conversation shows a notice that the microphone or the recognizer failed, and returns what it says.
    fn until_failed(&mut self) -> String {
        let mut told = None;
        self.until("the conversation says why", |snapshot| {
            told = match &snapshot.notice {
                Some(Notice::Failed(why)) => Some(why.clone()),
                _ => None,
            };
            told.is_some()
        });
        told.expect("a notice")
    }

    /// The person holds the key and says `text`, which the recognizer of the PC hears and gives as its last when it is asked; they let go. Returns what is handed to the Thread.
    fn says(&mut self, text: &str) -> Submission {
        let before = self.pc.opened().len();
        let at = self.at();
        assert_eq!(self.turns.key_down(false, false, at), None);
        self.until_opened(before + 1);
        self.pc.tell(Event::Listening);
        self.pc.phrase(text, 1);
        self.until("the words are on the screen", |snapshot| snapshot.words == text);
        self.jump(900);
        self.pc.when_finished(vec![Event::Ended]);
        let at = self.at();
        assert_eq!(self.turns.key_up(at), None);
        self.until("the words go", |_| false).expect("the words were handed over")
    }

    /// The Thread takes the words and the agent goes on to tell what its adapter tells, ending with `reply`.
    fn answers(&mut self, sent: &Submission, reply: &str) {
        self.jump(100);
        let at = self.at();
        self.turns.submitted(sent.turn, Submitted::Accepted, at);
        for event in turn_of(self.agent, &sent.text, reply) {
            self.turns.thread_event(7, &event, at);
        }
    }

    /// The voice comes to the end of what it said, and the window sees it.
    fn voice_ends(&mut self) {
        self.voice.finish();
        self.until("the conversation knows that the voice is done", |snapshot| snapshot.phase != Phase::Speaking);
    }

    /// The person holds the key, and the recognizer of the PC says `text` in full and ends by itself, within a second of the key going down: the PC closes it and keeps the meter of the input alone,
    /// and the conversation has the words and waits for the key, which is still down.
    fn holds_while_the_recognizer_ends_by_itself(&mut self, text: &str) {
        let pc = Arc::clone(&self.pc);
        let opened = pc.opened().len();
        let at = self.at();
        assert_eq!(self.turns.key_down(false, false, at), None);
        self.until_opened(opened + 1);
        let (closed, watching) = (pc.released(), pc.watching());
        pc.tell(Event::Listening);
        pc.phrase(text, 1);
        self.until("the words are on the screen", |snapshot| snapshot.words == text);
        pc.tell(Event::Ended);
        wait_until("the recognizer is closed and only its meter is kept", || pc.released() == closed + 1 && pc.watching() == watching + 1);
        // The meter is looked at after the words were sent on, and the input is there: the window takes the words at its next look.
        let looked = pc.watched();
        wait_until("the meter is looked at", || pc.watched() > looked);
        assert_eq!(self.look(), None);
        let shown = self.snap();
        assert_eq!((shown.phase, shown.words.as_str(), shown.notice), (Phase::Listening, text, None), "the key is down, and the words wait for it");
        assert_eq!(pc.opened().len(), opened + 1, "within a second the talk does not go on over another recognizer");
    }
}

#[test]
fn each_agent_is_spoken_to_in_english_and_its_last_reply_is_read_once_by_an_english_voice() {
    for agent in AGENTS {
        let mut talk = Talk::new(agent, Fake::english(), Config::default());
        let sent = talk.says("Fix the parser.");
        assert_eq!(sent.text, "Fix the parser.", "{agent:?}");
        assert_eq!(talk.pc.opened().len(), 1, "{agent:?}");
        assert_eq!(talk.snap().phase, Phase::Sending, "{agent:?}");
        talk.answers(&sent, REPLY);
        assert_eq!(talk.voice.said(), vec![REPLY.to_string()], "{agent:?}: only the last reply, once");
        assert_eq!(talk.voice.voices_said_with(), vec![Some("en-us-david".to_string())], "{agent:?}");
        assert_eq!(talk.snap().phase, Phase::Speaking, "{agent:?}");
        talk.voice_ends();
        assert_eq!(talk.snap().phase, Phase::Idle, "{agent:?}");
        assert_eq!(talk.pc.opened().len(), 1, "{agent:?}: nothing listens by itself in push to talk");
        wait_until("the recognizer is dropped", || talk.pc.released() == 1);
    }
}

#[test]
fn each_agent_is_spoken_to_in_russian_and_a_reply_in_cyrillic_is_read_by_the_russian_voice() {
    for agent in AGENTS {
        let pc = pc_with_russian();
        let mut talk = Talk::new(agent, pc.clone(), Config { language: "ru-RU".into(), ..Config::default() });
        let sent = talk.says("Исправь разбор.");
        assert_eq!(sent.text, "Исправь разбор.", "{agent:?}");
        assert!(matches!(&pc.opened()[0].1, Way::OnThisPc { recognizer, .. } if recognizer == "MS-1049-80-DESK"), "{agent:?}: a Russian recognizer on this PC, with no network");
        talk.answers(&sent, RUSSIAN);
        assert_eq!(talk.voice.said(), vec![RUSSIAN.to_string()], "{agent:?}");
        assert_eq!(talk.voice.voices_said_with(), vec![Some("ru-ru-irina".to_string())], "{agent:?}");
        talk.voice_ends();
        assert_eq!(talk.snap().phase, Phase::Idle, "{agent:?}");
    }
}

#[test]
fn the_voice_follows_the_language_of_the_reply_and_not_the_language_that_was_spoken() {
    // English is spoken to the agent, and it answers in Russian.
    let mut talk = Talk::new(Agent::Codex, pc_with_russian(), Config::default());
    let sent = talk.says("Explain the parser.");
    talk.answers(&sent, RUSSIAN);
    assert_eq!(talk.voice.voices_said_with(), vec![Some("ru-ru-irina".to_string())]);

    // Russian is spoken, and it answers in English.
    let mut talk = Talk::new(Agent::Omp, pc_with_russian(), Config { language: "ru-RU".into(), ..Config::default() });
    let sent = talk.says("Объясни разбор.");
    talk.answers(&sent, REPLY);
    assert_eq!(talk.voice.voices_said_with(), vec![Some("en-us-david".to_string())], "a reply in Latin letters is not read by a Russian voice");
}

#[test]
fn a_reply_in_a_language_that_no_installed_voice_speaks_is_shown_and_never_read_by_another() {
    let (speaker, voice) = WindowsStandIn::new();
    voice.has_only_english();
    let mut talk = Talk::over(Agent::Claude, pc_with_russian(), speaker, voice, Config { language: "ru-RU".into(), ..Config::default() });
    talk.voice.settle();
    let sent = talk.says("Исправь разбор.");
    talk.answers(&sent, RUSSIAN);
    let shown = talk.snap();
    assert_eq!(shown.notice, Some(Notice::NoVoice(NoVoice::Language("ru-RU".into()))), "the person is told that there is no voice for it");
    assert_eq!(shown.phase, Phase::Idle);
    assert!(talk.voice.said().is_empty(), "it is not read by a voice of another language");
}

#[test]
fn code_and_logs_stay_on_the_screen_and_only_the_words_around_them_are_read() {
    let reply = "The build failed in one place.\n```rust\nfn main() { let x: u8 = 256; }\n```\n[ERROR] src/main.rs:3:5 literal out of range\nI changed the literal, and it builds now.";
    for agent in AGENTS {
        let mut talk = Talk::new(agent, Fake::english(), Config::default());
        let sent = talk.says("Why did the build fail?");
        talk.answers(&sent, reply);
        let said = talk.voice.said();
        assert_eq!(said.len(), 1, "{agent:?}: {said:?}");
        assert!(said[0].contains("The build failed in one place.") && said[0].contains("I changed the literal, and it builds now."), "{agent:?}: {said:?}");
        assert!(!said[0].contains("fn main") && !said[0].contains("ERROR") && !said[0].contains("256"), "{agent:?}: nothing of the code or the log is read: {said:?}");
    }
    // A reply that is nothing but code is not read at all, and the person is told that it is on the screen.
    let mut talk = Talk::new(Agent::Claude, Fake::english(), Config::default());
    let sent = talk.says("Show me the command.");
    talk.answers(&sent, "```sh\ncargo test --release\n```");
    assert!(talk.voice.said().is_empty());
    let shown = talk.snap();
    assert_eq!(shown.notice, Some(Notice::NothingToSay));
    assert_eq!(shown.phase, Phase::Idle);
}

#[test]
fn a_question_of_the_agent_is_never_answered_by_voice_and_no_recognizer_is_opened_for_it() {
    for agent in AGENTS {
        let mut talk = Talk::new(agent, Fake::english(), Config::default());
        let sent = talk.says("Run the tests.");
        talk.jump(100);
        let at = talk.at();
        talk.turns.submitted(sent.turn, Submitted::Accepted, at);
        for event in [Told::User { text: "Run the tests.".into(), queued: false, files: Vec::new() }, Told::Started, ask(5)] {
            talk.turns.thread_event(7, &event, at);
        }
        talk.turns.observe(look_with(agent, Facts { ask_waits: true, working: true, ..Facts::open() }), at);
        assert!(talk.snap().ask_waits, "{agent:?}");
        // The person says yes. Nothing is opened to hear it, and nothing is sent: a question is answered on the screen.
        talk.jump(1000);
        let at = talk.at();
        assert_eq!(talk.turns.key_down(false, false, at), None);
        assert_eq!(talk.turns.key_up(at), None);
        assert_eq!(talk.turns.listen(at), None);
        for _ in 0..20 {
            assert_eq!(talk.look(), None);
        }
        assert_eq!(talk.pc.opened().len(), 1, "{agent:?}: no second recognizer was opened");
        // MENDED TO THE NEW FACT: the key used to be told as `Busy`, the turn that asked being at work. A question that waits comes before the turn in the order of reasons
        // (`thread::verdict`), so the key is refused as the question and says so: it stays on the screen, and it is shown as one that waits.
        assert_eq!(talk.snap().notice, Some(Notice::Cannot(Refusal::AskWaits)), "{agent:?}");
        assert!(talk.snap().ask_waits, "{agent:?}: the question still waits");
        // The question is answered where it is, and the agent's own reply after it is read.
        talk.jump(1000);
        let at = talk.at();
        talk.turns.thread_event(7, &answered(5), at);
        talk.turns.observe(look_with(agent, Facts { working: true, ..Facts::open() }), at);
        for event in [Told::Said { text: "Allowed, and done.".into(), fresh: true }, done(Ended::Fine)] {
            talk.turns.thread_event(7, &event, at);
        }
        assert_eq!(talk.voice.said(), vec!["Allowed, and done.".to_string()], "{agent:?}: the question was not read, the reply was");
    }
}

#[test]
fn a_connection_that_fails_after_the_words_went_keeps_them_and_hears_nothing_until_the_person_decides() {
    let mut talk = Talk::new(Agent::Claude, Fake::english(), Config::default());
    let sent = talk.says("Deploy the site.");
    let at = talk.at();
    talk.turns.submitted(sent.turn, Submitted::Uncertain, at);
    let shown = talk.snap();
    assert_eq!(shown.phase, Phase::Paused(Pause::Uncertain));
    assert_eq!(shown.kept, Some(Kept { text: "Deploy the site.".into(), why: KeptWhy::Uncertain }));
    // Time and a connection that comes back do nothing by themselves, and a press of the key opens nothing.
    for _ in 0..24 {
        talk.jump(5000);
        assert_eq!(talk.look(), None);
    }
    let at = talk.at();
    assert_eq!(talk.turns.observe(open_look(Agent::Claude), at), None);
    assert_eq!(talk.turns.resume(at), None);
    assert_eq!(talk.turns.key_down(false, false, at), None);
    assert_eq!(talk.pc.opened().len(), 1);
    // The person decides, and it goes as a message of its own, once.
    let again = talk.turns.resend(at).expect("sent again, on the person's word");
    assert_eq!(again.text, "Deploy the site.");
    assert_ne!(again.turn, sent.turn);
    assert_eq!(talk.turns.resend(at), None, "and only once");
}

#[test]
fn a_link_that_goes_down_while_listening_closes_the_recognizer_and_what_it_says_late_is_nobodys() {
    let mut talk = Talk::new(Agent::Claude, Fake::english(), Config::default());
    let at = talk.at();
    assert_eq!(talk.turns.key_down(false, false, at), None);
    talk.until_opened(1);
    talk.pc.tell(Event::Listening);
    talk.pc.phrase("run the", 1);
    talk.until("the words are on the screen", |snapshot| snapshot.words == "run the");
    let stamp = talk.pc.stamp();
    let at = talk.at();
    assert_eq!(talk.turns.observe(look_with(Agent::Claude, Facts { link_up: false, ..Facts::open() }), at), None);
    assert_eq!(talk.snap().phase, Phase::Paused(Pause::Link));
    wait_until("the recognizer is dropped", || talk.pc.released() == 1);
    // The recognizer says its last after it was let go of: that is nobody's.
    talk.pc.tell_for(stamp, Event::Phrase { text: "run the tests".into(), at: Some(2) });
    talk.pc.tell_for(stamp, Event::Ended);
    for _ in 0..30 {
        assert_eq!(talk.look(), None);
    }
    assert_eq!(talk.snap().phase, Phase::Paused(Pause::Link));
    // The link is back, which resumes nothing by itself: the person does, and the next press opens a recognizer of its own.
    let at = talk.at();
    assert_eq!(talk.turns.observe(open_look(Agent::Claude), at), None);
    assert_eq!(talk.snap().phase, Phase::Paused(Pause::Link));
    assert_eq!(talk.turns.resume(at), None);
    assert_eq!(talk.snap().phase, Phase::Idle);
    assert_eq!(talk.turns.key_down(false, false, at), None);
    talk.until_opened(2);
    // What the first recognizer said late is still queued where the second one looks, and is not taken for what the second one hears.
    for _ in 0..20 {
        assert_eq!(talk.look(), None);
    }
    assert_eq!(talk.snap().words, "");
}

#[test]
fn an_account_that_changes_pauses_the_conversation_and_nothing_is_heard_for_the_other_one() {
    let mut talk = Talk::new(Agent::Codex, Fake::english(), Config { hands_free: true, ..Config::default() });
    let at = talk.at();
    assert_eq!(talk.turns.listen(at), None);
    talk.until_opened(1);
    talk.pc.tell(Event::Listening);
    talk.pc.phrase("fix the parser", 1);
    talk.until("the words are on the screen", |snapshot| snapshot.words == "fix the parser");
    let other = Look { binding: Some(Binding { account: "personal".into(), generation: 2, ..binding(Agent::Codex) }), facts: Facts::open() };
    let at = talk.at();
    assert_eq!(talk.turns.observe(other, at), None);
    assert_eq!(talk.snap().phase, Phase::Paused(Pause::Target));
    wait_until("the recognizer is dropped", || talk.pc.released() == 1);
    for _ in 0..40 {
        talk.jump(200);
        assert_eq!(talk.look(), None);
    }
    let at = talk.at();
    assert_eq!(talk.turns.listen(at), None);
    assert_eq!(talk.turns.key_down(false, false, at), None);
    assert_eq!(talk.pc.opened().len(), 1, "it never listens to what was begun with another account");
    // The account that it was begun with is back: it is still the person's to resume.
    assert_eq!(talk.turns.observe(open_look(Agent::Codex), at), None);
    assert_eq!(talk.snap().phase, Phase::Paused(Pause::Target));
    assert_eq!(talk.turns.resume(at), None);
    assert_ne!(talk.snap().phase, Phase::Paused(Pause::Target));
}

#[test]
fn a_microphone_that_comes_and_goes_between_presses_is_seen_by_the_next_press() {
    let pc = Fake::english();
    let mut talk = Talk::new(Agent::Claude, pc.clone(), Config::default());
    pc.facts.lock().expect("the facts").microphone = Mic::NoDevice;
    let at = talk.at();
    assert_eq!(talk.turns.key_down(false, false, at), None);
    assert_eq!(talk.until_failed(), Trouble::NoDevice.say(), "it says what is missing before anyone speaks");
    assert!(pc.opened().is_empty());
    assert_eq!(talk.snap().phase, Phase::Idle);
    // Someone plugs one in: the next press hears it, with nothing restarted.
    pc.facts.lock().expect("the facts").microphone = Mic::Ready;
    talk.jump(60_000);
    let sent = talk.says("Run the tests.");
    assert_eq!(sent.text, "Run the tests.");
    assert_eq!(pc.opened().len(), 1);
    // And it is gone again in the middle of the next sentence: that sentence is not sent.
    talk.answers(&sent, REPLY);
    talk.voice_ends();
    talk.jump(60_000);
    let at = talk.at();
    assert_eq!(talk.turns.key_down(false, false, at), None);
    talk.until_opened(2);
    talk.pc.tell(Event::Listening);
    talk.pc.phrase("delete every", 1);
    talk.until("the words are on the screen", |snapshot| snapshot.words == "delete every");
    talk.pc.tell(Event::Trouble(Trouble::DeviceLost));
    assert_eq!(talk.until_failed(), Trouble::DeviceLost.say());
    assert_eq!(talk.snap().phase, Phase::Idle);
    assert_eq!(talk.look(), None, "half a sentence is never sent");
}

#[test]
fn a_permission_taken_away_in_the_middle_of_a_talk_pauses_it_and_says_what_to_do() {
    let pc = Fake::english();
    let mut talk = Talk::new(Agent::Claude, pc.clone(), Config::default());
    let at = talk.at();
    assert_eq!(talk.turns.key_down(false, false, at), None);
    talk.until_opened(1);
    talk.pc.tell(Event::Listening);
    talk.pc.phrase("delete every", 1);
    talk.until("the words are on the screen", |snapshot| snapshot.words == "delete every");
    // The Privacy settings of Windows are turned off for desktop apps while the person talks.
    *pc.refusal.lock().expect("the refusal") = Some(Trouble::Denied);
    pc.tell(Event::Trouble(Trouble::Denied));
    let sent = talk.until("the conversation stands still", |snapshot| snapshot.phase == Phase::Paused(Pause::Permission));
    assert_eq!(sent, None, "half a sentence is never sent");
    assert_eq!(talk.snap().notice, Some(Notice::Failed(Trouble::Denied.say())));
    wait_until("the recognizer is dropped", || pc.released() == 1);
    // A press of the key opens nothing while it stands still, and the permission has to be there when it goes on.
    let at = talk.at();
    assert_eq!(talk.turns.key_down(false, false, at), None);
    assert_eq!(pc.opened().len(), 1);
    *pc.refusal.lock().expect("the refusal") = None;
    assert_eq!(talk.turns.resume(at), None);
    assert_eq!(talk.snap().phase, Phase::Idle);
    let sent = talk.says("Never mind.");
    assert_eq!(sent.text, "Never mind.");
}

#[test]
fn a_press_over_a_voice_that_the_room_has_not_yet_silenced_opens_nothing_until_it_has() {
    let pc = Fake::english();
    let (speaker, voice) = WindowsStandIn::new();
    // The thread that talks to SAPI is held, as it is when the system is slow: a silence that was asked of it is still on its way.
    voice.holds_the_room();
    let mut talk = Talk::over(Agent::Claude, pc.clone(), speaker, voice, Config::default());
    let sent = talk.says("Fix the parser.");
    talk.answers(&sent, REPLY);
    assert_eq!(talk.snap().phase, Phase::Speaking);
    talk.jump(500);
    let at = talk.at();
    assert_eq!(talk.turns.key_down(false, false, at), None);
    for _ in 0..10 {
        talk.jump(50);
        assert_eq!(talk.look(), None);
    }
    assert_eq!(pc.opened().len(), 1, "no microphone is opened over a voice that may still be heard");
    // The room goes on, silences, and the microphone opens the moment that it has.
    talk.voice.lets_go();
    talk.until_opened(2);
    assert!(talk.voice.said().is_empty(), "the reply was cut before the room came to it, and was never said");
    assert!(!talk.voice.is_saying());
}

#[test]
fn hands_free_listens_again_only_after_the_reply_was_read() {
    let mut talk = Talk::new(Agent::Claude, Fake::english(), Config { hands_free: true, ..Config::default() });
    let at = talk.at();
    assert_eq!(talk.turns.listen(at), None);
    talk.until_opened(1);
    talk.pc.tell(Event::Listening);
    talk.pc.phrase("how did the build go", 1);
    talk.until("the words are on the screen", |snapshot| snapshot.words == "how did the build go");
    // The person has said it: what was said waits out its grace period (two seconds from the last words, the pause that ends the phrase inside it), and goes when the recognizer has given its last.
    talk.pc.when_finished(vec![Event::Ended]);
    talk.jump(1500);
    assert_eq!(talk.look(), None);
    talk.jump(3000);
    let sent = talk.until("the words go", |_| false).expect("the words were handed over");
    assert_eq!(sent.text, "how did the build go");
    talk.answers(&sent, REPLY);
    assert_eq!(talk.snap().phase, Phase::Speaking);
    for _ in 0..8 {
        talk.jump(500);
        assert_eq!(talk.look(), None);
    }
    assert_eq!(talk.pc.opened().len(), 1, "the microphone is shut for as long as the voice is on");
    talk.voice_ends();
    talk.jump(2000);
    talk.until_opened(2);
}

#[test]
fn a_word_that_is_still_on_its_way_when_the_key_is_let_go_is_in_what_is_sent() {
    let mut talk = Talk::new(Agent::Claude, Fake::english(), Config::default());
    let at = talk.at();
    assert_eq!(talk.turns.key_down(false, false, at), None);
    talk.until_opened(1);
    talk.pc.tell(Event::Listening);
    talk.pc.phrase("run the tests", 1);
    talk.until("the words are on the screen", |snapshot| snapshot.words == "run the tests");
    talk.jump(900);
    let at = talk.at();
    assert_eq!(talk.turns.key_up(at), None);
    // The recognizer finishes what was on its way as the key was let go: the microphone is still open for a moment, and the recognizer is asked for its last words after it.
    talk.pc.phrase("and commit", 2);
    talk.pc.when_finished(vec![Event::Ended]);
    let sent = talk.until("the words go", |_| false).expect("the words were handed over");
    assert_eq!(sent.text, "run the tests and commit");
    assert_eq!(talk.pc.script().finish_asked, 1);
}

#[test]
fn a_hands_free_call_waits_through_a_late_voice_a_noise_and_a_pause_and_sends_both_phrases_as_one_message() {
    // Exercise a thinking pause inside the configurable two-second continuation window.
    let mut talk = Talk::new(Agent::Claude, Fake::english(), long_grace_config());
    let at = talk.at();
    assert_eq!(talk.turns.listen(at), None);
    talk.until_opened(1);
    talk.pc.tell(Event::Listening);
    // The room is quiet for a good while, and a door slams in it: nothing was said, so nothing is sent and nothing ends.
    talk.pc.tell(Event::Level(0.03));
    talk.jump(6000);
    talk.pc.tell(Event::Level(0.9));
    for _ in 0..5 {
        talk.jump(1000);
        assert_eq!(talk.look(), None);
    }
    assert_eq!(talk.snap().phase, Phase::Listening);
    // A person begins late, says a phrase, leaves the pause of a person who thinks, and says another.
    talk.pc.phrase("run the tests", 1);
    talk.until("the first phrase is on the screen", |snapshot| snapshot.words == "run the tests");
    talk.jump(600);
    assert_eq!(talk.look(), None);
    assert_eq!(talk.snap().phase, Phase::Listening, "the pause of a person who thinks is no end of what they say");
    talk.pc.phrase("and then commit", 2);
    talk.until("both phrases are on the screen", |snapshot| snapshot.words == "run the tests and then commit");
    // It ends in a noise and then quiet: what was said waits out its grace period (two seconds from the last words or the noise, the pause that ends the phrase inside it), and goes when the recognizer has given its last.
    talk.pc.tell(Event::Level(0.9));
    talk.pc.when_finished(vec![Event::Ended]);
    talk.jump(1500);
    assert_eq!(talk.look(), None);
    talk.jump(3000);
    let sent = talk.until("the words go", |_| false).expect("the words were handed over");
    assert_eq!(sent.text, "run the tests and then commit", "both phrases, once, and nothing of the noise");
    wait_until("the recognizer is dropped", || talk.pc.released() == 1);
    assert_eq!(talk.pc.script().finish_asked, 1);
    assert_eq!(talk.pc.opened().len(), 1);
}

#[test]
fn a_hands_free_call_whose_microphone_goes_stands_still_says_so_once_and_goes_on_with_the_input_that_is_there_without_the_cut_words() {
    microphone_loss_and_return(false);
}

#[test]
fn a_complete_phrase_kept_when_the_microphone_goes_waits_for_the_person_before_listening_again() {
    microphone_loss_and_return(true);
}

fn microphone_loss_and_return(complete: bool) {
    let pc = Fake::english();
    let mut talk = Talk::new(Agent::Claude, pc.clone(), Config { hands_free: true, ..Config::default() });
    let at = talk.at();
    assert_eq!(talk.turns.listen(at), None);
    talk.until_opened(1);
    talk.pc.tell(Event::Listening);
    // A Windows Phrase is final and survives device loss. Only a Hypothesis models words cut short.
    if complete {
        talk.pc.phrase("delete every", 1);
    } else {
        talk.pc.tell(Event::Hypothesis("delete every".into()));
    }
    talk.until("the words are on the screen", |snapshot| snapshot.words == "delete every");
    // The microphone is pulled out in the middle of it.
    talk.pc.tell(Event::Trouble(Trouble::DeviceLost));
    let sent = talk.until("the conversation stands still", |snapshot| snapshot.phase == Phase::Paused(Pause::Device));
    assert_eq!(sent, None, "half a sentence is never sent");
    assert_eq!(talk.snap().notice, Some(Notice::Failed(Trouble::DeviceLost.say())), "it says what became of it");
    wait_until("the recognizer is dropped", || pc.released() == 1);
    // Nothing listens behind the person's back, however long they are away, and nothing is told a second time.
    for _ in 0..40 {
        talk.jump(1000);
        assert_eq!(talk.look(), None);
    }
    assert_eq!(talk.snap().phase, Phase::Paused(Pause::Device));
    assert_eq!(talk.snap().notice, None);
    assert_eq!(pc.opened().len(), 1);
    // They go on before anyone has put another microphone in: it says what is missing, and opens nothing in its place.
    pc.facts.lock().expect("the facts").microphone = Mic::NoDevice;
    let at = talk.at();
    assert_eq!(talk.turns.resume(at), None);
    if complete {
        for _ in 0..40 {
            assert_eq!(talk.look(), None);
        }
        assert_eq!(pc.opened().len(), 1);
        assert_eq!(talk.snap().kept.as_ref().map(|words| words.text.as_str()), Some("delete every"));
        let at = talk.at();
        assert_eq!(talk.turns.discard(at), None);
        assert!(talk.snap().kept.is_none());
    }
    assert_eq!(talk.until_failed(), Trouble::NoDevice.say());
    assert_eq!(pc.opened().len(), 1);
    // Another one is put in, and the call is heard on it: what is said is its own, and nothing of the cut sentence is in it.
    pc.facts.lock().expect("the facts").microphone = Mic::Ready;
    talk.jump(10_000);
    let at = talk.at();
    assert_eq!(talk.turns.listen(at), None);
    talk.until_opened(2);
    talk.pc.tell(Event::Listening);
    // Hands-free now treats "never mind" as cancellation, so resume with a fresh request.
    talk.pc.phrase("show changes", 1);
    talk.until("the words are on the screen", |snapshot| snapshot.words == "show changes");
    talk.pc.when_finished(vec![Event::Ended]);
    talk.jump(1500);
    assert_eq!(talk.look(), None);
    talk.jump(3000);
    let sent = talk.until("the words go", |_| false).expect("the words were handed over");
    assert_eq!(sent.text, "show changes");
    assert_eq!(pc.opened().len(), 2);
}

#[test]
fn nothing_is_sent_after_the_conversation_ended_whatever_the_recognizer_says_late() {
    let mut talk = Talk::new(Agent::Claude, Fake::english(), Config::default());
    let at = talk.at();
    assert_eq!(talk.turns.key_down(false, false, at), None);
    talk.until_opened(1);
    talk.pc.tell(Event::Listening);
    talk.pc.phrase("delete everything", 1);
    talk.until("the words are on the screen", |snapshot| snapshot.words == "delete everything");
    talk.jump(900);
    let at = talk.at();
    assert_eq!(talk.turns.key_up(at), None);
    // The person ends the conversation before the recognizer has given its last words.
    talk.turns.end(at);
    assert!(!talk.turns.active());
    let stamp = talk.pc.stamp();
    talk.pc.tell_for(stamp, Event::Phrase { text: "delete everything now".into(), at: Some(2) });
    talk.pc.tell_for(stamp, Event::Ended);
    for _ in 0..40 {
        talk.jump(100);
        assert_eq!(talk.look(), None, "a conversation that is over sends nothing");
    }
    wait_until("the recognizer is dropped", || talk.pc.released() == 1);
    // A conversation begun again takes nothing of the one before.
    let at = talk.at();
    talk.turns.start(binding(Agent::Claude), Config::default(), open_look(Agent::Claude), at).expect("begins again");
    for _ in 0..10 {
        assert_eq!(talk.look(), None);
    }
    assert_eq!(talk.snap().phase, Phase::Idle);
    assert_eq!(talk.pc.opened().len(), 1);
}

#[test]
fn russian_that_only_windows_online_dictation_has_is_heard_only_while_the_person_says_yes() {
    // A PC with no desktop recognizer for Russian: online dictation lists it.
    let pc = Fake::english();
    let mut talk = Talk::new(Agent::Claude, pc.clone(), Config { language: "ru-RU".into(), on_device: false, ..Config::default() });
    let at = talk.at();
    assert_eq!(talk.turns.key_down(false, false, at), None);
    let why = talk.until_failed();
    assert!(why.contains("Microsoft"), "the person is told that the voice would go to Microsoft: {why}");
    assert!(pc.opened().is_empty(), "nothing was opened before the yes");
    // The yes is given in the window, and the next press is heard online.
    talk.turns.allow_online(true);
    talk.jump(10_000);
    let sent = talk.says("Запусти тесты.");
    assert_eq!(sent.text, "Запусти тесты.");
    assert!(matches!(pc.opened()[0].1, Way::Online { .. }));
    talk.answers(&sent, REPLY);
    talk.voice_ends();
    // Taken back, it is no yes: nothing more is heard that way.
    talk.turns.allow_online(false);
    talk.jump(10_000);
    let at = talk.at();
    assert_eq!(talk.turns.key_down(false, false, at), None);
    let why = talk.until_failed();
    assert!(why.contains("Microsoft"), "{why}");
    assert_eq!(pc.opened().len(), 1);
}

#[test]
fn stopping_the_voice_muting_and_pausing_leave_the_agent_and_the_next_press_alone() {
    let mut talk = Talk::new(Agent::Codex, Fake::english(), Config::default());
    let sent = talk.says("Review the diff.");
    talk.answers(&sent, REPLY);
    assert_eq!(talk.snap().phase, Phase::Speaking);
    assert_eq!(talk.voice.said().len(), 1, "the voice is saying it");
    let at = talk.at();
    assert_eq!(talk.turns.interrupt(at), None);
    assert_eq!(talk.voice.silences(), 1);
    assert!(!talk.voice.is_saying());
    assert_eq!(talk.snap().phase, Phase::Idle);
    assert_eq!(talk.pc.opened().len(), 1, "stopping the voice listens to nothing");

    // Muted, a press opens nothing; and a talk that is open when the microphone is muted is dropped.
    talk.jump(1000);
    let at = talk.at();
    assert_eq!(talk.turns.key_down(false, false, at), None);
    talk.until_opened(2);
    assert_eq!(talk.turns.mute(true, at), None);
    wait_until("the recognizers are dropped", || talk.pc.released() == 2);
    assert_eq!(talk.snap().phase, Phase::Idle);
    assert_eq!(talk.turns.key_down(false, false, at), None);
    for _ in 0..10 {
        assert_eq!(talk.look(), None);
    }
    assert_eq!(talk.pc.opened().len(), 2, "a muted microphone is not opened");
    assert_eq!(talk.turns.mute(false, at), None);

    // Paused, nothing is heard until the person goes on.
    assert_eq!(talk.turns.pause(at), None);
    assert_eq!(talk.snap().phase, Phase::Paused(Pause::Person));
    assert_eq!(talk.turns.key_down(false, false, at), None);
    for _ in 0..10 {
        assert_eq!(talk.look(), None);
    }
    assert_eq!(talk.pc.opened().len(), 2);
    assert_eq!(talk.turns.resume(at), None);
    assert_eq!(talk.snap().phase, Phase::Idle);
    assert_eq!(talk.turns.key_down(false, false, at), None);
    talk.until_opened(3);
}

#[test]
fn a_reply_that_is_being_read_when_the_pc_changes_its_output_is_cut_without_a_notice_and_the_next_one_is_read_through_the_new_output() {
    const NEXT: &str = "The tests pass now. Nothing else changed.";
    let mut talk = Talk::new(Agent::Claude, Fake::english(), Config::default());
    let sent = talk.says("Fix the parser.");
    talk.answers(&sent, REPLY);
    assert_eq!(talk.snap().phase, Phase::Speaking);
    assert_eq!(talk.voice.said(), vec![REPLY.to_string()]);

    // A headset is plugged in and Windows plays to it: the reply was begun for the speakers, and goes no further.
    talk.voice.plays_to("the headset");
    talk.until("the conversation knows that the voice was cut", |snapshot| snapshot.phase != Phase::Speaking);
    let shown = talk.snap();
    assert_eq!(shown.phase, Phase::Idle);
    assert_eq!(shown.notice, None, "the system ended it, which is nothing that the person is told as a failure");
    assert!(!talk.voice.is_saying());
    assert_eq!(talk.pc.opened().len(), 1, "nothing listens by itself in push to talk");

    // The next reply is read, through a new output, and the conversation goes on as it does.
    talk.jump(60_000);
    let sent = talk.says("Run the tests.");
    talk.answers(&sent, NEXT);
    assert_eq!(talk.voice.said(), vec![REPLY.to_string(), NEXT.to_string()], "the reply that was cut is not read again");
    assert_eq!(talk.voice.said_through(), vec![1, 2]);
    assert_eq!(talk.snap().phase, Phase::Speaking);
    talk.voice_ends();
    assert_eq!(talk.snap().phase, Phase::Idle);
}

#[test]
fn a_held_key_whose_recognizer_ended_by_itself_in_under_a_second_and_whose_input_is_lost_before_the_release_sends_nothing_and_keeps_the_words_once_for_the_person() {
    let mut talk = Talk::new(Agent::Claude, Fake::english(), Config::default());
    talk.holds_while_the_recognizer_ends_by_itself("run the tests");
    // The input goes with the key still down. Windows says so at two looks of the meter, and the second is not taken: the loss is told once, with no words of its own, since the words were said.
    talk.pc.reads(vec![Reading::Lost, Reading::Lost]);
    let sent = talk.until("the conversation says that the input is gone", |snapshot| snapshot.notice == Some(Notice::Failed(Trouble::DeviceLost.say())));
    assert_eq!(sent, None, "a loss sends nothing");
    let shown = talk.snap();
    assert_eq!((shown.phase, shown.words.as_str()), (Phase::Idle, ""), "what was on the screen is let go of with the talk");
    assert_eq!(shown.kept, Some(Kept { text: "run the tests".into(), why: KeptWhy::NotSent(Refusal::Declined(Trouble::DeviceLost.say())) }), "the words were said in full: they are kept, once");
    assert!(shown.kept_ways.resend, "and the person is offered them");
    assert_eq!(talk.turns.unsent().as_deref(), Some("run the tests"), "the end of the call would hand them to the composer, and not take them away");
    // The meter is let go of with the loss, and the recognizer was closed once, when it ended, and never asked for anything.
    wait_until("the meter is let go of", || talk.pc.watching() == 0);
    {
        let script = talk.pc.script();
        assert_eq!((script.readings.len(), script.abort_asked, script.finish_asked), (1, 1, 0), "the second reading was never taken");
    }
    assert_eq!((talk.pc.opened().len(), talk.pc.released()), (1, 1));
    // The key is let go after the loss: that is the end of a talk that is over, and it sends nothing. Nothing listens behind the person's back, however long they wait.
    talk.jump(900);
    let at = talk.at();
    assert_eq!(talk.turns.key_up(at), None);
    for _ in 0..30 {
        talk.jump(1000);
        assert_eq!(talk.look(), None, "nothing is sent after a loss");
    }
    assert_eq!(talk.pc.opened().len(), 1, "nothing is opened again by itself");
    let shown = talk.snap();
    assert_eq!((shown.phase, shown.notice), (Phase::Idle, None), "the loss was told once, and is not told again");
    assert_eq!(shown.kept.as_ref().map(|kept| kept.text.as_str()), Some("run the tests"), "the words wait for the person");
    // The person sends them again, on their word: once, as a message of its own, and they are not kept a second time.
    let at = talk.at();
    let again = talk.turns.resend(at).expect("sent again, on the person's word");
    assert_eq!(again.text, "run the tests");
    assert_eq!(talk.turns.resend(at), None, "and only once");
    assert_eq!(talk.snap().kept, None);
}

#[test]
fn a_press_after_an_input_was_lost_under_a_talk_that_ended_by_itself_is_heard_on_a_capture_of_its_own_and_only_what_is_said_now_goes() {
    let mut talk = Talk::new(Agent::Claude, Fake::english(), Config::default());
    talk.holds_while_the_recognizer_ends_by_itself("run the tests");
    let stamp = talk.pc.stamp();
    talk.pc.reads(vec![Reading::Lost]);
    let sent = talk.until("the conversation says that the input is gone", |snapshot| snapshot.notice == Some(Notice::Failed(Trouble::DeviceLost.say())));
    assert_eq!(sent, None, "a loss sends nothing");
    talk.jump(900);
    let at = talk.at();
    assert_eq!(talk.turns.key_up(at), None);
    wait_until("the meter is let go of", || talk.pc.watching() == 0);
    // What the first recognizer says late is nobody's: it waits where the next one looks, and is not taken for what that one hears.
    talk.pc.tell_for(stamp, Event::Phrase { text: "and quit".into(), at: Some(2) });
    talk.pc.tell_for(stamp, Event::Trouble(Trouble::DeviceLost));
    talk.pc.tell_for(stamp, Event::Ended);
    // The next press is on the input that is there now, a capture of its own, and what is said into it is all that goes.
    talk.jump(5000);
    let sent = talk.says("and the linter");
    assert_eq!(sent.text, "and the linter", "nothing of the first talk is in it");
    assert_eq!(talk.pc.opened().len(), 2);
    assert_ne!(talk.pc.stamp(), stamp, "it was heard by a recognizer of its own");
    assert_eq!(talk.snap().kept, None, "the words that were kept are not kept to be sent a second time");
    let at = talk.at();
    assert_eq!(talk.turns.resend(at), None);
}

#[test]
fn a_talk_that_the_person_cancels_while_only_its_meter_is_kept_is_let_go_of_cleanly_and_the_next_press_hears_a_capture_of_its_own() {
    let mut talk = Talk::new(Agent::Claude, Fake::english(), Config::default());
    talk.holds_while_the_recognizer_ends_by_itself("delete every file");
    let stamp = talk.pc.stamp();
    let at = talk.at();
    assert_eq!(talk.turns.cancel(at), None);
    // The meter is let go of at once. The recognizer was closed once, when it ended, and is not closed again, and nothing looks at the input after the person has let go of the talk.
    wait_until("the meter is let go of", || talk.pc.watching() == 0);
    {
        let script = talk.pc.script();
        assert_eq!((script.abort_asked, script.finish_asked), (1, 0));
    }
    let looked = talk.pc.watched();
    std::thread::sleep(Duration::from_millis(100));
    assert_eq!(talk.pc.watched(), looked, "nothing looks at it again");
    let shown = talk.snap();
    assert_eq!((shown.phase, shown.notice, shown.kept), (Phase::Idle, None, None), "a talk that is cancelled sends nothing, and says nothing of it");
    // The key is let go after it: that sends nothing either, and the words that were said are nobody's.
    talk.jump(900);
    let at = talk.at();
    assert_eq!(talk.turns.key_up(at), None);
    for _ in 0..30 {
        talk.jump(100);
        assert_eq!(talk.look(), None, "nothing is sent after a cancel");
    }
    assert_eq!(talk.pc.opened().len(), 1);
    // What the first recognizer says late is nobody's, and the next press is heard on a capture of its own.
    talk.pc.tell_for(stamp, Event::Phrase { text: "and quit".into(), at: Some(2) });
    talk.pc.tell_for(stamp, Event::Ended);
    talk.jump(5000);
    let sent = talk.says("never mind");
    assert_eq!(sent.text, "never mind", "nothing of the first talk is in it");
    assert_eq!(talk.pc.opened().len(), 2);
}

#[test]
fn a_held_key_whose_recognizer_ended_by_itself_in_under_a_second_sends_the_words_once_at_the_release_and_lets_go_of_the_meter() {
    let mut talk = Talk::new(Agent::Claude, Fake::english(), Config::default());
    talk.holds_while_the_recognizer_ends_by_itself("run the tests");
    // Nothing goes while the key is down, and the meter is kept for as long as it is: the input is there, and it is all that is looked at.
    for _ in 0..10 {
        talk.jump(50);
        assert_eq!(talk.look(), None);
    }
    assert_eq!(talk.pc.watching(), 1);
    talk.jump(500);
    let at = talk.at();
    let sent = talk.turns.key_up(at).or_else(|| talk.until("the words go", |_| false)).expect("the words go when the key is let go");
    assert_eq!(sent.text, "run the tests", "once, and as they were said");
    // The talk is let go of with them: the meter is dropped, nothing is asked of the recognizer, and what the meter would say now is nobody's.
    wait_until("the meter is let go of", || talk.pc.watching() == 0);
    {
        let script = talk.pc.script();
        assert_eq!((script.abort_asked, script.finish_asked), (1, 0));
    }
    let looked = talk.pc.watched();
    std::thread::sleep(Duration::from_millis(100));
    assert_eq!(talk.pc.watched(), looked, "nothing looks at it again");
    for _ in 0..20 {
        talk.jump(100);
        assert_eq!(talk.look(), None, "and nothing goes a second time");
    }
    assert_eq!(talk.pc.opened().len(), 1);
}
