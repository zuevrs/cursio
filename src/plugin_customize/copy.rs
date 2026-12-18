//! The copy itself: its own folder under its own id, made of the original's files and of nothing that the original was given.
//!
//! What goes with a copy is files, and only what a plugin's folder holds: not its approval, its turn-on, its settings or what it stored (they are kept elsewhere and are not read), not a file that
//! may hold a secret, not a tool's own folder (`.git`), not what a build made, and not a link (a link inside a copy could lead an agent's edit back to the original, or out of the folder).
//! The copy is made beside its place, in a folder that no round of the host looks at, looked over as an install looks over a folder, and only then put where plugins are.

use super::Places;
use crate::plugin_host;
use crate::plugin_install::{MAX_SINGLE_FILE_BYTES, MAX_TOTAL_BYTES};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use toml_edit::{DocumentMut, Value};

/// The most files, folders and links that a copy takes: what an install takes of a folder.
const MOST_ENTRIES: usize = 50_000;
/// How deep the folders of the original may stand.
const MOST_DEPTH: usize = 32;
/// The most copies of one plugin.
const MOST_COPIES: usize = 99;
/// The most letters of a plugin's id.
const MOST_ID: usize = 40;
/// What the name of a folder that a copy is made in begins with, and so what is told from a folder of a plugin: it begins with a dot, as no id does.
const STAGE: &str = ".customize-";

static STAGING_SEQ: AtomicU64 = AtomicU64::new(1);

/// What a copy left out of the folder, in all and by the first of them (a path below the folder): the line that tells the person says how many and which.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Left {
    pub count: usize,
    pub first: Option<String>,
}

impl Left {
    fn add(&mut self, rel: &Path) {
        self.count += 1;
        if self.first.is_none() {
            self.first = Some(rel.display().to_string());
        }
    }
}

/// A copy that was made.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Copied {
    /// Its id, which is its folder's name.
    pub id: String,
    /// What the list of plugins calls it.
    pub name: String,
    pub dir: PathBuf,
    pub left_out: Left,
}

/// The id of a copy of `from`, and which of its copies it is: `from-copy` (1), then `from-copy-2` and so on, the first that nothing stands under (`taken`). An id keeps to what an install takes
/// (`a-z`, `0-9` and `-`), so a `_` of the original is a `-` here, and an id that is long is cut short for the ending to fit.
pub(crate) fn copy_id(from: &str, taken: &dyn Fn(&str) -> bool) -> Result<(String, usize), String> {
    let stem: String = from.chars().map(|letter| if letter == '_' { '-' } else { letter.to_ascii_lowercase() }).collect();
    for number in 1..=MOST_COPIES {
        let ending = if number == 1 { "-copy".to_string() } else { format!("-copy-{number}") };
        let stem = crate::graphemes::head(&stem, MOST_ID - ending.len()).trim_end_matches('-');
        let id = format!("{stem}{ending}");
        if plugin_host::is_valid_plugin_id(&id) && !taken(&id) {
            return Ok((id, number));
        }
    }
    Err(format!("there are already {MOST_COPIES} copies of {from}: take some away first"))
}

/// What the list of plugins calls the `number`th copy of a plugin that is called `name`.
pub(crate) fn copy_name(name: &str, number: usize) -> String {
    let ending = if number <= 1 { " (copy)".to_string() } else { format!(" (copy {number})") };
    let room = plugin_host::MAX_NAME_LETTERS.saturating_sub(ending.chars().count());
    format!("{}{ending}", crate::graphemes::head(name, room))
}

/// Why a file or folder named `name` is not copied, as a word that means: what may hold a secret, a tool's own folder, what a build or an editor made. The folder `inside` it stands in says
/// whether `target` is a build's (beside a `Cargo.toml`) or a plugin's own folder of that name.
fn is_left_behind(name: &str, is_dir: bool, inside: &Path) -> bool {
    let lower = name.to_ascii_lowercase();
    if is_dir {
        return matches!(lower.as_str(), ".git" | ".hg" | ".svn" | ".ssh" | ".aws" | ".gnupg" | ".cursor" | ".claude" | "__pycache__")
            || (lower == "target" && inside.join("Cargo.toml").is_file());
    }
    if matches!(
        lower.as_str(),
        ".env" | ".envrc" | ".netrc" | ".npmrc" | ".pypirc" | ".git-credentials" | "auth.json" | ".ds_store" | "thumbs.db" | "desktop.ini" | "id_rsa" | "id_dsa" | "id_ecdsa" | "id_ed25519"
    ) || lower.starts_with(".env.")
    {
        return true;
    }
    let extension = Path::new(&lower).extension().and_then(|extension| extension.to_str()).unwrap_or("");
    if matches!(extension, "pem" | "key" | "p12" | "pfx" | "jks" | "keystore" | "kdbx" | "pyc" | "pyo" | "swp" | "swo") {
        return true;
    }
    // A file named for a secret is data, unless it is code (`token_scanner.py` is a plugin's own source).
    let is_code = matches!(extension, "py" | "js" | "mjs" | "cjs" | "ts" | "luau" | "lua" | "rs" | "sh" | "rb" | "go" | "md");
    !is_code && ["token", "secret", "credential", "password", "passwd", "apikey", "api_key", "api-key"].iter().any(|word| lower.contains(word))
}

/// What a copy has taken so far.
#[derive(Default)]
struct Taken {
    bytes: u64,
    entries: usize,
    left_out: Left,
}

/// Copies the files of `from` into `to`, which is a folder that is new. A link is not followed and is not made again (it is left out and counted), and what `is_left_behind` names is left out too.
fn copy_folder(from: &Path, to: &Path, root: &Path, depth: usize, taken: &mut Taken) -> Result<(), String> {
    if depth > MOST_DEPTH {
        return Err(format!("its folders stand more than {MOST_DEPTH} deep"));
    }
    fs::create_dir_all(to).map_err(|error| format!("create {}: {}", to.display(), crate::io_words::why(&error)))?;
    let mut entries = fs::read_dir(from)
        .and_then(|entries| entries.collect::<Result<Vec<_>, _>>())
        .map_err(|error| format!("read {}: {}", from.display(), crate::io_words::why(&error)))?;
    entries.sort_by_key(|entry| entry.file_name());
    for entry in entries {
        let name = entry.file_name();
        let path = entry.path();
        let rel = path.strip_prefix(root).unwrap_or(&path).to_path_buf();
        let meta = fs::symlink_metadata(&path).map_err(|error| format!("look at {}: {}", rel.display(), crate::io_words::why(&error)))?;
        let kind = meta.file_type();
        if kind.is_symlink() || is_left_behind(&name.to_string_lossy(), kind.is_dir(), from) || !(kind.is_dir() || kind.is_file()) {
            taken.left_out.add(&rel);
            continue;
        }
        taken.entries += 1;
        if taken.entries > MOST_ENTRIES {
            return Err(format!("it holds more than {MOST_ENTRIES} files and folders"));
        }
        if kind.is_dir() {
            copy_folder(&path, &to.join(&name), root, depth + 1, taken)?;
            continue;
        }
        if meta.len() > MAX_SINGLE_FILE_BYTES {
            return Err(format!("the file `{}` is {} MiB (at most {} MiB are copied)", rel.display(), meta.len() / (1024 * 1024), MAX_SINGLE_FILE_BYTES / (1024 * 1024)));
        }
        taken.bytes = taken.bytes.saturating_add(meta.len());
        if taken.bytes > MAX_TOTAL_BYTES {
            return Err(format!("it is more than {} MiB in all", MAX_TOTAL_BYTES / (1024 * 1024)));
        }
        fs::copy(&path, to.join(&name)).map_err(|error| format!("copy {}: {}", rel.display(), crate::io_words::why(&error)))?;
    }
    Ok(())
}

/// A text with its `id` and `name` set to these, whatever else it says left as it is (the comments, the order, the spacing).
pub(crate) fn renamed(text: &str, id: &str, name: &str) -> Result<String, String> {
    let mut document: DocumentMut = text.parse().map_err(|error| format!("plugin.toml cannot be read: {error}"))?;
    for (key, word) in [("id", id), ("name", name)] {
        match document.get_mut(key).and_then(|item| item.as_value_mut()) {
            Some(value) => {
                let decor = value.decor().clone();
                *value = Value::from(word);
                *value.decor_mut() = decor;
            }
            None => document[key] = toml_edit::value(word),
        }
    }
    Ok(document.to_string())
}

/// The folder that a copy is made in before it is put where plugins are: beside that place, so that it is moved there in one step, and under a name that begins with a dot, so that nothing
/// takes it for a plugin while it is made or if it is left (`discover_plugins` leaves such a name out).
pub(crate) fn staging_in(plugins_dir: &Path) -> PathBuf {
    let seq = STAGING_SEQ.fetch_add(1, Ordering::Relaxed);
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|since| since.as_millis()).unwrap_or(0);
    plugins_dir.join(format!("{STAGE}{}-{now}-{seq}", std::process::id()))
}

/// Takes away the folders of copies that were begun and not finished by a program that is not running any more (it was stopped, or it fell). What a running program is making is left alone.
pub(crate) fn tidy_unfinished(plugins_dir: &Path) {
    let Ok(entries) = fs::read_dir(plugins_dir) else { return };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let Some(rest) = name.strip_prefix(STAGE) else { continue };
        let Some(process) = rest.split('-').next().and_then(|digits| digits.parse::<u32>().ok()) else { continue };
        if process != std::process::id() && !crate::atomic_file::is_running(process) && entry.file_type().is_ok_and(|kind| kind.is_dir()) {
            let _ = fs::remove_dir_all(entry.path());
        }
    }
}

/// Makes a personal copy of the plugin `from_id` whose folder is `original`: its own folder in the person's plugins, under an id that nothing stands under, with that id and a name that says it is a
/// copy. The original is only read. Nothing is written to the approvals, the settings file or the folder of stored data, so the copy starts as any plugin that was just put there does: off, and
/// asking for a review before anything of it runs. A copy that is not a whole plugin (a manifest that does not read, a folder too big) is not made, and no folder of it is left.
pub(crate) fn make(original: &Path, from_id: &str, places: &Places) -> Result<Copied, String> {
    fs::create_dir_all(&places.plugins_dir).map_err(|error| format!("create {}: {}", places.plugins_dir.display(), crate::io_words::why(&error)))?;
    tidy_unfinished(&places.plugins_dir);
    let from = crate::os_fs::canonical(original).map_err(|error| format!("{from_id} cannot be read: {}", crate::io_words::why(&error)))?;
    // A copy made inside the folder that it is made of would go on for ever.
    if crate::os_fs::canonical(&places.plugins_dir).is_ok_and(|plugins| plugins.starts_with(&from)) {
        return Err("that folder holds the place where plugins are kept".to_string());
    }
    let text = crate::os_fs::read_text(&from.join("plugin.toml")).map_err(|error| format!("{from_id} cannot be copied: plugin.toml cannot be read ({})", crate::io_words::why(&error)))?;
    let manifest = plugin_host::parse_manifest(&text, from_id).map_err(|why| format!("{from_id} cannot be copied: {why}"))?;
    let (id, number) = copy_id(from_id, &|id| places.is_taken(id))?;
    let name = copy_name(&manifest.name, number);
    let stage = staging_in(&places.plugins_dir);
    let made = (|| -> Result<Left, String> {
        let mut taken = Taken::default();
        copy_folder(&from, &stage, &from, 0, &mut taken)?;
        let manifest_file = stage.join("plugin.toml");
        let own = renamed(&text, &id, &name)?;
        crate::atomic_file::write(&manifest_file, own.as_bytes(), crate::atomic_file::Mode::Usual)
            .map_err(|error| format!("write {}: {}", manifest_file.display(), crate::io_words::why(&error)))?;
        plugin_host_validate(&stage, &id)?;
        Ok(taken.left_out)
    })();
    let left_out = match made {
        Ok(left_out) => left_out,
        Err(why) => {
            let _ = fs::remove_dir_all(&stage);
            return Err(format!("{from_id} cannot be copied: {why}"));
        }
    };
    let dir = places.plugins_dir.join(&id);
    // Whatever stands there now (made by another window since the id was chosen) is not replaced.
    if fs::symlink_metadata(&dir).is_ok() {
        let _ = fs::remove_dir_all(&stage);
        return Err(format!("{id} is already there"));
    }
    if let Err(error) = crate::os_fs::rename_over(&stage, &dir) {
        let _ = fs::remove_dir_all(&stage);
        return Err(format!("put the copy in {}: {}", dir.display(), crate::io_words::why(&error)));
    }
    Ok(Copied { id, name, dir, left_out })
}

/// The look that an install gives a folder before it is let in: no way out of the folder, the caps, a manifest that reads and an id that is the folder's.
pub(crate) fn plugin_host_validate(stage: &Path, id: &str) -> Result<(), String> {
    crate::plugin_install::validate_staged_plugin(stage, Some(id), MAX_TOTAL_BYTES, MAX_SINGLE_FILE_BYTES).map(|_| ())
}
