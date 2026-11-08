//! A path of another computer, in the window's own `PathBuf` (build182 t5).
//!
//! The files of a Computer are asked of that computer (`far`), by the path as it writes it: `C:\Users\x\proj` of a Windows one, `/Users/x/proj` of a Mac or a
//! Linux. The window keeps such a path as the text that it is, in a `PathBuf`, and what the window does with it (`starts_with`, `strip_prefix`, `parent`) is
//! done by the rules of the window's own system, which read it as it is meant only when the two systems are of one kind: on a Mac `C:\Users\x\proj` is ONE
//! name (a `\` is a letter there), and on Windows `/Users/x/proj` is a path with a root and three names, but a `join` there puts a `\` in it, and
//! `/Users/x/proj\src` is a folder that a Mac does not have.
//!
//! So a name is put in a folder of another computer here (`join`) with the `/` that the rules of every system read as a separator (Windows takes it as it
//! takes `\`), the folders that lead down to a path are told by the system that wrote it (`folders_down`), and a path is reached from a folder in that
//! system's words (`relative`). A path of this system's own kind is none of this: every function here leaves it to `Path`, as it always was.

use std::path::{Path, PathBuf};

/// The way a system writes an absolute path.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Style {
    /// `/Users/x/proj`: a Mac or a Linux.
    Posix,
    /// `C:\Users\x\proj` (or `C:/Users/x/proj`) and `\\box\share\x`: Windows.
    Windows,
}

impl Style {
    /// The system that runs this program.
    pub const HERE: Style = if cfg!(windows) { Style::Windows } else { Style::Posix };

    /// The system that wrote an absolute path, as its first letters say: a drive (`C:\`, `C:/`) or a `\` is Windows, a `/` is a Mac's or a Linux's. A path that
    /// is not an absolute one says nothing (`src/main.rs`, `proj`, `C:`).
    pub fn of(path: &str) -> Option<Style> {
        let bytes = path.as_bytes();
        let drive = bytes.len() >= 3 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' && matches!(bytes[2], b'\\' | b'/');
        if drive || path.starts_with('\\') {
            Some(Style::Windows)
        } else if path.starts_with('/') {
            Some(Style::Posix)
        } else {
            None
        }
    }

    /// What this system puts between the names of a path.
    pub fn separator(self) -> char {
        match self {
            Style::Posix => '/',
            Style::Windows => '\\',
        }
    }

    /// The names in a path, from the first: it is cut where this system cuts a path (at a `/`, and for Windows at a `\` too), and the empty ones are left out
    /// (`a//b`, a separator at the end). The drive of a Windows path is the first name.
    fn names(self, path: &str) -> Vec<&str> {
        path.split(|ch: char| ch == '/' || (self == Style::Windows && ch == '\\')).filter(|name| !name.is_empty()).collect()
    }

    /// Whether two names are the same name on this system: a Windows disk does not tell `Src` from `src`.
    fn same_name(self, a: &str, b: &str) -> bool {
        a == b || (self == Style::Windows && a.to_lowercase() == b.to_lowercase())
    }

    /// The names that `path` has below `root`, when it is in it (a folder is in itself, with no names, and `C:\Users\x\project` is not in `C:\Users\x\proj`).
    pub fn below<'a>(self, root: &str, path: &'a str) -> Option<Vec<&'a str>> {
        let (root, names) = (self.names(root), self.names(path));
        (names.len() >= root.len() && root.iter().zip(&names).all(|(a, b)| self.same_name(a, b))).then(|| names[root.len()..].to_vec())
    }

    /// `name` in the folder `dir`, as a path that the rules of every system read as the folder and the name: a `/` between them, and none doubled where the
    /// folder ends with one (`C:\`, `/`). The `\` is not used: where it is not a separator it is a letter of the name.
    pub fn join(self, dir: &str, name: &str) -> String {
        let ends = match self {
            Style::Posix => dir.ends_with('/'),
            Style::Windows => dir.ends_with(['/', '\\']),
        };
        if ends { format!("{dir}{name}") } else { format!("{dir}/{name}") }
    }

    /// Whether what a far end called a thing in a folder can be one: a Windows disk has no name with a `\` or a `:` in it (the one cuts a path, the other
    /// makes a drive, or the stream of a file), so a name that has one is a way out of the folder and no thing in it. Any other name is what it is, but for a
    /// `\` in a window whose own paths a `\` cuts (Windows): there it would be two names, and the window cannot hold it as one.
    pub fn keeps(self, name: &str) -> bool {
        match self {
            Style::Posix => !(cfg!(windows) && name.contains('\\')),
            Style::Windows => !name.contains(['\\', ':']),
        }
    }
}

/// The text of a path of the system `style`, as that system writes it. Where the window's own paths are cut at a `\` (Windows), a `Path::join` has put one in a
/// path of a Mac or a Linux (`/Users/x/proj\src`), and a name with a `\` in it is not listed there (`Style::keeps`): each is a `/` again.
fn text_in(path: &Path, style: Style) -> String {
    let text = path.to_string_lossy();
    if cfg!(windows) && style == Style::Posix { text.replace('\\', "/") } else { text.into_owned() }
}

/// The system that wrote `path`, when it says (`Style::of`).
pub fn style_of(path: &Path) -> Option<Style> {
    path.to_str().and_then(Style::of)
}

/// The system of a folder's computer: the one that wrote it, and this one's when the folder does not say.
pub fn style_of_dir(dir: &Path) -> Style {
    style_of(dir).unwrap_or(Style::HERE)
}

/// The system of `path` when it is not this one's, and none when it is or does not say: the paths that `Path` does not read as they are meant.
fn other_style(path: &Path) -> Option<Style> {
    style_of(path).filter(|style| *style != Style::HERE)
}

/// Whether `path` is of another kind of computer than this one.
pub fn is_foreign(path: &Path) -> bool {
    other_style(path).is_some()
}

/// `name` in `dir`: `Path::join` for a folder of this system's kind, and `Style::join` for one of the other.
pub fn join(dir: &Path, name: &str) -> PathBuf {
    match other_style(dir) {
        Some(style) => PathBuf::from(style.join(&text_in(dir, style), name)),
        None => dir.join(name),
    }
}

/// A path as git spells it (`src/main.rs`) in `dir`, name by name: for a folder of this system's kind what `Path::join` makes of it.
pub fn join_git(dir: &Path, relative: &str) -> PathBuf {
    if !is_foreign(dir) {
        return dir.join(relative);
    }
    relative.split('/').filter(|name| !name.is_empty()).fold(dir.to_path_buf(), |at, name| join(&at, name))
}

/// The folders from `root` down to `path`, both ends in it, when `root` is a folder of another kind of computer: how the tree of the files of that computer is
/// opened down to a folder. None when `root` is of this system's kind (which `Path` reads as it is meant, and `Tree::reveal` does as it always did), and an
/// empty list when `path` is not in `root`.
pub fn folders_down(root: &Path, path: &Path) -> Option<Vec<PathBuf>> {
    let style = other_style(root)?;
    let (root_text, path_text) = (text_in(root, style), text_in(path, style));
    let names = match Style::of(&path_text) {
        Some(kind) if kind == style => style.below(&root_text, &path_text),
        _ => None,
    };
    let mut at = root.to_path_buf();
    let mut folders = Vec::new();
    if let Some(names) = names {
        folders.push(at.clone());
        for name in names {
            at = join(&at, name);
            folders.push(at.clone());
        }
    }
    Some(folders)
}

/// Whether two paths are the same place, where they are of another kind of computer: the same names, whichever way each of them is cut (`C:\x/y` is `C:\x\y`)
/// and, for a Windows one, in whichever case.
pub fn same(a: &Path, b: &Path) -> bool {
    if a == b {
        return true;
    }
    let Some(style) = other_style(a) else { return false };
    if style_of(b) != Some(style) {
        return false;
    }
    style.below(&text_in(a, style), &text_in(b, style)).is_some_and(|rest| rest.is_empty())
}

/// How far a path is reached from a folder up (`..`) before the whole path is said instead.
const MOST_UPS: usize = 4;

impl Style {
    /// `path` as it is reached from the folder `base` in the words of this system (`src\main.rs`, `..\..\README.md`): below it, or up from it by `..` when they
    /// share more than the root of the disk (a folder, and for Windows the drive besides) and not too far up. None when it is far from it, or is `base`: the
    /// whole path is what is said then.
    pub fn relative(self, base: &str, path: &str) -> Option<String> {
        let (base, names) = (self.names(base), self.names(path));
        let common = base.iter().zip(&names).take_while(|(a, b)| self.same_name(a, b)).count();
        let shared_most = if self == Style::Windows { 2 } else { 1 };
        let ups = base.len() - common;
        if common < shared_most || ups > MOST_UPS {
            return None;
        }
        let way: Vec<&str> = std::iter::repeat_n("..", ups).chain(names[common..].iter().copied()).collect();
        (!way.is_empty()).then(|| way.join(&self.separator().to_string()))
    }
}

/// `path` as it is reached from `base` in the words of its own computer, when it is of another kind of computer than this one and `base` is of the same kind
/// (`Style::relative`): what `files::mention` says of such a file, where `Path` would say it in the words of this system. None otherwise.
pub fn relative(base: &Path, path: &Path) -> Option<String> {
    let style = other_style(path)?;
    (style_of(base) == Some(style)).then(|| style.relative(&text_in(base, style), &text_in(path, style))).flatten()
}

#[cfg(test)]
mod tests;
