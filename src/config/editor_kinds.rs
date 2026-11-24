//! `[editor_kinds]`: the editor that a kind of file opens in (Settings, Projects, `Editor for a kind of file`). The kinds are named by a key each, with the word of an editor as `editor` has
//! it; what a key means is in `editor/kinds.rs`, which is not in the headless build, so the table here is plain words and the window turns them into kinds.
//!
//! The table is a struct with a field for each kind and no refusal of a key it does not know: a file that was written by a build that has a kind this one has not keeps being read, and a table
//! that is wrong in a value costs that one key (`Config::load_from`), never the file.
use serde::Deserialize;

/// The word of an editor for each kind of file. A kind left out is None: it opens in the one editor (`Config::editor`), as every file did before this table.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct EditorKinds {
    pub rust: Option<String>,
    pub python: Option<String>,
    /// JavaScript and TypeScript.
    pub script: Option<String>,
    pub go: Option<String>,
    /// Java, Kotlin and Scala.
    pub jvm: Option<String>,
    pub swift: Option<String>,
    /// C, C++ and Objective-C.
    pub c: Option<String>,
    pub markdown: Option<String>,
}

impl EditorKinds {
    /// The word of the editor that the table names for the kind whose key is `kind` (`rust`, `markdown`, ...): none where it names none, and for a key that is no kind's.
    pub fn word(&self, kind: &str) -> Option<&str> {
        let slot = match kind {
            "rust" => &self.rust,
            "python" => &self.python,
            "script" => &self.script,
            "go" => &self.go,
            "jvm" => &self.jvm,
            "swift" => &self.swift,
            "c" => &self.c,
            "markdown" => &self.markdown,
            _ => return None,
        };
        slot.as_deref()
    }

    /// Whether the table names no editor for any kind: every file opens in the one editor.
    pub fn is_empty(&self) -> bool {
        [&self.rust, &self.python, &self.script, &self.go, &self.jvm, &self.swift, &self.c, &self.markdown].into_iter().all(Option::is_none)
    }

    /// The words as the window uses them: without the blanks at their ends, and a blank or `auto` is none (it is the one editor's, as a key that is left out).
    pub(super) fn settled(&mut self) {
        for slot in [&mut self.rust, &mut self.python, &mut self.script, &mut self.go, &mut self.jvm, &mut self.swift, &mut self.c, &mut self.markdown] {
            *slot = slot.take().map(|word| word.trim().to_string()).filter(|word| !word.is_empty() && !word.eq_ignore_ascii_case(super::EDITOR_AUTO));
        }
    }
}
