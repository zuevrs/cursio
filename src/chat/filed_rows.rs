//! A Thread's rows, with a file to lie in while nobody looks at them.
//!
//! A window keeps every row of a Thread for as long as its pane lives. The program keeps only the newest of them to tell again (`MOST_KEPT` of `acp::engine`), so the window's rows are the
//! one copy of the older ones, and a Thread that is busy and out of sight grows by what its turns say: measured with a stand-in agent, a row held 0.45 to 1.6 KB in the window (4.8 KB where
//! a row was four times as long), and ten busy Threads grew by 54 to 190 MB in an hour that nobody spent looking at them (576 MB with the long rows).
//!
//! `Rows` takes the place of the `Vec<Item>` that `ChatLog::items` was, and is used as one (`Deref` and `DerefMut`: no reader of the rows is changed). While the Thread is out of sight and
//! nothing has read or changed its rows for `QUIET_LOOKS` looks (the window looks at its panes every second), they are written to a file, whole, by `atomic_file` (for the person alone,
//! never half written), and let go of. The first read or change after that reads the file back, all of it, and the rows are as they were: the same rows under the same numbers, which
//! matters because a row's number is the program's number too (`Input::Truncate`, `Event::Truncated`, `ChatEvent::RestartFrom` and `ForkFrom`). The list therefore keeps its place and the
//! find reads the same words. Nothing here cuts a person's text, so nothing asks `graphemes`.
//!
//! A row that no line of a file can say (a card with its buttons, a git row: the few rows that hold shapes of the window's own) stays in memory with its number and is put back between the
//! rows that are read. A file that is gone or half there gives a quiet note in the place of each row that it cannot give, so that the numbers still agree, and the window's own log says so.
//!
//! A few things are asked of the rows over and over, by looks that the window makes at every Thread: whether a call runs, how many messages wait, whether a turn has ended
//! (`facts`), whether the person has written (`has_user`, `has_talked`), what the agent said last (`last_said`) and which question waits (`asked`). They answer without reading
//! anything back (a filed Thread answers from what was known when it was written and from the cards that stayed in memory) and are no read of the rows, so that a look that is made
//! every second does not keep every Thread's rows in memory. Anything else that reads a Thread's rows does, and starts its quiet again. What the window asks of every Thread each time it
//! saves its state is asked through `memo`, which keeps the answer until the rows change, so that a Thread that lies in its file and is saved over and over is read back at most once.
//!
//! A file is kept after it was read when nothing changed the rows since, and is used again when the Thread has been quiet again: a Thread that is only looked at, over and over, is written once.
//! A Thread that something writes to soon after it was filed (an agent that wakes every few minutes in a pane nobody looks at) is not one to file again soon: each such write doubles the wait
//! before the next filing, up to `MOST_BACKED_OFF` times, and a Thread that then lay filed for `FORGIVEN_AFTER` looks begins again. So no Thread is written over and over.
//! A file lives as long as its `Rows`; the folder of a window is `thread-rows/PID` in the data folder, and one whose process has ended is swept at the first write of the next.
//!
//! Nothing here touches a window, so the headless session server compiles it too.

use super::{Ask, Detail, How, Item, Tool, ToolState};
use crate::atomic_file;
use serde::{Deserialize, Serialize};
use std::any::Any;
use std::borrow::Cow;
use std::ops::{Deref, DerefMut};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};

/// How many looks (the window makes one a second) a Thread's rows must lie unread and unchanged before they go to a file. A Thread that the person leaves and comes back to is read again
/// within the minute, and a write and a read for that would cost more than the rows weigh while they wait.
pub const QUIET_LOOKS: u32 = 90;

/// The fewest rows worth a file: a Thread of fewer weighs less than a write costs.
pub const MIN_ROWS: usize = 500;

/// After a write that failed (a full disk, a folder that cannot be made): how many looks go by before the next try.
const RETRY_LOOKS: u32 = 300;

/// How many times the wait before a filing may double: `QUIET_LOOKS` shifted by this many is the longest, three quarters of an hour.
pub const MOST_BACKED_OFF: u32 = 5;

/// How many looks a Thread must have lain filed, when something then writes to it, for its wait to begin again at `QUIET_LOOKS`: half an hour.
pub const FORGIVEN_AFTER: u32 = 20 * QUIET_LOOKS;

/// What stands in the place of a row that its file could not give back.
pub const UNREADABLE: &str = tr_const!("This part of the Thread could not be read back.");

/// The names under which the window's saves and looks ask the rows (`Rows::memo`): the note of a switch of agent (`workspace::carry_on`), the last turn that was kept
/// (`workspace::card::turn_group`), what the rows say of the agent's sign-in (`workspace::sign_in_memory`, at every event of every pane) and where they end and whether the agent's words
/// are the last of them (`ChatLog::writing_item`, asked when a Thread's view is made). The window asks all of them while the rows are
/// still in memory, just before it files them (`Rows::look_asking`), so that a Thread that lies in its file is not read back for them: measured, twelve Threads that went to their files were
/// all read back at the Asleep step, thirteen minutes later, for the first two, and six of them once more for the third.
pub const SEAM: &str = "seam";
pub const LAST_KEPT: &str = "last_kept";
pub const SIGN_IN: &str = "sign_in";
pub const TAIL: &str = "tail";

/// What the looks that the window makes at its Threads over and over (every second, at every drawing of the rail) ask of their rows. A Thread that is filed answers them from what was
/// known when it went to the file, and is not read back for them: a look that read every row of every Thread once a second would keep every Thread's rows in memory.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Facts {
    /// A call of a tool has not ended.
    pub running_tool: bool,
    /// How many messages of the person wait for their turn.
    pub queued_users: usize,
    /// A turn of the Thread has ended.
    pub footer: bool,
    /// A message of the person is among the rows, queued or not.
    pub has_user: bool,
    /// A message of the person that is not queued any more is among the rows.
    pub has_talked: bool,
}

fn facts_of(rows: &[Item]) -> Facts {
    #[cfg(test)]
    FACTS_WALKS.with(|walks| walks.set(walks.get() + 1));
    let mut facts = Facts::default();
    for item in rows {
        match item {
            Item::Tool(tool) if tool.state == ToolState::Running => facts.running_tool = true,
            Item::User { queued, .. } => {
                facts.has_user = true;
                if *queued {
                    facts.queued_users += 1;
                } else {
                    facts.has_talked = true;
                }
            }
            Item::Footer { .. } => facts.footer = true,
            _ => {}
        }
    }
    facts
}

/// What the questions that the window asks at every frame (does a question wait? how many messages of the person had their turn, how many wait for it?) need of the rows,
/// found in one walk over them. Each of them was a walk over every row at every ask, and the bars and cards of the window ask in every frame, which rows at rest need not be.
#[derive(Clone, Copy, Default)]
struct Scan {
    /// The place of the last question that has no answer.
    asked_at: Option<usize>,
    /// How many messages of the person have had their turn.
    sent: usize,
    /// How many messages of the person wait for it.
    queued: usize,
    /// How many messages of the person come before the last end of a turn: the turn that began from each of those is over.
    ended: usize,
}

fn scan_of(rows: &[Item]) -> Scan {
    let mut scan = Scan::default();
    for (at, item) in rows.iter().enumerate() {
        match item {
            Item::Ask(ask) if ask.answer.is_none() => scan.asked_at = Some(at),
            Item::User { queued: true, .. } => scan.queued += 1,
            Item::User { queued: false, .. } => scan.sent += 1,
            Item::Footer { .. } => scan.ended = scan.sent + scan.queued,
            _ => {}
        }
    }
    scan
}

/// The name under which the rows keep their `Scan` (`Rows::scan`).
const SCAN: &str = "scan";

#[cfg(test)]
thread_local! {
    /// How many walks over all the rows `facts_of` has made on a test's thread: what a test counts to tell that the window's look at a Thread does not walk its rows every time.
    pub(crate) static FACTS_WALKS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// What the agent last said in words that are not blank.
fn last_said_of(rows: &[Item]) -> Option<String> {
    rows.iter().rev().find_map(|item| match item {
        Item::Said(text) if !text.trim().is_empty() => Some(text.clone()),
        _ => None,
    })
}

/// A name for one row that stays with it while rows come in and go out around it and the numbers of the rows after them move (`Rows::id_of`, `Rows::place_of`). A message that is
/// picked while the agent is writing keeps its name when a queued message of the person is put in front of the answer, when one is taken out or when two change places; it is never the
/// name of another row, not even of a row of another Thread, for the names come from one count for the whole program.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct RowId(u64);

impl RowId {
    fn fresh() -> RowId {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        RowId(NEXT.fetch_add(1, Ordering::Relaxed))
    }
}

/// Makes `ids`, the names of the rows in their order, as many as the `len` rows there are now. Rows that came by a call that did not say where (`extend`) are named at the end, where
/// such rows are put. Fewer rows than names means that rows went by a call that did not say which (`split_off`, `drain`), so no name can be told to belong to its row any more: every
/// row is named again and what was held of the old names finds nothing, which is the safe answer.
fn settled(ids: &mut Vec<RowId>, len: usize) {
    if ids.len() < len {
        let more = len - ids.len();
        ids.extend((0..more).map(|_| RowId::fresh()));
    } else if ids.len() > len {
        ids.clear();
        ids.extend((0..len).map(|_| RowId::fresh()));
    }
}

/// The questions that were asked of the rows with `memo` and what each said, by the name of the question.
type Memos = Vec<(&'static str, Box<dyn Any + Send + Sync>)>;

/// The questions that were asked of the rows with `memo_for`: the name of the question, what it was asked about, and what it said (shared, so that it is handed on without a copy).
type KeyedMemos = Vec<(&'static str, Box<dyn Any + Send + Sync>, Arc<dyn Any + Send + Sync>)>;

/// How many answers one question keeps under `memo_for`, one for each thing it was asked about: the oldest goes when another comes. The window asks about the few turns that are in sight.
const KEPT_PER_QUESTION: usize = 12;

/// How many of the latest changes of the rows `first_changed_since` can say the place of. A reader that comes back after more of them is told that any row may have changed.
pub const EDITS_KEPT: usize = 64;

/// Where the rows stood when a reader that keeps something it made of them (a count, a list of verdicts) last looked (`Rows::mark`). With it the reader asks which rows are
/// as they were (`Rows::first_changed_since`), and keeps what it made of those, so that what it does for a chunk of an answer is the chunk and not every row of the Thread.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Mark {
    rows: u64,
    edits: u64,
}

/// What the rows remember of how they were changed: which `Rows` they are (every one that is made has a number of its own, so a mark of one is none of another), how many
/// times they were handed out to be changed, and the first row that each of the latest of those may have changed.
struct Edits {
    rows: u64,
    count: u64,
    firsts: [usize; EDITS_KEPT],
}

impl Default for Edits {
    fn default() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        Edits { rows: NEXT.fetch_add(1, Ordering::Relaxed), count: 0, firsts: [0; EDITS_KEPT] }
    }
}

impl Edits {
    fn record(&mut self, first: usize) {
        self.firsts[(self.count % EDITS_KEPT as u64) as usize] = first;
        self.count += 1;
    }
}

/// The rows of a Thread: in memory, or in a file with the number of them kept.
#[derive(Default)]
pub struct Rows {
    /// The rows, while they are in memory. Empty while they lie in the file, until the first read puts them back (`thaw`), which a reader that holds no more than a shared reference may do.
    live: OnceLock<Vec<Item>>,
    /// The file that holds them, when there is one. While the rows are in memory it is the copy that is still true, and `changed` says whether it is.
    filed: Mutex<Option<Filed>>,
    /// The rows that the file does not hold (cards, which only memory can say), in order, as they were when the rows were filed: while the rows are filed they are the ones that
    /// can be asked after (`asked`), and a read that brings the rows back copies them in among the others.
    kept: Vec<Item>,
    /// Whether the rows were read or changed since the last look.
    touched: AtomicBool,
    /// Whether the rows were changed since the file was written: then it is not true any more, and the next time they are filed it is written again.
    changed: AtomicBool,
    /// What readers asked of the rows with `memo`, under the name of the question, and what it said: let go of at the first change of the rows.
    memos: Mutex<Memos>,
    /// What readers asked of the rows with `memo_for`, about each thing a question can be asked of: let go of at the first change of the rows, like `memos`.
    keyed: Mutex<KeyedMemos>,
    /// How many looks in a row have found the rows untouched.
    quiet: u32,
    /// Looks to let go by before a write that failed is tried again.
    wait: u32,
    /// How many times a write soon after a filing has doubled the quiet that the next filing waits for (`MOST_BACKED_OFF` at most).
    backed_off: u32,
    /// How many looks the rows have lain in the file since they went there.
    filed_for: u32,
    /// The list that a write is handed where `live` could not be set, which the code before it rules out: it stands there so that no call of the code can panic, and it is never filled.
    spare: Vec<Item>,
    /// How the rows were changed, for the readers that keep what they made of them (`mark`, `first_changed_since`).
    edits: Edits,
    /// The names of the rows (`id_of`), one for each, in their order. None until a reader first asks for a name, so that a Thread that nobody picks a message of keeps none; from then on the calls that
    /// put a row in, take one out or move one keep it true (`names`), and it stays in memory while the rows lie in their file, for the numbers of the rows do not change there.
    ids: Mutex<Option<Vec<RowId>>>,
}

/// What is known of the file that holds, or held, the rows.
struct Filed {
    path: PathBuf,
    /// How many rows there are in all: the lines of the file and the rows kept in memory together.
    len: usize,
    /// The numbers of the rows that the file does not hold, in order.
    kept_at: Vec<usize>,
    /// What the looks at the rows ask (`Facts`), as it was when they were written.
    facts: Facts,
    /// What the agent last said in words, as it was when they were written.
    last_said: Option<String>,
}

impl Rows {
    /// The rows that a Thread begins with.
    pub fn new(rows: Vec<Item>) -> Rows {
        let this = Rows::default();
        let _ = this.live.set(rows);
        this
    }

    /// How many rows there are. It does not read them, so a Thread that is filed stays filed for it and it does not count as a read.
    pub fn len(&self) -> usize {
        match self.live.get() {
            Some(rows) => rows.len(),
            None => self.file().as_ref().map_or(0, |filed| filed.len),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Where the rows stand now, for a reader to keep with what it makes of them. It reads nothing, so it is no read of rows that lie in the file.
    pub fn mark(&self) -> Mark {
        Mark { rows: self.edits.rows, edits: self.edits.count }
    }

    /// The first row that may not be what it was when `since` was marked: every row before it is, and so is what a reader made of those. Where nothing was changed it is
    /// `usize::MAX`, and where the rows are not the ones that were marked (another Thread's, a Thread that began again) or more was done to them than is remembered (`EDITS_KEPT`)
    /// it is 0. A row that was added is a change of the place it was put at, so a reader that looked at `len` rows and is told `len` or more has the rows it saw. The rows are handed
    /// out to be changed by the few calls that say where they change (`push`, `insert`, `last_mut`, `get_mut`, `remove`, `truncate`, `swap`, `pop` and an index); any other way
    /// of changing them (the whole list, `retain`, an iterator) says 0, so that a reader never keeps what a change that nobody placed may have broken.
    pub fn first_changed_since(&self, since: Mark) -> usize {
        let edits = &self.edits;
        if since.rows != edits.rows || since.edits > edits.count || edits.count - since.edits > EDITS_KEPT as u64 {
            return 0;
        }
        (since.edits..edits.count).map(|at| edits.firsts[(at % EDITS_KEPT as u64) as usize]).min().unwrap_or(usize::MAX)
    }

    /// The rows, handed out to be changed from row `first` on: nothing before it is touched. What the rows said while they were unchanged is no more true (`memo`, `memo_for`).
    fn edit(&mut self, first: usize) -> &mut Vec<Item> {
        if self.live.get().is_none() {
            // A write to rows that were filed: the file is not true any more, and a Thread that is written to again soon is made to wait longer for the next filing.
            self.backed_off = if self.filed_for >= FORGIVEN_AFTER { 0 } else { (self.backed_off + 1).min(MOST_BACKED_OFF) };
            self.filed_for = 0;
            let rows = self.thaw();
            let _ = self.live.set(rows);
            self.kept = Vec::new();
        }
        self.touched.store(true, Ordering::Relaxed);
        self.changed.store(true, Ordering::Relaxed);
        self.edits.record(first);
        self.memos.get_mut().unwrap_or_else(|poisoned| poisoned.into_inner()).clear();
        self.keyed.get_mut().unwrap_or_else(|poisoned| poisoned.into_inner()).clear();
        match self.live.get_mut() {
            Some(rows) => rows,
            None => &mut self.spare,
        }
    }

    /// The names of the rows, locked.
    fn names(&self) -> MutexGuard<'_, Option<Vec<RowId>>> {
        self.ids.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// Makes the names agree with the rows as they stand, before a call that says where it changes them: a name for each row, so that the place that the call names is a place in the names too.
    /// Rows that nobody asked a name of have none, and then there is nothing to keep true.
    fn settle_names(&mut self) {
        let len = self.len();
        if let Some(ids) = self.ids.get_mut().unwrap_or_else(|poisoned| poisoned.into_inner()).as_mut() {
            settled(ids, len);
        }
    }

    /// Does `change` to the names where there are any: the same change that was just made to the rows, so that each name is still with its row.
    fn rename(&mut self, change: impl FnOnce(&mut Vec<RowId>)) {
        if let Some(ids) = self.ids.get_mut().unwrap_or_else(|poisoned| poisoned.into_inner()).as_mut() {
            change(ids);
        }
    }

    /// The name of the row at `at`, which it keeps for as long as the Thread has it: the same name where rows are put in before it or taken out before it, where the row grows (the answer
    /// that is being written) and where it is put in a queue's place and back. A row that is taken out has no name any more and none is made for another row, so that what holds a name
    /// finds the row it meant or none. Rows are named at the first ask. It reads no row, so a Thread that lies in its file stays there. None where there is no row `at`.
    pub fn id_of(&self, at: usize) -> Option<RowId> {
        let len = self.len();
        if at >= len {
            return None;
        }
        let mut names = self.names();
        let ids = names.get_or_insert_with(Vec::new);
        settled(ids, len);
        ids.get(at).copied()
    }

    /// Where the row named `id` stands now, or None where it is not among the rows any more (it was taken out, the Thread was cut back to before it, the rows were replaced by another
    /// list, or the name is another Thread's). It reads no row.
    pub fn place_of(&self, id: RowId) -> Option<usize> {
        let len = self.len();
        let mut names = self.names();
        let ids = names.as_mut()?;
        settled(ids, len);
        ids.iter().position(|named| *named == id)
    }

    /// `Vec::push`: the row that comes is the first that is changed.
    pub fn push(&mut self, item: Item) {
        let at = self.len();
        self.settle_names();
        self.edit(at).push(item);
        self.rename(|ids| ids.push(RowId::fresh()));
    }

    /// `Vec::insert`: the rows before `at` are as they were.
    pub fn insert(&mut self, at: usize, item: Item) {
        self.settle_names();
        self.edit(at).insert(at, item);
        self.rename(|ids| ids.insert(at, RowId::fresh()));
    }

    /// `Vec::remove`: the rows before `at` are as they were.
    pub fn remove(&mut self, at: usize) -> Item {
        self.settle_names();
        let item = self.edit(at).remove(at);
        self.rename(|ids| {
            ids.remove(at);
        });
        item
    }

    /// `Vec::truncate`: the rows before `len` are as they were.
    pub fn truncate(&mut self, len: usize) {
        self.settle_names();
        self.edit(len).truncate(len);
        self.rename(|ids| ids.truncate(len));
    }

    /// `slice::swap`: the rows before the first of the two are as they were. The names go with the rows.
    pub fn swap(&mut self, one: usize, other: usize) {
        self.settle_names();
        self.edit(one.min(other)).swap(one, other);
        self.rename(|ids| ids.swap(one, other));
    }

    /// `Vec::pop`: the rows before the last are as they were.
    pub fn pop(&mut self) -> Option<Item> {
        let last = self.len().saturating_sub(1);
        self.settle_names();
        let item = self.edit(last).pop();
        self.rename(|ids| {
            ids.pop();
        });
        item
    }

    /// `Vec::retain`: any row may be what it was not, as for every call that does not say where it changes the rows (`first_changed_since`), but the rows that stay keep their names.
    pub fn retain(&mut self, mut keep: impl FnMut(&Item) -> bool) {
        self.settle_names();
        let mut stays = Vec::new();
        self.edit(0).retain(|item| {
            let stay = keep(item);
            stays.push(stay);
            stay
        });
        self.rename(|ids| {
            let mut stays = stays.into_iter();
            ids.retain(|_| stays.next().unwrap_or(true));
        });
    }

    /// `slice::last_mut`: only the last row is handed out.
    pub fn last_mut(&mut self) -> Option<&mut Item> {
        let last = self.len().saturating_sub(1);
        self.edit(last).last_mut()
    }

    /// `slice::get_mut` for one row: the rows before it are as they were.
    pub fn get_mut(&mut self, at: usize) -> Option<&mut Item> {
        self.edit(at).get_mut(at)
    }

    /// Whether the rows lie in the file now and not in memory.
    pub fn is_filed(&self) -> bool {
        self.live.get().is_none() && self.file().is_some()
    }

    /// How many quiet looks have been counted since the rows were last read or changed, for the words of a test that counts the looks of the window.
    #[cfg(test)]
    pub fn quiet_looks(&self) -> u32 {
        self.quiet
    }

    /// What the scripts' dump of a pane says of rows that lie in the file (` [rows filed: 12]`), and nothing of rows in memory. The text is kept here and not in the window's own files:
    /// the words tests count what those say, and this line is read by the scripts and by no person.
    #[cfg(feature = "gui")]
    pub fn dump_note(&self) -> Option<String> {
        self.is_filed().then(|| format!(" [rows filed: {}]", self.len()))
    }

    /// What the looks that the window makes at every Thread over and over ask of the rows. Filed rows are not read back for it, and it is no read of them. The rows that are in memory are
    /// walked once and the answer is kept until the first change of them, like a `Scan`: the window asks it of every Thread every second, and a long Thread is a walk over every row each time.
    #[cfg(any(feature = "gui", test))]
    pub fn facts(&self) -> Facts {
        match self.live.get() {
            Some(rows) => {
                let kept = self.said().iter().find(|(name, _)| *name == "facts").and_then(|(_, kept)| kept.downcast_ref::<Facts>().copied());
                kept.unwrap_or_else(|| {
                    let facts = facts_of(rows);
                    self.said().push(("facts", Box::new(facts)));
                    facts
                })
            }
            None => self.file().as_ref().map_or_else(Facts::default, |filed| filed.facts),
        }
    }

    /// Whether the person has written in the Thread, a message that waits for its turn too. Filed rows are not read back for it, and it is no read of them.
    pub fn has_user(&self) -> bool {
        self.quick(|rows| rows.iter().any(|item| matches!(item, Item::User { .. })), |filed| filed.facts.has_user)
    }

    /// Whether the person has written in the Thread a message that has had its turn. Filed rows are not read back for it, and it is no read of them.
    pub fn has_talked(&self) -> bool {
        self.quick(|rows| rows.iter().any(|item| matches!(item, Item::User { queued: false, .. })), |filed| filed.facts.has_talked)
    }

    /// What the agent last said in words that are not blank. Filed rows are not read back for it, and it is no read of them.
    pub fn last_said(&self) -> Option<String> {
        self.quick(last_said_of, |filed| filed.last_said.clone())
    }

    /// What `ask` says of the rows, kept under `key` and said again, with nothing read, for as long as nothing changes the rows. The window's saves of its state ask every Thread the same
    /// few things each time: a Thread that lies in its file answers from what it said before it went there, and is read back only for a question that was not asked of it before, once.
    pub fn memo<T: Clone + Send + Sync + 'static>(&self, key: &'static str, ask: impl FnOnce(&[Item]) -> T) -> T {
        let said = self.said().iter().find(|(name, _)| *name == key).and_then(|(_, said)| said.downcast_ref::<T>().cloned());
        if let Some(said) = said {
            return said;
        }
        let said = ask(self.deref().as_slice());
        self.said().push((key, Box::new(said.clone())));
        said
    }

    fn said(&self) -> MutexGuard<'_, Memos> {
        self.memos.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// The `Scan` of `rows`, which are the rows that are in memory: kept like an answer of `memo` and let go of at the first change of the rows, and no read of them (the rows are
    /// handed in, so a Thread that lies in its file is not asked about here).
    fn scan(&self, rows: &[Item]) -> Scan {
        let kept = self.said().iter().find(|(name, _)| *name == SCAN).and_then(|(_, kept)| kept.downcast_ref::<Scan>().copied());
        kept.unwrap_or_else(|| {
            let scan = scan_of(rows);
            self.said().push((SCAN, Box::new(scan)));
            scan
        })
    }

    /// How many messages of the person wait for their turn. A Thread that lies in its file is read back for it, as a walk over the rows is.
    pub fn queued_users(&self) -> usize {
        self.scan(self.deref().as_slice()).queued
    }

    /// How many messages of the person have had their turn. A Thread that lies in its file is read back for it, as a walk over the rows is.
    pub fn sent_users(&self) -> usize {
        self.scan(self.deref().as_slice()).sent
    }

    /// How many messages of the person come before the last end of a turn (the first that many have a turn that is over). It says nothing of what the messages say. A Thread that lies in its
    /// file is read back for it, as a walk over the rows is.
    pub fn ended_users(&self) -> usize {
        self.scan(self.deref().as_slice()).ended
    }

    /// What `ask` says of the rows about `about` (the turn that a footer ends, for one), kept under `key` and handed on again, with nothing read and nothing copied, for as long as nothing changes
    /// the rows: a question that is asked in every frame for each row in sight (what a long turn changed is a walk over all of the turn) is walked once. `memo` is for a question with one answer;
    /// this is for one that has an answer for each thing it is asked about, and keeps the last `KEPT_PER_QUESTION` of them.
    pub fn memo_for<W: PartialEq + Send + Sync + 'static, T: Send + Sync + 'static>(&self, key: &'static str, about: W, ask: impl FnOnce(&[Item]) -> T) -> Arc<T> {
        let said = self
            .answers()
            .iter()
            .find(|(name, what, _)| *name == key && what.downcast_ref::<W>() == Some(&about))
            .and_then(|(_, _, said)| Arc::clone(said).downcast::<T>().ok());
        if let Some(said) = said {
            return said;
        }
        let said = Arc::new(ask(self.deref().as_slice()));
        let mut kept = self.answers();
        if kept.iter().filter(|(name, _, _)| *name == key).count() >= KEPT_PER_QUESTION
            && let Some(oldest) = kept.iter().position(|(name, _, _)| *name == key)
        {
            kept.remove(oldest);
        }
        kept.push((key, Box::new(about), said.clone()));
        said
    }

    fn answers(&self) -> MutexGuard<'_, KeyedMemos> {
        self.keyed.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// Answers from the rows when they are in memory and from what the file's record holds when they are not, without reading either as a reader of the rows does.
    fn quick<T>(&self, of_rows: impl FnOnce(&[Item]) -> T, of_file: impl FnOnce(&Filed) -> T) -> T {
        match self.live.get() {
            Some(rows) => of_rows(rows),
            None => match self.file().as_ref() {
                Some(filed) => of_file(filed),
                None => of_rows(&[]),
            },
        }
    }

    /// The question that waits for an answer, if there is one: the last card of that kind that has none. Filed rows answer from the cards that stay in memory, and are not read back for it.
    pub fn asked(&self) -> Option<&Ask> {
        // The rows in memory say where it is once for as long as nothing changes them: it is asked in every frame by every bar and every card, and each ask was a walk over a long Thread.
        let (rows, at): (&[Item], Option<usize>) = match self.live.get() {
            Some(rows) => (rows, self.scan(rows).asked_at),
            None => (&self.kept, self.kept.iter().rposition(|item| matches!(item, Item::Ask(ask) if ask.answer.is_none()))),
        };
        match rows.get(at?) {
            Some(Item::Ask(ask)) => Some(&**ask),
            _ => None,
        }
    }

    /// The look that the window makes at the rows of a Thread that is out of sight (once a second): counts it as quiet when nothing has touched the rows since the last, and files the
    /// rows when enough quiet looks have come, or at once where `eager` says the system is short of memory. `may_write` is false for a look that must not spend the time of a write (the
    /// window gives one write to each look, so that a dozen Threads that went quiet together are not written in one frame): the rows then stay where they are and the next look
    /// finds them due still. Whether rows went to the file now.
    pub fn look(&mut self, eager: bool, may_write: bool) -> bool {
        self.look_asking(eager, may_write, |_| {})
    }

    /// `look`, which hands the rows to `before_filing` once the look has found them due and before it writes them, while they are still in memory: what the window's saves ask of every Thread
    /// (`SEAM`, `LAST_KEPT`, through `memo`) is then answered and kept with the file, and nothing reads the rows back for it afterwards. Not called for a look that files nothing.
    pub fn look_asking(&mut self, eager: bool, may_write: bool, before_filing: impl FnOnce(&Rows)) -> bool {
        if self.touched.swap(false, Ordering::Relaxed) {
            self.quiet = 0;
        } else {
            self.quiet = self.quiet.saturating_add(1);
        }
        if self.wait > 0 {
            self.wait -= 1;
            return false;
        }
        let Some(rows) = self.live.get() else {
            self.filed_for = self.filed_for.saturating_add(1);
            return false;
        };
        if rows.len() < MIN_ROWS || (!eager && self.quiet < QUIET_LOOKS << self.backed_off) || !may_write {
            return false;
        }
        before_filing(self);
        sweep_dead_folders(&root_folder());
        match self.file_away(&home_folder()) {
            Ok(()) => true,
            Err(error) => {
                self.wait = RETRY_LOOKS;
                crate::window_log::note(&format!("The rows of a Thread could not be filed: {}", crate::io_words::why(&error)));
                false
            }
        }
    }

    /// Writes the rows to a file in `folder` and lets go of them, unless they are filed already. The rows stay as they were if the file cannot be written.
    pub fn file_away(&mut self, folder: &Path) -> std::io::Result<()> {
        if self.live.get().is_none() {
            return Ok(());
        }
        // The file that is there is still true when nothing changed the rows since it was read back: it is used again and nothing is written.
        let reusable = !self.changed.load(Ordering::Relaxed);
        let known = self.file().take();
        let (path, kept_at, facts, last_said) = match known {
            Some(filed) if reusable && filed.path.starts_with(folder) && filed.path.is_file() => (filed.path, filed.kept_at, filed.facts, filed.last_said),
            other => {
                if let Some(old) = other {
                    let _ = std::fs::remove_file(&old.path);
                }
                let rows = self.live.get().map(Vec::as_slice).unwrap_or_default();
                let path = folder.join(format!("{}.rows", NEXT_FILE.fetch_add(1, Ordering::Relaxed)));
                let mut kept_at = Vec::new();
                atomic_file::write_quick_in_parts(&path, atomic_file::PRIVATE, |file| {
                    kept_at = written_to(file, rows)?;
                    Ok(())
                })?;
                (path, kept_at, facts_of(rows), last_said_of(rows))
            }
        };
        let mut rows = self.live.take().unwrap_or_default();
        let len = rows.len();
        let mut kept = Vec::with_capacity(kept_at.len());
        for &at in &kept_at {
            if let Some(row) = rows.get_mut(at) {
                kept.push(std::mem::replace(row, Item::Said(String::new())));
            }
        }
        let_go_of(rows);
        self.changed.store(false, Ordering::Relaxed);
        self.kept = kept;
        *self.file() = Some(Filed { path, len, kept_at, facts, last_said });
        Ok(())
    }

    fn file(&self) -> MutexGuard<'_, Option<Filed>> {
        self.filed.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// Reads the rows back from the file, with the kept rows between them. A row that the file cannot give is a quiet note, so that every row keeps its number.
    fn thaw(&self) -> Vec<Item> {
        let mut guard = self.file();
        let Some(filed) = guard.as_mut() else { return Vec::new() };
        let bytes = std::fs::read(&filed.path);
        let wanted = filed.len.saturating_sub(filed.kept_at.len());
        let mut lines = bytes.as_ref().ok().map(|bytes| lines_read(bytes, threads_for(wanted)).into_iter());
        let mut kept = self.kept.iter();
        let mut next_kept = filed.kept_at.iter().copied().peekable();
        let mut rows = Vec::with_capacity(filed.len);
        let mut lost = 0_usize;
        for at in 0..filed.len {
            if next_kept.peek() == Some(&at) {
                next_kept.next();
                rows.push(kept.next().cloned().unwrap_or_else(unreadable));
                continue;
            }
            let read = lines.as_mut().and_then(Iterator::next).flatten();
            rows.push(read.unwrap_or_else(|| {
                lost += 1;
                unreadable()
            }));
        }
        if lost > 0 {
            // The window's log names no file: the folder that a Thread is filed in has the name of whoever logs in in its path.
            crate::window_log::note(&format!("{lost} rows of a Thread could not be read back"));
        }
        // The file stays, true as it was written, for the next time these rows are filed without a change (`file_away`); the kept rows are copied in among the others.
        self.changed.store(lost > 0, Ordering::Relaxed);
        rows
    }
}

impl From<Vec<Item>> for Rows {
    fn from(rows: Vec<Item>) -> Rows {
        Rows::new(rows)
    }
}

impl FromIterator<Item> for Rows {
    fn from_iter<I: IntoIterator<Item = Item>>(rows: I) -> Rows {
        Rows::new(rows.into_iter().collect())
    }
}

impl Deref for Rows {
    type Target = Vec<Item>;

    fn deref(&self) -> &Vec<Item> {
        self.touched.store(true, Ordering::Relaxed);
        self.live.get_or_init(|| self.thaw())
    }
}

impl DerefMut for Rows {
    /// Any way of changing the rows that does not say where it changes them: every row may be what it was not.
    fn deref_mut(&mut self) -> &mut Vec<Item> {
        self.edit(0)
    }
}

impl<I: std::slice::SliceIndex<[Item]>> std::ops::Index<I> for Rows {
    type Output = I::Output;

    fn index(&self, index: I) -> &I::Output {
        &self.deref()[index]
    }
}

/// A way of naming rows by their places that says which is the first of them: what `Rows::index_mut` needs to tell where a change begins.
pub trait Places: std::slice::SliceIndex<[Item]> {
    fn first(&self) -> usize;
}

impl Places for usize {
    fn first(&self) -> usize {
        *self
    }
}

impl Places for std::ops::Range<usize> {
    fn first(&self) -> usize {
        self.start
    }
}

impl Places for std::ops::RangeFrom<usize> {
    fn first(&self) -> usize {
        self.start
    }
}

impl Places for std::ops::RangeInclusive<usize> {
    fn first(&self) -> usize {
        *self.start()
    }
}

impl Places for std::ops::RangeTo<usize> {
    fn first(&self) -> usize {
        0
    }
}

impl Places for std::ops::RangeToInclusive<usize> {
    fn first(&self) -> usize {
        0
    }
}

impl Places for std::ops::RangeFull {
    fn first(&self) -> usize {
        0
    }
}

impl<I: Places> std::ops::IndexMut<I> for Rows {
    /// Rows are handed out to be changed from the place that is named: the rows before it are as they were.
    fn index_mut(&mut self, index: I) -> &mut I::Output {
        let first = index.first();
        &mut self.edit(first)[index]
    }
}

impl<'a> IntoIterator for &'a Rows {
    type Item = &'a Item;
    type IntoIter = std::slice::Iter<'a, Item>;

    fn into_iter(self) -> Self::IntoIter {
        self.deref().iter()
    }
}

impl<'a> IntoIterator for &'a mut Rows {
    type Item = &'a mut Item;
    type IntoIter = std::slice::IterMut<'a, Item>;

    fn into_iter(self) -> Self::IntoIter {
        self.deref_mut().iter_mut()
    }
}

impl std::fmt::Debug for Rows {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if self.is_filed() {
            write!(formatter, "Rows({} filed)", self.len())
        } else {
            formatter.debug_list().entries(self.live.get().into_iter().flatten()).finish()
        }
    }
}

impl PartialEq<Vec<Item>> for Rows {
    fn eq(&self, other: &Vec<Item>) -> bool {
        **self == *other
    }
}

impl Drop for Rows {
    fn drop(&mut self) {
        if let Some(filed) = self.filed.get_mut().unwrap_or_else(|poisoned| poisoned.into_inner()).take() {
            let _ = std::fs::remove_file(filed.path);
        }
    }
}

/// The number that the next file takes, so that two Threads of a window never share one.
static NEXT_FILE: AtomicU64 = AtomicU64::new(1);

/// The folder of this window's files: one folder for each process, under the data folder.
pub fn home_folder() -> PathBuf {
    root_folder().join(std::process::id().to_string())
}

/// Takes this window's folder away: what lies in it is the window's own, and no more than the window's life.
#[cfg(feature = "gui")]
pub fn remove_home_folder() {
    let _ = std::fs::remove_dir_all(home_folder());
}

fn root_folder() -> PathBuf {
    crate::config::data_dir().join("thread-rows")
}

/// Takes away the folders of windows that have ended: no row outlives its window, so no file does. Looked for once for each process, at its first write.
fn sweep_dead_folders(root: &Path) {
    static SWEPT: OnceLock<()> = OnceLock::new();
    SWEPT.get_or_init(|| {
        let Ok(entries) = std::fs::read_dir(root) else { return };
        for entry in entries.flatten() {
            let name = entry.file_name();
            let Some(process) = name.to_str().and_then(|name| name.parse::<u32>().ok()) else { continue };
            if process != std::process::id() && !atomic_file::is_running(process) {
                let _ = std::fs::remove_dir_all(entry.path());
            }
        }
    });
}

fn unreadable() -> Item {
    Item::Note { text: tr!(UNREADABLE).to_string(), bad: true }
}

/// How many rows are worth a thread of their own when they are written to a file or read back from it. A long Thread is cut into stretches of about this many, a stretch to each thread, so
/// that the window's own thread waits for the longest stretch and not for all of them.
pub(super) const STRETCH: usize = 2_000;

/// The most threads that write or read the rows of one Thread at once.
const MOST_THREADS: usize = 8;

/// How many threads write or read `rows` rows: the window's own, alone, until there are two stretches of them.
pub(super) fn threads_for(rows: usize) -> usize {
    (rows / STRETCH).clamp(1, MOST_THREADS)
}

/// The lines that say `rows` as a file says them, and the numbers of the rows that no line can say. `first` is the number of the first of `rows` in its Thread.
pub(super) fn lines_of(rows: &[Item], first: usize) -> std::io::Result<(Vec<u8>, Vec<usize>)> {
    let mut text: Vec<u8> = Vec::with_capacity(rows.len().saturating_mul(512));
    let mut kept_at = Vec::new();
    for (at, item) in rows.iter().enumerate() {
        match line_of(item) {
            Some(line) => {
                serde_json::to_writer(&mut text, &line)?;
                text.push(b'\n');
            }
            None => kept_at.push(first + at),
        }
    }
    Ok((text, kept_at))
}

/// The lines of a whole Thread's rows put into `file` one after another as the rows are, and the numbers of the rows that no line can say. A long Thread's lines are made a wave of stretches at a
/// time, a stretch to each thread, and a wave is put into the file and let go of before the next is made: what is held is a wave of the lines (a few megabytes) and not all of them twice, as
/// the stretches and as the one text that they were joined into, which at 6,400 turns was eighty megabytes asked for in one piece.
pub(super) fn written_to(file: &mut dyn std::io::Write, rows: &[Item]) -> std::io::Result<Vec<usize>> {
    let wave = STRETCH * threads_for(rows.len());
    let mut kept_at = Vec::new();
    for (number, rows) in rows.chunks(wave).enumerate() {
        for (text, kept) in stretches_of(rows, number * wave)? {
            file.write_all(&text)?;
            kept_at.extend(kept);
        }
    }
    Ok(kept_at)
}

/// The lines of each stretch of `rows`, in order, made by threads at the same time: the window's own thread makes them where there is one stretch alone. `first` is the number of the first of
/// `rows` in its Thread.
fn stretches_of(rows: &[Item], first: usize) -> std::io::Result<Vec<(Vec<u8>, Vec<usize>)>> {
    if rows.len() <= STRETCH {
        return Ok(vec![lines_of(rows, first)?]);
    }
    let stretches: Vec<std::io::Result<(Vec<u8>, Vec<usize>)>> = std::thread::scope(|scope| {
        let started: Vec<_> = rows
            .chunks(STRETCH)
            .enumerate()
            .map(|(part, stretch)| {
                let write = move || lines_of(stretch, first + part * STRETCH);
                // A thread that the system cannot give is no reason to leave a stretch unwritten: it is written here.
                std::thread::Builder::new().name("rows-write".into()).spawn_scoped(scope, write).map_err(|_| write)
            })
            .collect();
        started
            .into_iter()
            .map(|started| match started {
                Ok(thread) => thread.join().unwrap_or_else(|_| Err(std::io::Error::other("a thread that wrote rows ended early"))),
                Err(write) => write(),
            })
            .collect()
    });
    stretches.into_iter().collect()
}

/// What each line of `bytes` says, in order: none for a line that cannot be read, and one more none for what follows the last newline. A long file is cut at newlines into `parts` stretches
/// that threads read at the same time.
pub(super) fn lines_read(bytes: &[u8], parts: usize) -> Vec<Option<Item>> {
    if parts <= 1 {
        return stretch_read(bytes);
    }
    // Every cut falls just after a newline, and a stretch that is cut off ends there: the newline is the end of its last line and not a line of its own. The last stretch is read to the very
    // end, as a whole file is, so that the lines come out as they do when the file is read in one piece. A line longer than a stretch swallows the cuts that fall inside it.
    let mut cuts = vec![0_usize];
    for part in 1..parts {
        let from = (bytes.len() / parts * part).max(cuts[cuts.len() - 1]);
        let Some(at) = bytes[from..].iter().position(|byte| *byte == b'\n') else { break };
        if from + at + 1 > cuts[cuts.len() - 1] {
            cuts.push(from + at + 1);
        }
    }
    cuts.push(bytes.len());
    let last = cuts.len() - 2;
    let stretches: Vec<&[u8]> = cuts
        .windows(2)
        .enumerate()
        .map(|(part, ends)| {
            let stretch = &bytes[ends[0]..ends[1]];
            if part == last { stretch } else { &stretch[..stretch.len() - 1] }
        })
        .collect();
    std::thread::scope(|scope| {
        let started: Vec<_> = stretches
            .iter()
            .map(|&stretch| {
                let read = move || stretch_read(stretch);
                // A thread that the system cannot give is no reason to leave a stretch unread: it is read here.
                std::thread::Builder::new().name("rows-read".into()).spawn_scoped(scope, read).map_err(|_| read)
            })
            .collect();
        started
            .into_iter()
            .zip(&stretches)
            .flat_map(|(started, stretch)| match started {
                Ok(thread) => thread.join().unwrap_or_else(|_| vec![None; stretch.iter().filter(|byte| **byte == b'\n').count() + 1]),
                Err(read) => read(),
            })
            .collect()
    })
}

/// What each line of one stretch of a file says, in order.
fn stretch_read(stretch: &[u8]) -> Vec<Option<Item>> {
    stretch.split(|byte| *byte == b'\n').map(|line| serde_json::from_slice::<Line<'_>>(line).ok().map(Line::into_item)).collect()
}

/// Lets go of the rows of a Thread that went to its file. A long Thread's rows are very many small texts, and freeing them one by one takes as long as writing them did, so a thread of its own
/// frees them where there are many. Where none can be had, the closure that holds the rows is dropped on the spot and they are freed here, as they always were.
fn let_go_of(rows: Vec<Item>) {
    if rows.len() >= STRETCH * 2 {
        let _ = std::thread::Builder::new().name("rows-let-go".into()).spawn(move || drop(rows));
    }
}

/// One row as a line of a file. It borrows the row's words, so that filing a long Thread does not hold a second copy of it for as long as the writing takes.
#[derive(Serialize, Deserialize)]
#[serde(tag = "r", rename_all = "snake_case")]
enum Line<'a> {
    User {
        text: Cow<'a, str>,
        #[serde(default)]
        queued: bool,
        #[serde(default, skip_serializing_if = "slice_is_empty")]
        files: Cow<'a, [String]>,
    },
    Said {
        text: Cow<'a, str>,
    },
    Thought {
        text: Cow<'a, str>,
    },
    Tool(Called<'a>),
    Footer {
        how: How,
        words: Cow<'a, str>,
        secs: u64,
    },
    Note {
        text: Cow<'a, str>,
        #[serde(default)]
        bad: bool,
    },
}

/// A call of a tool as a line of a file.
#[derive(Serialize, Deserialize)]
struct Called<'a> {
    id: Cow<'a, str>,
    title: Cow<'a, str>,
    kind: Cow<'a, str>,
    state: Phase,
    #[serde(default, skip_serializing_if = "details_are_empty")]
    details: Cow<'a, [Detail]>,
    #[serde(default, skip_serializing_if = "details_are_empty")]
    whole: Cow<'a, [Detail]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    parent: Option<Cow<'a, str>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    agent: Option<Cow<'a, str>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    args: Option<Cow<'a, str>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    purpose: Option<Cow<'a, str>>,
}

#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Phase {
    Running,
    Done,
    Failed,
    Stopped,
}

/// Serde hands `skip_serializing_if` a reference to the field's own type, a `Cow`, so the parameter cannot be a slice.
#[allow(clippy::ptr_arg)]
fn slice_is_empty(words: &Cow<'_, [String]>) -> bool {
    words.is_empty()
}

/// The same for the details of a row: serde's signature, not a choice.
#[allow(clippy::ptr_arg)]
fn details_are_empty(details: &Cow<'_, [Detail]>) -> bool {
    details.is_empty()
}

/// The line that says a row, or none for a row that only memory can hold.
fn line_of(item: &Item) -> Option<Line<'_>> {
    Some(match item {
        Item::User { text, queued, files } => Line::User { text: Cow::Borrowed(text), queued: *queued, files: Cow::Borrowed(files) },
        Item::Said(text) => Line::Said { text: Cow::Borrowed(text) },
        Item::Thought(text) => Line::Thought { text: Cow::Borrowed(text) },
        Item::Tool(tool) => Line::Tool(Called {
            id: Cow::Borrowed(&tool.id),
            title: Cow::Borrowed(&tool.title),
            kind: Cow::Borrowed(&tool.kind),
            state: match tool.state {
                ToolState::Running => Phase::Running,
                ToolState::Done => Phase::Done,
                ToolState::Failed => Phase::Failed,
                ToolState::Stopped => Phase::Stopped,
            },
            details: Cow::Borrowed(&tool.details),
            whole: Cow::Borrowed(&tool.whole),
            parent: tool.parent.as_deref().map(Cow::Borrowed),
            agent: tool.agent.as_deref().map(Cow::Borrowed),
            args: tool.args.as_deref().map(Cow::Borrowed),
            purpose: tool.purpose.as_deref().map(Cow::Borrowed),
        }),
        Item::Footer { how, words, secs } => Line::Footer { how: *how, words: Cow::Borrowed(words), secs: *secs },
        Item::Note { text, bad } => Line::Note { text: Cow::Borrowed(text), bad: *bad },
        _ => return None,
    })
}

impl Line<'_> {
    fn into_item(self) -> Item {
        match self {
            Line::User { text, queued, files } => Item::User { text: text.into_owned(), queued, files: files.into_owned() },
            Line::Said { text } => Item::Said(text.into_owned()),
            Line::Thought { text } => Item::Thought(text.into_owned()),
            Line::Tool(called) => Item::Tool(Tool {
                id: called.id.into_owned(),
                title: called.title.into_owned(),
                kind: called.kind.into_owned(),
                state: match called.state {
                    Phase::Running => ToolState::Running,
                    Phase::Done => ToolState::Done,
                    Phase::Failed => ToolState::Failed,
                    Phase::Stopped => ToolState::Stopped,
                },
                details: called.details.into_owned(),
                whole: called.whole.into_owned(),
                parent: called.parent.map(Cow::into_owned),
                agent: called.agent.map(Cow::into_owned),
                args: called.args.map(Cow::into_owned),
                purpose: called.purpose.map(Cow::into_owned),
            }),
            Line::Footer { how, words, secs } => Item::Footer { how, words: words.into_owned(), secs },
            Line::Note { text, bad } => Item::Note { text: text.into_owned(), bad },
        }
    }
}
