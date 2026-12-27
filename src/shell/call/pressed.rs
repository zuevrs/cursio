//! A press by voice, on the window's side of it (`voice::turns::Press`).
//!
//! The conversation decides, before anything goes, that the words are the one order to press a button of the window that the Thread was lent, and hands them here in place of the Thread (`Submission::press`).
//! This hands the press to the host (`attended_host::station::voice_press`) on a thread of its own, so that neither the beat of the call nor the window waits for it, and brings back what it came to for the
//! conversation to say: that it was pressed only where the host proved it, that the host refused it, or that it could not be proved. The host is asked once. What it does not answer in time is told as not
//! confirmed and is never asked again, and nothing of the order is ever sent to the Thread in its place.

mod recipient;

use super::*;
use crate::voice::turns::Press;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

/// How long the host is given to say what a press came to before the call says that it is not confirmed and the host is told to stop.
const ASKED_FOR: Duration = Duration::from_secs(20);

/// What the host said of a press, left for the beat to bring to the conversation.
struct Done {
    turn: TurnId,
    title: String,
    /// The flag that the conversation sets when it gives the press up: what comes of it is then let go of.
    cancelled: Arc<AtomicBool>,
    /// Some(true) where the host proved the press, Some(false) where it refused it, None where it could not tell.
    outcome: crate::screen::attended_host::station::PressResult,
}

/// A press that was handed to the host and has not come back yet.
struct Out {
    turn: TurnId,
    title: String,
    since: Instant,
    cancelled: Arc<AtomicBool>,
}

/// Where the threads that make presses leave what became of them, until the beat takes it.
#[derive(Clone, Default)]
struct Sink(Arc<Mutex<Vec<Done>>>);

impl Sink {
    fn finish(&self, done: Done) {
        self.0.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).push(done);
    }

    fn take(&self) -> Vec<Done> {
        std::mem::take(&mut *self.0.lock().unwrap_or_else(|poisoned| poisoned.into_inner()))
    }
}

/// What the window keeps of the presses of a conversation.
#[derive(Default)]
pub(super) struct Presses {
    done: Sink,
    out: Vec<Out>,
}

/// What the conversation says of a press, by what the host said of it: that it was pressed, as the strip says of a step that was done, that it could not be, or that it could not be told. Only the first is a claim
/// that the button was pressed, and only the host's proof makes it.
pub(super) fn words(language: &str, title: &str, outcome: Option<bool>) -> String {
    let key = match outcome {
        Some(true) => tr_const!("Clicked {what}"),
        Some(false) => tr_const!("Not clicked: {what}"),
        None => tr_const!("Not confirmed: {what}"),
    };
    crate::i18n::spoken_reply(language, key, &[("what", &title.trim())])
}

/// One press on its way to the host.
struct Ask {
    sink: Sink,
    thread: String,
    turn: TurnId,
    press: Press,
}

impl Ask {
    /// The host is asked, once, and what it came to is left for the beat. It runs on a thread of its own, so that nothing waits for the host.
    fn run(self) {
        let outcome = by_the_host(&self.thread, &self.press);
        self.sink.finish(Done { turn: self.turn, title: self.press.title, cancelled: self.press.cancelled, outcome });
    }
}

/// Runs the ask on a thread of its own, and whether it was started. A test has its host stand in for it (`stand_in`), which runs it where it stands unless the test made the host slow.
#[cfg(not(test))]
fn apart(ask: Ask) -> bool {
    std::thread::Builder::new().name("voice-press".into()).spawn(move || ask.run()).is_ok()
}

#[cfg(test)]
fn apart(ask: Ask) -> bool {
    stand_in::carry_out(ask);
    true
}

/// The host is asked to press `press.title` in the window of `thread` that the lease of `press.mark` lent. It answers when it has proved the press, refused it, or could not tell, and stops where the flag says
/// that the press was given up.
#[cfg(not(test))]
fn by_the_host(thread: &str, press: &Press) -> crate::screen::attended_host::station::PressResult {
    crate::screen::attended_host::station::press_result(thread, &press.mark, &press.title, &press.cancelled)
}

#[cfg(test)]
fn by_the_host(_thread: &str, _press: &Press) -> crate::screen::attended_host::station::PressResult {
    Ok(stand_in::answer())
}

/// The press goes to the host on a thread of its own. A thread that cannot be started comes to a press that was not made: it was not handed to the host, and it is not handed to anyone else.
fn dispatch(sink: &Sink, thread: String, turn: TurnId, press: Press) {
    let refused = Done { turn, title: press.title.clone(), cancelled: press.cancelled.clone(), outcome: Ok(Some(false)) };
    if !apart(Ask { sink: sink.clone(), thread, turn, press }) {
        sink.finish(refused);
    }
}

impl Shell {
    /// The press that the conversation decided on goes to the host, once, and what it comes to is brought to the conversation by the beat (`call_presses_over`). Nothing is sent to the Thread, and nothing is sent
    /// to it afterwards whatever the host says: a Thread that cannot be named any more comes to a press that was not made.
    pub(super) fn call_press(&mut self, turn: TurnId, press: Press, workspace: &Entity<Workspace>, pane: PaneId, cx: &mut Context<Self>) {
        // The pane can still show the old chat after an account switch.
        // Never dispatch under that client's lease or redirect to a new tab.
        let source = workspace.read(cx);
        let chat = source.voice_chat_to_say(pane, cx).map(|(chat, moved)| {
            (crate::screen::attended::thread_name(chat.entity_id().as_u64()), moved)
        });
        let target = source.voice_target(pane, cx).ok();
        let thread = recipient::recipient(
            self.talk.turns.as_ref().and_then(|turns| turns.binding()),
            target.as_ref().map(|target| &target.binding),
            chat,
            self.call_thread_in_front(cx),
        );
        let since = self.call_clock();
        let presses = &mut self.talk.presses;
        match thread {
            Some(thread) => {
                presses.out.push(Out { turn, title: press.title.clone(), since, cancelled: press.cancelled.clone() });
                dispatch(&presses.done, thread, turn, press);
            }
            None => presses.done.finish(Done { turn, title: press.title, cancelled: press.cancelled, outcome: Ok(Some(false)) }),
        }
    }

    /// What the host came to for the presses that were handed to it since the last beat, told to the conversation, which says it once as the answer to what was asked. A press that the host has not answered
    /// in `ASKED_FOR` is told as not confirmed, and the host is told to stop. What comes for a press that the conversation gave up is let go of.
    pub(super) fn call_presses_over(&mut self, now: Instant) -> Vec<Submission> {
        let presses = &mut self.talk.presses;
        let language = self.talk.turns.as_ref().map(|turns| turns.reply_language()).unwrap_or_default();
        let mut told: Vec<(TurnId, String)> = Vec::new();
        for done in presses.done.take() {
            presses.out.retain(|out| out.turn != done.turn);
            if !done.cancelled.load(Ordering::SeqCst) {
                let reply = match done.outcome {
                    Ok(outcome) => words(language, &done.title, outcome),
                    Err(_) => crate::i18n::spoken_reply(language, tr_const!("Button out of view. I stopped. Uncover it and ask again in the Thread."), &[]),
                };
                told.push((done.turn, reply));
            }
        }
        presses.out.retain(|out| {
            if now.saturating_duration_since(out.since) < ASKED_FOR {
                return true;
            }
            // The flag was set by nobody if it was not set before: the host stops, and the person is told that it is not confirmed.
            if !out.cancelled.swap(true, Ordering::SeqCst) {
                told.push((out.turn, words(language, &out.title, None)));
            }
            false
        });
        let mut submissions = Vec::new();
        if let Some(turns) = self.talk.turns.as_mut() {
            for (turn, said) in told {
                submissions.extend(turns.pressed(turn, Some(said), now));
            }
        }
        submissions
    }
}

/// What the host is in a test: it answers what a test says to each press, and keeps what it was asked. The one host of the process stands for one test at a time.
#[cfg(test)]
pub(super) mod stand_in {
    use super::Ask;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{Arc, Mutex, MutexGuard};

    /// What was asked of the host: the Thread, the yes that the window was lent under, and the title of the button.
    pub(crate) type Asked = (String, String, String);

    struct Host {
        answer: Option<bool>,
        asked: Vec<Asked>,
        /// The flag that each press was asked with, in order: it is set where the window gives the press up.
        flags: Vec<Arc<AtomicBool>>,
        /// Where the host is slow: what it is asked is kept, and it comes to it when the test lets it (`Standing::answers`).
        slow: bool,
        kept: Vec<Ask>,
    }

    impl Host {
        const fn new(answer: Option<bool>) -> Host {
            Host { answer, asked: Vec::new(), flags: Vec::new(), slow: false, kept: Vec::new() }
        }
    }

    static HOST: Mutex<Host> = Mutex::new(Host::new(None));
    static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());

    fn host() -> MutexGuard<'static, Host> {
        HOST.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// The host as a test has it, for as long as it is kept.
    pub(crate) struct Standing {
        _alone: MutexGuard<'static, ()>,
    }

    /// The host says `answer` to each press, from now until the guard goes.
    pub(crate) fn says(answer: Option<bool>) -> Standing {
        let alone = ONE_AT_A_TIME.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        *host() = Host::new(answer);
        Standing { _alone: alone }
    }

    impl Standing {
        /// What the host was asked since it was set up, in order.
        pub(crate) fn asked(&self) -> Vec<Asked> {
            host().asked.clone()
        }

        /// Whether the window gave up each press that the host was asked, in order.
        pub(crate) fn given_up(&self) -> Vec<bool> {
            host().flags.iter().map(|flag| flag.load(Ordering::SeqCst)).collect()
        }

        /// The host is slow from now on: it is asked, and says nothing until the test lets it (`answers`).
        pub(crate) fn slow(&self) {
            host().slow = true;
        }

        /// The slow host comes to what it was asked, late.
        pub(crate) fn answers(&self) {
            let kept = std::mem::take(&mut host().kept);
            for ask in kept {
                ask.run();
            }
        }
    }

    /// A press reaches the host: it is asked, and it answers where it stands unless it is slow.
    pub(super) fn carry_out(ask: Ask) {
        let mut at_host = host();
        at_host.asked.push((ask.thread.clone(), ask.press.mark.clone(), ask.press.title.clone()));
        at_host.flags.push(ask.press.cancelled.clone());
        if at_host.slow {
            at_host.kept.push(ask);
            return;
        }
        drop(at_host);
        ask.run();
    }

    /// What the host says to the press that it is asked now.
    pub(super) fn answer() -> Option<bool> {
        host().answer
    }
}
