//! The two verbs that take a row out of the list, said once (his A1396, «где то все решается закрытием крестика. где то через кнопку архива»).
//!
//! A TAB is CLOSED: by the cross of its row, by the line `Close tab` of its menu, by the key and by the palette. Where it has an agent, the agent's session stays in Past sessions. A SESSION is
//! ARCHIVED: by the button of its past row, by the line of its menu, by the bar of the chosen rows and by the palette. It is kept, not deleted, and `Show archived` lists it again. No other word
//! takes a row of the list out (not `Hide`, `Remove` or `Put away`), and each verb has the same two lines wherever it has a tip: its name, and under it what it leaves behind. Every surface takes
//! its words from here; a test holds the surfaces to this table (`workspace/card/verbs_tests.rs`) and another finds a surface that spells a verb of its own (below).

/// The verb for a tab.
pub const CLOSE_TAB: &str = tr_const!("Close tab");

/// What closing a tab that has an agent leaves behind: the second line of the tip of the cross.
pub const CLOSE_KEEPS: &str = tr_const!("Its session stays in Past sessions");

/// The verb for a session.
pub const ARCHIVE: &str = tr_const!("Archive");

/// The verb that takes it back.
pub const UNARCHIVE: &str = tr_const!("Unarchive");

/// What archiving a session leaves behind: the second line of the tip of its button.
pub const ARCHIVE_KEEPS: &str = tr_const!("Kept, not deleted");

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::{Path, PathBuf};

    /// Every Rust file under `dir`.
    fn sources(dir: &Path, found: &mut Vec<PathBuf>) {
        let Ok(entries) = std::fs::read_dir(dir) else { return };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                sources(&path, found);
            } else if path.extension().is_some_and(|extension| extension == "rs") {
                found.push(path);
            }
        }
    }

    #[test]
    fn no_surface_spells_a_verb_of_the_table_in_a_text_of_its_own() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let mut files = Vec::new();
        sources(&root, &mut files);
        assert!(files.len() > 100, "the sources were found under {}", root.display());
        let own = root.join("row_verbs.rs");
        let mut spelled = Vec::new();
        for file in files.iter().filter(|file| **file != own) {
            let text = std::fs::read_to_string(file).unwrap_or_default();
            for verb in [CLOSE_TAB, CLOSE_KEEPS, ARCHIVE, UNARCHIVE, ARCHIVE_KEEPS] {
                for asks in ["tr!", "tr_const!"] {
                    let call = format!("{asks}(\"{verb}\")");
                    if text.contains(&call) {
                        spelled.push(format!("{}: {call}", file.strip_prefix(&root).unwrap_or(file).display()));
                    }
                }
            }
        }
        assert!(spelled.is_empty(), "a surface says a verb of the table in a text of its own; it asks `row_verbs`: {spelled:?}");
    }
}
