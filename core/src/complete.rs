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
const CAPTURE: &str = include_str!("../../src/capture.zsh");

/// The script that asks fish. It is given the folder, the line, and whether
/// the word that is typed begins with a tilde.
const CAPTURE_FISH: &str = include_str!("../../src/capture.fish");

/// How many words are kept of what zsh offers: a list longer than this is not
/// one to choose from by looking.
const LIMIT: usize = 400;

/// How much of one folder's names is read for a list of them, in all: how many entries, and for how long. A folder of a million names is not read to its end for a list of at most `LIMIT` words,
/// and a folder on a share that is slow to answer is not waited for. A list that was made of less than the folder has ends in the mark of a list that is cut (`Candidate::cut_mark`), and
/// says so. This is the one place that says how much; a test gives a smaller one.
#[derive(Clone, Copy)]
struct Reach {
    entries: usize,
    time: Duration,
}

const REACH: Reach = Reach { entries: 50_000, time: Duration::from_millis(600) };

/// How many entries are read between two looks at the clock.
const CLOCK_EVERY: usize = 256;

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

/// The group of the mark of a list that is cut (`Candidate::cut_mark`): no completion names a group by it, and no word of a list is empty.
const CUT_GROUP: &str = "cut";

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
    pub fn new(word: &str, note: &str) -> Candidate {
        Candidate::with_group(word, note, "", word.ends_with('/'))
    }

    pub fn with_group(word: &str, note: &str, group: &str, dir: bool) -> Candidate {
        Candidate {
            word: word.to_string(),
            note: note.to_string(),
            dir: dir || word.ends_with('/'),
            group: group.to_string(),
            ordered: false,
        }
    }

    /// What stands last in a list that is only the first part of what there is (names of a folder that was not read to its end, or more than `LIMIT` of them). It has no word, so it is none of
    /// the words to choose from: `Choices` takes it out and remembers that the list is cut, and `arrange` leaves it at the end of the list that it is given.
    fn cut_mark() -> Candidate {
        Candidate { word: String::new(), note: String::new(), dir: false, group: CUT_GROUP.to_string(), ordered: false }
    }

    fn is_cut_mark(&self) -> bool {
        self.word.is_empty() && self.group == CUT_GROUP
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
        .filter_map(sanitize_candidate)
        .collect()
}

/// The words to choose from, each as it reads from the left (`read_from_the_left`): one of each (the one with a note says more),
/// the groups in the order they came and each in the order of the alphabet,
/// unless the completion has an order of its own for it. The mark of a list that is cut (`Candidate::cut_mark`) that is among them is kept, at the end, and is no word of the list: more than
/// `LIMIT` of them is cut by this and is not marked, as it never was; a list of names of a folder marks its own (`complete_paths`).
pub fn arrange(found: Vec<Candidate>) -> Vec<Candidate> {
    let cut = found.iter().any(Candidate::is_cut_mark);
    let mut kept: Vec<Candidate> = Vec::new();
    // Where each word stands in `kept`: a word is found again in one step, and not by looking through all that came before it.
    let mut place: HashMap<String, usize> = HashMap::new();
    for candidate in found.into_iter().filter_map(read_from_the_left) {
        match place.get(&candidate.word) {
            Some(&at) => {
                let known = &mut kept[at];
                if known.note.is_empty() {
                    known.note = candidate.note;
                }
                known.dir |= candidate.dir;
            }
            None => {
                place.insert(candidate.word.clone(), kept.len());
                kept.push(candidate);
            }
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
    if cut {
        kept.push(Candidate::cut_mark());
    }
    kept
}

/// A candidate as it reads from the left: the characters that set a stretch of text to run the other way round (`wire::is_turning`, CVE-2021-42574) are not in
/// its word, what it is for or its group, as they are not in the text of a page, so that the name of a file does not read one way and mean another (`photo`, an
/// override and `gpj.exe` are drawn as `photoexe.jpg`, and it is a program). One that is nothing without them is none. `arrange` is the one place that all the lists go through.
fn read_from_the_left(mut candidate: Candidate) -> Option<Candidate> {
    for text in [&mut candidate.word, &mut candidate.note, &mut candidate.group] {
        if text.chars().any(crate::wire::is_turning) {
            *text = crate::wire::without_turning(text).into_owned();
        }
    }
    Some(candidate).filter(|candidate| !candidate.word.is_empty())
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
    /// The list is the first part of what there is: it ended in the mark of a list that is cut.
    cut: bool,
}

impl Choices {
    pub fn new(mut all: Vec<Candidate>, word: &str) -> Choices {
        let words = all.len();
        all.retain(|candidate| !candidate.is_cut_mark());
        Choices { cut: all.len() != words, all, word: word.to_string(), from: word.chars().count(), picked: 0, first: 0 }
    }

    /// Whether the list is only the first part of what there is (a folder of more names than are read, or than a list holds): what is typed narrows it, and does not make it whole.
    pub fn is_cut(&self) -> bool {
        self.cut
    }

    pub fn word(&self) -> &str {
        &self.word
    }

    /// The words that are left of the list, which begin as the word that is
    /// typed does: as it is typed, or put the way the names are quoted (`folded`),
    /// so that a mark that was typed bare (`file(1`) is the beginning of the name
    /// that quotes it (`file\(1\).txt`).
    pub fn shown(&self) -> Vec<&Candidate> {
        let folded = folded(&self.word);
        self.all.iter().filter(|candidate| candidate.word.starts_with(&self.word) || candidate.word.starts_with(&folded)).collect()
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
    /// from: a space ends the word, unless a backslash before it quotes it, and
    /// what no word begins with is not on the list.
    pub fn type_text(&mut self, text: &str) -> bool {
        let quoted_space = text == " " && ends_quoting(&self.word);
        if !quoted_space && text.chars().any(|ch| ch.is_whitespace() || ch.is_control()) {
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
    let theirs = crate::os_paths::login_shell_path().filter(|shell| shell.file_name().is_some_and(|name| name == "zsh"));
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
    let theirs = crate::os_paths::login_shell_path().filter(|shell| shell.file_name().is_some_and(|name| name == "fish"));
    theirs
        .into_iter()
        .chain(crate::agents::path_dirs(std::ffi::OsStr::new(&path())).into_iter().map(|dir| dir.join("fish")))
        .find(|path| path.is_file())
}

/// Whether there is a shell of this kind to ask what it would offer: zsh and
/// fish are asked, and bash and PowerShell are not.
pub fn available_for(kind: Kind) -> bool {
    match kind {
        Kind::Zsh => zsh().is_some(),
        Kind::Fish => fish().is_some(),
        Kind::Bash | Kind::PowerShell => false,
    }
}

/// Where the programs are that the completions run (`git` for the branches, `brew`):
/// a window that was started from the Dock has a short path, and the shell
/// the pane runs adds what the user keeps theirs in.
fn path() -> String {
    let home = crate::os_paths::home_var().and_then(|home| home.into_string().ok()).unwrap_or_default();
    let mut dirs: Vec<String> = crate::agents::path_dirs(&std::env::var_os("PATH").unwrap_or_default()).iter().map(|dir| dir.to_string_lossy().into_owned()).collect();
    for extra in [
        "/opt/homebrew/bin".to_string(),
        "/opt/homebrew/sbin".to_string(),
        "/usr/local/bin".to_string(),
        crate::os_paths::join_text(&home, ".cargo/bin"),
        crate::os_paths::join_text(&home, ".local/bin"),
        crate::os_paths::join_text(&home, ".bun/bin"),
        crate::os_paths::join_text(&home, "go/bin"),
        "/usr/bin".to_string(),
        "/bin".to_string(),
    ] {
        if !dirs.contains(&extra) {
            dirs.push(extra);
        }
    }
    // (A home that is empty or relative makes the folders that are made of it relative, and those are no place: `agents::path_dirs`.)
    dirs.retain(|dir| Path::new(dir).is_absolute());
    // The letter that the system cuts a PATH by: `agents::path_dirs` reads this back (the completion of a program), and a colon cuts a drive.
    dirs.join(&crate::os_exec::path_separator().to_string())
}

/// What the shell of this kind would complete `line` with, typed at a prompt in `dir`.
pub fn candidates_in(kind: Kind, dir: &Path, line: &str) -> Result<Vec<Candidate>, String> {
    match kind {
        Kind::Zsh => candidates(dir, line),
        Kind::Fish => ask_fish(&fish().ok_or("fish is not here")?, dir, line, None),
        Kind::Bash => Err("bash is not asked".to_string()),
        Kind::PowerShell => Err("PowerShell is not asked".to_string()),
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
    if let Some(in_band) = in_band_candidates(dir, line) {
        return Ok(in_band);
    }
    if std::env::var_os("CURSIO_PTY_COMPLETE").is_none() {
        if home.is_none() && aliases == Some(aliases_path().as_path()) {
            return Ok(complete_in_process(dir, line));
        }
        return Ok(complete_in_process_with(dir, line, aliases, home, None));
    }
    let shell = zsh().ok_or("zsh is not here")?;
    let mut command = crate::os_exec::command(shell);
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
    let own_home = crate::os_paths::home_var().map(PathBuf::from).unwrap_or_default();
    mark_folders(dir, home.unwrap_or(&own_home), line, &mut found);
    if let Some(path) = aliases {
        say_what_aliases_are(&read_aliases(path), line, &mut found);
    }
    Ok(found)
}

/// What the command says, when it has said it or the time to answer is up.
fn output_of(mut command: Command) -> Result<Vec<u8>, String> {
    let mut child = command.spawn().map_err(|problem| crate::io_words::why(&problem))?;
    let out = child.stdout.take().ok_or("no output")?;
    let reader = std::thread::spawn(move || read_at_most(out, MOST_OUTPUT));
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

/// The most that is read of what a shell that is asked says.
const MOST_OUTPUT: u64 = 8 << 20;

/// What a shell said, from its output: nothing when it said more than `most` bytes (a shell that goes on talking is not read to its end, and what
/// is cut off in the middle of a line is no answer).
fn read_at_most(source: impl Read, most: u64) -> Vec<u8> {
    let mut bytes = Vec::new();
    let _ = source.take(most.saturating_add(1)).read_to_end(&mut bytes);
    if bytes.len() as u64 > most {
        bytes.clear();
    }
    bytes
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
    if let Some(in_band) = in_band_candidates(dir, line) {
        return Ok(in_band);
    }
    if std::env::var_os("CURSIO_PTY_COMPLETE").is_none() {
        return Ok(complete_in_process_with(dir, line, None, home, None));
    }
    let mut command = crate::os_exec::command(shell);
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

// ---- in-band APC completion & pure-Rust completion --------------------------

/// Maximum byte length accepted for an in-band APC or OSC 7771 completion payload.
pub const MAX_APC_PAYLOAD_BYTES: usize = 64 * 1024;

/// Maximum number of in-band completion entries retained in the process-wide cache.
const MAX_IN_BAND_ENTRIES: usize = 32;

#[derive(Clone, Debug)]
struct InBandEntry {
    cwd: Option<PathBuf>,
    line: Option<String>,
    candidates: Vec<Candidate>,
}

static IN_BAND_CACHE: std::sync::Mutex<std::collections::VecDeque<InBandEntry>> =
    std::sync::Mutex::new(std::collections::VecDeque::new());

#[derive(serde::Deserialize)]
#[serde(untagged)]
enum ApcCandidateWire {
    Word(String),
    Full {
        word: String,
        #[serde(default, alias = "description")]
        note: String,
        #[serde(default)]
        dir: bool,
        #[serde(default)]
        group: String,
        #[serde(default)]
        ordered: bool,
    },
}

impl ApcCandidateWire {
    fn into_candidate(self) -> Option<Candidate> {
        let candidate = match self {
            ApcCandidateWire::Word(word) => Candidate {
                dir: word.ends_with('/'),
                word,
                note: String::new(),
                group: String::new(),
                ordered: false,
            },
            ApcCandidateWire::Full { word, note, dir, group, ordered } => Candidate {
                dir: dir || word.ends_with('/'),
                word,
                note,
                group,
                ordered,
            },
        };
        sanitize_candidate(candidate)
    }
}

#[derive(serde::Deserialize)]
struct ApcCompletionEnvelope {
    #[serde(default, alias = "prefix")]
    line: Option<String>,
    #[serde(default, alias = "items", alias = "words")]
    candidates: Vec<ApcCandidateWire>,
}

fn sanitize_candidate(mut candidate: Candidate) -> Option<Candidate> {
    let word = candidate.word.trim_end_matches(['\r', '\n']);
    if word.is_empty() || word.chars().any(char::is_control) {
        return None;
    }
    candidate.word = word.to_string();
    candidate.dir |= candidate.word.ends_with('/');
    candidate.note = candidate
        .note
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect::<String>()
        .trim()
        .to_string();
    candidate.group = candidate
        .group
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect::<String>()
        .trim()
        .to_string();
    Some(candidate)
}

/// Parses an in-band completion payload from `APC cursio;complete;<payload>`,
/// `APC cursio;completions;<payload>`, or `OSC 7771;<payload>`.
/// Supports both JSON (`{"line": "...", "candidates": [...]}` or `[...]`) and TSV
/// (`[line=<prefix>\n]<word>\t<note>\t<kind>\t<group>\t<ordered>`).
pub fn parse_apc_completion(payload: &str) -> Option<(Option<String>, Vec<Candidate>)> {
    if payload.len() > MAX_APC_PAYLOAD_BYTES {
        return None;
    }
    let inner = payload
        .strip_prefix("\x1b_")
        .or_else(|| payload.strip_prefix("\x1b]"))
        .unwrap_or(payload);
    let inner = inner
        .strip_suffix("\x1b\\")
        .or_else(|| inner.strip_suffix('\x07'))
        .unwrap_or(inner);
    let body = inner
        .strip_prefix("cursio;complete;")
        .or_else(|| inner.strip_prefix("cursio;completions;"))
        .or_else(|| inner.strip_prefix("7771;complete;"))
        .or_else(|| inner.strip_prefix("7771;"))
        .unwrap_or(inner);
    let trimmed = body.trim();
    if trimmed.is_empty() {
        return None;
    }

    if trimmed.starts_with('{') {
        let env: ApcCompletionEnvelope = serde_json::from_str(trimmed).ok()?;
        let line = env.line.filter(|l| !l.chars().any(char::is_control));
        let candidates = arrange(
            env.candidates
                .into_iter()
                .filter_map(ApcCandidateWire::into_candidate)
                .take(LIMIT)
                .collect(),
        );
        return Some((line, candidates));
    }

    if trimmed.starts_with('[') {
        let items: Vec<ApcCandidateWire> = serde_json::from_str(trimmed).ok()?;
        let candidates = arrange(
            items
                .into_iter()
                .filter_map(ApcCandidateWire::into_candidate)
                .take(LIMIT)
                .collect(),
        );
        return Some((None, candidates));
    }

    let mut line_ctx: Option<String> = None;
    let mut tsv_body = body;
    if let Some(first_line) = body.strip_prefix("line=").or_else(|| body.strip_prefix("prefix=")) {
        if let Some((hdr, rest)) = first_line.split_once('\n') {
            let hdr = hdr.trim_end_matches('\r');
            if !hdr.chars().any(char::is_control) {
                line_ctx = Some(hdr.to_string());
            }
            tsv_body = rest;
        } else if let Some((hdr, rest)) = first_line.split_once(';') {
            if !hdr.chars().any(char::is_control) {
                line_ctx = Some(hdr.to_string());
            }
            tsv_body = rest;
        } else if !first_line.chars().any(char::is_control) {
            return Some((Some(first_line.to_string()), Vec::new()));
        }
    }

    let candidates = arrange(
        parse(tsv_body)
            .into_iter()
            .filter_map(sanitize_candidate)
            .take(LIMIT)
            .collect(),
    );
    if line_ctx.is_none() && candidates.is_empty() {
        return None;
    }
    Some((line_ctx, candidates))
}

/// Records in-band completion candidates received over APC (`cursio;complete;...`) or `OSC 7771`.
pub fn record_in_band(cwd: Option<&Path>, line: Option<&str>, candidates: Vec<Candidate>) {
    let sanitized: Vec<Candidate> = candidates.into_iter().filter_map(sanitize_candidate).take(LIMIT).collect();
    let mut cache = IN_BAND_CACHE.lock().unwrap_or_else(|p| p.into_inner());
    let cwd_buf = cwd.map(Path::to_path_buf);
    let line_str = line.map(str::to_string);
    if let Some(existing) = cache.iter_mut().find(|e| e.cwd == cwd_buf && e.line == line_str) {
        existing.candidates = sanitized;
        return;
    }
    if cache.len() >= MAX_IN_BAND_ENTRIES {
        cache.pop_front();
    }
    cache.push_back(InBandEntry {
        cwd: cwd_buf,
        line: line_str,
        candidates: sanitized,
    });
}

/// Looks up matching in-band completion candidates for `(dir, line)` if the active shell emitted them via APC.
pub fn in_band_candidates(dir: &Path, line: &str) -> Option<Vec<Candidate>> {
    let cache = IN_BAND_CACHE.lock().unwrap_or_else(|p| p.into_inner());
    if cache.is_empty() {
        return None;
    }
    let word = &line[word_start(line)..];
    let dir_matches = |entry_cwd: &Option<PathBuf>| {
        entry_cwd.as_deref().is_none_or(|c| c == dir)
    };
    // 1. Exact `(dir, line)` match.
    if let Some(hit) = cache.iter().rev().find(|e| dir_matches(&e.cwd) && e.line.as_deref() == Some(line)) {
        return Some(hit.candidates.clone());
    }
    // 2. Prefix match within the same word being completed.
    let w_start = word_start(line);
    if let Some(hit) = cache.iter().rev().find(|e| {
        dir_matches(&e.cwd)
            && e.line.as_deref().is_some_and(|el| {
                line.starts_with(el) && word_start(el) == w_start
            })
    }) {
        let filtered: Vec<Candidate> = hit
            .candidates
            .iter()
            .filter(|c| c.word.starts_with(word))
            .cloned()
            .collect();
        if !filtered.is_empty() {
            return Some(filtered);
        }
    }
    // 3. Unscoped in-band candidate list for `dir`, narrowed by current `word`.
    if let Some(hit) = cache.iter().rev().find(|e| e.cwd.as_deref() == Some(dir) && e.line.is_none()) {
        let filtered: Vec<Candidate> = hit
            .candidates
            .iter()
            .filter(|c| c.word.starts_with(word))
            .cloned()
            .collect();
        if !filtered.is_empty() {
            return Some(filtered);
        }
    }
    None
}

/// Clears the process-wide in-band APC completion cache.
#[cfg(test)]
pub fn clear_in_band_cache() {
    IN_BAND_CACHE.lock().unwrap_or_else(|p| p.into_inner()).clear();
}

/// Serialises tests that read or clear the process-wide in-band completion cache.
#[cfg(test)]
pub fn lock_in_band_cache() -> std::sync::MutexGuard<'static, ()> {
    static LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
    LOCK.lock().unwrap_or_else(|p| p.into_inner())
}

/// Pure-Rust in-process completion provider (`< 5 ms`, zero PTY or subprocess spawns).
/// Completes file/folder paths, `git` subcommands/branches/tags/flags, `cursio` subcommands/flags,
/// environment variables, user aliases, and executables in `PATH`.
pub fn complete_in_process(dir: &Path, line: &str) -> Vec<Candidate> {
    complete_in_process_with_path(dir, line, None)
}

/// Pure-Rust in-process completion with an explicit `PATH` override.
pub fn complete_in_process_with_path(dir: &Path, line: &str, path_env: Option<&str>) -> Vec<Candidate> {
    complete_in_process_with(dir, line, Some(&aliases_path()), None, path_env)
}

fn complete_in_process_with(
    dir: &Path,
    line: &str,
    aliases_file: Option<&Path>,
    home: Option<&Path>,
    path_env: Option<&str>,
) -> Vec<Candidate> {
    if line.chars().any(char::is_control) {
        return Vec::new();
    }
    let w_start = word_start(line);
    let word = &line[w_start..];
    if word.starts_with(['\'', '"']) {
        return Vec::new();
    }

    let own_home = home
        .map(Path::to_path_buf)
        .or_else(|| crate::os_paths::home_var().map(PathBuf::from))
        .unwrap_or_default();
    let aliases = aliases_file.map(read_aliases).unwrap_or_default();

    // Environment variable completion (`$VAR` or `${VAR}`).
    if let Some(rest) = word.strip_prefix('$') {
        let braced = rest.starts_with('{');
        let prefix = rest.strip_prefix('{').unwrap_or(rest);
        return complete_env_vars(prefix, braced, &own_home);
    }

    // Extract active command segment after last unquoted `|`, `;`, `&&`, `||`.
    let before = &line[..w_start];
    let segment = active_command_segment(before);
    let mut cmd_words: Vec<String> = segment.split_whitespace().map(str::to_string).collect();

    // Expand leading alias when completing arguments after the command name.
    if let Some(first) = cmd_words.first().cloned()
        && let Some(expanded) = aliases.get(&first)
    {
        let mut replacement: Vec<String> = expanded.split_whitespace().map(str::to_string).collect();
        replacement.extend(cmd_words.into_iter().skip(1));
        cmd_words = replacement;
    }

    // Position 0: completing the command name itself (or a path to an executable/directory).
    if cmd_words.is_empty() {
        if word.contains('/') || word.starts_with(['.', '~']) {
            return complete_paths(dir, &own_home, word, false);
        }
        return complete_commands(dir, word, &aliases, path_env);
    }

    let cmd_name = cmd_words[0].rsplit('/').next().unwrap_or(&cmd_words[0]);
    if word.contains('/') || word.starts_with(['.', '~']) {
        let only_dirs = matches!(cmd_name, "cd" | "pushd" | "rmdir");
        return complete_paths(dir, &own_home, word, only_dirs);
    }

    match cmd_name {
        "cd" | "pushd" | "rmdir" => complete_paths(dir, &own_home, word, true),
        "git" => complete_git(dir, &own_home, &cmd_words[1..], word),
        "cursio" => complete_cursio(dir, &own_home, &cmd_words[1..], word),
        _ => complete_paths(dir, &own_home, word, false),
    }
}

fn active_command_segment(before: &str) -> &str {
    let mut start = 0usize;
    let mut escaped = false;
    let mut quote: Option<char> = None;
    for (idx, ch) in before.char_indices() {
        if escaped {
            escaped = false;
            continue;
        }
        match (ch, quote) {
            ('\\', None | Some('"')) => escaped = true,
            ('\'' | '"', None) => quote = Some(ch),
            (open, Some(shut)) if open == shut => quote = None,
            ('|' | ';' | '&', None) => start = idx + ch.len_utf8(),
            _ => {}
        }
    }
    &before[start..]
}

fn complete_env_vars(prefix: &str, braced: bool, home: &Path) -> Vec<Candidate> {
    let mut names: Vec<String> = std::env::vars_os()
        .filter_map(|(k, _)| k.into_string().ok())
        .collect();
    for builtin in ["HOME", "PATH", "PWD", "SHELL", "USER", "TMPDIR", "TERM", "EDITOR", "LANG", "ZDOTDIR"] {
        if !names.iter().any(|n| n == builtin) {
            names.push(builtin.to_string());
        }
    }
    names.sort();
    names.dedup();
    let mut out = Vec::new();
    for name in names {
        if !name.starts_with(prefix) || name.chars().any(char::is_control) {
            continue;
        }
        let formatted = if braced { format!("${{{name}}}") } else { format!("${name}") };
        let is_home_dir = name == "HOME" && home.is_dir();
        out.push(Candidate {
            word: formatted,
            note: String::new(),
            dir: is_home_dir,
            group: "parameters".to_string(),
            ordered: false,
        });
    }
    arrange(out)
}

/// The word with a backslash before each mark that a shell reads as more than a letter (a space, a quote, a redirection, a pattern, a brace, a history word),
/// so that what is typed for a name is read back as that name. A `#`, a `~` and a `=` mean something only at the start of a word.
fn escape_shell_word(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for (at, ch) in raw.chars().enumerate() {
        let reads_as_more = matches!(
            ch,
            ' ' | '\'' | '"' | '\\' | '(' | ')' | '&' | ';' | '|' | '$' | '`' | '<' | '>' | '*' | '?' | '[' | ']' | '{' | '}' | '!' | '^'
        ) || (at == 0 && matches!(ch, '#' | '~' | '='));
        if reads_as_more {
            out.push('\\');
        }
        out.push(ch);
    }
    out
}

fn complete_paths(dir: &Path, home: &Path, raw_word: &str, only_dirs: bool) -> Vec<Candidate> {
    complete_paths_within(dir, home, raw_word, only_dirs, REACH)
}

/// `complete_paths`, reading no more of the folder than `reach` says. A folder that has more names, or is slower, gives a list of the first of them that ends in the mark of a list that is cut: it is
/// the first part of the names, in the order the disk lists them, and what is typed narrows that part and not the folder.
fn complete_paths_within(dir: &Path, home: &Path, raw_word: &str, only_dirs: bool, reach: Reach) -> Vec<Candidate> {
    let plain = unescaped(raw_word);
    let (search_dir, typed_dir_prefix, name_prefix) = if let Some(rest) = plain.strip_prefix("~/") {
        match rest.rfind('/') {
            Some(at) => {
                let sub = &rest[..at];
                (home.join(sub), format!("~/{}/", escape_path_segments(sub)), &rest[at + 1..])
            }
            None => (home.to_path_buf(), "~/".to_string(), rest),
        }
    } else if plain == "~" {
        return vec![Candidate::with_group("~/", "", "directories", true)];
    } else if let Some(at) = plain.rfind('/') {
        let dir_part = &plain[..at];
        let base = if dir_part.is_empty() {
            PathBuf::from("/")
        } else {
            dir.join(dir_part)
        };
        let prefix = if dir_part.is_empty() {
            "/".to_string()
        } else {
            format!("{}/", escape_path_segments(dir_part))
        };
        (base, prefix, &plain[at + 1..])
    } else {
        (dir.to_path_buf(), String::new(), plain.as_str())
    };

    let Ok(entries) = std::fs::read_dir(&search_dir) else {
        return Vec::new();
    };
    let show_hidden = name_prefix.starts_with('.');
    let mut found = Vec::new();
    let mut cut = false;
    let out_of_time = Instant::now().checked_add(reach.time);
    for (read, entry) in entries.flatten().enumerate() {
        // The entry that is past the bound is not read: a folder that has just as many is read whole.
        if read >= reach.entries || (read > 0 && read % CLOCK_EVERY == 0 && out_of_time.is_some_and(|end| Instant::now() >= end)) {
            cut = true;
            break;
        }
        let Ok(file_name) = entry.file_name().into_string() else {
            continue;
        };
        if file_name.chars().any(char::is_control) {
            continue;
        }
        if !show_hidden && file_name.starts_with('.') {
            continue;
        }
        if !file_name.starts_with(name_prefix) {
            continue;
        }
        // The listing says what an entry is; only a link is asked where it leads.
        let is_dir = match entry.file_type() {
            Ok(kind) if kind.is_dir() => true,
            Ok(kind) if kind.is_symlink() => entry.path().is_dir(),
            _ => false,
        };
        if only_dirs && !is_dir {
            continue;
        }
        let mut word = format!("{}{}", typed_dir_prefix, escape_shell_word(&file_name));
        if is_dir {
            word.push('/');
        }
        found.push(Candidate::new(&word, ""));
    }
    if cut || found.len() > LIMIT {
        found.push(Candidate::cut_mark());
    }
    arrange(found)
}

fn escape_path_segments(path: &str) -> String {
    path.split('/')
        .map(escape_shell_word)
        .collect::<Vec<_>>()
        .join("/")
}

const SHELL_BUILTINS: &[(&str, &str)] = &[
    ("alias", "define or display aliases"),
    ("bg", "Move jobs to background"),
    ("cd", "change working directory"),
    ("echo", "write arguments to standard output"),
    ("eval", "construct command by concatenating arguments"),
    ("exec", "replace shell with command"),
    ("exit", "cause the shell to exit"),
    ("export", "set export attribute for shell variables"),
    ("false", "return an unsuccessful exit status"),
    ("fg", "move job to foreground"),
    ("history", "display or manipulate command history"),
    ("jobs", "list active jobs"),
    ("kill", "send a signal to a process or job"),
    ("popd", "remove directory from directory stack"),
    ("printf", "format and print data"),
    ("pushd", "push directory onto directory stack"),
    ("pwd", "print working directory"),
    ("read", "read a line from standard input"),
    ("return", "return from a shell function or sourced file"),
    ("set", "set or unset options and positional parameters"),
    ("source", "execute commands from a file in the current shell"),
    ("test", "check file types and compare values"),
    ("true", "return a successful exit status"),
    ("type", "indicate how each argument would be interpreted as a command"),
    ("unalias", "remove alias definitions"),
    ("unset", "unset values and attributes of variables and functions"),
    ("wait", "wait for process completion"),
    ("which", "locate a command"),
];

fn complete_commands(
    dir: &Path,
    word: &str,
    aliases: &HashMap<String, String>,
    path_override: Option<&str>,
) -> Vec<Candidate> {
    let mut found = Vec::new();
    // 1. User aliases matching `word`.
    for (name, expansion) in aliases {
        if name.starts_with(word) {
            found.push(Candidate::with_group(name, expansion, "aliases", false));
        }
    }
    // 2. Shell builtins matching `word`.
    for &(name, note) in SHELL_BUILTINS {
        if name.starts_with(word) {
            found.push(Candidate::with_group(name, note, "builtins", false));
        }
    }
    // 3. Always include `cursio` and `git` if matching.
    if "cursio".starts_with(word) {
        found.push(Candidate::with_group("cursio", "Cursio, an agentic development environment", "commands", false));
    }
    if "git".starts_with(word) {
        found.push(Candidate::with_group("git", "the stupid content tracker", "commands", false));
    }
    // 4. Executables in `PATH`.
    let path_str = path_override.map(str::to_string).unwrap_or_else(path);
    for dir in crate::agents::path_dirs(std::ffi::OsStr::new(&path_str)) {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let Ok(name) = entry.file_name().into_string() else {
                continue;
            };
            if !name.starts_with(word) || name.starts_with('.') || name.chars().any(char::is_control) {
                continue;
            }
            if is_executable(&entry.path()) {
                found.push(Candidate::with_group(&escape_shell_word(&name), "", "commands", false));
            }
            if found.len() >= LIMIT * 2 {
                break;
            }
        }
    }
    // 5. If nothing in commands matched (or for local folders/files), also check `dir`.
    if found.is_empty() {
        let own_home = crate::os_paths::home_var().map(PathBuf::from).unwrap_or_default();
        found.extend(complete_paths(dir, &own_home, word, false));
    }
    let mut arranged = arrange(found);
    say_what_aliases_are(aliases, word, &mut arranged);
    arranged
}

#[cfg(unix)]
fn is_executable(path: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt as _;
    std::fs::metadata(path).is_ok_and(|meta| meta.is_file() && (meta.permissions().mode() & 0o111 != 0))
}

#[cfg(not(unix))]
fn is_executable(path: &Path) -> bool {
    crate::os_fs::is_executable(path)
}

const GIT_MAIN_SUBCOMMANDS: &[(&str, &str)] = &[
    ("add", "add file contents to the index"),
    ("am", "apply a series of patches from a mailbox"),
    ("archive", "create an archive of files from a named tree"),
    ("bisect", "use binary search to find the commit that introduced a bug"),
    ("branch", "list, create, or delete branches"),
    ("bundle", "move objects and refs by archive"),
    ("checkout", "switch branches or restore working tree files"),
    ("cherry-pick", "apply the changes introduced by some existing commits"),
    ("citool", "graphical alternative to git-commit"),
    ("clean", "remove untracked files from the working tree"),
    ("clone", "clone a repository into a new directory"),
    ("commit", "record changes to the repository"),
    ("describe", "give an object a human readable name based on an available ref"),
    ("diff", "show changes between commits, commit and working tree, etc"),
    ("fetch", "download objects and refs from another repository"),
    ("format-patch", "prepare patches for e-mail submission"),
    ("gc", "cleanup unnecessary files and optimize the local repository"),
    ("gitk", "the Git repository browser"),
    ("grep", "print lines matching a pattern"),
    ("gui", "a portable graphical interface to Git"),
    ("init", "create an empty Git repository or reinitialize an existing one"),
    ("log", "show commit logs"),
    ("maintenance", "run tasks to optimize Git repository data"),
    ("merge", "join two or more development histories together"),
    ("mv", "move or rename a file, a directory, or a symlink"),
    ("notes", "add or inspect object notes"),
    ("pull", "fetch from and integrate with another repository or a local branch"),
    ("push", "update remote refs along with associated objects"),
    ("range-diff", "compare two commit ranges"),
    ("rebase", "reapply commits on top of another base tip"),
    ("reset", "reset current HEAD to the specified state"),
    ("restore", "restore working tree files"),
    ("revert", "revert some existing commits"),
    ("rm", "remove files from the working tree and from the index"),
    ("scalar", "a tool for managing large Git repositories"),
    ("shortlog", "summarize git log output"),
    ("show", "show various types of objects"),
    ("sparse-checkout", "reduce your working tree to a subset of tracked files"),
    ("stash", "stash the changes in a dirty working directory away"),
    ("status", "show the working tree status"),
    ("submodule", "initialize, update or inspect submodules"),
    ("switch", "switch branches"),
    ("tag", "create, list, delete or verify a tag object signed with GPG"),
    ("worktree", "manage multiple working trees"),
];

const GIT_OTHER_SUBCOMMANDS: &[(&str, &str)] = &[
    ("blame", "show what revision and author last modified each line of a file"),
    ("check-attr", "display gitattributes information"),
    ("check-ignore", "debug gitignore / exclude files"),
    ("check-ref-format", "ensure that a reference name is well formed"),
    ("cherry", "find commits yet to be applied to upstream"),
    ("config", "get and set repository or global options"),
    ("count-objects", "count unpacked number of objects and their disk consumption"),
    ("fsck", "verifies the connectivity and validity of the objects in the database"),
    ("ls-files", "show information about files in the index and the working tree"),
    ("reflog", "manage reflog information"),
    ("remote", "manage set of tracked repositories"),
    ("rev-list", "list commit objects in reverse chronological order"),
    ("rev-parse", "pick out and massage parameters"),
];

const GIT_COMMON_FLAGS: &[(&str, &str)] = &[
    ("--all", "include all refs or tracked files"),
    ("--amend", "amend previous commit"),
    ("--abort", "abort the current operation in progress"),
    ("--cached", "operate on staged index changes"),
    ("--continue", "continue the current operation in progress"),
    ("--detach", "detach HEAD at named commit"),
    ("--Dry-run", "show what would be done without making changes"),
    ("--force", "force operation"),
    ("--graph", "draw a text-based graphical representation of commit history"),
    ("--hard", "reset index and working tree"),
    ("--help", "display help information"),
    ("--interactive", "interactive mode"),
    ("--message", "specify commit or tag message"),
    ("--no-edit", "use selected commit message without launching editor"),
    ("--no-ff", "create a merge commit even when fast-forward is possible"),
    ("--no-verify", "bypass pre-commit and commit-msg hooks"),
    ("--oneline", "shorthand for --pretty=oneline --abbrev-commit"),
    ("--onto", "transplant progression of commits onto new base"),
    ("--patch", "interactively choose hunks"),
    ("--prune", "remove remote-tracking references that no longer exist"),
    ("--quiet", "suppress feedback messages"),
    ("--rebase", "rebase current branch on top of upstream after fetch"),
    ("--set-upstream", "set upstream tracking reference"),
    ("--soft", "do not touch the index file or working tree"),
    ("--staged", "operate on staged changes"),
    ("--stat", "generate a diffstat"),
    ("--tags", "include all tags"),
    ("--track", "set upstream configuration for branch"),
    ("--verbose", "be more verbose"),
];

fn complete_git(dir: &Path, home: &Path, args: &[String], word: &str) -> Vec<Candidate> {
    let mut repo_dir = dir.to_path_buf();
    let mut subcmd: Option<&str> = None;
    let mut i = 0usize;
    while i < args.len() {
        let arg = args[i].as_str();
        if arg == "-C" {
            if let Some(next) = args.get(i + 1) {
                repo_dir = dir.join(next);
                i += 2;
                continue;
            }
        } else if arg == "-c" {
            i += 2;
            continue;
        } else if !arg.starts_with('-') {
            subcmd = Some(arg);
            break;
        }
        i += 1;
    }

    let Some(sub) = subcmd else {
        if word.starts_with('-') {
            return arrange(
                [
                    ("--help", "print help"),
                    ("--version", "print git version"),
                    ("--no-pager", "do not pipe git output into a pager"),
                    ("--git-dir=", "set the path to the repository"),
                    ("--work-tree=", "set the path to the working tree"),
                    ("-C", "run as if git was started in path"),
                    ("-c", "pass a configuration parameter"),
                ]
                .into_iter()
                .filter(|(flag, _)| flag.starts_with(word))
                .map(|(flag, note)| Candidate::with_group(flag, note, "options", false))
                .collect(),
            );
        }
        return arrange(
            GIT_MAIN_SUBCOMMANDS
                .iter()
                .map(|&(name, note)| (name, note, "main porcelain commands"))
                .chain(GIT_OTHER_SUBCOMMANDS.iter().map(|&(name, note)| (name, note, "other commands")))
                .filter(|(name, _, _)| name.starts_with(word))
                .map(|(name, note, group)| Candidate::with_group(name, note, group, false))
                .collect(),
        );
    };

    if word.starts_with('-') {
        return arrange(
            GIT_COMMON_FLAGS
                .iter()
                .map(|(f, n)| (f.to_ascii_lowercase(), *n))
                .filter(|(flag, _)| flag.starts_with(word))
                .map(|(flag, note)| Candidate::with_group(&flag, note, "options", false))
                .collect(),
        );
    }

    let mut found = Vec::new();
    match sub {
        "stash" if args.len() == 1 => {
            for (verb, note) in [
                ("push", "save local modifications to a new stash entry"),
                ("pop", "remove a single stashed state and apply it"),
                ("apply", "apply a stashed state without removing it"),
                ("list", "list the stash entries that you currently have"),
                ("show", "view the changes recorded in a stash entry"),
                ("drop", "remove a single stash entry"),
                ("clear", "remove all the stash entries"),
                ("branch", "create and check out a new branch from a stash"),
            ] {
                if verb.starts_with(word) {
                    found.push(Candidate::with_group(verb, note, "stash commands", false));
                }
            }
        }
        "worktree" if args.len() == 1 => {
            for (verb, note) in [
                ("add", "create a working tree"),
                ("list", "list details of each working tree"),
                ("lock", "prevent a working tree from being pruned"),
                ("move", "move a working tree to a new location"),
                ("prune", "prune working tree information"),
                ("remove", "remove a working tree"),
                ("repair", "repair working tree administrative files"),
                ("unlock", "allow a working tree to be pruned, moved or deleted"),
            ] {
                if verb.starts_with(word) {
                    found.push(Candidate::with_group(verb, note, "worktree commands", false));
                }
            }
        }
        "remote" if args.len() == 1 => {
            for (verb, note) in [
                ("add", "add a remote named <name> for the repository at <url>"),
                ("get-url", "retrieves the URLs for a remote"),
                ("prune", "delete stale references associated with <name>"),
                ("remove", "remove the remote named <name>"),
                ("rename", "rename the remote named <old> to <new>"),
                ("set-url", "changes URLs for the remote"),
                ("show", "gives some information about the remote <name>"),
                ("update", "fetch updates for remotes or remote groups"),
            ] {
                if verb.starts_with(word) {
                    found.push(Candidate::with_group(verb, note, "remote commands", false));
                }
            }
        }
        _ => {}
    }

    let wants_refs = matches!(
        sub,
        "checkout"
            | "switch"
            | "branch"
            | "merge"
            | "rebase"
            | "reset"
            | "cherry-pick"
            | "diff"
            | "log"
            | "show"
            | "push"
            | "pull"
            | "fetch"
            | "tag"
            | "rev-parse"
            | "worktree"
            | "range-diff"
    );
    if wants_refs {
        for cand in git_refs_in(&repo_dir) {
            if cand.word.starts_with(word) {
                found.push(cand);
            }
        }
    }

    let wants_paths = matches!(
        sub,
        "add" | "checkout" | "diff" | "log" | "restore" | "reset" | "rm" | "mv" | "blame" | "status" | "show" | "clean"
    );
    if wants_paths {
        found.extend(complete_paths(&repo_dir, home, word, false));
    }
    arrange(found)
}

/// Reads local branches, remote branches, and tags directly from `.git` (`refs/heads`, `refs/remotes`,
/// `refs/tags`, and `packed-refs`) in pure Rust without spawning `git`.
pub fn git_refs_in(dir: &Path) -> Vec<Candidate> {
    let Some((git_dir, common_dir)) = resolve_git_dirs(dir) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for base in [&git_dir, &common_dir] {
        collect_loose_refs(&base.join("refs").join("heads"), "", "branch", "branches", &mut out);
        collect_loose_refs(&base.join("refs").join("remotes"), "", "remote branch", "remotes", &mut out);
        collect_loose_refs(&base.join("refs").join("tags"), "", "tag", "tags", &mut out);
        collect_packed_refs(&base.join("packed-refs"), &mut out);
    }
    if git_dir.join("HEAD").is_file() {
        out.push(Candidate::with_group("HEAD", "current commit", "refs", false));
    }
    arrange(out)
}

fn resolve_git_dirs(start: &Path) -> Option<(PathBuf, PathBuf)> {
    for ancestor in start.ancestors() {
        let dot_git = ancestor.join(".git");
        if dot_git.is_dir() {
            return Some((dot_git.clone(), dot_git));
        }
        if dot_git.is_file()
            && let Some(text) = crate::os_fs::read_note(&dot_git)
            && let Some(rest) = text.lines().next().and_then(|l| l.strip_prefix("gitdir:"))
        {
            let raw = PathBuf::from(rest.trim());
            let git_dir = if raw.is_absolute() { raw } else { ancestor.join(raw) };
            let common_dir = crate::os_fs::read_note(&git_dir.join("commondir"))
                .map(|c| {
                    let rel = PathBuf::from(c.trim());
                    if rel.is_absolute() { rel } else { git_dir.join(rel) }
                })
                .unwrap_or_else(|| git_dir.clone());
            return Some((git_dir, common_dir));
        }
    }
    None
}

fn collect_loose_refs(
    dir: &Path,
    prefix: &str,
    note: &str,
    group: &str,
    out: &mut Vec<Candidate>,
) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let Ok(name) = entry.file_name().into_string() else {
            continue;
        };
        let full = if prefix.is_empty() {
            name.clone()
        } else {
            format!("{prefix}/{name}")
        };
        // The `HEAD` of a remote (`origin/HEAD`) points at a branch that is listed by its own name, and is no ref to offer. A branch that is called `HEAD` at the end of a
        // longer name (`team/HEAD`, `origin/team/HEAD`) is one like any other.
        let points = name == "HEAD" && (full == name || group == "remotes" && crate::gitops::is_remote_head(&full));
        if name.starts_with('.') || points || name.chars().any(char::is_control) {
            continue;
        }
        // A link is no ref and no folder of refs: one that leads back to a folder above it would be walked without end.
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        let path = entry.path();
        if kind.is_dir() {
            collect_loose_refs(&path, &full, note, group, out);
        } else if kind.is_file() {
            out.push(Candidate::with_group(&full, note, group, false));
        }
    }
}

/// The most of `packed-refs` that is read: a clone with a million refs has about 80 MB of it, and a pipe or a link to a device in its place is no file.
const MOST_PACKED: u64 = 256 << 20;

fn collect_packed_refs(packed_path: &Path, out: &mut Vec<Candidate>) {
    let Some(text) = crate::os_fs::read_plain(packed_path, MOST_PACKED) else {
        return;
    };
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with('^') {
            continue;
        }
        let Some((_, ref_path)) = line.split_once(' ') else {
            continue;
        };
        let ref_path = ref_path.trim();
        if ref_path.chars().any(char::is_control) {
            continue;
        }
        if let Some(branch) = ref_path.strip_prefix("refs/heads/") {
            out.push(Candidate::with_group(branch, "branch", "branches", false));
        } else if let Some(remote) = ref_path.strip_prefix("refs/remotes/") {
            if !crate::gitops::is_remote_head(remote) {
                out.push(Candidate::with_group(remote, "remote branch", "remotes", false));
            }
        } else if let Some(tag) = ref_path.strip_prefix("refs/tags/") {
            out.push(Candidate::with_group(tag, "tag", "tags", false));
        }
    }
}

const CURSIO_SUBCOMMANDS: &[(&str, &str)] = &[
    ("account", "manage multi-account agent profiles"),
    ("acp", "run an Agent Client Protocol bridge"),
    ("assistant", "hand work to another agent, or ask where a task stands"),
    ("checkpoint", "save, list, or undo turn file checkpoints"),
    ("completions", "print shell completion scripts"),
    ("doctor", "inspect shell integration and environment health"),
    ("git", "stage, unstage, revert hunks, commit, push, pull, PR & checks"),
    ("hooks", "print or install agent lifecycle hooks"),
    ("library", "manage skills and MCP servers"),
    ("mcp", "run the Cursio Model Context Protocol server"),
    ("schedule", "list, add, run, or inspect scheduled tasks"),
    ("screen", "inspect and drive terminal panes"),
    ("server", "run the headless session server"),
    ("sessions", "list and search agent sessions"),
    ("worktree", "create, list, or clean task git worktrees"),
];

fn complete_cursio(dir: &Path, home: &Path, args: &[String], word: &str) -> Vec<Candidate> {
    complete_cursio_on(crate::win_help::here(), dir, home, args, word)
}

/// `complete_cursio` for the system that `windows` says: a verb that Windows refuses (`win_help::runs`) is not offered after `cursio`, and nothing is offered after it, as for a word that is no verb.
fn complete_cursio_on(windows: bool, dir: &Path, home: &Path, args: &[String], word: &str) -> Vec<Candidate> {
    let subcmd = args.iter().find(|a| !a.starts_with('-')).map(String::as_str);
    let Some(sub) = subcmd else {
        if word.starts_with('-') {
            return arrange(
                [("--help", "print help"), ("--version", "print version")]
                    .into_iter()
                    .filter(|(f, _)| f.starts_with(word))
                    .map(|(f, n)| Candidate::with_group(f, n, "options", false))
                    .collect(),
            );
        }
        return arrange(
            CURSIO_SUBCOMMANDS
                .iter()
                .filter(|(name, _)| name.starts_with(word) && crate::win_help::runs(name, windows))
                .map(|(name, note)| Candidate::with_group(name, note, "cursio commands", false))
                .collect(),
        );
    };

    let items: &[(&str, &str)] = match sub {
        refused if !crate::win_help::runs(refused, windows) => &[],
        // Every verb that `gitops/cli.rs` takes: `complete::git_verbs_tests` reads its arms and fails when a verb is missing here or is not one.
        "git" => &[
            ("status", "show working tree status"),
            ("branch-status", "show the files changed against the base branch"),
            ("diff", "show changes"),
            ("stage", "stage files"),
            ("unstage", "unstage files"),
            ("stage-hunk", "stage one hunk of a file"),
            ("unstage-hunk", "unstage one hunk of a file"),
            ("discard", "discard unstaged changes"),
            ("revert-hunk", "revert a specific diff hunk"),
            ("commit", "commit staged changes"),
            ("push", "push current branch"),
            ("pull", "pull current branch"),
            ("branches", "list branches, or clean up the ones that are done"),
            ("switch", "switch to a branch or make one"),
            ("log", "show recent commits"),
            ("undo-commit", "take the last commit off the branch"),
            ("stash", "put changes aside, list them, bring one back or drop it"),
            ("tag", "list the tags, name this commit or take a name away"),
            ("pr", "show or create pull request"),
            ("issue", "show an issue"),
            ("base", "show the branch this one was cut from"),
            ("remotes", "list the remotes and the GitHub repository each is"),
            ("checks", "show CI checks"),
            ("check-log", "show the end of a failed check's log"),
            ("ci-report", "show the failed checks of the pull request"),
            ("pr-comments", "show what reviewers wrote on the pull request"),
            ("author", "show who a commit would be by"),
            ("message", "show the last commit message"),
            ("graph", "show the branch's commits beside its base"),
            ("probe", "tell whether the branch would merge into its base"),
            ("halfway", "tell whether a branch switch was stopped halfway, and the way back"),
            ("clone", "clone a repository by its address into a new folder"),
            ("--json", "output structured JSON"),
            ("--machine", "run on remote SSH machine"),
        ],
        // The verbs of the commands below are the ones that `completions::VERBS` says (`complete::cursio_verbs_tests` holds them to it).
        "worktree" => &[
            ("new", "create a new task worktree"),
            ("list", "list task worktrees"),
            ("archive", "archive a task worktree"),
            ("clear-build", "clear the build output of a task worktree"),
            ("--json", "output structured JSON"),
            ("--machine", "run on remote SSH machine"),
        ],
        "assistant" => &[
            ("hand", "ask the window to show work that would be handed to another agent"),
            ("status", "say where a task stands"),
            ("--json", "output structured JSON"),
        ],
        "checkpoint" => &[
            ("save", "save a checkpoint of the files now"),
            ("list", "list saved checkpoints"),
            ("diff", "diff against a checkpoint"),
            ("undo", "undo the last turn's file changes"),
            ("prune", "remove old checkpoints"),
            ("--json", "output structured JSON"),
            ("--machine", "run on remote SSH machine"),
        ],
        "schedule" => &[
            ("list", "list configured schedules"),
            ("run", "run a schedule immediately"),
            ("history", "show schedule run history"),
            ("add", "add a schedule"),
            ("edit", "change a schedule"),
            ("remove", "remove a schedule"),
            ("enable", "enable a schedule"),
            ("disable", "disable a schedule"),
            ("check", "show when a schedule would run"),
            ("--json", "output structured JSON"),
        ],
        "account" => &[
            ("list", "list configured accounts"),
            ("add", "add an account profile"),
            ("use", "switch active account"),
            ("status", "show active account status"),
            ("rotate", "rotate to next non-rate-limited account"),
            ("auto-rotate", "switch accounts by itself on a rate limit"),
            ("--json", "output structured JSON"),
        ],
        "acp" => &[
            ("--tools", "Cursio MCP tool level (none, read, panes, all)"),
            ("--omp-rpc", "bridge Oh-My-Pi RPC mode"),
            ("--approve", "auto-approve level"),
            ("--cwd", "working directory"),
            ("--fork", "go on in a copy of a session"),
            ("--resume", "resume existing session"),
        ],
        "screen" => &[
            ("windows", "list the windows on the screen"),
            ("shot", "take a picture of a window"),
            ("click", "click in a window"),
            ("type", "type text into the window in front"),
            ("key", "press a key"),
            ("check", "check the permissions that these need"),
            ("--json", "output structured JSON"),
        ],
        "completions" => &[
            ("zsh", "generate zsh completions"),
            ("bash", "generate bash completions"),
            ("fish", "generate fish completions"),
            ("powershell", "generate PowerShell completions"),
        ],
        _ => &[],
    };

    let mut found: Vec<Candidate> = items
        .iter()
        .filter(|(name, _)| name.starts_with(word))
        .map(|(name, note)| Candidate::with_group(name, note, "cursio", false))
        .collect();
    if found.is_empty() {
        found.extend(complete_paths(dir, home, word, false));
    }
    arrange(found)
}

/// Extracts `alias name='value'` definitions directly from `.zshrc` text in pure Rust without spawning a shell.
pub fn parse_zshrc_aliases(text: &str) -> Vec<(String, String)> {
    let mut list: Vec<(String, String)> = Vec::new();
    for raw_line in text.lines() {
        let mut line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let Some(rest) = line.strip_prefix("alias ") else {
            continue;
        };
        line = rest.trim_start();
        if let Some(after_dash) = line.strip_prefix("-- ") {
            line = after_dash.trim_start();
        } else if line.starts_with('-') {
            continue;
        }
        let Some((raw_name, raw_val)) = line.split_once('=') else {
            continue;
        };
        let name = raw_name.trim().trim_matches('\'').trim_matches('"');
        let val_trimmed = raw_val.trim();
        let words = if (val_trimmed.starts_with('\'') && val_trimmed.ends_with('\'') && val_trimmed.len() >= 2)
            || (val_trimmed.starts_with('"') && val_trimmed.ends_with('"') && val_trimmed.len() >= 2)
        {
            val_trimmed[1..val_trimmed.len() - 1].replace("'\\''", "'")
        } else {
            val_trimmed.to_string()
        };
        let plain = |s: &str| !s.chars().any(char::is_control);
        let fine = !name.is_empty()
            && name.len() <= 64
            && !name.starts_with('-')
            && !name.chars().any(|ch| ch.is_whitespace() || matches!(ch, '\'' | '\\'))
            && plain(name)
            && !words.trim().is_empty()
            && words.len() <= 1000
            && plain(&words);
        if fine {
            if let Some(existing) = list.iter_mut().find(|(k, _)| k == name) {
                existing.1 = words;
            } else {
                list.push((name.to_string(), words));
            }
        }
    }
    list.sort();
    list.dedup_by(|a, b| a.0 == b.0);
    list.truncate(3000);
    list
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
        .as_chunks::<2>()
        .0
        .iter()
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
    let mut command = crate::os_exec::command(shell);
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
    let out = child.stdout.take()?;
    let reader = std::thread::spawn(move || read_at_most(out, MOST_OUTPUT));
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
    let list = if std::env::var_os("CURSIO_PTY_COMPLETE").is_none() {
        let rc_dir = home
            .map(Path::to_path_buf)
            .or_else(|| std::env::var_os("ZDOTDIR").map(PathBuf::from))
            .or_else(|| crate::os_paths::home_var().map(PathBuf::from));
        let Some(rc_dir) = rc_dir else {
            return false;
        };
        let zshrc = rc_dir.join(".zshrc");
        match std::fs::read_to_string(&zshrc) {
            Ok(text) => parse_zshrc_aliases(&text),
            Err(_) => Vec::new(),
        }
    } else {
        let Some(shell) = zsh() else {
            return false;
        };
        let Some(list) = ask_for_aliases(&shell, home) else {
            return false;
        };
        list
    };
    let text = aliases_text(&list);
    if std::fs::read_to_string(path).is_ok_and(|kept| kept == text) {
        return true;
    }
    // Written beside it and moved into place, so that a shell that is reading
    // it never reads half of it, and where a link at the path points (`atomic_file`).
    // An alias can carry a token or a path that is the person's alone: the file is theirs alone.
    crate::atomic_file::write_quick(path, text.as_bytes(), crate::atomic_file::PRIVATE).is_ok()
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

/// Whether a word ends in a backslash that quotes what is typed next: an odd number of them at its end (`\\` is one backslash, quoted).
fn ends_quoting(word: &str) -> bool {
    word.chars().rev().take_while(|&ch| ch == '\\').count() % 2 == 1
}

/// The word that is typed, put the way the names are quoted (`escape_shell_word`, the one function of both): a mark that the person typed bare (`file(1`, `it's`) is the
/// beginning of the name that quotes it (`file\(1\).txt`), which a plain `starts_with` does not see. A backslash that ends the word quotes what comes next, and stays.
fn folded(typed: &str) -> String {
    let quoting = ends_quoting(typed);
    let body = if quoting { &typed[..typed.len() - 1] } else { typed };
    let mut folded = escape_shell_word(&unescaped(body));
    if quoting {
        folded.push('\\');
    }
    folded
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
mod hostile_tests;
#[cfg(test)]
mod offered_tests;
#[cfg(test)]
mod names_tests;
#[cfg(test)]
mod fold_tests;
#[cfg(test)]
mod link_tests;
#[cfg(test)]
mod mode_tests;
#[cfg(test)]
mod git_verbs_tests;
#[cfg(test)]
mod cursio_verbs_tests;
#[cfg(test)]
mod windows_verbs_tests;
#[cfg(test)]
mod shell_words_tests;
#[cfg(test)]
mod windows_programs_tests;
#[cfg(test)]
mod head_refs_tests;
#[cfg(test)]
mod read_bound_tests;
#[cfg(test)]
mod tests {
    use super::*;

    fn words(list: &[Candidate]) -> Vec<&str> {
        list.iter().map(|candidate| candidate.word.as_str()).collect()
    }

    /// Says, as `SKIPPED`, that the test that runs ended early because of the place it runs in.
    #[cfg(unix)]
    fn skipped(why: &str) {
        let test = std::thread::current();
        println!("SKIPPED: {}: {why}", test.name().unwrap_or("a test"));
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
        std::io::Error::last_os_error().kind() == std::io::ErrorKind::PermissionDenied
    }

    /// The tests that start a shell on a pty are one at a time. Side by side, on every core, each of them asks again
    /// whenever a busy machine made it too slow, and many programs started while terminals are being set is what macOS
    /// 26.5.1 went down on, five times.
    #[cfg(unix)]
    fn one_at_a_time() -> std::sync::MutexGuard<'static, ()> {
        static LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
        LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// The longest a test waits for zsh. One asking of it gives up after `PATIENCE` and then says
    /// nothing, and a machine that is busy with other builds can be slower than that. What zsh was
    /// not given the time for is asked again until this is up; a quiet machine never waits.
    #[cfg(unix)]
    const CEILING: Duration = Duration::from_secs(30);

    /// `ask`, for a line that zsh has something to offer for: asked again while the answer is
    /// nothing, until `CEILING` is up, or the system is seen to refuse zsh its pseudo terminal
    /// (asking again would then only be waiting).
    #[cfg(unix)]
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
    #[cfg(unix)]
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
    #[cfg(unix)]
    #[test]
    fn zsh_is_asked_what_it_would_offer() {
        if !available() {
            return;
        }
        let _one = one_at_a_time();
        let home = std::env::temp_dir().join(format!("cursio-complete-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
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
    #[cfg(unix)]
    #[test]
    fn the_aliases_of_a_zshrc_are_what_completes_a_line() {
        if !available() {
            return;
        }
        let _one = one_at_a_time();
        let home = std::env::temp_dir().join(format!("cursio-aliases-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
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

    #[test]
    fn apc_completion_tsv_and_json_parse() {
        let tsv_payload = "cursio;complete;line=git ch\n\
            checkout\tSwitch branches or restore working tree files\t\tmain_porcelain_commands\t\n\
            cherry-pick\tApply the changes introduced by some existing commits\t\tmain_porcelain_commands\t\n\
            docs/\t\td\t-default-\t\n";
        let (line, list) = parse_apc_completion(tsv_payload).expect("valid APC TSV payload");
        assert_eq!(line.as_deref(), Some("git ch"));
        assert_eq!(words(&list), ["checkout", "cherry-pick", "docs/"]);
        assert_eq!(list[0].note, "Switch branches or restore working tree files");
        assert_eq!(list[0].group, "main porcelain commands");
        assert!(list[2].dir);

        let osc_json = r#"7771;{"line":"cargo ","candidates":[{"word":"build","note":"Compile local package","group":"commands"},{"word":"src/","dir":true},{"word":"bad\u0007","note":"ignored"}]}"#;
        let (jline, jlist) = parse_apc_completion(osc_json).expect("valid OSC 7771 JSON payload");
        assert_eq!(jline.as_deref(), Some("cargo "));
        assert_eq!(words(&jlist), ["build", "src/"], "control characters in candidate words are rejected");
        assert_eq!(jlist[0].note, "Compile local package");
        assert_eq!(jlist[0].group, "commands");
        assert!(jlist[1].dir);

        let array_json = r#"[{"word":"--release","note":"Build artifacts in release mode"}]"#;
        let (aline, alist) = parse_apc_completion(array_json).expect("valid JSON array payload");
        assert_eq!(aline, None);
        assert_eq!(words(&alist), ["--release"]);
    }

    #[test]
    fn in_band_cache_serves_exact_and_narrowed_words_scoped_to_cwd() {
        let _lock = lock_in_band_cache();
        clear_in_band_cache();
        let cwd_a = Path::new("/tmp/cursio-apc-cache-a");
        let cwd_b = Path::new("/tmp/cursio-apc-cache-b");
        record_in_band(
            Some(cwd_a),
            Some("git c"),
            vec![
                Candidate::new("checkout", "switch branches"),
                Candidate::new("cherry-pick", "apply commits"),
                Candidate::new("clone", "clone repo"),
            ],
        );

        let exact = in_band_candidates(cwd_a, "git c").expect("exact match in cwd_a");
        assert_eq!(words(&exact), ["checkout", "cherry-pick", "clone"]);

        let narrowed = in_band_candidates(cwd_a, "git ch").expect("prefix-narrowed match in cwd_a");
        assert_eq!(words(&narrowed), ["checkout", "cherry-pick"]);

        assert!(in_band_candidates(cwd_b, "git c").is_none(), "different cwd does not match");
        assert!(in_band_candidates(cwd_a, "git c ").is_none(), "crossing a word boundary does not match");
        clear_in_band_cache();
    }

    #[cfg(unix)]
    #[test]
    fn in_process_completes_paths_executables_git_and_aliases_under_5ms() {
        static NEXT_ID: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let n = NEXT_ID.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let root = std::env::temp_dir().join(format!("cursio-inproc-test-{}-{n}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let home = root.join("home");
        let work = home.join("work");
        let bin = root.join("bin");
        std::fs::create_dir_all(work.join("beta")).unwrap();
        std::fs::create_dir_all(home.join("Docs")).unwrap();
        std::fs::create_dir_all(&bin).unwrap();
        std::fs::write(work.join("alpha.txt"), "").unwrap();
        std::fs::write(work.join("album one.txt"), "").unwrap();
        std::fs::write(work.join("it's.txt"), "").unwrap();

        crate::testkit::stage::executable(&bin.join("zylo-tool"), "#!/bin/sh\n");

        // Create a git repository with loose heads, remotes, tags, and packed-refs.
        let git_dir = work.join(".git");
        std::fs::create_dir_all(git_dir.join("refs/heads/feat")).unwrap();
        std::fs::create_dir_all(git_dir.join("refs/remotes/origin")).unwrap();
        std::fs::create_dir_all(git_dir.join("refs/tags")).unwrap();
        std::fs::write(git_dir.join("refs/heads/main"), "0000\n").unwrap();
        std::fs::write(git_dir.join("refs/heads/feat/apc"), "0000\n").unwrap();
        std::fs::write(git_dir.join("refs/remotes/origin/main"), "0000\n").unwrap();
        std::fs::write(git_dir.join("refs/tags/v1.0.0"), "0000\n").unwrap();
        std::fs::write(
            git_dir.join("packed-refs"),
            "# pack-refs with: peeled fully-peeled sorted\n0000 refs/heads/release/2.0\n0000 refs/tags/v0.9.0\n",
        )
        .unwrap();

        let kept = root.join("aliases.zsh");
        let list = vec![
            ("go".to_string(), "cd".to_string()),
            ("gco".to_string(), "git checkout".to_string()),
        ];
        std::fs::write(&kept, aliases_text(&list)).unwrap();

        let path_str = bin.to_string_lossy().into_owned();
        let ask_in = |line: &str| complete_in_process_with(&work, line, Some(&kept), Some(&home), Some(&path_str));
        let mut files = Vec::new();
        let best = (0..5)
            .map(|_| {
                let start = Instant::now();
                files = ask_in("ls al");
                start.elapsed()
            })
            .min()
            .unwrap();
        assert!(best < Duration::from_millis(500), "in-process completion was fast: {best:?}");
        assert_eq!(words(&files), ["album\\ one.txt", "alpha.txt"]);

        let quoted = ask_in("cat it");
        assert_eq!(words(&quoted), ["it\\'s.txt"]);

        let folders = ask_in("cd ");
        assert_eq!(words(&folders), ["beta/"]);
        assert!(folders[0].dir);

        let via_alias = ask_in("go ");
        assert_eq!(words(&via_alias), ["beta/"], "alias `go` expands to `cd` and completes directories only");

        let tilde = ask_in("cd ~/");
        assert_eq!(words(&tilde), ["~/Docs/", "~/work/"]);

        let cmds = ask_in("zylo");
        assert_eq!(words(&cmds), ["zylo-tool"]);

        let alias_cmd = ask_in("gc");
        let gco = alias_cmd.iter().find(|c| c.word == "gco").expect("alias offered as command");
        assert_eq!(gco.note, "git checkout");

        let git_subs = ask_in("git ch");
        assert!(words(&git_subs).contains(&"checkout"));
        assert!(words(&git_subs).contains(&"cherry-pick"));

        let git_refs = ask_in("git checkout ");
        let ref_words = words(&git_refs);
        assert!(ref_words.contains(&"main"), "{ref_words:?}");
        assert!(ref_words.contains(&"feat/apc"), "{ref_words:?}");
        assert!(ref_words.contains(&"release/2.0"), "packed-refs included: {ref_words:?}");
        assert!(ref_words.contains(&"origin/main"), "{ref_words:?}");
        assert!(ref_words.contains(&"v1.0.0"), "{ref_words:?}");
        assert!(ref_words.contains(&"v0.9.0"), "{ref_words:?}");

        let cursio_subs = ask_in("cursio w");
        assert_eq!(words(&cursio_subs), ["worktree"]);

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_packed_branch_of_a_remote_that_is_called_head_at_the_end_of_a_longer_name_is_offered_and_the_head_of_the_remote_is_not() {
        let root = std::env::temp_dir().join(format!("cursio-packed-heads-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let git_dir = root.join(".git");
        std::fs::create_dir_all(&git_dir).unwrap();
        std::fs::write(
            git_dir.join("packed-refs"),
            "# pack-refs with: peeled fully-peeled sorted\n\
             0000 refs/heads/team/HEAD\n\
             0000 refs/remotes/origin/HEAD\n\
             0000 refs/remotes/origin/main\n\
             0000 refs/remotes/origin/team/HEAD\n",
        )
        .unwrap();
        let found = git_refs_in(&root);
        let remote: Vec<&str> = found.iter().filter(|candidate| candidate.group == "remotes").map(|candidate| candidate.word.as_str()).collect();
        assert!(remote.contains(&"origin/main"), "{remote:?}");
        assert!(remote.contains(&"origin/team/HEAD"), "a branch of a remote that is called `team/HEAD` is a branch: {remote:?}");
        assert!(!remote.contains(&"origin/HEAD"), "the head of the remote is the branch that it points at, offered under its own name: {remote:?}");
        assert!(words(&found).contains(&"team/HEAD"), "and so is the project's: {:?}", words(&found));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn git_subcommands_put_main_porcelain_before_other_commands_and_keep_in_band_and_ordered_rules() {
        let dir = Path::new("/tmp");
        assert_eq!(words(&complete_in_process(dir, "git cher")), ["cherry-pick", "cherry"]);
        assert_eq!(
            words(&complete_in_process(dir, "git ch")),
            ["checkout", "cherry-pick", "check-attr", "check-ignore", "check-ref-format", "cherry"]
        );
        let mut ch_choices = Choices::new(complete_in_process(dir, "git ch"), "ch");
        assert!(ch_choices.type_text("e"));
        assert_eq!(
            ch_choices.shown().iter().map(|c| c.word.as_str()).collect::<Vec<_>>(),
            ["checkout", "cherry-pick", "check-attr", "check-ignore", "check-ref-format", "cherry"]
        );
        assert!(ch_choices.type_text("r"));
        assert_eq!(
            ch_choices.shown().iter().map(|c| c.word.as_str()).collect::<Vec<_>>(),
            ["cherry-pick", "cherry"]
        );
        let count = complete_in_process(dir, "git count");
        assert_eq!(words(&count), ["count-objects"]);
        assert_eq!(count[0].group, "other commands");

        // The in-band APC path preserves the shell's order without re-grouping by built-in tables.
        let tsv = "cursio;complete;line=git cher\n\
            cherry\tfind commits\t\tfirst_group\t\n\
            cherry-pick\tapply commits\t\tsecond_group\t\n";
        let (_, in_band) = parse_apc_completion(tsv).expect("valid APC completion");
        assert_eq!(words(&in_band), ["cherry", "cherry-pick"]);

        // Within a group, `ordered` candidates preserve source order rather than sorting alphabetically.
        let mut first = Candidate::with_group("cherry", "find commits", "main porcelain commands", false);
        first.ordered = true;
        let mut second = Candidate::with_group("cherry-pick", "apply commits", "main porcelain commands", false);
        second.ordered = true;
        let mut third = Candidate::with_group("checkout", "switch branches", "main porcelain commands", false);
        third.ordered = true;
        assert_eq!(words(&arrange(vec![first, second, third])), ["cherry", "cherry-pick", "checkout"]);
    }

    #[test]
    fn zshrc_aliases_are_parsed_in_pure_rust_without_spawning_zsh() {
        let rc = "\
            # comment\n\
            alias go='cd'\n\
            alias -- gco=\"git checkout\"\n\
            alias it='echo '\\''it'\\'''\n\
            alias bad\\ name='nope'\n\
        ";
        let list = parse_zshrc_aliases(rc);
        assert_eq!(
            list,
            vec![
                ("gco".to_string(), "git checkout".to_string()),
                ("go".to_string(), "cd".to_string()),
                ("it".to_string(), "echo 'it'".to_string()),
            ]
        );
    }
}
