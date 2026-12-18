//! What one visit to Settings has changed, to list it and to put it back.
//!
//! A `Changes` lives as long as one visit: Settings builds it with the view and drops it when the view is put away, so a visit that is opened
//! again starts with nothing and never shows what an earlier visit changed. It is held in memory only and never written anywhere.
//!
//! WHAT IT IS TOLD. Only of a save that went through. When the writer (`config_edit::save`) has returned Ok, `confirmed` is given the text of the
//! file before the save and after it, and the changes the save made. A save that failed is not told, so the list always agrees with the file, and
//! the first value that a setting had stays the first one that was really there. Only the preferences of `allowed` are kept: what an agent may do,
//! what starts or fetches something, a credential and everything that is deleted are never listed, and so are never put back.
//!
//! WHAT IT KEEPS. For each setting, by its scope (the general settings, or one project's own table), table and key: the value the file had before this
//! visit first changed it, and the value that the file has now. A setting that is changed again keeps its first value, so one entry is one change however
//! many saves made it. An entry whose two values are the same is taken out, and so are the settings of one save that, put back together, read as the
//! config did (`theme = "auto"` where the file said nothing). Settings that one save wrote together (a style and the glass that goes with it) are numbered
//! by that save and are put back together.
//!
//! WHAT IT DOES. `undo` answers with the changes that put a setting back, after it has looked at the file as it is now: a value that is not the one this
//! visit left (it was changed by hand or by another window) is never written over, and what the writer would refuse is refused here first. The caller makes
//! those changes through the save that every change goes through, and tells `confirmed` as for any other, which takes the entry out because its values
//! are the same again.
//!
//! TO USE IT. The view holds one `Changes` next to its `Visits`. Where a pick is saved, read the settings file before and after the save (the empty text where
//! there is none) and, when the writer returned Ok, tell `confirmed(before, after, &pick.changes())`, or `changes_for(folder)` for a project's own table. A row
//! names its settings by `SettingId::of` on those changes. The Undo of a row is `undo(&id, text_now)`; the changes it returns go through the same save, and
//! `confirmed` is told of that save as of any other.
//!
//! Nothing in the window calls this yet, so it is built for tests only. The window that holds a `Changes` takes the `cfg(test)` off its declaration.

use crate::config::Config;
use crate::config_edit::{Change, Setting, apply};
use toml_edit::{DocumentMut, Item, TableLike};

mod allowed;
mod moved;
#[cfg(test)]
mod tests;

pub(in crate::settings_ui) use allowed::{GENERAL, may_hold};
pub(in crate::settings_ui) use moved::{Moved, moved};

/// Where a setting is written.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::settings_ui) enum Scope {
    /// The general settings: a key at the top of the file or in a table of it.
    General,
    /// One project's own table, `[projects."FOLDER"]`, by the folder as the file spells it.
    Project(String),
}

/// A setting by its scope, its table (empty for a key at the top of the file) and its key: the same on every save and in every visit.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::settings_ui) struct SettingId {
    pub scope: Scope,
    pub table: &'static str,
    pub key: &'static str,
}

impl SettingId {
    /// The setting that a change writes, when it writes one plain value, in the general settings or in a project's own table. A change that adds or
    /// takes out an entry of a list is none.
    pub(in crate::settings_ui) fn of(change: &Change) -> Option<SettingId> {
        let (scope, table, key) = match change {
            Change::Set { table, key, .. } | Change::Unset { table, key } => (Scope::General, *table, *key),
            Change::SetForProject { folder, table, key, .. } | Change::ResetForProject { folder, table, key } => {
                (Scope::Project(folder.clone()), *table, *key)
            }
            _ => return None,
        };
        Some(SettingId { scope, table, key })
    }
}

/// One setting that this visit has changed.
#[derive(Clone, Debug, PartialEq)]
pub(in crate::settings_ui) struct Entry {
    pub id: SettingId,
    /// What the file said before this visit first changed it. Nothing (`None`) is a key that was not in the file, so the setting stood at its default.
    pub before: Option<Setting>,
    /// What the file says now, as this visit left it.
    pub now: Option<Setting>,
    /// The number of the save that wrote it last. Settings with the same number were written by one save, and are put back together.
    pub save: u64,
}

/// Why a setting is not put back.
#[derive(Clone, Debug, PartialEq)]
pub(in crate::settings_ui) enum Refused {
    /// This visit has not changed it, or has put it back already (a row that is still on the screen is one that is stale).
    NotChanged,
    /// The file says something else than this visit left, for this setting or for one that goes back with it: it was changed since, by hand or by
    /// another window. Nothing is written over it.
    ChangedSince(SettingId),
    /// The writer would not take the change, and says why in its own words (a file that is not TOML any more, a table that is no table).
    Unwritable(String),
}

/// What one visit has changed: the settings, in the order they were first changed.
#[derive(Clone, Debug, Default, PartialEq)]
pub(in crate::settings_ui) struct Changes {
    entries: Vec<Entry>,
    /// How many saves have been told that changed something, to number the next.
    saves: u64,
}

impl Changes {
    /// The settings that this visit has changed, in the order of their first change.
    pub(in crate::settings_ui) fn entries(&self) -> &[Entry] {
        &self.entries
    }

    pub(in crate::settings_ui) fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Forgets everything, as leaving Settings does: the next change is compared with the file as it is then.
    pub(in crate::settings_ui) fn clear(&mut self) {
        *self = Changes::default();
    }

    /// Tells a save that went through: `before` and `after` are the text of the settings file (empty where there is none) around it, and `changes` what it
    /// made. Never call it for a save that failed. What a change did is read from the two texts and not from the change, so a value that the writer settled
    /// on is the one that is kept.
    pub(in crate::settings_ui) fn confirmed(&mut self, before: &str, after: &str, changes: &[Change]) {
        let mut written: Vec<SettingId> = Vec::new();
        for id in changes.iter().filter_map(SettingId::of) {
            if allowed::may_hold(&id) && !written.contains(&id) {
                written.push(id);
            }
        }
        let save = self.saves + 1;
        let mut moved = false;
        for id in written {
            // A text that is not TOML, or a value that is no plain value, cannot be compared, and a setting that cannot be compared is not listed.
            let (Some(was), Some(is)) = (read(before, &id), read(after, &id)) else { continue };
            if let Some(at) = self.entries.iter().position(|entry| entry.id == id) {
                if self.entries[at].now == is {
                    continue;
                }
                moved = true;
                let entry = &mut self.entries[at];
                entry.now = is;
                entry.save = save;
                if entry.before == entry.now {
                    self.entries.remove(at);
                }
            } else if was != is {
                moved = true;
                self.entries.push(Entry { id, before: was, now: is, save });
            }
        }
        if !moved {
            return;
        }
        self.saves = save;
        // A line that says what the file said by leaving it out is no change. The settings that this save wrote are weighed together, since two keys can say
        // one thing (a style and its glass), and putting one of them back would still read as the other says.
        let put_back: Vec<Change> = self.entries.iter().filter(|entry| entry.save == save).map(|entry| restore(&entry.id, &entry.before)).collect();
        if !put_back.is_empty() && apply(after, &put_back).is_ok_and(|text| reads_alike(&text, after)) {
            self.entries.retain(|entry| entry.save != save);
        }
    }

    /// The changes that put `id` back, and the settings that were written together with it, as they were before this visit changed them. `now` is the text
    /// of the settings file as it is now.
    pub(in crate::settings_ui) fn undo(&self, id: &SettingId, now: &str) -> Result<Vec<Change>, Refused> {
        let entry = self.entries.iter().find(|entry| entry.id == *id).ok_or(Refused::NotChanged)?;
        let together: Vec<&Entry> = self.entries.iter().filter(|other| other.save == entry.save).collect();
        let changes: Vec<Change> = together.iter().map(|one| restore(&one.id, &one.before)).collect();
        // The writer first, so that a file it cannot read is told in its own words and not as a change.
        apply(now, &changes).map_err(Refused::Unwritable)?;
        for one in together {
            if read(now, &one.id).as_ref() != Some(&one.now) {
                return Err(Refused::ChangedSince(one.id.clone()));
            }
        }
        Ok(changes)
    }
}

/// The change that makes the file say `to` for `id`: a key that was not there is taken out, and for a project it is the project's own value that goes.
fn restore(id: &SettingId, to: &Option<Setting>) -> Change {
    let (table, key) = (id.table, id.key);
    match (&id.scope, to) {
        (Scope::General, Some(value)) => Change::Set { table, key, value: value.clone() },
        (Scope::General, None) => Change::Unset { table, key },
        (Scope::Project(folder), Some(value)) => Change::SetForProject { folder: folder.clone(), table, key, value: value.clone() },
        (Scope::Project(folder), None) => Change::ResetForProject { folder: folder.clone(), table, key },
    }
}

/// What `text` says for `id`: `Some(None)` where it says nothing of it, `Some(Some(value))` where it says a plain value, and `None` where it is not TOML
/// or says something that is no plain value (a table, a date, a list of other things than words). The place is found as the writer finds it: a table
/// that is there is the one, however it is spelled (a header, dotted keys or an inline table).
fn read(text: &str, id: &SettingId) -> Option<Option<Setting>> {
    let doc: DocumentMut = text.parse().ok()?;
    let mut place: &dyn TableLike = doc.as_table();
    let mut path: Vec<&str> = Vec::new();
    if let Scope::Project(folder) = &id.scope {
        path.extend(["projects", folder.as_str()]);
    }
    if !id.table.is_empty() {
        path.push(id.table);
    }
    for step in path {
        match place.get(step) {
            None => return Some(None),
            Some(item) => place = item.as_table_like()?,
        }
    }
    match place.get(id.key) {
        None => Some(None),
        Some(item) => plain(item).map(Some),
    }
}

/// The plain value of an item of the file, when it is one.
fn plain(item: &Item) -> Option<Setting> {
    let value = item.as_value()?;
    value
        .as_bool()
        .map(Setting::Bool)
        .or_else(|| value.as_integer().map(Setting::Int))
        .or_else(|| value.as_float().map(Setting::Float))
        .or_else(|| value.as_str().map(|text| Setting::Text(text.to_string())))
        .or_else(|| {
            let words = value.as_array()?;
            words.iter().map(|word| word.as_str().map(str::to_string)).collect::<Option<Vec<String>>>().map(Setting::List)
        })
}

/// Whether two texts of the settings file read as the same config. A key that the program settles where the file leaves it out (`tab_words`) reads as what it
/// settles to, as the Reset of a row weighs it (`row_reset`). A text that cannot be read as a config is no match for anything.
fn reads_alike(one: &str, other: &str) -> bool {
    let config_of = |text: &str| {
        let (config, _) = Config::parse_keeping_the_good_keys(text).ok()?;
        Some(Config { tab_words: Some(config.tab_words()), ..config })
    };
    matches!((config_of(one), config_of(other)), (Some(one), Some(other)) if one == other)
}
