//! Putting the ticked rows of a preview into this computer's `config.toml`, and taking them back.
//!
//! The write is one piece. Under the turn that `install::rewrite_keeping_first_staged` takes on the folder (the same turn every other writer of the file waits for) the file is read once more and must still be
//! the text that the preview was made from; the changes are made to that text by `config_edit::apply`, which keeps what the person wrote there (comments, order, every key it does not touch, every
//! setting that stays on this computer) and refuses a result that the reader of the file would not read; what came out is read back, and each key must say what the row said; and last, with the new file whole on the disk and the copy
//! of the file as it was beside it, the way back is kept, a moment before the file is replaced. The file is replaced whole or not at all, so what is on the disk is the file as it was or the file with every ticked row in it, and never a part.
//!
//! The way back is one entry for each key that was written: what it was and what it was made. Taking it back puts a key as it was only while the key still says what the transfer wrote; a key
//! that the person has changed since is theirs and is left, and so is every other line of the file.
//!
//! The way back is kept in the state folder, which every settings file shares, so it says which file it was kept for (`target`), and it is used only for that file: an undo that is asked of another
//! one is refused (`Fault::OtherFile`) and leaves the way back where it is, for the file that it is for.
//!
//! What a name leads to can change while this runs (a link is pointed at another folder), so the name is asked once, the file is written at the place that came out, and the name is asked again under the turn
//! before anything is written or used up (`target::still_reaches`): an undo whose name leads elsewhere by then writes nothing, uses nothing up and says `Fault::OtherFile`, and an apply says `Fault::Changed`
//! and leaves the way back of the transfer before it alone. A name that is pointed away after that last look is not followed, since the write is at the place; what stays open is in `target`.
//!
//! The way back of a transfer takes the place of the one of the transfer before it, and that is the last thing that is done before the file is replaced: the writer asks for it (`staged`) once the new file is whole on the disk, the copy of the file
//! as it was is kept and the file has been looked at for the last time. Every refusal that can be told before the replacement (a settings file that is read only, a disk that is full for the new file or for the copy, a folder where the copy is kept, a file
//! that was changed or moved) has been met by then, so the way back of the transfer before this one is not touched for a write that is refused for any of them, whoever holds the record. A way back that cannot be kept (the disk is full for it, a program
//! holds the record that it would take the place of) refuses the write too, before the file is replaced, and the writer leaves the file and the copy as they were; the way back that was there stays what it was.
//!
//! What stays open is a refusal of the replacement itself, which comes after the way back was kept: a program that holds the settings file for longer than the writer waits for it, or an agent that saves its own settings in that moment. That write has made no
//! transfer, so the way back that it kept is taken away and the earlier one is put back (`give_back`), and only while the one in the folder is still the one that it kept: another is a newer transfer's, and is neither taken away nor put over. The earlier one
//! is put back whole, beside the record, and takes its place by a rename, like any way back that is kept. A disk that has no room for a second record beside the one that was kept refuses that, so the one that was kept is taken away, as it has to be in any
//! case, and the earlier one is put back once more in the room that this makes: a disk that was full for two records is not for one. This is the one place where the way back of the transfer before can still be lost, and it is never lost unsaid: a program
//! holds the record that was just kept, so that the earlier one can be put neither over it nor in its place, or the disk has no room even then (or the program is stopped between the steps, which no other file is made to outlast). The refusal then says, after
//! what refused the transfer, that the transfer before it can no longer be undone and why, and whether the record that was kept was taken away or stays (`Stuck`, `refused`). A record that stays (or one that the program leaves if it is stopped between the two
//! steps) is of a transfer that was not made: an undo that uses it puts nothing back, since no key says what that transfer wrote, and uses it up.
//!
//! The state folder is one for every settings file and every window, and the way back in it is one for all of them, so each writer of it works under the turn of the folder (`install::hold`). An apply holds it from before it reads the way back of the transfer
//! before it until its own is kept or, for a write that is refused, given back; `give_back` and `use_up` hold it for their look at the record and the step that follows it. A newer transfer waits for the turn, so it is never made between a look and a step,
//! and the way back that is left is the newest one's. The turn of the state folder is asked for before the turn of a settings file and never while one is held (a folder that is both is no different: the turn that a thread has is not waited for again). It is
//! waited for as long as any turn is, and then the writer goes on without it, as it does for every folder: a way back is not worth a writer that waits for ever.
//!
//! The earlier one can be put back only if it was read, so it is read before it is replaced (`earlier_way_back`), and one that is there and cannot be read (shut to this person, held by another program, a folder where the file should be) is not replaced: the
//! apply is refused before anything is written, and says what could not be read. Only a record that is not there (or a state folder that is not a folder) is no way back. An undo is told the same way: a record that cannot be read is not "nothing to take back", it is
//! left where it is, and the words say what could not be read. An undo takes away the record that it used only while it is still the one that it read (`use_up`): another is a newer transfer's.
//!
//! A record that cannot be taken away (a program holds it: Windows does not let a file go, or take another's place, while another program has it open without leave to delete it) is not silently left. Nothing is written to the folder to mark it as used, since what cannot
//! be taken away cannot be written over either, so the record stays and would put the keys back again if the undo were asked once more. The undo says so, after the keys that it put back and the ones that it left, in the place of the count that it would say when it is done
//! (`Fault::Words`, as the sibling import tells a record that stays): the words that say how many keys are back tell a part of an undo from none, which is told as what stopped it. A refused transfer says it the same way after what refused it, when the way back that it kept
//! cannot be taken away, when the one before it cannot be put back, or both (`give_back`, `refused`): the one before it is then lost, and the words tell that apart from a record that merely stays. A newer transfer is refused while the record is held (it cannot be
//! put over), and made when the program lets go, which is the recovery.

use super::allow;
use super::keys::SAFE_ACTIONS;
use super::preview::{Preview, stamp};
use super::target;
use crate::config;
use crate::config_edit::{self, Change, Setting};
use crate::install;
use std::cell::Cell;
use std::path::{Path, PathBuf};
use toml::Value;

/// What the closure under the turn says when the file is not the text that the preview was made from. The writer puts the path before what a closure says, so this is found by its end.
const CHANGED: &str = "the settings file changed after the preview was made";

/// What went wrong with an apply or an undo, for the window to say.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Fault {
    /// This computer's file is not the text that the preview was made from: someone changed it between the preview and the press. Nothing was written.
    Changed,
    /// Nothing is ticked, or everything ticked is what the file has already.
    Nothing,
    /// There is nothing to take back.
    NothingToUndo,
    /// What was kept for taking the last transfer back is for another settings file, or does not say which one, or the name of the file was pointed at another file while the undo was made: nothing was
    /// changed, and it is left for the file it is for.
    OtherFile,
    /// The words for a person.
    Words(String),
}

impl Fault {
    pub fn words(&self) -> String {
        match self {
            Fault::Changed => tr!("Your settings changed while this was open, so nothing was written. Open the file again").to_string(),
            Fault::Nothing => tr!("Nothing is ticked that would change anything").to_string(),
            Fault::NothingToUndo => tr!("There is nothing to take back").to_string(),
            Fault::OtherFile => tr!("What was kept for taking it back is for another settings file, or does not say which one, so nothing was changed").to_string(),
            Fault::Words(words) => words.clone(),
        }
    }
}

/// One key of `config.toml` that an apply wrote.
#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    pub table: &'static str,
    pub key: &'static str,
    /// What it was; none when the file did not say.
    pub before: Option<Value>,
    /// What the transfer made it; none when the key was taken out.
    pub after: Option<Value>,
}

/// What an apply did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Applied {
    /// How many rows were ticked.
    pub rows: usize,
    /// Where the file as it was before Cursio first changed it is kept, when there was one.
    pub backup: Option<PathBuf>,
}

/// What an undo did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Undone {
    /// How many keys were put back.
    pub restored: usize,
    /// How many were left because they were changed after the transfer.
    pub kept: usize,
}

fn record_file(undo_dir: &Path) -> PathBuf {
    undo_dir.join("settings-transfer-undo.json")
}

/// Whether there is something to take back.
#[cfg(test)]
pub fn has_undo(undo_dir: &Path) -> bool {
    record_file(undo_dir).is_file()
}

/// The text of this computer's settings file, or none when there is no file yet: how a preview is made and how the writer reads it.
pub fn read_destination(config_file: &Path) -> Result<Option<String>, String> {
    match crate::os_fs::read_their_text(config_file) {
        Ok(text) => Ok(Some(text)),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(crate::io_words::cannot_at("read", config_file, &error)),
    }
}

fn parse_table(text: &str) -> Result<toml::Table, String> {
    toml::from_str(text.strip_prefix('\u{feff}').unwrap_or(text)).map_err(|error| error.message().to_string())
}

/// What the file says at a table and a key; the table is empty for the top of the file.
fn lookup<'a>(settings: &'a toml::Table, table: &str, key: &str) -> Option<&'a Value> {
    if table.is_empty() { settings.get(key) } else { settings.get(table)?.as_table()?.get(key) }
}

/// A setting as a value of a file.
fn value_of(setting: &Setting) -> Value {
    match setting {
        Setting::Bool(on) => Value::Boolean(*on),
        Setting::Int(number) => Value::Integer(*number),
        Setting::Float(number) => Value::Float(*number),
        Setting::Text(text) => Value::String(text.clone()),
        Setting::List(words) => Value::Array(words.iter().cloned().map(Value::String).collect()),
    }
}

/// What each change writes, and what was there: the entries of the way back.
fn items_of(changes: &[Change], before: &toml::Table) -> Vec<Item> {
    changes
        .iter()
        .filter_map(|change| match change {
            Change::Set { table, key, value } => Some(Item { table: *table, key: *key, before: lookup(before, table, key).cloned(), after: Some(value_of(value)) }),
            Change::Unset { table, key } => Some(Item { table: *table, key: *key, before: lookup(before, table, key).cloned(), after: None }),
            _ => None,
        })
        .collect()
}

/// The table and the key of the list that have these names, as the list spells them: the only keys that an apply writes and an undo puts back.
fn listed(table: &str, key: &str) -> Option<(&'static str, &'static str)> {
    if let Some(field) = allow::FIELDS.iter().find(|field| field.table == table && field.key == key) {
        return Some((field.table, field.key));
    }
    // The older switch of the style, which is written with it.
    if table.is_empty() && key == "glass" {
        return Some(("", "glass"));
    }
    if table == "keys" {
        return SAFE_ACTIONS.iter().find(|id| **id == key).map(|id| ("keys", *id));
    }
    None
}

/// Puts the ticked rows of `preview` into `config_file`, and keeps in `undo_dir` how to take them back.
pub fn apply_in(config_file: &Path, undo_dir: &Path, preview: &Preview) -> Result<Applied, Fault> {
    let changes = preview.changes();
    if changes.is_empty() {
        return Err(Fault::Nothing);
    }
    // A device or a folder is not a config: it is not written over.
    if let Ok(metadata) = std::fs::metadata(config_file)
        && !metadata.is_file()
    {
        return Err(Fault::Words(tr_f!("{} is not a file, so nothing is written to it", config_file.display())));
    }
    // The name is asked once, and the file is written at the place that it led to: a name that is pointed at another folder after this is not followed. A file whose place cannot be told is not written,
    // since what is written could not be taken back by it afterwards.
    let Some(place) = target::identity(config_file) else {
        let why = tr_f!("cannot keep how to take it back: {why}", why = tr!("it cannot be told which file the settings are in"));
        return Err(Fault::Words(format!("{} {why}", config_file.display())));
    };
    let record = record_file(undo_dir);
    // The turn of the state folder is held to the end of the apply: the way back of the transfer before this one is read, replaced and, for a write that is refused, given back with no other writer of the record between, and no other apply reads, as
    // the one before it, a way back that this one has kept for a write that is not made yet. It is asked for here, before the turn of the settings file that the writer takes, and nothing is waited for with that one held.
    let _turn = install::hold(&record);
    // What the first step of the write settles for the second (`install::rewrite_keeping_first_staged` asks for both, one after the other, under the same turn).
    let ready: Cell<Option<Ready>> = Cell::new(None);
    let mut kept: Option<Kept> = None;
    let edit = |before: Option<&str>| -> Result<Option<String>, String> {
        // The file must be what the person saw.
        if stamp(before) != preview.base() {
            return Err(CHANGED.to_string());
        }
        let template = config::template();
        let text = before.unwrap_or(&template);
        let after = config_edit::apply(text, &changes)?;
        if after.trim_start_matches('\u{feff}') == text.trim_start_matches('\u{feff}') {
            return Ok(None);
        }
        // What was written is read back: each key says what its row said.
        let items = items_of(&changes, &parse_table(text)?);
        let written = parse_table(&after)?;
        if let Some(wrong) = items.iter().find(|item| lookup(&written, item.table, item.key) != item.after.as_ref()) {
            return Err(tr_f!("`{key}` would not read back as it was asked to be, so nothing was changed", key = wrong.key));
        }
        // The last look at the name, before anything is written: it must still lead to the place that is written.
        if !target::still_reaches(config_file, &place) {
            return Err(CHANGED.to_string());
        }
        // The writer refuses a file that is read only too, but only after this closure, and what is done next here can be refused first (a record that cannot be read). The file is the person's, and it is told first, in the writer's own words
        // (the writer puts the name of the file before them here too).
        if std::fs::metadata(&place).is_ok_and(|metadata| metadata.permissions().readonly()) {
            return Err(tr!("is read only, so nothing was changed; make it writable, then try again").to_string());
        }
        // The way back that this one takes the place of is read now, before anything is written, for a write that is refused after the way back is kept: one that cannot be read could not be put back, so the apply is refused here, with
        // nothing written and the record as it is.
        let earlier = earlier_way_back(&record)?;
        ready.set(Some(Ready { items, earlier }));
        Ok(Some(after))
    };
    let staged = |after: &str| -> Result<(), String> {
        // The writer asks for this last: the new file is whole on the disk, the copy of the file as it was is kept and the file has been looked at again, so what a write is refused for and is known before the replacement is behind it. The way back takes the
        // place of the one of the transfer before this one only now, a moment before the file takes its own. A way back that cannot be kept refuses the write here, and the writer leaves the file and the copy as they were; a file that cannot be taken back is never written.
        // The step above always settles it before the writer asks for this one; were it not there, the write is refused and nothing is kept.
        let Some(Ready { items, earlier }) = ready.take() else { return Err(CHANGED.to_string()) };
        let saved = keep_the_way_back(undo_dir, config_file, &place, &items, after)?;
        kept = Some(Kept { earlier, text: saved });
        // A test makes another program act in the moment that follows.
        #[cfg(test)]
        super::fixtures_tests::the_way_back_is_kept();
        Ok(())
    };
    let result = install::rewrite_keeping_first_staged(Path::new(&place), edit, staged);
    // What the writer refuses after the way back was kept (a program holds the settings file for longer than the writer waits, or the file was changed once more in the moment between) is a write that did not happen, and the way back says that a transfer was
    // made while it has taken the place of the one of the transfer before it: a file that was never written is as it was, and so is the way back.
    let mut stuck = None;
    if !matches!(result, Ok(install::Wrote::Changed { .. }))
        && let Some(kept) = &kept
    {
        stuck = give_back(&record, kept.earlier.as_deref(), &kept.text).err();
    }
    match result {
        Ok(install::Wrote::Nothing) => Err(Fault::Nothing),
        Ok(install::Wrote::Changed { backup }) => Ok(Applied { rows: preview.ticked(), backup }),
        Err(problem) => Err(refused(problem, stuck)),
    }
}

/// The way back of the apply that is being made. It names the place that the write reaches (`target`), which is what an undo holds the file it is asked of to: the `place` that the file is written at,
/// and not what the name leads to by now. It gives back the text that it kept.
fn keep_the_way_back(undo_dir: &Path, config_file: &Path, place: &str, items: &[Item], after: &str) -> Result<String, String> {
    let list: Vec<serde_json::Value> = items
        .iter()
        .map(|item| serde_json::json!({ "table": item.table, "key": item.key, "before": item.before, "after": item.after }))
        .collect();
    let record = serde_json::json!({ "version": 1, "config": config_file.to_string_lossy(), "target": place, "after": crate::sha256::hex(after.as_bytes()), "items": list });
    let text = record.to_string();
    std::fs::create_dir_all(undo_dir).map_err(|error| crate::io_words::cannot("make", undo_dir.display(), &crate::atomic_file::folder_cause(undo_dir, error)))?;
    crate::atomic_file::write(&record_file(undo_dir), text.as_bytes(), crate::atomic_file::Mode::Usual)
        .map_err(|error| tr_f!("cannot keep how to take it back: {why}", why = crate::io_words::why(&error)))?;
    Ok(text)
}

/// What the write of an apply settles before it asks for the way back to be kept: the entries of the way back that the ticked rows make, and the way back of the transfer before this one as it is in the folder (none when there is none).
struct Ready {
    items: Vec<Item>,
    earlier: Option<Vec<u8>>,
}

/// What an apply put in the state folder: the way back that was there before it (none when there was none), and the one that it kept in its place.
struct Kept {
    earlier: Option<Vec<u8>>,
    text: String,
}

/// The way back of the transfer before this one, as it is kept: none when there is none, which is a record that is not there or a state folder that is not a folder (a file where the folder should be holds no record, and what is
/// said of it is what `keep_the_way_back` says of making the folder). A record that is there and cannot be read is neither none nor kept: it is an error in words, and the apply that asked is refused before it takes the record's place, since a write that
/// is refused after that could not give back what was never read.
fn earlier_way_back(record: &Path) -> Result<Option<Vec<u8>>, String> {
    match std::fs::read(record) {
        Ok(kept) => Ok(Some(kept)),
        Err(error) if is_not_there(&error) => Ok(None),
        Err(error) => Err(tr_f!("cannot keep how to take it back: {why}", why = crate::io_words::cannot_at("read", record, &error))),
    }
}

/// Whether a failure to read the record is that it is not there: it is not, or the state folder is not a folder. Any other failure says that something is there that cannot be read.
fn is_not_there(error: &std::io::Error) -> bool {
    matches!(error.kind(), std::io::ErrorKind::NotFound | std::io::ErrorKind::NotADirectory)
}

/// What a write leaves in the state folder when it is refused after its way back was kept, which is when the replacement of the file was refused: the way back of the transfer before it as it was (`earlier`), and none of its own (`kept`). It is done
/// only while the way back that is there is the one that was kept: any other is a newer transfer's, and is neither taken away nor put over by an older one, and a record that cannot be read now is left too, since it cannot be told whose it is. One that could not be
/// read before is never met here: the apply is refused before anything is written (`earlier_way_back`).
/// The earlier one is put back whole beside the record and takes its place by a rename, as a way back is kept (`atomic_file::write`), which needs room for it while the one that was kept is still there. Where the disk has none the one that was kept is taken away
/// (a write that made no transfer leaves none of its own in any case), and the earlier one is put back once more in the room that this makes. No other file is made for it: that is all the staging there is, and a stop of the program between the two steps loses it.
/// The look and the steps that follow it are made under the turn of the state folder, which the apply that calls this holds already: a newer transfer is not made between them, so it is neither put over nor taken away.
/// What cannot be done is never left unsaid. It is told, as the cause in words (`io_words`), by the kind of `Stuck` that it is: the record that this apply kept stays where it is when it cannot be read (it cannot be told whose it is) or taken away (a program holds it),
/// and the earlier one is lost when it could not be put back, whether the record that was kept was taken away (the disk has no room even then) or stays (it is held, which lets nothing take its place either). That is what the apply that was refused has to say
/// after what refused it (`refused`).
pub(super) fn give_back(record: &Path, earlier: Option<&[u8]>, kept: &str) -> Result<(), Stuck> {
    let _turn = install::hold(record);
    match std::fs::read(record) {
        Ok(now) if now == kept.as_bytes() => {}
        // Another is there, from a newer transfer; or none is, since it was used or taken away: nothing of it is this one's to do.
        Ok(_) => return Ok(()),
        Err(error) if is_not_there(&error) => return Ok(()),
        Err(error) => {
            let why = crate::io_words::why_at(record, &error);
            // What is in the folder cannot be read, so the earlier one is not put over it either.
            return Err(match earlier {
                None => Stuck::Stays(why),
                Some(_) => Stuck::LostAndStays { lost: why.clone(), stays: why },
            });
        }
    }
    let Some(earlier) = earlier else { return take_away(record).map_err(Stuck::Stays) };
    let put_back = || crate::atomic_file::write(record, earlier, crate::atomic_file::Mode::Usual);
    let Err(first) = put_back() else { return Ok(()) };
    // It could not take the place of the one that was kept: that one is of a write that made no transfer, so it goes in any case, and the room that it leaves is the room that was not there.
    if let Err(stays) = take_away(record) {
        return Err(Stuck::LostAndStays { lost: crate::io_words::why(&first), stays });
    }
    match put_back() {
        Ok(()) => Ok(()),
        Err(error) => Err(Stuck::Lost(crate::io_words::why(&error))),
    }
}

/// What a refused transfer could not give back of what it did to the state folder (`give_back`), each with the cause in words. The record that it kept for taking it back stays when it cannot be read or taken away (`Stays`): an undo of it puts nothing back,
/// since no key says what that transfer wrote. The way back of the transfer before it is lost when it could not be put back and the record that was kept was taken away (`Lost`), or when that stays too (`LostAndStays`, which tells a record that is held from
/// a disk that is full): the transfer before can no longer be undone. Where all is given back, or there is nothing of the transfer before it to put back and the record that was kept is gone, nothing is left to tell (`Ok`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Stuck {
    Stays(String),
    Lost(String),
    LostAndStays { lost: String, stays: String },
}

impl Stuck {
    /// What the refusal says of it, after what refused the transfer.
    pub(super) fn words(&self) -> String {
        match self {
            Stuck::Stays(why) => left_over(why),
            Stuck::Lost(why) => lost_words(why),
            Stuck::LostAndStays { lost, stays } => lost_and_left_words(lost, stays),
        }
    }
}

/// Takes the record away. One that is not there, or whose state folder is not a folder, is as good as taken away. What stops it is a program that holds the file: Windows refuses to take away, or to put a file over, one that another program has open and has not
/// let others delete (a scanner, an indexer or a backup that is reading it). That is told, as the cause in words, and not left unsaid: the record that stays is a way back that would be used again.
fn take_away(record: &Path) -> Result<(), String> {
    match std::fs::remove_file(record) {
        Err(error) if !is_not_there(&error) => Err(crate::io_words::why_at(record, &error)),
        _ => Ok(()),
    }
}

/// What is said of a record that stays after the keys were put back, or after a transfer that was refused: it could not be taken away, and why. The cause is `io_words`'s, and goes in the sentence as it goes after a colon elsewhere.
fn left_over(why: &str) -> String {
    tr_f!("What was kept for taking it back could not be taken away ({why}).", why = why)
}

/// What is said of a refused transfer whose way back of the transfer before it could not be put back, when what the refused transfer kept was taken away: that transfer can no longer be undone, and why. The cause is `io_words`'s, as in `left_over`.
pub(super) fn lost_words(why: &str) -> String {
    tr_f!("The transfer before this one can no longer be undone: what was kept for taking it back could not be put back ({why}).", why = why)
}

/// The same when what the refused transfer kept stays as well, which is when a program holds it: both causes are told, so that a record that is held is not taken for a disk that is full.
pub(super) fn lost_and_left_words(lost: &str, stays: &str) -> String {
    tr_f!(
        "The transfer before this one can no longer be undone: what was kept for taking it back could not be put back ({lost}), and what this one kept could not be taken away ({stays}).",
        lost = lost,
        stays = stays
    )
}

/// What an undo says when its record stays: the keys that it put back and the ones that it left, as the window says them when an undo is done, and then `left_over`. A count of none is not said, so that a retry that has nothing to put back (the first try put everything
/// back already) says only what was left and why, and never `Put back 0 settings.`
pub(super) fn undone_words(restored: usize, kept: usize, why: &str) -> String {
    let mut said = Vec::new();
    if restored > 0 {
        said.push(tr_n!(restored, "Put back {n} setting.", "Put back {n} settings."));
    }
    if kept > 0 {
        said.push(tr_n!(kept, "{n} was changed after the transfer and is left as it is.", "{n} were changed after the transfer and are left as they are."));
    }
    said.push(left_over(why));
    said.join(" ")
}

/// What an apply that was refused says: why it was, and when what it did to the state folder could not be given back (`give_back`), that too: the way back that it kept stays, or the way back of the transfer before it is lost, or both, each in its own words
/// (`Stuck`). A refusal of the kind that says to open the file again (`Fault::Changed`) is told as it was when nothing is left, and in the words that a person is given for it when something is.
pub(super) fn refused(problem: String, stuck: Option<Stuck>) -> Fault {
    let changed = problem.ends_with(CHANGED);
    match stuck {
        None if changed => Fault::Changed,
        None => Fault::Words(problem),
        Some(stuck) => {
            let said = if changed { Fault::Changed.words() } else { problem };
            Fault::Words(format!("{}. {}", said.trim_end_matches('.'), stuck.words()))
        }
    }
}

/// What an undo goes by: the place that the file it is asked of reaches, which is the place that the way back was kept for and where it is written, and the keys to put back there. `text` is the record as it was read, which is what it
/// takes away once it is used (`use_up`).
struct WayBack {
    place: String,
    items: Vec<Item>,
    text: String,
}

/// Takes away the record that an undo used, only while the one in the folder is still the text that it read: the state folder is one for every settings file, and another is a newer transfer's (to this file or to another), which is not
/// this one's to take away. A record that cannot be read now is left too, as it cannot be told which it is. The look and the removal are made under the turn of the state folder: a newer transfer is not made between them, and its way back is not
/// the one that is taken away. A record that is left because it cannot be read or taken away is told, as the cause in words, and an undo says so after the keys that it put back (`undone_words`): by then they are back, and what stays is a record that
/// would put them back again, and that a newer transfer cannot be put over while a program holds it.
pub(super) fn use_up(record: &Path, used: &str) -> Result<(), String> {
    let _turn = install::hold(record);
    match std::fs::read(record) {
        Ok(now) if now == used.as_bytes() => take_away(record),
        // Another is there, from a newer transfer: it is not this one's to take away, and nothing is wrong.
        Ok(_) => Ok(()),
        // None is there (it was used, or taken away since).
        Err(error) if is_not_there(&error) => Ok(()),
        Err(error) => Err(crate::io_words::why_at(record, &error)),
    }
}

/// What the record says to put back into `config_file`, which is what it was kept for and no other file: the state folder is one for every settings file, and what another file says of these keys is no
/// reason to give it what this one was. It is asked before anything of the record is read, and it leaves the record alone: it is still the way back of the file it names. The name is asked here once, and
/// the place that it led to is where the undo writes. An entry that names a key this Cursio does not carry is left out: a record is a file, and what is written from it is only ever what the list carries.
fn read_the_way_back(config_file: &Path, undo_dir: &Path) -> Result<WayBack, Fault> {
    let file = record_file(undo_dir);
    let text = match std::fs::read_to_string(&file) {
        Ok(text) => text,
        // There is nothing to take back where the record is not there, or the state folder is not a folder.
        Err(error) if is_not_there(&error) => return Err(Fault::NothingToUndo),
        // One that is there and cannot be read is still the way back of a transfer: it is said what could not be read, and it is left as it is, for when it can be.
        Err(error) => return Err(Fault::Words(crate::io_words::cannot_at("read", &file, &error))),
    };
    let record: serde_json::Value = serde_json::from_str(&text).map_err(|error| Fault::Words(tr_f!("what was kept for taking it back cannot be read ({place})", place = crate::io_words::json_place(&error))))?;
    let Some(place) = target::reach(&record, config_file) else {
        return Err(Fault::OtherFile);
    };
    let entries = record.get("items").and_then(serde_json::Value::as_array).ok_or(Fault::NothingToUndo)?;
    let mut items = Vec::new();
    for entry in entries {
        let (Some(table), Some(key)) = (entry.get("table").and_then(serde_json::Value::as_str), entry.get("key").and_then(serde_json::Value::as_str)) else { continue };
        let Some((table, key)) = listed(table, key) else { continue };
        let side = |name: &str| entry.get(name).filter(|value| !value.is_null()).and_then(|value| serde_json::from_value::<Value>(value.clone()).ok());
        items.push(Item { table, key, before: side("before"), after: side("after") });
    }
    Ok(WayBack { place, items, text })
}

/// What a way back makes of the file as it is now: the text to write (none when nothing is to change), how many keys it puts back and how many it leaves.
struct Put {
    text: Option<String>,
    restored: usize,
    kept: usize,
}

/// Puts back every key of `items` that still says what the transfer wrote in `before`, the text of the file now (none when there is no file, which is not made). A key that was changed since is left.
fn put_back(before: Option<&str>, items: &[Item]) -> Result<Put, String> {
    let Some(text) = before else {
        return Ok(Put { text: None, restored: 0, kept: items.len() });
    };
    let now = parse_table(text)?;
    let mut kept = 0;
    let mut changes = Vec::new();
    for item in items {
        let current = lookup(&now, item.table, item.key);
        if current != item.after.as_ref() {
            kept += 1;
            continue;
        }
        match item.before.as_ref().map(setting_of) {
            Some(Some(setting)) => changes.push(Change::Set { table: item.table, key: item.key, value: setting }),
            // Not a kind of value that a setting is written as: it is left rather than guessed at.
            Some(None) => kept += 1,
            None => changes.push(Change::Unset { table: item.table, key: item.key }),
        }
    }
    let restored = changes.len();
    let text = if changes.is_empty() { None } else { Some(config_edit::apply(text, &changes)?) };
    Ok(Put { text, restored, kept })
}

/// Puts back every key that the last apply wrote and that still says what it wrote. A key that was changed since, and everything else in the file, stays.
pub fn undo_in(config_file: &Path, undo_dir: &Path) -> Result<Undone, Fault> {
    let back = read_the_way_back(config_file, undo_dir)?;
    let (mut restored, mut kept) = (0, 0);
    let mut moved = false;
    // The file is written at the place that was checked, not at the name: a name that is pointed at another folder after the check is not followed.
    let result = install::rewrite_keeping_first(Path::new(&back.place), |before| {
        let put = put_back(before, &back.items)?;
        (restored, kept) = (put.restored, put.kept);
        // The last look, under the turn and before anything is written or the way back is used up: a name that leads to another file by now is not the file that the way back is for.
        if !target::still_reaches(config_file, &back.place) {
            moved = true;
            return Ok(None);
        }
        Ok(put.text)
    });
    match result {
        // Nothing was written, and the way back is still the one of the file it is for.
        Ok(_) if moved => Err(Fault::OtherFile),
        // The record is the last transfer's: it is gone once it has been used, whatever it found, unless a newer transfer has taken its place since it was read. One that stays (a program holds it) is told after what was done: the keys are
        // back, so what is said is what was put back and what was left and then why the record stays, and the window shows it as it shows what stopped an undo.
        Ok(_) => match use_up(&record_file(undo_dir), &back.text) {
            Ok(()) => Ok(Undone { restored, kept }),
            Err(why) => Err(Fault::Words(undone_words(restored, kept, &why))),
        },
        Err(problem) => Err(Fault::Words(problem)),
    }
}

/// A value of a file as a setting that the writer takes; none for a kind that no setting is.
fn setting_of(value: &Value) -> Option<Setting> {
    Some(match value {
        Value::Boolean(on) => Setting::Bool(*on),
        Value::Integer(number) => Setting::Int(*number),
        Value::Float(number) => Setting::Float(*number),
        Value::String(text) => Setting::Text(text.clone()),
        Value::Array(list) => Setting::List(list.iter().map(|one| one.as_str().map(str::to_string)).collect::<Option<Vec<_>>>()?),
        _ => return None,
    })
}
