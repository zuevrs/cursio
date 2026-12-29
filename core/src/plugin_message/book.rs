//! What the window has asked a plugin of its messages, and what came back.
//!
//! A message is drawn by Cursio at once, as it always was, and a plugin's tree takes its place when it comes: the Thread never waits for a plugin. The first time a message is drawn with a plugin
//! chosen it is asked for (`look`), and what is asked is kept by the message's place, the words it was asked for (`rev`) and the plugin's answer, so that a message is asked for once however
//! often a frame draws it. A plugin has `WAIT` to answer; after that the message stays as Cursio draws it and a late answer is dropped, so that no tree ever appears for a message that has
//! been drawn the other way for a while, and no answer is taken for words that have changed since (the answer names the ask, and an ask belongs to one `rev` of one message).
//!
//! The work is held. Only `MOST_ASKED` asks are out at once and the rest wait their turn, at most `MOST_QUEUED` of them; each tree is a few kilobytes and only `KEPT` are kept; a plugin that is
//! late or fails `FAULTS` times in a minute is held down for messages (`down`) for `DOWN_FOR`, and every message goes back to Cursio's drawing at once; it is asked again when that time is over,
//! or when the choice is made again, which is what a person does when they turn the plugin's switch off and on, or what a plugin that is started again gives (the window tells the book who
//! draws, `set_provider`, and a plugin that is not up is none).
//!
//! The book is a plain value with no clock and no window: it is given the time, and what it keeps of the windows that wait for an answer is whatever the caller wants back (`W`: the chat and
//! the row). The thread-local that holds the window's book, and the drawing, are in `chat_ui`.

use std::collections::{HashMap, VecDeque};
use std::sync::Arc;
use std::time::{Duration, Instant};

use serde_json::Value as Json;

use super::Role;
use super::choice::Provider;
use super::tree::Tree;

/// How long a plugin has to answer an ask, after it was sent.
pub const WAIT: Duration = Duration::from_millis(400);

/// How many asks are out at once, how many wait for their turn, and how many trees (and failures) are kept between frames.
pub const MOST_ASKED: usize = 6;
pub const MOST_QUEUED: usize = 64;
pub const KEPT: usize = 256;

/// How many late or failed answers within `FAULT_WINDOW` put the plugin down for messages.
pub const FAULTS: usize = 3;
pub const FAULT_WINDOW: Duration = Duration::from_secs(60);

/// How long a plugin that was held down stays down before its messages are asked for again.
pub const DOWN_FOR: Duration = Duration::from_secs(120);

/// A message: the Thread it is in (the number of its session) and its place.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Key {
    pub session: u64,
    pub ix: usize,
}

/// What is sent to the plugin for one message: the number to answer by, the plugin, the message, the words it is for, and the subject itself.
#[derive(Clone, Debug, PartialEq)]
pub struct Ask {
    pub id: u64,
    pub plugin: String,
    pub key: Key,
    pub rev: u64,
    pub subject: Json,
    /// How many blocks the subject lists, which the tree it gets back may place.
    pub blocks: usize,
}

/// What a message is now.
#[derive(Clone, Debug)]
pub enum Look {
    /// The plugin's tree for these very words.
    Drawn(Arc<Tree>),
    /// The ask is out, or waits for its turn: the message is Cursio's until the answer comes.
    Waiting,
    /// Cursio's: no plugin draws it, or the plugin did not.
    Stock,
}

enum State {
    Queued { subject: Json, blocks: usize },
    Waiting { id: u64, since: Instant },
    Drawn(Arc<Tree>),
    Failed,
}

struct Entry<W> {
    rev: u64,
    state: State,
    watchers: Vec<W>,
    /// When it was last looked at: what is let go of first is what was looked at longest ago.
    stamp: u64,
}

/// An ask that is out: the message it is for, and the window whose half it was given to (none until it is given to one, `routed`).
struct Out {
    key: Key,
    to: Option<u64>,
}

/// What a change of the book asks of the window: the windows that were waiting for a tree that has come (they measure the message again), the asks that can go now, and whether the plugin
/// is held down (every message is Cursio's again, and the rows are made again).
pub struct Moved<W> {
    pub watchers: Vec<W>,
    pub asks: Vec<Ask>,
    pub down: bool,
}

impl<W> Moved<W> {
    fn none() -> Self {
        Moved { watchers: Vec::new(), asks: Vec::new(), down: false }
    }
}

/// What the window knows of the messages that a plugin draws.
pub struct Book<W> {
    provider: Option<Provider>,
    /// Why the plugin is held down, and since when.
    down: Option<(String, Instant)>,
    entries: HashMap<Key, Entry<W>>,
    queue: VecDeque<Key>,
    /// The asks that are out, by their number.
    waiting: HashMap<u64, Out>,
    next: u64,
    clock: u64,
    faults: Vec<Instant>,
}

impl<W: Clone + PartialEq> Default for Book<W> {
    fn default() -> Self {
        Book { provider: None, down: None, entries: HashMap::new(), queue: VecDeque::new(), waiting: HashMap::new(), next: 0, clock: 0, faults: Vec::new() }
    }
}

impl<W: Clone + PartialEq> Book<W> {
    /// The plugin that draws now, which may be held down.
    pub fn provider(&self) -> Option<&Provider> {
        self.provider.as_ref()
    }

    /// Why the plugin is held down for messages, when it is.
    pub fn down(&self) -> Option<&str> {
        self.down.as_ref().map(|(why, _)| why.as_str())
    }

    /// Whether a plugin draws messages of this kind at `now`: it is the one that was chosen, it asked for this kind, and it is not held down.
    pub fn draws(&self, role: Role, now: Instant) -> bool {
        let held = self.down.as_ref().is_some_and(|(_, since)| now.saturating_duration_since(*since) < DOWN_FOR);
        !held && self.provider.as_ref().is_some_and(|provider| provider.draws(role))
    }

    /// Who draws is now `provider` (none for Cursio). A plugin that is the one that drew before is no change and keeps what it was told, and held down; another plugin, or none, forgets all of
    /// it. Whether the plugin that draws is another one, which is when the rows are made again.
    pub fn set_provider(&mut self, provider: Option<Provider>) -> bool {
        if self.provider == provider {
            return false;
        }
        self.provider = provider;
        self.forget();
        true
    }

    fn forget(&mut self) {
        self.down = None;
        self.entries.clear();
        self.queue.clear();
        self.waiting.clear();
        self.faults.clear();
    }

    /// What the message `key` is, for the words `rev` of it. A message that was never asked for is asked for (`subject` makes what is sent, and how many blocks it lists) and is `Waiting`; the
    /// asks that can go now are given back. `watcher` is the window that draws it, told when the answer comes.
    pub fn look(&mut self, key: Key, role: Role, rev: u64, subject: impl FnOnce() -> (Json, usize), now: Instant, watcher: Option<W>) -> (Look, Vec<Ask>) {
        if !self.draws(role, now) {
            return (Look::Stock, Vec::new());
        }
        if self.down.take().is_some() {
            // The time of its being down is over: it is asked again, with nothing kept of before.
            self.forget();
        }
        self.clock += 1;
        let stamp = self.clock;
        let mut replace = false;
        if let Some(entry) = self.entries.get_mut(&key) {
            if entry.rev == rev {
                entry.stamp = stamp;
                match &entry.state {
                    State::Drawn(tree) => return (Look::Drawn(tree.clone()), Vec::new()),
                    State::Failed => return (Look::Stock, Vec::new()),
                    // The time is up and the window's timer has not said so yet: the message is Cursio's already.
                    State::Waiting { since, .. } if now.saturating_duration_since(*since) >= WAIT => return (Look::Stock, Vec::new()),
                    State::Waiting { .. } | State::Queued { .. } => {}
                }
                if let Some(watcher) = watcher
                    && !entry.watchers.contains(&watcher)
                {
                    entry.watchers.push(watcher);
                }
                return (Look::Waiting, Vec::new());
            }
            replace = true;
        }
        if replace {
            self.drop_entry(key);
        }
        if self.queue.len() >= MOST_QUEUED {
            return (Look::Stock, Vec::new());
        }
        let (subject, blocks) = subject();
        self.entries.insert(key, Entry { rev, state: State::Queued { subject, blocks }, watchers: watcher.into_iter().collect(), stamp });
        self.queue.push_back(key);
        self.make_room();
        (Look::Waiting, self.pump(now))
    }

    /// Whether a tree for these very words is drawn for the message: what the rows are measured by, so that a row that a tree came to is measured again.
    pub fn drawn(&self, key: Key, rev: u64) -> bool {
        self.entries.get(&key).is_some_and(|entry| entry.rev == rev && matches!(entry.state, State::Drawn(_)))
    }

    fn drop_entry(&mut self, key: Key) {
        let Some(entry) = self.entries.remove(&key) else { return };
        match entry.state {
            State::Waiting { id, .. } => {
                self.waiting.remove(&id);
            }
            State::Queued { .. } => self.queue.retain(|queued| *queued != key),
            State::Drawn(_) | State::Failed => {}
        }
    }

    /// Lets go of what was looked at longest ago, when there is more than `KEPT`. What waits for an answer is never let go of.
    fn make_room(&mut self) {
        while self.entries.len() > KEPT {
            let oldest = self.entries.iter().filter(|(_, entry)| matches!(entry.state, State::Drawn(_) | State::Failed)).min_by_key(|(_, entry)| entry.stamp).map(|(key, _)| *key);
            match oldest {
                Some(key) => {
                    self.entries.remove(&key);
                }
                None => break,
            }
        }
    }

    /// Sends the asks that wait, as many as there is room for.
    fn pump(&mut self, now: Instant) -> Vec<Ask> {
        let mut asks = Vec::new();
        let Some(plugin) = self.provider.as_ref().map(|provider| provider.id.clone()) else { return asks };
        while self.waiting.len() < MOST_ASKED {
            let Some(key) = self.queue.pop_front() else { break };
            let Some(entry) = self.entries.get_mut(&key) else { continue };
            let State::Queued { .. } = entry.state else { continue };
            self.next += 1;
            let id = self.next;
            let State::Queued { subject, blocks } = std::mem::replace(&mut entry.state, State::Waiting { id, since: now }) else { continue };
            self.waiting.insert(id, Out { key, to: None });
            asks.push(Ask { id, plugin: plugin.clone(), key, rev: entry.rev, subject, blocks });
        }
        asks
    }

    /// A plugin's late or failed answer is counted, and the third within `FAULT_WINDOW` holds it down. Whether it did.
    fn fault(&mut self, now: Instant, why: &str) -> bool {
        self.faults.push(now);
        self.faults.retain(|at| now.saturating_duration_since(*at) < FAULT_WINDOW);
        if self.faults.len() < FAULTS {
            return false;
        }
        self.forget();
        self.down = Some((why.to_string(), now));
        true
    }

    /// The plugin answered the ask `id`, with a tree or with why it has none. An answer to an ask that is not out any more (its little while was over, the words changed, another plugin draws now)
    /// is dropped, and never counts for anything.
    pub fn answered(&mut self, id: u64, answer: Result<Tree, String>, now: Instant) -> Moved<W> {
        let Some(Out { key, .. }) = self.waiting.remove(&id) else { return Moved::none() };
        let mut moved = Moved::none();
        let Some(entry) = self.entries.get_mut(&key) else { return moved };
        // An answer after the little while is late even if the window's timer has not said so yet: the message may have been drawn as Cursio's already.
        let late = matches!(entry.state, State::Waiting { since, .. } if now.saturating_duration_since(since) >= WAIT);
        let answer = if late { Err("it did not answer in time".to_string()) } else { answer };
        match answer {
            Ok(tree) => {
                entry.state = State::Drawn(Arc::new(tree));
                moved.watchers = std::mem::take(&mut entry.watchers);
            }
            Err(why) => {
                entry.state = State::Failed;
                entry.watchers.clear();
                moved.down = self.fault(now, &why);
            }
        }
        moved.asks = self.pump(now);
        moved
    }

    /// The little while of the ask `id` has passed (the window's timer says so): a message that still waits is Cursio's, and the plugin is late. Before the time is up this is nothing.
    pub fn expired(&mut self, id: u64, now: Instant) -> Moved<W> {
        let Some(key) = self.waiting.get(&id).map(|out| out.key) else { return Moved::none() };
        let Some(entry) = self.entries.get_mut(&key) else { return Moved::none() };
        let State::Waiting { since, .. } = entry.state else { return Moved::none() };
        if now.saturating_duration_since(since) < WAIT {
            return Moved::none();
        }
        self.waiting.remove(&id);
        entry.state = State::Failed;
        entry.watchers.clear();
        let mut moved = Moved::none();
        moved.down = self.fault(now, "it did not answer in time");
        moved.asks = self.pump(now);
        moved
    }

    /// The ask `id` was given to the half of window `window`: only that window's answer to it is taken (`answered_by`), and it is taken back when that window goes (`withdraw_from`).
    pub fn routed(&mut self, id: u64, window: u64) {
        if let Some(out) = self.waiting.get_mut(&id) {
            out.to = Some(window);
        }
    }

    /// What window `window` answered for the ask `id`. An answer that is not from the window that the ask was given to (or for an ask that was given to none) is not taken: the ask stays out for the
    /// answer that it is to get, and nothing is counted against anybody.
    pub fn answered_by(&mut self, window: u64, id: u64, answer: Result<Tree, String>, now: Instant) -> Moved<W> {
        if self.waiting.get(&id).is_none_or(|out| out.to != Some(window)) {
            return Moved::none();
        }
        self.answered(id, answer, now)
    }

    /// The asks that were given to window `window` are never answered, for the window is gone: they are taken back, and the messages they were for are asked for again the next time they are drawn,
    /// through a window that is left. The plugin has no fault for it. What comes back is the windows that drew those messages (to draw them again) and the asks that can go now.
    pub fn withdraw_from(&mut self, window: u64, now: Instant) -> Moved<W> {
        self.withdraw(now, |out, _| out.to == Some(window))
    }

    /// The asks `ids` were given to no window (none took them), so they are never answered either: they are taken back as above.
    pub fn give_up(&mut self, ids: &[u64], now: Instant) -> Moved<W> {
        self.withdraw(now, |_, id| ids.contains(&id))
    }

    fn withdraw(&mut self, now: Instant, gone: impl Fn(&Out, u64) -> bool) -> Moved<W> {
        let mut taken: Vec<(u64, Key)> = self.waiting.iter().filter(|(id, out)| gone(out, **id)).map(|(id, out)| (*id, out.key)).collect();
        taken.sort_by_key(|(id, _)| *id);
        let mut moved = Moved::none();
        for (id, key) in taken {
            self.waiting.remove(&id);
            if let Some(entry) = self.entries.get_mut(&key) {
                moved.watchers.append(&mut entry.watchers);
            }
            self.drop_entry(key);
        }
        moved.asks = self.pump(now);
        moved
    }

    /// How many messages are kept, how many asks are out, and how many wait for their turn: what a test reads.
    #[cfg(any(test, test_support))]
    pub fn counts(&self) -> (usize, usize, usize) {
        (self.entries.len(), self.waiting.len(), self.queue.len())
    }
}
