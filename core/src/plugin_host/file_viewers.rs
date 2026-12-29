//! What `[[file_viewers]]` of `plugin.toml` may say: the files that a plugin of Luau code draws when the person opens one with it (`Open with TITLE`).
//!
//! A viewer is DATA in the manifest and CODE in the plugin: the manifest names the files it is for, and the plugin's function `view_ID` draws one of them as a document of the nodes that a panel may
//! hold (`ui.*`). It is offered only in a menu, beside the file's own `Open`: no viewer becomes the way a file opens by itself, and a file that has no viewer, or whose viewer is off, opens as it always did.
//! Which files a viewer is for is said by their ending (`extensions`, in lower case, without the dot: `csv`) and by their exact name (`filenames`, case and all: `Dockerfile`), and by nothing else, so that
//! a viewer is for a kind of file and never for a folder, a path or a pattern. The pair of the plugin's id and the viewer's `id` is its identity (`Provider`): a title, an order or another viewer
//! that stands beside it changes nothing of it, which is what a menu, a script and the peek name it by.
//!
//! Where two or more viewers are for one file the order of the lines is fixed (`offers_for`): the viewers that name the file's exact name come before those that name its ending, and then the plugins' ids
//! and the viewers' ids go in the order of the alphabet, whatever order the plugins were found in. A window shows twelve lines at most (`MAX_SHOWN_CONTROLS`, as the other plugin menus do).
//!
//! A plugin that has the table names, in `engines.cursio`, the Cursio that first reads it (`FILE_VIEWERS_SINCE`), declares the word `file_viewers` in `capabilities` (the one that lets it be given a file: the
//! grant is `viewer_grant`), and is of kind `luau`: a viewer is code that the window runs, and a plugin that is a program is never given the person's file to draw. A Cursio that does not know the table would
//! ignore it and offer nothing, so its turn-on refuses the plugin by the lowest build the manifest names (`needs::turn_on_refusal`), and this one refuses a manifest that has the table and does not name that build.
//! What the manifest says is checked here in the words of its other tables (`line N: ...`).

use super::*;
use crate::plugin_proto::{FILE_VIEWERS_SINCE, MAX_SHOWN_CONTROLS, PluginFileViewerSpec, PluginSummary};

/// The word of `capabilities` that lets a plugin be given the file that the person opens with one of its viewers, and be offered for it. Cursio keeps it (`needs::ENFORCED_WORDS`).
pub const PERMISSION: &str = "file_viewers";

/// The most viewers that one plugin may declare, and the most endings and exact names of one viewer (each list by itself).
pub const MAX_VIEWERS: usize = 8;
pub const MAX_KEYS: usize = 16;
/// The longest ending, in bytes, and the longest exact name, in bytes (the longest name that a folder holds, 255, is not what a plugin names).
pub const MAX_ENDING_BYTES: usize = 16;
pub const MAX_NAME_BYTES: usize = 96;
/// The longest id of a viewer, in bytes, and the longest title, in letters.
pub const MAX_ID_BYTES: usize = 32;
pub const MAX_TITLE_LETTERS: usize = 40;

/// The identity of a viewer: the plugin's id and the viewer's `id`. It does not change with the title, the order of the manifest, the other viewers or the file that is opened.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Provider {
    pub plugin: String,
    pub viewer: String,
}

impl Provider {
    /// The function of the plugin's code that draws a file for this viewer: `view_` and its id.
    pub fn function(&self) -> String {
        function_of(&self.viewer)
    }
}

/// The function that draws a file for the viewer `viewer`: `view_ID`. The id is made of the letters that a name of Luau is made of, so no other name is ever made of it.
pub fn function_of(viewer: &str) -> String {
    format!("view_{viewer}")
}

/// How a file came to be for a viewer. The order is the order of the lines: what names the file itself is nearer to it than what names its kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Matched {
    /// The viewer names the exact name of the file.
    Name,
    /// The viewer names the file's ending.
    Ending,
}

/// A viewer that a file is offered to: a line of the file's menu.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Offer {
    pub provider: Provider,
    /// The name that the person knows the plugin by.
    pub plugin_name: String,
    pub title: String,
    pub matched: Matched,
}

/// Whether `id` is a plain id for a viewer: lower-case letters, digits and `_` from a letter, at most `MAX_ID_BYTES` long.
pub fn is_viewer_id(id: &str) -> bool {
    let bytes = id.as_bytes();
    !bytes.is_empty()
        && bytes.len() <= MAX_ID_BYTES
        && bytes[0].is_ascii_lowercase()
        && bytes.iter().all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || *byte == b'_')
}

/// Whether `ending` is a plain ending: lower-case letters and digits with `_`, `-` and `+` among them, with no dot, at most `MAX_ENDING_BYTES` long.
fn is_ending(ending: &str) -> bool {
    let bytes = ending.as_bytes();
    !bytes.is_empty() && bytes.len() <= MAX_ENDING_BYTES && bytes.iter().all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || matches!(byte, b'_' | b'-' | b'+'))
}

/// Whether `name` is the name of a file: at most `MAX_NAME_BYTES` long, no folder in it, no control character and no blank at its ends, and not `.` or `..`.
fn is_file_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= MAX_NAME_BYTES
        && name == name.trim()
        && name != "."
        && name != ".."
        && !name.chars().any(|ch| ch.is_control() || matches!(ch, '/' | '\\') || crate::graphemes::is_unseen(ch))
}

/// Whether `title` is plain words for a line of a menu: one to `MAX_TITLE_LETTERS` letters once the blanks at its ends are taken off, with no control character and no mark that shows nothing in it.
fn is_title(title: &str) -> bool {
    let title = title.trim();
    (1..=MAX_TITLE_LETTERS).contains(&title.chars().count()) && !title.chars().any(|ch| ch.is_control() || crate::graphemes::is_unseen(ch))
}

/// What a manifest that has `[[file_viewers]]` may say, and a manifest that has none is not looked at: the plugin is of kind `luau`, declares `file_viewers`, names the Cursio that reads the table, has at most
/// `MAX_VIEWERS` of them, and each has a plain id that no other of its plugin has, plain words for a title and at least one ending or exact name, each plain and said once.
pub(super) fn check(manifest: &PluginManifest, raw: &str) -> Result<(), String> {
    let viewers = &manifest.file_viewers;
    if viewers.is_empty() {
        return Ok(());
    }
    let line = line_of(raw, "[[file_viewers]]");
    if !manifest.is_luau() {
        return Err(format!("line {line}: `[[file_viewers]]` is for a plugin of kind `luau`: a viewer is code that the window runs, and a program is not given a file to draw"));
    }
    if !manifest.capabilities.iter().any(|word| word == PERMISSION) {
        return Err(format!("line {line}: `[[file_viewers]]` needs `capabilities = [\"{PERMISSION}\"]`: it is the word that lets the plugin be given the file that a person opens with it"));
    }
    let named = manifest.engines.cursio.as_deref();
    if named.is_none_or(|needs| crate::update_version::is_newer(needs, FILE_VIEWERS_SINCE)) {
        let said = named.map(|needs| format!(" (it names {})", shown(needs, 40))).unwrap_or_default();
        return Err(format!(
            "line {line}: `[[file_viewers]]` needs `engines.cursio = \"{FILE_VIEWERS_SINCE}\"` or newer: a Cursio that does not know the table would ignore it, and offer no viewer{said}"
        ));
    }
    if viewers.len() > MAX_VIEWERS {
        return Err(format!("line {line}: plugin declares {} file viewers (at most {MAX_VIEWERS} allowed)", viewers.len()));
    }
    let mut seen = HashSet::new();
    for viewer in viewers {
        check_one(viewer, raw)?;
        if !seen.insert(viewer.id.as_str()) {
            return Err(format!("line {}: duplicate file viewer id `{}`", line_of(raw, &viewer.id), shown(&viewer.id, 40)));
        }
    }
    Ok(())
}

/// One viewer of the manifest: the words of its id, its title and the files it is for.
fn check_one(viewer: &PluginFileViewerSpec, raw: &str) -> Result<(), String> {
    let line = line_of(raw, &viewer.id);
    let id = shown(&viewer.id, 40);
    if !is_viewer_id(&viewer.id) {
        return Err(format!("line {line}: file viewer id `{id}` must be lower-case letters, digits and `_` from a letter, at most {MAX_ID_BYTES} long: its code is the function `view_ID`"));
    }
    if !is_title(&viewer.title) {
        return Err(format!("line {line}: file viewer `{id}` needs a `title` of 1 to {MAX_TITLE_LETTERS} letters with no control character: it is what `Open with` says"));
    }
    if viewer.extensions.is_empty() && viewer.filenames.is_empty() {
        return Err(format!("line {line}: file viewer `{id}` needs `extensions` (like [\"csv\"]) or `filenames` (like [\"Dockerfile\"]) to say which files it is for"));
    }
    if viewer.extensions.len() > MAX_KEYS || viewer.filenames.len() > MAX_KEYS {
        return Err(format!("line {line}: file viewer `{id}` may name at most {MAX_KEYS} endings and {MAX_KEYS} names"));
    }
    if let Some(bad) = viewer.extensions.iter().find(|ending| !is_ending(ending)) {
        return Err(format!(
            "line {line}: file viewer `{id}` has an ending that is not plain: `{}` (lower-case letters and digits with `_`, `-` and `+`, no dot, at most {MAX_ENDING_BYTES} long)",
            shown(bad, 40).escape_debug()
        ));
    }
    if let Some(bad) = viewer.filenames.iter().find(|name| !is_file_name(name)) {
        return Err(format!(
            "line {line}: file viewer `{id}` has a name that is not the name of a file: `{}` (at most {MAX_NAME_BYTES} bytes, no `/`, no control character)",
            shown(bad, 40).escape_debug()
        ));
    }
    if let Some(twice) = first_twice(&viewer.extensions).or_else(|| first_twice(&viewer.filenames)) {
        return Err(format!("line {line}: file viewer `{id}` says `{}` twice", shown(twice, 40).escape_debug()));
    }
    Ok(())
}

/// The first word that a list says a second time.
fn first_twice(words: &[String]) -> Option<&str> {
    let mut seen = HashSet::new();
    words.iter().map(String::as_str).find(|word| !seen.insert(*word))
}

/// The ending of a file's name in lower case, the way a viewer names it: what follows the last dot, with none for a name that is only a dot and its word (`.bashrc` is a name, not an ending) or that ends in a dot.
fn ending_of(name: &str) -> Option<String> {
    Path::new(name).extension().and_then(|ending| ending.to_str()).map(str::to_ascii_lowercase)
}

/// How `viewer` is for the file called `name`: by its exact name first, else by its ending, else not at all.
fn matched(viewer: &PluginFileViewerSpec, name: &str, ending: Option<&str>) -> Option<Matched> {
    if viewer.filenames.iter().any(|exact| exact == name) {
        return Some(Matched::Name);
    }
    let ending = ending?;
    viewer.extensions.iter().any(|named| named == ending).then_some(Matched::Ending)
}

/// Every viewer that the file at `path` is for, in the fixed order (exact names before endings, then the plugin's id, then the viewer's id): those of the plugins that RUN and declared `file_viewers`, and
/// no others, for the host gives a file to nobody else.
fn matching(plugins: &[PluginSummary], path: &Path) -> Vec<Offer> {
    let Some(name) = path.file_name().and_then(|name| name.to_str()) else { return Vec::new() };
    let ending = ending_of(name);
    let mut offers: Vec<Offer> = plugins
        .iter()
        .filter(|plugin| plugin.status == PluginStatus::Running && plugin.kind == PluginKind::Luau && plugin.capabilities.iter().any(|word| word == PERMISSION))
        .flat_map(|plugin| {
            let ending = ending.as_deref();
            plugin.file_viewers.iter().filter(|viewer| is_title(&viewer.title) && is_viewer_id(&viewer.id)).filter_map(move |viewer| {
                Some(Offer {
                    provider: Provider { plugin: plugin.id.clone(), viewer: viewer.id.clone() },
                    plugin_name: if plugin.name.trim().is_empty() { plugin.id.clone() } else { plugin.name.clone() },
                    title: viewer.title.trim().to_string(),
                    matched: matched(viewer, name, ending)?,
                })
            })
        })
        .collect();
    offers.sort_by(|a, b| (a.matched, &a.provider).cmp(&(b.matched, &b.provider)));
    offers
}

/// The viewers that the file at `path` is offered to: the lines of its menu, at most twelve (`MAX_SHOWN_CONTROLS`, as the other plugin menus show). The file's own `Open` is never in this list:
/// what a viewer adds stands beside it, and no viewer takes its place.
pub fn offers_for(plugins: &[PluginSummary], path: &Path) -> Vec<Offer> {
    let mut offers = matching(plugins, path);
    offers.truncate(MAX_SHOWN_CONTROLS);
    offers
}

/// Whether the plugin in `plugins` still offers the viewer `provider` for the file at `path`: it runs, declared `file_viewers`, still has that viewer and the viewer is still for that file. What a
/// menu offered a moment ago is not what is asked for when it is chosen: a plugin that has been turned off or changed since is asked nothing.
pub fn allows(plugins: &[PluginSummary], provider: &Provider, path: &Path) -> bool {
    matching(plugins, path).iter().any(|offer| &offer.provider == provider)
}
