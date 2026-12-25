//! The folders that a person's editors list as recent, for the page of folders of the first run (`welcome_ui::folders_page`). They are asked for with ONE press, on the row that says so, and never before:
//! while the page is shown, and when it is not asked, no file of an editor is looked at, not even to see whether it is there.
//!
//! What is read is the list of folders that an editor keeps and nothing else of it:
//! - VS Code and the editors made from it (`Code`, `Code - Insiders`, `VSCodium`, `Cursor`, `Windsurf`): `User/globalStorage/storage.json`, whose lists of windows and folders are taken (`windowsState`,
//!   `openedPathsList`, `backupWorkspaces`, `profileAssociations.workspaces`). The file is parsed as JSON; the rest of it is not looked at. The editor's database of state (`state.vscdb`), where its
//!   accounts and what it remembers are kept, is never opened.
//! - The JetBrains editors: `options/recentProjects.xml` in the folder of each product (`IntelliJIdea2024.1`, `PyCharm2024.1`, ...): the keys of its map of projects and the values of its older list.
//!   The other files of those folders (the settings, the keys and the logins of the IDE) are never listed, much less read.
//! A list that is not text, is not a plain file (a link, a pipe), is larger than a few megabytes or is not what its editor writes gives no folder, and says nothing.
//!
//! What a list names is only text, and text from a disk: a folder is offered when it is spelled from the root, is a folder that exists on a disk of this computer (a share, a device and a mount that is
//! not local are left alone, and one that does not answer in a moment is not waited for), is not the home folder or the root of a disk, and is not on the page or in the list already, which two
//! spellings of one place are not (`real_spelling`). Nothing is written, no folder is opened or looked into, and nothing is trusted: a row is a place to start in, and what starts there is what the
//! page's own steps say.

use crate::welcome::folders::{Folder, real_spelling};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// How many folders the editors add to the page at most.
pub const MOST: usize = 5;

/// The most of a list that is read: the list of an editor is a few kilobytes of text.
const MOST_BYTES: u64 = 4 << 20;

/// How many folders of products a JetBrains data folder is looked through: one for each product and version that was installed, the newest first.
const MOST_PRODUCTS: usize = 12;

/// How long the folders that the lists name are asked about, in all: a share that is gone holds whoever asks it for half a minute, and the page does not wait for that.
const ASKED_WITHIN: Duration = Duration::from_secs(2);

/// An editor whose list of recent folders is read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Editor {
    VsCode,
    VsCodeInsiders,
    VsCodium,
    Cursor,
    Windsurf,
    JetBrains,
}

impl Editor {
    /// The editors in the order that their folders are listed.
    pub const ALL: [Editor; 6] = [Editor::VsCode, Editor::VsCodeInsiders, Editor::VsCodium, Editor::Cursor, Editor::Windsurf, Editor::JetBrains];

    /// The name that the editor goes by, which is what a row says of where the folder was found: the name that the table of editors gives it (`editor::Editor`), and the maker's name for the family
    /// of editors that the table lists one by one.
    pub fn name(self) -> &'static str {
        use crate::editor::Editor as Known;
        match self {
            Editor::VsCode => Known::VsCode.name(),
            Editor::VsCodeInsiders => Known::VsCodeInsiders.name(),
            Editor::VsCodium => Known::VsCodium.name(),
            Editor::Cursor => Known::Cursor.name(),
            Editor::Windsurf => Known::Windsurf.name(),
            Editor::JetBrains => tr!("JetBrains"),
        }
    }

    /// The folder of the editor's data under `support`, the folder that editors keep theirs in: the names that the editors themselves give these folders, which are a path and not a word of the window.
    fn data_folder(self, support: &Path) -> PathBuf {
        match self {
            Editor::VsCode => support.join("Code"),
            Editor::VsCodeInsiders => support.join("Code - Insiders"),
            Editor::VsCodium => support.join("VSCodium"),
            Editor::Cursor => support.join("Cursor"),
            Editor::Windsurf => support.join("Windsurf"),
            Editor::JetBrains => support.join("JetBrains"),
        }
    }
}

/// A folder that an editor lists, as the list spells it: text, not yet looked at.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Listed {
    pub editor: Editor,
    pub path: String,
}

/// The folder that editors keep their data in, for the person whose home is `home`: `~/Library/Application Support` on a Mac and the roaming folder of the account (`%APPDATA%`) on Windows. None elsewhere.
pub fn support_dir(home: &Path) -> Option<PathBuf> {
    if cfg!(target_os = "macos") {
        Some(home.join("Library").join("Application Support"))
    } else {
        roaming().filter(|folder| folder.is_absolute())
    }
}

#[cfg(windows)]
fn roaming() -> Option<PathBuf> {
    Some(crate::os_paths::config_dir())
}

#[cfg(not(windows))]
fn roaming() -> Option<PathBuf> {
    None
}

/// A list as text: a plain file that is not too large and that holds text. A link is not followed (it may lead anywhere) and a pipe or a device is not opened.
fn text_of(file: &Path) -> Option<String> {
    let meta = std::fs::symlink_metadata(file).ok()?;
    if !meta.is_file() || meta.len() > MOST_BYTES {
        return None;
    }
    crate::os_fs::read_text_up_to(file, MOST_BYTES)
}

/// The lists of the editors that are kept under `support`, in the order of `Editor::ALL`: what each names, as text. `home` is the person's home folder, which the lists of JetBrains may spell as `$USER_HOME$`.
pub fn read(support: &Path, home: &Path) -> Vec<Listed> {
    let mut out = Vec::new();
    for editor in Editor::ALL {
        let base = editor.data_folder(support);
        let found: Vec<String> = if editor == Editor::JetBrains {
            jetbrains_products(&base)
                .into_iter()
                .filter_map(|product| text_of(&base.join(product).join("options").join("recentProjects.xml")))
                .flat_map(|text| jetbrains_folders(&text, home))
                .collect()
        } else {
            text_of(&base.join("User").join("globalStorage").join("storage.json")).map(|text| vscode_folders(&text)).unwrap_or_default()
        };
        out.extend(found.into_iter().map(|path| Listed { editor, path }));
    }
    out
}

/// The names of the folders of products in a JetBrains data folder: those that name a version (`IntelliJIdea2024.1`), no link, the newest first, at most `MOST_PRODUCTS`.
fn jetbrains_products(base: &Path) -> Vec<String> {
    let Ok(entries) = std::fs::read_dir(base) else { return Vec::new() };
    let mut names: Vec<String> = entries
        .flatten()
        .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_dir()))
        .filter_map(|entry| entry.file_name().into_string().ok())
        .filter(|name| !name.starts_with('.') && name.chars().any(|ch| ch.is_ascii_digit()))
        .collect();
    names.sort_by(|a, b| b.cmp(a));
    names.truncate(MOST_PRODUCTS);
    names
}

/// The folders that the `storage.json` of VS Code (or of an editor made from it) lists, as text, in the order that the file has them: the windows that were open (`windowsState`), the list of an
/// earlier version (`openedPathsList`), the folders kept for a window that did not end well (`backupWorkspaces`) and the folders that profiles are tied to (`profileAssociations`). A workspace file
/// (`x.code-workspace`) is not a folder and is not listed, and neither is an address that is not a `file:` address of this computer (a remote, a container, a share).
pub fn vscode_folders(text: &str) -> Vec<String> {
    use serde_json::Value;
    let Ok(root) = serde_json::from_str::<Value>(text) else { return Vec::new() };
    fn string(value: Option<&Value>) -> Option<&str> {
        value.and_then(Value::as_str)
    }
    let mut uris: Vec<&str> = Vec::new();
    if let Some(state) = root.get("windowsState") {
        uris.extend(string(state.pointer("/lastActiveWindow/folder")));
        for window in state.get("openedWindows").and_then(Value::as_array).into_iter().flatten() {
            uris.extend(string(window.get("folder")));
        }
    }
    for list in ["/openedPathsList/entries", "/backupWorkspaces/folders"] {
        for entry in root.pointer(list).and_then(Value::as_array).into_iter().flatten() {
            uris.extend(string(entry.get("folderUri")));
        }
    }
    if let Some(map) = root.pointer("/profileAssociations/workspaces").and_then(Value::as_object) {
        uris.extend(map.keys().map(String::as_str));
    }
    uris.into_iter().filter_map(folder_of_uri).filter(|folder| !folder.to_lowercase().ends_with(".code-workspace")).collect()
}

/// The folder that a `file:` address names, as text: the host is none or `localhost`, the escapes are read as UTF-8, and a drive (`/c:/work`, `/C%3A/work`) gives the path of Windows (`C:\work`). None for
/// any other scheme or host, for a path with a control character or a `.` or `..` part, and for a path that is empty. A closing `/` is dropped.
pub fn folder_of_uri(uri: &str) -> Option<String> {
    let rest = uri.trim().strip_prefix("file://")?;
    let path = rest.strip_prefix("localhost").unwrap_or(rest);
    if !path.starts_with('/') {
        return None;
    }
    let decoded = unescape(path)?;
    if decoded.starts_with("//") || decoded.starts_with("/\\") || decoded.chars().any(char::is_control) {
        return None;
    }
    let trimmed = if decoded.len() > 1 { decoded.trim_end_matches('/') } else { decoded.as_str() };
    if trimmed.split('/').any(|part| part == "." || part == "..") {
        return None;
    }
    let bytes = trimmed.as_bytes();
    let drive = bytes.len() >= 3 && bytes[0] == b'/' && bytes[1].is_ascii_alphabetic() && bytes[2] == b':' && (bytes.len() == 3 || matches!(bytes[3], b'/' | b'\\'));
    let text = if drive {
        let letter = char::from(bytes[1]).to_ascii_uppercase();
        let tail = trimmed[3..].replace('/', "\\");
        // A percent escape may have introduced a separator of Windows. On a Mac the same character can be part of a name.
        if tail.split('\\').any(|part| part == "." || part == "..") {
            return None;
        }
        format!("{letter}:{}", if tail.is_empty() { "\\".to_string() } else { tail })
    } else {
        trimmed.to_string()
    };
    (text.len() > 1).then_some(text)
}

/// The text of an address with its `%XX` escapes read, as UTF-8: none where an escape is cut short or is not a pair of hexadecimal digits, or what they spell is not text.
fn unescape(word: &str) -> Option<String> {
    let mut out = Vec::with_capacity(word.len());
    let mut bytes = word.bytes();
    while let Some(byte) = bytes.next() {
        if byte != b'%' {
            out.push(byte);
            continue;
        }
        let (high, low) = (bytes.next()?, bytes.next()?);
        let digit = |hex: u8| char::from(hex).to_digit(16).map(|digit| digit as u8);
        out.push(digit(high)? * 16 + digit(low)?);
    }
    String::from_utf8(out).ok()
}

/// The folders that the `recentProjects.xml` of a JetBrains editor lists, as text, in the order that the file has them: the keys of the entries of its map of projects (`additionalInfo`) and the
/// values of its older list (`recentPaths`). `$USER_HOME$` is `home`; a path that has another macro in it, a `.` or `..` part or a control character is not listed.
pub fn jetbrains_folders(text: &str, home: &Path) -> Vec<String> {
    let mut raw: Vec<&str> = quoted_after(text, "<entry key=\"");
    if let Some(at) = text.find("name=\"recentPaths\"") {
        let list = &text[at..];
        let list = &list[..list.find("</list>").unwrap_or(list.len())];
        raw.extend(quoted_after(list, "<option value=\""));
    }
    raw.into_iter().filter_map(|word| jetbrains_path(word, home)).collect()
}

/// What stands between a quote and the next one, after each place in `text` that begins with `start` (which ends with the quote that opens it).
fn quoted_after<'a>(text: &'a str, start: &str) -> Vec<&'a str> {
    let mut out = Vec::new();
    let mut rest = text;
    while let Some(at) = rest.find(start) {
        let after = &rest[at + start.len()..];
        let Some(end) = after.find('"') else { break };
        out.push(&after[..end]);
        rest = &after[end..];
    }
    out
}

/// One path of a list of JetBrains, with its entities read and its macro expanded; none where it is not a plain path.
fn jetbrains_path(word: &str, home: &Path) -> Option<String> {
    let text = xml_text(word)?;
    let text = text.trim();
    let expanded = match text.strip_prefix("$USER_HOME$") {
        Some(rest) if !rest.is_empty() && !rest.starts_with(['/', '\\']) => return None,
        Some(rest) => format!("{}{rest}", home.to_string_lossy().trim_end_matches(['/', '\\'])),
        None => text.to_string(),
    };
    if expanded.is_empty() || expanded.contains('$') || expanded.chars().any(char::is_control) {
        return None;
    }
    // The file writes a path of Windows with `/` between its folders.
    let bytes = expanded.as_bytes();
    let drive = bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':';
    let path = if drive { expanded.replace('/', "\\") } else { expanded };
    let parts_ok = !path.split(['/', '\\']).any(|part| part == "." || part == "..");
    parts_ok.then_some(path)
}

/// The text of an attribute of XML with its entities read (`&amp;`, `&lt;`, `&gt;`, `&quot;`, `&apos;`, `&#38;`, `&#x26;`); none where an entity is not one of those.
fn xml_text(raw: &str) -> Option<String> {
    let mut out = String::with_capacity(raw.len());
    let mut rest = raw;
    while let Some(at) = rest.find('&') {
        out.push_str(&rest[..at]);
        let after = &rest[at + 1..];
        let end = after.find(';')?;
        let entity = &after[..end];
        let ch = match entity {
            "amp" => '&',
            "lt" => '<',
            "gt" => '>',
            "quot" => '"',
            "apos" => '\'',
            number => {
                let code = match number.strip_prefix("#x").or_else(|| number.strip_prefix("#X")) {
                    Some(hex) => u32::from_str_radix(hex, 16).ok()?,
                    None => number.strip_prefix('#')?.parse().ok()?,
                };
                char::from_u32(code)?
            }
        };
        out.push(ch);
        rest = &after[end + 1..];
    }
    out.push_str(rest);
    Some(out)
}

/// The rows that what the editors list makes, at most `most`: each folder in the order it was listed, as long as `usable` says that it is a folder of this computer that answers, it is spelled from the
/// root, it is not the root of a disk or the home folder, and no folder that is the same place (`real` gives the one spelling that tells it) was listed before it.
pub fn rows(listed: &[Listed], home: Option<&Path>, usable: impl Fn(&Path) -> bool, real: impl Fn(&Path) -> PathBuf, most: usize) -> Vec<Folder> {
    let real_home = home.map(&real);
    let mut seen: HashSet<PathBuf> = HashSet::new();
    let mut out = Vec::new();
    for one in listed {
        let path = PathBuf::from(&one.path);
        if !path.is_absolute() || path.parent().is_none() || !usable(&path) {
            continue;
        }
        let spelled = real(&path);
        if spelled.parent().is_none() || real_home.as_ref() == Some(&spelled) || !seen.insert(spelled) {
            continue;
        }
        out.push(Folder::from_editor(&path, home, one.editor.name()));
        if out.len() == most {
            break;
        }
    }
    out
}

/// Whether `dir` is a folder that exists on a disk of this computer. The disk is asked, which a share that is gone does not answer: this is asked of every folder at once (`asked_of_dirs`).
fn is_local_dir(dir: &Path) -> bool {
    !crate::os_fs::is_far(dir) && dir.is_dir() && on_this_computer(dir)
}

/// Whether the disk that `dir` is on is one of this Mac (the system says a mount is local, and a network volume is not).
#[cfg(target_os = "macos")]
fn on_this_computer(dir: &Path) -> bool {
    use std::os::unix::ffi::OsStrExt as _;
    let Ok(path) = std::ffi::CString::new(dir.as_os_str().as_bytes()) else { return false };
    // SAFETY: `path` is a string that ends in NUL and lives through the call, and `stat` is a plain structure that the call fills in.
    let mut stat: libc::statfs = unsafe { std::mem::zeroed() };
    unsafe { libc::statfs(path.as_ptr(), &mut stat) == 0 && stat.f_flags & libc::MNT_LOCAL as u32 != 0 }
}

/// Where the disks are not told apart here, a share is told by its spelling (`os_fs::is_far`) and nothing else is asked.
#[cfg(not(target_os = "macos"))]
fn on_this_computer(_dir: &Path) -> bool {
    true
}

/// The rows as this computer's editors list them: the lists under the folder that editors keep their data in, made into rows (`rows`). It reads files and asks the disk, so the page runs it away from its
/// own thread, and only when the person presses the row that asks for it.
pub fn read_here() -> Vec<Folder> {
    let Some(home) = crate::procinfo::home() else { return Vec::new() };
    let Some(support) = support_dir(&home) else { return Vec::new() };
    read_under(&support, &home)
}

/// `read_here` for a data folder and a home that are given: what a test and a scripted run point at.
pub fn read_under(support: &Path, home: &Path) -> Vec<Folder> {
    let listed = read(support, home);
    // Each folder is asked about once and all at once, and what has not answered in a moment is passed by.
    let mut asked: Vec<PathBuf> = Vec::new();
    for one in &listed {
        let path = PathBuf::from(&one.path);
        if path.is_absolute() && !asked.contains(&path) {
            asked.push(path);
        }
    }
    let answers = crate::os_exec::asked_of_dirs(&asked, ASKED_WITHIN, is_local_dir);
    let usable: HashSet<&Path> = asked.iter().zip(&answers).filter(|(_, answer)| **answer == Some(true)).map(|(path, _)| path.as_path()).collect();
    rows(&listed, Some(home), |path| usable.contains(path), real_spelling, MOST)
}
