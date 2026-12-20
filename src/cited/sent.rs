//! The citations that went to an agent with a message, written down so that the message can be told again with its chips.
//!
//! The agent is told the chips of a message as ONE block of words after the person's own (`block_of`), and the session that it keeps holds that block as words of the message. When the session
//! is told again (an agent that was restarted loads it) the block comes back as words, and the message would stand with a block of XML where its chips were: the chips are files of this
//! computer that hold where each passage stood in the Thread, and none of that is in the words. So the engine writes down, when it sends a block, which files of the folder of the chips it was
//! made of (`remember`), and the transcript asks (`restore`) for the files of a block that comes back.
//!
//! Nothing is believed because the words say so. A block is turned back into chips only when this computer wrote it down, every file that the record names is still a citation of the folder of
//! the chips, and the block that those files make now is, letter for letter, the one that came back. Any other text that looks like a block (an agent's, a message that was typed or pasted, a
//! block of a session that was sent before it was written down, one whose chip has been taken away or changed) is words, as it always was, and its own words name no file that is read. What a
//! record holds is names of files of that folder and nothing else; it is made for the person alone, in a folder that is the person's own, and is read only from one.

use super::{Cited, MOST_BLOCK, block_of, is_file, read_file};
use serde_json::{Value, json};
use std::io::Read as _;
use std::path::{Path, PathBuf};

/// The first word of the name of a record (`cited-sent-0123456789abcdef.json`): not `citation`, so no record is taken for a chip.
const WORD: &str = "cited-sent";
/// The tags that open and close the block, as `block_of` writes them.
const OPEN: &str = "<thread_citations>";
const CLOSE: &str = "</thread_citations>";
/// How many sets of files a record holds for one block: the same words may have been sent with chips that stand in other places of the Thread (the same paragraph said twice).
const MOST_SETS: usize = 8;
/// How much of a record is read: its sets of names, with room to spare. A record that is longer is none of ours.
const MOST_RECORD: u64 = 32 * 1024;

/// A text of a message that told blocks again, as the words that stand and the files that the blocks were made of.
#[derive(Debug, PartialEq, Eq)]
pub struct Restored {
    /// The text without the blocks that were turned back into chips, and without the white space that ended it where one stood at its end.
    pub words: String,
    /// The files of the chips, in the order that the blocks hold them, each once.
    pub files: Vec<String>,
}

/// The block as a record is named by it. A program that kept the session may have written the line ends as its system does.
fn plain(block: &str) -> std::borrow::Cow<'_, str> {
    if block.contains('\r') { block.replace("\r\n", "\n").into() } else { block.into() }
}

/// A number made of the words of a block, which is only where its record is: whether a block is the one that was sent is decided by the files, never by this.
fn fnv(text: &str) -> u64 {
    text.bytes().fold(0xcbf2_9ce4_8422_2325, |hash, byte| (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3))
}

/// Where the record of `block` is in `dir`.
fn record_of(block: &str, dir: &Path) -> PathBuf {
    dir.join(format!("{WORD}-{:016x}.json", fnv(block)))
}

/// Whether `dir` is a folder that is the person's own and that nobody else can enter, and no link: the folder of the chips is made so, and a record is neither written in a place that is not nor read from one.
fn own_folder(dir: &Path) -> bool {
    std::fs::symlink_metadata(dir).is_ok_and(|meta| crate::os_fs::is_own_private_folder(&meta))
}

/// The name of the file at `path` when it is the file under a chip of `dir`.
fn name_in(path: &str, dir: &Path) -> Option<String> {
    if !is_file(path, dir) {
        return None;
    }
    Path::new(path).file_name()?.to_str().map(str::to_string)
}

/// The sets of file names that a record holds, none for one that is missing, too long, or not what `remember` writes.
fn sets_of(record: &Path) -> Vec<Vec<String>> {
    let Ok(file) = std::fs::File::open(record) else { return Vec::new() };
    let mut bytes = Vec::new();
    if file.take(MOST_RECORD + 1).read_to_end(&mut bytes).is_err() || bytes.len() as u64 > MOST_RECORD {
        return Vec::new();
    }
    let Ok(Value::Object(fields)) = serde_json::from_slice::<Value>(&bytes) else { return Vec::new() };
    if fields.get("v").and_then(Value::as_u64) != Some(1) {
        return Vec::new();
    }
    let Some(Value::Array(sets)) = fields.get("sets") else { return Vec::new() };
    sets.iter()
        .filter_map(|set| set.as_array()?.iter().map(|name| name.as_str().map(str::to_string)).collect::<Option<Vec<String>>>())
        .take(MOST_SETS)
        .collect()
}

/// Writes down that `block` was sent, made of the files at `paths` (each one under a chip, in the folder `dir`, in the order of the chips). Nothing is written where `dir` is not the person's own,
/// or a path is not the file of a chip; a set of files that the record holds already is not written again, and the oldest set goes where there are more than `MOST_SETS`. A record that cannot
/// be written costs nothing: the block goes to the agent all the same, and a session that is told again shows it as words.
pub fn remember(paths: &[&str], block: &str, dir: &Path) {
    let names: Vec<String> = paths.iter().filter_map(|path| name_in(path, dir)).collect();
    if names.is_empty() || names.len() != paths.len() || !own_folder(dir) {
        return;
    }
    let record = record_of(&plain(block), dir);
    let mut sets = sets_of(&record);
    if sets.contains(&names) {
        return;
    }
    sets.push(names);
    if sets.len() > MOST_SETS {
        sets.remove(0);
    }
    let _ = crate::atomic_file::write_quick(&record, json!({"v": 1, "sets": sets}).to_string().as_bytes(), crate::atomic_file::PRIVATE);
}

/// The files that a record names, with what each says, when every one of them is the file under a chip of `dir` that can be read. A name with a path in it is none.
fn chips_named(names: &[String], dir: &Path) -> Option<Vec<(String, Cited)>> {
    if names.is_empty() || names.len() > MOST_BLOCK {
        return None;
    }
    names
        .iter()
        .map(|name| {
            if Path::new(name).file_name().and_then(|own| own.to_str()) != Some(name.as_str()) {
                return None;
            }
            let path = dir.join(name).to_str()?.to_string();
            if !is_file(&path, dir) {
                return None;
            }
            let cited = read_file(&path)?;
            Some((path, cited))
        })
        .collect()
}

/// The files of the chips that `block` (from its opening tag to its closing one) was made of, when this computer sent it and the files make it still, and none otherwise. Where the record
/// holds two sets of files that make the same words, none is the answer: nothing says which was sent, and a chip that takes the person to another passage than the one that was cited is worse than words.
fn files_of(block: &str, dir: &Path) -> Option<Vec<String>> {
    let block = plain(block);
    let mut found: Vec<Vec<String>> = Vec::new();
    for names in sets_of(&record_of(&block, dir)) {
        let Some(chips) = chips_named(&names, dir) else { continue };
        let (paths, cited): (Vec<String>, Vec<Cited>) = chips.into_iter().unzip();
        if block_of(&cited) == *block && !found.contains(&paths) {
            found.push(paths);
        }
    }
    if found.len() == 1 { found.pop() } else { None }
}

/// What `said` is when the blocks of it that this computer sent are turned back into their chips: the text that is left, and the files, each once and in the order of the blocks. None where no block
/// in it is one that was sent (`files_of`): such a text is left exactly as it is. A block may stand alone, after words, or among them, and any number of times; one that is the same chips again
/// gives no file twice.
pub fn restore(said: &str, dir: &Path) -> Option<Restored> {
    if !said.contains(CLOSE) || !own_folder(dir) {
        return None;
    }
    let (mut words, mut files, mut rest, mut turned_back) = (String::new(), Vec::<String>::new(), said, false);
    // Each closing tag ends the block that opens at the last opening tag before it: words that only look like a block, with an opening tag of their own, do not hide the one that follows.
    while let Some(close) = rest.find(CLOSE) {
        let end = close + CLOSE.len();
        let found = rest[..close].rfind(OPEN).and_then(|start| files_of(&rest[start..end], dir).map(|found| (start, found)));
        match found {
            Some((start, found)) => {
                words.push_str(&rest[..start]);
                turned_back = true;
                for file in found {
                    if !files.contains(&file) {
                        files.push(file);
                    }
                }
            }
            None => words.push_str(&rest[..end]),
        }
        rest = &rest[end..];
    }
    words.push_str(rest);
    turned_back.then(|| Restored { words: words.trim_end().to_string(), files })
}

#[cfg(test)]
mod tests;
