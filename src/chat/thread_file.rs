//! A Thread as a file that a person keeps, sends on or opens again: `Export Thread` writes one (`to_json`) and `Import Thread` reads one (`read`). It is JSON, an entry for each thing that was said or done, in the
//! order it came, each under the agent that said it, so a Thread that went on with another agent keeps whose words each part is. It holds what `chat::export` puts
//! in a document (the words of the person and of the agent, what the agent did as a line each, its plan, the lines that say a turn did not end well) and how each turn
//! ended; what the agent thought, what a command printed and the lines of the window itself (checkpoints, git cards, the seam of a hand-off) are left out, so a file
//! is small and holds nothing that was not read in the Thread. `kind` and `version` are in every file: a file of another kind is not taken for a Thread, and one
//! that a newer layout wrote is said to be newer, never read wrong. Nothing here asks a window; `read_file` is the one place that reads a disk.

use super::{ChatLog, How, Item, Step, StepStatus, Tool, ToolState};
use crate::graphemes;
use serde::{Deserialize, Serialize};
use std::io::Read;
use std::path::Path;

/// What every file says it is, so that the JSON of anything else (a Cursor export, a settings file) is not taken for a Thread.
pub const KIND: &str = "cursio-thread";

/// The layout that this build reads. A file that says a higher number was written by a build that knows more, and is refused as that.
pub const VERSION: u32 = 1;

/// The most that a file may be: a Thread of many days is a few megabytes, so a file of more is not one, and it is not read to find out.
pub const MOST_BYTES: u64 = 32 << 20;

/// The most entries that a file may list. Every entry that is read is held as a row, and a row costs hundreds of bytes whatever it says, so a file of the most bytes that has only small ones would hold
/// a thousand megabytes; the Threads that the window keeps are of a few thousand rows, and a file of more is not one that `Export Thread` wrote.
pub const MOST_ENTRIES: usize = 50_000;

/// What the reader of the list of entries says when there are more than `MOST_ENTRIES`: `read` tells it from an entry that cannot be read.
const TOO_MANY: &str = "too many entries";

/// The most graphemes kept of a name, a title or a folder.
const MOST_NAME: usize = 120;

/// The most graphemes kept of the one line that says what the agent did: a command can be a page long.
const MOST_DID: usize = 200;

/// The most graphemes of a title that is made of the first thing the person said.
const MOST_FIRST: usize = 60;

/// The most graphemes kept of the folder that a Thread worked in.
const MOST_FOLDER: usize = 4096;

/// The most graphemes kept of what kind of call a call of the agent was.
const MOST_KIND: usize = 32;

/// The most graphemes of the title that go into the name that `Export Thread` offers for its file.
const MOST_SLUG: usize = 40;

/// What a file is, once read: the agent that said what is in it, its name, the folder it worked in and its rows, each with the agent that said it.
#[derive(Debug, PartialEq)]
pub struct Thread {
    pub agent: String,
    pub title: String,
    pub folder: String,
    pub rows: Vec<(Item, String)>,
}

/// Why a file was not taken for a Thread. `words` says it to a person.
#[derive(Debug, PartialEq, Eq)]
pub enum Refused {
    /// The disk would not give it: the cause in words that go after a colon (`it is not there`).
    Unreadable(String),
    /// More than `MOST_BYTES`.
    TooLarge,
    /// Not JSON: where the text stops making sense.
    NotJson(String),
    /// JSON, but not of the kind of a Thread (or of no layout that was ever written).
    NotAThread,
    /// A Thread that a newer layout wrote: its number.
    Newer(u32),
    /// A Thread, with an entry that cannot be read: where it is.
    Damaged(String),
    /// More entries than `MOST_ENTRIES`.
    TooMany,
    /// A Thread with nothing in it.
    Nothing,
}

impl Refused {
    /// The cause, in words that go after a colon: lower case and no full stop, as `io_words::why` says its own.
    pub fn words(&self) -> String {
        match self {
            Refused::Unreadable(why) => why.clone(),
            Refused::TooLarge => tr!("it is too large to be a Thread").to_string(),
            Refused::NotJson(place) => tr_f!("it is not JSON ({place})", place = place),
            Refused::NotAThread => tr!("it is not a Cursio Thread").to_string(),
            Refused::Newer(version) => tr_f!("it was saved in a newer layout ({version}) than this Cursio reads", version = version),
            Refused::Damaged(place) => tr_f!("an entry of it cannot be read ({place})", place = place),
            Refused::TooMany => tr_f!("it has more than {most} entries", most = MOST_ENTRIES),
            Refused::Nothing => tr!("there is nothing in it").to_string(),
        }
    }
}

/// The first words of a file, read before the rest: what it is, and which layout. Nothing else of it is looked at, so a file of another kind or of a newer layout is
/// told from one that is broken.
#[derive(Deserialize)]
struct Header {
    kind: Option<String>,
    version: Option<u32>,
}

/// The whole file.
#[derive(Serialize, Deserialize)]
struct Document {
    kind: String,
    version: u32,
    /// The agent that the Thread was with, where an entry names none of its own.
    #[serde(default)]
    agent: String,
    #[serde(default)]
    title: String,
    /// The folder it worked in, on the computer it was written on.
    #[serde(default)]
    folder: String,
    #[serde(deserialize_with = "entries_up_to_most")]
    entries: Vec<Entry>,
}

/// The list of entries of a file, read as far as `MOST_ENTRIES`: one more is no list that is read (`TOO_MANY`), and what is after it is not looked at.
fn entries_up_to_most<'de, D: serde::Deserializer<'de>>(deserializer: D) -> Result<Vec<Entry>, D::Error> {
    struct Listed;
    impl<'de> serde::de::Visitor<'de> for Listed {
        type Value = Vec<Entry>;

        fn expecting(&self, formatter: &mut std::fmt::Formatter) -> std::fmt::Result {
            formatter.write_str("a list of entries")
        }

        fn visit_seq<A: serde::de::SeqAccess<'de>>(self, mut list: A) -> Result<Vec<Entry>, A::Error> {
            let mut entries = Vec::with_capacity(list.size_hint().unwrap_or(0).min(1024));
            while let Some(entry) = list.next_element::<Entry>()? {
                if entries.len() == MOST_ENTRIES {
                    return Err(serde::de::Error::custom(TOO_MANY));
                }
                entries.push(entry);
            }
            Ok(entries)
        }
    }
    deserializer.deserialize_seq(Listed)
}

/// One thing that was said or done, and the agent that said it where that is not the one the file names (a Thread that went on with another agent).
#[derive(Serialize, Deserialize)]
struct Entry {
    #[serde(default, skip_serializing_if = "String::is_empty")]
    by: String,
    #[serde(flatten)]
    what: What,
}

#[derive(Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum What {
    /// What the person said, and the paths of the files that went along with it.
    You {
        text: String,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        files: Vec<String>,
    },
    /// What the agent said, in Markdown.
    Said { text: String },
    /// What the agent did, as one line: what it is called, what kind of call it was and how it stands.
    Did {
        title: String,
        #[serde(default, skip_serializing_if = "String::is_empty")]
        kind: String,
        #[serde(default)]
        state: Standing,
    },
    Plan { steps: Vec<Planned> },
    /// How a turn ended.
    End {
        how: How,
        #[serde(default, skip_serializing_if = "String::is_empty")]
        words: String,
        #[serde(default)]
        secs: u64,
    },
    /// A line of the Thread that says something went wrong (`bad`), or any other line that a file may carry.
    Note {
        text: String,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        bad: bool,
    },
}

/// How a call of the agent stands in a file. A call that was still running when the file was written is not running now: it is read as stopped.
#[derive(Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Standing {
    #[default]
    Done,
    Failed,
    Stopped,
    Running,
}

#[derive(Serialize, Deserialize)]
struct Planned {
    what: String,
    #[serde(default)]
    status: Phase,
}

#[derive(Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Phase {
    #[default]
    Pending,
    Doing,
    Done,
}

/// Reads a Thread out of the text of a file. The text is checked before it is trusted: it is JSON, it says it is a Thread, its layout is one this build knows and it has
/// something in it. An entry that says nothing (no words, no title, no steps) is left out; a call that was running is stopped; a name is cut to a sane length.
pub fn read(text: &str) -> Result<Thread, Refused> {
    let text = text.trim_start_matches('\u{feff}');
    let header: Header = serde_json::from_str(text).map_err(|error| if error.is_data() { Refused::NotAThread } else { Refused::NotJson(crate::io_words::json_place(&error)) })?;
    if header.kind.as_deref() != Some(KIND) {
        return Err(Refused::NotAThread);
    }
    match header.version {
        Some(version) if version > VERSION => return Err(Refused::Newer(version)),
        Some(1..) => {}
        _ => return Err(Refused::NotAThread),
    }
    let document: Document = serde_json::from_str(text).map_err(|error| {
        if error.to_string().starts_with(TOO_MANY) { Refused::TooMany } else { Refused::Damaged(crate::io_words::json_place(&error)) }
    })?;
    let agent = graphemes::head(document.agent.trim(), MOST_NAME).to_string();
    let rows: Vec<(Item, String)> = document
        .entries
        .into_iter()
        .enumerate()
        .filter_map(|(at, entry)| {
            let by = match entry.by.trim() {
                "" => agent.clone(),
                name => graphemes::head(name, MOST_NAME).to_string(),
            };
            item_of(entry.what, at).map(|item| (item, by))
        })
        .collect();
    if rows.is_empty() {
        return Err(Refused::Nothing);
    }
    let named = graphemes::head(document.title.trim(), MOST_NAME);
    let title = if named.is_empty() { first_words(rows.iter().map(|(item, _)| item)) } else { named.to_string() };
    Ok(Thread { agent, title, folder: graphemes::head(document.folder.trim(), MOST_FOLDER).to_string(), rows })
}

/// Reads the file at `path`: no more than `MOST_BYTES` of it, as text. What the disk says of a file that is not there, is a folder or is no text is `io_words`'.
pub fn read_file(path: &Path) -> Result<Thread, Refused> {
    let unreadable = |error: std::io::Error| Refused::Unreadable(crate::io_words::why_at(path, &error));
    let file = std::fs::File::open(path).map_err(unreadable)?;
    if file.metadata().is_ok_and(|meta| meta.len() > MOST_BYTES) {
        return Err(Refused::TooLarge);
    }
    let mut text = String::new();
    // One byte more than the most, so that a file of exactly the most is told from one that is longer, and a file that grew while it was read is not read whole.
    file.take(MOST_BYTES + 1).read_to_string(&mut text).map_err(unreadable)?;
    if text.len() as u64 > MOST_BYTES {
        return Err(Refused::TooLarge);
    }
    read(&text)
}

/// The Thread's name where there is none: the first line of the first thing the person said.
fn first_words<'a>(mut items: impl Iterator<Item = &'a Item>) -> String {
    let first = items.find_map(|item| match item {
        // A prompt that another agent sent has its mark in front of its words (`control::tagged`): the name is what it asked, not the mark.
        Item::User { text, .. } => crate::control::untagged(text).map_or(crate::assistant_rooms::transcript::visible(text), |sender| sender.words).lines().map(str::trim).find(|line| !line.is_empty()),
        _ => None,
    });
    first.map(|line| graphemes::head(line, MOST_FIRST).to_string()).unwrap_or_default()
}

/// The row that an entry is, or none where it says nothing. `at` is the entry's place, which makes the id of a call: no two calls of one file have the same.
fn item_of(what: What, at: usize) -> Option<Item> {
    match what {
        What::You { text, files } => (!text.trim().is_empty() || !files.is_empty()).then_some(Item::User { text, queued: false, files }),
        What::Said { text } => (!text.trim().is_empty()).then_some(Item::Said(text)),
        What::Did { title, kind, state } => {
            let title = one_line(&title);
            (!title.is_empty()).then(|| {
                let state = match state {
                    Standing::Done => ToolState::Done,
                    Standing::Failed => ToolState::Failed,
                    Standing::Stopped | Standing::Running => ToolState::Stopped,
                };
                Item::Tool(Tool {
                    id: format!("imported-{at}"),
                    title: graphemes::head(&title, MOST_DID).to_string(),
                    kind: graphemes::head(kind.trim(), MOST_KIND).to_string(),
                    state,
                    details: Vec::new(),
                    whole: Vec::new(),
                    parent: None,
                    agent: None,
                    args: None,
                    purpose: None,
                })
            })
        }
        What::Plan { steps } => {
            let steps: Vec<Step> = steps
                .into_iter()
                .filter(|step| !step.what.trim().is_empty())
                .map(|step| Step {
                    what: one_line(&step.what),
                    status: match step.status {
                        Phase::Pending => StepStatus::Pending,
                        Phase::Doing => StepStatus::Doing,
                        Phase::Done => StepStatus::Done,
                    },
                })
                .collect();
            (!steps.is_empty()).then_some(Item::Plan(steps))
        }
        What::End { how, words, secs } => Some(Item::Footer { how, words, secs }),
        What::Note { text, bad } => (!text.trim().is_empty()).then_some(Item::Note { text, bad }),
    }
}

/// The words on one line: a title that was written with line breaks in it is one row of the Thread, not several.
fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The name that a Thread is kept under: the one it has (`named`, as one line), or else the first line of the first thing its person said.
pub fn title_of(log: &ChatLog, named: &str) -> String {
    let named = graphemes::head(&one_line(named), MOST_NAME).to_string();
    if named.is_empty() { first_words(log.items.iter()) } else { named }
}

/// The text of the file for the Thread in `log`, under `title`, as it stands now: an entry for each thing that was said or done, each naming the agent that said it where that is
/// not the agent that the Thread is with. None where no words of either side are left to write, which is no document: the person has sent nothing and the agent has said nothing
/// (`export::has_words`, but for the message that waits). What the file leaves out is what `read` does not take in: what the agent thought, what a command printed, the cards that
/// asked something (an answer that was a secret is told in no saved Thread, and a card is no row of any: `chat_kept`), the lines of the window itself (checkpoints, git cards, the
/// seam of a hand-off, notes that went well), and a message of the person that still waits in the queue, which the agent has not been given and a stop gives back to the field. A
/// call that is running is written as running, and a reader stops it.
pub fn to_json(log: &ChatLog, title: &str, folder: &str) -> Option<String> {
    let agent = log.who.trim();
    let entries: Vec<Entry> = log
        .items
        .iter()
        .enumerate()
        .filter_map(|(at, item)| {
            let by = log.author_of(at).trim();
            entry_of(item, if by == agent { "" } else { by })
        })
        .collect();
    // What the agent did and how its turns ended, with no word of either side among it, is no more of a document than a Thread with nothing said (a Thread whose only message waits in the queue).
    if !entries.iter().any(|entry| matches!(entry.what, What::You { .. } | What::Said { .. })) {
        return None;
    }
    let document = Document {
        kind: KIND.to_string(),
        version: VERSION,
        agent: graphemes::head(agent, MOST_NAME).to_string(),
        title: graphemes::head(&one_line(title), MOST_NAME).to_string(),
        folder: graphemes::head(folder.trim(), MOST_FOLDER).to_string(),
        entries,
    };
    let mut text = serde_json::to_string_pretty(&document).ok()?;
    text.push('\n');
    Some(text)
}

/// The entry that a row is, said by `by` (empty for the agent of the file), or none where the file keeps nothing of it.
fn entry_of(item: &Item, by: &str) -> Option<Entry> {
    let what = match item {
        Item::User { queued: true, .. } => return None,
        Item::User { text, files, .. } if !text.trim().is_empty() || !files.is_empty() => What::You { text: text.clone(), files: files.clone() },
        Item::Said(text) if !text.trim().is_empty() => What::Said { text: text.clone() },
        Item::Tool(tool) => {
            let title = one_line(&tool.title);
            if title.is_empty() {
                return None;
            }
            let state = match tool.state {
                ToolState::Done => Standing::Done,
                ToolState::Failed => Standing::Failed,
                ToolState::Stopped => Standing::Stopped,
                ToolState::Running => Standing::Running,
            };
            What::Did { title: graphemes::head(&title, MOST_DID).to_string(), kind: graphemes::head(tool.kind.trim(), MOST_KIND).to_string(), state }
        }
        Item::Plan(steps) => {
            let steps: Vec<Planned> = steps
                .iter()
                .filter(|step| !step.what.trim().is_empty())
                .map(|step| Planned {
                    what: one_line(&step.what),
                    status: match step.status {
                        StepStatus::Pending => Phase::Pending,
                        StepStatus::Doing => Phase::Doing,
                        StepStatus::Done => Phase::Done,
                    },
                })
                .collect();
            if steps.is_empty() {
                return None;
            }
            What::Plan { steps }
        }
        Item::Footer { how, words, secs } => What::End { how: *how, words: words.clone(), secs: *secs },
        Item::Note { text, bad: true } if !text.trim().is_empty() => What::Note { text: text.clone(), bad: true },
        Item::Failure(failure) if failure.error && !failure.title.trim().is_empty() => What::Note { text: failure.title.trim().to_string(), bad: true },
        _ => return None,
    };
    Some(Entry { by: by.to_string(), what })
}

/// The name that the dialog of `Export Thread...` offers: `thread-` and the title as one run of its letters and digits (of any script) with a hyphen between the words, at
/// most `MOST_SLUG` graphemes of it, then `.json`. A title with no letter or digit in it gives `thread.json`. Nothing but letters, digits and hyphens comes from the title, so no title
/// can name a folder, begin with a dot, hide its ending or take a name that the system keeps for itself.
pub fn file_name(title: &str) -> String {
    named(title, "json")
}

/// The name that the dialog of `Export Thread as markdown...` offers: made as `file_name` makes its own and ending in `.md`, so that the two files of one Thread stand side by side.
pub fn markdown_name(title: &str) -> String {
    named(title, "md")
}

fn named(title: &str, ending: &str) -> String {
    // A letter written as a letter and its mark is one letter, as the keyboard's own is: the mark is no letter, so left apart it would be a hyphen in the name.
    let title = crate::fold::form(title);
    let mut slug = String::new();
    for ch in title.chars() {
        if ch.is_alphanumeric() {
            slug.extend(ch.to_lowercase());
        } else if !slug.is_empty() && !slug.ends_with('-') {
            slug.push('-');
        }
    }
    let slug = graphemes::head(slug.trim_end_matches('-'), MOST_SLUG).trim_end_matches('-').to_string();
    if slug.is_empty() { format!("thread.{ending}") } else { format!("thread-{slug}.{ending}") }
}
