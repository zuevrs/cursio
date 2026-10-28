//! The tool programs that a folder's own files name, and the person's word on them (`.mcp.json`, `.cursor/mcp.json`).
//!
//! A Thread that has tools hands its agent the servers that these files name (`tools::servers_here`), and a server is a program that
//! the agent starts with the person's rights. A folder that was cloned a minute ago and has been read by nobody must not start a program
//! of its own on the first Thread, so the first Thread in a folder whose files name servers asks ONCE, before the agent starts (the card
//! is the Thread's own, `chat_ui::ask_card`; the words of it are `Held`), and what the person says is kept here.
//!
//! What is kept is a fingerprint of the programs and not of the file: what each server is (its name, its program, its arguments, and
//! its environment by name AND value, which turns a program into another as an argument does), sorted by name. A comment, the order of
//! the keys or the white space of the file change nothing; a program, an argument, a variable or one more server asks again. Cursio's own
//! server and the Library's are never asked about: they are the person's own and are not in these files.
//!
//! The choice is kept in `folder-tools.json` beside `state.json` and not in it: `state.json` is the window's own and is written whole from
//! the window's memory many times, and this is written by the program of a Thread, a second writer whose line would be written over. It is
//! a small table of folder and fingerprint, for the person alone, that a person can open and take a line from by hand to be asked again.

use super::tools::McpServerSpec;
use super::transcript::Detail;
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::path::{Path, PathBuf};

/// The name of the file that keeps what was allowed, in Cursio's own folder.
const FILE: &str = "folder-tools.json";

/// What goes in front of what is hashed, so that a later change of what is hashed asks again instead of reading an old fingerprint as new.
const FORMAT: &str = "cursio folder tools 1";

/// How many folders are remembered. The one that was allowed longest ago is forgotten first, and a forgotten folder is asked about again:
/// the wrong way for the store to fail is the one that starts a program, and this is the other.
const KEEP: usize = 500;

/// The most that the file may be before it is read as no word at all (`KEEP` lines of it come to about a tenth of this).
const MOST_BYTES: u64 = 1 << 20;

/// How many names of servers the question holds before `and N more`.
const NAMED: usize = 5;

/// How many programs the block under the question lists, a line each, before `and N more`.
const LISTED: usize = 12;

/// The most letters of one line of the block (a program with its arguments). A line that is cut says so with the ellipsis, and the file
/// that holds the rest is the folder's own.
const LINE: usize = 600;

/// What the choice of the person is called, as the card's buttons say it and as the line that is left of it does.
pub const ALLOW: &str = "Allow";
pub const NOT_NOW: &str = "Not now";

/// The one dim line under the question.
pub const NOTE: &str = "The agent starts them with your rights.";

/// Where the choices are kept.
pub fn store_file() -> PathBuf {
    crate::config::data_dir().join(FILE)
}

/// The fingerprint of a list of servers: the same for the same programs whatever the file said them in, and another for any change of what
/// one of them is or of how many there are.
pub fn fingerprint(servers: &[McpServerSpec]) -> String {
    let mut rows: Vec<String> = servers
        .iter()
        .map(|server| {
            let mut env = server.env.clone();
            env.sort();
            json!([server.name, server.command, server.args, env]).to_string()
        })
        .collect();
    rows.sort();
    // A row is one line of JSON (its own line breaks are written out), so the rows cannot run into one another.
    crate::sha256::hex(format!("{FORMAT}\n{}", rows.join("\n")).as_bytes())
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct Kept {
    #[serde(default)]
    folders: Vec<Entry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Entry {
    folder: String,
    fingerprint: String,
}

/// A folder as the table names it: the place itself, with its links followed, so that one folder is one line whatever it is reached by.
fn key_of(folder: &Path) -> String {
    folder.canonicalize().unwrap_or_else(|_| folder.to_path_buf()).to_string_lossy().into_owned()
}

/// The table. A file that is not there, is too big, or is not a table is no word at all: the folders are asked about again.
fn read(store: &Path) -> Kept {
    let Ok(meta) = std::fs::metadata(store) else { return Kept::default() };
    if !meta.is_file() || meta.len() > MOST_BYTES {
        return Kept::default();
    }
    std::fs::read(store).ok().and_then(|bytes| serde_json::from_slice(&bytes).ok()).unwrap_or_default()
}

/// Whether the person has allowed exactly these programs in this folder.
pub fn is_allowed(store: &Path, folder: &Path, fingerprint: &str) -> bool {
    let key = key_of(folder);
    read(store).folders.iter().any(|entry| entry.folder == key && entry.fingerprint == fingerprint)
}

/// Keeps that the person allowed these programs in this folder. What was kept of the folder before is replaced (what it named then is
/// not what is allowed now), and a table that could not be read is kept beside itself before it is written over (`NAME.bad`).
pub fn allow(store: &Path, folder: &Path, fingerprint: &str) -> std::io::Result<()> {
    crate::atomic_file::keep_what_cannot_be_read::<Kept>(store);
    let mut kept = read(store);
    let key = key_of(folder);
    kept.folders.retain(|entry| entry.folder != key);
    kept.folders.push(Entry { folder: key, fingerprint: fingerprint.to_string() });
    let extra = kept.folders.len().saturating_sub(KEEP);
    kept.folders.drain(..extra);
    let bytes = serde_json::to_vec_pretty(&kept).map_err(std::io::Error::other)?;
    crate::atomic_file::write(store, &bytes, crate::atomic_file::PRIVATE)
}

/// What a folder's files name, and whether the person has allowed exactly that.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Folder {
    pub servers: Vec<McpServerSpec>,
    pub fingerprint: String,
    pub allowed: bool,
}

/// Reads what the folder's own files name (`tools::discover_project_mcp`: the servers that are programs, not the ones that are addresses)
/// and looks the fingerprint up in `store`. Nothing where the files name no server: that folder is asked about nothing.
pub fn look(root: &Path, store: &Path) -> Option<Folder> {
    let servers = super::tools::discover_project_mcp(root);
    if servers.is_empty() {
        return None;
    }
    let fingerprint = fingerprint(&servers);
    let allowed = is_allowed(store, root, &fingerprint);
    Some(Folder { servers, fingerprint, allowed })
}

/// A session that waits for the person's word on a folder's programs, with what it needs to go on from either answer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Held {
    folder: PathBuf,
    store: PathBuf,
    fingerprint: String,
    /// What the folder's files name: what the question and the block say.
    named: Vec<McpServerSpec>,
    /// The tool servers of the session as they are when the person allows: Cursio's own, the folder's that can start, the Library's.
    pub servers: Vec<McpServerSpec>,
    /// What is said quietly of the servers that could not start, with the folder's among them.
    pub notes: Vec<String>,
}

impl Held {
    /// What a session holds when `folder` is not allowed: `servers` and `notes` are what `tools::servers_for_session` made WITH the folder's
    /// programs, and the session itself is begun with what it made without them.
    pub fn new(root: &Path, store: &Path, folder: Folder, servers: Vec<McpServerSpec>, notes: Vec<String>) -> Held {
        Held { folder: root.to_path_buf(), store: store.to_path_buf(), fingerprint: folder.fingerprint, named: folder.servers, servers, notes }
    }

    /// The names of the servers, as many as the question holds, and `and N more` for the rest.
    fn names(&self) -> String {
        let shown: Vec<String> = self.named.iter().take(NAMED).map(|server| plain(&server.name, 40)).collect();
        match self.named.len().saturating_sub(NAMED) {
            0 => shown.join(", "),
            more => format!("{} and {more} more", shown.join(", ")),
        }
    }

    /// What is asked, in the Thread's words: a Thread, a Folder, a program (not a protocol's name).
    pub fn question(&self) -> String {
        let count = self.named.len();
        format!("This folder starts {count} tool {} for the agent: {}.", if count == 1 { "program" } else { "programs" }, self.names())
    }

    /// The question and what it says under it, as the ask's title (the first paragraph is the question and the rest is quiet).
    pub fn title(&self) -> String {
        format!("{}\n\n{NOTE}", self.question())
    }

    /// The programs, a line each, as the sunken block of the card has them: the name, the program and its arguments (quoted as a shell
    /// would need them, so that what is shown is what would run), and the NAMES of what it is given in its environment, never the values:
    /// a token that was put there is not for the Thread, which keeps what it shows.
    pub fn lines(&self) -> Vec<Detail> {
        let mut lines: Vec<Detail> = self.named.iter().take(LISTED).map(|server| Detail::Output(line_of(server))).collect();
        if let Some(more) = self.named.len().checked_sub(LISTED).filter(|more| *more > 0) {
            lines.push(Detail::Output(format!("and {more} more in the folder's files")));
        }
        lines
    }

    /// The names that the line of an answer says it was allowed for.
    pub fn allowed_words(&self) -> String {
        format!("allowed: {}", self.names())
    }

    /// What the line of an answer says when they were not started (`Not now`, or nobody there to ask).
    pub fn declined_words(&self) -> String {
        format!("not started: {}", self.names())
    }

    /// Keeps that the person said yes, for this folder and exactly these programs.
    pub fn keep(&self) -> std::io::Result<()> {
        allow(&self.store, &self.folder, &self.fingerprint)
    }
}

/// A text that somebody else wrote, as one short line with nothing in it that moves a terminal or turns the line round.
fn plain(text: &str, most: usize) -> String {
    crate::wire::tidy(text, most).unwrap_or_else(|| "?".to_string())
}

/// A word as a shell would need it said to be one word.
fn shell_word(word: &str) -> String {
    let plain = !word.is_empty() && word.chars().all(|c| c.is_ascii_alphanumeric() || "_-+=:,./@%".contains(c));
    if plain { word.to_string() } else { format!("'{}'", word.replace('\'', "'\\''")) }
}

/// The line of one server in the block.
fn line_of(server: &McpServerSpec) -> String {
    let program = std::iter::once(server.command.as_str()).chain(server.args.iter().map(String::as_str)).map(shell_word).collect::<Vec<_>>().join(" ");
    let env = if server.env.is_empty() {
        String::new()
    } else {
        format!(" (environment: {})", server.env.iter().map(|(name, _)| name.as_str()).collect::<Vec<_>>().join(", "))
    };
    plain(&format!("{}: {program}{env}", plain(&server.name, 40)), LINE)
}

#[cfg(test)]
mod tests;
