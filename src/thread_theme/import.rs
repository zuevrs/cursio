//! Adding a theme from a file as a plugin of its own.
//!
//! The theme is added the way a personal copy of a plugin is (`plugin_customize`): its own folder under an id that nothing stands under, made beside its place and looked over as an install looks
//! over a folder before it is put there, none of what any plugin was given (no approval, no turn-on, no settings, no stored data), so that it starts off and asks for the review that turns any plugin
//! on. Its note says that it came from a file, so that the window offers its scenes for a look before anything is on (`trial`, `verdict::judge_imported`). Nothing that stands is ever replaced: a taken
//! id is not used, the next one is. `plan` writes nothing and is all that a refusal or a "no" leaves behind; `apply` is the one call that writes, and it is made only after the person has said yes.

use super::lost;
use super::manifest;
use super::read::Checked;
use crate::atomic_file::{self, Mode};
use crate::plugin_customize::record::{self, Session};
use crate::plugin_customize::{Places, copy};
use crate::plugin_host;
use crate::plugin_scenes;
use std::fs;
use std::path::PathBuf;

/// The most themes of one name that a folder of plugins may hold under the first free id.
const MOST_NAMES: usize = 99;
/// The most letters of the part of an id that the theme's name makes: room is left for `-99`.
const MOST_STEM: usize = 30;

/// What adding a theme would do, with nothing done: the id it would have, what it holds, and what it cannot carry.
#[derive(Clone, Debug)]
pub(crate) struct Plan {
    /// The id of the plugin that would be made, which is its folder's name.
    pub id: String,
    pub name: String,
    /// Each scene as its id and its name.
    pub scenes: Vec<(String, String)>,
    pub pictures: usize,
    pub picture_bytes: u64,
    /// What the file says its maker's plugin did besides (`lost::words`).
    pub left_out: Vec<String>,
    /// Whether the id is not the one that the name makes, because something stands under that one.
    pub renamed: bool,
    checked: Checked,
}

/// A theme that was added.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Imported {
    pub id: String,
    pub dir: PathBuf,
    /// The ids of its scenes.
    pub scenes: Vec<String>,
}

/// The part of an id that a name makes: its letters and digits in lower case, anything between them one hyphen, and `theme` for a name with none (a name in another script).
fn stem_of(name: &str) -> String {
    let mut stem = String::new();
    for letter in name.chars() {
        if letter.is_ascii_alphanumeric() {
            stem.push(letter.to_ascii_lowercase());
        } else if !stem.is_empty() && !stem.ends_with('-') {
            stem.push('-');
        }
    }
    let stem = crate::graphemes::head(&stem, MOST_STEM).trim_end_matches('-');
    if stem.is_empty() {
        "theme".to_string()
    } else if crate::os_fs::names_a_device(stem) {
        // Windows keeps `con`, `nul`, `com1` and the like for devices, and `plugins\nul` is no folder there. The id is the same on every system, so a theme called `Nul` is `nul-theme` on all of them.
        format!("{stem}-theme")
    } else {
        stem.to_string()
    }
}

/// The first id from `stem`, `stem-2`, `stem-3` and so on that nothing stands under (a folder, a plugin that comes with the app, what an earlier plugin of the name stored or was approved for, a word of the
/// settings file), and whether it is not the first.
fn free_id(stem: &str, places: &Places) -> Result<(String, bool), String> {
    for number in 1..=MOST_NAMES {
        let id = if number == 1 { stem.to_string() } else { format!("{stem}-{number}") };
        if plugin_host::is_valid_plugin_id(&id) && !places.is_taken(&id) {
            return Ok((id, number > 1));
        }
    }
    Err(format!("there are already {MOST_NAMES} themes of that name: take some away first"))
}

/// What adding `checked` would do in `places`. Nothing is written.
pub(crate) fn plan(checked: Checked, places: &Places) -> Result<Plan, String> {
    let (id, renamed) = free_id(&stem_of(&checked.name), places)?;
    Ok(Plan {
        id,
        name: checked.name.clone(),
        scenes: checked.scenes.iter().map(|scene| (scene.id.clone(), scene.name.clone())).collect(),
        pictures: checked.pictures.len(),
        picture_bytes: checked.picture_bytes(),
        left_out: checked.left_out.clone(),
        renamed,
        checked,
    })
}

/// A size for a line of words.
pub(super) fn size(bytes: u64) -> String {
    if bytes >= 1 << 20 { format!("{:.1} MiB", bytes as f64 / f64::from(1 << 20)) } else { format!("{} KiB", bytes.div_ceil(1 << 10)) }
}

/// The lines that tell a person what adding the theme comes to, in the window's language: what it is, what it holds, where it goes, and what is not in it.
pub(crate) fn summary(plan: &Plan) -> Vec<String> {
    let names: Vec<&str> = plan.scenes.iter().map(|(_, name)| name.as_str()).collect();
    let mut lines = vec![
        tr_f!("Thread theme: {name}", name = plan.name.as_str()),
        tr_n!(plan.scenes.len(), "{n} scene: {names}", "{n} scenes: {names}", names = names.join(", ")),
        tr_n!(plan.pictures, "{n} picture, {size}", "{n} pictures, {size}", size = size(plan.picture_bytes)),
        tr_f!("It is added as the plugin {id}, switched off, beside your own plugins. Nothing that you have is changed.", id = plan.id.as_str()),
    ];
    if plan.renamed {
        lines.push(tr!("A plugin already stands under the first id that this name makes. It is left as it is.").to_string());
    }
    if !plan.left_out.is_empty() {
        lines.push(lost::heading());
        lines.extend(plan.left_out.iter().map(|code| format!("  {}", lost::words(code))));
    }
    lines
}

/// The seconds since 1970, for the note.
fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |since| since.as_secs())
}

/// Adds the theme of `plan` to `places`: a folder made beside the plugins and looked over (an install's look, then the window's own reading of every scene), put in place in one step, and its note
/// kept; `background` is the person's choice of the Thread's background as the file spells it, which Return to original gives back. Whatever stands is left as it is. If any step fails, nothing of the
/// theme is left: the folder that was being made goes, and so does a folder that was put in place when its note could not be kept.
pub(crate) fn apply(plan: &Plan, places: &Places, background: &str) -> Result<Imported, String> {
    fs::create_dir_all(&places.plugins_dir).map_err(|error| format!("create {}: {}", places.plugins_dir.display(), crate::io_words::why(&error)))?;
    copy::tidy_unfinished(&places.plugins_dir);
    // The id is chosen again now: another window may have taken the one that the plan found since.
    let (id, _) = free_id(&stem_of(&plan.checked.name), places)?;
    let checked = &plan.checked;
    let stage = copy::staging_in(&places.plugins_dir);
    let made = (|| -> Result<(), String> {
        fs::create_dir_all(stage.join("img")).map_err(|error| format!("create {}: {}", stage.display(), crate::io_words::why(&error)))?;
        for picture in &checked.pictures {
            let file = stage.join(&picture.name);
            atomic_file::write(&file, &picture.bytes, Mode::Usual).map_err(|error| format!("write {}: {}", file.display(), crate::io_words::why(&error)))?;
        }
        let text = manifest::render(&id, &checked.name, &checked.scenes, &checked.settings)?;
        let file = stage.join("plugin.toml");
        atomic_file::write(&file, text.as_bytes(), Mode::Usual).map_err(|error| format!("write {}: {}", file.display(), crate::io_words::why(&error)))?;
        copy::plugin_host_validate(&stage, &id)?;
        // The window reads every scene as it will when the plugin is on, and all of them must come out.
        let manifest = plugin_host::parse_manifest(&text, &id)?;
        let found = plugin_scenes::read_pack(&manifest, &stage);
        if let Some(left) = found.skipped.first() {
            return Err(format!("scene {}: {}", left.scene, left.why));
        }
        if found.scenes.len() != checked.scenes.len() {
            return Err("the window does not read all of its scenes".to_string());
        }
        Ok(())
    })();
    if let Err(why) = made {
        let _ = fs::remove_dir_all(&stage);
        return Err(format!("the theme cannot be added: {why}"));
    }
    let dir = places.plugins_dir.join(&id);
    // Whatever stands there now (made by another window since the id was chosen) is not replaced.
    if fs::symlink_metadata(&dir).is_ok() {
        let _ = fs::remove_dir_all(&stage);
        return Err(format!("{id} is already there"));
    }
    if let Err(error) = crate::os_fs::rename_over(&stage, &dir) {
        let _ = fs::remove_dir_all(&stage);
        return Err(format!("put the theme in {}: {}", dir.display(), crate::io_words::why(&error)));
    }
    let session = Session { copy: id.clone(), from: record::FROM_FILE.to_string(), background: background.to_string(), made: now() };
    if let Err(why) = record::save(&places.data_dir, &session) {
        // A theme that nothing remembers could not be told from the person's own plugin, and this call alone made it a moment ago: it goes.
        let _ = fs::remove_dir_all(&dir);
        return Err(why);
    }
    Ok(Imported { id, dir, scenes: checked.scenes.iter().map(|scene| scene.id.clone()).collect() })
}

#[cfg(test)]
#[path = "import_tests.rs"]
mod tests;
