//! A quote of what a Terminal printed: the words that were selected, kept as they were, and a record of where they came from.
//!
//! What goes along with a message is the words and nothing else (`Capture::file_text`): not the lines around them, not the command that printed them unless it was selected too,
//! and nothing of the environment. Where they came from stays on this computer, in a record that is kept apart from the file (`Record`, `records_dir`): the pane, the run of the command as the shell marked it
//! (when its output began, what was typed, which of its lines these are) and the project the pane was in. The record is what a press on the chip goes back to the lines by. It is never
//! sent, and it is trusted for nothing: the lines are shown only where the same run is still in the pane and its lines still say what the quote says (`fits`), and a pane number
//! that a later pane took over, a history that was cut and a screen that was cleared are told apart from "the lines are there" by that and by nothing else.
//!
//! This file is the part that needs no window: what a selection comes to (`Capture::new`), what its file and its record are, and whether rows still hold it (`fits`). Reading the rows
//! is `Terminal::excerpt_of_selection` and `Terminal::excerpt_standing`; the chip is `chat_ui::view_excerpt`.

use crate::cmdblocks::Part;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// The word that begins the name of the file of a quote (`excerpt-3fa2b1c4-0123456789ab.txt`): what a kept file is the chip of is told by it (`chat_ui::context::kind_of_file`).
pub const WORD: &str = "excerpt";

/// What a quote says where its record says that it has no way back to the Terminal, because it was not taken from one command that the shell marked.
pub const NOT_ONE_COMMAND: &str = tr_const!("It was not taken from one command, so there is nowhere to go back to");

/// What a quote says where nothing is kept of where it came from (its record is gone, or cannot be read): whether it was taken from one command is not known, so that is not said.
pub const SOURCE_UNAVAILABLE: &str = tr_const!("Source unavailable");

/// What it says where the lines of its command are not in the Terminal any more.
pub const NOT_IN_THE_TERMINAL: &str = tr_const!("Its lines are no longer in the Terminal, so there is nowhere to go");

/// The most letters that a quote keeps. A selection of more is refused and not cut: a quote is the selected words exactly, or it is not made.
pub const MOST: usize = 100_000;

/// How many letters of the command line are kept in the record, for the name of the chip.
const COMMAND_MOST: usize = 120;

/// How long the name of a chip is, in letters.
const LABEL_MOST: usize = 48;

/// How much of a kept file is read back (a letter is up to four bytes, and the line that ends it).
const READ_MOST: u64 = MOST as u64 * 4 + 1_024;

/// What `Run::serial` says of a run that its pane saw with no name: a server of an earlier build does not give one, and a run that began before the server did has none for good. A name that a pane
/// counts to comes to this number once in 2^64, and the quote then loses the refusal that a differing name gives, and nothing else.
pub const UNNAMED: u64 = 0;

/// The command that printed (or was typed as) the lines of a quote, as the shell marked it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Run {
    /// When its output began, in milliseconds since the epoch by the clock of whoever heard the shell say so (`cmdblocks::Block::started`): what tells one run from another, and what
    /// outlasts a scroll, a reflow and the history being let go of.
    pub started: u64,
    /// What the command line comes to (`digest`), so that another command that began in the same moment is not taken for this one.
    pub digest: u64,
    /// Whether the lines are of what it printed or of the line that was typed.
    pub part: Part,
    /// The first line that was quoted, counted from 1 in the lines of that part (a line that ran over the edge of the pane is one line), and how many lines there are.
    pub first: usize,
    pub lines: usize,
    /// The command as it was typed, cut, for the name of the chip. None where the shell did not say it or where it looks like it holds a secret: the chip is then called by its words.
    pub command: Option<String>,
    /// How it ended, where the shell said. A run that ended another way is another run, whatever its moment and its command say (`terminal::excerpt::block_of`).
    pub exit: Option<i32>,
    /// Whether another run of the same command had begun so near it, when it was quoted, that two clocks may put them together (twice the reach of one clock from the other). Nothing in a picture
    /// of the pane that a server sends later can then say which of the two a moment is of, even where one of them is left: such a quote is found by its own moment and by no other.
    pub twin: bool,
    /// The name that the pane counted for the run (`Mark::serial`) when it was quoted, or `UNNAMED` where the pane saw it with none. A quote is never found at a run that has a different one, however near its
    /// moment is, and never at a run because the name is the same (`terminal::excerpt::block_of`): the name is a count that the window and the server keep apart and can be out of step. A run is named when it
    /// begins and never after, so a run that had none is not one that a server named later. None for a record that an earlier build kept: it says nothing, and the quote is found by its moments as it was.
    pub serial: Option<u64>,
    /// The folder that the shell said it was in when the command was typed (`cmdblocks::Block::cwd`), where it said. It tells a run from another the way a name does, and finds none: a run that the picture of
    /// a server holds with another folder is another run, however near its moment is. None where the shell said nothing, and for a record that an earlier build kept: the moments decide then.
    pub cwd: Option<String>,
    /// What all the lines that the run printed come to (`digest`), where it had ended when it was quoted and printed any. It tells a run from another and finds none: a run that the picture of a server
    /// of an earlier build holds near the moment of the quote, with its command, its folder and its status, and that says the quoted words, is another run if it printed other lines
    /// (`terminal::excerpt::standing_by`). None where the run was still going, and for a record that an earlier build kept: the moments decide then.
    pub output: Option<u64>,
}

impl Run {
    /// The last line that was quoted, counted as `first` is.
    pub fn last(&self) -> usize {
        self.first + self.lines.saturating_sub(1)
    }
}

/// Where a quote came from, as this computer keeps it apart from the file that goes along with a message.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Record {
    /// The pane that held the Terminal. Panes are numbered by the session server, and a number that a later pane has taken over is no reason to take that pane for this one: see `Standing`.
    pub pane: u32,
    /// The run that the lines are of, where the selection lay inside the output or the command line of one run that the shell marked. None for any other selection (it began in a prompt, ran
    /// over two runs, was a block, or the shell marks nothing): the words are quoted all the same, and there is no way back to them.
    pub run: Option<Run>,
    /// The root of the project that the pane was in, where it was in one: a Thread that works in another is asked before it takes the words.
    pub project: Option<String>,
    /// When it was quoted, in milliseconds since the epoch.
    pub at: u64,
}

/// What a selection comes to when it is quoted: the words, and where they came from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Capture {
    pub text: String,
    pub record: Record,
}

/// Why a selection is not quoted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// Nothing that can be read was selected.
    Nothing,
    /// It holds more letters than a quote keeps.
    TooLong(usize),
}

/// Whether the lines that were quoted are where the record says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Standing {
    /// The same run is in the pane and its lines say what the quote says: the first and the last row of them, as the grid numbers its rows. A screen that was cleared keeps its lines in the
    /// history (the `clear` of a Mac, Ctrl-L), so they are found above the screen, where they went, and never among the lines that were written in their place.
    Here { top: i32, bottom: i32 },
    /// The run is in the pane and the lines at that place say something else now (a program drew over them).
    Changed,
    /// The run is not in the pane any more: its history was cut or erased (a `clear` that erases the history, as the one of a Linux terminal and `Terminal::clear_scrollback` do), the pane is
    /// closed, or the number that the pane had is another pane's now.
    Gone,
    /// The pane shows a full-screen program, which has no history to show the run in; it comes back when the program ends.
    Hidden,
    /// The quote was not taken from one marked run, so it has no place to go back to.
    Unmarked,
    /// The pane keeps only the newest of its lines because it was out of sight for a while (`Terminal::lighten`), and the run is not among them: it may be among the lines that were let go of,
    /// which the server keeps and gives back when the pane is shown again. It is not told to be gone, and the chip is not marked as if it were.
    Light,
}

impl Capture {
    /// The words of a selection as they are quoted: the selection's own, with what a terminal cannot hold taken out (a control character is no letter), the padding at the ends of the lines
    /// and the empty lines at the end taken off, and nothing else changed. Where the selection lay in a run (`record.run`), the count of its lines is the count of these.
    pub fn new(raw: &str, mut record: Record) -> Result<Capture, Refusal> {
        let text = defused(raw);
        if text.is_empty() {
            return Err(Refusal::Nothing);
        }
        let letters = text.chars().count();
        if letters > MOST {
            return Err(Refusal::TooLong(letters));
        }
        if let Some(run) = record.run.as_mut() {
            run.lines = text.split('\n').count();
        }
        Ok(Capture { text, record })
    }

    /// The words of the file, which are the selection's and no others: the agent is told what a person selected and nothing that stood around it.
    pub fn file_text(&self) -> String {
        format!("{}\n", self.text)
    }

    /// What the chip is called: the command, where it is known, else the first line of the words.
    pub fn label(&self) -> String {
        label_of(Some(&self.record), &self.text)
    }

    /// The name that the file begins with, which tells this quote from another that says the same words in another place: the record is the file's by that name.
    pub fn stem(&self) -> String {
        format!("{WORD}-{:08x}", self.record.identity(&self.text))
    }
}

/// What a chip is called: the command, where the record has it, else the first line of the words that has anything on it. A chip whose record is gone is called by its words.
pub fn label_of(record: Option<&Record>, text: &str) -> String {
    let command = record.and_then(|record| record.run.as_ref()).and_then(|run| run.command.as_deref()).filter(|command| !command.trim().is_empty());
    let named = command.map(str::to_string).or_else(|| text.lines().map(str::trim).find(|line| !line.is_empty()).map(str::to_string)).unwrap_or_default();
    let head = crate::graphemes::head(&named, LABEL_MOST);
    if head.len() < named.len() { format!("{head}\u{2026}") } else { head.to_string() }
}

/// The selection's words with what cannot be quoted as it is taken out: a control character (a tab stays), the blanks at the ends of the lines, and the empty lines at the end.
pub fn defused(raw: &str) -> String {
    let text = raw.replace("\r\n", "\n").replace('\r', "\n");
    let mut lines: Vec<String> = text.split('\n').map(|line| line.chars().filter(|letter| *letter == '\t' || !letter.is_control()).collect::<String>().trim_end().to_string()).collect();
    while lines.last().is_some_and(String::is_empty) {
        lines.pop();
    }
    lines.join("\n")
}

/// A number that is the same for the same text and another for any other: what a command line comes to, kept in the record in place of a way to read it back.
pub fn digest(command: &str) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in command.trim().bytes() {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

/// The command as the record keeps it: cut, and none where it looks as if it holds a secret (the rule of the shell's hints, `typeahead::looks_secret`) or says nothing.
pub fn kept_command(command: &str) -> Option<String> {
    let command = command.trim();
    if command.is_empty() || crate::typeahead::looks_secret(command) {
        return None;
    }
    Some(crate::graphemes::head(command, COMMAND_MOST).to_string())
}

/// Whether rows that hold `rows` as their words still say a quote of `text`: the same lines, line for line. The first line of the quote may be the end of its row's line (a selection
/// begins where it is begun), the last may be its beginning, and where the quote is one line it may be a part of it; every line between is the same line. The blanks at the ends
/// of the lines are not looked at, for a terminal pads a row with them and a quote leaves them off.
pub fn fits(rows: &str, text: &str) -> bool {
    let want: Vec<&str> = text.split('\n').map(str::trim_end).collect();
    let got: Vec<&str> = rows.split('\n').map(str::trim_end).collect();
    if want.is_empty() || want.len() != got.len() || want.iter().all(|line| line.is_empty()) {
        return false;
    }
    let last = want.len() - 1;
    if last == 0 {
        return got[0].contains(want[0]);
    }
    got[0].ends_with(want[0]) && got[last].starts_with(want[last]) && want[1..last] == got[1..last]
}

impl Record {
    /// A number that is the same for the same quote of the same place and another for any other: the name of the file is made from it. A quote that lies in a run is told by the pane, the run and
    /// the lines (the words are in the hash of the file); one that does not, by the pane and its words, so that the same words from another pane are another chip, and the same quote pressed
    /// twice is one.
    fn identity(&self, text: &str) -> u32 {
        let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
        let mut eat = |bytes: &[u8]| {
            for byte in bytes {
                hash ^= u64::from(*byte);
                hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
            }
        };
        eat(&self.pane.to_le_bytes());
        match &self.run {
            Some(run) => {
                eat(&run.started.to_le_bytes());
                eat(&run.digest.to_le_bytes());
                eat(&[u8::from(run.part == Part::Output)]);
                eat(&(run.first as u64).to_le_bytes());
                eat(&(run.lines as u64).to_le_bytes());
            }
            None => eat(text.as_bytes()),
        }
        (hash ^ (hash >> 32)) as u32
    }

    pub fn to_json(&self) -> String {
        let run = self.run.as_ref().map(|run| {
            serde_json::json!({
                "started": run.started,
                "digest": format!("{:016x}", run.digest),
                "part": if run.part == Part::Output { "output" } else { "command" },
                "first": run.first,
                "lines": run.lines,
                "command": run.command,
                "exit": run.exit,
                "twin": run.twin,
                "serial": run.serial,
                "cwd": run.cwd,
                "output": run.output.map(|output| format!("{output:016x}")),
            })
        });
        serde_json::json!({ "v": 1, "pane": self.pane, "project": self.project, "at": self.at, "run": run }).to_string()
    }

    /// The record that `to_json` wrote; none for words that are not one, or that are of a version this one does not know.
    pub fn from_json(words: &str) -> Option<Record> {
        let value: serde_json::Value = serde_json::from_str(words).ok()?;
        if value.get("v")?.as_u64()? != 1 {
            return None;
        }
        let number = |from: &serde_json::Value, key: &str| from.get(key).and_then(serde_json::Value::as_u64);
        let text = |from: &serde_json::Value, key: &str| from.get(key).and_then(serde_json::Value::as_str).map(str::to_string);
        let run = match value.get("run") {
            Some(run) if !run.is_null() => Some(Run {
                started: number(run, "started")?,
                digest: u64::from_str_radix(&text(run, "digest")?, 16).ok()?,
                part: match text(run, "part")?.as_str() {
                    "output" => Part::Output,
                    "command" => Part::Command,
                    _ => return None,
                },
                first: usize::try_from(number(run, "first")?).ok().filter(|first| *first >= 1)?,
                lines: usize::try_from(number(run, "lines")?).ok().filter(|lines| *lines >= 1)?,
                command: text(run, "command"),
                exit: run.get("exit").and_then(serde_json::Value::as_i64).and_then(|exit| i32::try_from(exit).ok()),
                // A record that an earlier build kept does not say: it is taken for a run that had no twin, as it was.
                twin: run.get("twin").and_then(serde_json::Value::as_bool).unwrap_or(false),
                // Nor does it say a name, and a run that had none is found by its moments.
                serial: run.get("serial").and_then(serde_json::Value::as_u64),
                // Nor a folder, and a folder that is no words is none: it would tell every run that has one from this.
                cwd: text(run, "cwd").filter(|cwd| !cwd.is_empty()),
                // Nor the lines it printed, and words that are no number are none: it would tell every run that has them from this.
                output: text(run, "output").and_then(|output| u64::from_str_radix(&output, 16).ok()),
            }),
            _ => None,
        };
        Some(Record { pane: u32::try_from(number(&value, "pane")?).ok()?, run, project: text(&value, "project"), at: number(&value, "at")? })
    }
}

/// Where the records of quotes are kept: a private folder of its own, and never the one that holds the files that go along with a message. An agent is let read a file of THAT folder without being
/// asked, so a record in it would hand over the command that the person typed, which no one selected.
pub fn records_dir() -> PathBuf {
    // A test build keeps it with the other folders of the test process, which go when it ends.
    #[cfg(test)]
    return crate::testkit::scratch::process_dir("cursio-excerpts");
    #[cfg(not(test))]
    std::env::temp_dir().join("cursio-excerpts")
}

/// Where the record of the file at `path` is kept: in `records_dir`, by the name of the file.
pub fn record_path(path: &Path) -> PathBuf {
    record_path_in(&records_dir(), path)
}

/// `record_path` in the folder `dir`.
fn record_path_in(dir: &Path, path: &Path) -> PathBuf {
    let stem = path.file_stem().and_then(|stem| stem.to_str()).unwrap_or_default();
    dir.join(format!("{stem}.json"))
}

/// The record is kept apart from the file, whole or not at all (`atomic_file`), and private to the person as the file is. Its folder is made for the person alone and is refused where it is
/// not (`atomic_file::private_folder`), for a `TMPDIR` may say `/tmp`, which is anyone's: a folder that another account made there first, or a link that it left, is no place to write in.
pub fn keep_record(path: &Path, record: &Record) -> std::io::Result<()> {
    keep_record_in(&records_dir(), path, record)
}

/// `keep_record` in the folder `dir`.
fn keep_record_in(dir: &Path, path: &Path, record: &Record) -> std::io::Result<()> {
    crate::atomic_file::private_folder(dir)?;
    crate::atomic_file::write_quick(&record_path_in(dir, path), record.to_json().as_bytes(), crate::atomic_file::PRIVATE)?;
    let name = path.to_str().unwrap_or_default();
    forget(name);
    // The same lines selected and quoted again with a run to go back to are in the Terminal just now: what a press found of them before (`mark_lost`) is not said of this quote any more, and of no other.
    // A selection that lay in no run has nothing to be found by, so it leaves every mark as it was.
    if record.run.is_some() {
        clear_lost(name);
    }
    Ok(())
}

thread_local! {
    /// What the chip of a quote says of its record, by the file, so that a frame never reads a file twice.
    static KNOWN: std::cell::RefCell<HashMap<String, Option<Record>>> = Default::default();
}

/// What is known of the record of `path` is let go of: it was written again (or, for a test, the system tidied the file away).
pub(crate) fn forget(path: &str) {
    KNOWN.with(|known| {
        known.borrow_mut().remove(path);
    });
}

/// The record of a quote that was kept for a message, read once. None where there is none (it was never written, or the temporary folder was cleared of it) or it is not one of this program's:
/// the chip then says its words and nothing of where they came from, and a press on it says that its source is unavailable (`SOURCE_UNAVAILABLE`), not that it was taken from no command.
pub fn record_of(path: &str) -> Option<Record> {
    if let Some(known) = KNOWN.with(|known| known.borrow().get(path).cloned()) {
        return known;
    }
    let read = std::fs::read_to_string(record_path(Path::new(path))).ok().and_then(|words| Record::from_json(&words));
    KNOWN.with(|known| {
        let mut known = known.borrow_mut();
        if known.len() >= 256 {
            known.clear();
        }
        known.insert(path.to_string(), read.clone());
    });
    read
}

thread_local! {
    /// The quotes (by their files) that were pressed when the lines they were taken from were not in the pane any more: their chips say so until a press finds the lines again (`clear_lost`), or
    /// the same lines are quoted again with a run to go back to (`keep_record`). They are the process's own: a restart brings the chips of a draft back unmarked, and a press finds out again.
    static LOST: std::cell::RefCell<std::collections::HashSet<String>> = Default::default();
}

/// A press on the chip of `path` found that its lines are not in the pane any more (they were drawn over, the history let go of them, the screen was cleared, the tab of the Terminal was closed).
/// The chip says so from then on, until a press finds the lines again (`clear_lost`) or the same lines are selected and quoted again with a run to go back to (`keep_record`), and keeps the words as they were selected.
pub fn mark_lost(path: &str) {
    LOST.with(|lost| {
        let mut lost = lost.borrow_mut();
        if lost.len() >= 256 {
            lost.clear();
        }
        lost.insert(path.to_string());
    });
}

/// Whether a press on the chip of `path` found that its lines are not in the pane (`mark_lost`).
pub fn is_lost(path: &str) -> bool {
    LOST.with(|lost| lost.borrow().contains(path))
}

/// A press on the chip of `path` found its lines in the pane after all: the chip does not go on saying that they are gone. A Terminal that was closed and is open again (a tab that comes back
/// with its programs, `Reopen Closed Tab`) is the case: the press that found its tab closed marked the chip, and only a press that finds the lines, or the same lines quoted again with a run to go
/// back to (`keep_record`), can take that mark away.
pub fn clear_lost(path: &str) {
    LOST.with(|lost| {
        lost.borrow_mut().remove(path);
    });
}

/// The pane `pane` is in a window again with what it had (a closed tab brought back with its programs): the chips of its quotes that were marked as gone are no longer, so that they say nothing
/// of it until a press finds out. A press is still what decides: it finds the lines or marks the chip again.
pub fn clear_lost_in(pane: u32) {
    let marked: Vec<String> = LOST.with(|lost| lost.borrow().iter().cloned().collect());
    for path in marked {
        if record_of(&path).is_some_and(|record| record.pane == pane) {
            clear_lost(&path);
        }
    }
}

/// The words of a quote as its file keeps them (the line that ends the file is not a part of them): what a press on the chip compares the rows with, and what the tip of the chip says.
/// None where the file is gone or holds no words.
pub fn words_of_file(path: &str) -> Option<String> {
    use std::io::Read as _;
    let mut bytes = Vec::new();
    std::fs::File::open(path).ok()?.take(READ_MOST).read_to_end(&mut bytes).ok()?;
    let text = String::from_utf8_lossy(&bytes);
    let words = text.strip_suffix('\n').unwrap_or(&text);
    (!words.is_empty()).then(|| words.to_string())
}

#[cfg(test)]
mod tests;
