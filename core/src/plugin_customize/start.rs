//! The first step of changing a plugin with an agent, and of making a new look from the template: all that is done on disk before the person is handed a draft that waits, unsent, in a composer.
//! A change makes the copy (`copy`), keeps its note (`record`) and writes the draft for it (`prompt`); a new look is the template of `cursio plugin new ID --luau` under the first id that is free.
//! If the note cannot be saved, remove the new copy and tell the person if anything remains.

use super::Places;
use super::copy::{self, Left};
use super::prompt::{self, Source};
use super::record::{self, Session};
use crate::plugin_host;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

#[cfg(all(test, windows))]
#[path = "copy_locks_tests.rs"]
mod copy_locks_tests;

/// The most looks that one folder of plugins may hold under the first free name.
const MOST_LOOKS: usize = 99;

/// A plugin that stands ready for an agent, and the words that wait for the person.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Started {
    /// The id of the plugin that the agent is to work on, which is its folder's name.
    pub id: String,
    /// What the list of plugins calls it.
    pub name: String,
    pub dir: PathBuf,
    /// The unsent line for the composer: it points at `dir` and ends where the person's own words begin.
    pub draft: String,
    /// What the copy left behind (links, secrets, build output): nothing for a new look.
    pub left_out: Left,
}

/// The seconds since 1970, for the note of a copy.
fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |since| since.as_secs())
}

/// A scanner can briefly deny deletion on Windows. Only retry during this call, since the person may edit the copy afterwards.
fn undo_copy(copied: &copy::Copied, why: String) -> String {
    let began = Instant::now();
    loop {
        let error = match std::fs::remove_dir_all(&copied.dir) {
            Ok(()) => return why,
            Err(error) if error.kind() == ErrorKind::NotFound => return why,
            Err(error) => error,
        };
        let held = error.kind() == ErrorKind::PermissionDenied || matches!(error.raw_os_error(), Some(32 | 33));
        if cfg!(windows) && held && !crate::os_fs::is_far(&copied.dir) && began.elapsed() < Duration::from_secs(1) {
            std::thread::sleep(Duration::from_millis(10));
            continue;
        }
        return format!("{why}. Could not remove the copy {} from your plugins: {}", copied.id, crate::io_words::why(&error));
    }
}

/// A copy of the plugin `from`, whose folder is `original` and whose name is `original_name`, is made for an agent to change. Its note keeps `background`, the person's choice of the Thread's
/// background as the file spells it, for Return to original. The original is not touched, whatever happens.
pub fn change(places: &Places, original: &Path, from: &str, original_name: &str, background: &str) -> Result<Started, String> {
    let copied = copy::make(original, from, places)?;
    let session = Session { copy: copied.id.clone(), from: from.to_string(), background: background.to_string(), made: now() };
    if let Err(why) = record::save(&places.data_dir, &session) {
        return Err(undo_copy(&copied, why));
    }
    let source = plugin_host::discover_one(&copied.id, &copied.dir).manifest.ok().map_or(Source::Scenes, |manifest| prompt::source_of(&manifest, &copied.dir));
    let draft = prompt::prompt(&copied.name, &copied.dir, original_name, &source, &copied.left_out);
    Ok(Started { id: copied.id, name: copied.name, dir: copied.dir, draft, left_out: copied.left_out })
}

/// A new look: the template of `cursio plugin new ID --luau` under the first of `my-look`, `my-look-2` and so on that nothing stands under.
pub fn new_look(places: &Places) -> Result<Started, String> {
    for number in 1..=MOST_LOOKS {
        let id = if number == 1 { "my-look".to_string() } else { format!("my-look-{number}") };
        if places.is_taken(&id) {
            continue;
        }
        match crate::plugin_scaffold_visual::scaffold_luau_in(&places.plugins_dir, &id, None) {
            Ok(dir) => {
                let name = crate::plugin_scaffold::title_from_id(&id);
                let draft = prompt::new_look(&name, &dir);
                return Ok(Started { id, name, dir, draft, left_out: Left::default() });
            }
            // Another start took the id between the look and the claim: the next one is tried.
            Err(why) if why.contains("already exists") => continue,
            Err(why) => return Err(why),
        }
    }
    Err(format!("there are already {MOST_LOOKS} looks of that name: take some away first"))
}
