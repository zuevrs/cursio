//! The settings of the general file that are not what the program does without them: what the search of Settings lists for `@changed`.
//!
//! Nothing is kept. The list is read from the text of the settings file each time it is asked for, so a restart gives the same list and no history of changes is held or written anywhere (the
//! list of a visit, `Changes`, is another thing: it knows what this visit did and puts it back). A setting is listed when the file says it, the value is not the one that the template of the
//! file gives it for this system (`setting_cli::entries`, the words that `cursio setting` and the docs say a default in), and the config that comes of the file is not the config that comes of the
//! file without that line (`reads_alike`, which is how the Reset of a row weighs it): a line that repeats the default, one that the reader does not take, and one that says what the program
//! settles for itself anyway are no difference. Only the preferences of `allowed` are looked at, so what an agent may do, what starts or fetches something and what reaches a credential is
//! neither listed nor told.

use super::{Scope, SettingId, allowed, plain, read, reads_alike, restore};
use crate::config_edit::{Setting, apply};
use crate::setting_cli;
use toml_edit::{Item, Value};

/// A setting that the file says and that is not what the program does without the line.
#[derive(Clone, Debug, PartialEq)]
pub(in crate::settings_ui) struct Moved {
    pub id: SettingId,
    /// What the file says.
    pub now: Setting,
    /// What the program does without the line, as the template of the file says it for this system. None where the template has no line for the setting (the reader settles it).
    pub default: Option<Setting>,
}

/// The general settings of `text` that are not at what the program does without them, in the order of `allowed::GENERAL`. A text that is not TOML says none.
pub(in crate::settings_ui) fn moved(text: &str) -> Vec<Moved> {
    let mut found = Vec::new();
    for (table, keys) in allowed::GENERAL {
        for key in *keys {
            let id = SettingId { scope: Scope::General, table: *table, key: *key };
            // A value that is no plain value (a table, a date) cannot be told in words, and a setting that cannot be told is not listed.
            let Some(Some(now)) = read(text, &id) else { continue };
            let default = default_of(table, key);
            if default.as_ref().is_some_and(|default| same(&now, default)) {
                continue;
            }
            let Ok(without) = apply(text, &[restore(&id, &None)]) else { continue };
            if reads_alike(text, &without) {
                continue;
            }
            found.push(Moved { id, now, default });
        }
    }
    found
}

/// The value that the template of the file gives a setting for this system: what `cursio setting get` says when the file leaves it out.
fn default_of(table: &str, key: &str) -> Option<Setting> {
    let entry = setting_cli::entries().iter().find(|entry| entry.table == table && entry.key == key)?;
    plain(&Item::Value(entry.default.parse::<Value>().ok()?))
}

/// Whether two values of a setting are one: a whole number and the same number with a point (`1` and `1.0`) are.
fn same(now: &Setting, default: &Setting) -> bool {
    match (now, default) {
        (Setting::Int(whole), Setting::Float(part)) | (Setting::Float(part), Setting::Int(whole)) => (*whole as f64 - part).abs() < 1e-9,
        (one, other) => one == other,
    }
}
