//! The window's part of a spoken conversation with an agent (`voice::turns`; the panel it draws is `call_panel`).
//!
//! The conversation itself decides what to do at each moment, and knows nothing of a window. This is what the window does for it: it begins one when a person asks at a Thread's microphone, gives it
//! the key and the person's other asks, tells it what the Thread is and what the agent said, hands the words it has to the Thread by the way of its own (`ChatView::say_by_voice`, never the field), and
//! draws what it says of itself. It never answers an approval and never sends a thing twice: what the Thread does not take stays with the person.
//!
//! Dictation (`voice`) is left as it is. While a conversation is going on (not paused, not over) the key of dictation is the conversation's and a tap on the microphone says so; while dictation has the
//! microphone the conversation does not open it (`Turns::mic_taken`). The first conversation shows what it does with the voice before any microphone is asked for, once.

use super::*;
use crate::call_panel::{CallPanel, CallPanelEvent, Model, What};
use crate::layout::PaneId;
use crate::session::{Attempt, Outcome};
use crate::voice::call::{self, Unavailable};
use crate::voice::turns::{Config, Look, Mode, Phase, Place as Where, Refusal, Snapshot, Submission, Submitted, TurnId, Turns};
use std::time::SystemTime;

/// How often the conversation is looked after while it lasts: the devices are asked what happened and time goes on for it.
const BEAT: Duration = Duration::from_millis(100);
/// How often the Thread is looked at when nothing that it said asked for a look sooner.
const LOOK_EVERY: Duration = Duration::from_millis(500);

/// What the window keeps for a conversation.
#[derive(Default)]
pub(super) struct Talk {
    turns: Option<Turns>,
    seat: Option<Seat>,
    beating: bool,
    task: Option<Task<()>>,
    /// What a test puts where the system's microphone and voice would be, used by the next conversation.
    #[cfg(test)]
    pub(super) devices: Option<Turns>,
    /// Where a test says that the explanation of a first conversation is kept.
    #[cfg(test)]
    pub(super) folder: Option<std::path::PathBuf>,
    /// The clock of a test: the conversation is told this time and no other.
    #[cfg(test)]
    pub(super) clock: Option<std::rc::Rc<std::cell::Cell<Instant>>>,
}

/// The conversation that is on (or about to begin), and what is tied to it.
struct Seat {
    workspace: Entity<Workspace>,
    pane: PaneId,
    panel: Entity<CallPanel>,
    _events: Subscription,
    agent: String,
    thread: String,
    computer: String,
    /// The explanation of a first conversation, while it is up: nothing has begun, and no microphone is asked for.
    intro: Option<Intro>,
    /// The person chose to talk hands-free: it is switched on once the conversation has begun.
    hands_free: bool,
    /// What the agent last said aloud, for the panel to show when nothing else is.
    reply: String,
    /// The message that the Thread was handed, until the line has said what became of it.
    followed: Option<Followed>,
    focus: Option<bool>,
    dictating: bool,
    closed: bool,
    looked: Option<Instant>,
    wall: (SystemTime, Instant),
    shown: Option<Model>,
    /// When the conversation began, and how many whole seconds it had lasted when it was last looked at (it stops counting when it is over).
    began: Instant,
    lasted: u64,
    /// The voice of the window is the conversation's for as long as the seat is (see `HasTheVoice`).
    _voice: HasTheVoice,
}

/// A conversation that is on, or about to begin, has the voice: nothing is read aloud over it, and an answer that was being read is silenced (`voice::reader::floor`). The seat holds it, so that every way the
/// seat goes (the panel's End, a failure, the window closing) lets go of it.
struct HasTheVoice;

impl HasTheVoice {
    fn new() -> HasTheVoice {
        crate::voice::reader::floor::call_begins();
        HasTheVoice
    }
}

impl Drop for HasTheVoice {
    fn drop(&mut self) {
        crate::voice::reader::floor::call_ends();
    }
}

struct Intro {
    place: Where,
    input: Option<String>,
    language: String,
}

struct Followed {
    turn: TurnId,
    attempt: Attempt,
}

impl Shell {
    /// A person asked, at the microphone of the Thread of `pane`, for a conversation with its agent. Nothing is heard until they hold the key or the button.
    pub(super) fn begin_call(&mut self, source: &Entity<Workspace>, pane: PaneId, hands_free: bool, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(seat) = &self.talk.seat {
            // The one that is going on is shown and left alone: another is not begun over it, nor is it moved to the Thread that was asked for now.
            if seat.workspace == *source && seat.pane == pane {
                seat.panel.update(cx, |panel, cx| panel.take_keyboard(window, cx));
                if hands_free {
                    self.call_do(window, cx, |turns, now| turns.hands_free(true, now));
                }
            } else {
                let text = crate::call_panel::unavailable_words(&Unavailable::Taken, &seat.agent);
                self.say_own_words(source, &text, true, window, cx);
            }
            return;
        }
        let taken = self.voice.has_the_microphone();
        let target = call::may_begin(self.config.voice.enabled, taken).and_then(|()| source.read(cx).voice_target(pane, cx));
        let target = match target {
            Ok(target) => target,
            Err(why) => {
                let agent = match &why {
                    Unavailable::OtherAgent(name) => name.clone(),
                    _ => String::new(),
                };
                let text = crate::call_panel::unavailable_words(&why, &agent);
                self.say_own_words(source, &text, true, window, cx);
                return;
            }
        };
        let language = self.call_language();
        let intro = (!self.call_intro_seen()).then(|| {
            let limits = crate::voice::turns::recognition(&language);
            Intro { place: limits.place(self.config.voice.on_device), input: limits.input.clone(), language: limits.language.clone() }
        });
        let theme = source.read(cx).theme;
        let model = Model {
            agent: target.agent.clone(),
            thread: target.thread.clone(),
            computer: target.computer.clone(),
            away: false,
            key: self.call_key_words(),
            lasted: 0,
            what: match &intro {
                Some(intro) => What::Intro { place: intro.place, input: intro.input.clone(), language: intro.language.clone() },
                None => What::Call { snapshot: Box::new(blank_snapshot(&target)), reply: String::new() },
            },
        };
        let panel = cx.new(|cx| CallPanel::new(theme, model, cx));
        let events = cx.subscribe_in(&panel, window, Self::on_call_panel);
        let now = self.call_clock();
        self.talk.seat = Some(Seat {
            workspace: source.clone(),
            pane,
            panel,
            _events: events,
            agent: target.agent.clone(),
            thread: target.thread.clone(),
            computer: target.computer.clone(),
            intro,
            hands_free,
            reply: String::new(),
            followed: None,
            focus: None,
            dictating: false,
            closed: false,
            looked: None,
            wall: (SystemTime::now(), now),
            shown: None,
            began: now,
            lasted: 0,
            _voice: HasTheVoice::new(),
        });
        if self.talk.seat.as_ref().is_some_and(|seat| seat.intro.is_none()) {
            self.call_start(window, cx);
        }
        self.call_refresh(now, cx);
        cx.notify();
    }

    /// The conversation begins: its engine is tied to the Thread that was found, and the Thread starts to keep what its agent says.
    fn call_start(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some((workspace, pane)) = self.talk.seat.as_ref().map(|seat| (seat.workspace.clone(), seat.pane)) else { return };
        let now = self.call_clock();
        let target = match workspace.read(cx).voice_target(pane, cx) {
            Ok(target) => target,
            Err(why) => {
                self.call_failed(&why, window, cx);
                return;
            }
        };
        // Hands-free is only ever on by the person's own choice (the menu's row, or the panel's switch); the engine is told that they may, so that the switch of the panel works.
        let config = Config { hands_free: true, language: self.call_language(), on_device: self.config.voice.on_device, ..Config::default() };
        let turns = match self.talk.turns.take() {
            Some(turns) => turns,
            None => self.call_devices(),
        };
        let mut turns = turns;
        match turns.start(target.binding.clone(), config, target.look(), now) {
            Ok(_) => {}
            Err(_) => {
                self.talk.turns = Some(turns);
                self.call_failed(&Unavailable::NotAThread, window, cx);
                return;
            }
        }
        workspace.update(cx, |workspace, cx| workspace.voice_tap(pane, true, cx));
        // The engine begins in hands-free when it is allowed it, so a conversation that the person did not ask to be hands-free is put back to push to talk: the key that is held is
        // their turn, and the microphone is not opened by anything but the key.
        let wants_hands_free = self.talk.seat.as_ref().is_some_and(|seat| seat.hands_free);
        let _ = turns.hands_free(wants_hands_free, now);
        self.talk.turns = Some(turns);
        if let Some(seat) = self.talk.seat.as_mut() {
            seat.intro = None;
            seat.wall = (SystemTime::now(), now);
            seat.began = now;
        }
        self.call_beat_on(window, cx);
    }

    /// The system's devices, or a test's.
    fn call_devices(&mut self) -> Turns {
        #[cfg(test)]
        if let Some(turns) = self.talk.devices.take() {
            return turns;
        }
        Turns::system()
    }

    /// A conversation that could not begin, or can no longer be held: the panel goes and the person is told, in the words the window uses for the same thing.
    fn call_failed(&mut self, why: &Unavailable, window: &mut Window, cx: &mut Context<Self>) {
        let source = self.talk.seat.as_ref().map(|seat| (seat.workspace.clone(), seat.agent.clone()));
        self.end_call(window, cx);
        if let Some((workspace, agent)) = source {
            let text = crate::call_panel::unavailable_words(why, &agent);
            self.say_own_words(&workspace, &text, true, window, cx);
        }
    }

    /// The conversation is over, whichever way: the microphone is let go of before anything else is done, the voice stops, the Thread is no longer listened to and the panel goes.
    pub(super) fn end_call(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let now = self.call_clock();
        // A person who pressed the panel's own button has the keyboard there: it goes back to the Thread in front, or typing would go nowhere.
        let had_keyboard = self.talk.seat.as_ref().is_some_and(|seat| seat.panel.read(cx).has_keyboard(window, cx));
        if let Some(mut turns) = self.talk.turns.take() {
            turns.end(now);
            self.talk.turns = Some(turns);
        }
        if let Some(seat) = self.talk.seat.take() {
            seat.workspace.update(cx, |workspace, cx| workspace.voice_tap(seat.pane, false, cx));
        }
        self.talk.task = None;
        self.talk.beating = false;
        if had_keyboard && let Some(workspace) = self.workspace() {
            workspace.update(cx, |workspace, cx| workspace.voice_return_keyboard(window, cx));
        }
        cx.notify();
    }

    /// The first explanation was read and the conversation may begin.
    fn call_intro_answered(&mut self, begin: bool, window: &mut Window, cx: &mut Context<Self>) {
        if !begin {
            self.end_call(window, cx);
            return;
        }
        self.call_mark_intro_seen();
        self.call_start(window, cx);
        let now = self.call_clock();
        self.call_refresh(now, cx);
    }

    // ---- what the window gives it -------------------------------------------------------------------------------------------

    fn call_clock(&self) -> Instant {
        #[cfg(test)]
        if let Some(clock) = &self.talk.clock {
            return clock.get();
        }
        Instant::now()
    }

    fn call_folder(&self) -> std::path::PathBuf {
        #[cfg(test)]
        if let Some(folder) = &self.talk.folder {
            return folder.clone();
        }
        crate::config::data_dir()
    }

    fn call_intro_seen(&self) -> bool {
        call::intro_seen_in(&self.call_folder())
    }

    fn call_mark_intro_seen(&self) {
        call::mark_intro_seen_in(&self.call_folder());
    }

    /// The language that the recognizer listens in, as dictation's settings give it.
    #[cfg(any(target_os = "macos", test))]
    fn call_language(&self) -> String {
        crate::voice::language_for(&self.config.voice.language, crate::keymap::live::layout().and_then(|layout| layout.typing_language()))
    }

    #[cfg(not(any(target_os = "macos", test)))]
    fn call_language(&self) -> String {
        String::new()
    }

    /// The key that talks, as the settings give it, for the panel's hint.
    fn call_key_words(&self) -> String {
        crate::hotkey::parse(&self.config.voice.key).map(|key| key.describe()).unwrap_or_default()
    }

    /// A conversation is on and it is not standing still or over: the key of dictation is its.
    pub(super) fn call_owns_the_key(&self) -> bool {
        let Some(seat) = &self.talk.seat else { return false };
        if seat.intro.is_some() {
            return false;
        }
        let now = self.call_clock();
        self.talk.turns.as_ref().and_then(|turns| turns.snapshot(now)).is_some_and(|snapshot| !matches!(snapshot.phase, Phase::Paused(_) | Phase::Ended(_)))
    }

    /// The dictation key went down or came up, and the conversation has it: held while talking, or, where the person set the key to toggle, pressed to begin and pressed to end.
    pub(super) fn call_hotkey(&mut self, down: bool, window: &mut Window, cx: &mut Context<Self>) {
        if self.config.voice.mode != crate::config::VoiceMode::Toggle {
            self.call_talk(down, window, cx);
            return;
        }
        if !down {
            return;
        }
        let now = self.call_clock();
        let snapshot = self.talk.turns.as_ref().and_then(|turns| turns.snapshot(now));
        // Hands-free answers each press itself (it listens, or drops what it is hearing), whichever way the key is set: a press never means "let go" there.
        let hands_free = snapshot.as_ref().is_some_and(|snapshot| snapshot.mode == Mode::HandsFree);
        let listening = snapshot.is_some_and(|snapshot| snapshot.listening);
        self.call_talk(hands_free || !listening, window, cx);
    }

    /// The person's turn to talk begins (the key or the panel's button went down) or ends (it came up).
    fn call_talk(&mut self, down: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.call_do(window, cx, |turns, now| if down { turns.key_down(false, false, now) } else { turns.key_up(now) });
    }

    /// The window came to the front or left it, as the app counts that (`notify::window_active`, which a script may set).
    pub(super) fn call_focus(&mut self, window: &Window, cx: &mut Context<Self>) {
        let active = crate::notify::window_active(window) && self.visible;
        let Some(seat) = self.talk.seat.as_mut() else { return };
        if seat.focus == Some(active) {
            return;
        }
        seat.focus = Some(active);
        let now = self.call_clock();
        let Some(turns) = self.talk.turns.as_mut() else { return };
        let submission = turns.focus(active, now);
        self.call_after(submission, now, cx);
    }

    /// Does what the person asked of the engine, hands on what it gives back, and draws.
    fn call_do(&mut self, window: &mut Window, cx: &mut Context<Self>, act: impl FnOnce(&mut Turns, Instant) -> Option<Submission>) {
        let now = self.call_clock();
        if self.talk.seat.as_ref().is_none_or(|seat| seat.intro.is_some()) {
            return;
        }
        let Some(turns) = self.talk.turns.as_mut() else { return };
        let submission = act(turns, now);
        if let Some(submission) = submission {
            self.call_submit(submission, window, cx);
        }
        self.call_refresh(now, cx);
        self.call_beat_on(window, cx);
    }

    /// Words that the engine gave back from a call that has no window at hand (the focus): they are handed over the next time there is one, which is the next beat.
    fn call_after(&mut self, submission: Option<Submission>, now: Instant, cx: &mut Context<Self>) {
        if let Some(submission) = submission {
            // Nothing a change of focus gives back can be words: the engine drops what was being said when the window is left. A message that does come is refused rather than sent unseen.
            if let Some(turns) = self.talk.turns.as_mut() {
                let _ = turns.submitted(submission.turn, Submitted::Refused(Refusal::NotReady), now);
            }
        }
        self.call_refresh(now, cx);
    }

    /// The words of a conversation go to the Thread, by the way that is the conversation's alone, and the Thread's answer is waited for on the next beats.
    fn call_submit(&mut self, submission: Submission, _window: &mut Window, cx: &mut Context<Self>) {
        let mut next = Some(submission);
        let mut turns_taken = 0;
        while let Some(submission) = next.take() {
            turns_taken += 1;
            if turns_taken > 4 {
                break;
            }
            let Some((workspace, pane)) = self.talk.seat.as_ref().map(|seat| (seat.workspace.clone(), seat.pane)) else { return };
            let now = self.call_clock();
            // The Thread is asked outside an update of the window's model: it reads the model while it checks the words (where it would be started, which choice the first message has), and a
            // model that is being updated cannot be read.
            let chat = workspace.read(cx).voice_chat_to_say(pane, cx);
            let said = match chat {
                Some((chat, account_moved)) => chat.update(cx, |chat, cx| chat.say_by_voice(&submission.text, account_moved, cx)),
                None => Err(Refusal::NoText),
            };
            match said {
                Ok(attempt) => {
                    if let Some(seat) = self.talk.seat.as_mut() {
                        seat.followed = Some(Followed { turn: submission.turn, attempt });
                    }
                }
                Err(refusal) => {
                    if let Some(turns) = self.talk.turns.as_mut() {
                        next = turns.submitted(submission.turn, Submitted::Refused(refusal), now);
                    }
                }
            }
        }
    }

    // ---- the beat -----------------------------------------------------------------------------------------------------------

    /// Time goes on for the conversation while it lasts.
    fn call_beat_on(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.talk.beating || self.talk.seat.is_none() {
            return;
        }
        self.talk.beating = true;
        self.talk.task = Some(cx.spawn_in(window, async move |this, cx| {
            loop {
                cx.background_executor().timer(BEAT).await;
                let more = this.update_in(cx, |this, window, cx| this.call_beat(window, cx));
                if !matches!(more, Ok(true)) {
                    break;
                }
            }
        }));
    }

    fn call_beat(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let now = self.call_clock();
        let more = self.call_tick_at(now, window, cx);
        if !more {
            self.talk.beating = false;
        }
        more
    }

    /// One beat, at `now`: what the Mac did, what the window did, what the Thread said, what became of the words, and the devices. Whether there is more to look after.
    pub(super) fn call_tick_at(&mut self, now: Instant, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some((workspace, pane, listened)) = self.talk.seat.as_ref().map(|seat| (seat.workspace.clone(), seat.pane, seat.intro.is_none())) else { return false };
        if !listened || self.talk.turns.is_none() {
            return false;
        }
        self.call_watch_sleep(now);
        self.call_focus(window, cx);
        let dictating = self.voice.has_the_microphone();
        let here = workspace.read(cx).voice_pane_is_here(pane);
        // Whatever the engine hands back is handed on, each of them: none is dropped for another.
        let mut submissions: Vec<Submission> = Vec::new();
        let mut asked_for_a_look = false;
        if let Some(turns) = self.talk.turns.as_mut()
            && let Some(seat) = self.talk.seat.as_mut()
        {
            if seat.dictating != dictating {
                seat.dictating = dictating;
                submissions.extend(turns.mic_taken(dictating, now));
            }
            if !here && !seat.closed {
                seat.closed = true;
                submissions.extend(turns.thread_closed(now));
            }
        }
        // What became of the words that the Thread was handed.
        let followed = self.talk.seat.as_ref().and_then(|seat| seat.followed.as_ref().map(|followed| (followed.turn, followed.attempt)));
        if let Some((turn, attempt)) = followed
            && let Some(outcome) = workspace.read(cx).voice_outcome(pane, attempt, cx)
        {
            let verdict = match outcome {
                Outcome::Heard => Submitted::Accepted,
                Outcome::NotSent => Submitted::Refused(Refusal::LinkDown),
                Outcome::Unsure => Submitted::Uncertain,
            };
            if let Some(seat) = self.talk.seat.as_mut() {
                seat.followed = None;
            }
            if let Some(turns) = self.talk.turns.as_mut() {
                submissions.extend(turns.submitted(turn, verdict, now));
            }
            asked_for_a_look = true;
        }
        // What the agent said since the last beat, in the order it said it.
        if here {
            let events = workspace.update(cx, |workspace, cx| workspace.voice_events(pane, cx));
            asked_for_a_look |= !events.is_empty();
            if let Some(turns) = self.talk.turns.as_mut() {
                for event in &events {
                    submissions.extend(turns.thread_event(u64::from(pane), event, now));
                }
            }
        }
        // What the Thread is now: at every change that was heard, and every half second besides.
        let due = self.talk.seat.as_ref().is_some_and(|seat| seat.looked.is_none_or(|at| now.saturating_duration_since(at) >= LOOK_EVERY));
        if here && (due || asked_for_a_look) {
            let look: Look = workspace.read(cx).voice_look(pane, cx);
            if let Some(seat) = self.talk.seat.as_mut() {
                seat.looked = Some(now);
            }
            if let Some(turns) = self.talk.turns.as_mut() {
                submissions.extend(turns.observe(look, now));
            }
        }
        if let Some(turns) = self.talk.turns.as_mut() {
            submissions.extend(turns.tick(now));
        }
        for submission in submissions {
            self.call_submit(submission, window, cx);
        }
        self.call_refresh(now, cx);
        self.talk.turns.as_ref().is_some_and(|turns| turns.active())
    }

    /// The Mac slept if the wall clock went on and the clock that stops in sleep did not. (A test's clock is its own and has no such thing.)
    #[cfg(not(test))]
    fn call_watch_sleep(&mut self, now: Instant) {
        let Some(seat) = self.talk.seat.as_mut() else { return };
        let (then_wall, then_kept) = seat.wall;
        let wall = SystemTime::now();
        seat.wall = (wall, now);
        let gap = wall.duration_since(then_wall).unwrap_or_default();
        if call::slept(gap, now.saturating_duration_since(then_kept))
            && let Some(turns) = self.talk.turns.as_mut()
        {
            let _ = turns.sleep(now);
        }
    }

    #[cfg(test)]
    fn call_watch_sleep(&mut self, _now: Instant) {}

    /// The Mac went to sleep, as a test says it (the system tells a window nothing of it).
    #[cfg(test)]
    pub(super) fn call_slept(&mut self, cx: &mut Context<Self>) {
        let now = self.call_clock();
        if let Some(turns) = self.talk.turns.as_mut() {
            let _ = turns.sleep(now);
        }
        self.call_refresh(now, cx);
    }

    // ---- what is drawn --------------------------------------------------------------------------------------------------------

    /// The panel gets what the conversation says of itself, and where the person is in relation to it.
    fn call_refresh(&mut self, now: Instant, cx: &mut Context<Self>) {
        let Some(model) = self.call_model(now, cx) else { return };
        let Some(seat) = self.talk.seat.as_mut() else { return };
        if let What::Call { snapshot, .. } = &model.what
            && let Some(said) = snapshot.saying.clone().filter(|said| !said.trim().is_empty())
        {
            seat.reply = said;
        }
        let model = match model.what {
            What::Call { snapshot, .. } => {
                if !matches!(snapshot.phase, Phase::Ended(_)) {
                    seat.lasted = now.saturating_duration_since(seat.began).as_secs();
                }
                Model { lasted: seat.lasted, what: What::Call { snapshot, reply: seat.reply.clone() }, ..model }
            }
            _ => model,
        };
        if seat.shown.as_ref() == Some(&model) {
            return;
        }
        seat.shown = Some(model.clone());
        seat.panel.update(cx, |panel, cx| panel.set_model(model, cx));
        cx.notify();
    }

    fn call_model(&self, now: Instant, cx: &App) -> Option<Model> {
        let seat = self.talk.seat.as_ref()?;
        let in_front = self.workspace().as_ref() == Some(&seat.workspace) && seat.workspace.read(cx).voice_pane_in_front(seat.pane);
        let what = match &seat.intro {
            Some(intro) => What::Intro { place: intro.place, input: intro.input.clone(), language: intro.language.clone() },
            None => What::Call { snapshot: Box::new(self.talk.turns.as_ref().and_then(|turns| turns.snapshot(now))?), reply: seat.reply.clone() },
        };
        Some(Model { agent: seat.agent.clone(), thread: seat.thread.clone(), computer: seat.computer.clone(), away: !in_front, key: self.call_key_words(), lasted: 0, what })
    }

    /// What the conversation is doing, for a test and a script: `call: Codex, Thread, Listening, PushToTalk, muted false, ...`, or nothing where none is on. These are the words of a report and
    /// not those of the window, which a test does not pin.
    pub(super) fn describe_call(&self, cx: &App) -> String {
        let Some(model) = self.call_model(self.call_clock(), cx) else { return String::new() };
        let lasted = call::clock(self.talk.seat.as_ref().map_or(0, |seat| seat.lasted));
        match &model.what {
            What::Intro { .. } => format!("call: {}, {}, first time, lasted {}\n", model.agent, model.thread, lasted),
            What::Call { snapshot, .. } => format!(
                "call: {}, {}, {:?}, {:?}, muted {}, approval waits {}, words {:?}, kept {}, lasted {}\n",
                model.agent,
                model.thread,
                snapshot.phase,
                snapshot.mode,
                snapshot.muted,
                snapshot.ask_waits,
                snapshot.words,
                snapshot.kept.is_some(),
                lasted
            ),
        }
    }

    /// The panel, to be drawn over the window while a conversation is on.
    pub(super) fn call_panel_view(&self) -> Option<Entity<CallPanel>> {
        self.talk.seat.as_ref().map(|seat| seat.panel.clone())
    }

    /// What a press on the panel asks.
    fn on_call_panel(&mut self, _: &Entity<CallPanel>, event: &CallPanelEvent, window: &mut Window, cx: &mut Context<Self>) {
        self.call_panel_does(event, window, cx);
    }

    /// The same, for a press that is not made on the panel's own buttons (a test makes the asks of the panel without it).
    pub(super) fn call_panel_does(&mut self, event: &CallPanelEvent, window: &mut Window, cx: &mut Context<Self>) {
        match event {
            CallPanelEvent::TalkDown => self.call_talk(true, window, cx),
            CallPanelEvent::TalkUp => self.call_talk(false, window, cx),
            CallPanelEvent::Listen => self.call_do(window, cx, |turns, now| turns.listen(now)),
            CallPanelEvent::StopListening | CallPanelEvent::CancelPhrase | CallPanelEvent::Escape => self.call_do(window, cx, |turns, now| turns.cancel(now)),
            CallPanelEvent::StopSpeaking => self.call_do(window, cx, |turns, now| turns.interrupt(now)),
            CallPanelEvent::StopTask => {
                if let Some((workspace, pane)) = self.talk.seat.as_ref().map(|seat| (seat.workspace.clone(), seat.pane)) {
                    // Outside an update of the window's model, as the words are (`call_submit`).
                    if let Some(chat) = workspace.read(cx).voice_chat_to_stop(pane) {
                        chat.update(cx, |chat, cx| chat.stop_for_voice(cx));
                    }
                }
            }
            CallPanelEvent::Mute(on) => {
                let on = *on;
                self.call_do(window, cx, move |turns, now| turns.mute(on, now));
            }
            CallPanelEvent::HandsFree(on) => {
                let on = *on;
                self.call_do(window, cx, move |turns, now| turns.hands_free(on, now));
            }
            CallPanelEvent::Resume => self.call_do(window, cx, |turns, now| turns.resume(now)),
            CallPanelEvent::Resend => self.call_do(window, cx, |turns, now| turns.resend(now)),
            CallPanelEvent::Discard => self.call_do(window, cx, |turns, now| turns.discard(now)),
            CallPanelEvent::ShowThread => self.call_show_thread(window, cx),
            CallPanelEvent::End | CallPanelEvent::Close => self.end_call(window, cx),
            CallPanelEvent::Begin => self.call_intro_answered(true, window, cx),
            CallPanelEvent::NotNow => self.call_intro_answered(false, window, cx),
        }
    }

    /// The way back to the Thread that the conversation is with.
    fn call_show_thread(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some((workspace, pane)) = self.talk.seat.as_ref().map(|seat| (seat.workspace.clone(), seat.pane)) else { return };
        if let Some(ix) = self.position_of(&workspace) {
            self.select(ix, window, cx);
        }
        workspace.update(cx, |workspace, cx| workspace.voice_show(pane, window, cx));
        let now = self.call_clock();
        self.call_refresh(now, cx);
    }

    /// Dictation was asked for while a conversation has the key: it is not begun, and the pill says why.
    pub(super) fn call_refuses_dictation(&mut self, cx: &mut Context<Self>) -> bool {
        if !self.call_owns_the_key() {
            return false;
        }
        self.voice.notice(tr!("A call has the microphone. Use its button, or end it").to_string(), Instant::now());
        cx.notify();
        true
    }

    /// The window is quitting or closing: the microphone is let go of.
    pub(super) fn call_quit(&mut self, cx: &mut Context<Self>) {
        let now = self.call_clock();
        if let Some(turns) = self.talk.turns.as_mut() {
            turns.quit(now);
        }
        self.talk.seat = None;
        self.talk.task = None;
        self.talk.beating = false;
        cx.notify();
    }

    /// The conversation as it stands, for a test.
    #[cfg(test)]
    pub(super) fn call_snapshot(&self) -> Option<Snapshot> {
        self.talk.turns.as_ref().and_then(|turns| turns.snapshot(self.call_clock()))
    }

    /// What the panel was last given, for a test.
    #[cfg(test)]
    pub(super) fn call_panel_model(&self) -> Option<Model> {
        self.talk.seat.as_ref().and_then(|seat| seat.shown.clone())
    }
}

/// What a panel says before the engine has begun, which is a conversation that has not heard anything.
fn blank_snapshot(target: &call::Target) -> Snapshot {
    use crate::voice::turns::Call;
    Snapshot {
        call: Call(0),
        binding: target.binding.clone(),
        phase: Phase::Idle,
        mode: Mode::PushToTalk,
        armed: false,
        muted: false,
        listening: false,
        words: String::new(),
        saying: None,
        grace_left: None,
        levels: Vec::new(),
        notice: None,
        kept: None,
        ask_waits: false,
        reply_held: false,
    }
}

#[cfg(all(test, feature = "offscreen"))]
mod tests;
