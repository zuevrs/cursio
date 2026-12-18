//! The list of changes of a visit, by topic. They go through the writer that every save goes through (`config_edit::apply`) on text in memory, with the real
//! picks of Settings: nothing is read from a disk or written to one.

use super::*;
use crate::config::{Density, InterfaceStyle, ThemeChoice};
use crate::config_edit::Pick;

mod ledger;
mod moved_list;
mod policy;
mod undo;

/// A person's settings file in memory and the list of one visit. A save goes through the writer, and the list is told only when it went through, as Settings
/// tells it.
struct Visit {
    file: String,
    list: Changes,
}

impl Visit {
    fn opened_on(file: &str) -> Visit {
        Visit { file: file.to_string(), list: Changes::default() }
    }

    fn pick(&mut self, pick: Pick) -> Result<(), String> {
        self.save(pick.changes())
    }

    /// The save of Settings: the writer's answer, and what the list is told when it is Ok.
    fn save(&mut self, changes: Vec<Change>) -> Result<(), String> {
        let after = apply(&self.file, &changes)?;
        self.list.confirmed(&self.file, &after, &changes);
        self.file = after;
        Ok(())
    }

    /// The Undo of a row: what the list answers is saved as any save is.
    fn undo(&mut self, id: &SettingId) -> Result<(), Refused> {
        let changes = self.list.undo(id, &self.file)?;
        self.save(changes).map_err(Refused::Unwritable)
    }

    fn entry(&self, id: &SettingId) -> Option<&Entry> {
        self.list.entries().iter().find(|entry| entry.id == *id)
    }

    /// What the list says of `id`: the value it began from and the value it has now.
    fn moved(&self, id: &SettingId) -> Option<(Option<Setting>, Option<Setting>)> {
        self.entry(id).map(|entry| (entry.before.clone(), entry.now.clone()))
    }
}

fn general(table: &'static str, key: &'static str) -> SettingId {
    SettingId { scope: Scope::General, table, key }
}

fn project(folder: &str, table: &'static str, key: &'static str) -> SettingId {
    SettingId { scope: Scope::Project(folder.to_string()), table, key }
}

fn int(number: i64) -> Option<Setting> {
    Some(Setting::Int(number))
}

fn text(word: &str) -> Option<Setting> {
    Some(Setting::Text(word.to_string()))
}

fn flag(on: bool) -> Option<Setting> {
    Some(Setting::Bool(on))
}
