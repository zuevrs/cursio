//! Recently used paths (`Insert recent path...`): the folders and files that the last commands of this Mac's panes were about, newest first, to be
//! typed into the pane that has the keyboard.
//!
//! The list is made of two things Cursio already keeps: the folders the panes are in now (what the shell said by `OSC 7`, `Terminal::cwd`) and
//! the record of the commands that were run (`typeahead::Log`, `terminal-runs.jsonl`: the line, and the folder it was run in). A command is about
//! its own folder and about every word of its line that names a path (`cd ~/work/app`, `vim src/main.rs`, `cargo test --manifest-path ../x/Cargo.toml`).
//! Only a path that is there is listed, once, at most `MOST` of them, and a path that holds a control character is left out: it could not be typed
//! (`files::mention` would change it, and a line break sends the line).
//!
//! The reading is bounded: the last `RUNS_LOOKED_AT` runs, `WORDS_LOOKED_AT` words of each, and the disk is asked once for a path whatever
//! number of runs name it, and for at most `DISK_ASKS` paths.

use crate::typeahead::Run;
use std::collections::HashSet;
use std::path::{Component, Path, PathBuf};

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
        for word in words_as(&run.line, !cfg!(windows)).iter().take(WORDS_LOOKED_AT) {
            if let Some(path) = path_of(word, folder, sources.home) {
                found.take(path);
            }
        }
        // The folder the command was run in is last for its line: a path that the line names is more particular.
        found.take(lexical(folder));
    }
    found.list
}

/// What is typed for a path of the list: its whole path, quoted for the shell (a name with a blank, a quote or a letter that is not ASCII is kept
/// whole by it), or, where an agent has the keyboard, mentioned as `@path`. `files::mention` is the one rule for both.
pub fn typed(path: &Path, for_agent: bool) -> String {
    crate::files::mention(path, Path::new(""), for_agent)
}

/// The folder that holds a path, as a row shows it under the name: the home folder is `~`, a folder below it is `~/work`, and the root is `/`.
pub fn shown_folder(path: &Path, home: Option<&Path>) -> String {
    let parent = path.parent().unwrap_or(path);
    match home.and_then(|home| parent.strip_prefix(home).ok()) {
        Some(rest) if rest.as_os_str().is_empty() => "~".to_string(),
        // Below the home folder the path is said with `/` whichever system it is on: `~/work\app` would be two kinds of separator in one line.
        Some(rest) => format!("~/{}", rest.components().map(|part| part.as_os_str().to_string_lossy()).collect::<Vec<_>>().join("/")),
        None => parent.display().to_string(),
    }
}

/// The words of a command line as a shell reads them, as far as a path needs: blanks part them, quotes hold a blank in one, and where `backslash_quotes` (a Unix shell: a Windows one
/// has none, its backslash is a letter of a path, `C:\Users\me`) a backslash holds the letter after it.
fn words_as(line: &str, backslash_quotes: bool) -> Vec<String> {
    let mut words = Vec::new();
    let mut word = String::new();
    let mut started = false;
    let (mut single, mut double, mut escaped) = (false, false, false);
    for ch in line.chars() {
        if escaped {
            word.push(ch);
            escaped = false;
        } else if single {
            if ch == '\'' { single = false } else { word.push(ch) }
        } else if double {
            match ch {
                '"' => double = false,
                '\\' if backslash_quotes => escaped = true,
                _ => word.push(ch),
            }
        } else if ch == '\\' && backslash_quotes {
            escaped = true;
            started = true;
        } else if ch == '\'' {
            single = true;
            started = true;
        } else if ch == '"' {
            double = true;
            started = true;
        } else if ch.is_whitespace() {
            if started {
                words.push(std::mem::take(&mut word));
                started = false;
            }
        } else {
            word.push(ch);
            started = true;
        }
    }
    if started {
        words.push(word);
    }
    words
}

/// The path that a word of a command line names, made whole: `~` is the home folder and a path that is not whole begins in `folder`, where the
/// command was run. None for a word that is no path (an option, a word with a variable or a pattern in it, a word that is only a name).
fn path_of(word: &str, folder: &Path, home: Option<&Path>) -> Option<PathBuf> {
    // `--manifest-path=../x/Cargo.toml` names a path after its `=`; an option alone names none.
    let word = match word.strip_prefix('-') {
        Some(_) => word.split_once('=')?.1,
        None => word,
    };
    if word.is_empty() || word.contains(['$', '*', '?', '[', '`', '{', '|', '<', '>', ';', '&', '(', ')']) || word.chars().any(char::is_control) {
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
#[cfg(test)]
mod text_folding_tests;
