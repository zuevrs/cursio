//! A read of the file that Cursio itself kept for the person's message is answered at once (`fix192_real_sweep_faults`, t2, b814).
//!
//! The window keeps what goes along with a message (a long text that was pasted, the changes, the terminal, a page) in private files of ONE folder,
//! `chat::context_dir()`, and the message names the file: the agent reads it as it reads any file. That folder is outside the project, and Claude
//! Code asks leave before it reads outside the project, so the person was asked for leave to read the text they had pasted a moment ago (the first
//! real sweep, 2026-11-04, row 18). Sending the message was the leave: the engine answers that one read with the agent's own allow-ONCE offer and
//! puts nothing to the person, and the row of the Thread says what was read.
//!
//! The rule is narrow on purpose, and a read that is anything else is asked as before:
//! - the call's kind is `read` and it carries no change, and it names exactly ONE path, in its input and its places taken together (a second path
//!   in either is a card, a path nobody can tell from a word, a card, and so are more places than the call keeps);
//! - the path is absolute and has no `..` in it, whatever it would come back to;
//! - it is a plain file of its own, and a link is not one, even a link to a file of the same folder;
//! - with the links of the places before it followed, it stands DIRECTLY in the folder, followed the same way (`/var` and `/private/var` on a
//!   Mac are one folder; a sibling whose name only begins like ours is another);
//! - the folder is a folder and not a link to one, is the user's own and no one else can write in it (`keep_file` makes it so and refuses one that
//!   is not: where it is not, nothing of Cursio's is in it);
//! - the agent offers the allow-ONCE answer: an offer that allows for good is never taken for it.
//!
//! The checks that run a real agent have a rule of their own for what they allow: any path under
//! the roots they are given, by the offer that allows once. This one is narrower, so what those checks allowed it still allows, with no card to answer.

use super::*;
use serde_json::Value;
use std::path::Component;

/// The most places of a call that are looked at for a path: a call that names more than a handful is not a read of one file.
const MOST_LEAVES: usize = 24;

/// How deep into a call's input its words are looked at.
const MOST_DEPTH: usize = 6;

/// What the row of the Thread says for a read of a file of the folder: the text that was pasted is called so, and any other file that the window
/// kept for the message (the changes, the terminal, a page) by what it came with.
fn words_of(name: &str) -> &'static str {
    if name.starts_with("paste-") { "Read the pasted text" } else { "Read what came with the message" }
}

/// Whether a word of a call can be a path: a word with a separator in it, a home, or a dot at its head. A word that is none of these (an offset,
/// a mode) is not looked at; one that is, and is not THE file, makes the call a card.
fn looks_like_a_path(word: &str) -> bool {
    word.contains(['/', '\\']) || word.starts_with(['~', '.'])
}

/// Every word of `value` that can be a path, at any depth within the bounds above.
fn paths_in(value: &Value, found: &mut Vec<String>, depth: usize) {
    if found.len() > MOST_LEAVES || depth > MOST_DEPTH {
        return;
    }
    match value {
        Value::String(word) if looks_like_a_path(word) => found.push(word.clone()),
        Value::Array(items) => items.iter().for_each(|item| paths_in(item, found, depth + 1)),
        Value::Object(map) => map.values().for_each(|item| paths_in(item, found, depth + 1)),
        _ => {}
    }
}

/// The file that `path` names, when it is a plain file standing directly in `folder` and `folder` is Cursio's own: see the list at the top.
fn own_file_in(path: &str, folder: &Path) -> Option<PathBuf> {
    let path = Path::new(path);
    if !path.is_absolute() || path.components().any(|part| matches!(part, Component::ParentDir)) {
        return None;
    }
    // The path is a word of the agent's: a share or a device of Windows that the folder is not on is not asked of the disk, which would be the network, with the name of the person. The folder may be
    // on a share itself (a profile that is kept on one), and what is below it is the folder's own.
    if crate::os_fs::is_far_from(path, Some(folder)) {
        return None;
    }
    // The folder is looked at as it is named, never through a link: a folder that is a link is a way out of it.
    let own = std::fs::symlink_metadata(folder).ok()?;
    if !crate::os_fs::is_own_private_folder(&own) {
        return None;
    }
    if !std::fs::symlink_metadata(path).ok()?.is_file() {
        return None;
    }
    let real = crate::os_fs::canonical(path).ok()?;
    (real.parent()? == crate::os_fs::canonical(folder).ok()?).then_some(real)
}

/// The words of the row of the Thread when `tool` is a read of exactly one file that is Cursio's own in `folder`, and none for anything else.
pub(super) fn read_of(tool: &Tool, folder: &Path) -> Option<&'static str> {
    // A call that names more places than are kept (`MOST_PLACES`) names more than a handful, and is not a read of one file whatever the kept ones say.
    if tool.kind != "read" || tool.places_left_out > 0 || tool.content.iter().any(|entry| text(entry, "type") == Some("diff")) {
        return None;
    }
    let mut named = Vec::new();
    for told in [tool.input.as_ref(), tool.locations.as_ref()].into_iter().flatten() {
        paths_in(told, &mut named, 0);
    }
    named.sort();
    named.dedup();
    let [path] = named.as_slice() else {
        return None;
    };
    let file = own_file_in(path, folder)?;
    Some(words_of(file.file_name()?.to_str()?))
}

/// The folder whose files are Cursio's own: where the window keeps what goes along with a message. A test says another, for a folder that
/// it can make a link of or hold to another user without touching the one that the tests of a process share (`use_folder`).
fn folder() -> PathBuf {
    #[cfg(any(test, test_support))]
    if let Some(told) = TEST_FOLDER.with(|held| held.borrow().clone()) {
        return told;
    }
    crate::chat::context_dir()
}

#[cfg(any(test, test_support))]
std::thread_local! {
    /// The folder that a test of this thread says is Cursio's own (an engine and its test run on one thread).
    static TEST_FOLDER: std::cell::RefCell<Option<PathBuf>> = const { std::cell::RefCell::new(None) };
}

/// What puts the folder of Cursio's own files back where it was when it is dropped, so that a test that fails does not leave it for the next.
#[cfg(any(test, test_support))]
#[cfg(unix)]
pub(in crate::acp) struct FolderBack(Option<PathBuf>);

#[cfg(any(test, test_support))]
#[cfg(unix)]
impl Drop for FolderBack {
    fn drop(&mut self) {
        TEST_FOLDER.with(|held| *held.borrow_mut() = self.0.take());
    }
}

/// Says that `folder` is Cursio's own folder for this thread, until what is returned is dropped.
#[cfg(any(test, test_support))]
#[cfg(unix)]
pub(in crate::acp) fn use_folder(folder: PathBuf) -> FolderBack {
    FolderBack(TEST_FOLDER.with(|held| held.borrow_mut().replace(folder)))
}

impl Engine {
    /// The offer of `ask` that answers it and the words of its row, when it is a read of Cursio's own file for the message and the agent offers to
    /// allow it ONCE; none for any other ask, which goes on to the person.
    pub(super) fn own_file_read(&self, ask: &Ask) -> Option<(usize, &'static str)> {
        let at = ask.offers.iter().position(|offer| offer.way == Way::AllowOnce)?;
        let tool = self.transcript.tools.get(&ask.call)?;
        Some((at, read_of(tool, &folder())?))
    }

    /// Answers a read of Cursio's own file at once with the offer that allows it once, calls the row by what was read, and says so on the screen of
    /// the pane as the allowed reads of `--approve` do. The agent's reply is the only thing it sends.
    pub(super) fn allow_own_file_read(&mut self, id: &Value, ask: &Ask, at: usize, words: &str, out: &mut Vec<Out>) {
        out.push(Out::Agent(reply(id, selected(ask, at))));
        for draw in self.transcript.retitle(&ask.call, words) {
            self.show(draw, out);
        }
        let shown = format!("  {} {}", self.look.green("\u{2713}"), self.look.dim(&format!("{words} (Cursio's own file)")));
        self.line(out, Block::Tool, &shown);
    }
}

// The only test below is for Windows (the spelling of a device), so on any other system the module would hold nothing that uses `super::*` and the
// headless clippy of the Linux job fails on the unused import (f258, 2026-11-21): the module is built for Windows only.
#[cfg(all(test, windows))]
mod tests {
    use super::*;

    /// The path of a read is a word of the agent's, and a path that leaves the disks of this computer (a share, a device: `os_fs::is_far`) is not asked of the disk, which would be the network with the
    /// name of the person. The test names the folder's own file by the spelling of a device (`\\.\C:\...`), which the disk answers for with no network, so it shows whether the disk was asked.
    #[cfg(windows)]
    #[test]
    fn a_path_that_leaves_the_disks_of_this_computer_is_not_asked_of_the_disk() {
        let folder = crate::testkit::scratch::fresh("own-files-far");
        let file = folder.join("paste-1.txt");
        std::fs::write(&file, "line 1\n").unwrap();
        let (by_drive, by_device) = (file.to_string_lossy().into_owned(), format!(r"\\.\{}", file.display()));
        assert!(crate::os_fs::is_far(Path::new(&by_device)) && !crate::os_fs::is_far(&file), "the spellings are what the test takes them for: {by_device}");
        assert!(own_file_in(&by_drive, &folder).is_some(), "the file by the name of its drive is the folder's own");
        assert_eq!(own_file_in(&by_device, &folder), None, "the same file by the spelling of a device is not asked of the disk");
        // A folder that is named so itself (a profile kept on a share) has what is below it asked, and what is not below it is not.
        let (home, other) = (PathBuf::from(format!(r"\\.\{}", folder.display())), PathBuf::from(format!(r"\\.\{}", folder.join("other").display())));
        assert!(own_file_in(&by_device, &home).is_some(), "a file below the folder is the folder's own, by whichever name the folder has");
        assert_eq!(own_file_in(&by_device, &other), None, "a file that is not below it is not asked of the disk");
    }
}
