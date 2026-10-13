//! What Tab offers at a prompt: the words the shell would complete the line
//! with, with what each is for, to be chosen from a list.
//!
//! Nothing is put in the shell for this. The line that is typed is read off the
//! screen (see `suggest`), and zsh is asked what it would offer for it, in a
//! shell of its own: `capture.zsh` runs the completion system there and says
//! what comes out of it, which is the same that Tab gives in the pane (the
//! subcommands of `git`, the flags of `cargo build`, the folders for `cd`) with
//! the words the completions have for each. So it knows as much as zsh does,
//! and has nothing of its own to keep up with the commands.
//!
//! The shell that is asked has no startup files, so it knows none of the
//! aliases that the user's own zsh has (`gco` for `git checkout`). They are
//! asked of the user's zsh once, when Cursio starts, and kept in a file that the
//! other shell reads before it completes: `gco <Tab>` then offers branches.
//!
//! fish is asked the same way (`capture.fish`: `complete -C`, in a shell without
//! startup files, with what has to be quoted quoted as fish would quote it).
//! bash, or a pane that is not at a shell, keeps its own Tab.

use crate::history::Kind;
use std::collections::HashMap;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::process::{Command, Stdio};
use std::sync::OnceLock;
use std::time::{Duration, Instant};

/// The script that asks zsh. It is given the folder, the file zsh keeps what
/// it knows of the completions in, and the line.
const CAPTURE: &str = include_str!("capture.zsh");

/// The script that asks fish. It is given the folder, the line, and whether
/// the word that is typed begins with a tilde.
const CAPTURE_FISH: &str = include_str!("capture.fish");

/// How many words are kept of what zsh offers: a list longer than this is not
/// one to choose from by looking.
const LIMIT: usize = 400;

/// How long zsh has to answer. Some completions ask a program (a branch of a
/// repository, a container) which can be slow, and then Tab is the shell's.
/// A test is on a machine that is busy with other builds, and a cold zsh (a `zcompdump` that is not made yet: `compinit`
/// reads every completion file) is a slow one there, so a test is given 30 s, which is what its helpers wait for.
#[cfg(not(test))]
const PATIENCE: Duration = Duration::from_millis(3500);
#[cfg(test)]
const PATIENCE: Duration = Duration::from_secs(30);

/// The most that `CURSIO_COMPLETE_PATIENCE_MS` can ask for.
const MOST_PATIENCE_MS: u64 = 600_000;

/// What `PATIENCE` is for this run of the program: `CURSIO_COMPLETE_PATIENCE_MS` says it in milliseconds, and is read
/// once. It is for the scripts that drive the interface and for tests, not for a person (it is not in the settings): a
/// zsh that is ended after 3.5 s never gets to save what it learned, so on a busy computer asking again starts as cold
/// as the time before, and only more time ends that.
fn patience() -> Duration {
    static ASKED: OnceLock<Duration> = OnceLock::new();
    *ASKED.get_or_init(|| patience_from(std::env::var("CURSIO_COMPLETE_PATIENCE_MS").ok().as_deref()))
}

/// `patience`, from what the variable said (`None`: it is not set). What is not a whole number of milliseconds, or is
/// none, is not taken, and what is too long is cut to `MOST_PATIENCE_MS`.
fn patience_from(said: Option<&str>) -> Duration {
    match said.and_then(|text| text.trim().parse::<u64>().ok()).filter(|&ms| ms > 0) {
        Some(ms) => Duration::from_millis(ms.min(MOST_PATIENCE_MS)),
        None => PATIENCE,
    }
}

/// How many rows of the list show at once.
pub const ROWS: usize = 8;

/// One word that the line could be completed with.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Candidate {
    /// The word as it stands when it is taken: it takes the place of the word that
    /// is typed, from where that begins (so for a path it has the folders of it).
    pub word: String,
    /// What it is for, in the words of the completion (`switch branches`).
    pub note: String,
    /// It is a folder.
    pub dir: bool,
    /// The group the completion put it in (`main porcelain commands`): what
    /// is alike goes together. Empty for the common one.
    pub group: String,
    /// The completion has an order for the group that is not to be sorted.
    ordered: bool,
}

impl Candidate {
    #[cfg(test)]
    pub fn new(word: &str, note: &str) -> Candidate {
        Candidate { word: word.to_string(), note: note.to_string(), dir: word.ends_with('/'), group: String::new(), ordered: false }
    }

    /// What is shown for it: for a path the last step of it, since the steps before it
    /// are what was typed.
    pub fn label(&self) -> &str {
        let body = self.word.strip_suffix('/').unwrap_or(&self.word);
        match body.rfind('/') {
            Some(at) => &self.word[at + 1..],
            None => &self.word,
        }
    }
}

/// What the script said, as candidates.
pub fn parse(output: &str) -> Vec<Candidate> {
    output
        .lines()
        .filter_map(|line| {
            let mut fields = line.split('\t');
            let word = fields.next()?.trim_end();
            if word.is_empty() {
                return None;
            }
            let note = fields.next().unwrap_or("").trim().to_string();
            let dir = fields.next().unwrap_or("").contains('d');
            let group = match fields.next().unwrap_or("") {
                // What a completion that names no group is put in.
                "-default-" => "",
                named => named,
            };
            let ordered = fields.next().unwrap_or("") == "u";
            Some(Candidate {
                word: word.to_string(),
                note,
                dir: dir || word.ends_with('/'),
                group: group.replace('_', " "),
                ordered,
            })
        })
        .collect()
}

/// The words to choose from: one of each (the one with a note says more),
/// the groups in the order they came and each in the order of the alphabet,
/// unless the completion has an order of its own for it.
pub fn arrange(found: Vec<Candidate>) -> Vec<Candidate> {
    let mut kept: Vec<Candidate> = Vec::new();
    for candidate in found {
        match kept.iter_mut().find(|known| known.word == candidate.word) {
            Some(known) => {
                if known.note.is_empty() {
                    known.note = candidate.note;
                }
                known.dir |= candidate.dir;
            }
            None => kept.push(candidate),
        }
    }
    let mut groups: Vec<String> = Vec::new();
    for candidate in &kept {
        if !groups.contains(&candidate.group) {
            groups.push(candidate.group.clone());
        }
    }
    let rank = |candidate: &Candidate| groups.iter().position(|group| *group == candidate.group).unwrap_or(0);
    kept.sort_by(|a, b| {
        rank(a).cmp(&rank(b)).then_with(|| {
            if a.ordered {
                std::cmp::Ordering::Equal
            } else {
                a.word.to_lowercase().cmp(&b.word.to_lowercase())
            }
        })
    });
    kept.truncate(LIMIT);
    kept
}

/// Where the word that is being typed begins in a line: after the last space
/// that is not escaped nor inside quotes.
pub fn word_start(line: &str) -> usize {
    let mut start = 0;
    let mut escaped = false;
    let mut quote: Option<char> = None;
    for (at, ch) in line.char_indices() {
        if escaped {
            escaped = false;
            continue;
        }
        match (ch, quote) {
            ('\\', None | Some('"')) => escaped = true,
            ('\'' | '"', None) => quote = Some(ch),
            (open, Some(shut)) if open == shut => quote = None,
            (space, None) if space.is_whitespace() => start = at + space.len_utf8(),
            _ => {}
        }
    }
    start
}

/// What is typed to the shell to take `candidate` in place of the word that is
/// typed: the rest of it, when the word is the beginning of it, else the word
/// is erased and it is typed whole. A word that is not to be followed by more
/// of itself (a folder, a flag that takes a value) is not followed by a space.
pub fn insertion(typed: &str, candidate: &Candidate) -> String {
    let mut text = String::new();
    match candidate.word.strip_prefix(typed) {
        Some(rest) => text.push_str(rest),
        None => {
            text.extend(std::iter::repeat_n('\u{7f}', typed.chars().count()));
            text.push_str(&candidate.word);
        }
    }
    if !candidate.word.ends_with(['/', '=', '@', ':', ',']) {
        text.push(' ');
    }
    text
}

/// A list to choose from, narrowed by what is typed after it was made.
#[derive(Clone, Debug)]
pub struct Choices {
    all: Vec<Candidate>,
    /// The word as it is typed now.
    word: String,
    /// How long the word was when the list was made: with less typed than
    /// that the list is not for the line.
    from: usize,
    picked: usize,
    first: usize,
}

impl Choices {
    pub fn new(all: Vec<Candidate>, word: &str) -> Choices {
        Choices { all, word: word.to_string(), from: word.chars().count(), picked: 0, first: 0 }
    }

    pub fn word(&self) -> &str {
        &self.word
    }

    /// The words that are left of the list, which begin as the word that is
    /// typed does.
    pub fn shown(&self) -> Vec<&Candidate> {
        self.all.iter().filter(|candidate| candidate.word.starts_with(&self.word)).collect()
    }

    pub fn is_empty(&self) -> bool {
        self.shown().is_empty()
    }

    pub fn len(&self) -> usize {
        self.shown().len()
    }

    /// Which of the words that are shown is chosen.
    pub fn picked(&self) -> usize {
        self.picked
    }

    /// Which of them is the first that is in view.
    pub fn first(&self) -> usize {
        self.first
    }

    /// Chooses the one that is `by` before or after the one that is chosen,
    /// and goes round at the ends.
    pub fn step(&mut self, by: isize) {
        let count = self.len() as isize;
        if count == 0 {
            return;
        }
        let at = self.picked as isize + by;
        // One step goes round; a page stops at the ends.
        let at = if by.abs() == 1 { at.rem_euclid(count) } else { at.clamp(0, count - 1) };
        self.pick(at as usize);
    }

    pub fn pick(&mut self, index: usize) {
        let count = self.len();
        if count == 0 {
            return;
        }
        self.picked = index.min(count - 1);
        if self.picked < self.first {
            self.first = self.picked;
        } else if self.picked >= self.first + ROWS {
            self.first = self.picked + 1 - ROWS;
        }
    }

    /// Text is typed after the word. Whether there is anything left to choose
    /// from: a space ends the word, and what no word begins with is not on
    /// the list.
    pub fn type_text(&mut self, text: &str) -> bool {
        if text.chars().any(|ch| ch.is_whitespace() || ch.is_control()) {
            return false;
        }
        self.word.push_str(text);
        self.picked = 0;
        self.first = 0;
        !self.is_empty()
    }

    /// A letter of the word is erased. Whether the list is still for the line:
    /// it was made for a word of some length, and is not for a shorter.
    pub fn erase(&mut self) -> bool {
        if self.word.pop().is_none() || self.word.chars().count() < self.from {
            return false;
        }
        self.picked = 0;
        self.first = 0;
        true
    }

    /// What to type to take the one that is chosen.
    pub fn take(&self) -> Option<String> {
        self.take_at(self.picked)
    }

    pub fn take_at(&self, index: usize) -> Option<String> {
        self.shown().get(index).map(|candidate| insertion(&self.word, candidate))
    }
}

// ---- asking zsh ----------------------------------------------------------

/// The zsh to ask: the user's, when it is that, else the system's.
fn zsh() -> Option<PathBuf> {
    let theirs = std::env::var_os("SHELL").map(PathBuf::from).filter(|shell| shell.file_name().is_some_and(|name| name == "zsh"));
    theirs
        .into_iter()
        .chain(["/bin/zsh", "/usr/bin/zsh", "/usr/local/bin/zsh", "/opt/homebrew/bin/zsh"].map(PathBuf::from))
        .find(|path| path.is_file())
}

/// Whether there is a zsh to ask.
pub fn available() -> bool {
    zsh().is_some()
}

/// The fish to ask: the user's, when it is that, else one that is on the path
/// (a window that was started from the Dock has a short one, `path` adds to it).
fn fish() -> Option<PathBuf> {
    let theirs = std::env::var_os("SHELL").map(PathBuf::from).filter(|shell| shell.file_name().is_some_and(|name| name == "fish"));
    theirs
        .into_iter()
        .chain(path().split(':').map(|dir| Path::new(dir).join("fish")))
        .find(|path| path.is_file())
}

/// Whether there is a shell of this kind to ask what it would offer: zsh and
/// fish are asked, and bash is not.
pub fn available_for(kind: Kind) -> bool {
    match kind {
        Kind::Zsh => zsh().is_some(),
        Kind::Fish => fish().is_some(),
        Kind::Bash => false,
    }
}

/// Where the programs are that the completions run (`git` for the branches, `brew`):
/// a window that was started from the Dock has a short path, and the shell
/// the pane runs adds what the user keeps theirs in.
fn path() -> String {
    let home = std::env::var("HOME").unwrap_or_default();
    let mut dirs: Vec<String> = std::env::var("PATH").unwrap_or_default().split(':').filter(|dir| !dir.is_empty()).map(String::from).collect();
    for extra in [
        "/opt/homebrew/bin".to_string(),
        "/opt/homebrew/sbin".to_string(),
        "/usr/local/bin".to_string(),
        format!("{home}/.cargo/bin"),
        format!("{home}/.local/bin"),
        format!("{home}/.bun/bin"),
        format!("{home}/go/bin"),
        "/usr/bin".to_string(),
        "/bin".to_string(),
    ] {
        if !dirs.contains(&extra) {
            dirs.push(extra);
        }
    }
    dirs.join(":")
}

/// What the shell of this kind would complete `line` with, typed at a prompt in `dir`.
pub fn candidates_in(kind: Kind, dir: &Path, line: &str) -> Result<Vec<Candidate>, String> {
    match kind {
        Kind::Zsh => candidates(dir, line),
        Kind::Fish => ask_fish(&fish().ok_or("fish is not here")?, dir, line, None),
        Kind::Bash => Err("bash is not asked".to_string()),
    }
}

/// What zsh would complete `line` with, typed at a prompt in `dir`.
pub fn candidates(dir: &Path, line: &str) -> Result<Vec<Candidate>, String> {
    let data = crate::config::data_dir();
    let _ = std::fs::create_dir_all(&data);
    ask(dir, line, &data.join("zcompdump"), Some(&aliases_path()), None)
}

/// The same, with the file zsh keeps what it knows of the completions in, the
/// file the aliases of the user are kept in (if there is one), and a home for
/// the shell (`None`: the user's).
fn ask(dir: &Path, line: &str, cache: &Path, aliases: Option<&Path>, home: Option<&Path>) -> Result<Vec<Candidate>, String> {
    if line.chars().any(char::is_control) {
        return Ok(Vec::new());
    }
    let shell = zsh().ok_or("zsh is not here")?;
    let mut command = Command::new(shell);
    command
        .args(["-f", "-c", CAPTURE, "cursio"])
        .arg(dir)
        .arg(cache)
        .arg(line)
        .arg(aliases.filter(|path| path.is_file()).unwrap_or(Path::new("")))
        .env("PATH", path())
        .env("TERM", "dumb")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    if let Some(home) = home {
        command.env("HOME", home);
    }
    if std::env::var_os("LC_ALL").is_none() && std::env::var_os("LANG").is_none() {
        command.env("LC_CTYPE", if cfg!(target_os = "macos") { "UTF-8" } else { "C.UTF-8" });
    }
    let bytes = output_of(command)?;
    let mut found = arrange(parse(&String::from_utf8_lossy(&bytes)));
    let own_home = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default();
    mark_folders(dir, home.unwrap_or(&own_home), line, &mut found);
    if let Some(path) = aliases {
        say_what_aliases_are(&read_aliases(path), line, &mut found);
    }
    Ok(found)
}

/// What the command says, when it has said it or the time to answer is up.
fn output_of(mut command: Command) -> Result<Vec<u8>, String> {
    let mut child = command.spawn().map_err(|problem| problem.to_string())?;
    let mut out = child.stdout.take().ok_or("no output")?;
    let reader = std::thread::spawn(move || {
        let mut bytes = Vec::new();
        let _ = out.read_to_end(&mut bytes);
        bytes
    });
    let deadline = Instant::now() + patience();
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(4)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                break;
            }
        }
    }
    Ok(reader.join().unwrap_or_default())
}

/// What fish would complete `line` with, in `dir`, by the fish at `shell` and a
/// home for it (`None`: the user's). A word that is in quotes is for the
/// shell itself: what fish offers for it is not quoted as it is typed.
fn ask_fish(shell: &Path, dir: &Path, line: &str, home: Option<&Path>) -> Result<Vec<Candidate>, String> {
    if line.chars().any(char::is_control) {
        return Ok(Vec::new());
    }
    let word = &line[word_start(line)..];
    if word.starts_with(['\'', '"']) {
        return Ok(Vec::new());
    }
    let mut command = Command::new(shell);
    command
        .args(["--no-config", "-c", CAPTURE_FISH])
        .arg(dir)
        .arg(line)
        .arg(if word.starts_with('~') { "1" } else { "0" })
        .env("PATH", path())
        .env("TERM", "dumb")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    if let Some(home) = home {
        command.env("HOME", home);
    }
    if std::env::var_os("LC_ALL").is_none() && std::env::var_os("LANG").is_none() {
        command.env("LC_CTYPE", if cfg!(target_os = "macos") { "UTF-8" } else { "C.UTF-8" });
    }
    let bytes = output_of(command)?;
    let mut found = arrange(parse(&String::from_utf8_lossy(&bytes)));
    // fish also offers what the word only resembles (`prj` for `proj/`): the
    // list narrows by what is typed, and these are not for it.
    found.retain(|candidate| candidate.word.starts_with(word));
    Ok(found)
}

// ---- the aliases ------------------------------------------------------------

/// Where the aliases of the user's zsh are kept for the shell that completes.
pub fn aliases_path() -> PathBuf {
    crate::config::data_dir().join("aliases.zsh")
}

/// What marks the end of whatever the startup files of the user's shell print.
const ALIASES_MARK: &str = "CURSIO-ALIASES";

/// The aliases in what the user's zsh said: its name, a NUL, the mark, a NUL,
/// then each alias as its name, a NUL, its words, a NUL. Whether the mark was
/// there is whether the shell got as far as saying them. What would not be
/// safe to have in a file of commands, or is of no use, is left out.
fn parse_aliases(said: &[u8]) -> Option<Vec<(String, String)>> {
    let parts: Vec<&[u8]> = said.split(|byte| *byte == 0).collect();
    let at = parts.iter().position(|part| *part == ALIASES_MARK.as_bytes())?;
    let mut list: Vec<(String, String)> = parts[at + 1..]
        .chunks_exact(2)
        .filter_map(|pair| {
            let name = std::str::from_utf8(pair[0]).ok()?;
            let words = std::str::from_utf8(pair[1]).ok()?;
            let plain = |text: &str| !text.chars().any(char::is_control);
            let fine = !name.is_empty()
                && name.len() <= 64
                && !name.starts_with('-')
                && !name.chars().any(|ch| ch.is_whitespace() || matches!(ch, '\'' | '\\'))
                && plain(name)
                && !words.trim().is_empty()
                && words.len() <= 1000
                && plain(words);
            fine.then(|| (name.to_string(), words.to_string()))
        })
        .collect();
    list.sort();
    list.dedup_by(|a, b| a.0 == b.0);
    list.truncate(3000);
    Some(list)
}

/// The aliases as lines for zsh to read: each says itself, with its words in
/// quotes that nothing in them can get out of.
fn aliases_text(list: &[(String, String)]) -> String {
    let mut text = String::from("# The aliases of your zsh, as it had them when Cursio started.\n");
    for (name, words) in list {
        text.push_str(&format!("alias -- '{name}'='{}'\n", words.replace('\'', "'\\''")));
    }
    text
}

/// The aliases that are kept, name to words.
fn read_aliases(path: &Path) -> HashMap<String, String> {
    let Ok(text) = std::fs::read_to_string(path) else {
        return HashMap::new();
    };
    text.lines()
        .filter_map(|line| {
            let rest = line.strip_prefix("alias -- '")?;
            let (name, words) = rest.split_once("'='")?;
            Some((name.to_string(), words.strip_suffix('\'')?.replace("'\\''", "'")))
        })
        .collect()
}

/// A name at the start of the line that is an alias says what for, where the
/// completion said nothing: `gco`, `git checkout`.
fn say_what_aliases_are(aliases: &HashMap<String, String>, line: &str, found: &mut [Candidate]) {
    if aliases.is_empty() || word_start(line) != 0 {
        return;
    }
    for candidate in found.iter_mut().filter(|candidate| candidate.note.is_empty()) {
        if let Some(words) = aliases.get(&candidate.word) {
            candidate.note = words.clone();
        }
    }
}

/// The aliases of the user's own zsh, as it has them once its startup files
/// have run. Those can take their time, or do what they like with a terminal
/// that is not there, so the shell has no input and is not waited for long.
fn ask_for_aliases(shell: &Path, home: Option<&Path>) -> Option<Vec<(String, String)>> {
    let mut command = Command::new(shell);
    command
        .args(["-i", "-c", &format!(r#"print -rN -- '' {ALIASES_MARK} "${{(@kv)aliases}}""#)])
        .env("PATH", path())
        .env("TERM", "dumb")
        // So that the startup files can tell, if they have to: it is not a shell to work in.
        .env("CURSIO_COMPLETING", "1")
        .env("ZSH_TMUX_AUTOSTART", "false")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    if let Some(home) = home {
        command.env("HOME", home).env_remove("ZDOTDIR");
    }
    let mut child = command.spawn().ok()?;
    let mut out = child.stdout.take()?;
    let reader = std::thread::spawn(move || {
        let mut bytes = Vec::new();
        let _ = out.read_to_end(&mut bytes);
        bytes
    });
    let deadline = Instant::now() + Duration::from_secs(8);
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(10)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                break;
            }
        }
    }
    parse_aliases(&reader.join().unwrap_or_default())
}

/// Asks the user's zsh for its aliases and keeps them in `path`. A shell that
/// did not get as far as saying them leaves what was kept as it was.
fn keep_aliases(path: &Path, home: Option<&Path>) -> bool {
    let Some(shell) = zsh() else {
        return false;
    };
    let Some(list) = ask_for_aliases(&shell, home) else {
        return false;
    };
    let text = aliases_text(&list);
    if std::fs::read_to_string(path).is_ok_and(|kept| kept == text) {
        return true;
    }
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    // Written beside it and moved into place, so that a shell that is reading
    // it never reads half of it.
    let beside = path.with_extension(format!("tmp{}", std::process::id()));
    std::fs::write(&beside, text).is_ok() && std::fs::rename(&beside, path).is_ok()
}

/// Has the aliases of the user's zsh read, once, out of the way of everything
/// else. What Tab offers is better for them from the next time it is asked.
pub fn refresh_aliases() {
    static STARTED: AtomicBool = AtomicBool::new(false);
    if STARTED.swap(true, Ordering::SeqCst) || !available() {
        return;
    }
    let _ = std::thread::Builder::new().name("cursio-aliases".into()).spawn(|| {
        keep_aliases(&aliases_path(), None);
    });
}

/// A path zsh offers without saying it is a folder (`cd ../` does that) is one
/// when it is: it is shown as one and does not get a space after it. Only where
/// the word typed is a path, since `git checkout` offers names that are not.
fn mark_folders(dir: &Path, home: &Path, line: &str, found: &mut [Candidate]) {
    if !line[word_start(line)..].starts_with(['/', '~', '.']) {
        return;
    }
    for candidate in found.iter_mut().filter(|candidate| !candidate.dir) {
        let plain = unescaped(&candidate.word);
        let path = match plain.strip_prefix("~/") {
            Some(rest) => home.join(rest),
            None => dir.join(&plain),
        };
        if path.is_dir() {
            candidate.dir = true;
            candidate.word.push('/');
        }
    }
}

/// A word as it is on disk: the backslashes that quote it for the line taken out.
fn unescaped(word: &str) -> String {
    let mut plain = String::with_capacity(word.len());
    let mut chars = word.chars();
    while let Some(ch) = chars.next() {
        match ch {
            '\\' => plain.extend(chars.next()),
            other => plain.push(other),
        }
    }
    plain
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(list: &[Candidate]) -> Vec<&str> {
        list.iter().map(|candidate| candidate.word.as_str()).collect()
    }

    /// Says, as `SKIPPED`, that the test that runs ended early because of the place it runs in.
    fn skipped(why: &str) {
        let test = std::thread::current();
        println!("SKIPPED: {}: {why}", test.name().unwrap_or("a test"));
    }

    /// Whether the system refuses this program a pseudo terminal ("Operation not permitted", as
    /// the sandbox of an agent says it). The zsh that completes runs in one, and where it cannot
    /// have one it says nothing: this asks the system what zsh asked, once nothing has come back.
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
        std::io::Error::last_os_error().kind() == std::io::ErrorKind::PermissionDenied
    }

    /// The tests that start a shell on a pty are one at a time. Side by side, on every core, each of them asks again
    /// whenever a busy machine made it too slow, and many programs started while terminals are being set is what macOS
    /// 26.5.1 went down on, five times (AGENTS.md).
    fn one_at_a_time() -> std::sync::MutexGuard<'static, ()> {
        static LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
        LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// The longest a test waits for zsh. One asking of it gives up after `PATIENCE` and then says
    /// nothing, and a machine that is busy with other builds can be slower than that. What zsh was
    /// not given the time for is asked again until this is up; a quiet machine never waits.
    const CEILING: Duration = Duration::from_secs(30);

    /// `ask`, for a line that zsh has something to offer for: asked again while the answer is
    /// nothing, until `CEILING` is up, or the system is seen to refuse zsh its pseudo terminal
    /// (asking again would then only be waiting).
    fn ask_patiently(work: &Path, line: &str, cache: &Path, aliases: Option<&Path>, home: &Path) -> Vec<Candidate> {
        let deadline = Instant::now() + CEILING;
        loop {
            let found = ask(work, line, cache, aliases, Some(home)).unwrap();
            if !found.is_empty() || Instant::now() >= deadline || pty_refused() {
                return found;
            }
        }
    }

    /// Calls `attempt` until it says yes, or until `CEILING` is up.
    fn patiently(attempt: impl Fn() -> bool) -> bool {
        let deadline = Instant::now() + CEILING;
        while !attempt() {
            if Instant::now() >= deadline {
                return false;
            }
        }
        true
    }

    #[test]
    fn what_the_script_says_is_read_a_candidate_to_a_line() {
        let found = parse(
            "checkout\t switch branches\t\tmain_porcelain_commands\t\n\
             docs/\t\td\t-default-\t\n\
             \t\t\t\t\n\
             --all\tstage all\t\t-default-\tu\n",
        );
        assert_eq!(found.len(), 3, "a line with no word is left out");
        assert_eq!(found[0].word, "checkout");
        assert_eq!(found[0].note, "switch branches", "the space the completion puts before it is trimmed");
        assert_eq!(found[0].group, "main porcelain commands");
        assert!(found[1].dir && found[1].group.is_empty(), "-default- is no group");
        assert!(found[2].ordered && !found[2].dir);
    }

    #[test]
    fn a_word_is_listed_once_groups_keep_their_order_and_the_rest_is_alphabetical() {
        let mut main = Candidate::new("push", "update remote");
        main.group = "main".into();
        let mut other = Candidate::new("add", "stage");
        other.group = "other".into();
        let mut earlier = Candidate::new("commit", "");
        earlier.group = "main".into();
        let mut again = Candidate::new("commit", "record changes");
        again.group = "other".into();
        let list = arrange(vec![main, other, earlier, again]);
        assert_eq!(words(&list), ["commit", "push", "add"]);
        assert_eq!(list[0].note, "record changes", "the one with a note says more");
    }

    #[test]
    fn a_group_with_an_order_of_its_own_is_left_in_it() {
        let mut one = Candidate::new("zeta", "");
        one.ordered = true;
        let mut two = Candidate::new("alpha", "");
        two.ordered = true;
        assert_eq!(words(&arrange(vec![one, two])), ["zeta", "alpha"]);
    }

    #[test]
    fn the_time_zsh_has_is_the_usual_one_unless_the_variable_says_a_whole_number_of_milliseconds() {
        assert_eq!(patience_from(None), PATIENCE);
        assert_eq!(patience_from(Some("12000")), Duration::from_secs(12));
        assert_eq!(patience_from(Some(" 250 ")), Duration::from_millis(250));
        for refused in ["", "0", "-5", "soon", "1.5", "30s", "18446744073709551616"] {
            assert_eq!(patience_from(Some(refused)), PATIENCE, "{refused:?} is not a time");
        }
        let cut = Duration::from_millis(MOST_PATIENCE_MS);
        assert_eq!(patience_from(Some("99999999999999999")), cut, "what is too long is cut, so that no time overflows");
        assert_eq!(patience_from(Some("600000")), cut);
        assert!(!patience().is_zero(), "the variable is read once and is never nothing");
    }

    #[test]
    fn no_more_than_the_limit_is_kept() {
        let many: Vec<Candidate> = (0..LIMIT + 50).map(|n| Candidate::new(&format!("w{n:04}"), "")).collect();
        assert_eq!(arrange(many).len(), LIMIT);
    }

    #[test]
    fn a_word_begins_after_the_last_space_that_is_not_escaped_or_quoted() {
        let begins = |line: &str| line[word_start(line)..].to_string();
        assert_eq!(begins("git ch"), "ch");
        assert_eq!(begins("ls "), "");
        assert_eq!(begins("cd my\\ dir/su"), "my\\ dir/su");
        assert_eq!(begins("echo 'a b"), "'a b");
        assert_eq!(begins("git commit -m \"hello wor"), "\"hello wor");
        assert_eq!(begins("echo 'a b' c"), "c");
        assert_eq!(begins("cargo"), "cargo");
        assert_eq!(begins("a\tb"), "b");
    }

    #[test]
    fn taking_a_word_types_the_rest_of_it_or_puts_it_in_place_of_what_is_typed() {
        let checkout = Candidate::new("checkout", "");
        assert_eq!(insertion("ch", &checkout), "eckout ");
        assert_eq!(insertion("checkout", &checkout), " ", "a word that is typed whole only gets its space");
        // A folder is followed by more of the path.
        assert_eq!(insertion("sr", &Candidate::new("src/", "")), "c/");
        // A flag that takes a value is not followed by a space.
        assert_eq!(insertion("--au", &Candidate::new("--author=", "")), "thor=");
        // What does not begin as the word is typed does: it takes its place.
        assert_eq!(insertion("Doc", &Candidate::new("~/Documents/", "")), "\u{7f}\u{7f}\u{7f}~/Documents/");
    }

    #[test]
    fn what_is_shown_of_a_path_is_its_last_step() {
        assert_eq!(Candidate::new("src/main.rs", "").label(), "main.rs");
        assert_eq!(Candidate::new("~/proj/src/", "").label(), "src/");
        assert_eq!(Candidate::new("checkout", "").label(), "checkout");
        assert_eq!(Candidate::new("docs/", "").label(), "docs/");
    }

    fn list() -> Choices {
        Choices::new(
            vec![
                Candidate::new("checkout", "switch"),
                Candidate::new("cherry", "find"),
                Candidate::new("cherry-pick", "apply"),
                Candidate::new("clone", "copy"),
            ],
            "c",
        )
    }

    #[test]
    fn what_is_typed_narrows_the_list_and_a_space_or_nothing_left_ends_it() {
        let mut choices = list();
        assert_eq!(choices.len(), 4);
        assert!(choices.type_text("h"));
        assert_eq!(choices.word(), "ch");
        assert_eq!(choices.len(), 3);
        assert!(choices.type_text("e"));
        assert_eq!(choices.len(), 3);
        assert!(!choices.type_text("z"), "nothing begins so");
        let mut spaced = list();
        assert!(!spaced.type_text(" "), "a space ends the word");
    }

    #[test]
    fn erasing_widens_the_list_back_to_the_word_it_was_made_for_and_no_further() {
        let mut choices = list();
        assert!(choices.type_text("h"));
        assert!(choices.erase());
        assert_eq!(choices.len(), 4);
        assert!(!choices.erase(), "the list was made for the word as it was: with less it is not for the line");
    }

    #[test]
    fn a_step_goes_round_a_page_stops_and_the_view_follows_the_choice() {
        let many: Vec<Candidate> = (0..20).map(|n| Candidate::new(&format!("w{n:02}"), "")).collect();
        let mut choices = Choices::new(many, "w");
        choices.step(-1);
        assert_eq!(choices.picked(), 19, "from the first, back goes to the last");
        assert_eq!(choices.first(), 20 - ROWS);
        choices.step(1);
        assert_eq!((choices.picked(), choices.first()), (0, 0), "and forward from the last goes to the first");
        choices.step(ROWS as isize);
        assert_eq!(choices.picked(), ROWS);
        assert_eq!(choices.first(), 1, "the chosen one is the last in view");
        choices.step(100);
        assert_eq!(choices.picked(), 19, "a page does not go round");
    }

    #[test]
    fn what_is_taken_is_the_chosen_word_in_place_of_what_is_typed() {
        let mut choices = list();
        choices.type_text("h");
        choices.step(1);
        assert_eq!(choices.take().as_deref(), Some("erry "), "cherry, after ch");
        assert_eq!(choices.take_at(0).as_deref(), Some("eckout "));
        assert_eq!(choices.take_at(9), None);
    }

    /// What zsh offers in a folder with a few things in it: it needs a zsh, and
    /// is left out where there is none.
    #[test]
    fn zsh_is_asked_what_it_would_offer() {
        if !available() {
            return;
        }
        let _one = one_at_a_time();
        let home = std::env::temp_dir().join(format!("cursio-complete-test-{}", std::process::id()));
        let work = home.join("work");
        std::fs::create_dir_all(work.join("beta")).unwrap();
        std::fs::write(work.join("alpha.txt"), "").unwrap();
        std::fs::write(work.join("album one.txt"), "").unwrap();
        // A home of its own, so that nothing of the user's is read or written.
        let cache = home.join("zcompdump");
        let ask = |line: &str| ask(&work, line, &cache, None, Some(&home)).unwrap();
        let asked = |line: &str| ask_patiently(&work, line, &cache, None, &home);

        let files = asked("ls al");
        if files.is_empty() && pty_refused() {
            skipped("zsh completes in a pseudo terminal, and the system refuses this program one (Operation not permitted)");
            let _ = std::fs::remove_dir_all(&home);
            return;
        }
        let files = words(&files);
        assert!(files.contains(&"alpha.txt"), "{files:?}");
        assert!(files.contains(&"album\\ one.txt"), "a name with a space comes quoted for the line: {files:?}");
        let folders = asked("cd ");
        assert_eq!(words(&folders), ["beta/"], "cd offers folders only");
        assert!(folders[0].dir);
        assert!(words(&asked("echo $HO")).contains(&"$HOME"));
        assert!(ask("ls \u{1}").is_empty(), "a line with a control character is not asked");
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn what_fish_says_is_read_the_way_what_zsh_says_is() {
        let found = parse("my\\ dir/\t\td\ncheckout\tCheckout and switch to a branch\t\n$HOME/\tVariable: /Users/me\td\n");
        assert_eq!(words(&found), ["my\\ dir/", "checkout", "$HOME/"]);
        assert!(found[0].dir && found[0].note.is_empty());
        assert!(!found[1].dir && found[1].note == "Checkout and switch to a branch");
        assert!(found[2].dir && found[2].note.starts_with("Variable"));
        // bash is not asked, and says so.
        assert!(!available_for(Kind::Bash));
        assert!(candidates_in(Kind::Bash, Path::new("/"), "ls ").is_err());
    }

    /// What fish offers in a folder with a few things in it: it needs a fish,
    /// and is left out where there is none (`CURSIO_TEST_FISH` says which one).
    #[test]
    fn fish_is_asked_what_it_would_offer() {
        let Some(shell) = std::env::var_os("CURSIO_TEST_FISH").map(PathBuf::from).filter(|path| path.is_file()).or_else(fish) else {
            return;
        };
        let home = std::env::temp_dir().join(format!("cursio-fish-test-{}", std::process::id()));
        let work = home.join("work");
        std::fs::create_dir_all(work.join("beta")).unwrap();
        std::fs::create_dir_all(home.join("Docs")).unwrap();
        std::fs::write(work.join("alpha.txt"), "").unwrap();
        std::fs::write(work.join("album one.txt"), "").unwrap();
        std::fs::write(work.join("it's.txt"), "").unwrap();
        // A home of its own, so that nothing of the user's is read or written.
        let ask = |line: &str| ask_fish(&shell, &work, line, Some(&home)).unwrap();

        let files = ask("ls al");
        let files = words(&files);
        assert!(files.contains(&"alpha.txt"), "{files:?}");
        assert!(files.contains(&"album\\ one.txt"), "a name with a space comes quoted for the line: {files:?}");
        assert_eq!(words(&ask("cat it")), ["it\\'s.txt"], "and so does a quote");
        let folders = ask("cd ");
        assert_eq!(words(&folders), ["beta/"], "cd offers folders only");
        assert!(folders[0].dir);
        // What is typed with a tilde keeps it.
        assert_eq!(words(&ask("cd ~/")), ["~/Docs/", "~/work/"]);
        assert!(words(&ask("echo $HO")).iter().any(|word| word.starts_with("$HOME")));
        // The subcommands come with what each is for, which fish knows of git.
        let git = ask("git ch");
        let checkout = git.iter().find(|candidate| candidate.word == "checkout");
        if let Some(checkout) = checkout {
            assert!(!checkout.note.is_empty(), "{git:?}");
        }
        // What the word only resembles is not offered: the list narrows by what is typed.
        assert!(ask("cd bta").is_empty());
        assert!(ask("ls \u{1}").is_empty(), "a line with a control character is not asked");
        assert!(ask("ls 'al").is_empty(), "a word in quotes is the shell's");
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn what_zsh_says_of_its_aliases_is_read_after_the_mark_and_what_is_not_safe_is_left_out() {
        // What the startup files printed comes first, and is not an alias.
        let said = b"hello\n\0CURSIO-ALIASES\0gco\0git checkout\0ll\0ls -l\0has space\0x\0odd\0a\nb\0-\0cd -\0q'uote\0y\0empty\0 \0back\\slash\0z\0it\0echo 'it'\0";
        let list = parse_aliases(said).unwrap();
        assert_eq!(
            list,
            [("gco".to_string(), "git checkout".to_string()), ("it".to_string(), "echo 'it'".to_string()), ("ll".to_string(), "ls -l".to_string())]
        );
        // A shell that never got to the mark said nothing that can be believed.
        assert_eq!(parse_aliases(b"gco\0git checkout\0"), None);
        // No aliases is an answer too.
        assert_eq!(parse_aliases(b"\0CURSIO-ALIASES\0"), Some(Vec::new()));
    }

    #[test]
    fn aliases_are_kept_as_lines_zsh_reads_and_read_back_whole() {
        let list = vec![
            ("gco".to_string(), "git checkout".to_string()),
            ("it".to_string(), "echo 'it' && echo \"$HOME\" $(rm -rf x) `y`".to_string()),
        ];
        let text = aliases_text(&list);
        assert!(text.contains("alias -- 'gco'='git checkout'\n"));
        assert!(text.contains(r"alias -- 'it'='echo '\''it'\'' && echo "), "a quote in the words is closed and opened again: {text}");
        let place = std::env::temp_dir().join(format!("cursio-aliases-text-{}", std::process::id()));
        std::fs::write(&place, &text).unwrap();
        let back = read_aliases(&place);
        let _ = std::fs::remove_file(&place);
        assert_eq!(back.len(), 2);
        assert_eq!(back["gco"], "git checkout");
        assert_eq!(back["it"], list[1].1);
    }

    #[test]
    fn a_name_at_the_start_of_the_line_that_is_an_alias_says_what_it_is_for() {
        let aliases: HashMap<String, String> =
            [("gco".to_string(), "git checkout".to_string()), ("ls".to_string(), "ls -G".to_string())].into();
        let mut found = vec![Candidate::new("gco", ""), Candidate::new("gcc", ""), Candidate::new("ls", "list files")];
        say_what_aliases_are(&aliases, "gc", &mut found);
        assert_eq!(found[0].note, "git checkout");
        assert_eq!(found[1].note, "", "not an alias");
        assert_eq!(found[2].note, "list files", "what the completion said stays");
        // After the first word it is not a command name.
        let mut later = vec![Candidate::new("gco", "")];
        say_what_aliases_are(&aliases, "echo gc", &mut later);
        assert_eq!(later[0].note, "");
    }

    /// The aliases that a user's own zsh has are known to the shell that is asked, so that
    /// `go ` is completed as `cd ` is. It runs zsh, in a home of its own with a `.zshrc`
    /// that is only for this: nothing of the user's is read or written.
    #[test]
    fn the_aliases_of_a_zshrc_are_what_completes_a_line() {
        if !available() {
            return;
        }
        let _one = one_at_a_time();
        let home = std::env::temp_dir().join(format!("cursio-aliases-test-{}", std::process::id()));
        let work = home.join("work");
        std::fs::create_dir_all(work.join("beta")).unwrap();
        std::fs::write(work.join("alpha.txt"), "").unwrap();
        std::fs::write(home.join(".zshrc"), "alias go='cd'\nalias gone='cd -'\nalias q=\"echo 'it'\"\necho the startup files talk\n").unwrap();
        let kept = home.join("aliases.zsh");
        assert!(patiently(|| keep_aliases(&kept, Some(&home))));
        let aliases = read_aliases(&kept);
        assert_eq!(aliases.get("go").map(String::as_str), Some("cd"));
        assert_eq!(aliases.get("q").map(String::as_str), Some("echo 'it'"));

        let cache = home.join("zcompdump");
        let with = ask_patiently(&work, "go ", &cache, Some(&kept), &home);
        if with.is_empty() && pty_refused() {
            skipped("zsh completes in a pseudo terminal, and the system refuses this program one (Operation not permitted)");
            let _ = std::fs::remove_dir_all(&home);
            return;
        }
        assert_eq!(words(&with), ["beta/"], "the alias is cd, which offers folders");
        let without = ask_patiently(&work, "go ", &cache, None, &home);
        assert!(words(&without).contains(&"alpha.txt"), "without it `go` is no command, and files are offered: {:?}", words(&without));
        // At the start of the line the alias itself is offered, and says what it is.
        let names = ask_patiently(&work, "gon", &cache, Some(&kept), &home);
        let gone = names.iter().find(|candidate| candidate.word == "gone").expect("the alias is offered");
        assert_eq!(gone.note, "cd -");
        // Asked again, what the shell says now is what is kept.
        std::fs::write(home.join(".zshrc"), "alias fresh='ls'\n").unwrap();
        assert!(patiently(|| keep_aliases(&kept, Some(&home))));
        assert!(read_aliases(&kept).contains_key("fresh") && !read_aliases(&kept).contains_key("go"));
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn a_path_that_is_a_folder_is_marked_as_one_where_the_word_is_a_path() {
        let top = std::env::temp_dir().join(format!("cursio-folders-test-{}", std::process::id()));
        let here = top.join("here");
        std::fs::create_dir_all(top.join("some dir")).unwrap();
        std::fs::create_dir_all(top.join("proj")).unwrap();
        std::fs::create_dir_all(&here).unwrap();
        std::fs::write(top.join("file"), "").unwrap();
        let found = || {
            vec![
                Candidate::new("../proj", ""),
                Candidate::new("../some\\ dir", ""),
                Candidate::new("../file", ""),
                Candidate::new("../none", ""),
                Candidate::new("../done/", ""),
            ]
        };

        let mut marked = found();
        mark_folders(&here, &top, "cd ../", &mut marked);
        assert_eq!(words(&marked), ["../proj/", "../some\\ dir/", "../file", "../none", "../done/"]);
        assert_eq!(marked.iter().map(|candidate| candidate.dir).collect::<Vec<_>>(), [true, true, false, false, true]);

        // The home is `~`.
        let mut home = vec![Candidate::new("~/proj", "")];
        mark_folders(&here, &top, "ls ~/", &mut home);
        assert_eq!(words(&home), ["~/proj/"]);

        // A word that is not a path is not looked up: `git checkout proj` is a branch, not a folder.
        let mut names = vec![Candidate::new("proj", "")];
        mark_folders(&top, &top, "git checkout ", &mut names);
        assert_eq!(words(&names), ["proj"]);
        assert!(!names[0].dir);
        let _ = std::fs::remove_dir_all(&top);
    }
}
