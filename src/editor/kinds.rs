//! The kinds of file that the config can name an editor for (`[editor_kinds]`; Settings, Projects, `Editor for a kind of file`): which program opens a Rust file, a Python file, a
//! Markdown file. The kinds are those that the marks of the Files panel tell apart (`file_icon_colour`), taken where the table has an editor that is for them (RustRover, PyCharm, GoLand,
//! IntelliJ IDEA and Android Studio, WebStorm, CLion, Xcode) and for Markdown, which people open in a plainer program than the one they write code in. A kind that the config says nothing of,
//! a folder, and a file that is none of these open in the one editor (`editor`), as every file did.

use crate::config::EditorKinds;
use crate::file_icon_colour::Kind;
use std::path::Path;

/// A kind of file that an editor can be named for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FileKind {
    Rust,
    Python,
    /// JavaScript and TypeScript.
    Script,
    Go,
    /// Java, Kotlin and Scala.
    Jvm,
    Swift,
    /// C, C++ and Objective-C.
    C,
    Markdown,
}

impl FileKind {
    /// Every kind, in the order the settings list them.
    pub const ALL: [FileKind; 8] = [FileKind::Rust, FileKind::Python, FileKind::Script, FileKind::Go, FileKind::Jvm, FileKind::Swift, FileKind::C, FileKind::Markdown];

    /// The key of `[editor_kinds]` for it (`config::EditorKinds::word` reads the table by these).
    pub fn word(self) -> &'static str {
        match self {
            FileKind::Rust => "rust",
            FileKind::Python => "python",
            FileKind::Script => "script",
            FileKind::Go => "go",
            FileKind::Jvm => "jvm",
            FileKind::Swift => "swift",
            FileKind::C => "c",
            FileKind::Markdown => "markdown",
        }
    }

    /// What the settings call the kind.
    pub fn name(self) -> &'static str {
        match self {
            FileKind::Rust => tr_const!("Rust"),
            FileKind::Python => tr_const!("Python"),
            FileKind::Script => tr_const!("JavaScript and TypeScript"),
            FileKind::Go => tr_const!("Go"),
            FileKind::Jvm => tr_const!("Java and Kotlin"),
            FileKind::Swift => tr_const!("Swift"),
            FileKind::C => tr_const!("C and C++"),
            FileKind::Markdown => tr_const!("Markdown"),
        }
    }

    /// The kind that a key of `[editor_kinds]` names. The window never reads a key back as a kind (`EditorKinds::word` takes the key as it is); the test that pins the keys does.
    #[cfg(test)]
    pub fn from_word(word: &str) -> Option<FileKind> {
        let word = word.trim().to_ascii_lowercase();
        FileKind::ALL.into_iter().find(|kind| kind.word() == word)
    }

    /// The kind of the file at `path`, by its name, as the marks of the Files panel say it. None for a folder, and for a file that is none of these. A path of another computer is a kind
    /// by its name as well: it is not there to be a folder of this one.
    pub fn of(path: &Path) -> Option<FileKind> {
        let name = path.file_name()?.to_str()?;
        let kind = match Kind::of(name, false)? {
            Kind::Rust => FileKind::Rust,
            Kind::Python => FileKind::Python,
            Kind::Script => FileKind::Script,
            Kind::Go => FileKind::Go,
            Kind::Jvm => FileKind::Jvm,
            Kind::Swift => FileKind::Swift,
            Kind::C => FileKind::C,
            Kind::Markdown => FileKind::Markdown,
            _ => return None,
        };
        (!path.is_dir()).then_some(kind)
    }

    /// What the config's `[editor_kinds]` says for the kind: the word of an editor, none where it says nothing.
    pub fn word_in(self, kinds: &EditorKinds) -> Option<&str> {
        kinds.word(self.word())
    }
}
