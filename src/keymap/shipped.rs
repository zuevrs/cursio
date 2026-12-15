//! The default keys that the version last run shipped, and what an update changed of them (his A1404: keep what he set).
//!
//! An update that moves a default key moves a person's fingers without a word. `moved.rs` lists the moves of one release by hand and asks about each; this is the half that needs no list. At
//! every start the window reads the record that the start before left (`shipped_keys.json` beside `update.json`: the words of every command's default keys, the version and the keyboard they are
//! of) and compares it with the table it has now (`difference`). A command that lost a key it had by default, and that the person never gave keys of their own, is a change; the first window asks
//! about the changes once, in a line at the foot, and the Keyboard page keeps a quiet line about them until they are answered. `Keep previous` writes the old keys as the person's own through
//! the writer that the Keyboard page uses (`keep_previous` makes its lines: the old keys first and the keys the command has now after them, as `moved::keep` does, and a key is taken from a command
//! that has it by default and never from a command the person set); `Use new` takes today's table as the record. Neither renames a key of the config file.
//!
//! Nothing asks at the first start ever (the record is written and that is all), at an update that changed no default, or in a trial window, which keeps its data apart and so neither asks nor
//! writes. The record is a small file of Cursio's own, written whole by `atomic_file`. The line at the foot and the page are `workspace/shortcut_change.rs` and `settings_ui/keyboard_page.rs`.

use super::edit::{self, Token};
use super::moved::{self, Keyboard};
use super::remap::{self, Lines};
use super::table::{self, Row};
use crate::atomic_file;
use crate::config::KeysConfig;
use crate::update_version;
use serde::{Deserialize, Serialize};
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

/// The words of the default keys of each command, as the table spells them, by the id of the command. A command that has no default key is not in it.
pub type Defaults = BTreeMap<String, Vec<String>>;

/// What the file keeps: the defaults of the version that was last answered for, and what was told of them.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Record {
    /// The version whose defaults `keys` are.
    #[serde(default)]
    pub version: String,
    /// The keyboard whose table `keys` are (`label`): a Mac's keys and a PC's are two tables.
    #[serde(default)]
    pub keyboard: String,
    #[serde(default)]
    pub keys: Defaults,
    /// The commands whose change was put to the person as a line at the foot already: a change is asked once, however the line went away.
    #[serde(default)]
    pub told: Vec<String>,
}

/// How a file names a keyboard.
pub fn label(keyboard: Keyboard) -> &'static str {
    match keyboard {
        Keyboard::Mac => "mac",
        Keyboard::Windows => "windows",
    }
}

/// The defaults of the table on `keyboard`, read once for each: the table does not change while the window runs.
fn table_defaults(keyboard: Keyboard) -> &'static Defaults {
    static MAC: LazyLock<Defaults> = LazyLock::new(|| read_table(false));
    static WINDOWS: LazyLock<Defaults> = LazyLock::new(|| read_table(true));
    match keyboard {
        Keyboard::Mac => &MAC,
        Keyboard::Windows => &WINDOWS,
    }
}

fn read_table(pc: bool) -> Defaults {
    table::all()
        .iter()
        .filter_map(|row| {
            let words = row.default_chords_as(pc);
            (!words.is_empty()).then(|| (row.id.to_string(), words.iter().map(|word| (*word).to_string()).collect()))
        })
        .collect()
}

/// The default keys of every command that has one, on `keyboard`: what the record keeps. A command that cannot be given keys is in it too, so that the record loses no default of the table.
pub fn today(keyboard: Keyboard) -> Defaults {
    table_defaults(keyboard).clone()
}

impl Record {
    /// Where it is kept: the file of the update record's own folder, with a name of its own.
    pub fn beside(update_record: &Path) -> PathBuf {
        update_record.with_file_name("shipped_keys.json")
    }

    /// The record of today's table, with nothing told yet.
    pub fn of_today(version: &str, keyboard: Keyboard) -> Record {
        Record { version: version.trim().to_string(), keyboard: label(keyboard).to_string(), keys: today(keyboard), told: Vec::new() }
    }

    /// What `path` holds. Nothing there is nothing; what cannot be read is kept beside as `shipped_keys.json.bad` before the next save, and is nothing too: a first start.
    pub fn load(path: &Path) -> Option<Record> {
        atomic_file::keep_what_cannot_be_read::<Record>(path);
        serde_json::from_slice(&std::fs::read(path).ok()?).ok()
    }

    /// Writes it whole and waits for the disk: a small file written when a start learns something and when an answer is given, and an answer that a power cut took away would be asked again.
    pub fn save(&self, path: &Path) {
        if let Ok(bytes) = serde_json::to_vec_pretty(self) {
            let _ = atomic_file::write(path, &bytes, atomic_file::PRIVATE);
        }
    }
}

/// A new default key of a command that is also a key the person has set on another command: the key's word and the other command, so that the list says the two will share it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Shared {
    pub key: String,
    pub with: &'static str,
}

/// One command whose default keys lost a key in an update.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Change {
    /// The command, by its id in `table.rs`.
    pub id: &'static str,
    /// The keys it had, as the table spelled them.
    pub old: Vec<String>,
    /// The keys it has.
    pub new: Vec<String>,
    /// The keys that it has now and had not, that a command of the person's own has too.
    pub shared: Vec<Shared>,
}

impl Change {
    /// The row of the table, for the name of the command.
    pub fn row(&self) -> Option<&'static Row> {
        table::row_of(self.id)
    }
}

/// Whether `old` has a key that `new` has not, the keys read as the commands are compared (`cmd-shift-]` and `cmd-}` are one key).
fn loses(old: &[String], new: &[String]) -> bool {
    let kept: Vec<Token> = new.iter().filter_map(|word| Token::parse(word)).map(|token| edit::same_token(&token)).collect();
    old.iter().filter_map(|word| Token::parse(word)).any(|token| !kept.contains(&edit::same_token(&token)))
}

/// The keys that `new` has and `old` had not, that a command of the person's own has too: the commands that have a line of their own in the file, other than `row`.
fn shared_with(row: &Row, old: &[String], new: &[String], keys: &KeysConfig) -> Vec<Shared> {
    let had: Vec<Token> = old.iter().filter_map(|word| Token::parse(word)).map(|token| edit::same_token(&token)).collect();
    let mine: Vec<&'static Row> = table::all().iter().filter(|other| other.id != row.id && keys.rows.contains_key(other.id)).collect();
    let mut found = Vec::new();
    for word in new {
        let Some(token) = Token::parse(word).map(|token| edit::same_token(&token)) else { continue };
        if had.contains(&token) {
            continue;
        }
        for other in &mine {
            if edit::tokens_of(other, keys).iter().any(|held| edit::same_token(held) == token) {
                found.push(Shared { key: word.clone(), with: other.id });
            }
        }
    }
    found
}

/// What an update changed: the commands whose defaults in `then` had a key that the defaults in `now` have not, in the order of the table. A command with no line of its own in the person's
/// file is the only kind that is in it (a key the person set is theirs, whatever the table does), and a command that can be given no keys, one that `then` did not have (it is new, and has
/// nothing to keep), and one that only gained a key are not. Pure: two tables and the person's file.
pub fn difference(then: &Defaults, now: &Defaults, keys: &KeysConfig) -> Vec<Change> {
    table::all()
        .iter()
        .filter(|row| row.rebindable && !keys.rows.contains_key(row.id))
        .filter_map(|row| {
            let old = then.get(row.id)?;
            let new = now.get(row.id).cloned().unwrap_or_default();
            loses(old, &new).then(|| Change { id: row.id, shared: shared_with(row, old, &new, keys), old: old.clone(), new })
        })
        .collect()
}

/// What a press of `Keep previous` writes: for each change, the old keys of the command first and the keys it has now after them, as `moved::keep` writes a moved key; whoever has an old key by
/// default gives it up, and a command that the person has a line for never does. The shape of `Pick::Keys`: a list for a command that has other keys than the table's, and none for one that goes
/// back to the table's own.
pub fn keep_previous(changes: &[Change], keys: &KeysConfig) -> Lines {
    let mut now = keys.clone();
    let mut order: Vec<&'static Row> = Vec::new();
    for change in changes {
        let Some(row) = change.row() else { continue };
        let old: Vec<Token> = change.old.iter().filter_map(|word| Token::parse(word)).collect();
        if old.is_empty() {
            continue;
        }
        let held: Vec<Token> = old.iter().map(edit::same_token).collect();
        let mut list = old;
        list.extend(edit::tokens_of(row, &now).into_iter().filter(|token| !held.contains(&edit::same_token(token))));
        let mut part: Vec<&'static Row> = vec![row];
        moved::own(&mut now, row, &list, keys, &mut part);
        // The commands that give a key up come first and the one that takes it last, as the Keyboard page writes a key it takes from another command.
        part.rotate_left(1);
        for row in part {
            if !order.iter().any(|done| done.id == row.id) {
                order.push(row);
            }
        }
    }
    order.into_iter().map(|row| (row.id, edit::stored(row, &now, &edit::tokens_of(row, &now)))).collect()
}

/// What a start does with the record, decided from the record that was found, the version that runs, the keyboard and the keys of the person's file.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Decision {
    /// The record to write now, when the file is to change.
    pub write: Option<Record>,
    /// What the window holds for its pages once this is done: the record as the file has it then. Nothing for a downgrade, which is no update.
    pub held: Option<Record>,
    /// What waits for an answer: the changes, with no line of the person's own among them.
    pub waiting: Vec<Change>,
    /// Whether the line at the foot asks now: some of what waits was not put to the person yet.
    pub ask: bool,
}

/// The decision of a start. A first start ever (no record, one that cannot be read, or one of the other keyboard's table) writes today's table and asks nothing; a record of a later version
/// than the one that runs is a downgrade and leaves everything as it is; an update that changed no default that anyone could keep moves the record to today's table and asks nothing; a change
/// that was not put to the person yet is put once (`told` keeps which were), and is waiting until it is answered.
pub fn decide(found: Option<&Record>, running: &str, keyboard: Keyboard, keys: &KeysConfig) -> Decision {
    let running = running.trim();
    let Some(record) = found.filter(|record| record.keyboard == label(keyboard)) else {
        let record = Record::of_today(running, keyboard);
        return Decision { held: Some(record.clone()), write: Some(record), waiting: Vec::new(), ask: false };
    };
    if update_version::is_newer(running, &record.version) {
        return Decision::default();
    }
    let waiting = difference(&record.keys, table_defaults(keyboard), keys);
    if waiting.is_empty() {
        let moved_on = record.keys != *table_defaults(keyboard) || record.version != running || !record.told.is_empty();
        let write = moved_on.then(|| Record::of_today(running, keyboard));
        return Decision { held: Some(write.clone().unwrap_or_else(|| record.clone())), write, waiting, ask: false };
    }
    let fresh: Vec<&'static str> = waiting.iter().map(|change| change.id).filter(|id| !record.told.iter().any(|told| told == id)).collect();
    let ask = !fresh.is_empty();
    let write = ask.then(|| {
        let mut told = record.clone();
        told.told.extend(fresh.iter().map(|id| (*id).to_string()));
        told
    });
    Decision { held: Some(write.clone().unwrap_or_else(|| record.clone())), write, waiting, ask }
}

thread_local! {
    /// The record as this window holds it, which the line at the foot and the Keyboard page read to say what waits for an answer. One window is one thread, as in `live.rs`, and the settings
    /// window is on the thread of the windows.
    static HELD: RefCell<Option<Record>> = const { RefCell::new(None) };
}

/// The window holds `record` (nothing, in a window that neither asks nor writes).
pub fn hold(record: Option<Record>) {
    HELD.with(|held| *held.borrow_mut() = record);
}

/// The record that the window holds.
pub fn held() -> Option<Record> {
    HELD.with(|held| held.borrow().clone())
}

/// What waits for an answer, by the person's file as it is now: a command that the person has since given keys of their own is not in it.
pub fn waiting(keys: &KeysConfig) -> Vec<Change> {
    let Some(record) = held() else { return Vec::new() };
    let keyboard = Keyboard::here();
    if record.keyboard != label(keyboard) {
        return Vec::new();
    }
    difference(&record.keys, table_defaults(keyboard), keys)
}

/// What a start learned.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Learned {
    pub waiting: Vec<Change>,
    pub ask: bool,
}

/// The start: reads the record at `path`, writes what `decide` says to write and holds the result for the pages. A trial window, which keeps its data apart (`Places::keeps_apart` is the same
/// fact), neither asks nor writes. The window says itself whether it is a trial (`Workspace::start_shortcut_change`), so only a test starts it this way.
#[cfg(test)]
pub fn learn(path: &Path, running: &str, keyboard: Keyboard, keys: &KeysConfig) -> Learned {
    learn_as(path, running, keyboard, keys, crate::remarks::is_trial())
}

/// `learn` for a window that is a trial or is not, so that one test says both and a scripted run can stage the ask in the folder that it was given.
pub fn learn_as(path: &Path, running: &str, keyboard: Keyboard, keys: &KeysConfig, trial: bool) -> Learned {
    if trial {
        hold(None);
        return Learned::default();
    }
    let decision = decide(Record::load(path).as_ref(), running, keyboard, keys);
    if let Some(record) = &decision.write {
        record.save(path);
    }
    hold(decision.held);
    Learned { waiting: decision.waiting, ask: decision.ask }
}

/// What the person answered.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Answer {
    /// `Keep previous`: the old keys are the person's own.
    Keep,
    /// `Use new`: today's table is what the person has.
    Use,
}

/// What an answer did, for the line that says so and for Undo.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Answered {
    /// Which answer it was.
    pub how: Answer,
    /// What the file's `[keys]` is told: the old keys for `Keep previous`, nothing for `Use new`.
    pub lines: Lines,
    /// What the file kept for the same commands before: writing it back takes the answer back.
    pub before: Lines,
    /// The record before the answer: `undo` puts it back, so that the changes wait again.
    pub was: Record,
    /// The record that the answer wrote.
    pub next: Record,
    /// How many commands the answer was about.
    pub count: usize,
}

thread_local! {
    /// The answer that was given last and has not been taken back: the line at the foot and the Keyboard page both offer Undo for it, whichever of them was answered.
    static LAST: RefCell<Option<Answered>> = const { RefCell::new(None) };
}

/// Answers what waits: the record becomes today's table, so that nothing waits any more, and what the answer writes to the person's file is told back (the window writes it, as for any key).
/// Nothing when nothing waits, or in a window that holds no record.
pub fn answer(how: Answer, path: &Path, running: &str, keyboard: Keyboard, keys: &KeysConfig) -> Option<Answered> {
    let was = held()?;
    let changes = difference(&was.keys, table_defaults(keyboard), keys);
    if changes.is_empty() {
        return None;
    }
    let lines = match how {
        Answer::Keep => keep_previous(&changes, keys),
        Answer::Use => Vec::new(),
    };
    let next = Record::of_today(running, keyboard);
    next.save(path);
    hold(Some(next.clone()));
    let answered = Answered { how, before: remap::before(keys, &lines), lines, was, next, count: changes.len() };
    LAST.with(|last| *last.borrow_mut() = Some(answered.clone()));
    Some(answered)
}

/// The answer that can be taken back now: the window still holds the record that it wrote, and the person's keys for the commands it touched are what it wrote or what it found. An edit of
/// one of them since is a third thing, which taking the answer back would take away.
pub fn undoable(keys: &KeysConfig) -> Option<Answered> {
    let last = LAST.with(|last| last.borrow().clone())?;
    if held().as_ref() != Some(&last.next) {
        return None;
    }
    let untouched = last.lines.iter().zip(&last.before).all(|((id, wrote), (_, found))| {
        let now = keys.rows.get(*id);
        now == wrote.as_ref() || now == found.as_ref()
    });
    untouched.then_some(last)
}

/// Takes the last answer back: the record is as it was, so that the changes wait again as a quiet line on the Keyboard page, and the lines that put the keys back are told (the window writes
/// them). Nothing when it cannot be taken back any more (`undoable`).
pub fn undo(path: &Path, keys: &KeysConfig) -> Option<Lines> {
    let last = undoable(keys)?;
    last.was.save(path);
    hold(Some(last.was));
    LAST.with(|last| *last.borrow_mut() = None);
    Some(last.before)
}

/// What the line at the foot and the Keyboard page say of how many commands an update changed.
pub fn count_words(count: usize) -> String {
    tr_n!(count, "{n} shortcut changed in the last update", "{n} shortcuts changed in the last update")
}

/// What is said of an answer that was given, with Undo beside it.
pub fn answered_words(how: Answer) -> &'static str {
    match how {
        Answer::Keep => tr!("Kept the previous shortcuts"),
        Answer::Use => tr!("Using the new shortcuts"),
    }
}

/// Where the record is kept: beside the update record, in the data folder.
pub fn path() -> PathBuf {
    #[cfg(test)]
    if let Some(path) = PATH.with(|path| path.borrow().clone()) {
        return path;
    }
    Record::beside(&crate::update_check::Record::path())
}

#[cfg(test)]
thread_local! {
    /// Where a test says the record is, for its own thread: the data folder of a test process is shared by all of its tests.
    static PATH: RefCell<Option<PathBuf>> = const { RefCell::new(None) };
}

/// A test says where the record is kept, for its own thread, which starts with nothing held and no answer given: a run that keeps its tests on one thread leaves nothing for the next.
#[cfg(test)]
pub fn keep_at(path: PathBuf) {
    PATH.with(|here| *here.borrow_mut() = Some(path));
    hold(None);
    LAST.with(|last| *last.borrow_mut() = None);
}
