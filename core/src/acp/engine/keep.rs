//! The checkpoints of a chat's turns (see `checkpoint`): the files of the project are kept as they stand when a turn begins, and again when
//! the turn is over, so that what the agent did in the turn is told apart from what the person did, and can be taken back. They are made
//! only where the owner asked for them (`Options::checkpoints`), and by a thread of their own: the engine's handler never waits for the disk
//! (fix156). What a person typed is on the screen, and the Stop button is there, before the first file is read, and the agent is told of the
//! message at once (b2160): a turn that only talks waits for nothing. What the agent is not given before the snapshot of the start is made
//! (or has had `HOOK_WAIT`, which is as long as a hook of an agent in a pane waits, or `FIRST_WAIT` for the first snapshot that the Thread
//! asks, which makes the folder's store) is the answer to its first request for a tool, to be let run one or to run a command: no tool of a
//! turn begins before the files are read, so the way back starts from them exactly (`keep_holds_ask`). A project that is slower than that goes
//! on without a snapshot, the footer says so (quietly, once: `keep_slow`), and what comes late is cleared away by its own thread. Where the
//! limits say that a late one is kept (`checkpoint::Late::Kept`, a Windows PC's) the wait is only how long the agent's request is held: the
//! snapshot goes on, nothing is said while it does, and when it comes it is the start of the turn, which has its end and its row then
//! (`overdue_polled`), a turn that was over before it came too.
//! The end of a turn is told as over at once (`Done`, the footer, the words of the agent); the row under it, which says how many files the turn
//! changed, comes when the snapshot of the end is made or has had `END_WITHIN` (when it has not, the footer says so too), and what would be
//! told between the two waits for it, because the row must be right under the turn's line (`chat_checkpoint::last_kept`).
//!
//! The engine counts time on its own clock only (`Engine::now`). A snapshot that is made says so by `Ev::Kept` (the program's loop hands it
//! to `Engine::on` like any other event), and one that is not made in time is let go of at the next tick or event.

use super::*;
use crate::checkpoint::{self, Limits};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};

/// How long the end of a turn is waited for. Nothing waits on it but the row under the turn, so a project that is slower than this has its
/// turn told as over (it was, long before) and the row left out.
pub(in crate::acp) const END_WITHIN: Duration = Duration::from_secs(10);

/// What the snapshot of a turn's start comes to: its checkpoint, none where checkpoints are off for the folder, or why it could not be made.
type Start = checkpoint::Result<Option<checkpoint::Checkpoint>>;

/// What the snapshot of a turn's end comes to: the turn's number and how many files it changed, none where that is not the turn whose start
/// was kept, or why it could not be made.
type End = checkpoint::Result<Option<(Option<u32>, usize)>>;

/// Where the thread that makes a snapshot leaves it, and where the engine takes it from. The two meet under one lock, so that an answer is
/// either had by the engine or let go of by the thread, never both and never neither.
struct Handoff<T> {
    state: Mutex<Meeting<T>>,
    changed: Condvar,
}

struct Meeting<T> {
    slot: Slot<T>,
    /// The thread has done all that it does: it handed its answer over, or cleared it away.
    finished: bool,
}

enum Slot<T> {
    Making,
    Made(T),
    /// Nobody waits for it any more: what the thread makes is its own to clear away.
    GivenUp,
}

impl<T> Handoff<T> {
    fn lock(&self) -> MutexGuard<'_, Meeting<T>> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// How long a test waits for a thread that makes a snapshot (real git, in a folder of its own) before it says that the thread is stuck. The wait ends a hang and measures nothing: how long a snapshot takes
/// is the machine's (a machine that builds beside the run took more than half a minute for the first one of a folder, and the wait of thirty seconds that stood here ended a test that was not stuck, b2852), so it
/// is long, and it goes through the slack of the machine that runs the test.
#[cfg(test)]
pub(in crate::acp) fn snapshot_deadline() -> Duration {
    crate::testkit::slack_for(Duration::from_secs(120))
}

/// What a test waits on to know that the thread of a snapshot has done all that it does, a late answer cleared away too.
#[cfg(test)]
pub(in crate::acp) trait Finish: Send + Sync {
    fn wait(&self);
}

#[cfg(test)]
impl<T: Send> Finish for Handoff<T> {
    fn wait(&self) {
        let meeting = self.lock();
        let (meeting, _) = self.changed.wait_timeout_while(meeting, snapshot_deadline(), |meeting| !meeting.finished).unwrap_or_else(PoisonError::into_inner);
        assert!(meeting.finished, "the thread of the snapshot was to be done");
    }
}

/// What a look at a snapshot that is being made finds.
enum Poll<T> {
    /// Not made, and there is time.
    Waiting,
    Made(T),
    /// Not made, and the time is up: it is let go of.
    Late,
}

/// A snapshot that is made on a thread of its own, and how long the engine is willing to wait for it, on the engine's clock.
struct Job<T> {
    handoff: Arc<Handoff<T>>,
    asked: Duration,
    within: Duration,
}

impl<T: Send + 'static> Job<T> {
    /// Begins `work` on a thread. When it is made the thread says so by `wake` (`Ev::Kept`), so that the engine does not wait for a tick to hear
    /// of it. Where the engine has given up by then, `spare` is what the thread does with what it made.
    fn begin(now: Duration, within: Duration, wake: Option<mpsc::Sender<Ev>>, work: impl FnOnce() -> T + Send + 'static, spare: impl FnOnce(T) + Send + 'static) -> Job<T> {
        let handoff = Arc::new(Handoff { state: Mutex::new(Meeting { slot: Slot::Making, finished: false }), changed: Condvar::new() });
        let theirs = Arc::clone(&handoff);
        std::thread::spawn(move || {
            let made = work();
            let late = {
                let mut meeting = theirs.lock();
                match meeting.slot {
                    Slot::GivenUp => Some(made),
                    _ => {
                        meeting.slot = Slot::Made(made);
                        None
                    }
                }
            };
            theirs.changed.notify_all();
            match late {
                Some(made) => spare(made),
                None => {
                    if let Some(wake) = wake {
                        let _ = wake.send(Ev::Kept);
                    }
                }
            }
            theirs.lock().finished = true;
            theirs.changed.notify_all();
        });
        Job { handoff, asked: now, within }
    }

    /// Takes the answer if it is made. When it is not, says whether `within` is over, and does not give the job up: what is not made in time goes on
    /// (`checkpoint::Late::Kept`) and is looked at again, by whoever took the news that it was late.
    fn look(&self, now: Duration) -> Poll<T> {
        let mut meeting = self.handoff.lock();
        match std::mem::replace(&mut meeting.slot, Slot::Making) {
            Slot::Made(made) => Poll::Made(made),
            other => {
                meeting.slot = other;
                if now.saturating_sub(self.asked) >= self.within { Poll::Late } else { Poll::Waiting }
            }
        }
    }

    /// Takes the answer if it is made. When it is not and `within` is over it is given up, in the same look, so that no answer can slip in
    /// between the two.
    fn poll(&self, now: Duration) -> Poll<T> {
        let mut meeting = self.handoff.lock();
        match std::mem::replace(&mut meeting.slot, Slot::Making) {
            Slot::Made(made) => Poll::Made(made),
            _ if now.saturating_sub(self.asked) >= self.within => {
                meeting.slot = Slot::GivenUp;
                Poll::Late
            }
            other => {
                meeting.slot = other;
                Poll::Waiting
            }
        }
    }

    /// Waits for the answer for at most `limit` of the wall clock, and takes it; what is not made by then is given up. For a program that is
    /// about to end: it leaves nothing for later.
    fn settle(&self, limit: Duration) -> Option<T> {
        let meeting = self.handoff.lock();
        let (mut meeting, _) = self.handoff.changed.wait_timeout_while(meeting, limit, |meeting| matches!(meeting.slot, Slot::Making)).unwrap_or_else(PoisonError::into_inner);
        match std::mem::replace(&mut meeting.slot, Slot::GivenUp) {
            Slot::Made(made) => Some(made),
            _ => None,
        }
    }

    /// Nobody waits for it any more. What was made already is given back, to be cleared away; what is still being made is cleared away by its thread.
    fn give_up(&self) -> Option<T> {
        match std::mem::replace(&mut self.handoff.lock().slot, Slot::GivenUp) {
            Slot::Made(made) => Some(made),
            _ => None,
        }
    }

    /// Waits, for at most `limit` of the wall clock, until it is made. The answer stays where it is, for `poll`. For a test.
    #[cfg(any(test, test_support))]
    fn wait_made(&self, limit: Duration) -> bool {
        let meeting = self.handoff.lock();
        let (meeting, _) = self.handoff.changed.wait_timeout_while(meeting, limit, |meeting| matches!(meeting.slot, Slot::Making)).unwrap_or_else(PoisonError::into_inner);
        matches!(meeting.slot, Slot::Made(_))
    }
}

/// What the engine remembers of the checkpoints: of the turn that goes on, and of the chat.
#[derive(Default)]
pub(super) struct Keeping {
    /// The start of the turn that goes on, when it was kept: the end is made only for a turn whose start was.
    open: Option<Open>,
    /// A turn whose way back was lost is said once as a row (red, it failed), and not at each turn; it is said again after a checkpoint was
    /// made, for then it is news. That undo is off is the quiet word of the footer, which is told when it changes (`set_quiet`).
    lost_said: bool,
    /// The turn that was just begun, while the snapshot of its start is made: its words are told, it is at work and the agent has its prompt;
    /// what the agent asks of the window to carry out its first tool is held for the snapshot (`keep_start`, `keep_holds_ask`, `keep_poll`).
    starting: Option<Starting>,
    /// The turn that was just over, while the snapshot of its end is made: it is told as over, and its row comes when the snapshot is made
    /// (`keep_end`, `keep_poll`).
    ending: Option<Ending>,
    /// The snapshot of the start of the turn that goes on, or that was just over, which what the agent asked for its first tool did not wait for and
    /// which goes on all the same (`Late::Kept`). It is the start of that turn when it comes (`overdue_polled`); the turn after it lets go of it (`keep_lets_go_of_overdue`).
    overdue: Option<Overdue>,
    /// Why the files of the turn that goes on could not be kept at its start, where it is the disk's doing (`disk_why`): said under the turn when it is over, if the agent changed
    /// files in it (`keep_end`), for a person who changed files has a card to undo them by, and the card is not there.
    unkept: Option<String>,
    /// Whether the agent has begun a call that changes files in the turn that goes on (`edit`, `delete`, `move`): where it has not, there is no way back to be missed.
    edited: bool,
    /// This Thread has asked the first snapshot of a turn's start (fix156 t7): the one that makes the folder's store, which is waited for
    /// `FIRST_WAIT`. The ones after it keep `HOOK_WAIT`. It stays set whatever became of the first (made, lost or stopped): a late one is
    /// cleared away as a ref, but what it read stays in the store.
    asked: bool,
    /// The folder's store was warmed when this Thread came up (`keep_warms`): once for each engine.
    warmed: bool,
}

impl Keeping {
    /// Whether the clock has something to do here: a snapshot that is being made is given up by the time it has, at the first tick or event after it.
    pub(super) fn counts_time(&self) -> bool {
        self.starting.is_some() || self.ending.is_some() || self.overdue.is_some()
    }
}

struct Open {
    scope: String,
    root: PathBuf,
    limits: Limits,
    start: checkpoint::Checkpoint,
}

/// A turn whose start is being kept: the agent has the prompt, and what it asks of the window to carry out a tool waits for the snapshot.
struct Starting {
    job: Job<Start>,
    scope: String,
    root: PathBuf,
    limits: Limits,
    /// What the agent asked while the snapshot is made, in the order it asked (`keep_holds_ask`): it is read as if it had just come when the
    /// snapshot is made, or has had its time (`start_polled`), and is answered as given up when the turn ends or is stopped first.
    held: Vec<Message>,
}

/// How many requests of the agent wait for the start of a turn at most. An agent asks for a tool, and waits for the answer: a few are a
/// batch of calls that it began together. What comes after this many is not held, and goes through as it came.
const MOST_HELD: usize = 64;

/// The snapshot of a turn's start that was not made in the time what the agent asked was held for it (or before the turn was over), and that is made all the same.
struct Overdue {
    job: Job<Start>,
    scope: String,
    root: PathBuf,
    limits: Limits,
    /// The turn is over: the end of it is kept as soon as the start comes, for the row under the turn.
    over: bool,
}

/// A turn that is over, and whose end is being kept.
struct Ending {
    job: Job<End>,
    scope: String,
    root: PathBuf,
    /// What a window was to be told while it is made, and puts a row in the conversation: it is told behind the row of this turn, which must
    /// be right under the turn's line.
    behind: Vec<chat::Event>,
}

/// Whether what a window is told is a row of the conversation, or changes what the rows after the last footer are.
fn adds_a_row(event: &chat::Event) -> bool {
    matches!(
        event,
        chat::Event::User { .. }
            | chat::Event::Said { .. }
            | chat::Event::Thought { .. }
            | chat::Event::ToolBegan { .. }
            | chat::Event::ToolEnded { .. }
            | chat::Event::Output { .. }
            | chat::Event::Filed { .. }
            | chat::Event::Plan { .. }
            | chat::Event::Ask { .. }
            | chat::Event::Answered { .. }
            | chat::Event::Note { .. }
            | chat::Event::Truncated { .. }
            | chat::Event::QueueReplaced { .. }
            | chat::Event::QueueFacts { .. }
            | chat::Event::SteerGivenBack { .. }
    )
}

/// The scope that a chat keeps its checkpoints under: its session, which is what the agent knows it by and what it can be gone back to
/// by, so that a chat that goes back to a session goes on counting its turns where they were. Never the number of the pane: those
/// begin again with each server. An id that is not a plain word (or is too long to be one) is hashed, so that it still tells sessions
/// apart, and is always the same word for the same id.
pub(super) fn scope_of_session(session: &str) -> String {
    let plain = !session.is_empty() && session.len() <= 58 && session.bytes().all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'));
    if plain {
        format!("chat-{session}")
    } else {
        // FNV-1a: the same in every build, which `DefaultHasher` does not promise.
        let hash = session.bytes().fold(0xcbf2_9ce4_8422_2325u64, |hash, byte| (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3));
        format!("chat-{hash:016x}")
    }
}

/// The start of a turn, as the engine's thread makes it. A project that said it was too big a moment ago (this Thread did, or another one) is
/// not walked again and `checkpoint` answers it with nothing; it is no less too big for that, and this Thread says so in its footer as the
/// first did, so that a Thread with no way back never has none in silence.
fn start_of(scope: &str, root: &Path, limits: &Limits) -> checkpoint::Result<Option<checkpoint::Checkpoint>> {
    #[cfg(test)]
    gate::pass(root);
    match checkpoint::on_turn_start_with(scope, root, limits)? {
        None => match checkpoint::why_off(root) {
            Some(what) => Err(checkpoint::Error::TooBig { what, files: 0, bytes: 0 }),
            None => Ok(None),
        },
        made => Ok(made),
    }
}

/// The end of a turn, as the engine's thread makes it: the files as they stand, and how many of them the turn changed. None when what was made
/// is not the end of the turn whose start was kept (the scope moved on under it) or when nothing was made.
fn end_of(scope: &str, root: &Path, limits: &Limits, start: &checkpoint::Checkpoint) -> checkpoint::Result<Option<(Option<u32>, usize)>> {
    #[cfg(test)]
    gate::pass(root);
    // The end counts the files of the turn itself, with the folder that it has open: a diff that is asked for afterwards opens the folder again.
    Ok(match checkpoint::on_turn_end_counting(scope, root, limits, start)? {
        Some((end, Some(changed))) => Some((end.turn, changed)),
        _ => None,
    })
}

/// Clears away a checkpoint that nothing knows of, off the engine's thread (it is a few calls of git).
fn clear_away(root: PathBuf, orphan: checkpoint::Checkpoint) {
    std::thread::spawn(move || checkpoint::discard(&root, &orphan));
}

impl Engine {
    /// A turn begins: its words are told and it is at work already (the caller has done that), and the agent is told of the message at once
    /// (b2160). The files are kept as they are when it begins, for what the agent does with them is what the checkpoint is to tell apart: the
    /// snapshot is made on a thread, and what the agent asks of the window to carry out its first tool is held for it (`keep_holds_ask`), no longer
    /// than a hook of an agent in a pane waits (`HOOK_WAIT`), or `FIRST_WAIT` for the first one that this Thread asks: one that is slower is
    /// lost, the footer says so, and the turn goes on without one (and is not given an end), unless the limits keep a late one (`Late::Kept`):
    /// that one goes on with the turn, says nothing, and is the start of the turn when it comes (`overdue_polled`). A turn that is over before
    /// the snapshot is made asked for no tool of the window, and is given none (`keep_start_over`). Where the chat keeps no checkpoints nothing
    /// is held.
    pub(super) fn keep_start(&mut self, id: u64, session: String, prompt: Saying, out: &mut Vec<Out>) {
        self.keeping.open = None;
        // What the turn before could not keep, and what it changed, is of that turn.
        self.keeping.unkept = None;
        self.keeping.edited = false;
        // A turn begins when the one before is over and has let go of what it waited for: this is for a turn that was given up inside.
        self.keep_forgets_start();
        // What the turn before did not wait for is let go of too: this turn has a snapshot of its own, and two of one scope at once would number their
        // checkpoints in the order they came. The turn that it was of has no way back, which the footer says as it does for a start that was lost.
        if self.keep_lets_go_of_overdue() {
            self.keep_slow(out);
        }
        let Some(limits) = self.opts.checkpoints.and_then(|ask| ask(&self.opts.cwd)) else {
            return self.prompt_goes(id, &session, &prompt, out);
        };
        let (scope, root) = (scope_of_session(&session), self.opts.cwd.clone());
        // The first snapshot that this Thread asks is the one that makes the folder's store, and is waited for longer: nothing that the person sees
        // waits for it, only the first tool of the agent, once. It is not counted where checkpoints are off (above), for nothing is asked then.
        let within = if std::mem::replace(&mut self.keeping.asked, true) { checkpoint::HOOK_WAIT } else { checkpoint::FIRST_WAIT };
        let job = {
            let (scope, root, limits, clear) = (scope.clone(), root.clone(), limits.clone(), root.clone());
            // What comes after the wait is cleared away by the thread that made it: a ref that nothing knows of is no way back for anyone.
            let spare = move |late: Start| {
                if let Ok(Some(orphan)) = late {
                    checkpoint::discard(&clear, &orphan);
                }
            };
            Job::begin(self.now, within, self.events.clone(), move || start_of(&scope, &root, &limits), spare)
        };
        self.keeping.starting = Some(Starting { job, scope, root, limits, held: Vec::new() });
        self.prompt_goes(id, &session, &prompt, out);
    }

    /// The agent is up and has been told nothing: the store of the folder is warmed while the person reads or types (`checkpoint::warm`), so that the first tool of the first turn
    /// does not wait for every file to be read into it. Once for each engine, and only where checkpoints are kept; a Thread that has asked a snapshot has nothing to warm.
    pub(super) fn keep_warms(&mut self) {
        if self.keeping.asked || std::mem::replace(&mut self.keeping.warmed, true) {
            return;
        }
        if let Some(limits) = self.opts.checkpoints.and_then(|ask| ask(&self.opts.cwd)) {
            checkpoint::warm(&self.opts.cwd, &limits);
        }
    }

    /// The prompt of the turn goes to the agent.
    fn prompt_goes(&mut self, id: u64, session: &str, prompt: &Saying, out: &mut Vec<Out>) {
        let content = self.bind_prompt(session, prompt);
        // Whether it carries a picture as a picture is kept for the end of the turn (a model that reads text only answers one with a failure).
        self.text_only_sent(prompt, &content);
        self.own_log_sent();
        out.push(Out::Agent(request(id, "session/prompt", json!({"sessionId": session, "prompt": content}))));
    }

    /// What the engine looks at first of each event: a snapshot that is made, or whose time is up, goes on with what waited for it.
    pub(super) fn keep_poll(&mut self, out: &mut Vec<Out>) {
        self.start_polled(out);
        self.overdue_polled(out);
        self.end_polled(out);
    }

    fn start_polled(&mut self, out: &mut Vec<Out>) {
        let Some(starting) = self.keeping.starting.as_ref() else {
            return;
        };
        // A snapshot that is late is given up in the look that finds the time over, unless the limits keep it: then it is only looked at, and goes on.
        let kept = starting.limits.late == checkpoint::Late::Kept;
        let polled = if kept { starting.job.look(self.now) } else { starting.job.poll(self.now) };
        let made = match polled {
            Poll::Waiting => return,
            Poll::Made(made) => Some(made),
            Poll::Late => None,
        };
        let Some(Starting { job, scope, root, limits, held }) = self.keeping.starting.take() else {
            return;
        };
        match made {
            Some(Ok(Some(start))) => {
                self.keep_works(out);
                self.keeping.open = Some(Open { scope, root, limits, start });
            }
            // One that is kept goes on with the turn, and says what it came to when it comes (`overdue_polled`): nothing is lost yet.
            None if kept => self.keeping.overdue = Some(Overdue { job, scope, root, limits, over: false }),
            // One that is too slow is lost, and the footer says so; one that failed says its own reason.
            None => self.keep_slow(out),
            Some(Ok(None)) => {}
            Some(Err(error)) => self.keep_failed(&error, false, out),
        }
        // What the agent asked for its tools meanwhile is read now, as it came and in its order: the files are kept, or are not going to be.
        for message in held {
            self.agent_said(message, out);
        }
    }

    /// The snapshot that the turn did not wait for (`Late::Kept`) is made: it is the start of the turn, so undo works here (`keep_works`: a word that
    /// said it did not is taken away). A turn that goes on has its end kept when it ends; one that was over meanwhile has its end kept now, and its row
    /// comes under its line when that is made (`end_polled`). One that failed says its own reason, as it does on time.
    fn overdue_polled(&mut self, out: &mut Vec<Out>) {
        let Some(overdue) = self.keeping.overdue.as_ref() else {
            return;
        };
        let Poll::Made(made) = overdue.job.look(self.now) else {
            return;
        };
        let Some(Overdue { scope, root, limits, over, .. }) = self.keeping.overdue.take() else {
            return;
        };
        match made {
            Ok(Some(start)) => {
                self.keep_works(out);
                self.keeping.open = Some(Open { scope, root, limits, start });
                if over {
                    self.keep_end(out);
                }
            }
            Ok(None) => {}
            Err(error) => self.keep_failed(&error, false, out),
        }
    }

    fn end_polled(&mut self, out: &mut Vec<Out>) {
        let Some(ending) = self.keeping.ending.as_ref() else {
            return;
        };
        let made = match ending.job.poll(self.now) {
            Poll::Waiting => return,
            Poll::Made(made) => Some(made),
            Poll::Late => None,
        };
        // A row that is not made in its time is lost, and the footer says that undo is off for this turn, as it does for a start that was lost.
        if made.is_none() {
            self.keep_slow(out);
        }
        self.keep_ended(made, out);
        // What waited for the row goes on: not for a Thread that has begun something else (a turn, a sleep, another session) meanwhile.
        if self.phase == Phase::Idle {
            self.next(out);
        }
    }

    /// What the agent asks of the window to carry out a tool of its turn (to be let run it, or to run its command) while the files of the turn are
    /// still being kept: it waits for the answer to that, so the answer waits for the snapshot, and no tool of the turn begins before the files are
    /// read (the way back starts from them exactly; b2160). Everything else that the agent says goes through as it comes, and so does a request
    /// that would be one too many (`MOST_HELD`). None where the message is held: it is read when the snapshot is made, or has had its time.
    pub(super) fn keep_holds_ask(&mut self, message: Message) -> Option<Message> {
        let serves_terminals = self.serves_terminals();
        let Some(starting) = self.keeping.starting.as_mut() else {
            return Some(message);
        };
        let carries_out_a_tool = match &message {
            Message::Request { method, .. } => method == "session/request_permission" || (method == "terminal/create" && serves_terminals),
            _ => false,
        };
        if !carries_out_a_tool || starting.held.len() >= MOST_HELD {
            return Some(message);
        }
        starting.held.push(message);
        None
    }

    /// What was held for the start is answered as the protocol answers a request that is given up: a leave to run a tool is `cancelled`, any
    /// other request is taken back. For a turn that is stopped, that failed or that is over: the agent asks no more of this turn, and waits for
    /// no answer that it does not get.
    pub(super) fn keep_answers_held(&mut self, out: &mut Vec<Out>) {
        let Some(starting) = self.keeping.starting.as_mut() else {
            return;
        };
        for message in std::mem::take(&mut starting.held) {
            if let Message::Request { id, method, .. } = message {
                out.push(Out::Agent(if method == "session/request_permission" { reply(&id, cancelled()) } else { refuse_given_up(&id) }));
            }
        }
    }

    /// The agent took back a request of its own that was held for the start (`$/cancel_request`): it is not read when the snapshot is made, and
    /// is answered as ACP says that a request taken back is. True where it was one that waited.
    pub(super) fn keep_drops_held(&mut self, wanted: &Value, out: &mut Vec<Out>) -> bool {
        let Some(starting) = self.keeping.starting.as_mut() else {
            return false;
        };
        let Some(at) = starting.held.iter().position(|message| matches!(message, Message::Request { id, .. } if id == wanted)) else {
            return false;
        };
        starting.held.remove(at);
        out.push(Out::Agent(refuse_given_up(wanted)));
        true
    }

    /// The turn is over, and the snapshot of its start was not made in the time it took (the agent said all that it had to say with no tool of
    /// the window's to carry out, or it was stopped): what was held is answered, and the snapshot is let go of, which its thread clears away if
    /// it comes. The turn has no end to keep and no row, as one whose start was lost has none. Where the limits keep a late snapshot
    /// (`Late::Kept`) it is the start of this turn all the same, and gives the turn its end and its row when it comes, as it did when the prompt
    /// waited for it (`overdue_polled`).
    pub(super) fn keep_start_over(&mut self, out: &mut Vec<Out>) {
        self.keep_answers_held(out);
        if self.keeping.starting.as_ref().is_some_and(|starting| starting.limits.late == checkpoint::Late::Kept)
            && let Some(Starting { job, scope, root, limits, .. }) = self.keeping.starting.take()
        {
            self.keeping.overdue = Some(Overdue { job, scope, root, limits, over: true });
            return;
        }
        self.keep_forgets_start();
    }

    /// What a window is told while the end of the turn is kept, and puts a row in the conversation, waits behind the row of that turn: the row
    /// must be right under the footer, and a window puts what it is told at the end of the Thread. None where it was kept.
    pub(super) fn keep_holds_back(&mut self, event: chat::Event) -> Option<chat::Event> {
        // A call that changes files is what makes the loss of the way back worth a line (`keep_end`).
        if let chat::Event::ToolBegan { kind, .. } = &event
            && matches!(kind.as_str(), "edit" | "delete" | "move")
        {
            self.keeping.edited = true;
        }
        match self.keeping.ending.as_mut() {
            Some(ending) if adds_a_row(&event) => {
                ending.behind.push(event);
                None
            }
            _ => Some(event),
        }
    }

    /// The conversation goes on to something that is not a turn (a session that is gone to, the agent begun again, let go of): what waited for
    /// the disk was of the turn that was, and is let go of.
    pub(super) fn keep_forgets(&mut self) {
        self.keep_forgets_start();
        self.keep_lets_go_of_overdue();
        self.keeping.ending = None;
    }

    /// The snapshot that a turn did not wait for (`Late::Kept`) is let go of: what was made already is cleared away, and what is still being made
    /// is cleared away by its thread. True where there was one.
    fn keep_lets_go_of_overdue(&mut self) -> bool {
        let Some(Overdue { job, root, .. }) = self.keeping.overdue.take() else {
            return false;
        };
        if let Some(Ok(Some(orphan))) = job.give_up() {
            clear_away(root, orphan);
        }
        true
    }

    /// The snapshot of a turn's start is let go of (its thread clears it away if it comes), and what was held for it is dropped with it, with no
    /// answer: this is for a conversation that goes on to something that is not a turn, where the agent that asked is begun again or is no more
    /// (`keep_start_over` answers it where the agent is there to hear).
    pub(super) fn keep_forgets_start(&mut self) {
        if let Some(Starting { job, root, .. }) = self.keeping.starting.take()
            && let Some(Ok(Some(orphan))) = job.give_up()
        {
            clear_away(root, orphan);
        }
    }

    /// The program ends: the end of the turn that was just over is waited for, for what is left of its time (a program that ends leaves no
    /// later), and told; what is held for the start of a turn is not answered, for the agent is no more. This is the one place that waits for
    /// the disk, and it is where nobody is waiting for the program: it ends.
    pub(super) fn keep_settle(&mut self, out: &mut Vec<Out>) {
        self.keep_forgets_start();
        self.keep_lets_go_of_overdue();
        let Some(ending) = self.keeping.ending.as_ref() else {
            return;
        };
        let left = ending.job.within.saturating_sub(self.now.saturating_sub(ending.job.asked));
        #[cfg(test)]
        gate::settling(&ending.root);
        let made = ending.job.settle(left);
        self.keep_ended(made, out);
    }

    /// Whether the files of the turn that is over are being kept: what comes next (a message, a report, a turn that waited) waits for it, so
    /// that the row of that turn is right under its line.
    pub(in crate::acp) fn keep_waits(&self) -> bool {
        self.keeping.ending.is_some()
    }

    /// Waits for the snapshot that the engine waits for, for at most `limit` of the wall clock; true when there is one and it is made. For the
    /// test harness, which is the loop that hears `Ev::Kept` in a program.
    #[cfg(any(test, test_support))]
    pub(in crate::acp) fn keep_waits_for(&self, limit: Duration) -> bool {
        match (&self.keeping.starting, &self.keeping.overdue, &self.keeping.ending) {
            (Some(starting), ..) => starting.job.wait_made(limit),
            (_, Some(overdue), _) => overdue.job.wait_made(limit),
            (.., Some(ending)) => ending.job.wait_made(limit),
            _ => false,
        }
    }

    /// What tells a test that the thread of the snapshot that is being made has done all it does, a late one cleared away too.
    #[cfg(test)]
    pub(in crate::acp) fn keep_probe(&self) -> Option<Arc<dyn Finish>> {
        match (&self.keeping.starting, &self.keeping.overdue, &self.keeping.ending) {
            (Some(starting), ..) => Some(Arc::clone(&starting.job.handoff) as Arc<dyn Finish>),
            (_, Some(overdue), _) => Some(Arc::clone(&overdue.job.handoff) as Arc<dyn Finish>),
            (.., Some(ending)) => Some(Arc::clone(&ending.job.handoff) as Arc<dyn Finish>),
            _ => None,
        }
    }

    /// The turn is over: the files are kept as they are, and a window is told how many of them the turn changed. The turn is told as over
    /// already; the row comes when the snapshot is made (`keep_poll`), and what comes next waits for it (`keep_waits`).
    pub(super) fn keep_end(&mut self, out: &mut Vec<Out>) {
        // Not two at once: one that is still kept is told as it is (without its row, if it was never made), so that what it holds back is not lost.
        if self.keeping.ending.is_some() {
            self.keep_ended(None, out);
        }
        // The start of this turn could not be kept because of the disk, and the agent changed files in it: nothing says why the card that undoes the turn is not there, so one calm line says it,
        // under the answer, as the turn ends.
        let (unkept, edited) = (self.keeping.unkept.take(), std::mem::take(&mut self.keeping.edited));
        if let (Some(why), true) = (unkept, edited) {
            self.window(out, chat::Event::Note { text: tr_f!("Undo is off for this turn because the files could not be kept: {why}", why = why), bad: false });
        }
        let Some(Open { scope, root, limits, start }) = self.keeping.open.take() else {
            // The start of this turn is still being made and what the agent asked for a tool did not wait for it (`Late::Kept`): the end is kept when it comes.
            if let Some(overdue) = self.keeping.overdue.as_mut() {
                overdue.over = true;
            }
            return;
        };
        let job = {
            let (scope, root) = (scope.clone(), root.clone());
            Job::begin(self.now, END_WITHIN, self.events.clone(), move || end_of(&scope, &root, &limits, &start), drop)
        };
        self.keeping.ending = Some(Ending { job, scope, root, behind: Vec::new() });
    }

    /// The end of the turn is kept, or is not: the row of it is told, or the way back that was lost, and then what a window was to be told
    /// meanwhile.
    fn keep_ended(&mut self, made: Option<End>, out: &mut Vec<Out>) {
        let Some(Ending { scope, root, behind, .. }) = self.keeping.ending.take() else {
            return;
        };
        match made {
            Some(Ok(Some((Some(turn), files)))) => {
                let root = root.to_string_lossy().into_owned();
                self.keep_works(out);
                self.window(out, chat::Event::Checkpoint { turn, scope, root, files });
            }
            // The start of this turn was kept and its end could not be: that is the one case where something is lost, the way back.
            Some(Err(error)) => self.keep_failed(&error, true, out),
            _ => {}
        }
        for event in behind {
            self.window(out, event);
        }
    }

    /// A checkpoint was made, so undo works here: the quiet word that said it did not is taken away, and a way back that is lost later
    /// is news again.
    fn keep_works(&mut self, out: &mut Vec<Out>) {
        self.keeping.lost_said = false;
        self.set_quiet(out, chat::QuietKey::Undo, None);
    }

    /// What went wrong with a checkpoint is no error of the turn: the footer says, quietly and once (`set_quiet` tells a window only what
    /// changed), that undo is off, why, and what to do (`undo_state`). Only a turn whose start was kept and whose end could not be has lost
    /// something, its way back (`lost`), and that is one red row besides, which says so and keeps the reason behind its `Details`.
    fn keep_failed(&mut self, error: &checkpoint::Error, lost: bool, out: &mut Vec<Out>) {
        let state = undo_state(error);
        // A start that could not be kept is told under its turn when the turn is over (`keep_end`); an end that could not be is the red row below.
        if !lost {
            self.keeping.unkept = disk_why(error);
        }
        if lost && !std::mem::replace(&mut self.keeping.lost_said, true) {
            let more = [state.reason.as_str(), state.details.as_str()].into_iter().filter(|line| !line.is_empty()).collect::<Vec<_>>();
            self.window(out, chat::Event::Note { text: format!("{}\n{}", tr!("This turn cannot be undone"), more.join("\n")), bad: true });
        }
        self.set_quiet(out, chat::QuietKey::Undo, Some(state));
    }

    /// A snapshot was not made in its time and is lost: the turn goes on without it, and the footer says, quietly and once (`set_quiet` tells a
    /// window only what changed), that undo is off for this turn. Nothing failed, so there is no red row and no words of the program: the folder
    /// was only slow, and the next snapshot that is made takes the word away (`keep_works`).
    fn keep_slow(&mut self, out: &mut Vec<Out>) {
        self.set_quiet(out, chat::QuietKey::Undo, Some(slow_state()));
    }
}

/// What the footer says of a snapshot that was lost by the clock (fix156 t7): the word of the other reasons for undo being off, and a reason that
/// is of this turn alone. It is no row of `undo_state`, for it is no `checkpoint::Error`: nothing failed, the folder was only slow to read.
pub(super) fn slow_state() -> chat::Quiet {
    chat::Quiet {
        word: tr!("Undo off").to_string(),
        reason: tr!("Undo is off for this turn: the folder was slow to read.").to_string(),
        what_to_do: tr!("Nothing is needed: the next turn tries again.").to_string(),
        details: String::new(),
    }
}

/// Why the files of a turn could not be kept, where it is the disk's doing: git's own words (or the words of a failure of ours, `shadow store: the disk is full`) say that the disk is full,
/// read-only or closed to the program, and the cause is told in the words that `io_words::why` has for it everywhere. The other reasons that undo is off (no git, a folder that is too big,
/// no repository, a name that is no word) stand for every turn in the folder, and the footer has them: they are not said under each answer.
fn disk_why(error: &checkpoint::Error) -> Option<String> {
    let checkpoint::Error::Git(said) = error else {
        return None;
    };
    let said = said.to_lowercase();
    let says = |words: &[&str]| words.iter().any(|word| said.contains(word));
    let kind = if says(&["no space left on device", "disk quota exceeded", "not enough space on the disk", "the disk is full"]) {
        std::io::ErrorKind::StorageFull
    } else if says(&["read-only file system", "the disk is read-only"]) {
        std::io::ErrorKind::ReadOnlyFilesystem
    } else if says(&["permission denied", "insufficient permission", "permission was denied"]) {
        std::io::ErrorKind::PermissionDenied
    } else {
        return None;
    };
    Some(crate::io_words::why(&std::io::Error::from(kind)))
}

/// The limit that a refusal names, as `checkpoint::too_many_files` and `too_many_bytes` word it.
enum Limit<'a> {
    Files(usize),
    Size(&'a str),
}

/// The limit that `what` names (`more than 50000 files`, `more than 2.0 GiB of files`), or none for words of another shape.
fn limit_of(what: &str) -> Option<Limit<'_>> {
    let rest = what.strip_prefix("more than ")?;
    if let Some(size) = rest.strip_suffix(" of files") {
        return Some(Limit::Size(size));
    }
    rest.strip_suffix(" files")?.parse().ok().map(Limit::Files)
}

/// What the footer of a chat says when checkpoints cannot be made, as a table: the word, why in one sentence, what a person can do, and
/// what the program said in its own words. One row for each reason that `checkpoint::Error` has (a folder that is not a git repository is
/// no reason since the shadow store: Cursio keeps the files itself there). `word`, `reason` and `what_to_do` are plain words that a
/// person reads: no code, no path, no flag; a key that raises a limit is `details`, for the one who looks.
///
/// `NotARepo` carries its reason as words, which are told apart by what they say.
pub(super) fn undo_state(error: &checkpoint::Error) -> chat::Quiet {
    use checkpoint::Error;
    let (reason, what_to_do, details) = match error {
        Error::NoGit => (
            tr!("Undo needs git, and git is not installed on this computer.").to_string(),
            tr!("Install git, then open a new Thread.").to_string(),
            String::new(),
        ),
        Error::NotARepo(said) if said.contains("bare repository") => (
            tr!("This folder is a bare git repository, which has no files to keep.").to_string(),
            tr!("Open the Thread in a folder that has the files.").to_string(),
            String::new(),
        ),
        Error::NotARepo(said) if said.ends_with("is not a folder") => (
            tr!("The folder of this Thread is not there any more.").to_string(),
            tr!("Open the Thread in a folder that exists.").to_string(),
            said.clone(),
        ),
        Error::NotARepo(said) => (
            tr!("Cursio could not open this folder to keep its files for undo.").to_string(),
            tr!("Open the Thread in a folder with a git repository, or none.").to_string(),
            said.trim_end_matches('.').to_string(),
        ),
        // `what` is the limit that was passed, as `more than 50000 files` or `more than 2.0 GiB of files`: which of the two it is says which
        // key of the config file raises it.
        Error::TooBig { what, .. } => {
            // Two whole sentences, and never the word for how much put into one: a language that inflects it needs both whole. The number of files or the
            // size is read out of the words of the refusal (`limit_of`) and put into its sentence anew, so that it has its thousands told apart and the
            // sentence is in one language; words of another shape are said as they come.
            let (key, reason) = match limit_of(what) {
                Some(Limit::Size(size)) => {
                    ("checkpoints_max_mib", tr_f!("This folder has more than {size} of files, which is too much for undo to keep.", size = size))
                }
                Some(Limit::Files(count)) => (
                    "checkpoints_max_files",
                    tr_n!(
                        count,
                        "This folder has more than {n} file, which is too many for undo to keep.",
                        "This folder has more than {n} files, which is too many for undo to keep."
                    ),
                ),
                None => ("checkpoints_max_files", tr_f!("This folder has {what}, which is too many for undo to keep.", what = what)),
            };
            (
                reason,
                tr!("Open the Thread in a smaller folder.").to_string(),
                tr_f!("To keep more, raise {key} in the settings file.", key = key),
            )
        }
        Error::BadName(name) => (
            tr!("The name of this Thread cannot be used to keep its files.").to_string(),
            tr!("Open a new Thread.").to_string(),
            tr_f!("The name is {name}", name = name),
        ),
        Error::Missing(what) => (
            tr!("Cursio lost the place where it keeps the files for undo.").to_string(),
            tr!("Open a new Thread.").to_string(),
            what.trim_end_matches('.').to_string(),
        ),
        Error::Git(said) => {
            let first = said.lines().map(str::trim).find(|line| !line.is_empty()).unwrap_or(tr!("it said nothing"));
            (
                tr!("Git could not save the files for undo.").to_string(),
                tr!("Try again in the next turn. If it stays, check that git works in this folder.").to_string(),
                tr_f!("git said: {}", crate::graphemes::head(first.trim_end_matches('.'), 160)),
            )
        }
    };
    chat::Quiet { word: tr!("Undo off").to_string(), reason, what_to_do, details }
}

/// A snapshot that waits for a test to let it go (fix156): a test that needs a slow project holds the folder, runs the engine on a given
/// clock, and lets the snapshot go when the case is ready for it, so that no test sleeps to be slow. The place is `start_of` and `end_of`,
/// which are the thread's own work, so the engine and its clock are never in it. Where there is no gate for a folder it costs one look at a list.
#[cfg(test)]
pub(in crate::acp) mod gate {
    use std::ops::Deref;
    use std::path::{Path, PathBuf};
    use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
    use std::time::Duration;

    /// How long a test waits for the other side before it says it is stuck, which is a fault of the test and not a thing to wait out: what a test waits for a snapshot (`snapshot_deadline`).
    fn stuck() -> Duration {
        super::snapshot_deadline()
    }

    static GATES: Mutex<Vec<Arc<Gate>>> = Mutex::new(Vec::new());

    #[derive(Default)]
    struct State {
        open: bool,
        /// How many snapshots came to the gate.
        reached: usize,
        /// The gate opens by itself when the engine begins to wait for the end of a turn because the program ends (`settling`).
        release_on_settle: bool,
    }

    pub(in crate::acp) struct Gate {
        root: PathBuf,
        state: Mutex<State>,
        changed: Condvar,
    }

    /// A gate that is held for a folder, and is taken away (and opened, so that no thread is left waiting) when it goes.
    pub(in crate::acp) struct Hold(Arc<Gate>);

    impl Deref for Hold {
        type Target = Gate;
        fn deref(&self) -> &Gate {
            &self.0
        }
    }

    impl Drop for Hold {
        fn drop(&mut self) {
            GATES.lock().unwrap_or_else(PoisonError::into_inner).retain(|gate| !Arc::ptr_eq(gate, &self.0));
            self.0.release();
        }
    }

    /// Holds every snapshot of the folder `root` at the gate, until `release`.
    pub(in crate::acp) fn hold(root: &Path) -> Hold {
        let gate = Arc::new(Gate { root: root.to_path_buf(), state: Mutex::new(State::default()), changed: Condvar::new() });
        GATES.lock().unwrap_or_else(PoisonError::into_inner).push(Arc::clone(&gate));
        Hold(gate)
    }

    impl Gate {
        fn state(&self) -> MutexGuard<'_, State> {
            self.state.lock().unwrap_or_else(PoisonError::into_inner)
        }

        /// Lets what waits at the gate go, and what comes after it.
        pub(in crate::acp) fn release(&self) {
            self.state().open = true;
            self.changed.notify_all();
        }

        /// Holds what comes to the gate from now on (the end of a turn, after its start went through).
        pub(in crate::acp) fn close(&self) {
            self.state().open = false;
        }

        /// Lets the gate open by itself at the moment the engine begins to wait for the end of a turn because the program ends: the snapshot
        /// cannot have been made before, so that what the program tells when it ends is what it waited for.
        pub(in crate::acp) fn release_when_the_program_waits(&self) {
            self.state().release_on_settle = true;
        }

        /// Waits until `n` snapshots have come to the gate: the thread is up and is held, which is when a test may go on to its case.
        pub(in crate::acp) fn reached(&self, n: usize) {
            let state = self.state();
            let (state, _) = self.changed.wait_timeout_while(state, stuck(), |state| state.reached < n).unwrap_or_else(PoisonError::into_inner);
            assert!(state.reached >= n, "{n} snapshots were to come to the gate, {} came", state.reached);
        }
    }

    fn gate_of(root: &Path) -> Option<Arc<Gate>> {
        GATES.lock().unwrap_or_else(PoisonError::into_inner).iter().find(|gate| gate.root == root).cloned()
    }

    /// The engine begins to wait for the end of a turn of `root` because the program ends: a gate that was told to opens now.
    pub(super) fn settling(root: &Path) {
        let Some(gate) = gate_of(root) else { return };
        let mut state = gate.state();
        if state.release_on_settle {
            state.open = true;
            gate.changed.notify_all();
        }
    }

    /// The snapshot of `root` comes here before it is made: it waits if the folder is held.
    pub(super) fn pass(root: &Path) {
        let Some(gate) = gate_of(root) else { return };
        let mut state = gate.state();
        state.reached += 1;
        gate.changed.notify_all();
        let (_state, _) = gate.changed.wait_timeout_while(state, stuck(), |state| !state.open).unwrap_or_else(PoisonError::into_inner);
    }
}

#[cfg(test)]
mod hostile_tests;
#[cfg(test)]
mod language_tests;
#[cfg(test)]
mod turn_starts_tests;
#[cfg(test)]
mod filed_tests;
#[cfg(test)]
mod unkept_tests;
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_chat_keeps_its_checkpoints_under_its_session_and_a_session_that_is_not_a_plain_word_under_a_hash_of_it() {
        assert_eq!(scope_of_session("0198a7e0-1c4d-7000-8000-abcdef012345"), "chat-0198a7e0-1c4d-7000-8000-abcdef012345");
        assert_eq!(scope_of_session("ses_2f9d"), "chat-ses_2f9d");
        let odd = scope_of_session("a:b/c d");
        assert!(odd.starts_with("chat-") && odd.len() == 5 + 16, "{odd}");
        assert_eq!(odd, scope_of_session("a:b/c d"), "the same id is the same scope");
        assert_ne!(odd, scope_of_session("a:b/c e"));
        // A session that is too long to be a word of 64 letters is not cut (two would be one).
        let long = "x".repeat(80);
        let longer = format!("{long}y");
        assert!(scope_of_session(&long).len() <= 64 && scope_of_session(&longer).len() <= 64);
        assert_ne!(scope_of_session(&long), scope_of_session(&longer));
        // And what is made of any of them is a scope that `checkpoint` takes.
        for session in ["", "..", "-x", "a.lock", "é", &long] {
            let scope = scope_of_session(session);
            assert!(checkpoint::snapshot_with(Path::new("/nonexistent"), &scope, "x", &Limits::default()).is_err_and(|error| !matches!(error, checkpoint::Error::BadName(_))), "{session:?} -> {scope}");
        }
    }

    #[test]
    fn a_late_start_checkpoint_does_not_leave_an_orphan_ref_behind() {
        let dir = std::env::temp_dir().join(format!("cursio-keep-late-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let Some(git) = crate::disk::git() else {
            let _ = std::fs::remove_dir_all(&dir);
            return;
        };
        let run = |args: &[&str]| {
            let mut cmd = std::process::Command::new(&git);
            cmd.args(["-c", "user.name=Test", "-c", "user.email=test@example.invalid", "-c", "commit.gpgsign=false"])
                .args(args)
                .current_dir(&dir);
            assert!(crate::testkit::git::hermetic(&mut cmd).output().unwrap().status.success());
        };
        run(&["init", "-q"]);
        std::fs::write(dir.join("a.txt"), "one\n").unwrap();
        run(&["add", "a.txt"]);
        run(&["commit", "-q", "-m", "init"]);

        let scope = "chat-late";
        // The snapshot is held at the gate, which is what a slow project is; its time is up on the engine's clock; then it is let go.
        let hold = gate::hold(&dir);
        let (root, clear) = (dir.clone(), dir.clone());
        let spare = move |late: Start| {
            if let Ok(Some(orphan)) = late {
                checkpoint::discard(&clear, &orphan);
            }
        };
        let job = Job::begin(Duration::ZERO, Duration::from_millis(5), None, move || start_of(scope, &root, &Limits::default()), spare);
        hold.reached(1);
        assert!(matches!(job.poll(Duration::from_millis(4)), Poll::Waiting), "there is time left at 4 ms");
        assert!(matches!(job.poll(Duration::from_millis(5)), Poll::Late), "and none at 5");
        hold.release();
        job.handoff.wait();
        assert!(checkpoint::list(&dir, scope).unwrap().is_empty(), "the late start checkpoint ref was cleaned up");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_snapshot_that_is_made_in_time_is_taken_once_and_the_wake_that_says_so_is_sent() {
        let dir = std::env::temp_dir().join(format!("cursio-keep-made-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let Some(git) = crate::disk::git() else {
            let _ = std::fs::remove_dir_all(&dir);
            return;
        };
        let run = |args: &[&str]| {
            let mut cmd = std::process::Command::new(&git);
            cmd.args(["-c", "user.name=Test", "-c", "user.email=test@example.invalid", "-c", "commit.gpgsign=false"]).args(args).current_dir(&dir);
            assert!(crate::testkit::git::hermetic(&mut cmd).output().unwrap().status.success());
        };
        run(&["init", "-q"]);
        std::fs::write(dir.join("a.txt"), "one\n").unwrap();
        run(&["add", "a.txt"]);
        run(&["commit", "-q", "-m", "init"]);
        let hold = gate::hold(&dir);
        let (tx, rx) = mpsc::channel();
        let root = dir.clone();
        let job = Job::begin(Duration::ZERO, Duration::from_secs(60), Some(tx), move || start_of("chat-made", &root, &Limits::default()), drop);
        hold.reached(1);
        // Held at the gate: nothing is made, and nothing is said of it.
        assert!(matches!(job.poll(Duration::from_secs(1)), Poll::Waiting));
        assert!(rx.try_recv().is_err());
        hold.release();
        assert!(job.wait_made(snapshot_deadline()));
        // The wake is sent, and the answer is the thread's one checkpoint; a second look has nothing more to take.
        assert!(matches!(rx.recv_timeout(snapshot_deadline()), Ok(Ev::Kept)));
        assert!(matches!(job.poll(Duration::from_secs(1)), Poll::Made(Ok(Some(_)))));
        assert!(matches!(job.poll(Duration::from_secs(1)), Poll::Waiting), "it is had once");
        assert!(job.give_up().is_none(), "and there is nothing left to clear away");
        drop(hold);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_snapshot_of_a_held_folder_waits_at_the_gate_until_the_test_lets_it_go_and_one_of_another_folder_does_not() {
        let dir = std::env::temp_dir().join(format!("cursio-keep-gate-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let Some(git) = crate::disk::git() else {
            let _ = std::fs::remove_dir_all(&dir);
            return;
        };
        let run = |args: &[&str]| {
            let mut cmd = std::process::Command::new(&git);
            cmd.args(["-c", "user.name=Test", "-c", "user.email=test@example.invalid", "-c", "commit.gpgsign=false"]).args(args).current_dir(&dir);
            assert!(crate::testkit::git::hermetic(&mut cmd).output().unwrap().status.success());
        };
        run(&["init", "-q"]);
        std::fs::write(dir.join("a.txt"), "one\n").unwrap();
        run(&["add", "a.txt"]);
        run(&["commit", "-q", "-m", "init"]);
        let hold = gate::hold(&dir);
        let root = dir.clone();
        let held = std::thread::spawn(move || start_of("chat-gate", &root, &Limits::default()));
        hold.reached(1);
        assert!(!held.is_finished(), "it waits at the gate: it cannot be done before the test lets it go");
        // Another folder is not held by it.
        assert!(matches!(start_of("chat-gate", Path::new("/nonexistent/other"), &Limits::default()), Err(_) | Ok(None)));
        hold.release();
        assert!(held.join().unwrap().unwrap().is_some(), "and what it makes after the gate is a checkpoint, as ever");
        drop(hold);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_program_that_ends_takes_the_snapshot_that_is_made_in_its_time_and_lets_go_of_one_that_is_not() {
        // Made in time: the thread of the snapshot is let go by the test, and what it makes is had.
        let (go, held) = mpsc::channel::<()>();
        let job = Job::begin(Duration::ZERO, Duration::from_secs(60), None, move || { let _ = held.recv(); 7 }, drop);
        go.send(()).unwrap();
        assert_eq!(job.settle(snapshot_deadline()), Some(7));
        // Not in time: nobody lets the thread go, the wait lapses, and what the thread makes later is its own to clear away.
        let (cleared, heard) = mpsc::channel();
        let (go, held) = mpsc::channel::<()>();
        let job = Job::begin(Duration::ZERO, Duration::from_secs(60), None, move || { let _ = held.recv(); 8 }, move |late| { let _ = cleared.send(late); });
        assert_eq!(job.settle(Duration::from_millis(50)), None);
        go.send(()).unwrap();
        assert_eq!(heard.recv_timeout(snapshot_deadline()), Ok(8), "what came late is given to the one who clears it away");
    }

    #[test]
    fn a_project_that_said_it_was_too_big_is_too_big_for_the_next_thread_too_and_not_in_silence() {
        let dir = std::env::temp_dir().join(format!("cursio-keep-toobig-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let Some(git) = crate::disk::git() else {
            let _ = std::fs::remove_dir_all(&dir);
            return;
        };
        let run = |args: &[&str]| {
            let mut cmd = std::process::Command::new(&git);
            cmd.args(["-c", "user.name=Test", "-c", "user.email=test@example.invalid", "-c", "commit.gpgsign=false"]).args(args).current_dir(&dir);
            assert!(crate::testkit::git::hermetic(&mut cmd).output().unwrap().status.success());
        };
        run(&["init", "-q"]);
        std::fs::write(dir.join("a.txt"), "one\n").unwrap();
        run(&["add", "a.txt"]);
        run(&["commit", "-q", "-m", "init"]);
        let small = Limits { max_files: 0, ..Limits::default() };
        // The first thread meets the refusal; `checkpoint` then answers the next with nothing, for it is not walked again, and the second thread
        // is told the same reason all the same.
        let first = start_of("chat-one", &dir, &small);
        let second = start_of("chat-two", &dir, &small);
        let _ = std::fs::remove_dir_all(&dir);
        match (first, second) {
            (Err(checkpoint::Error::TooBig { what: one, .. }), Err(checkpoint::Error::TooBig { what: two, .. })) => assert_eq!(one, two),
            other => panic!("both are told that the folder is too big: {other:?}"),
        }
    }

    /// Every reason that `checkpoint` has that makes undo unavailable, as the project says it: eight, since a folder that is not a git
    /// repository is no reason any more (the shadow store keeps its copies).
    fn reasons() -> Vec<checkpoint::Error> {
        use checkpoint::Error;
        vec![
            Error::NoGit,
            Error::NotARepo("a bare repository has no files to keep a checkpoint of".into()),
            Error::NotARepo("/work/gone is not a folder".into()),
            Error::TooBig { what: "more than 50000 files".into(), files: 60_000, bytes: 0 },
            Error::TooBig { what: "more than 2.0 GiB of files".into(), files: 900, bytes: 3 << 30 },
            Error::BadName("a b".into()),
            Error::Missing("no such checkpoint".into()),
            Error::Git("fatal: unable to read tree\nsecond line".into()),
        ]
    }

    /// What every word of the footer is, whatever it says: at most two words, a reason and a thing to do in one plain sentence each (no
    /// code, no path), a reason that is one line, and details of one line.
    fn is_plain_and_short(which: &str, state: &chat::Quiet) {
        assert!(state.word.split_whitespace().count() <= 2, "{which}: a word of at most two words: {}", state.word);
        for (part, text) in [("word", &state.word), ("reason", &state.reason), ("what to do", &state.what_to_do)] {
            assert!(!text.contains('`'), "{which}: no backtick in the {part}: {text}");
            assert!(!text.contains('\n') && !text.is_empty(), "{which}: the {part} is one line: {text}");
            assert!(!text.contains("/work/gone"), "{which}: no path in the {part}: {text}");
        }
        assert!(state.reason.ends_with('.') && state.what_to_do.ends_with('.'), "{which}: sentences: {state:?}");
        assert!(state.reason.chars().count() <= 110, "{which}: a reason of one line: {}", state.reason);
        assert!(!state.details.contains('\n'), "{which}: the details are one line: {}", state.details);
    }

    #[test]
    fn each_reason_that_makes_undo_unavailable_has_one_short_word_and_a_reason_with_no_backtick() {
        let all = reasons();
        assert_eq!(all.len(), 8, "the table has eight reasons");
        for error in &all {
            let state = undo_state(error);
            assert_eq!(state.word, "Undo off", "{error:?}");
            is_plain_and_short(&format!("{error:?}"), &state);
            assert!(!state.reason.contains("not a git repository"), "a plain folder is no reason now: {}", state.reason);
        }
    }

    #[test]
    fn the_word_for_a_snapshot_that_was_lost_by_the_clock_is_as_short_and_plain_as_the_others_and_the_first_wait_is_ten_seconds() {
        let state = slow_state();
        assert_eq!(state.word, "Undo off", "the word of the other reasons");
        is_plain_and_short("slow", &state);
        assert_eq!(
            (state.reason.as_str(), state.what_to_do.as_str(), state.details.as_str()),
            ("Undo is off for this turn: the folder was slow to read.", "Nothing is needed: the next turn tries again.", "")
        );
        assert_eq!(checkpoint::FIRST_WAIT, Duration::from_secs(10), "his number: the first snapshot of a folder is waited for ten seconds");
        assert!(checkpoint::FIRST_WAIT > checkpoint::HOOK_WAIT, "longer than the wait of a later one");
    }

    #[test]
    fn the_word_of_an_agent_that_takes_no_tools_is_as_short_and_plain_as_the_words_of_undo() {
        let state = super::super::session::tools_state("Fake Agent 1.2");
        assert_eq!(state.word, "No tools");
        is_plain_and_short("no tools", &state);
        assert!(state.reason.starts_with("Fake Agent 1.2 does not take tools"), "{}", state.reason);
        assert!(state.details.is_empty(), "there is nothing more to say of it");
    }

    #[test]
    fn the_table_says_each_reason_in_its_own_words_and_the_program_s_words_only_as_details() {
        let all: Vec<_> = reasons().iter().map(undo_state).collect();
        let words = |ix: usize| (all[ix].reason.as_str(), all[ix].what_to_do.as_str(), all[ix].details.as_str());
        // Thread has its capital (fix6_thread_capital).
        assert_eq!(
            words(0),
            ("Undo needs git, and git is not installed on this computer.", "Install git, then open a new Thread.", "")
        );
        assert_eq!(
            words(1),
            ("This folder is a bare git repository, which has no files to keep.", "Open the Thread in a folder that has the files.", "")
        );
        assert_eq!(
            words(2),
            ("The folder of this Thread is not there any more.", "Open the Thread in a folder that exists.", "/work/gone is not a folder")
        );
        assert_eq!(
            words(3),
            (
                // Mended to the new fact: the number has its thousands told apart, as every count of the window has.
                "This folder has more than 50,000 files, which is too many for undo to keep.",
                "Open the Thread in a smaller folder.",
                "To keep more, raise checkpoints_max_files in the settings file."
            )
        );
        assert_eq!(
            words(4),
            (
                "This folder has more than 2.0 GiB of files, which is too much for undo to keep.",
                "Open the Thread in a smaller folder.",
                "To keep more, raise checkpoints_max_mib in the settings file."
            )
        );
        assert_eq!(words(5), ("The name of this Thread cannot be used to keep its files.", "Open a new Thread.", "The name is a b"));
        assert_eq!(words(6), ("Cursio lost the place where it keeps the files for undo.", "Open a new Thread.", "no such checkpoint"));
        assert_eq!(
            words(7),
            (
                "Git could not save the files for undo.",
                "Try again in the next turn. If it stays, check that git works in this folder.",
                "git said: fatal: unable to read tree"
            )
        );
        // What git says goes in the details and is cut: a long line does not make a long card.
        let long = undo_state(&checkpoint::Error::Git(format!("fatal: {}", "x".repeat(400))));
        assert!(long.details.chars().count() <= "git said: ".len() + 160, "{}", long.details.len());
    }
}
