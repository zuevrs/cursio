//! `require`: the one way a plugin's code reaches a file, and it reaches only the `.luau` files of the plugin's own folder.
//!
//! A module is named as the folder's path to the file with no extension, `lib/cards` for `lib/cards.luau`: letters, digits, `-` and `_` in each part, parts joined by `/`.
//! There is no `..`, no leading `/`, no drive and no dot in a name, so a name cannot say a place outside the folder. The file it finds is resolved through every link
//! (`canonicalize`) and is used only if the result is still inside the folder, is a plain file and is still named `*.luau`: a link that points out of the folder, or to a
//! file of another kind, is refused. The text is read up to `Limits::source_bytes` and loaded as text only: a file that starts like compiled bytecode, which the engine
//! does not check, is refused by the load. A module runs once and what it returns is kept; a module that asks for one that is still loading is an error that names the way round.
//!
//! The files are looked for in a `Source`: the folder as it is on the disk at the moment a module is asked for, or a `Bundle` that holds what was read from it once. The window starts every plugin
//! from a bundle (b2711), so the code that runs is the code that the approval was judged against and a file that is written after is never what a `require` finds.

use std::cell::RefCell;
use std::collections::HashMap;
use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;

use mlua::chunk::ChunkMode;
use mlua::{Error, Function, Lua, Value};

use super::{Shared, locked};
use crate::plugin_host::luau_files::Bundle;

/// The longest name of a module and of one part of it.
const MOST_NAME: usize = 200;
const MOST_PART: usize = 64;

/// The plugin's folder, resolved once, and what may be read from it.
pub(super) struct Folder {
    root: PathBuf,
    most_bytes: usize,
}

/// A module that was found: the file it resolved to, and the folder's path to that file, which is its name in errors, in the list of loaded files and in the table of
/// modules that have run (so two names that reach one file are one module).
pub(super) struct Found {
    real: PathBuf,
    shown: String,
}

/// Whether `name` is a module name, and if not, why not.
pub(super) fn check_name(name: &str) -> Result<(), String> {
    if name.is_empty() || name.len() > MOST_NAME {
        return Err(format!("a module name has 1 to {MOST_NAME} characters"));
    }
    for part in name.split('/') {
        let fine = !part.is_empty() && part.len() <= MOST_PART && part.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
        if !fine {
            return Err(format!(
                "{} is not a module name: it is the path to a file of the plugin's folder with no extension (lib/cards), made of letters, digits, - and _",
                crate::graphemes::head(name, 60)
            ));
        }
    }
    Ok(())
}

impl Folder {
    pub(super) fn open(path: &Path, most_bytes: usize) -> Result<Folder, String> {
        let root = std::fs::canonicalize(path).map_err(|error| format!("the plugin's folder cannot be opened: {}", crate::io_words::why_at(path, &error)))?;
        if !root.is_dir() {
            return Err("the plugin's folder is not a folder".to_string());
        }
        Ok(Folder { root, most_bytes })
    }

    pub(super) fn find(&self, name: &str) -> Result<Found, String> {
        check_name(name)?;
        let mut path = self.root.clone();
        path.extend(name.split('/'));
        path.set_extension("luau");
        let real = std::fs::canonicalize(&path).map_err(|_| format!("no module {name}: there is no {name}.luau in the plugin's folder"))?;
        let Ok(inside) = real.strip_prefix(&self.root) else {
            return Err(format!("module {name} is outside the plugin's folder"));
        };
        if real.extension().and_then(|extension| extension.to_str()) != Some("luau") {
            return Err(format!("module {name} is not a .luau file"));
        }
        let shown = inside.components().map(|part| part.as_os_str().to_string_lossy().into_owned()).collect::<Vec<_>>().join("/");
        Ok(Found { real, shown })
    }

    pub(super) fn read(&self, found: &Found) -> Result<Vec<u8>, String> {
        let shown = &found.shown;
        // Looked at before it is opened: opening a pipe would wait for someone to write to it.
        let plain = std::fs::metadata(&found.real).map(|meta| meta.is_file()).unwrap_or(false);
        if !plain {
            return Err(format!("{shown} is not a file"));
        }
        let unread = |error: std::io::Error| format!("{shown} cannot be read: {}", crate::io_words::why_at(&found.real, &error));
        let file = File::open(&found.real).map_err(unread)?;
        let mut bytes = Vec::new();
        file.take(self.most_bytes as u64 + 1).read_to_end(&mut bytes).map_err(unread)?;
        if bytes.len() > self.most_bytes {
            return Err(format!("{shown} is larger than {} bytes", self.most_bytes));
        }
        Ok(bytes)
    }
}

/// Where `require` finds its files: the plugin's folder as it is on the disk when a module is asked for, or the files of a `Bundle`, which were read once and are never read again. A
/// window starts every plugin from a bundle, so that the code that runs is the code that its approval was judged against (b2711); a name is checked and a refusal is worded the same
/// for both, so a module that loads from one loads from the other.
pub(super) enum Source {
    Folder(Folder),
    Bundle { bundle: Arc<Bundle>, most_bytes: usize },
}

impl Source {
    pub(super) fn find(&self, name: &str) -> Result<Found, String> {
        match self {
            Source::Folder(folder) => folder.find(name),
            Source::Bundle { bundle, .. } => {
                check_name(name)?;
                let shown = format!("{name}.luau");
                if let Some(why) = bundle.refusal(&shown) {
                    return Err(format!("module {name} {why}"));
                }
                if bundle.file(&shown).is_none() {
                    return Err(format!("no module {name}: there is no {name}.luau in the plugin's folder"));
                }
                Ok(Found { real: PathBuf::new(), shown })
            }
        }
    }

    pub(super) fn read(&self, found: &Found) -> Result<Vec<u8>, String> {
        match self {
            Source::Folder(folder) => folder.read(found),
            Source::Bundle { bundle, most_bytes } => {
                let shown = &found.shown;
                let bytes = bundle.file(shown).ok_or_else(|| format!("{shown} is not a file"))?;
                if bytes.len() > *most_bytes {
                    return Err(format!("{shown} is larger than {most_bytes} bytes"));
                }
                Ok(bytes.to_vec())
            }
        }
    }
}

/// Puts `require` into the globals and returns it. Modules that have run are kept in a table of the VM's own, by the file they came from.
pub(super) fn install(lua: &Lua, source: Source, shared: Arc<Shared>) -> mlua::Result<Function> {
    let kept = lua.create_table()?;
    let running: Rc<RefCell<Vec<String>>> = Rc::new(RefCell::new(Vec::new()));
    // The file each name has reached: a module that is asked for again is answered from `kept`, and the disk is not looked at a second time.
    let reached: RefCell<HashMap<String, String>> = RefCell::new(HashMap::new());
    let require = lua.create_function(move |lua, name: String| {
        if let Some(shown) = reached.borrow().get(&name) {
            let earlier: Value = kept.raw_get(shown.as_str())?;
            if !earlier.is_nil() {
                return Ok(earlier);
            }
        }
        let found = source.find(&name).map_err(Error::runtime)?;
        reached.borrow_mut().insert(name.clone(), found.shown.clone());
        let earlier: Value = kept.raw_get(found.shown.as_str())?;
        if !earlier.is_nil() {
            return Ok(earlier);
        }
        if running.borrow().contains(&found.shown) {
            let way = running.borrow().iter().cloned().chain([found.shown.clone()]).collect::<Vec<_>>().join(" -> ");
            return Err(Error::runtime(format!("module {name} requires itself: {way}")));
        }
        let text = source.read(&found).map_err(Error::runtime)?;
        locked(&shared.modules).push(found.shown.clone());
        running.borrow_mut().push(found.shown.clone());
        let ran = lua.load(text).set_name(format!("={}", found.shown)).set_mode(ChunkMode::Text).call::<Value>(());
        running.borrow_mut().pop();
        let value = match ran? {
            Value::Nil => Value::Boolean(true),
            value => value,
        };
        kept.raw_set(found.shown.as_str(), value.clone())?;
        Ok(value)
    })?;
    lua.globals().raw_set("require", require.clone())?;
    Ok(require)
}
