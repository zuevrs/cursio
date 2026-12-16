//! Recently used paths (`Insert recent path...`): the folders and files that the last commands of this Mac's panes were about, newest first, to be
//! typed into the pane that has the keyboard.
//!
//! The list is made of two things Cursio already keeps: the folders the panes are in now (what the shell said by `OSC 7`, `Terminal::cwd`) and
//! the record of the commands that were run (`typeahead::Log`, `terminal-runs.jsonl`: the line, and the folder it was run in). A command is about
//! its own folder and about every word of its line that names a path (`cd ~/work/app`, `vim src/main.rs`, `cargo test --manifest-path ../x/Cargo.toml`).
//! Only a path that is there is listed, once, at most `MOST` of them, and a path that holds a control character is left out: it could not be typed
//! (`files::mention` would change it, and a line break sends the line). A share or a device of Windows is left out without asking the disk, which for one
//! is to go to the network (`os_fs::is_far`).
//!
//! The reading is bounded: the last `RUNS_LOOKED_AT` runs, `WORDS_LOOKED_AT` words of each, and the disk is asked once for a path whatever
//! number of runs name it, and for at most `DISK_ASKS` paths.

use crate::typeahead::Run;
use std::collections::HashSet;
use std::path::{Component, Path, PathBuf};

/// What a path typed in the list's field names: the folder's names to choose from.
pub mod browse;
/// The paths that were put into a pane through the list, which it shows first with a clock.
pub mod chosen;
/// What the disk says of the paths that the lists are made of, asked together and away from the window's thread (its file is here, and the program declares it at its root: `disk_seen`).
pub(crate) use crate::disk_seen as seen;

/// The most paths the list has.
pub const MOST: usize = 30;

/// How many of the last runs are looked through. A prompt is typed at a few hundred commands a day, and the list is of the last few.
const RUNS_LOOKED_AT: usize = 400;

/// How many words of one command line are looked at: a line of a thousand words is a paste of something else.
const WORDS_LOOKED_AT: usize = 24;

/// How many different paths the disk is asked about, however many the runs name: a history of paths that are gone (a drive that was unplugged) must not
/// make the window wait for thousands of answers before it shows the list.
const DISK_ASKS: usize = 600;

/// What the list is made of.
pub struct Sources<'a> {
    /// The folders that the panes are in now, the pane that has the keyboard first (`Terminal::cwd`).
    pub panes: &'a [PathBuf],
    /// The commands that were run, the oldest first, as `typeahead::Log::runs` keeps them.
    pub runs: &'a [Run],
    /// The home folder, which `~` is.
    pub home: Option<&'a Path>,
}

/// The list as it is made: what is there, and which paths have been asked about (a path is looked up on the disk once, however many runs name it).
struct Found<'a> {
    list: Vec<PathBuf>,
    asked: HashSet<PathBuf>,
    exists: &'a dyn Fn(&Path) -> bool,
}

impl Found<'_> {
    fn is_full(&self) -> bool {
        self.list.len() >= MOST
    }

    /// Lists a path if it is whole, can be typed, is not in the list already (by another spelling of it too, where the system reads two spellings as one place: `C:\Work` and `c:/work` on
    /// Windows), has not been asked about before, and is there. After `DISK_ASKS` different paths the disk is not asked again.
    fn take(&mut self, path: PathBuf) {
        if self.is_full()
            || !path.is_absolute()
            // A share or a device is not asked about, and so is not offered: to ask is to go to the network, with the name of the person and a hash of the password (`os_fs::is_far`).
            || crate::os_fs::is_far(&path)
            || self.asked.len() >= DISK_ASKS
            || self.list.iter().any(|known| crate::os_fs::same_place(known, &path))
            || !self.asked.insert(path.clone())
        {
            return;
        }
        if path.to_string_lossy().chars().any(char::is_control) || !(self.exists)(&path) {
            return;
        }
        self.list.push(path);
    }
}

/// The paths of the list, newest first: the folders of the panes, and then, run by run from the last, the paths that its line names and the folder
/// it was run in. `exists` says whether a path is there (the disk, or a test's own answer).
pub fn recent(sources: &Sources, exists: &dyn Fn(&Path) -> bool) -> Vec<PathBuf> {
    let mut found = Found { list: Vec::new(), asked: HashSet::new(), exists };
    for pane in sources.panes {
        found.take(lexical(pane));
    }
    for run in sources.runs.iter().rev().take(RUNS_LOOKED_AT) {
        if found.is_full() {
            break;
        }
        let folder = Path::new(&run.folder);
        for word in words_marked(&run.line, !cfg!(windows)).iter().take(WORDS_LOOKED_AT) {
            if let Some(path) = path_named(&word.text, word.marks, folder, sources.home) {
                found.take(path);
            }
        }
        // The folder the command was run in is last for its line: a path that the line names is more particular.
        found.take(lexical(folder));
    }
    found.list
}

/// Every path that `recent` could ask the disk about for `sources`, in the order it asks, when none of them is there. The window asks the disk about all of them together, away from its own thread (`seen::Seen`), and
/// then makes the list with `recent` from what the disk said: a path that `recent` asks about for the answers that were given is always one of these.
pub fn candidates(sources: &Sources) -> Vec<PathBuf> {
    let asked = std::cell::RefCell::new(Vec::new());
    recent(sources, &|path| {
        asked.borrow_mut().push(path.to_path_buf());
        false
    });
    asked.into_inner()
}

/// What is typed for a path of the list: its whole path, quoted for the shell (a name with a blank, a quote or a letter that is not ASCII is kept
/// whole by it), or, where an agent has the keyboard, mentioned as `@path`. `files::mention` is the one rule for both.
pub fn typed(path: &Path, for_agent: bool) -> String {
    crate::files::mention(path, Path::new(""), for_agent)
}

/// What is typed to make a shell that waits for a command go to a folder (`Go to recent folder...`): the line that was being typed is put away first (Control-U is the key that kills it in a
/// POSIX shell, into its kill ring, where Control-Y brings it back), then the words that the shell of a new pane has for going into a folder (`os_shell::Typed::enter`: `cd` for a POSIX shell, `cd /d`
/// for `cmd`, `Set-Location` for PowerShell) with the folder whole and quoted for that shell, and Return. A path that holds a control character gives none: a line break in it would send the line
/// early, and the list never has one (`take`).
pub fn cd_input(path: &Path) -> Option<String> {
    // Control-U, the key that kills the line that is being typed.
    const PUT_AWAY: char = '\u{15}';
    const RETURN: char = '\r';
    if path.to_string_lossy().chars().any(char::is_control) {
        return None;
    }
    let go = crate::os_shell::typed_form().enter(&typed(path, false));
    Some(format!("{PUT_AWAY}{go}{RETURN}"))
}

/// The folder that holds a path, as a row shows it under the name: the home folder is `~`, a folder below it is `~/work`, and the root is `/`.
pub fn shown_folder(path: &Path, home: Option<&Path>) -> String {
    let parent = path.parent().unwrap_or(path);
    // Whether a folder is the home folder or below it is told as the system tells two places apart (`os_fs::is_within`): on Windows `C:\users\ME\Work` is below `C:\Users\me`.
    match home.filter(|home| crate::os_fs::is_within(parent, home)) {
        // Below the home folder the path is said with `/` whichever system it is on: `~/work\app` would be two kinds of separator in one line.
        Some(home) => {
            let rest: Vec<_> = parent.components().skip(home.components().count()).map(|part| part.as_os_str().to_string_lossy()).collect();
            if rest.is_empty() { "~".to_string() } else { format!("~/{}", rest.join("/")) }
        }
        None => parent.display().to_string(),
    }
}

/// A word of a command line: what it says, and the marks of a shell that make it no one path. A quote, or a backslash that a Unix shell reads as one, makes what is in the word a name: a `(`, a `&` or a
/// `*` in it is a letter of the name, where bare it is syntax of the shell. What a quote leaves to the shell is a `$` or a backtick that stands bare or between `"`, where it is expanded; between `'`, or after
/// the backslash of a Unix shell, it is a letter of the name (`posts.$postId.tsx`).
struct Word {
    text: String,
    marks: &'static [char],
}

/// The marks of a shell in a bare word: a variable, a pattern, a pipe, a second command.
const BARE_MARKS: &[char] = &['$', '*', '?', '[', '`', '{', '|', '<', '>', ';', '&', '(', ')'];

/// The marks that a quote does not hold: what the shell expands between `"`.
const EXPANDED_MARKS: &[char] = &['$', '`'];

/// The marks that make a word no one path: those of a bare word; for a word that a quote held, the expansions that the shell still makes in it, if there are any.
fn marks_of(held: bool, expands: bool) -> &'static [char] {
    match (held, expands) {
        (false, _) => BARE_MARKS,
        (true, true) => EXPANDED_MARKS,
        (true, false) => &[],
    }
}

/// A typographic single quote, which PowerShell reads as `'`.
fn is_curly_quote(ch: char) -> bool {
    matches!(ch, '\u{2018}' | '\u{2019}' | '\u{201a}' | '\u{201b}')
}

/// The words of a command line as a shell reads them, as far as a path needs: blanks part them, quotes hold a blank in one, and where `backslash_quotes` (a Unix shell: a Windows one
/// has none, its backslash is a letter of a path, `C:\Users\me`) a backslash holds the letter after it. Where it is not, two apostrophes in single quotes are one apostrophe of the name, as
/// PowerShell completes `O'Brien` (`'C:\Users\O''Brien'`), and so are two of the same typographic single quote (U+2018, U+2019, U+201A, U+201B), which PowerShell reads as an apostrophe too and
/// completes a name that has one with the quote twice; a Unix shell reads two apostrophes as two quoted runs, which join, and a typographic quote as a letter.
fn words_marked(line: &str, backslash_quotes: bool) -> Vec<Word> {
    let mut words = Vec::new();
    let mut word = String::new();
    let (mut started, mut literal, mut expands) = (false, false, false);
    let (mut single, mut double, mut escaped) = (false, false, false);
    let mut chars = line.chars().peekable();
    while let Some(ch) = chars.next() {
        if escaped {
            word.push(ch);
            escaped = false;
        } else if single {
            if ch != '\'' {
                if !backslash_quotes && is_curly_quote(ch) && chars.peek() == Some(&ch) {
                    chars.next();
                }
                word.push(ch);
            } else if !backslash_quotes && chars.peek() == Some(&'\'') {
                chars.next();
                word.push('\'');
            } else {
                single = false;
            }
        } else if double {
            match ch {
                '"' => double = false,
                '\\' if backslash_quotes => escaped = true,
                _ => {
                    expands |= matches!(ch, '$' | '`');
                    word.push(ch);
                }
            }
        } else if ch == '\\' && backslash_quotes {
            escaped = true;
            started = true;
            literal = true;
        } else if ch == '\'' {
            single = true;
            started = true;
            literal = true;
        } else if ch == '"' {
            double = true;
            started = true;
            literal = true;
        } else if ch.is_whitespace() {
            if started {
                words.push(Word { text: std::mem::take(&mut word), marks: marks_of(literal, expands) });
                (started, literal, expands) = (false, false, false);
            }
        } else {
            expands |= matches!(ch, '$' | '`');
            word.push(ch);
            started = true;
        }
    }
    if started {
        words.push(Word { text: word, marks: marks_of(literal, expands) });
    }
    words
}

/// The words of a line as text, for the tests that read what a shell reads.
#[cfg(test)]
fn words_as(line: &str, backslash_quotes: bool) -> Vec<String> {
    words_marked(line, backslash_quotes).into_iter().map(|word| word.text).collect()
}

/// `path_named` for the tests of one word, as they say it: `literal` is whether a quote held the word, and nothing in it is then a mark of the shell.
#[cfg(test)]
fn path_of(word: &str, literal: bool, folder: &Path, home: Option<&Path>) -> Option<PathBuf> {
    path_named(word, marks_of(literal, false), folder, home)
}

/// The path that a word of a command line names, made whole: `~` is the home folder and a path that is not whole begins in `folder`, where the
/// command was run. `marks` are the characters that make the word no one path (`Word::marks`). None for a word that is no path (an option, a word with a variable in it, a bare word with a pattern or other
/// syntax of the shell in it, a word that is only a name).
fn path_named(word: &str, marks: &[char], folder: &Path, home: Option<&Path>) -> Option<PathBuf> {
    // `--manifest-path=../x/Cargo.toml` names a path after its `=`; an option alone names none.
    let word = match word.strip_prefix('-') {
        Some(_) => word.split_once('=')?.1,
        None => word,
    };
    // The `?` that begins `\\?\C:\...`, the form in which Windows spells a path of more than 259 letters, is the mark of that form and no pattern.
    let body = if cfg!(windows) { word.strip_prefix(r"\\?\").unwrap_or(word) } else { word };
    // A mark of the shell in the word (a variable, a pattern, a pipe, a second command) makes the word the shell's, and no one path.
    if word.is_empty() || body.contains(marks) || word.chars().any(char::is_control) {
        return None;
    }
    // A path of Windows is cut by `\` as well: `~\todo.md`, `src\app`.
    let named = word.contains('/') || (cfg!(windows) && word.contains('\\')) || word.starts_with('~') || word == "." || word == ".." || has_extension(word);
    if !named {
        return None;
    }
    let whole = if word == "~" {
        home?.to_path_buf()
    } else if let Some(rest) = word.strip_prefix("~/").or_else(|| word.strip_prefix("~\\").filter(|_| cfg!(windows))) {
        home?.join(rest)
    } else if word.starts_with('~') {
        // `~name` is another person's home folder, which Cursio does not look up.
        return None;
    } else if Path::new(word).is_absolute() {
        PathBuf::from(word)
    } else if folder.is_absolute() {
        folder.join(word)
    } else {
        return None;
    };
    Some(lexical(&whole))
}

/// Whether a word ends in a dot and one to six letters or digits after a stem: `Cargo.toml`, `notes.md`; not `.zshrc` (its stem is empty: a
/// hidden file is named with a path or `~`), not `1.` and not `a.verylongending`.
fn has_extension(word: &str) -> bool {
    match word.rsplit_once('.') {
        Some((stem, ending)) => !stem.is_empty() && (1..=6).contains(&ending.len()) && ending.chars().all(|ch| ch.is_ascii_alphanumeric()),
        None => false,
    }
}

/// A path with its `.` and `..` worked out as the words say, never by asking the disk: a link is not followed, so that the path is the one that the
/// person typed and not the one the system finds at the end of it.
fn lexical(path: &Path) -> PathBuf {
    let mut whole = PathBuf::new();
    for part in path.components() {
        match part {
            Component::CurDir => {}
            Component::ParentDir => {
                // `..` at the root stays at the root; before a name it takes the name away.
                if !matches!(whole.components().next_back(), None | Some(Component::RootDir | Component::Prefix(_))) {
                    whole.pop();
                }
            }
            other => whole.push(other.as_os_str()),
        }
    }
    whole
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod windows_tests;
#[cfg(all(test, windows))]
mod far_paths_tests;
#[cfg(all(test, windows))]
mod long_path_tests;
#[cfg(test)]
mod quoted_names_tests;
#[cfg(test)]
mod text_folding_tests;
#[cfg(test)]
mod go_to_directory_tests;
#[cfg(test)]
mod cd_spelling_tests;
#[cfg(test)]
mod fixture_logs_tests;
#[cfg(test)]
mod drive_relative_tests;
#[cfg(test)]
mod spaced_names_tests;
#[cfg(test)]
mod pane_recency_tests;
#[cfg(test)]
mod gone_and_control_tests;
#[cfg(test)]
mod spelling_duplicates_tests;
#[cfg(test)]
mod round_trip_tests;
#[cfg(test)]
mod quote_marks_tests;
#[cfg(test)]
mod browse_tests;
#[cfg(test)]
mod browse_form_tests;
#[cfg(test)]
mod chosen_tests;
#[cfg(test)]
mod seen_tests;
#[cfg(test)]
mod seen_windows_tests;
