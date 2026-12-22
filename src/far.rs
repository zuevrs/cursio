//! What a computer tells a window on another one about its disk.
//!
//! A window shows the shells of another computer (see `remote`), and beside
//! them the files of the project a pane is in, which project that is, which
//! branch it is on, and what Tab offers at a prompt. None of that is on the
//! disk of the computer the window is on. ssh is asked to run `cursio --far`
//! over there, which reads a question a line and answers a line, until it is
//! hung up on.
//!
//! It is a connection of its own, and has nothing to do with the session
//! server that keeps the shells. So it works as soon as the program there is
//! this version, with no need for the session server (and the shells it runs)
//! to end and begin again, and a program that is older says so by not knowing
//! the word.

use crate::asked;
use crate::complete;
use crate::config::MachineConfig;
use crate::disk;
use crate::server::threads;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::io::{self, BufRead, BufReader, Read, Write};
use std::path::Path;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::sync::{Arc, Mutex, Weak};
use std::time::{Duration, Instant};

// What the far end does for a folder of its disk that does not answer (`answer_in`).
pub(crate) mod stalled;

/// What the far end says once it is there. Anything before it on the way (a
/// banner, a message of the day) is not part of the conversation.
pub const READY: &str = "cursio-far-ready";

/// What this is called, to be told by the far end: a program that speaks it
/// differently says another number.
pub const VERSION: u32 = 1;

/// What `read_line_capped` found.
#[derive(Debug, PartialEq, Eq)]
pub enum LineRead {
    /// Nothing more: the input ended.
    End,
    /// A line, without its newline, is in the buffer.
    Line,
    /// A line longer than the bound: the buffer has the first `most` bytes of it, and the rest was read and let go of.
    Long,
}

/// One line of `reader` into `line` (emptied first), at most `most` bytes of it kept: a longer line is read to its end and not
/// held, so that a program that prints for ever without a newline costs a bounded buffer and not all the memory there is. What
/// is not UTF-8 is a line all the same (turn it into text with `String::from_utf8_lossy`): a reader that stops at the first
/// such line stops hearing a program that is alive, and stops emptying its pipe. A `\r` before the newline goes with it.
pub fn read_line_capped(reader: &mut impl BufRead, line: &mut Vec<u8>, most: usize) -> io::Result<LineRead> {
    line.clear();
    let (mut long, mut seen) = (false, false);
    loop {
        let buffer = match reader.fill_buf() {
            Ok(buffer) => buffer,
            Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
            Err(error) => return Err(error),
        };
        if buffer.is_empty() {
            break;
        }
        seen = true;
        let end = buffer.iter().position(|&byte| byte == b'\n');
        let piece = &buffer[..end.unwrap_or(buffer.len())];
        let room = most.saturating_sub(line.len());
        long |= piece.len() > room;
        line.extend_from_slice(&piece[..piece.len().min(room)]);
        let used = end.map_or(buffer.len(), |at| at + 1);
        reader.consume(used);
        if end.is_some() {
            break;
        }
    }
    if !long && line.last() == Some(&b'\r') {
        line.pop();
    }
    Ok(if long {
        LineRead::Long
    } else if seen {
        LineRead::Line
    } else {
        LineRead::End
    })
}

/// The longest line that the far end may say: far more than any answer (every file of a project is at most 40,000 paths).
const MOST_ANSWER: usize = 64 << 20;

/// The longest line that a window may ask with: a question is some words and the paths of a project, or of sixteen (`MOST_ROOTS`), far less than this.
const MOST_QUESTION: usize = 8 << 20;

/// A question to the far end.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum Question {
    /// The project a folder is in, as the files show it: the nearest folder
    /// up from it that has a `.git`, or the folder itself. Answered with
    /// `root`, `branch` and `home`.
    Root { dir: String },
    /// The project a folder is in, for a pane's header: none for home itself,
    /// or the root of the disk, or a folder that is in no repository.
    /// Answered with `root` (not there when there is none), `branch`, `home`.
    Project { dir: String },
    /// What a folder has: `items`, and `more` for what is not listed.
    List { dir: String },
    /// Every file of a project, by its path from the root: `files`.
    Index { root: String },
    /// The branch a project is on: `branch`.
    Branch { root: String },
    /// What the line could be completed with, in a folder, by the shell that
    /// is named (`fish`; none is zsh, which is what a computer that knows no
    /// better does): `words`.
    Complete {
        dir: String,
        line: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        shell: Option<String>,
    },
    /// What has changed in a project, as `git status` says it: `changes`.
    Status { root: String },
    /// What changed in a file of a project, as it is to be shown (`seen`): what
    /// git says of it, or the file itself when git does not know it yet.
    Look { root: String, path: String, mark: disk::Mark },
    /// How many lines each file that has changed in a project put in and took
    /// out: `counts`, by the path of the file.
    Counts { root: String },
    /// The sessions that agents had in a project and that are over, the
    /// newest first: `earlier`.
    Earlier { root: String, most: usize },
    /// What the sessions that agents had in these projects used, and how each
    /// ended (the last thing the agent said), the newest `most` of each, and
    /// only those at work within `days` days (any, when it is none): `used`.
    Used {
        roots: Vec<String>,
        most: usize,
        #[serde(default)]
        days: u32,
    },
    /// Where home is: `home`.
    Home,
    /// Which agents of the chat list the far end can ask about their sessions, by name, as its own card would: `askers`; and which of the
    /// programs that its chat list needs are on it: `found`, what an agent that is to be started there is judged by.
    /// A Cursio that is older does not know the word, and says so; one that knows it from before `found` says no `found`.
    Askers,
    /// The sessions that one agent says it has in a folder, the newest first, as `cursio acp --list` prints them:
    /// `listed`, or why there are none (`error`). The agent is told by its name, which the far end finds in its own table;
    /// a command is never given. `click`: the question is a click's, which gives the agent the longer time, and is the
    /// only one that may start an agent that a package runner would fetch.
    AskedSessions {
        dir: String,
        agent: String,
        #[serde(default)]
        click: bool,
    },
    /// What a file of a project looks like to read it, by its path from the root: its size and the first part of it (when it
    /// is text), bounded the way `disk::glance` bounds it: `glance`. A path that is not down from the root is not answered.
    Glance { root: String, path: String },
    /// What this computer's CPU, memory and disk meters read right now: `load`.
    /// The first question in a session has `cpu: None` because CPU is a delta between two tick readings.
    Load,
    /// The files of a project that say the words, and the lines of each (`text_find`, the one search's `%`): `text`. The far end
    /// looks through its own files and says only the lines, so no file crosses the connection.
    Text { root: String, words: String },
    /// Whether new work could go here: how many Threads work and how many are let, how each of these project folders stands (`dispatch`), and whether the agent (by its program) is installed
    /// with the account it would run on: `fit`. Nothing is started and no agent is asked. A far end that is older does not know the word, and says so.
    Fit { dirs: Vec<String>, agent: String },
    /// Which of these files of a project, by their paths from the root (as git spells them), are not on the far end's disk now: `gone`. Each is looked for by the far end itself, and is told only when it knows that nothing is
    /// there: what is there, what it could not look at (a folder it may not search), what is not a path down from the root and what lies past the first `MOST_GONE` of them is not told. A window that has files picked in
    /// a project goes by this and by no other to let go of one that was removed (`disk::gone_under`). A far end that is older does not know the word, and says so: a window then lets every file be.
    Gone { root: String, names: Vec<String> },
}

/// A question and what it is to be answered by.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct Asked {
    pub id: u64,
    #[serde(flatten)]
    pub question: Question,
}

/// A file or a folder, in a list of what a folder has.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct Item {
    pub name: String,
    #[serde(default)]
    pub dir: bool,
    /// A link (`disk::Entry::link`). Said only when it is one, so that a far end that is older says nothing of it and is read as before, and an older window is told nothing it does not know.
    #[serde(default, skip_serializing_if = "is_unset")]
    pub link: bool,
    /// Where a link points as it says it (`disk::Entry::target`), for the row to show. Said only for a link that has one, on the same terms as `link`: a far end that is older says nothing of it,
    /// and a window that is older lets it be.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target: Option<String>,
}

fn nothing(count: &usize) -> bool {
    *count == 0
}

fn is_unset(flag: &bool) -> bool {
    !*flag
}

/// What the far end says to a question: only what the question was for.
#[derive(Serialize, Deserialize, Debug, Clone, Default, PartialEq)]
pub struct Told {
    pub id: u64,
    /// Why there is no answer.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub root: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub branch: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub home: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub items: Vec<Item>,
    #[serde(default, skip_serializing_if = "nothing")]
    pub more: usize,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub files: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub words: Vec<complete::Candidate>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub changes: Vec<disk::Change>,
    /// Of the files that a `Question::Gone` named, those that the far end looked for on its own disk and found nothing at (`disk::gone_under`), by the names it was given. Only what is known not to be there is told, so silence is
    /// no word of a file: it may be there, may be out of sight, or may not have been asked about. A far end that is older says none, and a window that is older lets every file be.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub gone: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seen: Option<disk::Seen>,
    #[serde(default, skip_serializing_if = "HashMap::is_empty")]
    pub counts: HashMap<String, crate::diff::Count>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub earlier: Vec<crate::sessions::Told>,
    /// What the far end's Threads used. Read row by row (`thread_usage::rows_that_read`): a row of an agent that this build has no card for is
    /// left out, and does not cost the whole answer, and with it every other row, as it did.
    #[serde(default, skip_serializing_if = "Vec::is_empty", deserialize_with = "crate::thread_usage::rows_that_read")]
    pub used: Vec<crate::sessions::UsedTold>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub askers: Vec<asked::AskerTold>,
    /// The programs of the chat list that are on the far end, by name, in order (`Question::Askers`). None from a far end that does not say: that is not the same as one that has none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub found: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub listed: Vec<crate::acp::Listed>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub glance: Option<disk::Glance>,
    /// When `Question::Project` was asked for a folder inside a linked worktree copy, the copy's working root (`root` is
    /// the main project root).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project_copy: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub load: Option<crate::loadmeter::Reading>,
    /// The files that say the words of a `Question::Text`, as `text_find::find` tells them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<crate::text_find::Found>,
    /// How the far end stands for new work (`Question::Fit`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fit: Option<crate::dispatch::facts::Facts>,
}

/// Whether what a far end gave is the name of one thing in a folder: not a path (`../..`, `/etc`, `a/b`), and with no character
/// that is a control in it. A name that is joined to a folder is the folder's only if it is this.
fn is_plain_name(name: &str) -> bool {
    !name.is_empty() && name != "." && name != ".." && !name.contains('/') && !name.chars().any(char::is_control)
}

/// Whether what a far end gave is a path of a project, from its root: made of plain names, and going down from it.
fn is_path_down(path: &str) -> bool {
    !path.is_empty() && path.split('/').all(is_plain_name)
}

impl Told {
    /// What a folder has, as the tree of the files takes it: the paths are the
    /// folder's with the name. What is not a name of one thing in it (a far end can say any) is left out.
    pub fn listing(&self, dir: &Path) -> disk::Listing {
        // The folder is on the computer that was asked, whatever system the window is of: a name is put in it as that computer writes it, and one that its
        // disk cannot have (a Windows one with a `\` or a `:` in it is a way out of the folder) is not a thing of it.
        let style = crate::far_path::style_of_dir(dir);
        disk::Listing {
            entries: self
                .items
                .iter()
                .filter(|item| is_plain_name(&item.name) && style.keeps(&item.name))
                // The far end lists a folder without what the ignore files leave out (`disk::list`), so none of what it says is told apart as ignored.
                .map(|item| disk::Entry {
                    path: crate::far_path::join(dir, &item.name),
                    name: item.name.clone(),
                    dir: item.dir,
                    link: item.link,
                    // What the far end says of where something leads is the words of a link and of nothing else; the row shows them as text, on one line, cut where the row cuts them.
                    target: item.target.clone().filter(|_| item.link),
                    ignored: false,
                })
                .collect(),
            more: self.more,
            shut: None,
        }
    }

    /// What a far end says, without what cannot be a thing of what it was asked about: a file that is not a path down from the
    /// root, and a session whose id is not a name or whose folder is not a full path without dots (a name with a control in it
    /// reaches the shell the user types in, and one with `..` is a place that is not the project's).
    fn tidy(&mut self) {
        self.items.retain(|item| is_plain_name(&item.name));
        self.files.retain(|path| is_path_down(path));
        self.gone.retain(|path| is_path_down(path));
        self.earlier.retain(|session| is_plain_name(&session.id) && is_full_path(&session.cwd));
        if let Some(text) = &mut self.text {
            text.tidy(is_path_down);
        }
    }
}

/// Whether what a far end gave is a full path of a folder, as its own system writes one, made of plain names: a Mac's or a Linux's from `/`, and Windows's
/// from a drive (`C:\work`) or a share (`\\box\share`), cut at either separator. A `..` or a control character in it is not one (see `is_plain_name`).
fn is_full_path(path: &str) -> bool {
    use crate::far_path::Style;
    let plain = |part: &str| part.is_empty() || is_plain_name(part);
    match Style::of(path) {
        Some(Style::Posix) => path[1..].split('/').all(plain),
        Some(Style::Windows) => path.split(['/', '\\']).all(plain),
        None => false,
    }
}

fn home() -> Option<String> {
    crate::procinfo::home().map(|home| home.to_string_lossy().into_owned())
}

/// What the far end answers to a question, from what is on this computer.
#[cfg(test)]
pub fn answer(question: &Question) -> Told {
    answer_in(question, &asked::Place::here)
}

/// What the far end answers to a question, from what is on this computer, and from `place` for the questions about
/// agents (it is asked for only by those: it is this computer's config and path, but for a test).
pub fn answer_in(question: &Question, place: &dyn Fn() -> asked::Place) -> Told {
    let mut told = Told::default();
    match question {
        // The questions that read one folder of the disk (and `Gone`, which looks at names under a project) are answered under `stalled`: a folder that does not answer is let go of after a moment, and holds no more of this program than one thread.
        Question::Root { dir } => {
            let asked = std::path::PathBuf::from(dir);
            let home_text = home();
            told = stalled::answer(stalled::Ask::Root, dir, move || {
                let root = disk::root_of(&asked);
                Told { branch: disk::branch_of(&root), root: Some(root.to_string_lossy().into_owned()), home: home_text, ..Told::default() }
            });
        }
        Question::Project { dir } => {
            let asked = std::path::PathBuf::from(dir);
            let (home_dir, home_text) = (crate::procinfo::home(), home());
            told = stalled::answer(stalled::Ask::Project, dir, move || {
                let mut told = Told { home: home_text, ..Told::default() };
                if let Some(found) = crate::projects::find(&asked, home_dir.as_deref()) {
                    told.root = Some(found.root.to_string_lossy().into_owned());
                    told.branch = found.branch;
                    told.project_copy = found.copy.map(|copy| copy.to_string_lossy().into_owned());
                }
                told
            });
        }
        Question::List { dir } => {
            let asked = std::path::PathBuf::from(dir);
            told = stalled::answer(stalled::Ask::List, dir, move || {
                let listing = disk::list(&asked);
                Told {
                    items: listing.entries.into_iter().map(|entry| Item { name: entry.name, dir: entry.dir, link: entry.link, target: entry.target }).collect(),
                    more: listing.more,
                    ..Told::default()
                }
            });
        }
        Question::Index { root } => told.files = disk::index(Path::new(root)),
        Question::Text { root, words } => told.text = Some(crate::text_find::find(Path::new(root), words, &|| false)),
        Question::Branch { root } => {
            let asked = std::path::PathBuf::from(root);
            told = stalled::answer(stalled::Ask::Branch, root, move || Told { branch: disk::branch_of(&asked), ..Told::default() });
        }
        Question::Home => told.home = home(),
        Question::Status { root } => match disk::status(Path::new(root)) {
            Ok(changes) => told.changes = changes,
            Err(problem) => told.error = Some(problem),
        },
        Question::Gone { root, names } => {
            let asked = std::path::PathBuf::from(root);
            let names: Vec<String> = names.iter().take(MOST_GONE).cloned().collect();
            // Read as the questions about one folder are, so that a disk that does not answer holds one thread, but not kept for the next question once it is let go of: only what the disk says now is of use (`stalled::answer_now`).
            told = stalled::answer_now(stalled::Ask::Gone, root, move || Told { gone: disk::gone_under(&asked, &names), ..Told::default() });
        }
        Question::Look { root, path, mark } => told.seen = Some(disk::seen(Path::new(root), path, *mark)),
        Question::Counts { root } => {
            let root = Path::new(root);
            told.counts = disk::counts(root, &disk::status(root).unwrap_or_default());
        }
        Question::Earlier { root, most } => told.earlier = crate::sessions::earlier_here(Path::new(root), (*most).min(MOST_EARLIER)),
        Question::Used { roots, most, days } => {
            let roots: Vec<std::path::PathBuf> = roots.iter().take(MOST_ROOTS).map(std::path::PathBuf::from).collect();
            let within = (*days > 0).then(|| Duration::from_secs(u64::from(*days) * 86_400));
            told.used = crate::sessions::used_here(&roots, (*most).min(MOST_USED), within);
        }
        Question::Glance { root, path } => {
            if is_path_down(path) {
                match disk::glance(Path::new(root), path, disk::GLANCE_BYTES, disk::GLANCE_LINES) {
                    Ok(glance) => told.glance = Some(glance),
                    Err(why) => told.error = Some(why),
                }
            } else {
                told.error = Some("That is not a file of the project.".to_string());
            }
        }
        Question::Askers => {
            let place = place();
            told.askers = place.askers_told();
            let mut found: Vec<String> = place.found.iter().cloned().collect();
            found.sort();
            told.found = Some(found);
        }
        Question::AskedSessions { dir, agent, click } => match place().ask(dir, agent, *click) {
            Ok(listed) => told.listed = listed,
            Err(why) => told.error = Some(why),
        },
        Question::Complete { dir, line, shell } => {
            let kind = shell.as_deref().and_then(crate::history::Kind::of).unwrap_or(crate::history::Kind::Zsh);
            // The aliases of the user's own zsh are asked for once, as they are
            // where the window is: `gco <Tab>` offers branches.
            if kind == crate::history::Kind::Zsh {
                complete::refresh_aliases();
            }
            match complete::candidates_in(kind, Path::new(dir), line) {
                Ok(words) => told.words = words,
                Err(problem) => told.error = Some(problem),
            }
        }
        Question::Fit { dirs, agent } => told.fit = Some(crate::dispatch::real::fit_here(&dirs[..dirs.len().min(MOST_ROOTS)], agent)),
        Question::Load => {
            let mut sampler = crate::loadmeter::Sampler::far();
            match sampler.sample() {
                Some(reading) => told.load = Some(reading),
                None => told.error = Some("could not read system load".to_string()),
            }
        }
    }
    told
}

/// How many questions are answered at once; another waits for one of them. A window that asks about many folders keeps no more out than this. A question that reads one folder lets go of it after a
/// moment (`stalled`), so a folder that does not answer holds one of these for that moment and no longer.
pub(crate) const AT_ONCE: usize = 8;

/// The most sessions that are told of at once.
const MOST_EARLIER: usize = 40;

/// The most sessions of each project that are read for what they used: the Usage block can ask for 30 days, and a busy month of a
/// project is more than `MOST_EARLIER`. Each is read once for as long as its file is the same (`sessions::digest`).
const MOST_USED: usize = 600;

/// The most projects whose sessions are asked about in one question.
const MOST_ROOTS: usize = 16;

/// The most files that one `Question::Gone` is answered for: a window asks about no more than this, and a far end looks at no more, so the line of a question and the time it takes stay what they are for a few files.
/// What a person has picked past them is not asked about, and is let be.
pub(crate) const MOST_GONE: usize = 1000;

/// Answers the questions that come, a line each, in lines of its own: not in
/// the order they were asked, for a long one (every file of a project) should
/// not keep a short one waiting.
pub fn serve(input: impl Read, output: impl Write + Send + 'static) -> io::Result<()> {
    serve_in(input, output, Arc::new(asked::Place::here))
}

/// `serve`, with the place that the questions about agents are answered from (see `answer_in`).
pub fn serve_in(
    input: impl Read,
    output: impl Write + Send + 'static,
    place: Arc<dyn Fn() -> asked::Place + Send + Sync>,
) -> io::Result<()> {
    let output = Arc::new(Mutex::new(output));
    let say = {
        let output = output.clone();
        move |told: &Told| {
            let Ok(mut line) = serde_json::to_vec(told) else { return };
            line.push(b'\n');
            if let Ok(mut output) = output.lock() {
                let _ = output.write_all(&line).and_then(|()| output.flush());
            }
        }
    };
    {
        let mut output = output.lock().map_err(|_| io::Error::other("the output is gone"))?;
        output.write_all(format!("{READY} {VERSION}\n").as_bytes())?;
        output.flush()?;
    }
    let busy = Arc::new(AtomicUsize::new(0));
    let load_sampler = Arc::new(Mutex::new(crate::loadmeter::Sampler::far()));
    let mut questions = BufReader::new(input);
    let mut bytes = Vec::new();
    loop {
        // A line is read as bytes, to its end and no further than a question goes: what is not text, or is longer, is no question and is said to be
        // none, where a reader of lines that stops at it stops hearing a window that is alive.
        let line = match read_line_capped(&mut questions, &mut bytes, MOST_QUESTION)? {
            LineRead::End => break,
            LineRead::Line => String::from_utf8(std::mem::take(&mut bytes)).ok(),
            LineRead::Long => None,
        };
        let Some(line) = line else {
            say(&Told { error: Some("that is not a question".to_string()), ..Told::default() });
            continue;
        };
        if line.trim().is_empty() {
            continue;
        }
        let value: serde_json::Value = match serde_json::from_str(&line) {
            Ok(value) => value,
            Err(_) => {
                say(&Told { error: Some("that is not a question".to_string()), ..Told::default() });
                continue;
            }
        };
        let id = value.get("id").and_then(serde_json::Value::as_u64).unwrap_or(0);
        let Ok(asked) = serde_json::from_value::<Asked>(value) else {
            // A newer window asks what this program does not know.
            say(&Told { id, error: Some("this program does not know that question".to_string()), ..Told::default() });
            continue;
        };
        if matches!(asked.question, Question::Load) {
            let mut told = Told { id: asked.id, ..Told::default() };
            let sampled = load_sampler
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .sample();
            match sampled {
                Some(reading) => told.load = Some(reading),
                None => told.error = Some("could not read system load".to_string()),
            }
            say(&told);
            continue;
        }
        let reply = {
            let say = say.clone();
            let place = place.clone();
            move || {
                let mut told = answer_in(&asked.question, &*place);
                told.id = asked.id;
                say(&told);
            }
        };
        if busy.load(Ordering::SeqCst) >= AT_ONCE {
            reply();
            continue;
        }
        busy.fetch_add(1, Ordering::SeqCst);
        let counted = busy.clone();
        let spawned = std::thread::Builder::new().name("far answer".into()).spawn(move || {
            reply();
            counted.fetch_sub(1, Ordering::SeqCst);
        });
        if spawned.is_err() {
            busy.fetch_sub(1, Ordering::SeqCst);
        }
    }
    Ok(())
}

/// `cursio --far`: the far end, on standard input and output.
pub fn run() -> io::Result<()> {
    // Standard output is only ever protocol from here on (`stdio::protocol_out`).
    let out = crate::stdio::protocol_out()?;
    serve(io::stdin(), out)
}

// ---- the window's side ---------------------------------------------------------------

/// How long one question may take, with the connection it needs.
const PATIENCE: Duration = Duration::from_secs(45);

/// How long after a connection failed it is not tried again: what is asked in
/// the meantime is told it failed. A connection that fails again and again is
/// tried less often, up to `LONGEST`: a computer that refuses is not knocked at
/// every few seconds.
const RETRY: Duration = Duration::from_secs(5);
const LONGEST: Duration = Duration::from_secs(60);

/// How much of what ssh complained about is kept.
const KEEP: usize = 4000;

/// How long a connection has to say it is there.
const CONNECT: Duration = Duration::from_secs(25);

/// What is done with an answer, when it comes: on a thread of the connection,
/// so it must not wait for anything.
pub type Done = Box<dyn FnOnce(Result<Told, String>) + Send>;

/// A connection to the far end: what is said to it, what it says, what it
/// complained about, and how to hang up.
pub struct Line {
    pub input: Box<dyn Write + Send>,
    pub output: Box<dyn Read + Send>,
    pub said: Arc<Mutex<String>>,
    pub hang_up: Box<dyn FnMut() + Send>,
}

/// How a connection is made, as many times as it takes.
pub type Dial = Arc<dyn Fn() -> io::Result<Line> + Send + Sync>;

struct Waiting {
    id: u64,
    line: String,
    done: Done,
    until: Instant,
}

/// A question that was asked, and is waited for until `until`: past that it is told there is no answer, and is not kept.
struct Pending {
    done: Done,
    until: Instant,
}

type Answers = Arc<Mutex<HashMap<u64, Pending>>>;

/// How often the questions that were not answered in their time are looked for.
const WATCH: Duration = Duration::from_millis(500);

/// How long a connection that is up when the computer wakes has to answer the one thing that it is asked then (`Far::look`): as long as the session
/// is given to answer its heartbeat (`session::Pace::FAR`).
const AFTER_SLEEP: Duration = Duration::from_secs(10);

enum State {
    /// Not tried yet.
    Idle,
    /// Being made, after so many tries that failed in a row: what is asked
    /// meanwhile waits.
    Connecting(Vec<Waiting>, u32),
    Up(Up),
    /// It did not work, when, why, and how many times in a row. Asked again
    /// after a while, a longer while each time, unless a person has to see to
    /// what is wrong first (`waits_for_a_person`).
    Down(Instant, String, u32),
    /// The computer was let go of (`Far::close`): nothing is dialled again.
    Closed,
}

struct Up {
    to: mpsc::Sender<String>,
    answers: Answers,
    hang_up: Box<dyn FnMut() + Send>,
}

/// The far end of a computer, as the window asks it. Connected when the first
/// question comes, and again when the connection broke and it is a while ago.
pub struct Far {
    host: String,
    dial: Dial,
    retry: Duration,
    /// How long a question may wait for its answer (`send`), unless it is asked to wait longer or shorter.
    patience: Duration,
    me: Weak<Far>,
    state: Mutex<State>,
    next: AtomicU64,
}

impl Far {
    /// The far end of a machine of the config.
    pub fn new(machine: &MachineConfig) -> Arc<Far> {
        let machine = machine.clone();
        let host = machine.host.clone();
        Far::over(host, RETRY, Arc::new(move || crate::remote::dial_far(&machine)))
    }

    /// The far end over a connection that is made some other way.
    pub fn over(host: String, retry: Duration, dial: Dial) -> Arc<Far> {
        Far::over_within(host, retry, PATIENCE, dial)
    }

    /// The same, where a question that is not answered in `patience` is told there is no answer.
    pub fn over_within(host: String, retry: Duration, patience: Duration, dial: Dial) -> Arc<Far> {
        Arc::new_cyclic(|me| Far {
            host,
            dial,
            retry,
            patience,
            me: me.clone(),
            state: Mutex::new(State::Idle),
            next: AtomicU64::new(1),
        })
    }

    /// The computer it asks, as the config calls its host.
    pub fn host(&self) -> &str {
        &self.host
    }

    fn state(&self) -> std::sync::MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// How long it is not tried again, after it failed so many times in a row.
    fn pause(&self, failures: u32) -> Duration {
        self.retry.saturating_mul(1 << failures.saturating_sub(1).min(10)).min(LONGEST.max(self.retry))
    }

    /// Asks a question; `done` is called with the answer, or with why there is
    /// none (a far end that does not answer in time is one). It does not wait: the
    /// connection is made, if it is not there, on a thread of its own.
    pub fn send(&self, question: Question, done: impl FnOnce(Result<Told, String>) + Send + 'static) {
        self.send_within(question, self.patience, done);
    }

    /// The same, for a question that is given so long to be answered, which is as long as the one who asked it waits.
    pub fn send_within(&self, question: Question, patience: Duration, done: impl FnOnce(Result<Told, String>) + Send + 'static) {
        let until = Instant::now() + patience;
        let id = self.next.fetch_add(1, Ordering::SeqCst);
        let Ok(mut line) = serde_json::to_string(&Asked { id, question }) else {
            done(Err("that cannot be asked".to_string()));
            return;
        };
        line.push('\n');
        let done: Done = Box::new(done);
        let mut state = self.state();
        match &mut *state {
            State::Up(up) => {
                up.answers.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).insert(id, Pending { done, until });
                if up.to.send(line).is_err() {
                    // The writing end is gone: the reading end will say so.
                    let answers = up.answers.clone();
                    drop(state);
                    self.broke(&answers, "the connection was lost".to_string());
                }
            }
            State::Connecting(waiting, _) => waiting.push(Waiting { id, line, done, until }),
            State::Down(at, why, failures) if waits_for_a_person(why) || at.elapsed() < self.pause(*failures) => {
                let why = why.clone();
                drop(state);
                done(Err(why));
            }
            State::Closed => {
                drop(state);
                done(Err(format!("{} was let go of", self.host)));
            }
            State::Idle | State::Down(..) => {
                let failures = match &*state {
                    State::Down(_, _, failures) => *failures,
                    _ => 0,
                };
                *state = State::Connecting(vec![Waiting { id, line, done, until }], failures);
                drop(state);
                self.connect();
            }
        }
    }

    /// Asks, and waits for the answer. Not for the thread of the window.
    pub fn ask(&self, question: Question) -> Result<Told, String> {
        self.ask_within(question, self.patience)
    }

    /// Asks, and waits so long for the answer: for a question that is to take longer than the rest (an agent that is
    /// run there is given a minute and more).
    pub fn ask_within(&self, question: Question, patience: Duration) -> Result<Told, String> {
        let (tx, rx) = mpsc::channel();
        self.send_within(question, patience, move |told| {
            let _ = tx.send(told);
        });
        match rx.recv_timeout(patience) {
            Ok(told) => told,
            Err(RecvTimeoutError::Timeout) => Err(no_answer(&self.host)),
            Err(RecvTimeoutError::Disconnected) => Err("the connection was lost".to_string()),
        }
    }

    /// Asks many questions at once, and waits for all the answers, in the
    /// order of the questions. Not for the thread of the window.
    pub fn ask_all(&self, questions: Vec<Question>) -> Vec<Result<Told, String>> {
        let (tx, rx) = mpsc::channel();
        let count = questions.len();
        for (at, question) in questions.into_iter().enumerate() {
            let tx = tx.clone();
            self.send(question, move |told| {
                let _ = tx.send((at, told));
            });
        }
        drop(tx);
        let mut answers: Vec<Option<Result<Told, String>>> = (0..count).map(|_| None).collect();
        let until = Instant::now() + self.patience;
        for _ in 0..count {
            let left = until.saturating_duration_since(Instant::now());
            match rx.recv_timeout(left) {
                Ok((at, told)) => answers[at] = Some(told),
                Err(_) => break,
            }
        }
        answers
            .into_iter()
            .map(|answer| answer.unwrap_or_else(|| Err(no_answer(&self.host))))
            .collect()
    }

    /// A person asked for it to be tried again (a login was seen to, Cursio was put there, "Try again" was pressed), or the session of the same
    /// computer is up again: a connection that was given up on, or is waiting out its while, is made again by the next question, with no while to
    /// wait for. Only a connection that is down is touched: one that is up or being made is left as it is, so nothing is dialled twice.
    pub fn try_again(&self) {
        let mut state = self.state();
        if matches!(&*state, State::Down(..)) {
            *state = State::Idle;
        }
    }

    /// Asks a connection that is up whether it still answers, and cuts it when it says nothing within `within`. After a sleep or a change of
    /// network the keep-alive of ssh takes 45 s to see that a connection is dead, and one that a sleeping computer left behind may not be seen by it
    /// at all: every question waits out its patience on it until then. A far end that answers with an error is there, and is left alone. What is
    /// asked after the cut makes a connection again, after the short while that any failure has, and nothing that was asked is asked again: those
    /// that waited on the old one are told why. A connection that is being made, is down, was never asked for or was let go of is left as it
    /// is: nothing is dialled for a look.
    pub fn look(&self, within: Duration) {
        let id = self.next.fetch_add(1, Ordering::SeqCst);
        let Ok(mut line) = serde_json::to_string(&Asked { id, question: Question::Home }) else { return };
        line.push('\n');
        let state = self.state();
        let State::Up(up) = &*state else { return };
        let (answers, me, said) = (up.answers.clone(), self.me.clone(), no_answer(&self.host));
        let done: Done = Box::new(move |told| {
            if let (Err(why), Some(far)) = (told, me.upgrade())
                && why == said
            {
                far.broke(&answers, why);
            }
        });
        up.answers.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).insert(id, Pending { done, until: Instant::now() + within });
        let _ = up.to.send(line);
    }

    /// The session of the same computer is up again after it was lost: the network that went or changed may have left this connection half open, which ssh's keep-alive takes 45 s to see, and
    /// every question would wait out its patience on it until then. It is asked after at once as it is after a sleep (`look`, given the same time to answer) and is cut when it says nothing;
    /// one that answers is left as it is, and one that is not up is not touched (`try_again` is for that one).
    pub fn look_after_return(&self) {
        self.look(AFTER_SLEEP);
    }

    /// The computer was let go of: what waits for it is told so, the connection is hung up, and nothing is dialled again, not for a question that
    /// a thread of the window asks a moment later.
    pub fn close(&self) {
        let old = std::mem::replace(&mut *self.state(), State::Closed);
        let why = format!("{} was let go of", self.host);
        match old {
            State::Up(mut up) => {
                (up.hang_up)();
                fail_all(&up.answers, &why);
            }
            State::Connecting(waiting, _) => {
                for Waiting { done, .. } in waiting {
                    done(Err(why.clone()));
                }
            }
            State::Idle | State::Down(..) | State::Closed => {}
        }
    }

    /// Makes the connection, on a thread of its own, and puts what waited on it.
    fn connect(&self) {
        let me = self.me.clone();
        let dial = self.dial.clone();
        let host = self.host.clone();
        let spawned = std::thread::Builder::new().name("far connect".into()).spawn(move || {
            let outcome = connect_to(&dial, &host);
            let Some(far) = me.upgrade() else { return };
            far.connected(outcome, me);
        });
        if spawned.is_err() {
            self.failed("a thread could not be made".to_string());
        }
    }

    fn connected(&self, outcome: Result<Connected, String>, me: Weak<Far>) {
        let connected = match outcome {
            Ok(connected) => connected,
            Err(why) => {
                self.failed(why);
                return;
            }
        };
        let Connected { line, mut lines } = connected;
        let answers: Answers = Arc::new(Mutex::new(HashMap::new()));
        let (to, written) = mpsc::channel::<String>();
        // What is said goes out in order, on a thread, so that a connection that is
        // stuck stops that thread and not the window.
        let mut input = line.input;
        let _ = std::thread::Builder::new().name("far writer".into()).spawn(move || {
            while let Ok(text) = written.recv() {
                if input.write_all(text.as_bytes()).and_then(|()| input.flush()).is_err() {
                    break;
                }
            }
        });
        let waiting = {
            let mut state = self.state();
            let waiting = match std::mem::replace(&mut *state, State::Idle) {
                State::Connecting(waiting, _) => waiting,
                // Let go of while it was being made: what was made is not kept.
                State::Closed => {
                    *state = State::Closed;
                    drop(state);
                    let mut hang_up = line.hang_up;
                    hang_up();
                    return;
                }
                _ => Vec::new(),
            };
            *state = State::Up(Up { to: to.clone(), answers: answers.clone(), hang_up: line.hang_up });
            waiting
        };
        for Waiting { id, line: text, done, until } in waiting {
            answers.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).insert(id, Pending { done, until });
            let _ = to.send(text);
        }
        // A question that is not answered in its time is told so and let go of: a far end that stays and never answers one
        // would else keep it for ever, and whoever waited for it would wait as long. It ends when the connection has.
        let watching = Arc::downgrade(&answers);
        let late_host = self.host.clone();
        let waker = me.clone();
        let _ = std::thread::Builder::new().name("far patience".into()).spawn(move || {
            let mut clocks = crate::slept::Watch::new();
            loop {
                std::thread::sleep(WATCH);
                let Some(answers) = watching.upgrade() else { return };
                patience_turn(&answers, &late_host, clocks.woke().then_some((&waker, AFTER_SLEEP)));
            }
        });
        // What it says is given to those who asked, as it comes.
        let said = line.said.clone();
        let host = self.host.clone();
        let reading = answers.clone();
        let started = threads::named("far reader".to_string()).spawn(move || {
            let mut bytes = Vec::new();
            loop {
                // A line that is too long, or not text, is not an answer: the ones after it still are.
                match read_line_capped(&mut lines, &mut bytes, MOST_ANSWER) {
                    Ok(LineRead::End) | Err(_) => break,
                    Ok(LineRead::Long) => continue,
                    Ok(LineRead::Line) => {}
                }
                let Ok(mut told) = serde_json::from_slice::<Told>(&bytes) else { continue };
                told.tidy();
                let pending = reading.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).remove(&told.id);
                if let Some(Pending { done, .. }) = pending {
                    done(match told.error.clone() {
                        Some(problem) => Err(problem),
                        None => Ok(told),
                    });
                }
            }
            // The end: what was not answered never will be.
            std::thread::sleep(Duration::from_millis(100));
            let why = trouble_of(&said.lock().map(|text| text.clone()).unwrap_or_default(), &host);
            if let Some(far) = me.upgrade() {
                far.broke(&reading, why);
            } else {
                fail_all(&reading, &why);
            }
        });
        // A connection that no thread reads would stay up and never answer, to a computer that then looks as if it were there.
        if started.is_err() {
            self.broke(&answers, "a thread could not be made".to_string());
        }
    }

    /// The connection could not be made: what waited is told, and the next
    /// question after a while tries again.
    fn failed(&self, why: String) {
        let waiting = {
            let mut state = self.state();
            let (waiting, failures) = match std::mem::replace(&mut *state, State::Idle) {
                State::Connecting(waiting, failures) => (waiting, failures),
                // Let go of while it was being made: it stays so, and `close` told what waited.
                State::Closed => {
                    *state = State::Closed;
                    return;
                }
                _ => (Vec::new(), 0),
            };
            *state = State::Down(Instant::now(), why.clone(), failures.saturating_add(1));
            waiting
        };
        for Waiting { done, .. } in waiting {
            done(Err(why.clone()));
        }
    }

    /// The connection ended: everything that was asked of it and not answered
    /// is told why.
    fn broke(&self, answers: &Answers, why: String) {
        {
            let mut state = self.state();
            if let State::Up(up) = &mut *state
                && Arc::ptr_eq(&up.answers, answers)
            {
                (up.hang_up)();
                // It was there, and is gone: that is one failure, not the one more of a run of them.
                *state = State::Down(Instant::now(), why.clone(), 1);
            }
        }
        fail_all(answers, &why);
    }
}

impl Drop for Far {
    fn drop(&mut self) {
        let state = self.state.get_mut().unwrap_or_else(|poisoned| poisoned.into_inner());
        if let State::Up(up) = state {
            (up.hang_up)();
        }
    }
}

/// The questions that are not answered by `now`, taken out of the ones that wait: what is done with each is done by the caller, not
/// with the lock held.
fn take_late(answers: &Answers, now: Instant) -> Vec<Done> {
    let mut waiting = answers.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let late: Vec<u64> = waiting.iter().filter(|(_, pending)| pending.until <= now).map(|(id, _)| *id).collect();
    late.into_iter().filter_map(|id| waiting.remove(&id)).map(|pending| pending.done).collect()
}

/// What the thread that keeps the patience of the questions does at each turn: what was not answered in its time is told so, and when the computer
/// slept since the turn before, the connection is asked after at once (`Far::look`, given `within` to answer). The file connection looks after
/// itself in this, as the session does in its heartbeat and a forward in its wait: one of them failing leaves the others as they are.
fn patience_turn(answers: &Answers, host: &str, slept: Option<(&Weak<Far>, Duration)>) {
    for done in take_late(answers, Instant::now()) {
        done(Err(no_answer(host)));
    }
    if let Some((far, within)) = slept
        && let Some(far) = far.upgrade()
    {
        far.look(within);
    }
}

fn fail_all(answers: &Answers, why: &str) {
    let all: Vec<Done> = answers.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).drain().map(|(_, pending)| pending.done).collect();
    for done in all {
        done(Err(why.to_string()));
    }
}

struct Connected {
    line: Line,
    lines: BufReader<Box<dyn Read + Send>>,
}

/// Dials, and waits for the far end to say it is ready.
fn connect_to(dial: &Dial, host: &str) -> Result<Connected, String> {
    let mut line = dial().map_err(|error| error.to_string())?;
    let output = std::mem::replace(&mut line.output, Box::new(io::empty()));
    let (found, ready) = mpsc::channel();
    let said = line.said.clone();
    // What comes before the line that says it is ready is the login's own talk.
    let reader = std::thread::Builder::new().name("far ready".into()).spawn(move || {
        let mut lines = BufReader::new(output);
        let mut bytes = Vec::new();
        loop {
            // What comes before the ready line is the login's talk, and as long as it likes: only a bounded part of a line is looked at.
            match read_line_capped(&mut lines, &mut bytes, 4096) {
                Ok(LineRead::End) | Err(_) => {
                    let _ = found.send(None);
                    return;
                }
                Ok(LineRead::Long) => continue,
                Ok(LineRead::Line) => {}
            }
            let text = String::from_utf8_lossy(&bytes);
            if text.trim_end().strip_prefix(READY).is_some_and(|rest| rest.is_empty() || rest.starts_with(' ')) {
                let _ = found.send(Some(lines));
                return;
            }
        }
    });
    if reader.is_err() {
        (line.hang_up)();
        return Err("a thread could not be made".to_string());
    }
    match ready.recv_timeout(CONNECT) {
        Ok(Some(lines)) => Ok(Connected { line, lines }),
        Ok(None) => {
            // It ended without being ready: what it complained about says why.
            std::thread::sleep(Duration::from_millis(200));
            let text = said.lock().map(|text| text.clone()).unwrap_or_default();
            (line.hang_up)();
            Err(trouble_of(&text, host))
        }
        Err(_) => {
            (line.hang_up)();
            Err(format!("{host} did not answer in time"))
        }
    }
}

/// What a question is told that was not answered in its time.
fn no_answer(host: &str) -> String {
    format!("{host} did not answer")
}

/// Whether what a connection said when it failed is what no waiting mends: a login that is refused, a host key that is not trusted, no Cursio
/// there, a Cursio there that is older than this one (`remote::Needs`). A connection that is tried again by itself then only repeats the refusal,
/// and a computer that is refused again and again may shut its door for longer: it is not dialled again until a person asks for it (`Far::try_again`).
/// A question of ssh that nobody answered is none of these: ssh is never asked here, and asking again is the cure for that one.
pub fn waits_for_a_person(why: &str) -> bool {
    is_older(why) || crate::remote::needs_of(why).is_some_and(|needs| needs != crate::remote::Needs::Unanswered)
}

/// Whether an error that was told is the far end saying it does not know the question, which an older Cursio does
/// (`explained` says it in words, and that is it as well).
pub fn is_older(error: &str) -> bool {
    error.contains("does not know that question") || error.contains("older than this one")
}

/// What an answer that is an error says, in words for a person: a Cursio that
/// does not know the question is an older one.
pub fn explained(error: &str, host: &str) -> String {
    if error.contains("does not know that question") {
        return format!(
            "Cursio on {host} is older than this one, and cannot tell that yet. \
             Put this one there (Settings, Computers)."
        );
    }
    error.to_string()
}

/// What went wrong, in words: an older Cursio there does not know the word,
/// and the rest is what ssh says.
pub fn trouble_of(said: &str, host: &str) -> String {
    if said.contains("unknown option") && said.contains("--far") {
        return format!(
            "Cursio on {host} is older than this one, and cannot show its files yet. \
             Put this one there (Settings, Computers)."
        );
    }
    crate::remote::explain(said, host)
}

/// A connection to the far end by ssh, for a machine of the config.
pub fn dial_ssh(mut child: std::process::Child) -> io::Result<Line> {
    let (Some(stdin), Some(stdout), Some(stderr)) = (child.stdin.take(), child.stdout.take(), child.stderr.take())
    else {
        let _ = child.kill();
        return Err(io::Error::other("ssh gave no way to talk to it"));
    };
    let said = Arc::new(Mutex::new(String::new()));
    {
        let said = said.clone();
        let _ = std::thread::Builder::new().name("far errors".into()).spawn(move || {
            let mut stderr = stderr;
            let mut chunk = [0_u8; 1024];
            while let Ok(read) = stderr.read(&mut chunk) {
                if read == 0 {
                    break;
                }
                let mut said = said.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
                if said.len() < KEEP {
                    said.push_str(&String::from_utf8_lossy(&chunk[..read]));
                }
            }
        });
    }
    let mut child = Some(child);
    Ok(Line {
        input: Box::new(stdin),
        output: Box::new(stdout),
        said,
        hang_up: Box::new(move || {
            if let Some(mut child) = child.take() {
                let _ = child.kill();
                // Not left as a zombie.
                let _ = std::thread::Builder::new().name("far reaper".into()).spawn(move || {
                    let _ = child.wait();
                });
            }
        }),
    })
}

/// A path as the far end is asked of it.
pub fn text_of(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use crate::os_socket::Stream as UnixStream;
    use std::path::PathBuf;

    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("cursio-far-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn project(dir: &Path) {
        fs::create_dir_all(dir.join(".git")).unwrap();
        fs::write(dir.join(".git/HEAD"), "ref: refs/heads/far-branch\n").unwrap();
        fs::create_dir_all(dir.join("src")).unwrap();
        fs::write(dir.join("src/main.rs"), "").unwrap();
        fs::write(dir.join("Cargo.toml"), "").unwrap();
    }

    /// Says, as `SKIPPED`, that the test that runs ended early because of the place it runs in.
    fn skipped(why: &str) {
        let test = std::thread::current();
        println!("SKIPPED: {}: {why}", test.name().unwrap_or("a test"));
    }

    /// Whether git failed for the one reason a place can give that is not the code's: it was
    /// refused its hooks folder, which it says as `.../.git/hooks/: Operation not permitted`
    /// (the sandbox of an agent protects those). Nothing else that git says is that.
    fn hooks_refused(said: &Option<std::process::Output>) -> bool {
        said.as_ref().is_some_and(|said| {
            let stderr = String::from_utf8_lossy(&said.stderr);
            !said.status.success() && stderr.contains(".git/hooks") && stderr.contains("Operation not permitted")
        })
    }

    /// Whether the system refuses this program a pseudo terminal ("Operation not permitted", as
    /// the sandbox of an agent says it). The zsh that completes runs in one, and where it cannot
    /// have one it says nothing: this asks the system what zsh asked, once nothing has come back.
    #[cfg(unix)]
    fn pty_refused() -> bool {
        let (mut master, mut slave) = (0, 0);
        // SAFETY: the out-pointers are valid; no name, modes or size are asked for.
        let made = unsafe { libc::openpty(&mut master, &mut slave, std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut()) };
        if made == 0 {
            // SAFETY: both descriptors were just opened and are owned by nobody else.
            unsafe {
                libc::close(master);
                libc::close(slave);
            }
            return false;
        }
        io::Error::last_os_error().kind() == io::ErrorKind::PermissionDenied
    }

    /// A far end in this process, joined to the window's side by sockets, with
    /// `banner` said first as a login would. `dials` counts the connections.
    pub(super) fn there(banner: &'static str, dials: Arc<AtomicUsize>) -> Dial {
        there_in(banner, dials, Arc::new(asked::Place::here))
    }

    /// The same, with the agents that the far end can ask about being those of `place`.
    fn there_in(banner: &'static str, dials: Arc<AtomicUsize>, place: Arc<dyn Fn() -> asked::Place + Send + Sync>) -> Dial {
        Arc::new(move || {
            dials.fetch_add(1, Ordering::SeqCst);
            let (window_in, far_in) = UnixStream::pair()?;
            let (far_out, window_out) = UnixStream::pair()?;
            let mut talk = far_out.try_clone()?;
            let place = place.clone();
            std::thread::spawn(move || {
                let _ = talk.write_all(banner.as_bytes());
                let _ = serve_in(far_in, far_out, place);
            });
            let hangs = window_in.try_clone()?;
            let hangs_too = window_out.try_clone()?;
            Ok(Line {
                input: Box::new(window_in),
                output: Box::new(window_out),
                said: Arc::new(Mutex::new(String::new())),
                hang_up: Box::new(move || {
                    let _ = hangs.shutdown(std::net::Shutdown::Both);
                    let _ = hangs_too.shutdown(std::net::Shutdown::Both);
                }),
            })
        })
    }

    /// A far end that says it is ready, reads what it is asked, and never answers.
    pub(super) fn silent() -> Dial {
        Arc::new(|| {
            let (window_in, mut far_in) = UnixStream::pair()?;
            let (far_out, window_out) = UnixStream::pair()?;
            let mut talk = far_out.try_clone()?;
            std::thread::spawn(move || {
                let _ = talk.write_all(format!("{READY} {VERSION}\n").as_bytes());
                let mut asked = Vec::new();
                let _ = far_in.read_to_end(&mut asked);
                drop(far_out);
            });
            let hangs = window_in.try_clone()?;
            let hangs_too = window_out.try_clone()?;
            Ok(Line {
                input: Box::new(window_in),
                output: Box::new(window_out),
                said: Arc::new(Mutex::new(String::new())),
                hang_up: Box::new(move || {
                    let _ = hangs.shutdown(std::net::Shutdown::Both);
                    let _ = hangs_too.shutdown(std::net::Shutdown::Both);
                }),
            })
        })
    }

    /// How many questions the connection of `far` keeps for an answer.
    fn kept(far: &Far) -> usize {
        match &*far.state() {
            State::Up(up) => up.answers.lock().unwrap().len(),
            _ => 0,
        }
    }

    #[test]
    fn a_question_that_a_far_end_never_answers_is_not_kept_for_ever_by_the_connection() {
        let far = Far::over("devbox".into(), Duration::from_millis(50), silent());
        // Whoever waits for less than the far end has given up; what was asked is not left behind.
        let error = far.ask_within(Question::Home, Duration::from_millis(300)).unwrap_err();
        assert!(error.contains("did not answer"), "{error}");
        // Only a connection that is up keeps anything: a count taken before it is up would be 0 for any code.
        let until = Instant::now() + crate::testkit::slack_for(Duration::from_secs(10));
        while !matches!(&*far.state(), State::Up(_)) && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(20));
        }
        assert!(matches!(&*far.state(), State::Up(_)), "the connection never came up");
        let until = Instant::now() + crate::testkit::slack_for(Duration::from_secs(10));
        while kept(&far) > 0 && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(50));
        }
        assert_eq!(kept(&far), 0, "the question was kept for ever");
    }

    #[test]
    fn a_question_that_a_far_end_never_answers_is_told_so_when_its_time_is_over() {
        let far = Far::over_within("devbox".into(), Duration::from_millis(50), Duration::from_millis(300), silent());
        // The one who asked is told, with no one asking again and no one waiting for it.
        let (tx, rx) = mpsc::channel();
        far.send(Question::Home, move |told| {
            let _ = tx.send(told);
        });
        let told = rx.recv_timeout(crate::testkit::slack_for(Duration::from_secs(10))).expect("the question was never given up on");
        assert!(told.unwrap_err().contains("did not answer"));
        assert_eq!(kept(&far), 0);
        // One that is given longer is not told early; the connection is still there for what is asked next.
        let (tx, rx) = mpsc::channel();
        far.send_within(Question::Home, Duration::from_secs(60), move |told| {
            let _ = tx.send(told);
        });
        assert!(rx.recv_timeout(Duration::from_millis(1500)).is_err(), "told before its time");
        assert_eq!(kept(&far), 1);
    }

    #[test]
    fn a_connection_that_no_thread_can_be_made_to_read_is_not_left_up_with_nothing_to_hear_it() {
        let far = Far::over("devbox".into(), Duration::from_secs(60), silent());
        let connected = connect_to(&silent(), "devbox").expect("the stand-in says it is ready");
        let (tx, rx) = mpsc::channel();
        let waiting = Waiting {
            id: 1,
            line: "{}\n".to_string(),
            done: Box::new(move |told| {
                let _ = tx.send(told);
            }),
            until: Instant::now() + Duration::from_secs(600),
        };
        *far.state() = State::Connecting(vec![waiting], 0);
        let refused = crate::testkit::server::threads::refuse("far reader");
        far.connected(Ok(connected), far.me.clone());
        drop(refused);
        assert!(matches!(&*far.state(), State::Down(..)), "a connection that nothing reads was left up");
        let told = rx.recv_timeout(crate::testkit::slack_for(Duration::from_secs(10))).expect("what waited was never told");
        assert!(told.is_err(), "{told:?}");
    }

    #[test]
    fn what_a_far_end_lists_with_a_name_that_is_a_path_is_not_a_thing_of_the_folder() {
        let item = |name: &str| Item { name: name.into(), dir: false, link: false, target: None };
        let told = Told {
            items: ["ok.txt", "../..", "/etc/passwd", "a/b", "new\nline", "..", ".", "", "fine dir", "tab\there"].map(item).to_vec(),
            ..Told::default()
        };
        let listing = told.listing(Path::new("/work/app"));
        let names: Vec<&str> = listing.entries.iter().map(|entry| entry.name.as_str()).collect();
        assert_eq!(names, ["ok.txt", "fine dir"]);
        assert!(listing.entries.iter().all(|entry| entry.path.parent() == Some(Path::new("/work/app"))), "{listing:?}");
    }

    #[test]
    fn what_a_far_end_lists_is_put_in_its_folder_in_the_words_of_the_computer_the_folder_is_on() {
        let item = |name: &str, dir: bool| Item { name: name.into(), dir, link: false, target: None };
        let told = Told { items: vec![item("src", true), item("main.rs", false)], ..Told::default() };
        let paths = |dir: &str| -> Vec<String> { told.listing(Path::new(dir)).entries.iter().map(|entry| text_of(&entry.path)).collect() };
        // A Mac or a Linux reads a `/`, and takes a `\` for a letter: its names are put in its folders with a `/`, in a window of any system.
        assert_eq!(paths("/Users/x/proj"), ["/Users/x/proj/src", "/Users/x/proj/main.rs"]);
        assert_eq!(paths("/"), ["/src", "/main.rs"]);
        // Windows reads either: what a window makes of the folder and the name (`C:\Users\x\proj\src` in its own, `C:\Users\x\proj/src` in the others).
        let windows = |name: &str| text_of(&Path::new(r"C:\Users\x\proj").join(name));
        assert_eq!(paths(r"C:\Users\x\proj"), [windows("src"), windows("main.rs")]);
        // A folder that says nothing is this window's own.
        assert_eq!(paths("src"), [text_of(&Path::new("src").join("src")), text_of(&Path::new("src").join("main.rs"))]);
    }

    #[test]
    fn a_name_that_cuts_a_way_out_of_a_folder_is_not_a_thing_of_it_by_the_rules_of_the_computer_it_is_on() {
        let item = |name: &str| Item { name: name.into(), dir: false, link: false, target: None };
        let told = Told { items: ["ok.txt", r"..\..\x", r"a\b", "C:x", "a:b", "fine dir"].map(item).to_vec(), ..Told::default() };
        let names = |dir: &str| -> Vec<String> { told.listing(Path::new(dir)).entries.into_iter().map(|entry| entry.name).collect() };
        // A Windows disk has no name with a `\` or a `:` in it: there `..\..\x` is the way up and out.
        assert_eq!(names(r"C:\Users\x\proj"), ["ok.txt", "fine dir"]);
        // A Mac or a Linux has them as names, but for the `\` in a window whose own paths it cuts (Windows).
        let kept: &[&str] = if cfg!(windows) { &["ok.txt", "C:x", "a:b", "fine dir"] } else { &["ok.txt", r"..\..\x", r"a\b", "C:x", "a:b", "fine dir"] };
        assert_eq!(names("/Users/x/proj"), kept);
    }

    #[test]
    fn the_sessions_of_a_windows_computer_are_kept_by_the_full_path_of_its_own_kind_and_tidied_of_dots_and_controls_as_any() {
        let session = |id: &str, cwd: &str| crate::sessions::Told {
            product: crate::sessions::Product::Claude,
            id: id.into(),
            title: "t".into(),
            cwd: cwd.into(),
            secs_ago: 5,
            archived: false,
            named: false,
        };
        let mut told = Told {
            earlier: vec![
                session("win-1", r"C:\work\app"),
                session("win-2", r"C:\work\app\src\"),
                session("win-3", "C:/work/app"),
                session("win-4", r"\\box\share\app"),
                session("win-5", r"D:\"),
                session("mac-1", "/work/app"),
                session("bad-1", r"C:\work\..\..\x"),
                session("bad-2", r"C:\work\.\x"),
                session("bad-3", "C:\\work\\\u{1b}[2Japp"),
                session("bad-4", "C:work"),
                session("bad-5", r"work\app"),
                session("..", r"C:\work\app"),
            ],
            ..Told::default()
        };
        told.tidy();
        let ids: Vec<&str> = told.earlier.iter().map(|session| session.id.as_str()).collect();
        assert_eq!(ids, ["win-1", "win-2", "win-3", "win-4", "win-5", "mac-1"]);
    }

    #[test]
    fn an_answer_of_a_far_end_is_tidied_of_paths_that_are_not_what_they_say_they_are() {
        let session = |id: &str, cwd: &str| crate::sessions::Told {
            product: crate::sessions::Product::Claude,
            id: id.into(),
            title: "t".into(),
            cwd: cwd.into(),
            secs_ago: 5,
            archived: false,
            named: false,
        };
        let mut told = Told {
            items: vec![Item { name: "../x".into(), dir: true, link: false, target: None }, Item { name: "x".into(), dir: true, link: false, target: None }],
            files: ["src/main.rs", "../x", "/etc/passwd", "a//b", "a\nb", "", "a/./b", "Cargo.toml"].map(String::from).to_vec(),
            earlier: vec![
                session("good-1", "/work/app"),
                session("good-2", "/work/app/src/"),
                session("../../x", "/work/app"),
                session("with\nline", "/work/app"),
                session("a/b", "/work/app"),
                session("bad-cwd-1", "../.."),
                session("bad-cwd-2", "/work/app/../../etc"),
                session("bad-cwd-3", "/work/\u{1b}[2Japp"),
                session("bad-cwd-4", ""),
            ],
            ..Told::default()
        };
        told.tidy();
        assert_eq!(told.items.len(), 1);
        assert_eq!(told.files, ["src/main.rs", "Cargo.toml"]);
        let ids: Vec<&str> = told.earlier.iter().map(|session| session.id.as_str()).collect();
        assert_eq!(ids, ["good-1", "good-2"]);
    }

    #[test]
    fn a_question_is_a_line_of_json_with_the_word_for_it() {
        let asked = Asked { id: 7, question: Question::List { dir: "/work/app".into() } };
        assert_eq!(serde_json::to_string(&asked).unwrap(), r#"{"id":7,"op":"list","dir":"/work/app"}"#);
        let back: Asked = serde_json::from_str(r#"{"id":3,"op":"complete","dir":"/x","line":"git ch"}"#).unwrap();
        assert_eq!(back, Asked { id: 3, question: Question::Complete { dir: "/x".into(), line: "git ch".into(), shell: None } });
        let home: Asked = serde_json::from_str(r#"{"id":1,"op":"home"}"#).unwrap();
        assert_eq!(home.question, Question::Home);
        // An answer says only what the question was for, and what is not said is nothing.
        let told = Told { id: 2, branch: Some("main".into()), ..Told::default() };
        assert_eq!(serde_json::to_string(&told).unwrap(), r#"{"id":2,"branch":"main"}"#);
        let said: Told = serde_json::from_str(r#"{"id":9,"files":["a"],"something":"from a newer one"}"#).unwrap();
        assert_eq!(said.files, ["a"]);
        // What has changed goes as the paths and how each stands.
        let status: Asked = serde_json::from_str(r#"{"id":4,"op":"status","root":"/work/app"}"#).unwrap();
        assert_eq!(status.question, Question::Status { root: "/work/app".into() });
        let changed = Told { id: 4, changes: vec![disk::Change { path: "src/a.rs".into(), mark: disk::Mark::Modified, from: None }], ..Told::default() };
        assert_eq!(serde_json::to_string(&changed).unwrap(), r#"{"id":4,"changes":[{"path":"src/a.rs","mark":"modified"}]}"#);
    }

    #[test]
    fn the_far_end_says_what_changed_in_a_project() {
        let dir = folder("status");
        // A folder that is no clone has none.
        let plain = answer(&Question::Status { root: text_of(&dir) });
        assert!(plain.error.is_none() && plain.changes.is_empty(), "{plain:?}");
        // A clone with something new in it (what git says needs nothing committed).
        let Some(git) = disk::git() else {
            let _ = fs::remove_dir_all(&dir);
            return;
        };
        let init = std::process::Command::new(git)
            .args(["init", "-q"])
            .current_dir(&dir)
            .env("HOME", &dir)
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_SYSTEM", "/dev/null")
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::piped())
            .output()
            .ok();
        if hooks_refused(&init) {
            skipped("git is refused its hooks folder here (Operation not permitted)");
            let _ = fs::remove_dir_all(&dir);
            return;
        }
        assert!(init.is_some_and(|said| said.status.success()));
        fs::write(dir.join("new.txt"), "x").unwrap();
        let told = answer(&Question::Status { root: text_of(&dir) });
        assert!(told.error.is_none(), "{:?}", told.error);
        assert_eq!(told.changes, [disk::Change { path: "new.txt".into(), mark: disk::Mark::Untracked, from: None }]);
        let _ = fs::remove_dir_all(&dir);
    }

    // This pin was of the answer to `Status`, which said which of the files that git calls deleted were not on the disk (`gone`), and is mended to the new fact: a window names the files and the far end says which of them are not on its
    // disk (`Question::Gone`), whatever git knows of them; the answer to `Status` is what it was.
    #[test]
    fn a_question_of_which_files_are_gone_goes_as_a_line_and_an_older_far_end_says_none() {
        let names = vec!["src/a.rs".to_string(), "old.rs".to_string()];
        let asked = Asked { id: 9, question: Question::Gone { root: "/work/app".into(), names } };
        let line = r#"{"id":9,"op":"gone","root":"/work/app","names":["src/a.rs","old.rs"]}"#;
        assert_eq!(serde_json::to_string(&asked).unwrap(), line);
        assert_eq!(serde_json::from_str::<Asked>(line).unwrap(), asked);
        let told = Told { id: 9, gone: vec!["old.rs".into()], ..Told::default() };
        assert_eq!(serde_json::to_string(&told).unwrap(), r#"{"id":9,"gone":["old.rs"]}"#);
        assert_eq!(serde_json::to_string(&Told { id: 9, ..Told::default() }).unwrap(), r#"{"id":9}"#, "a far end that has none to say sends none");
        // An older far end says nothing of it, and a window reads that as none.
        let older: Told = serde_json::from_str(r#"{"id":9}"#).unwrap();
        assert!(older.gone.is_empty());
        // What the far end says that is not a path down from the root is not kept: a window goes by the names it asked, and a far end can say any.
        let mut odd = Told { gone: ["src/a.rs", "../x", "/etc/passwd", "a//b", "a\nb", "", "a/./b", "old.rs"].map(String::from).to_vec(), ..Told::default() };
        odd.tidy();
        assert_eq!(odd.gone, ["src/a.rs", "old.rs"]);
    }

    #[test]
    fn the_far_end_says_which_of_the_files_asked_about_are_not_on_its_disk() {
        let dir = folder("gone-asked");
        fs::create_dir_all(dir.join("src")).unwrap();
        fs::write(dir.join("src/there.rs"), "").unwrap();
        fs::write(dir.join("hidden.log"), "").unwrap();
        let names: Vec<String> = ["src/there.rs", "src/new_then_deleted.rs", "old_name.rs", "hidden.log", "../outside.rs", "/etc/hosts", ""].map(String::from).to_vec();
        let told = answer(&Question::Gone { root: text_of(&dir), names });
        assert!(told.error.is_none(), "{:?}", told.error);
        assert_eq!(
            told.gone,
            ["src/new_then_deleted.rs", "old_name.rs"],
            "a file that is there is not told, nor is one that an ignore file would hide, nor a name that is not down from the root; one that is gone is told whether or not git ever knew it"
        );
        assert!(told.changes.is_empty() && told.items.is_empty(), "only what was asked is answered: {told:?}");
        // No more than `MOST_GONE` are looked at: the names past them are not told, whatever the disk has.
        let many: Vec<String> = (0..MOST_GONE + 5).map(|number| format!("none/{number}")).collect();
        let told = answer(&Question::Gone { root: text_of(&dir), names: many });
        assert_eq!(told.gone.len(), MOST_GONE);
        assert_eq!(told.gone.last().map(String::as_str), Some("none/999"));
        // A project that is no folder now says nothing of what was in it.
        let told = answer(&Question::Gone { root: text_of(&dir.join("nowhere")), names: vec!["a.rs".to_string()] });
        assert!(told.error.is_none() && told.gone.is_empty(), "{told:?}");
        let _ = fs::remove_dir_all(&dir);
    }

    // This pin was of what the answer to `Status` called gone; it asks the new question about the same files, and about two that git never said were deleted: what git says of a removed file is not what the disk says.
    #[test]
    fn what_git_says_of_a_removed_file_is_not_what_the_far_end_says_is_gone() {
        let dir = folder("gone");
        let Some(git) = disk::git() else {
            let _ = fs::remove_dir_all(&dir);
            return;
        };
        // No settings of the person's, no hooks, an identity of its own.
        let run = |args: &[&str]| {
            std::process::Command::new(&git)
                .args(["-c", "user.name=far", "-c", "user.email=far@example.invalid", "-c", "core.hooksPath=/dev/null", "-c", "commit.gpgsign=false"])
                .args(args)
                .current_dir(&dir)
                .env("HOME", &dir)
                .env("GIT_CONFIG_GLOBAL", "/dev/null")
                .env("GIT_CONFIG_SYSTEM", "/dev/null")
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::piped())
                .output()
                .ok()
        };
        let done = |said: Option<std::process::Output>| said.is_some_and(|said| said.status.success());
        let init = run(&["init", "-q"]);
        if hooks_refused(&init) {
            skipped("git is refused its hooks folder here (Operation not permitted)");
            let _ = fs::remove_dir_all(&dir);
            return;
        }
        assert!(done(init));
        for (name, text) in [(".gitignore", "*.log\n"), ("keep.log", "a"), ("both.log", "b"), ("real.txt", "c"), ("other.txt", "d"), ("moved.rs", "e"), ("same.txt", "f")] {
            fs::write(dir.join(name), text).unwrap();
        }
        assert!(done(run(&["add", "-f", "--", ".gitignore", "keep.log", "both.log", "real.txt", "other.txt", "moved.rs", "same.txt"])));
        assert!(done(run(&["commit", "-q", "-m", "base"])));
        // keep.log is taken out of the index only and a line of an ignore file hides it; both.log and real.txt are taken out of the index and off the disk; other.txt is only deleted from the disk; moved.rs is renamed; scratch.txt
        // was new, and never known to git, and is deleted.
        assert!(done(run(&["rm", "-q", "--cached", "--", "keep.log"])));
        assert!(done(run(&["rm", "-q", "--", "both.log", "real.txt"])));
        assert!(done(run(&["mv", "--", "moved.rs", "renamed.rs"])));
        fs::remove_file(dir.join("other.txt")).unwrap();
        fs::write(dir.join("scratch.txt"), "g").unwrap();
        fs::remove_file(dir.join("scratch.txt")).unwrap();
        let said = answer(&Question::Status { root: text_of(&dir) });
        assert!(said.error.is_none(), "{:?}", said.error);
        let by_git: Vec<&str> = said.changes.iter().filter(|change| change.mark == disk::Mark::Deleted).map(|change| change.path.as_str()).collect();
        assert_eq!(by_git, ["both.log", "keep.log", "other.txt", "real.txt"], "git says all four are deleted: what it says of a file taken out of the index only is what it says of one that is gone");
        let renamed = said.changes.iter().find(|change| change.mark == disk::Mark::Renamed);
        assert_eq!(renamed.map(|change| (change.path.as_str(), change.from.as_deref())), Some(("renamed.rs", Some("moved.rs"))), "git says where a renamed file was from, and nothing of the old name being gone");
        assert!(said.gone.is_empty(), "the answer to Status says nothing of the disk");
        let names: Vec<String> = ["both.log", "keep.log", "other.txt", "real.txt", "moved.rs", "renamed.rs", "scratch.txt", "same.txt"].map(String::from).to_vec();
        let told = answer(&Question::Gone { root: text_of(&dir), names });
        assert!(told.error.is_none(), "{:?}", told.error);
        assert_eq!(
            told.gone,
            ["both.log", "other.txt", "real.txt", "moved.rs", "scratch.txt"],
            "keep.log is on the disk and is not said to be gone, whatever git says; the old name of the rename and the file that git never knew are gone"
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn what_is_asked_of_a_change_and_of_the_sessions_goes_as_lines_too() {
        let look: Asked =
            serde_json::from_str(r#"{"id":5,"op":"look","root":"/work/app","path":"src/a.rs","mark":"untracked"}"#).unwrap();
        assert_eq!(
            look.question,
            Question::Look { root: "/work/app".into(), path: "src/a.rs".into(), mark: disk::Mark::Untracked }
        );
        let counts: Asked = serde_json::from_str(r#"{"id":6,"op":"counts","root":"/work/app"}"#).unwrap();
        assert_eq!(counts.question, Question::Counts { root: "/work/app".into() });
        let earlier = Asked { id: 8, question: Question::Earlier { root: "/work/app".into(), most: 12 } };
        assert_eq!(serde_json::to_string(&earlier).unwrap(), r#"{"id":8,"op":"earlier","root":"/work/app","most":12}"#);
        // What comes back: a change as it was read, how much each file changed, the sessions by how long ago.
        let told = Told {
            id: 5,
            seen: Some(disk::Seen::Diff { text: "@@".into() }),
            counts: HashMap::from([("a.rs".to_string(), crate::diff::Count { added: 3, removed: 1, binary: false })]),
            earlier: vec![
                crate::sessions::Told {
                    product: crate::sessions::Product::Omp,
                    id: "ab-1".into(),
                    title: "fix it".into(),
                    cwd: "/work/app".into(),
                    secs_ago: 90,
                    archived: false,
                    named: false,
                },
                crate::sessions::Told {
                    product: crate::sessions::Product::Pi,
                    id: "pi-1".into(),
                    title: "and pi's".into(),
                    cwd: "/work/app".into(),
                    secs_ago: 120,
                    archived: false,
                    named: false,
                },
            ],
            ..Told::default()
        };
        let line = serde_json::to_string(&told).unwrap();
        assert!(line.contains(r#""seen":{"how":"diff","text":"@@"}"#), "{line}");
        assert!(line.contains(r#""counts":{"a.rs":{"added":3,"removed":1,"binary":false}}"#), "{line}");
        assert!(line.contains(r#""product":"omp""#) && line.contains(r#""secs_ago":90"#), "{line}");
        assert!(line.contains(r#""product":"pi","id":"pi-1""#) && line.contains(r#""secs_ago":120"#), "{line}");
        assert_eq!(serde_json::from_str::<Told>(&line).unwrap(), told);
        // What the sessions used, asked of a computer and told by how long ago; an answer without it (from a
        // Cursio that is older and did not know to say it) is no trouble to read, and a question that has no
        // days asks for sessions of any age.
        let used = Asked { id: 9, question: Question::Used { roots: vec!["/work/app".into()], most: 30, days: 8 } };
        assert_eq!(
            serde_json::to_string(&used).unwrap(),
            r#"{"id":9,"op":"used","roots":["/work/app"],"most":30,"days":8}"#
        );
        let any_age: Asked = serde_json::from_str(r#"{"id":9,"op":"used","roots":["/a","/b"],"most":5}"#).unwrap();
        assert_eq!(any_age.question, Question::Used { roots: vec!["/a".into(), "/b".into()], most: 5, days: 0 });
        let spent = Told {
            id: 9,
            used: vec![crate::sessions::UsedTold {
                root: "/work/app".into(),
                product: crate::sessions::Product::Claude,
                id: "cc-1".into(),
                secs_ago: 120,
                usage: Some(crate::sessions::Usage { fresh: 5, out: 6, cached: 7, ..Default::default() }),
                models: Vec::new(),
                recap: Some("Done it.".into()),
                cost_nanos: 0,
            }],
            ..Told::default()
        };
        let line = serde_json::to_string(&spent).unwrap();
        assert!(line.contains(r#""used":[{"root":"/work/app","product":"claude","id":"cc-1","secs_ago":120"#), "{line}");
        assert_eq!(serde_json::from_str::<Told>(&line).unwrap(), spent);
        assert!(serde_json::from_str::<Told>(r#"{"id":9}"#).unwrap().used.is_empty());
        assert!(!serde_json::to_string(&Told::default()).unwrap().contains("used"));
        // A program that is older than this does not know the words, and says so: it is told in words.
        let older = explained("this program does not know that question", "work-box");
        assert!(older.contains("work-box") && older.contains("older"), "{older}");
        assert_eq!(explained("git did not say", "work-box"), "git did not say");
    }

    #[test]
    fn the_far_end_reads_a_change_and_counts_it() {
        let dir = folder("look");
        let Some(git) = disk::git() else {
            let _ = fs::remove_dir_all(&dir);
            return;
        };
        let output = |args: &[&str]| {
            std::process::Command::new(&git)
                .args(["-c", "user.name=far", "-c", "user.email=far@example.com", "-c", "commit.gpgsign=false"])
                .args(args)
                .current_dir(&dir)
                .env("HOME", &dir)
                .env("GIT_CONFIG_GLOBAL", "/dev/null")
                .env("GIT_CONFIG_SYSTEM", "/dev/null")
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::piped())
                .output()
                .ok()
        };
        let run = |args: &[&str]| {
            assert!(output(args).is_some_and(|said| said.status.success()), "git {args:?}");
        };
        let init = output(&["init", "-q"]);
        if hooks_refused(&init) {
            skipped("git is refused its hooks folder here (Operation not permitted)");
            let _ = fs::remove_dir_all(&dir);
            return;
        }
        assert!(init.is_some_and(|said| said.status.success()), "git init");
        fs::write(dir.join("a.txt"), "one\ntwo\n").unwrap();
        run(&["add", "a.txt"]);
        run(&["commit", "-q", "-m", "first"]);
        fs::write(dir.join("a.txt"), "one\n2\nthree\n").unwrap();
        fs::write(dir.join("new.txt"), "x\ny\n").unwrap();
        let root = text_of(&dir);
        // A file that git knows: what git says of it.
        let told = answer(&Question::Look { root: root.clone(), path: "a.txt".into(), mark: disk::Mark::Modified });
        match told.seen {
            Some(disk::Seen::Diff { text }) => assert!(text.contains("-two") && text.contains("+2") && text.contains("+three"), "{text}"),
            other => panic!("a file that git knows is read as git says it: {other:?}"),
        }
        // A file that it does not: the file.
        let told = answer(&Question::Look { root: root.clone(), path: "new.txt".into(), mark: disk::Mark::Untracked });
        assert_eq!(told.seen, Some(disk::Seen::New { text: "x\ny\n".into() }));
        // What is not a file of the project is not read.
        let told = answer(&Question::Look { root: root.clone(), path: "../a.txt".into(), mark: disk::Mark::Modified });
        assert!(matches!(told.seen, Some(disk::Seen::Said { .. })), "{:?}", told.seen);
        // How much each changed: lines put in and taken out, and the lines of the one that is new.
        let told = answer(&Question::Counts { root });
        assert_eq!(told.counts.get("a.txt"), Some(&crate::diff::Count { added: 2, removed: 1, binary: false }));
        assert_eq!(told.counts.get("new.txt"), Some(&crate::diff::Count { added: 2, removed: 0, binary: false }));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_far_end_answers_from_its_disk() {
        let dir = folder("answers");
        project(&dir.join("app"));
        let app = text_of(&dir.join("app"));
        let src = text_of(&dir.join("app/src"));
        // The project of a folder inside it.
        let told = answer(&Question::Root { dir: src.clone() });
        assert_eq!(told.root.as_deref(), Some(app.as_str()));
        assert_eq!(told.branch.as_deref(), Some("far-branch"));
        assert!(told.home.is_some());
        // The project is told as the disk spells it: a temp folder on a Mac is under a link (`/var` is `/private/var`).
        let told = answer(&Question::Project { dir: src });
        let real = text_of(&crate::os_fs::canonical(dir.join("app")).unwrap());
        assert_eq!(told.root.as_deref(), Some(real.as_str()));
        // A folder in no project has none, for the header; for the files it is the root itself.
        fs::create_dir_all(dir.join("plain")).unwrap();
        let plain = text_of(&dir.join("plain"));
        assert_eq!(answer(&Question::Project { dir: plain.clone() }).root, None);
        assert_eq!(answer(&Question::Root { dir: plain.clone() }).root.as_deref(), Some(plain.as_str()));
        // What is in a folder.
        let told = answer(&Question::List { dir: app.clone() });
        assert_eq!(
            told.items,
            [
                Item { name: "src".into(), dir: true, link: false, target: None },
                Item { name: "Cargo.toml".into(), dir: false, link: false, target: None },
            ]
        );
        let listing = told.listing(&dir.join("app"));
        assert_eq!(listing.entries[0].path, dir.join("app/src"));
        assert!(listing.entries[0].dir);
        // Every file, and the branch.
        assert_eq!(answer(&Question::Index { root: app.clone() }).files, ["Cargo.toml", "src/main.rs"]);
        assert_eq!(answer(&Question::Branch { root: app }).branch.as_deref(), Some("far-branch"));
        assert!(answer(&Question::Home).home.is_some());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_far_end_says_what_a_file_looks_like_and_reads_nothing_outside_the_project() {
        let dir = folder("glance");
        project(&dir.join("app"));
        let app = text_of(&dir.join("app"));
        let told = answer(&Question::Glance { root: app.clone(), path: "src/main.rs".into() });
        let glance = told.glance.expect("a file of the project has a glance");
        assert_eq!(glance.size, fs::metadata(dir.join("app/src/main.rs")).unwrap().len());
        assert!(glance.text.is_some());
        // A path that is not down from the root is no file of the project.
        for path in ["../app/Cargo.toml", "/etc/hosts", ""] {
            let told = answer(&Question::Glance { root: app.clone(), path: path.into() });
            assert!(told.glance.is_none() && told.error.is_some(), "{path} was read");
        }
        let _ = fs::remove_dir_all(&dir);
    }

    #[cfg(unix)]
    #[test]
    fn what_tab_offers_comes_from_the_zsh_there() {
        if !complete::available() {
            return;
        }
        let dir = folder("complete");
        fs::create_dir_all(dir.join("alpha-folder")).unwrap();
        fs::create_dir_all(dir.join("alpine-folder")).unwrap();
        let ask = || answer(&Question::Complete { dir: text_of(&dir), line: "cd al".into(), shell: None });
        // One asking of zsh gives up after a few seconds, and says nothing then: a machine that is busy
        // with other builds is slower than that. Asked again for a while; a quiet one is answered at once.
        let deadline = Instant::now() + crate::testkit::slack_for(Duration::from_secs(30));
        let mut told = ask();
        while told.words.is_empty() && told.error.is_none() && Instant::now() < deadline && !pty_refused() {
            told = ask();
        }
        if told.words.is_empty() && pty_refused() {
            skipped("zsh completes in a pseudo terminal, and the system refuses this program one (Operation not permitted)");
            let _ = fs::remove_dir_all(&dir);
            return;
        }
        assert!(told.error.is_none(), "{:?}", told.error);
        let words: Vec<&str> = told.words.iter().map(|word| word.word.as_str()).collect();
        assert!(words.iter().any(|word| word.contains("alpha-folder")), "{words:?}");
        assert!(words.iter().any(|word| word.contains("alpine-folder")), "{words:?}");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_window_asks_and_is_answered_through_a_connection_that_began_with_a_banner() {
        let dir = folder("window");
        project(&dir.join("app"));
        let dials = Arc::new(AtomicUsize::new(0));
        let far = Far::over(
            "devbox".into(),
            Duration::from_millis(50),
            there("Welcome to devbox\nLast login: never\n", dials.clone()),
        );
        // One at a time.
        let told = far.ask(Question::Root { dir: text_of(&dir.join("app/src")) }).unwrap();
        assert_eq!(told.root, Some(text_of(&dir.join("app"))));
        assert_eq!(told.branch.as_deref(), Some("far-branch"));
        // Many at once, answered in the order they were asked.
        let answers = far.ask_all(vec![
            Question::List { dir: text_of(&dir.join("app")) },
            Question::Branch { root: text_of(&dir.join("app")) },
            Question::Index { root: text_of(&dir.join("app")) },
            Question::Home,
        ]);
        assert_eq!(answers.len(), 4);
        assert_eq!(answers[0].as_ref().unwrap().items.len(), 2);
        assert_eq!(answers[1].as_ref().unwrap().branch.as_deref(), Some("far-branch"));
        assert_eq!(answers[2].as_ref().unwrap().files, ["Cargo.toml", "src/main.rs"]);
        assert!(answers[3].as_ref().unwrap().home.is_some());
        assert_eq!(dials.load(Ordering::SeqCst), 1, "one connection did it all");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn many_questions_asked_before_the_connection_is_there_all_wait_for_it() {
        let dials = Arc::new(AtomicUsize::new(0));
        let far = Far::over("devbox".into(), Duration::from_millis(50), there("", dials.clone()));
        let (tx, rx) = mpsc::channel();
        for _ in 0..20 {
            let tx = tx.clone();
            far.send(Question::Home, move |told| {
                let _ = tx.send(told);
            });
        }
        drop(tx);
        let all: Vec<_> = rx.iter().collect();
        assert_eq!(all.len(), 20);
        assert!(all.iter().all(|told| told.as_ref().is_ok_and(|told| told.home.is_some())));
        assert_eq!(dials.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn a_connection_that_broke_is_told_to_those_who_wait_and_is_made_again_after_a_while() {
        let dials = Arc::new(AtomicUsize::new(0));
        // The while before it is tried again is two seconds, so that a slow machine that comes late to the check below still finds the
        // connection down for it; the while is then taken as gone by moving the break back in time, and not by waiting for it.
        let far = Far::over("devbox".into(), Duration::from_secs(2), there("", dials.clone()));
        assert!(far.ask(Question::Home).is_ok());
        // The line goes down under it.
        {
            let state = far.state();
            if let State::Up(up) = &*state {
                // What the far end sees: nothing more is coming.
                drop(up.to.clone());
            }
        }
        {
            let mut state = far.state();
            if let State::Up(up) = &mut *state {
                (up.hang_up)();
            }
        }
        // It is noticed, and the next question is told why; after the while, it is a new connection.
        let mut went_down = false;
        // (A thread that is slow to get its turn on a busy machine is waited for; a quiet one is at once.)
        for _ in 0..400 * crate::testkit::slack() {
            if matches!(&*far.state(), State::Down(..)) {
                went_down = true;
                break;
            }
            std::thread::sleep(Duration::from_millis(25));
        }
        assert!(went_down, "the break was noticed");
        assert!(far.ask(Question::Home).is_err(), "told at once, not tried again yet");
        assert_eq!(dials.load(Ordering::SeqCst), 1, "not dialled again while the while lasts");
        {
            let mut state = far.state();
            let State::Down(at, ..) = &mut *state else { panic!("the connection is down") };
            *at = at.checked_sub(Duration::from_secs(3)).expect("the clock has run for three seconds");
        }
        assert!(far.ask(Question::Home).is_ok(), "tried again");
        assert_eq!(dials.load(Ordering::SeqCst), 2);
    }

    #[test]
    fn a_connection_that_is_refused_again_and_again_is_tried_less_and_less_often() {
        let dials = Arc::new(AtomicUsize::new(0));
        let counted = dials.clone();
        // The first while is five seconds, so that a busy machine that comes late to a check below never finds it over (it failed in CI, on
        // a runner with a load of ten, with whiles of 200 ms and sleeps of 230 ms); each while is then taken as gone by moving the failure
        // back in time, and not by waiting for it.
        let far = Far::over(
            "devbox".into(),
            Duration::from_secs(5),
            Arc::new(move || {
                counted.fetch_add(1, Ordering::SeqCst);
                Err(io::Error::other("refused"))
            }),
        );
        let tried = || dials.load(Ordering::SeqCst);
        let back_in_time = |seconds: u64| {
            let mut state = far.state();
            let State::Down(at, ..) = &mut *state else { panic!("the connection is down") };
            *at = at.checked_sub(Duration::from_secs(seconds)).expect("the clock has run long enough");
        };
        assert!(far.ask(Question::Home).is_err());
        assert_eq!(tried(), 1);
        assert!(far.ask(Question::Home).is_err());
        assert_eq!(tried(), 1, "not tried again at once");
        // After the first while (5 s) it is tried again; the next while (10 s) is twice as long.
        back_in_time(6);
        assert!(far.ask(Question::Home).is_err());
        assert_eq!(tried(), 2);
        back_in_time(6);
        assert!(far.ask(Question::Home).is_err());
        assert_eq!(tried(), 2, "the while is longer the second time");
        back_in_time(6);
        assert!(far.ask(Question::Home).is_err());
        assert_eq!(tried(), 3);
        // However many times it failed, the while has an end. (This is arithmetic on a connection that is never asked: nothing waits.)
        let quick = Far::over("devbox".into(), Duration::from_millis(200), Arc::new(|| Err(io::Error::other("x"))));
        assert_eq!(quick.pause(1), Duration::from_millis(200));
        assert_eq!(quick.pause(3), Duration::from_millis(800));
        assert_eq!(quick.pause(40), LONGEST);
        let patient = Far::over("devbox".into(), Duration::from_secs(90), Arc::new(|| Err(io::Error::other("x"))));
        assert_eq!(patient.pause(5), Duration::from_secs(90), "never shorter than what was asked for");
    }

    #[test]
    fn a_connection_that_cannot_be_made_says_why_to_every_question() {
        let far = Far::over(
            "devbox".into(),
            Duration::from_secs(60),
            Arc::new(|| Err(io::Error::other("cannot run ssh: not here"))),
        );
        let first = far.ask(Question::Home).unwrap_err();
        assert!(first.contains("cannot run ssh"), "{first}");
        let second = far.ask(Question::Home).unwrap_err();
        assert_eq!(first, second);
    }

    #[test]
    fn a_program_that_is_older_does_not_know_the_word_and_that_is_said_in_words() {
        let said = "cursio: unknown option --far\n\nusage: cursio ...";
        let text = trouble_of(said, "me@devbox");
        assert!(text.contains("older than this one") && text.contains("me@devbox"), "{text}");
        // What else ssh says is explained as it is for the other connections.
        let denied = trouble_of("me@devbox: Permission denied (publickey).", "me@devbox");
        assert!(denied.contains("Permission denied") && denied.contains("ssh-copy-id"), "{denied}");
        let missing = trouble_of("sh: 1: exec: cursio: not found", "me@devbox");
        assert!(crate::remote::is_missing(&missing), "{missing}");
    }

    #[test]
    fn what_is_not_a_question_or_not_known_is_answered_with_why_and_the_far_end_goes_on() {
        let (window, far) = UnixStream::pair().unwrap();
        let (far_out, window_out) = UnixStream::pair().unwrap();
        let mut ask = window.try_clone().unwrap();
        std::thread::spawn(move || {
            let _ = serve(far, far_out);
        });
        ask.write_all(b"this is not json\n").unwrap();
        ask.write_all(br#"{"id":5,"op":"a_question_from_the_future"}"#).unwrap();
        ask.write_all(b"\n").unwrap();
        ask.write_all(br#"{"id":6,"op":"home"}"#).unwrap();
        ask.write_all(b"\n").unwrap();
        let mut lines = BufReader::new(window_out);
        let mut line = String::new();
        lines.read_line(&mut line).unwrap();
        assert!(line.starts_with(READY), "{line}");
        let mut told = Vec::new();
        for _ in 0..3 {
            line.clear();
            lines.read_line(&mut line).unwrap();
            told.push(serde_json::from_str::<Told>(line.trim_end()).unwrap());
        }
        assert!(told.iter().any(|told| told.id == 0 && told.error.as_deref() == Some("that is not a question")));
        assert!(told.iter().any(|told| told.id == 5 && told.error.as_deref().is_some_and(|error| error.contains("does not know"))));
        assert!(told.iter().any(|told| told.id == 6 && told.home.is_some()));
        drop(window);
    }

    #[test]
    fn a_line_that_is_not_text_is_not_a_question_and_the_far_end_goes_on_and_ends_when_its_input_does() {
        let (window, far) = UnixStream::pair().unwrap();
        let (far_out, window_out) = UnixStream::pair().unwrap();
        let mut ask = window.try_clone().unwrap();
        let served = std::thread::spawn(move || serve(far, far_out));
        // What a window makes is text, a path in it too. A line of bytes that no window made (a connection that garbled one, a program that is not a
        // window) is no question, and no reason to stop answering the ones that come after it.
        ask.write_all(b"{\"id\":4,\"op\":\"root\",\"dir\":\"\xff\xfe\"}\n").unwrap();
        ask.write_all(b"\xc3\n").unwrap();
        ask.write_all(br#"{"id":6,"op":"home"}"#).unwrap();
        ask.write_all(b"\n").unwrap();
        let mut lines = BufReader::new(window_out);
        let mut line = String::new();
        lines.read_line(&mut line).unwrap();
        assert!(line.starts_with(READY), "{line}");
        let mut told = Vec::new();
        for _ in 0..3 {
            line.clear();
            assert_ne!(lines.read_line(&mut line).unwrap(), 0, "the far end ended at a line that is not text, with {told:?} said");
            told.push(serde_json::from_str::<Told>(line.trim_end()).unwrap());
        }
        assert_eq!(told.iter().filter(|told| told.id == 0 && told.error.as_deref() == Some("that is not a question")).count(), 2, "{told:?}");
        assert!(told.iter().any(|told| told.id == 6 && told.home.is_some()), "{told:?}");
        drop(ask);
        drop(window);
        let ended = served.join().unwrap();
        // The window gone is the end of the stream, and, on a Windows that is busy, now and then a reset (10054) of the connection that was
        // closed: either is a window that hung up, and neither is a failure of the far end, as a line that is not text was.
        let hung_up = |error: &io::Error| matches!(error.kind(), io::ErrorKind::ConnectionReset | io::ErrorKind::ConnectionAborted | io::ErrorKind::BrokenPipe);
        assert!(ended.as_ref().err().is_none_or(hung_up), "the far end ends well when it is hung up on: {ended:?}");
    }

    /// This computer as the far end of a test: the agents of the table, the programs that are said to be on it, and a
    /// Cursio (a program that says what it is told to) that does the asking.
    #[cfg(unix)]
    fn placed(programs: &[&str], exe: PathBuf) -> Arc<dyn Fn() -> asked::Place + Send + Sync> {
        let found: std::collections::HashSet<String> = programs.iter().map(|program| program.to_string()).collect();
        Arc::new(move || {
            let mut candidates = crate::agents::candidates(&crate::config::Config::default());
            // A person's own agent that a package runner fetches: since build164 s1 the only kind that a click asks (Claude Code and Codex keep
            // files that are read, and are not asked).
            candidates.push(crate::agents::Agent {
                name: "Fetched".into(),
                command: "\"$CURSIO_BIN\" acp --name \"Fetched\" -- npx fetched-agent".into(),
                listed: true,
                twin: None,
            });
            asked::Place { candidates, found: found.clone(), exe: exe.clone() }
        })
    }

    #[test]
    fn the_questions_about_agents_go_as_lines_and_come_back_as_what_the_agents_listed() {
        let askers = Asked { id: 11, question: Question::Askers };
        assert_eq!(serde_json::to_string(&askers).unwrap(), r#"{"id":11,"op":"askers"}"#);
        let sessions = Asked {
            id: 12,
            question: Question::AskedSessions { dir: "/work/app".into(), agent: "Cursor Agent".into(), click: false },
        };
        assert_eq!(
            serde_json::to_string(&sessions).unwrap(),
            r#"{"id":12,"op":"asked_sessions","dir":"/work/app","agent":"Cursor Agent","click":false}"#
        );
        assert_eq!(serde_json::from_str::<Asked>(&serde_json::to_string(&sessions).unwrap()).unwrap(), sessions);
        // A click says so, and a question that does not say is not one.
        let click: Asked = serde_json::from_str(r#"{"id":13,"op":"asked_sessions","dir":"/a","agent":"Codex","click":true}"#).unwrap();
        assert_eq!(click.question, Question::AskedSessions { dir: "/a".into(), agent: "Codex".into(), click: true });
        let plain: Asked = serde_json::from_str(r#"{"id":14,"op":"asked_sessions","dir":"/a","agent":"dsh"}"#).unwrap();
        assert_eq!(plain.question, Question::AskedSessions { dir: "/a".into(), agent: "dsh".into(), click: false });
        // The answers: the agents that can be asked, and the sessions as `cursio acp --list` prints them.
        let told = Told {
            id: 12,
            askers: vec![asked::AskerTold {
                name: "dsh".into(),
                chat: "\"$CURSIO_BIN\" acp --name \"dsh\" -- dsh --profile acp".into(),
                on_click: false,
            }],
            listed: vec![crate::acp::Listed {
                session_id: "s1".into(),
                cwd: "/work/app".into(),
                title: Some("Fix it".into()),
                updated_at: Some("2025-10-29T14:22:15Z".into()),
                resume: "session/load".into(),
            }],
            ..Told::default()
        };
        let line = serde_json::to_string(&told).unwrap();
        assert!(line.contains(r#""askers":[{"name":"dsh","chat":"\"$CURSIO_BIN\" acp --name \"dsh\" -- dsh --profile acp","on_click":false}]"#), "{line}");
        assert!(
            line.contains(r#""listed":[{"sessionId":"s1","cwd":"/work/app","title":"Fix it","updatedAt":"2025-10-29T14:22:15Z","resume":"session/load"}]"#),
            "{line}"
        );
        assert_eq!(serde_json::from_str::<Told>(&line).unwrap(), told);
        // Nothing is said of what there is none of, and an answer from a Cursio that did not know to say it reads as none.
        let empty = serde_json::to_string(&Told::default()).unwrap();
        assert!(!empty.contains("askers") && !empty.contains("listed"), "{empty}");
        let old = serde_json::from_str::<Told>(r#"{"id":9}"#).unwrap();
        assert!(old.askers.is_empty() && old.listed.is_empty());
    }

    #[cfg(unix)]
    #[test]
    fn a_window_asks_a_computer_which_agents_it_can_ask_and_what_they_listed_and_keeps_it_as_that_computers() {
        let folder = crate::os_fs::canonical(std::env::temp_dir()).unwrap();
        let root = text_of(&folder);
        let exe = asked::stand_in_cursio(
            "far-two",
            &format!(
                r#"echo '[{{"sessionId":"s1","cwd":"{root}","title":"Fix it","updatedAt":"2025-10-29T14:22:15Z","resume":"session/load"}},{{"sessionId":"s2","cwd":"{root}/src","resume":"session/resume"}},{{"sessionId":"bad id","cwd":"{root}","resume":"session/load"}}]'"#
            ),
        );
        let dials = Arc::new(AtomicUsize::new(0));
        // `claude` is there as well, so that the refusal of a click on Claude Code below is the card's own words (its files are read) and not
        // the words of a program that is missing (build164 s1).
        let far = Far::over(
            "macbox".into(),
            Duration::from_millis(50),
            there_in("Welcome to macbox\n", dials.clone(), placed(&["cursor-agent", "npx", "claude"], exe)),
        );
        // Which agents it can ask, as its own card would: those that are there, and a click for the ones npx would fetch. Mended to the new
        // fact of build164 s1: Claude Code and Codex keep files that are read, so a Computer no longer tells them as `Load` rows.
        let told = far.ask(Question::Askers).unwrap();
        let names: Vec<(&str, bool)> = told.askers.iter().map(|one| (one.name.as_str(), one.on_click)).collect();
        assert_eq!(names, [("Cursor Agent", false), ("Fetched", true)], "{told:?}");
        // And which of the programs that its chat list needs are there, by name, in order: what an agent that is started on that computer is judged by.
        assert_eq!(told.found, Some(vec!["claude".to_string(), "cursor-agent".to_string(), "npx".to_string()]), "{told:?}");
        // What one of them listed, as it came from the program there, and what is no session that can be gone back to is not one.
        let ask = |agent: &str, click: bool| {
            far.ask_within(
                Question::AskedSessions { dir: root.clone(), agent: agent.into(), click },
                Duration::from_secs(20),
            )
        };
        let listed = ask("Cursor Agent", false).unwrap().listed;
        assert_eq!(listed.len(), 3, "the far end passes on what its program printed");
        // An agent is told by its name: one that is no name of the table, and one whose program is not there, are answered
        // with why, and a package runner is not asked to fetch what a click did not ask for.
        assert!(ask("Nobody", false).unwrap_err().contains("does not know an agent called Nobody"));
        assert!(ask("dsh", false).unwrap_err().contains("dsh, which dsh needs, is not on this computer"));
        assert!(ask("Fetched", false).unwrap_err().contains("package runner"));
        assert_eq!(ask("Fetched", true).unwrap().listed.len(), 3, "a click does");
        assert!(ask("Claude Code", true).unwrap_err().contains("is not asked about its sessions"), "files that are read are not asked, by a click either");
        // The window keeps what it was told as the answer of that computer (by its name), without the session that cannot be
        // gone back to, and says nothing of this Mac's own.
        let data = std::env::temp_dir().join(format!("cursio-far-asked-{}", std::process::id()));
        let _ = fs::remove_dir_all(&data);
        let cursor = asked::askers_told(&told.askers).into_iter().find(|asker| asker.name == "Cursor Agent").unwrap();
        let cache = asked::refresh_far(&data, "macbox", &far, &folder, &cursor, asked::WITHIN_AUTO).expect("answered");
        assert_eq!((cache.agent.as_str(), cache.machine.as_deref(), cache.sessions.len()), ("Cursor Agent", Some("macbox"), 2));
        assert_eq!((cache.sessions[0].title.as_deref(), cache.sessions[0].at), (Some("Fix it"), Some(1_761_747_735)));
        assert_eq!((cache.sessions[1].title.clone(), cache.sessions[1].agent.as_str()), (None, "Cursor Agent"));
        assert_eq!(asked::load(&data, Some("macbox"), "Cursor Agent", &folder), Some(cache));
        assert_eq!(asked::load(&data, None, "Cursor Agent", &folder), None);
        assert_eq!(asked::load(&data, Some("other"), "Cursor Agent", &folder), None);
        // What the far end cannot say is the reason here, and what was kept stays.
        let dsh = asked::Asker { name: "dsh".into(), chat: String::new(), argv: vec!["dsh".into()], on_click: false };
        let refused = asked::refresh_far(&data, "macbox", &far, &folder, &dsh, asked::WITHIN_AUTO).unwrap_err();
        assert!(refused.contains("is not on this computer"), "{refused}");
        assert_eq!(asked::load(&data, Some("macbox"), "dsh", &folder), None);
        assert_eq!(dials.load(Ordering::SeqCst), 1, "one connection did it all");
        let _ = fs::remove_dir_all(&data);
    }

    #[test]
    fn a_line_is_read_whole_and_one_longer_than_the_bound_is_cut_and_the_rest_of_it_let_go_of() {
        let mut line = Vec::new();
        let mut input = io::Cursor::new(b"one\r\ntwo\n\n\xff\xfe\nlast".to_vec());
        for text in [&b"one"[..], b"two", b"", b"\xff\xfe", b"last"] {
            assert_eq!(read_line_capped(&mut input, &mut line, 100).unwrap(), LineRead::Line);
            assert_eq!(line, text);
        }
        assert_eq!(read_line_capped(&mut input, &mut line, 100).unwrap(), LineRead::End);
        // A longer one is its first bytes, and the line after it is a line of its own; one as long as the bound is not too long.
        let mut input = io::Cursor::new(b"abcdefghij\nxy\nabcd\n".to_vec());
        assert_eq!(read_line_capped(&mut input, &mut line, 4).unwrap(), LineRead::Long);
        assert_eq!(line, b"abcd");
        assert_eq!(read_line_capped(&mut input, &mut line, 4).unwrap(), LineRead::Line);
        assert_eq!(line, b"xy");
        assert_eq!(read_line_capped(&mut input, &mut line, 4).unwrap(), LineRead::Line);
        assert_eq!(line, b"abcd");
    }

    #[test]
    fn a_line_that_never_ends_costs_a_buffer_as_big_as_the_bound_and_not_the_memory() {
        // A megabyte and a half of one line, read through a buffer of 64 bytes.
        let mut input = BufReader::with_capacity(64, io::repeat(b'x').take(1_500_000));
        let mut line = Vec::new();
        assert_eq!(read_line_capped(&mut input, &mut line, 1000).unwrap(), LineRead::Long);
        assert_eq!(line.len(), 1000);
        assert!(line.capacity() < 10_000, "{}", line.capacity());
        assert_eq!(read_line_capped(&mut input, &mut line, 1000).unwrap(), LineRead::End);
    }

    /// A far end that is only what it says: it is not asked, and what it says is `said`, as it is, to its end.
    fn saying(said: Vec<u8>) -> Dial {
        Arc::new(move || {
            Ok(Line {
                input: Box::new(io::sink()),
                output: Box::new(io::Cursor::new(said.clone())),
                said: Arc::new(Mutex::new(String::new())),
                hang_up: Box::new(|| {}),
            })
        })
    }

    #[test]
    fn a_login_that_says_what_is_not_text_before_the_ready_line_is_waited_through() {
        let said = [&b"\xff\xfe a banner in some old locale\n"[..], b"cursio-far-ready 1\n", br#"{"id":1,"home":"/home/me"}"#, b"\n"].concat();
        let far = Far::over("far-test".into(), Duration::from_secs(1), saying(said));
        let told = far.ask_within(Question::Home, Duration::from_secs(10)).expect("answered");
        assert_eq!(told.home.as_deref(), Some("/home/me"));
    }

    #[test]
    fn a_line_of_the_far_end_that_is_not_text_is_not_an_answer_and_the_answers_after_it_are_heard() {
        let said = [&b"cursio-far-ready 1\n"[..], b"\xc3\x28 not text\n", br#"{"id":1,"home":"/home/me"}"#, b"\n"].concat();
        let far = Far::over("far-test".into(), Duration::from_secs(1), saying(said));
        let told = far.ask_within(Question::Home, Duration::from_secs(10)).expect("answered");
        assert_eq!(told.home.as_deref(), Some("/home/me"));
    }

    #[test]
    fn a_cursio_that_does_not_know_the_word_is_an_older_one_and_the_other_troubles_are_not() {
        // What an older far end says to a question it was never taught (it is the line that `serve` answers with).
        let told: Told = serde_json::from_str(r#"{"id":3,"error":"this program does not know that question"}"#).unwrap();
        let said = told.error.unwrap();
        assert!(is_older(&said));
        // …and as it is said in words for a person.
        assert!(is_older(&explained(&said, "macmini")));
        assert!(is_older(&trouble_of("cursio: unknown option --far", "macmini")));
        for other in ["macmini did not answer", "the connection was lost", "me@macmini: Permission denied (publickey).", "it wants you signed in"] {
            assert!(!is_older(other), "{other}");
        }
    }

    #[test]
    fn project_question_answers_main_root_and_copy_root_and_stays_compatible_with_older_servers() {
        let dir = std::env::temp_dir().join(format!("cursio-far-proj-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let main_repo = dir.join("app");
        let copy_repo = dir.join("app-worktrees/feat-x");
        std::fs::create_dir_all(main_repo.join(".git/worktrees/feat-x")).unwrap();
        std::fs::create_dir_all(copy_repo.join("src")).unwrap();
        std::fs::write(main_repo.join(".git/HEAD"), "ref: refs/heads/main\n").unwrap();
        std::fs::write(copy_repo.join(".git"), format!("gitdir: {}\n", main_repo.join(".git/worktrees/feat-x").display())).unwrap();
        std::fs::write(main_repo.join(".git/worktrees/feat-x/commondir"), "../..\n").unwrap();
        std::fs::write(main_repo.join(".git/worktrees/feat-x/HEAD"), "ref: refs/heads/feat-x\n").unwrap();

        let told = answer(&Question::Project { dir: copy_repo.join("src").to_string_lossy().into_owned() });
        assert!(crate::projects::same_folder(Path::new(told.root.as_deref().unwrap()), &main_repo));
        assert_eq!(told.branch.as_deref(), Some("feat-x"));
        assert!(crate::projects::same_folder(Path::new(told.project_copy.as_deref().unwrap()), &copy_repo));

        // Older far server JSON without `project_copy` deserializes cleanly with `project_copy: None`.
        let legacy: Told = serde_json::from_str(r#"{"id":1,"root":"/work/app-worktrees/feat-x","branch":"feat-x"}"#).unwrap();
        assert_eq!(legacy.project_copy, None);
        assert_eq!(
            crate::projects::infer_copy_root(Path::new(legacy.root.as_deref().unwrap())),
            Some((PathBuf::from("/work/app"), PathBuf::from("/work/app-worktrees/feat-x")))
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn load_question_round_trips_in_json_and_tracks_delta_across_served_requests() {
        let asked = Asked { id: 17, question: Question::Load };
        let wire = serde_json::to_string(&asked).unwrap();
        assert_eq!(wire, r#"{"id":17,"op":"load"}"#);
        let back: Asked = serde_json::from_str(&wire).unwrap();
        assert_eq!(back, asked);

        let told = Told {
            id: 17,
            load: Some(crate::loadmeter::Reading { cpu: Some(42.5), memory: 61.0, disk: 78.0, at: 1_700_000_000 }),
            ..Told::default()
        };
        let told_wire = serde_json::to_string(&told).unwrap();
        let told_back: Told = serde_json::from_str(&told_wire).unwrap();
        assert_eq!(told_back, told);

        // Over a live far session, the first Load has cpu: None and the second has a CPU delta.
        let dials = Arc::new(AtomicUsize::new(0));
        let far = Far::over("box".into(), Duration::from_secs(1), there("", dials));
        let first = far.ask(Question::Load).expect("first load");
        let r1 = first.load.expect("first reading");
        assert_eq!(r1.cpu, None);
        let second = far.ask(Question::Load).expect("second load");
        let r2 = second.load.expect("second reading");
        assert!(r2.cpu.is_some());

        // An older far server that does not know `op: "load"` replies with the unknown-question error,
        // which `is_older` recognises and maps to `MeterState::Update`.
        let old_reply: Told = serde_json::from_str(r#"{"id":17,"error":"this program does not know that question"}"#).unwrap();
        let err = old_reply.error.unwrap();
        assert!(is_older(&err));
        let mut ring = crate::loadmeter::Ring::default();
        if is_older(&err) {
            ring.mark_update();
        }
        assert_eq!(ring.state_at(1000), crate::loadmeter::MeterState::Update);
    }

    #[test]
    fn the_text_of_the_files_is_looked_through_there_and_its_lines_come_back_over_the_connection() {
        let dir = folder("text");
        project(&dir.join("app"));
        fs::write(dir.join("app/src/main.rs"), "fn main() {}\nlet needle = 1;\n").unwrap();
        fs::write(dir.join("app/Cargo.toml"), "name = \"Needle\"\n").unwrap();
        let app = text_of(&dir.join("app"));
        // As the far end answers it: the files that say the words, with the numbers of the lines, in the order of the paths.
        let found = answer(&Question::Text { root: app.clone(), words: "needle".into() }).text.expect("the far end looked through the files");
        let paths: Vec<&str> = found.files.iter().map(|file| file.path.as_str()).collect();
        assert_eq!(paths, ["Cargo.toml", "src/main.rs"]);
        assert_eq!((found.files[1].lines[0].number, found.files[1].lines[0].text.as_str()), (2, "let needle = 1;"));
        assert!(!found.cut);
        // One letter is not looked for: nothing is read, and the answer is no files and not every file.
        assert!(answer(&Question::Text { root: app.clone(), words: "n".into() }).text.expect("answered").files.is_empty());
        // Through a connection, as a window asks it: the same lines, and a question of the files at the same time does not wait for it.
        let dials = Arc::new(AtomicUsize::new(0));
        let far = Far::over("devbox".into(), Duration::from_millis(50), there("", dials));
        let told = far.ask(Question::Text { root: app.clone(), words: "needle".into() }).unwrap();
        assert_eq!(told.text, Some(found));
        let wire = serde_json::to_string(&Question::Text { root: app, words: "needle".into() }).unwrap();
        assert!(wire.contains("\"op\":\"text\""), "{wire}");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn what_a_far_end_says_of_the_lines_of_its_files_is_not_taken_further_than_a_look_here_would_give_it() {
        use crate::text_find::{Found, Hits, Line};
        let hits = |path: &str, text: &str| Hits { path: path.into(), lines: vec![Line { number: 1, text: text.into() }], more: 0, more_at: (2..=10_000).collect() };
        let mut told = Told {
            text: Some(Found {
                files: vec![
                    hits("../secrets.txt", "x"),
                    hits("/etc/passwd", "x"),
                    hits("ok/a.txt", "x\u{1b}]0;title\u{7}y\u{202e}z"),
                    hits("ok/b.txt", &"w".repeat(5000)),
                ],
                cut: false,
            }),
            ..Told::default()
        };
        told.tidy();
        let found = told.text.expect("the answer is kept");
        let paths: Vec<&str> = found.files.iter().map(|file| file.path.as_str()).collect();
        assert_eq!(paths, ["ok/a.txt", "ok/b.txt"], "a path that leads out of the project is not a file of it");
        let first = &found.files[0].lines[0].text;
        assert!(!first.chars().any(|ch| ch.is_control() || ch == '\u{202e}'), "no control and no turning of the text reaches a row: {first:?}");
        assert!(found.files[1].lines[0].text.chars().count() <= crate::text_find::MOST_SHOWN + 1, "a line is cut at the bound");
        // The numbers of the lines that F4 walks past the listed ones are held to their bound too, and keep their order.
        assert_eq!(found.files[1].more_at.len(), crate::text_find::MOST_WALK);
        assert_eq!(found.files[1].more_at[..3], [2, 3, 4]);
    }
}

// What the far end says of a link (`Item::link`).
#[cfg(test)]
#[path = "far_link_tests.rs"]
mod far_link_tests;

// What a window gets from a Computer whose folders answer slowly or fast, asked all at once and asked one by one.
#[cfg(test)]
#[path = "far_folders_tests.rs"]
mod far_folders_tests;

// What the file connection does apart from the session and the forwards: after a sleep, with a login that waits for a person, when asked to try again, and when the Computer is let go of.
#[cfg(test)]
#[path = "far_channels_tests.rs"]
mod far_channels_tests;

// What the far end does while a folder of its disk does not answer: the other folders are answered, and a question that is asked again or answered late is told as the one it is.
#[cfg(test)]
#[path = "far_stalled_tests.rs"]
mod far_stalled_tests;
