//! A hand-off that was made and waits to be said, held against what was written down for the work until the agent has it.
//!
//! The words of a hand-off are chosen once, at the go, from what the keeper said then (`recall::pick`): the card shows them and the switch sends them. The agent reads them later. A quiet switch says the
//! pointer to the brief with the person's next message, which may be minutes away, and any other says it when the agent is up. A rule that is taken back, a decision that is corrected, or an assistant
//! that is put away in that time is not what the agent should read, and the brief is a file that the agent has not read yet.
//!
//! So a hand-off that was made is kept here with what it carried of what was written down, and when what is written down changes, the files that hold its words are made again: each record that it
//! carried is told as the keeper has it now, and a record that is gone is not told. Nothing is added: what the person was shown go along at the go is the most that is said. Only the block of the brief
//! that is the records (`## Decisions`) is touched, and only where it stands in the file exactly once as it was written; a file that something else changed is left as it is. What cannot be read is not
//! guessed: where the keeper says that it cannot be read, the words stand as they were told, for nothing is known to have been taken back.
//!
//! Nothing here asks a model, a clock or a window. The brief is a file of Cursio's own, written whole (`atomic_file`).

use super::recall::{Ask, Keeper, NONE_RECORDED, Picked, pick};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

/// One file that holds the words of a hand-off: as it was written, and which words of what was written down it holds now.
struct Held {
    path: PathBuf,
    text: String,
    section: Option<String>,
}

/// A hand-off that was made, with the choice that it was made from and the files that hold what it says.
pub struct Waiting {
    ask: Ask,
    left: BTreeSet<String>,
    told: Picked,
    files: Vec<Held>,
}

impl Waiting {
    /// A hand-off made for `ask`, with `left` left out of it by the person, that carried `told`.
    pub fn new(ask: Ask, left: BTreeSet<String>, told: Picked) -> Waiting {
        Waiting { ask, left, told, files: Vec::new() }
    }

    /// A file that holds the words of the hand-off, as they were written to it.
    pub fn holds(&mut self, path: &Path, text: &str) {
        self.files.push(Held { path: path.to_path_buf(), text: text.to_string(), section: self.told.section() });
    }

    /// Whether the hand-off carried anything that could be taken back, and has a file that holds it.
    pub fn carries(&self) -> bool {
        !self.files.is_empty() && self.told.section().is_some()
    }

    /// Makes the files again from what `keeper` says now, and says how many were written. A file that cannot be written now (a disk that is full, a program that holds it) is tried again at the next call.
    pub fn mend(&mut self, keeper: &dyn Keeper) -> usize {
        let now = pick(keeper.read(&self.ask), &self.ask, &self.left);
        if now.unread().is_some() {
            return 0;
        }
        // What is told is always what the hand-off carried, held against what is so now: a record that comes back (an assistant that was put away is brought back) is told again, and none is told that
        // the person was not shown.
        let section = self.told.kept_in(&now).section();
        let mut written = 0;
        for file in &mut self.files {
            if file.section == section {
                continue;
            }
            let Some(text) = swap(&file.text, file.section.as_deref(), section.as_deref()) else { continue };
            if rewrite(&file.path, &file.text, &text).is_ok() {
                file.text = text;
                file.section = section.clone();
                written += 1;
            }
        }
        written
    }
}

/// `text` with the words that it holds of what was written down (`was`, and none is what a brief says when nothing goes along) made `now`, and none where it does not hold them in one place: the
/// words of a brief are one block under the heading that `Brief::render` and `recall::add_to_delta` write, and a text that has the block twice (a brief that was quoted in a message) is not told
/// apart from its own, so it is left as it is.
fn swap(text: &str, was: Option<&str>, now: Option<&str>) -> Option<String> {
    let block = format!("## Decisions\n\n{}", was.unwrap_or(NONE_RECORDED));
    if text.matches(&block).count() != 1 {
        return None;
    }
    Some(text.replacen(&block, &format!("## Decisions\n\n{}", now.unwrap_or(NONE_RECORDED)), 1))
}

/// Writes `text` over the file that holds `was`, and nothing over a file that holds something else by now.
fn rewrite(path: &Path, was: &str, text: &str) -> std::io::Result<()> {
    crate::atomic_file::write_checked(path, text.as_bytes(), crate::atomic_file::PRIVATE, |target| match std::fs::read_to_string(target) {
        Ok(found) if found == was => Ok(()),
        Ok(_) => Err(std::io::Error::other("the brief was changed by something else")),
        Err(error) => Err(error),
    })
}
