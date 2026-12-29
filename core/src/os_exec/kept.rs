//! One kept answer for what the window asks of folders that may not answer: the folders of a PATH, a project's repository.
//!
//! The thread that draws the window must never wait for a disk. A folder on a share that is gone holds each `stat` made in it for half a minute and more, and `asked_of_dirs` can only bound that wait to a
//! moment, which the window would then pay at every redraw and every tick that asks. So the window READS here, from memory and in no time, what was answered last; the fresh answer is asked on a thread of its
//! own, ONE question at a time for a table, and swapped in when it arrives, and the window is asked to repaint, once, if the swap changed anything (`on_swap`). A reader that comes before the first answer is
//! told there is none yet (`None`) and treats that as "as before": a program is not missing because nobody has looked yet.
//!
//! A table keeps answers under a GROUP (the PATH that they were asked for) and a KEY (what is asked of it, a program's name): a reader that comes with another group finds nothing kept, for what was kept was
//! asked of other folders. An answer is as old as `KEPT_FOR` at the most when it is read: the reader that finds it older asks the next one before it returns. What nobody has read for `WANTED_FOR` is
//! forgotten, so that the table asks about what is read now and no more.

use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

/// How old a kept answer may be when a reader finds it: an older one is still handed back (the window does not wait for the next), and the next is asked for at once.
pub const KEPT_FOR: Duration = Duration::from_secs(1);

/// How long a key that nobody reads goes on being asked about. It is forgotten after this, and asked from nothing if it is read again.
const WANTED_FOR: Duration = Duration::from_secs(30);

/// The most keys that one table keeps: the one that was read longest ago goes first.
pub(super) const MOST: usize = 256;

/// What a table asks, for the keys it is given each with the answer that is kept for it (if any): one answer for each key, in their order, or none for a key that could not be answered this time
/// (a folder that did not answer is no reason to say that a program is missing); what is kept stays for it then. It runs on a thread of the table's own, never on the window's, and it must end by itself in
/// a moment: a table asks one question at a time, so a question that never ended would be the last.
pub type Ask<K, V> = fn(&[(K, Option<V>)]) -> Vec<Option<V>>;

/// The answers that a window reads without waiting. A `static` of its kind, made with `Kept::new`.
pub struct Kept<G, K, V> {
    ask: Ask<K, V>,
    /// How old an answer may be when it is read before the next is asked for (`KEPT_FOR`).
    kept_for: Duration,
    /// Called, off the window's thread, after an answer that differs from the one that was kept was swapped in.
    swapped: fn(),
    held: Mutex<Held<G, K, V>>,
}

struct Held<G, K, V> {
    group: Option<G>,
    slots: Vec<Slot<K, V>>,
    /// A thread is asking for this table now.
    out: bool,
}

struct Slot<K, V> {
    key: K,
    answer: Option<V>,
    /// When the key was last asked about, whether or not there was an answer: a key that gets none is asked again after `KEPT_FOR`, not at once.
    asked: Option<Instant>,
    read: Instant,
}

impl<K, V> Slot<K, V> {
    fn due(&self, now: Instant, kept_for: Duration) -> bool {
        self.asked.is_none_or(|at| now.saturating_duration_since(at) >= kept_for)
    }
}

impl<G, K, V> Kept<G, K, V>
where
    G: Clone + PartialEq + Send + 'static,
    K: Clone + PartialEq + Send + 'static,
    V: Clone + PartialEq + Send + 'static,
{
    pub const fn new(ask: Ask<K, V>, swapped: fn()) -> Self {
        Kept { ask, kept_for: KEPT_FOR, swapped, held: Mutex::new(Held { group: None, slots: Vec::new(), out: false }) }
    }

    /// The table with answers that are kept for `kept_for` before the next is asked: a test that counts the questions says a time that no stall of a loaded machine reaches.
    #[cfg(any(test, test_support))]
    pub(super) const fn remembering(mut self, kept_for: Duration) -> Self {
        self.kept_for = kept_for;
        self
    }

    fn lock(&self) -> MutexGuard<'_, Held<G, K, V>> {
        self.held.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The answer that is kept for `key` of `group`, or none yet. It never waits for a disk: where the answer is old or missing, a thread is started to ask for a fresh one (unless one is asking), and the
    /// window is asked to repaint when that one comes in and says something else.
    pub fn read(&'static self, group: &G, key: &K) -> Option<V> {
        let now = Instant::now();
        let (answer, start) = {
            let mut held = self.lock();
            held.enter(group);
            let at = held.slot_of(key, now);
            let answer = held.slots[at].answer.clone();
            let start = !held.out && held.slots.iter().any(|slot| slot.due(now, self.kept_for));
            held.out |= start;
            (answer, start)
        };
        if start {
            self.start(None);
        }
        answer
    }

    /// `read` of each of `keys`, and the keys that have never been asked about are asked for now, together in one question, and waited for for `within` at the most in all (`first`): a place that judges from
    /// the answers for good (which account a Thread starts on) must not take "not yet" for an answer. The wait is paid once for a key; what has been asked about, or has an answer, is read from memory.
    pub fn read_or_first(&'static self, group: &G, keys: &[K], within: Duration) -> Vec<Option<V>> {
        let never_asked: Vec<K> = {
            let mut held = self.lock();
            held.enter(group);
            let now = Instant::now();
            keys.iter()
                .filter(|key| {
                    let at = held.slot_of(key, now);
                    held.slots[at].asked.is_none() && held.slots[at].answer.is_none()
                })
                .cloned()
                .collect()
        };
        if !never_asked.is_empty() {
            self.first(group, &never_asked, within);
        }
        keys.iter().map(|key| self.read(group, key)).collect()
    }

    /// Asks now for `keys` of `group`, on the thread that asks for the table, and waits for the first answer for `within` at the most: the first look of a window, made before its first frame, so that what
    /// is read in the first frame is what the computer says and not "not yet". A look that is late is swapped in when it comes, and no second question is made meanwhile. Where a question is out already,
    /// there is nothing to wait for and the keys are asked in their turn.
    pub fn first(&'static self, group: &G, keys: &[K], within: Duration) {
        let now = Instant::now();
        {
            let mut held = self.lock();
            held.enter(group);
            for key in keys {
                held.slot_of(key, now);
            }
            if held.out {
                return;
            }
            held.out = true;
        }
        let (done, wait) = std::sync::mpsc::channel::<()>();
        if self.start(Some(done)) {
            let _ = wait.recv_timeout(within);
        }
    }

    /// Every answer is taken as old: the next reader of each asks for a fresh one. A window that is shown again does this, for what it was told while it was away may be out of date.
    pub fn ask_again(&self) {
        for slot in &mut self.lock().slots {
            slot.asked = None;
        }
    }

    /// Starts the thread that asks, which `out` was already set for; it tells `first_done` when its first question is answered. Whether a thread was started.
    fn start(&'static self, first_done: Option<std::sync::mpsc::Sender<()>>) -> bool {
        let spawned = std::thread::Builder::new().name("kept-answer".into()).spawn(move || self.work(first_done));
        if spawned.is_err() {
            self.lock().out = false;
        }
        spawned.is_ok()
    }

    /// Asks for what is due, and again for what came in meanwhile, until nothing is due. The one place that clears `out`, where it is looked at under the same lock as what is due, so that a key that was
    /// added while the last question was out is never left without a thread to ask it.
    fn work(&'static self, mut first_done: Option<std::sync::mpsc::Sender<()>>) {
        let mut ends = Ends { table: self, done: false };
        loop {
            let (group, wanted) = {
                let mut held = self.lock();
                let now = Instant::now();
                held.slots.retain(|slot| now.saturating_duration_since(slot.read) < WANTED_FOR);
                let wanted: Vec<(K, Option<V>)> = held.slots.iter().filter(|slot| slot.due(now, self.kept_for)).map(|slot| (slot.key.clone(), slot.answer.clone())).collect();
                let Some(group) = held.group.clone().filter(|_| !wanted.is_empty()) else {
                    held.out = false;
                    ends.done = true;
                    return;
                };
                (group, wanted)
            };
            self.round(&group, wanted);
            if let Some(done) = first_done.take() {
                let _ = done.send(());
            }
        }
    }

    /// One question for `wanted`, and what it answered swapped in, unless the group moved while it was out (what was asked of other folders is no answer for these).
    fn round(&'static self, group: &G, wanted: Vec<(K, Option<V>)>) {
        let answers = (self.ask)(&wanted);
        let changed = {
            let mut held = self.lock();
            if held.group.as_ref() != Some(group) {
                return;
            }
            let now = Instant::now();
            let mut changed = false;
            for (at, (key, _)) in wanted.iter().enumerate() {
                let Some(slot) = held.slots.iter_mut().find(|slot| slot.key == *key) else { continue };
                slot.asked = Some(now);
                if let Some(Some(new)) = answers.get(at)
                    && slot.answer.as_ref() != Some(new)
                {
                    slot.answer = Some(new.clone());
                    changed = true;
                }
            }
            changed
        };
        if changed {
            (self.swapped)();
        }
    }
}

#[cfg(any(test, test_support))]
impl<G, K, V> Kept<G, K, V> {
    /// How many keys are kept now.
    pub(super) fn keys_kept(&self) -> usize {
        self.held.lock().unwrap_or_else(PoisonError::into_inner).slots.len()
    }
}

impl<G: PartialEq + Clone, K: PartialEq + Clone, V> Held<G, K, V> {
    /// The group that is read for: where it is another one, what was kept was asked of other folders and goes.
    fn enter(&mut self, group: &G) {
        if self.group.as_ref() != Some(group) {
            self.group = Some(group.clone());
            self.slots.clear();
        }
    }

    /// Where `key` is kept, made when it was not, and noted as read now.
    fn slot_of(&mut self, key: &K, now: Instant) -> usize {
        if let Some(at) = self.slots.iter().position(|slot| slot.key == *key) {
            self.slots[at].read = now;
            return at;
        }
        if self.slots.len() >= MOST
            && let Some(oldest) = self.slots.iter().enumerate().min_by_key(|(_, slot)| slot.read).map(|(at, _)| at)
        {
            self.slots.swap_remove(oldest);
        }
        self.slots.push(Slot { key: key.clone(), answer: None, asked: None, read: now });
        self.slots.len() - 1
    }
}

/// Lets a table ask again when the thread that was asking for it ended any way but by itself (a question that panicked).
struct Ends<'a, G, K, V> {
    table: &'a Kept<G, K, V>,
    done: bool,
}

impl<G, K, V> Drop for Ends<'_, G, K, V> {
    fn drop(&mut self) {
        if !self.done {
            self.table.held.lock().unwrap_or_else(PoisonError::into_inner).out = false;
        }
    }
}

// ---- the windows that are told

type Wake = Box<dyn Fn() -> bool + Send + Sync>;

fn wakes() -> MutexGuard<'static, Vec<Wake>> {
    static WAKES: Mutex<Vec<Wake>> = Mutex::new(Vec::new());
    WAKES.lock().unwrap_or_else(PoisonError::into_inner)
}

/// What is called when a kept answer changed, off the window's thread: it asks the window to repaint and says whether it is still wanted (false once the window is gone, and it is let go).
pub fn on_swap(wake: impl Fn() -> bool + Send + Sync + 'static) {
    wakes().push(Box::new(wake));
}

/// Tells every window that a kept answer changed (`on_swap`), once for the swap and whatever the number of windows.
pub fn tell_windows() {
    wakes().retain(|wake| wake());
}
