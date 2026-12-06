//! What a script hears (`cursio events`): a connection that says `Request::Events` is told each thing that happens in a pane from then on, as a `Reply::Event` that holds what happened and the pane as it
//! stands just after. It may ask for some panes and some kinds only, and is told nothing else.
//!
//! The server already knows each of them where it keeps the pane: a pane is made in `start_carrying` and taken out of the table in `close_pane`, what an agent says of its state is kept by `apply_said`
//! and cleared where the shell is back in front (`watch_panes`), a title and a bell come out of the pane's terminal in `answer`, the folder is the one that the windows are told (`watch_panes`), and a
//! program's end is `pane_exited`. Each of those places asks `listening` first, which is one load, so that a server that nobody listens to does nothing more than it did.
//!
//! A listener never holds up a pane. The places that tell are the threads that read the panes and often hold a pane's lock, so a line that is full is not waited for, as it is for a window: the connection
//! that cannot keep up is closed, and the program that listens finds the end of the stream. The one lock here is a leaf: nothing else is taken while it is held.

use super::*;
use crate::wire::{EventKind, PaneEvent};

/// The shortest time between two bells of one pane that are told. A program that rings in a loop, or a pane that prints a file of bytes, rings thousands of times in a second, and a script that wants to
/// know that the pane rang does not want each of them.
pub(super) const BELL_GAP: Duration = Duration::from_millis(250);

/// One connection that listens, and what it asked to hear: some panes (by number) and some kinds, where none named means all of them.
struct Listener {
    client: Arc<Client>,
    panes: Vec<u32>,
    kinds: Vec<EventKind>,
}

impl Listener {
    /// Whether it asked to be told that `kind` happened in `pane`.
    fn wants(&self, pane: u32, kind: EventKind) -> bool {
        (self.panes.is_empty() || self.panes.contains(&pane)) && (self.kinds.is_empty() || self.kinds.contains(&kind))
    }
}

/// The connections that listen, and the bells that were counted for them.
#[derive(Default)]
struct Heard {
    listening: Vec<Listener>,
    /// When each pane last rang a bell that was told, so that a ring that comes within `BELL_GAP` of it is not. Kept only while someone listens, and a pane's entry goes when the pane does.
    bells: HashMap<u32, Instant>,
}

/// Who listens. `count` is read by every place that has something to tell, without the lock.
#[derive(Default)]
pub(super) struct Listeners {
    count: AtomicU32,
    heard: Mutex<Heard>,
}

/// What an agent said, as far as a script is told it: its state and the words with it.
pub(super) type StateOf = (Option<AgentState>, Option<String>);

/// The state and the words that `inner` holds now, for `state_changed` to compare with the ones after.
pub(super) fn state_of(inner: &PaneInner) -> StateOf {
    inner.status.as_ref().map_or((None, None), |status| (Some(status.state), status.message.clone()))
}

/// What is told of `pane` when `kind` happened to it: the pane as `inner` holds it.
pub(super) fn event_of(kind: EventKind, pane: &Pane, inner: &PaneInner) -> PaneEvent {
    PaneEvent {
        kind,
        pane: pane.id,
        name: inner.name.clone(),
        program: inner.process.clone(),
        folder: inner.cwd.clone(),
        title: inner.title.clone(),
        state: inner.status.as_ref().map(|status| status.state),
        message: inner.status.as_ref().and_then(|status| status.message.clone()),
        exited: inner.exited,
        parent: pane.parent(),
    }
}

impl Server {
    /// Whether any script listens: what a place that is about to tell asks first.
    pub(super) fn listening(&self) -> bool {
        self.listeners.count.load(Ordering::Acquire) > 0
    }

    /// A connection said `Events`, for the `panes` and `kinds` given (none named: all): it is told what happens from now on. It is among the listeners before it is answered, so that nothing is told to it
    /// ahead of its answer and lost: the command takes news that comes before its `Ok` for what it is. Saying it a second time changes what the connection is told from then on and nothing else.
    pub(super) fn listen_for_events(&self, client: &Arc<Client>, panes: Vec<u32>, kinds: Vec<EventKind>) {
        {
            let mut heard = lock(&self.listeners.heard);
            let asked = Listener { client: client.clone(), panes, kinds };
            match heard.listening.iter().position(|listener| listener.client.id == client.id) {
                Some(at) => heard.listening[at] = asked,
                None => heard.listening.push(asked),
            }
            self.listeners.count.store(heard.listening.len() as u32, Ordering::Release);
        }
        client.reply(&Reply::Ok);
    }

    /// A connection is gone: it is told nothing more, and once nobody listens the bells that were counted are let go of.
    pub(super) fn forget_events_of(&self, client: u64) {
        let mut heard = lock(&self.listeners.heard);
        heard.listening.retain(|listener| listener.client.id != client);
        if heard.listening.is_empty() {
            heard.bells.clear();
        }
        self.listeners.count.store(heard.listening.len() as u32, Ordering::Release);
    }

    /// Whether some connection asked to be told that `kind` happened in `pane`: what is asked before anything is made to be told, so that a pane that nobody listens to costs nothing.
    fn anyone_wants(&self, pane: u32, kind: EventKind) -> bool {
        lock(&self.listeners.heard).listening.iter().any(|listener| listener.wants(pane, kind))
    }

    /// Tells the listeners that `kind` happened in `pane`, with the pane as `inner` holds it (the caller has the pane's lock, or has just taken it). Never waits: see the top of this file.
    pub(super) fn tell_event(&self, kind: EventKind, pane: &Pane, inner: &PaneInner) {
        if self.listening() && self.anyone_wants(pane.id, kind) {
            self.tell_listeners(event_of(kind, pane, inner));
        }
    }

    /// Puts one frame in the line of each listener that asked for this event and is still there. A line that is full is closed rather than waited for, and one that is already closed is let go of.
    pub(super) fn tell_listeners(&self, event: PaneEvent) {
        let (pane, kind) = (event.pane, event.kind);
        let mut frame: Option<Frame> = None;
        let mut heard = lock(&self.listeners.heard);
        heard.listening.retain(|listener| {
            if !listener.wants(pane, kind) {
                return true;
            }
            let told = frame.get_or_insert_with(|| Arc::new(wire::control(&Reply::Event(event.clone())))).clone();
            match listener.client.out.try_send(told) {
                Ok(()) => true,
                Err(TrySendError::Full(_)) => {
                    listener.client.disconnect();
                    false
                }
                Err(TrySendError::Disconnected(_)) => false,
            }
        });
        self.listeners.count.store(heard.listening.len() as u32, Ordering::Release);
    }

    /// The program of `pane` rang the bell. One ring in `BELL_GAP` is told.
    pub(super) fn bell_rang(&self, pane: &Pane, inner: &PaneInner) {
        self.bell_rang_at(pane, inner, Instant::now());
    }

    /// `bell_rang` at the time `now`, which a test gives so that it never waits for a clock.
    pub(super) fn bell_rang_at(&self, pane: &Pane, inner: &PaneInner, now: Instant) {
        if !self.listening() || !self.anyone_wants(pane.id, EventKind::Bell) {
            return;
        }
        {
            let mut heard = lock(&self.listeners.heard);
            if heard.bells.get(&pane.id).is_some_and(|last| now.saturating_duration_since(*last) < BELL_GAP) {
                return;
            }
            heard.bells.insert(pane.id, now);
        }
        self.tell_event(EventKind::Bell, pane, inner);
    }

    /// `pane` was put in the table (`start_carrying`) and its program has not been read yet: the listeners are told that it is there, so that whatever it prints comes after. The pane's lock is taken here for a
    /// moment.
    pub(super) fn pane_appeared(&self, pane: &Pane) {
        if self.listening() {
            let inner = lock(&pane.inner);
            self.tell_event(EventKind::Appeared, pane, &inner);
        }
    }

    /// `pane` has been taken out of the table (`close_pane`): the listeners are told, with the pane as it was when it went, and what was counted of its bells goes. The pane's lock is taken here for a
    /// moment, as `close_pane` takes it for what else it reads of the pane, so no caller of it holds that lock.
    pub(super) fn pane_gone(&self, pane: &Pane) {
        if !self.listening() {
            return;
        }
        lock(&self.listeners.heard).bells.remove(&pane.id);
        let inner = lock(&pane.inner);
        self.tell_event(EventKind::Gone, pane, &inner);
    }

    /// What the agent in `pane` says of its state was `before` (`state_of`, read before the word was kept) and is what `inner` holds now: told when it is not the same. A step that only changes what
    /// the agent is doing leaves the state and the words as they were, and is no news to a script.
    pub(super) fn state_changed(&self, pane: &Pane, inner: &PaneInner, before: StateOf) {
        if state_of(inner) != before {
            self.tell_event(EventKind::State, pane, inner);
        }
    }

    /// How many connections listen and how many panes have a bell counted for them: what a test asks to see that nothing is kept for a connection that left or for a pane that is gone.
    #[cfg(test)]
    pub(super) fn held_for_listeners(&self) -> (usize, usize) {
        let heard = lock(&self.listeners.heard);
        (heard.listening.len(), heard.bells.len())
    }
}
