//! A Thread that the person put out of the lists for a while: until a time they chose, or until something needs them (a question, a
//! permission request, an error), whichever comes first. Cursio keeps it in `session-snoozes.json` next to its other state (private to
//! the user, bounded). It is never written in a folder of an agent and never in the saved state of a tab, and an agent is never told it:
//! nothing in the code that talks to an agent reads this file or this module (`tests::no_code_that_talks_to_an_agent_reads_the_snoozes`).
//!
//! A snooze only hides the row of the session from the lists. It does not touch the session, its pane, its draft, where the Thread was
//! scrolled to or the files of its folder, and it never stops or starts an agent: a Thread that is open stays open and goes on working.
//! Archive, hidden and pin marks (`session_marks`) are another file and are never read or written here.
//!
//! WHO a snooze belongs to is the Computer, the account, the folder of the project and the session as its agent wrote it (`Whose`), and
//! never a name: two projects that are called alike, two Threads with one title, two accounts with one name and the same id on two
//! Computers each have a snooze of their own. A session on a Computer is kept in the file of THIS window, under the name of the Computer.
//!
//! WHEN is a moment (milliseconds since 1970), chosen on the clock of the person and kept as the instant it is, so that a change of the
//! zone moves what it says (`when::when_words` says it on the clock the person has now) and not the instant. Whether a session is asleep is
//! a question that the clock answers whenever it is asked (`Snoozes::stand`): nothing has to be running for a row to come back at its
//! time, so a Mac that slept through it, a window that was closed over it and a clock that was set forward all show the row on the first look.
//! What the clock cannot say is looked at as well: a clock that stands before the moment the snooze was made was set back, and the row comes
//! back at once, for a row that is hidden for longer than was asked is worse than one that is shown early. No snooze is for longer than
//! a year (`FURTHEST_MS`).
//!
//! WAKING happens once. A snooze that ends (its time, a question, a permission request, an error) is marked woke, with when and why, and
//! stays so, as a row that is back and was not looked at, until the session is opened or the person acts on it; a second event for it, or an event
//! that was already there when the snooze was made ("ask me later"), wakes nothing (`wake_early`). Routine output of the agent never does.
//!
//! Two windows may write the file. A change is made on what the file says now and not on what the window read a while ago (`edit`: read,
//! change, write whole or not at all, and nothing is written when nothing changed). A file that is there and cannot be read is copied beside
//! itself before a write takes its place (`atomic_file::set_aside`), and when it cannot be copied the change is not written.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

mod when;

pub use when::{Choice, presets, when_words};

/// The name of the file in Cursio's state folder.
pub const FILE: &str = "session-snoozes.json";
/// The most snoozes that are kept: when there are more, the ones that were made longest ago go.
const MOST: usize = 2000;
/// The most of the file that is read: a bigger file is not one of Cursio's.
const MOST_BYTES: u64 = 4 << 20;
/// How many copies of files that were not read the folder may hold (see `keep_before_writing`).
const COPIES: usize = 9;
/// How far ahead a snooze may be made, and the longest one lasts: a year and a day.
pub const FURTHEST_MS: i64 = 366 * 24 * 3_600_000;
/// How long a row that came back keeps its mark when nobody looks at it: a month.
const WOKE_KEPT_MS: i64 = 30 * 24 * 3_600_000;
/// How far the clock may stand before the moment a snooze was made, before it is taken for a clock that was set back: the small steps that a clock keeping to the network makes are not.
const SKEW_MS: i64 = 2 * 60_000;

/// Where the file is.
pub fn path() -> PathBuf {
    crate::config::data_dir().join(FILE)
}

/// Now, in milliseconds since 1970, on the clock that the lists are drawn by (`sessions::wall_now`): the system's, or the frozen one of a picture. In an offscreen build or a test it is moved on by
/// what the virtual clock was moved by (`tick` of a script, `advance_clock`), so that a night can pass in a script and in a test.
pub fn now_ms() -> i64 {
    let now = crate::sessions::wall_now();
    #[cfg(any(feature = "offscreen", test))]
    let now = now + std::time::Duration::from_millis(crate::widgets::clock_ms());
    now.duration_since(std::time::UNIX_EPOCH).map_or(0, |since| i64::try_from(since.as_millis()).unwrap_or(i64::MAX))
}

/// Who a snooze belongs to (see the top of the file). `computer` is the name of the Computer that the session is on, none for this one;
/// `account` the account that the agent works on for the folder, none for the agent's own; `project` the folder the session ran in;
/// `session` what the marks keep it under (`session_marks::key_of`: the agent and the id the agent wrote).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Whose<'a> {
    pub computer: Option<&'a str>,
    pub account: Option<&'a str>,
    pub project: &'a Path,
    pub session: &'a str,
}

/// One part of what a snooze is kept under: trimmed, and with the character that tells the parts apart (which no name holds) made a blank, so that a part can never move the line between two.
fn part(text: &str) -> String {
    text.trim().replace('\u{1f}', " ")
}

impl Whose<'_> {
    /// What the snooze is kept under: the four, told apart by a character that no name, folder or id holds. A window that has to say which of its rows a snooze is of asks with the same four
    /// as the row does (`Snoozes::stand`), so that the same id in two folders is two rows and two snoozes there too.
    pub(crate) fn stored(&self) -> String {
        let project = self.project.to_string_lossy();
        format!(
            "{}\u{1f}{}\u{1f}{}\u{1f}{}",
            part(self.computer.unwrap_or_default()),
            part(self.account.unwrap_or_default()),
            part(project.trim_end_matches(['/', '\\'])),
            part(self.session)
        )
    }
}

/// Whether what a snooze is kept under is of this Computer and of this session, whatever its account and folder: what a pane tells (it knows the session it has and where it
/// runs, and not which account the agent listed it under).
fn is_session(stored: &str, computer: &str, session: &str) -> bool {
    let mut parts = stored.splitn(4, '\u{1f}');
    parts.next() == Some(computer) && parts.nth(2) == Some(session)
}

/// Why a snooze ended before its time, or at it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Why {
    /// Its time came.
    Time,
    /// The agent stopped for the person: a question, or a permission to give (an agent says both as one state).
    Asked,
    /// The agent stopped on an error.
    Failed,
    /// The clock stood before the moment the snooze was made: it was set back.
    Clock,
    /// A reason that a later Cursio gave and this one does not know.
    #[serde(other)]
    Other,
}

impl Why {
    /// Whether it is the agent that needs the person: the only things that end a snooze before its time.
    pub fn is_urgent(self) -> bool {
        matches!(self, Why::Asked | Why::Failed)
    }
}

/// That a snooze ended, when and why.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Woke {
    pub at: i64,
    pub why: Why,
}

/// How a session stands to its snooze at a moment.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stand {
    /// It has none: it is in the lists.
    Awake,
    /// It is out of the lists until `until` (none: until it needs the person).
    Asleep { until: Option<i64> },
    /// It is back, and nobody has looked at it yet.
    Woke(Woke),
}

/// One snooze.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Entry {
    /// When it ends; none: when the agent needs the person.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    until: Option<i64>,
    /// When it was made.
    #[serde(default)]
    set_at: i64,
    /// That it ended, once.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    woke: Option<Woke>,
    /// What a later Cursio kept here: written back as it was found.
    #[serde(flatten)]
    later: BTreeMap<String, serde_json::Value>,
}

impl Entry {
    /// The moment it ends at the latest: what was asked for, and never later than `FURTHEST_MS` after it was made (a file that was written by hand
    /// may say anything).
    fn back_by(&self) -> i64 {
        let latest = self.set_at.saturating_add(FURTHEST_MS);
        self.until.map_or(latest, |until| until.min(latest))
    }

    /// How it stands at `now`: back when it was marked so, when its time is past, or when the clock stands before the moment it was made.
    fn stand(&self, now: i64) -> Stand {
        if let Some(woke) = self.woke {
            return Stand::Woke(woke);
        }
        if now.saturating_add(SKEW_MS) < self.set_at {
            return Stand::Woke(Woke { at: now, why: Why::Clock });
        }
        let back = self.back_by();
        if now >= back { Stand::Woke(Woke { at: back, why: Why::Time }) } else { Stand::Asleep { until: self.until } }
    }
}

/// Why a snooze was not made.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refused {
    /// The time is not ahead.
    Past,
    /// The time is more than a year away.
    TooFar,
}

/// One that came back, as `wake_due` says it: what it was kept under (`stored`) and how it ended.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Woken {
    stored: String,
    pub woke: Woke,
}

impl Woken {
    /// What it was kept under, whole (`Whose::stored`): the Computer, the account, the folder and the session, so that the row it is of is told from a row of the same session in another folder.
    pub fn stored(&self) -> &str {
        &self.stored
    }
}

/// One press of Snooze, kept with the line that follows it so that the Undo of that line takes back that press and nothing else (`Snoozes::undo`): whose it was (the Computer, the account, the
/// folder and the session, so that the same id in another folder or on another account is not touched), what the session had before it (a snooze that was asleep, or a return that was not looked
/// at, comes back as it stood) and the snooze that the press made, which tells whether the press is still the one that stands.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pressed {
    stored: String,
    before: Option<Entry>,
    made: Entry,
}

/// Every snooze, by what it is kept under.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Snoozes {
    #[serde(default)]
    snoozes: BTreeMap<String, Entry>,
}

impl Snoozes {
    /// How many snoozes are kept, asleep or back.
    #[cfg(test)]
    pub fn len(&self) -> usize {
        self.snoozes.len()
    }

    pub fn is_empty(&self) -> bool {
        self.snoozes.is_empty()
    }

    /// How a session stands at `now`.
    pub fn stand(&self, whose: &Whose, now: i64) -> Stand {
        self.snoozes.get(&whose.stored()).map_or(Stand::Awake, |entry| entry.stand(now))
    }

    /// `snooze_pressed` without the press that its Undo needs: what most of the tests of the rules ask.
    #[cfg(test)]
    pub fn snooze(&mut self, whose: &Whose, until: Option<i64>, now: i64) -> Result<(), Refused> {
        self.snooze_pressed(whose, until, now).map(drop)
    }

    /// Puts the session to sleep until `until` (none: until it needs the person), and says what the Undo of the line that follows needs (`undo`): the press, with how the session stood before it.
    /// A session has ONE snooze: a second press replaces the first (and takes the mark of its having come back away), so that two presses never leave two.
    pub fn snooze_pressed(&mut self, whose: &Whose, until: Option<i64>, now: i64) -> Result<Pressed, Refused> {
        if let Some(until) = until {
            if until <= now {
                return Err(Refused::Past);
            }
            if until - now > FURTHEST_MS {
                return Err(Refused::TooFar);
            }
        }
        let stored = whose.stored();
        let made = Entry { until, set_at: now, woke: None, later: BTreeMap::new() };
        let before = self.snoozes.insert(stored.clone(), made.clone());
        self.keep_few(now);
        Ok(Pressed { stored, before, made })
    }

    /// The Undo of the line that follows a press of Snooze: the session stands as it did before that press, which is awake, asleep for the time it had, or back and not looked at, for its own
    /// Computer, account and folder and no other. A press whose snooze does not stand any more is passed over, for an Undo of a press that is over would bring back what is over: the snooze came
    /// to its time or was ended by a question, the person opened the session or let it go, or a later press replaced it. It says whether it put anything back.
    pub fn undo(&mut self, pressed: &Pressed) -> bool {
        if self.snoozes.get(&pressed.stored) != Some(&pressed.made) {
            return false;
        }
        match &pressed.before {
            Some(before) => self.snoozes.insert(pressed.stored.clone(), before.clone()),
            None => self.snoozes.remove(&pressed.stored),
        };
        true
    }

    /// Lets go of the snooze of a session, asleep or back: what Unsnooze does, and what archiving it and deleting it do. It says whether there was one.
    pub fn forget(&mut self, whose: &Whose) -> bool {
        self.snoozes.remove(&whose.stored()).is_some()
    }

    /// Lets go of every snooze of a session of a Computer, whatever account and folder it was listed under: what opening the session does (a pane has the session, and not the
    /// account its row was listed under). The same id on another Computer is another session and is left. It says how many were let go.
    pub fn forget_session(&mut self, computer: Option<&str>, session: &str) -> usize {
        let (computer, session) = (part(computer.unwrap_or_default()), part(session));
        let before = self.snoozes.len();
        self.snoozes.retain(|stored, _| !is_session(stored, &computer, &session));
        before - self.snoozes.len()
    }

    /// Whether some snooze has come to its time (or its clock was set back) and is not marked yet: the look that the timer takes first, so that a minute in which nothing came due writes nothing.
    pub fn has_due(&self, now: i64) -> bool {
        self.has_due_named(now, |_| true)
    }

    /// `has_due` for the snoozes that `named` tells, each by what it is kept under, whole (`Whose::stored`): what a window asks, so that a minute in which nothing that it can say came due writes
    /// nothing.
    pub fn has_due_named(&self, now: i64, named: impl Fn(&str) -> bool) -> bool {
        self.snoozes.iter().any(|(stored, entry)| entry.woke.is_none() && matches!(entry.stand(now), Stand::Woke(_)) && named(stored))
    }

    /// When the next snooze that is asleep ends, if any does (a snooze with no time ends at its latest, a year on).
    pub fn next_due(&self, now: i64) -> Option<i64> {
        self.snoozes.values().filter(|entry| matches!(entry.stand(now), Stand::Asleep { .. })).map(Entry::back_by).min()
    }

    /// Marks every snooze that has come to its time as woke, once, and says which. A mark that is there already is left as it is, so the second look
    /// finds nothing: a row comes back one time.
    pub fn wake_due(&mut self, now: i64) -> Vec<Woken> {
        self.wake_due_named(now, |_| true)
    }

    /// `wake_due` for the snoozes that `named` tells, each by what it is kept under, whole (`Whose::stored`). A snooze that came to its time and that nobody can name is left as it is, not marked,
    /// for a window that can: the mark is made once and is the file's, so a window that could not say which session came back (it has just opened and has read no list, or its list is another
    /// folder's) would end the one line that says it. The row is back all the same (`stand` goes by the clock), and it is marked and said by the first window that lists it. Whole, because the
    /// same id in two folders is two snoozes: a window that lists one of them cannot say the other, and must not use up its line.
    pub fn wake_due_named(&mut self, now: i64, named: impl Fn(&str) -> bool) -> Vec<Woken> {
        let mut woken = Vec::new();
        for (stored, entry) in &mut self.snoozes {
            if entry.woke.is_some() || !named(stored) {
                continue;
            }
            if let Stand::Woke(woke) = entry.stand(now) {
                entry.woke = Some(woke);
                woken.push(Woken { stored: stored.clone(), woke });
            }
        }
        self.keep_few(now);
        woken
    }

    /// The agent of a session that is asleep needs the person: ends the snooze, once. `at` is when it asked or failed, and one that was there before
    /// the snooze was made is not news (the person snoozed it to be asked later). Nothing that is not urgent, nothing for a session that is not asleep, and nothing
    /// for one that was woken already ends anything. It says whether the snooze ended. What the window asks is `wake_early_session`, which has the same rules (`wake_stored`); this
    /// is the one that names the account and the folder, and the tests ask it.
    #[cfg(test)]
    pub fn wake_early(&mut self, whose: &Whose, why: Why, at: i64, now: i64) -> bool {
        self.wake_stored(&whose.stored(), why, at, now)
    }

    /// `wake_early` for the session of a Computer that a pane has, whatever account and folder its snooze was made under (`forget_session`). It says how many snoozes ended.
    pub fn wake_early_session(&mut self, computer: Option<&str>, session: &str, why: Why, at: i64, now: i64) -> usize {
        let (computer, session) = (part(computer.unwrap_or_default()), part(session));
        let found: Vec<String> = self.snoozes.keys().filter(|stored| is_session(stored, &computer, &session)).cloned().collect();
        found.iter().filter(|stored| self.wake_stored(stored, why, at, now)).count()
    }

    fn wake_stored(&mut self, stored: &str, why: Why, at: i64, now: i64) -> bool {
        if !why.is_urgent() {
            return false;
        }
        let Some(entry) = self.snoozes.get_mut(stored) else { return false };
        if entry.woke.is_some() || !matches!(entry.stand(now), Stand::Asleep { .. }) || at <= entry.set_at {
            return false;
        }
        entry.woke = Some(Woke { at: now, why });
        true
    }

    /// Takes away what is of no use: marks of a return that nobody looked at for a month, and the oldest when there are more than `MOST`.
    fn keep_few(&mut self, now: i64) {
        self.snoozes.retain(|_, entry| entry.woke.is_none_or(|woke| now.saturating_sub(woke.at) < WOKE_KEPT_MS));
        if self.snoozes.len() > MOST {
            let mut by_age: Vec<(i64, String)> = self.snoozes.iter().map(|(key, entry)| (entry.set_at, key.clone())).collect();
            by_age.sort();
            for (_, key) in by_age.into_iter().take(self.snoozes.len() - MOST) {
                self.snoozes.remove(&key);
            }
        }
    }
}

/// What came of reading the file.
enum Found {
    /// There is no file, or nothing is in it: there is nothing to lose by writing it.
    Nothing,
    Snoozes(Snoozes),
    /// There is a file with something in it that was not read: too big, not text, not JSON.
    Unread,
}

impl Found {
    /// The snoozes it shows: none for a file that was not read.
    fn snoozes(self) -> Snoozes {
        match self {
            Found::Snoozes(snoozes) => snoozes,
            Found::Nothing | Found::Unread => Snoozes::default(),
        }
    }
}

fn read(path: &Path) -> Found {
    use std::io::Read;
    let file = match std::fs::File::open(path) {
        Ok(file) => file,
        Err(why) if why.kind() == std::io::ErrorKind::NotFound => return Found::Nothing,
        Err(_) => return Found::Unread,
    };
    let mut text = String::new();
    if file.take(MOST_BYTES + 1).read_to_string(&mut text).is_err() || text.len() as u64 > MOST_BYTES {
        return Found::Unread;
    }
    if text.trim().is_empty() {
        return Found::Nothing;
    }
    serde_json::from_str(&text).map_or(Found::Unread, Found::Snoozes)
}

/// What the file says now. A file that is missing, too big or not read is no snoozes at all: every row is in its list, which is the way a
/// mistake costs least.
pub fn load(path: &Path) -> Snoozes {
    read(path).snoozes()
}

/// Copies a file that was not read beside itself before a write takes its place (`atomic_file::set_aside`, up to `COPIES`).
fn keep_before_writing(path: &Path, unread: bool) -> std::io::Result<()> {
    if !unread {
        return Ok(());
    }
    crate::atomic_file::set_aside(path, crate::atomic_file::Aside::Each { copies: COPIES, bytes: MOST_BYTES }).map(drop)
}

/// Writes the file whole or not at all, private to the person, through a link if the file is one (`atomic_file`). It waits for the disk: a
/// snooze is made by a press and ended once, and a power cut must not leave an empty file where theirs was.
fn save(path: &Path, snoozes: &Snoozes) -> std::io::Result<()> {
    let text = serde_json::to_string_pretty(snoozes).map_err(std::io::Error::other)?;
    crate::atomic_file::write(path, text.as_bytes(), crate::atomic_file::PRIVATE)
}

/// What `edit` did: the snoozes as they are after it (none when the file could not be kept: the caller keeps the ones it has), what the change said,
/// and how the write went. A change that altered nothing writes nothing.
pub struct Edited<T> {
    pub snoozes: Option<Snoozes>,
    pub out: Option<T>,
    pub saved: std::io::Result<()>,
}

/// Makes one change on what the file says now, and writes it. A file that was not read is copied first; when it cannot be kept nothing is written.
pub fn edit<T>(path: &Path, change: impl FnOnce(&mut Snoozes) -> T) -> Edited<T> {
    // Each window reads the file whole and writes it whole: the turn is taken for the length of that, so that the one that writes second does not
    // write over what the first changed (`install::hold`).
    let _held = crate::install::hold(path);
    let found = read(path);
    let unread = matches!(found, Found::Unread);
    let before = found.snoozes();
    let mut after = before.clone();
    let out = change(&mut after);
    // Nothing that changed is nothing to write, and a file that could not be read is left where it is for a change that adds nothing to it.
    if after == before {
        return Edited { snoozes: Some(after), out: Some(out), saved: Ok(()) };
    }
    if let Err(why) = keep_before_writing(path, unread) {
        return Edited { snoozes: None, out: None, saved: Err(why) };
    }
    let saved = save(path, &after);
    Edited { snoozes: Some(after), out: Some(out), saved }
}

#[cfg(test)]
mod tests;
