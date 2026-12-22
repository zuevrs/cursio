//! A press by voice, on the window's side of it (`voice::turns::Press`).
//!
//! The conversation decides, before anything goes, that the words are the one order to press a button of the window that the Thread was lent, and hands them here in place of the Thread (`Submission::press`).
//! This hands the press to the host (`attended_host::station::voice_press`) on a thread of its own, so that neither the beat of the call nor the window waits for it, and brings back what it came to for the
//! conversation to say: that it was pressed only where the host proved it, that the host refused it, or that it could not be proved. The host is asked once. What it does not answer in time is told as not
//! confirmed and is never asked again, and nothing of the order is ever sent to the Thread in its place.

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
    outcome: Option<bool>,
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
fn words(title: &str, outcome: Option<bool>) -> String {
    let what = title.trim().to_string();
    match outcome {
        Some(true) => tr_f!("Clicked {what}", what = what),
        Some(false) => tr_f!("Not clicked: {what}", what = what),
        None => tr_f!("Not confirmed: {what}", what = what),
    }
}

/// Runs `job` on a thread of its own, and whether it was started. A test runs it where it stands, so that the next beat finds what it came to.
#[cfg(not(test))]
fn apart(job: impl FnOnce() + Send + 'static) -> bool {
    std::thread::Builder::new().name("voice-press".into()).spawn(job).is_ok()
}

#[cfg(test)]
fn apart(job: impl FnOnce() + Send + 'static) -> bool {
    job();
    true
}

/// The host is asked, once, to press `press.title` in the window of `thread` that the lease of `press.mark` lent. It answers when it has proved the press, refused it, or could not tell, and stops where the
/// flag says that the press was given up.
#[cfg(not(test))]
fn by_the_host(thread: &str, press: &Press) -> Option<bool> {
    crate::screen::attended_host::station::voice_press(thread, &press.mark, &press.title, &press.cancelled)
}

#[cfg(test)]
fn by_the_host(thread: &str, press: &Press) -> Option<bool> {
    stand_in::ask(thread, &press.mark, &press.title)
}

/// The press goes to the host on a thread of its own. A thread that cannot be started comes to a press that was not made: it was not handed to the host, and it is not handed to anyone else.
fn dispatch(sink: &Sink, thread: String, turn: TurnId, press: Press) {
    let refused = Done { turn, title: press.title.clone(), cancelled: press.cancelled.clone(), outcome: Some(false) };
    let kept = sink.clone();
    let started = apart(move || {
        let outcome = by_the_host(&thread, &press);
        kept.finish(Done { turn, title: press.title, cancelled: press.cancelled, outcome });
    });
    if !started {
        sink.finish(refused);
    }
}

impl Shell {
    /// The press that the conversation decided on goes to the host, once, and what it comes to is brought to the conversation by the beat (`call_presses_over`). Nothing is sent to the Thread, and nothing is sent
    /// to it afterwards whatever the host says: a Thread that cannot be named any more comes to a press that was not made.
    pub(super) fn call_press(&mut self, turn: TurnId, press: Press, workspace: &Entity<Workspace>, pane: PaneId, cx: &mut Context<Self>) {
        let thread = workspace.read(cx).voice_chat_to_say(pane, cx).map(|(chat, _)| crate::screen::attended::thread_name(chat.entity_id().as_u64()));
        let since = self.call_clock();
        let presses = &mut self.talk.presses;
        match thread {
            Some(thread) => {
                presses.out.push(Out { turn, title: press.title.clone(), since, cancelled: press.cancelled.clone() });
                dispatch(&presses.done, thread, turn, press);
            }
            None => presses.done.finish(Done { turn, title: press.title, cancelled: press.cancelled, outcome: Some(false) }),
        }
    }

    /// What the host came to for the presses that were handed to it since the last beat, told to the conversation, which says it once as the answer to what was asked. A press that the host has not answered
    /// in `ASKED_FOR` is told as not confirmed, and the host is told to stop. What comes for a press that the conversation gave up is let go of.
    pub(super) fn call_presses_over(&mut self, now: Instant) -> Vec<Submission> {
        let presses = &mut self.talk.presses;
        let mut told: Vec<(TurnId, String)> = Vec::new();
        for done in presses.done.take() {
            presses.out.retain(|out| out.turn != done.turn);
            if !done.cancelled.load(Ordering::SeqCst) {
                told.push((done.turn, words(&done.title, done.outcome)));
            }
        }
        presses.out.retain(|out| {
            if now.saturating_duration_since(out.since) < ASKED_FOR {
                return true;
            }
            // The flag was set by nobody if it was not set before: the host stops, and the person is told that it is not confirmed.
            if !out.cancelled.swap(true, Ordering::SeqCst) {
                told.push((out.turn, words(&out.title, None)));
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
    use std::sync::{Mutex, MutexGuard};

    /// What was asked of the host: the Thread, the yes that the window was lent under, and the title of the button.
    pub(crate) type Asked = (String, String, String);

    struct Host {
        answer: Option<bool>,
        asked: Vec<Asked>,
    }

    static HOST: Mutex<Host> = Mutex::new(Host { answer: None, asked: Vec::new() });
    static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());

    /// The host as a test has it, for as long as it is kept.
    pub(crate) struct Standing {
        _alone: MutexGuard<'static, ()>,
    }

    /// The host says `answer` to each press, from now until the guard goes.
    pub(crate) fn says(answer: Option<bool>) -> Standing {
        let alone = ONE_AT_A_TIME.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        *HOST.lock().unwrap_or_else(|poisoned| poisoned.into_inner()) = Host { answer, asked: Vec::new() };
        Standing { _alone: alone }
    }

    impl Standing {
        /// What the host was asked since it was set up, in order.
        pub(crate) fn asked(&self) -> Vec<Asked> {
            HOST.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).asked.clone()
        }
    }

    pub(super) fn ask(thread: &str, mark: &str, title: &str) -> Option<bool> {
        let mut host = HOST.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        host.asked.push((thread.to_string(), mark.to_string(), title.to_string()));
        host.answer
    }
}
