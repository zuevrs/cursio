//! The commands that were run in a shell before, read from the file the shell
//! keeps them in, so that they can be searched and put on the command line
//! again.
//!
//! Nothing is installed in the shell for this: its own file is read, as `fc`
//! or `history` would. A shell writes that file when it ends, unless it is told
//! to write each command as it is run, which is why Cursio starts zsh that way
//! (see `pty`); bash and fish do what they are set to do.

use std::borrow::Cow;
use std::collections::HashMap;
use std::ffi::OsString;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime};

use crate::server::threads;

/// The shells whose history files are read.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    Zsh,
    Bash,
    Fish,
    /// PowerShell, Windows' own or PowerShell 7: PSReadLine keeps its commands (`ConsoleHost_history.txt`).
    PowerShell,
}

impl Kind {
    /// From the name of a program, as it is in a process list or in `$SHELL`:
    /// `zsh`, `-zsh` (a login shell), `/bin/zsh`.
    pub fn of(program: &str) -> Option<Kind> {
        let name = program.trim().trim_start_matches('-');
        // On Windows the shell is `C:\Program Files\Git\bin\bash.exe`: the last part of a place that either slash cuts, with no ending.
        let last = crate::os_paths::last_part(name);
        // Windows tells names apart by their letters and not by their case, the ending too (`PWSH.EXE` is `pwsh`), as `procinfo::is_shell` says of the shells that are its own.
        let lowered;
        let last = if cfg!(windows) {
            let stem = match last.len().checked_sub(".exe".len()) {
                Some(at) if last.is_char_boundary(at) && last[at..].eq_ignore_ascii_case(".exe") => &last[..at],
                _ => last,
            };
            lowered = stem.to_ascii_lowercase();
            lowered.as_str()
        } else {
            last
        };
        match last {
            "zsh" => Some(Kind::Zsh),
            // The system's `sh` is bash on a Mac, and keeps its commands there.
            "bash" | "sh" => Some(Kind::Bash),
            "fish" => Some(Kind::Fish),
            "powershell" | "pwsh" => Some(Kind::PowerShell),
            _ => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Kind::Zsh => "zsh",
            Kind::Bash => "bash",
            Kind::Fish => "fish",
            Kind::PowerShell => "powershell",
        }
    }
}

/// What decides where the files are.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Env {
    pub home: Option<PathBuf>,
    /// Where zsh looks for its files instead of `home`.
    pub zdotdir: Option<PathBuf>,
    /// Where fish keeps its data instead of `home/.local/share`.
    pub data_home: Option<PathBuf>,
    /// The other places that the files of a shell are moved to by the
    /// freedesktop names (a startup file says `$XDG_STATE_HOME/zsh/history`).
    pub state_home: Option<PathBuf>,
    pub cache_home: Option<PathBuf>,
    pub config_home: Option<PathBuf>,
    /// Where Windows keeps what goes with the account (`%APPDATA%`): PowerShell's history is under it, and there is no `HOME` to find it by.
    pub appdata: Option<PathBuf>,
}

impl Env {
    pub fn current() -> Env {
        // The home is what the system's own function says (`USERPROFILE` on Windows, `HOME` elsewhere), and `APPDATA` is only there on Windows.
        Env::read(&|name| std::env::var_os(name), crate::os_paths::home_var())
    }

    /// The same from other variables: `var` says what one of them is, and `home` is the person's home as the system gives it. A variable that is
    /// empty is no folder.
    pub fn read(var: &dyn Fn(&str) -> Option<OsString>, home: Option<OsString>) -> Env {
        let folder = |value: Option<OsString>| value.filter(|value| !value.is_empty()).map(PathBuf::from);
        let named = |name: &str| folder(var(name));
        Env {
            home: folder(home),
            zdotdir: named("ZDOTDIR"),
            data_home: named("XDG_DATA_HOME"),
            state_home: named("XDG_STATE_HOME"),
            cache_home: named("XDG_CACHE_HOME"),
            config_home: named("XDG_CONFIG_HOME"),
            appdata: named("APPDATA"),
        }
    }

    /// What a variable that a startup file may use is, when it is one of the
    /// few that are known.
    fn variable(&self, name: &str) -> Option<String> {
        let path = match name {
            "HOME" => self.home.as_ref(),
            "ZDOTDIR" => self.zdotdir.as_ref(),
            "XDG_DATA_HOME" => self.data_home.as_ref(),
            "XDG_STATE_HOME" => self.state_home.as_ref(),
            "XDG_CACHE_HOME" => self.cache_home.as_ref(),
            "XDG_CONFIG_HOME" => self.config_home.as_ref(),
            _ => None,
        };
        path.and_then(|path| path.to_str()).map(str::to_string)
    }
}

/// The file the shell of this kind writes its commands to, where the shell
/// puts it unless it was told elsewhere.
pub fn file_for(kind: Kind, env: &Env) -> Option<PathBuf> {
    Some(match kind {
        Kind::Zsh => env.zdotdir.as_ref().or(env.home.as_ref())?.join(".zsh_history"),
        Kind::Bash => env.home.as_ref()?.join(".bash_history"),
        Kind::Fish => env
            .data_home
            .clone()
            .or_else(|| env.home.as_ref().map(|home| home.join(".local").join("share")))?
            .join("fish").join("fish_history"),
        // PSReadLine on Windows keeps it under `%APPDATA%`, for both PowerShells and with no home needed; on any other system it is under the data
        // folder, as PowerShell 7 puts its files.
        Kind::PowerShell => match &env.appdata {
            Some(appdata) => appdata.join("Microsoft").join("Windows").join("PowerShell").join("PSReadLine").join("ConsoleHost_history.txt"),
            None => env
                .data_home
                .clone()
                .or_else(|| env.home.as_ref().map(|home| home.join(".local").join("share")))?
                .join("powershell").join("PSReadLine").join("ConsoleHost_history.txt"),
        },
    })
}

/// Where the history of a shell is, and how that is known.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Origin {
    /// The user named the file, in the settings.
    Named,
    /// A startup file of the shell says so: `HISTFILE=...`. This is the file.
    Startup(PathBuf),
    /// Where the shell puts it when nothing says otherwise.
    Usual,
}

/// The file the commands of a shell are read from: the one the user named,
/// else the one that the startup files of the shell say, else where the shell
/// puts it.
pub fn locate(kind: Kind, env: &Env, named: &str) -> Option<(PathBuf, Origin)> {
    let named = named.trim();
    if !named.is_empty()
        && let Some(path) = expand(named, env)
    {
        let path = PathBuf::from(path);
        let path = if path.is_absolute() { path } else { env.home.as_ref()?.join(path) };
        return Some((path, Origin::Named));
    }
    if let Some((path, from)) = declared(kind, env) {
        return Some((path, Origin::Startup(from)));
    }
    file_for(kind, env).map(|path| (path, Origin::Usual))
}

/// How much of a startup file is looked through.
const STARTUP_HEAD: u64 = 256 << 10;

/// Where the startup files of a shell say that its history is, and which of
/// them says so. Only a plain line is believed (`HISTFILE=~/.cache/zsh/h`,
/// `export HISTFILE="$XDG_STATE_HOME/zsh/history"`); a path that something is
/// run to make is not guessed at. When several say, the one read last wins, as
/// it does in the shell. fish has no such variable.
pub fn declared(kind: Kind, env: &Env) -> Option<(PathBuf, PathBuf)> {
    let mut files: Vec<PathBuf> = Vec::new();
    match kind {
        Kind::Zsh => {
            let home = env.home.as_ref();
            // The one in the home folder is read even when ZDOTDIR says where
            // the others are.
            if let (Some(dir), Some(home)) = (&env.zdotdir, home)
                && dir != home
            {
                files.push(home.join(".zshenv"));
            }
            let dir = env.zdotdir.as_ref().or(home)?;
            files.extend([".zshenv", ".zprofile", ".zshrc", ".zlogin"].map(|name| dir.join(name)));
        }
        Kind::Bash => {
            let home = env.home.as_ref()?;
            files.extend([".bash_profile", ".bash_login", ".profile", ".bashrc"].map(|name| home.join(name)));
        }
        Kind::Fish => return None,
        // `Set-PSReadLineOption -HistorySavePath` is a line of a profile, and a profile is a program: it is not read.
        Kind::PowerShell => return None,
    }
    let mut found = None;
    for file in files {
        let Ok(handle) = std::fs::File::open(&file) else {
            continue;
        };
        let mut bytes = Vec::new();
        if handle.take(STARTUP_HEAD).read_to_end(&mut bytes).is_err() {
            continue;
        }
        for line in String::from_utf8_lossy(&bytes).lines() {
            if let Some(path) = assigned(line, env) {
                found = Some((path, file.clone()));
            }
        }
    }
    found
}

/// The path that a line of a startup file gives `HISTFILE`, when it does and
/// the path can be told without running anything.
fn assigned(line: &str, env: &Env) -> Option<PathBuf> {
    let mut rest = line.trim_start();
    for word in ["export ", "typeset -x ", "declare -x ", "typeset ", "declare ", "readonly "] {
        if let Some(after) = rest.strip_prefix(word) {
            rest = after.trim_start();
            break;
        }
    }
    let value = word_of(rest.strip_prefix("HISTFILE=")?)?;
    if value.contains("$(") || value.contains('`') {
        return None;
    }
    let path = PathBuf::from(expand(&value, env)?);
    path.is_absolute().then_some(path)
}

/// The first word of what follows an `=`: what is between quotes, or what
/// goes up to a space or a `;`.
fn word_of(text: &str) -> Option<String> {
    let word = match text.chars().next()? {
        quote @ ('"' | '\'') => {
            let inner = &text[1..];
            inner[..inner.find(quote)?].to_string()
        }
        _ => text
            .split(|ch: char| ch.is_whitespace() || matches!(ch, ';' | '&' | '|' | '#'))
            .next()?
            .to_string(),
    };
    (!word.is_empty()).then_some(word)
}

/// A path with its `~` and the variables that are known put in. Anything else
/// in it, and it cannot be told.
fn expand(text: &str, env: &Env) -> Option<String> {
    let mut out = String::new();
    let mut rest = text;
    if let Some(after) = rest.strip_prefix('~') {
        // The slash that parts the names of a place on this system: on Windows a person types `~\history.txt` as well (`os_paths::tilde_below`).
        if !(after.is_empty() || after.starts_with(crate::os_paths::separators())) {
            // `~someone` is somebody else's.
            return None;
        }
        out.push_str(env.variable("HOME")?.as_str());
        rest = after;
    }
    while let Some(at) = rest.find('$') {
        out.push_str(&rest[..at]);
        rest = &rest[at + 1..];
        let (name, fallback, after) = if let Some(inner) = rest.strip_prefix('{') {
            let end = inner.find('}')?;
            let (name, fallback) = match inner[..end].split_once(":-") {
                Some((name, fallback)) => (name, Some(fallback)),
                None => (&inner[..end], None),
            };
            (name, fallback, &inner[end + 1..])
        } else {
            let end = rest
                .find(|ch: char| !(ch.is_ascii_alphanumeric() || ch == '_'))
                .unwrap_or(rest.len());
            (&rest[..end], None, &rest[end..])
        };
        if name.is_empty() {
            return None;
        }
        match (env.variable(name), fallback) {
            (Some(value), _) => out.push_str(&value),
            (None, Some(fallback)) => out.push_str(&expand(fallback, env)?),
            (None, None) => return None,
        }
        rest = after;
    }
    out.push_str(rest);
    Some(out)
}

/// How much of the end of a file is read: the commands of years are not
/// wanted, and the file of someone who never clears it may be large.
const TAIL: u64 = 4 << 20;
/// How many different commands are kept.
const KEEP: usize = 5000;
/// A command longer than this is a paste of something else, not one to be
/// found again by a few letters.
const LONGEST: usize = 600;

/// How many times each command is in what was read of a shell's file.
pub type Counts = HashMap<String, u32>;

/// The commands in the file of a shell, the latest first, each one once.
pub fn load(kind: Kind, path: &Path) -> std::io::Result<Vec<String>> {
    load_counted(kind, path).map(|(commands, _)| commands)
}

/// The same, and how often each of them was run in all that was read: the line that is run every day is not the one that
/// happened to be run last, and a suggestion is chosen by the first.
pub fn load_counted(kind: Kind, path: &Path) -> std::io::Result<(Vec<String>, Counts)> {
    let mut file = open_regular(path)?;
    let length = file.metadata()?.len();
    let mut bytes = Vec::with_capacity(length.min(TAIL) as usize);
    if length > TAIL {
        file.seek(SeekFrom::Start(length - TAIL))?;
        file.take(TAIL).read_to_end(&mut bytes)?;
        // The first line is probably cut: it is not trusted.
        if let Some(at) = bytes.iter().position(|&byte| byte == b'\n') {
            bytes.drain(..=at);
        }
    } else {
        file.read_to_end(&mut bytes)?;
    }
    Ok(counted_of(kind, &bytes))
}

/// The file of a shell's history, when it is a file. A pipe that nobody writes to is not waited for (opening one blocks for ever, and the
/// one search asks on the thread that draws), and a device that has no end (`/dev/zero`) is not read to it: each is told in words.
fn open_regular(path: &Path) -> std::io::Result<std::fs::File> {
    use crate::os_fs::OpenOptionsExt as _;
    let file = match std::fs::OpenOptions::new().read(true).custom_flags(crate::os_fs::O_NONBLOCK).open(path) {
        // A Windows answers a folder with `access denied` and nothing else, which sends the person looking for a permission that is not missing
        // (`io_words::why_at`): where the path is a folder that is what is told, as a Unix tells it below.
        Err(error) if cfg!(windows) && error.kind() == std::io::ErrorKind::PermissionDenied && path.is_dir() => return Err(std::io::ErrorKind::IsADirectory.into()),
        opened => opened?,
    };
    let kind = file.metadata()?.file_type();
    if kind.is_dir() {
        return Err(std::io::ErrorKind::IsADirectory.into());
    }
    if !kind.is_file() {
        return Err(std::io::Error::new(std::io::ErrorKind::InvalidInput, "it is not an ordinary file"));
    }
    Ok(file)
}

/// The commands of what was read of a shell's file, the latest first, each once (`KEEP` of them at the most), and how many times each was run in
/// all that was read. The lines are taken from the end, one at a time, and what is held is the commands that are kept and a number for each: 4 MiB
/// can be two million lines of one letter, and a list of a string for each of them was 110 MB at once (b1591).
fn counted_of(kind: Kind, bytes: &[u8]) -> (Vec<String>, Counts) {
    let text = text_of(kind, bytes);
    let mut kept: Vec<String> = Vec::new();
    let mut counts = Counts::new();
    for command in newest_first(kind, &text) {
        if let Some(times) = counts.get_mut(&*command) {
            *times = times.saturating_add(1);
        } else if kept.len() < KEEP {
            let command = command.into_owned();
            counts.insert(command.clone(), 1);
            kept.push(command);
        }
    }
    (kept, counts)
}

/// What a shell's file says, as text: zsh's own bytes put back, the mark of its encoding that a file of PowerShell's may begin with taken off, and
/// a byte that is no letter the replacement letter.
fn text_of(kind: Kind, bytes: &[u8]) -> Cow<'_, str> {
    match kind {
        Kind::Zsh => Cow::Owned(match String::from_utf8(unmetafy(bytes)) {
            Ok(text) => text,
            Err(bad) => String::from_utf8_lossy(bad.as_bytes()).into_owned(),
        }),
        Kind::Bash | Kind::Fish => String::from_utf8_lossy(bytes),
        Kind::PowerShell => String::from_utf8_lossy(bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(bytes)),
    }
}

/// The commands of `text`, the latest first, as they are told to be (no blanks round one, none that is nothing to look for): what `parse` says,
/// from the end, and with no list of them made. A command of more than one line is left out with all its lines (zsh and PowerShell): a line is no
/// command where the line before it goes on, or where it goes on itself.
fn newest_first(kind: Kind, text: &str) -> Box<dyn Iterator<Item = Cow<'_, str>> + '_> {
    let lines = text.lines().rev();
    let commands: Box<dyn Iterator<Item = Cow<'_, str>> + '_> = match kind {
        Kind::Zsh => {
            let mut lines = lines.peekable();
            Box::new(std::iter::from_fn(move || {
                loop {
                    let line = lines.next()?;
                    // `: 1700000000:0;command`, when the history has times.
                    let command = extended(line).unwrap_or(line);
                    // A blank line is no command, and it is let go of here, with no string made of it: 4 MiB of newlines is four million of them.
                    if continues(command) || lines.peek().is_some_and(|before| continues(before)) || command.trim().is_empty() {
                        continue;
                    }
                    return Some(Cow::Borrowed(command));
                }
            }))
        }
        Kind::Bash => Box::new(
            lines
                // `#1700000000`, which a bash set to keep times writes before each command.
                .filter(|line| {
                    let stamp = line.len() >= 10 && line.starts_with('#') && line[1..].bytes().all(|byte| byte.is_ascii_digit());
                    !(stamp || line.trim().is_empty())
                })
                .map(Cow::Borrowed),
        ),
        Kind::Fish => Box::new(lines.filter_map(|line| line.strip_prefix("- cmd: ")).filter_map(unescape_fish).map(Cow::Owned)),
        // PSReadLine writes one command to a line, and a command of more than one line with a backtick at the end of each of its lines but the last
        // (so one that ends in a backtick because the file does is left out too). `lines` takes the line ends of any system.
        Kind::PowerShell => {
            let mut lines = lines.peekable();
            Box::new(std::iter::from_fn(move || {
                loop {
                    let line = lines.next()?;
                    // A blank line is let go of here as in zsh's, with no string made of it.
                    if line.ends_with('`') || lines.peek().is_some_and(|before| before.ends_with('`')) || line.trim().is_empty() {
                        continue;
                    }
                    return Some(Cow::Borrowed(line));
                }
            }))
        }
    };
    Box::new(commands.map(trimmed).filter(|command| worth_looking_for(command)))
}

/// A command with no blanks round it, and no new string where there was none to cut.
fn trimmed(command: Cow<'_, str>) -> Cow<'_, str> {
    match command {
        Cow::Borrowed(command) => Cow::Borrowed(command.trim()),
        Cow::Owned(command) if command.trim().len() == command.len() => Cow::Owned(command),
        Cow::Owned(command) => Cow::Owned(command.trim().to_string()),
    }
}

/// The commands of a file as the shell wrote it, the oldest first, and as
/// often as they were run. A command of more than one line is left out: put
/// on a command line it could not be told from being run. Tests only: what is
/// read of a file goes through `counted_of`, which holds no list of them all.
#[cfg(test)]
pub fn parse(kind: Kind, bytes: &[u8]) -> Vec<String> {
    let text = text_of(kind, bytes);
    let mut commands: Vec<String> = newest_first(kind, &text).map(Cow::into_owned).collect();
    commands.reverse();
    commands
}

/// zsh writes the bytes that mean something to it (those from 0x83 to 0xa2,
/// which are the second bytes of most Cyrillic letters) as a marker and the
/// byte changed: they are put back.
fn unmetafy(bytes: &[u8]) -> Vec<u8> {
    const META: u8 = 0x83;
    let mut out = Vec::with_capacity(bytes.len());
    let mut bytes = bytes.iter().copied();
    while let Some(byte) = bytes.next() {
        if byte == META {
            if let Some(next) = bytes.next() {
                out.push(next ^ 32);
            }
        } else {
            out.push(byte);
        }
    }
    out
}

/// Whether a line ends in a backslash that is not itself escaped.
fn continues(line: &str) -> bool {
    (line.len() - line.trim_end_matches('\\').len()) % 2 == 1
}

/// The command of a line of the form `: <time>:<seconds>;<command>`.
fn extended(line: &str) -> Option<&str> {
    let rest = line.strip_prefix(": ")?;
    let (stamp, command) = rest.split_once(';')?;
    let (time, seconds) = stamp.split_once(':')?;
    let digits = |text: &str| !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit());
    (digits(time) && digits(seconds)).then_some(command)
}

/// fish writes a backslash as two and a line break as `\n`. A command with a
/// line break in it is not given.
fn unescape_fish(text: &str) -> Option<String> {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars();
    while let Some(ch) = chars.next() {
        if ch != '\\' {
            out.push(ch);
            continue;
        }
        match chars.next() {
            Some('\\') => out.push('\\'),
            Some('n') => return None,
            Some(other) => {
                out.push('\\');
                out.push(other);
            }
            None => out.push('\\'),
        }
    }
    Some(out)
}

/// Whether a command (with no blanks round it) is one to look for: not empty, not a paste of a page, not one that only
/// leaves, and not the line that the window itself typed to start a Thread (`is_own_launch`). The commands that Cursio keeps of its own (`typeahead::Log`) are held to the same.
pub fn worth_looking_for(command: &str) -> bool {
    !command.is_empty() && command.chars().count() <= LONGEST && !matches!(command, "exit" | "logout" | "clear") && !is_own_launch(command)
}

/// Whether a line is the one that Cursio typed into a pane's shell to start an agent's Thread (`"$CURSIO_BIN" acp --name ... -- ...`, `$CURSIO_BIN` being the program that is Cursio itself).
/// The shell keeps it in its history file as it keeps anything that is typed, but it is the window's own and no command that a person ran, so the list of what was run and the suggestions leave it out.
pub fn is_own_launch(command: &str) -> bool {
    let command = command.trim_start();
    ["\"$CURSIO_BIN\"", "$CURSIO_BIN"].iter().any(|head| command.strip_prefix(head).is_some_and(|rest| rest.starts_with(char::is_whitespace)))
}

/// The commands newest first, each only as it was last run. Tests only: `counted_of` does it while it reads.
#[cfg(test)]
pub fn latest_first(commands: Vec<String>) -> Vec<String> {
    let mut seen = std::collections::HashSet::new();
    let mut out = Vec::new();
    for command in commands.into_iter().rev() {
        if seen.insert(command.clone()) {
            out.push(command);
            if out.len() == KEEP {
                break;
            }
        }
    }
    out
}

/// A path as a person would say it: `~/.zsh_history`.
pub fn shown(path: &Path, env: &Env) -> String {
    if let Some(home) = &env.home
        && let Ok(rest) = path.strip_prefix(home)
    {
        return crate::os_paths::tilde_form(rest);
    }
    path.display().to_string()
}

// ---- what is asked for on every key -----------------------------------------

/// Where the commands of a `Cache` come from.
#[derive(Clone, Debug, PartialEq)]
pub enum Place {
    /// This computer, and the file that the user named for them (empty: where
    /// each shell keeps its own).
    Here(String),
    /// Another computer, reached over ssh.
    There(crate::config::MachineConfig),
    /// A computer that is not known (it was taken out of the settings).
    Nowhere,
}

/// The commands of the shells, kept as they were last read, so that something
/// that asks on every key (the rest of a command, shown in grey) does not read
/// a file for it. A file is looked at again when it changed, and read on a
/// thread of its own: what is asked for is what was last read, at once.
pub struct Cache {
    place: Mutex<Place>,
    slots: Mutex<HashMap<Option<Kind>, Slot>>,
    /// How long what was looked at is believed.
    recheck: Duration,
    /// Where the history of a shell of this Mac is, from what the person named (`find_here`): a field so that a test says on which thread it is asked.
    find: Find,
    /// What was run in the panes of this Mac, in Cursio's own file; and, for a computer that is not this one, what was run
    /// in this session of the window, which is not written anywhere (its folders are not this Mac's).
    own: Arc<crate::typeahead::Log>,
    elsewhere: Mutex<Arc<crate::typeahead::Log>>,
}

/// What finds the file of a shell's history for a `Cache`: the shell, and the file that the person named in the settings (empty where they named none).
type Find = Box<dyn Fn(Kind, &str) -> Option<PathBuf> + Send + Sync>;

/// The file of the history of a shell on this Mac, which is looked for in the startup files of the shell (`declared`).
fn find_here(kind: Kind, named: &str) -> Option<PathBuf> {
    locate(kind, &Env::current(), named).map(|(path, _)| path)
}

/// What a shell's file said when it was last read: the commands, the latest first, and how many times each was run.
#[derive(Clone, Default)]
pub struct Past {
    pub commands: Arc<Vec<String>>,
    pub counts: Arc<Counts>,
    /// Whether a look at the shell's file has come to its end (it was read, or it was found not to be there). Before that the list is empty because nothing was read yet, and says nothing of
    /// the shell.
    pub read: bool,
}

#[derive(Default)]
struct Slot {
    commands: Arc<Vec<String>>,
    counts: Arc<Counts>,
    /// What the file was like when it was read.
    stamp: Option<(SystemTime, u64)>,
    checked: Option<Instant>,
    loading: bool,
    /// A look at the file has come to its end at least once (`Past::read`).
    read: bool,
    /// Where the file was found to be, and when: the startup files that say so
    /// are not read again on every look.
    path: Option<PathBuf>,
    located: Option<Instant>,
}

/// How long where a history file is believed to be stays so.
const LOCATED_FOR: Duration = Duration::from_secs(20);

impl Cache {
    pub fn new(place: Place) -> Arc<Cache> {
        Self::checking_every(place, Duration::from_millis(1500))
    }

    fn checking_every(place: Place, recheck: Duration) -> Arc<Cache> {
        Self::finding_with(place, recheck, Box::new(find_here))
    }

    fn finding_with(place: Place, recheck: Duration, find: Find) -> Arc<Cache> {
        Arc::new(Cache {
            place: Mutex::new(place),
            slots: Mutex::new(HashMap::new()),
            recheck,
            find,
            own: Arc::new(own_log()),
            elsewhere: Mutex::new(Arc::new(crate::typeahead::Log::in_memory())),
        })
    }

    /// What Cursio has seen run in its panes, for the place the commands are of.
    pub fn own(&self) -> Arc<crate::typeahead::Log> {
        match *self.place.lock().unwrap_or_else(|poisoned| poisoned.into_inner()) {
            Place::Here(_) => self.own.clone(),
            Place::There(_) | Place::Nowhere => self.elsewhere.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).clone(),
        }
    }

    /// Whether the commands are those of another computer.
    pub fn is_there(&self) -> bool {
        matches!(*self.place.lock().unwrap_or_else(|poisoned| poisoned.into_inner()), Place::There(_))
    }

    /// Reads from somewhere else from now on, when it is another place.
    pub fn set_place(&self, place: Place) {
        let mut current = self.place.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        if *current != place {
            *current = place;
            self.slots.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).clear();
            *self.elsewhere.lock().unwrap_or_else(|poisoned| poisoned.into_inner()) = Arc::new(crate::typeahead::Log::in_memory());
        }
    }

    /// The commands of a shell, the latest first: what was read last, which is
    /// nothing until the first reading is over.
    pub fn commands(self: &Arc<Self>, kind: Kind) -> Arc<Vec<String>> {
        self.past(kind).commands
    }

    /// The same, with how many times each command was run: what a suggestion is chosen from.
    pub fn past(self: &Arc<Self>, kind: Kind) -> Past {
        let place = self.place.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).clone();
        // The commands of another computer are the ones of the shell that it
        // has, whichever this is.
        let key = match place {
            Place::Here(_) => Some(kind),
            Place::There(_) | Place::Nowhere => None,
        };
        let mut slots = self.slots.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let slot = slots.entry(key).or_default();
        let first = slot.checked.is_none();
        let due = slot.checked.is_none_or(|at| at.elapsed() >= self.recheck);
        if slot.loading || !due {
            return slot.past();
        }
        slot.checked = Some(Instant::now());
        match place {
            Place::Here(named) => {
                // What is asked of the disk (the startup files that say where the history is, and what the file is like) is asked on the thread that reads: this one
                // is the window's, which asks on every key.
                let believed = slot.located.filter(|at| at.elapsed() < LOCATED_FOR).map(|_| slot.path.clone());
                if matches!(believed, Some(None)) {
                    return slot.past();
                }
                let before = slot.stamp;
                slot.loading = true;
                let this = Arc::clone(self);
                self.read_on_a_thread(key, slot, move || {
                    let (found, path) = match believed {
                        Some(path) => (false, path),
                        None => (true, (this.find)(kind, &named)),
                    };
                    let stamp = path
                        .as_ref()
                        .and_then(|path| std::fs::metadata(path).ok())
                        .map(|meta| (meta.modified().unwrap_or(SystemTime::UNIX_EPOCH), meta.len()));
                    let read = path.as_ref().filter(|_| stamp.is_some() && stamp != before).map(|path| load_counted(kind, path).unwrap_or_default());
                    this.looked(kind, found.then_some(path), stamp, read);
                });
            }
            // Another computer is asked once: a connection is not made on
            // every look at a file.
            Place::There(machine) if first => {
                slot.loading = true;
                let this = Arc::clone(self);
                self.read_on_a_thread(key, slot, move || {
                    let (commands, counts) =
                        of_machine_counted(&machine).map(|(_, commands, counts)| (commands, counts)).unwrap_or_default();
                    this.finish(None, commands, counts, None);
                });
            }
            Place::There(_) | Place::Nowhere => {}
        }
        slot.past()
    }

    /// Reads on a thread of its own for the slot of `key`, whose `loading` the caller has set: the reading clears it when it ends. A thread that cannot be made, and one that dies of
    /// a panic before the reading came to its end, clear it here, or the list would say `loading` for ever and nothing would read for it again.
    fn read_on_a_thread(self: &Arc<Self>, key: Option<Kind>, slot: &mut Slot, work: impl FnOnce() + Send + 'static) {
        let this = Arc::clone(self);
        let started = threads::named("history".to_string()).spawn(move || {
            let _dies = threads::on_panic(move || this.not_loading(key));
            work();
        });
        if started.is_err() {
            slot.loading = false;
        }
    }

    fn not_loading(&self, key: Option<Kind>) {
        if let Some(slot) = self.slots.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).get_mut(&key) {
            slot.loading = false;
        }
    }

    fn finish(&self, key: Option<Kind>, commands: Vec<String>, counts: Counts, stamp: Option<(SystemTime, u64)>) {
        let mut slots = self.slots.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        if let Some(slot) = slots.get_mut(&key) {
            slot.kept(commands, counts, stamp);
        }
    }

    /// What a look at the history of a shell of this Mac came to, told by the thread that made it: where the file was found to be (when it was looked for), and what was read of
    /// it (when it was not what it was last time).
    fn looked(&self, kind: Kind, found: Option<Option<PathBuf>>, stamp: Option<(SystemTime, u64)>, read: Option<(Vec<String>, Counts)>) {
        let mut slots = self.slots.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let Some(slot) = slots.get_mut(&Some(kind)) else { return };
        if let Some(path) = found {
            slot.path = path;
            slot.located = Some(Instant::now());
        }
        match read {
            Some((commands, counts)) => slot.kept(commands, counts, stamp),
            None => {
                slot.loading = false;
                slot.read = true;
            }
        }
    }
}

impl Slot {
    /// A reading is over: what it found is kept, unless it found nothing where something was kept before.
    fn kept(&mut self, commands: Vec<String>, counts: Counts, stamp: Option<(SystemTime, u64)>) {
        self.loading = false;
        self.read = true;
        self.stamp = stamp;
        if !commands.is_empty() || self.commands.is_empty() {
            self.commands = Arc::new(commands);
            self.counts = Arc::new(counts);
        }
    }

    fn past(&self) -> Past {
        Past { commands: self.commands.clone(), counts: self.counts.clone(), read: self.read }
    }
}

/// Cursio's own record of what ran in its panes: its file in the data folder. A test leaves nothing in the user's folders.
fn own_log() -> crate::typeahead::Log {
    if cfg!(test) {
        return crate::typeahead::Log::in_memory();
    }
    crate::typeahead::Log::open(crate::config::data_dir().join(crate::typeahead::FILE), crate::marks::now())
}

/// How much of the end of the file on another computer is asked for.
pub const THERE_TAIL: u64 = TAIL;

/// The commands of the shell on another computer, the latest first, and the
/// name of that shell; or what went wrong in asking.
pub fn of_machine(machine: &crate::config::MachineConfig) -> Result<(String, Vec<String>), String> {
    of_machine_counted(machine).map(|(shell, commands, _)| (shell, commands))
}

/// The same, with how often each command was run, which is what a suggestion is chosen by.
pub fn of_machine_counted(machine: &crate::config::MachineConfig) -> Result<(String, Vec<String>, Counts), String> {
    let (shell, bytes) = crate::remote::history_of(machine, THERE_TAIL)?;
    let (commands, counts) = match Kind::of(&shell) {
        Some(kind) => {
            // The first line of a file that was cut is not whole.
            let mut bytes = bytes.as_slice();
            if bytes.len() as u64 >= THERE_TAIL
                && let Some(at) = bytes.iter().position(|&byte| byte == b'\n')
            {
                bytes = &bytes[at + 1..];
            }
            counted_of(kind, bytes)
        }
        None => (Vec::new(), Counts::new()),
    };
    Ok((shell, commands, counts))
}

#[cfg(test)]
mod read_once_tests;
#[cfg(test)]
mod hostile_tests;
#[cfg(test)]
mod hostile_more_tests;
#[cfg(all(test, unix))]
mod changed_place_tests;
#[cfg(test)]
mod windows_names_tests;
#[cfg(test)]
mod windows_writing_tests;
#[cfg(test)]
mod own_launch_tests;
#[cfg(test)]
mod powershell_tests;
#[cfg(test)]
mod hostile_night2_tests;
#[cfg(test)]
mod hostile_leftovers_tests;
#[cfg(test)]
mod tests {
    use super::*;

    fn strings(list: &[&str]) -> Vec<String> {
        list.iter().map(|text| text.to_string()).collect()
    }

    #[test]
    fn a_shell_is_known_by_its_name() {
        assert_eq!(Kind::of("zsh"), Some(Kind::Zsh));
        assert_eq!(Kind::of("-zsh"), Some(Kind::Zsh));
        assert_eq!(Kind::of("/bin/zsh"), Some(Kind::Zsh));
        assert_eq!(Kind::of("/opt/homebrew/bin/fish"), Some(Kind::Fish));
        assert_eq!(Kind::of("-bash"), Some(Kind::Bash));
        assert_eq!(Kind::of("/bin/sh"), Some(Kind::Bash));
        assert_eq!(Kind::of("nu"), None);
        assert_eq!(Kind::of("claude"), None);
        assert_eq!(Kind::of(""), None);
    }

    #[test]
    fn each_shell_keeps_its_commands_where_it_does() {
        let env = Env {
            home: Some("/Users/me".into()),
            ..Env::default()
        };
        assert_eq!(file_for(Kind::Zsh, &env), Some("/Users/me/.zsh_history".into()));
        assert_eq!(file_for(Kind::Bash, &env), Some("/Users/me/.bash_history".into()));
        assert_eq!(
            file_for(Kind::Fish, &env),
            Some("/Users/me/.local/share/fish/fish_history".into())
        );
        let moved = Env {
            home: Some("/Users/me".into()),
            zdotdir: Some("/Users/me/.config/zsh".into()),
            data_home: Some("/data".into()),
            ..Env::default()
        };
        assert_eq!(file_for(Kind::Zsh, &moved), Some("/Users/me/.config/zsh/.zsh_history".into()));
        assert_eq!(file_for(Kind::Fish, &moved), Some("/data/fish/fish_history".into()));
        // Without a home there is nowhere to look, unless told.
        assert_eq!(file_for(Kind::Bash, &Env::default()), None);
        assert_eq!(file_for(Kind::Zsh, &Env::default()), None);
    }

    #[test]
    fn zsh_with_and_without_times() {
        let plain = parse(Kind::Zsh, b"ls -la\ngit status\n");
        assert_eq!(plain, strings(&["ls -la", "git status"]));
        let timed = parse(Kind::Zsh, b": 1700000000:0;ls -la\n: 1700000012:3;git status\n");
        assert_eq!(timed, plain);
        // A command that only looks like the form is kept as it is.
        assert_eq!(parse(Kind::Zsh, b": hello; world\n"), strings(&[": hello; world"]));
    }

    #[test]
    fn zsh_puts_back_what_it_changed() {
        // "чудо": the second bytes of ч and у are 0x87 and 0x83, and zsh writes
        // those as a marker and the byte with bit 5 flipped.
        let text = "echo чудо";
        let mut written = Vec::new();
        for byte in text.bytes() {
            if (0x83..=0xa2).contains(&byte) {
                written.push(0x83);
                written.push(byte ^ 32);
            } else {
                written.push(byte);
            }
        }
        assert_ne!(written, text.as_bytes(), "the sample has to have such bytes");
        written.push(b'\n');
        assert_eq!(parse(Kind::Zsh, &written), strings(&[text]));
    }

    #[test]
    fn zsh_commands_of_several_lines_are_left_out_whole() {
        let file = b": 1:0;echo before\n: 2:0;for f in a b; do\\\n  echo $f\\\ndone\n: 3:0;echo after\n";
        assert_eq!(parse(Kind::Zsh, file), strings(&["echo before", "echo after"]));
        // A backslash that is itself escaped ends the line.
        assert_eq!(parse(Kind::Zsh, b"echo a\\\\\nnext\n"), strings(&["echo a\\\\", "next"]));
    }

    #[test]
    fn bash_leaves_out_the_times() {
        let file = b"#1700000000\nls\n#1700000005\ngit log --oneline\n# a note\n";
        assert_eq!(parse(Kind::Bash, file), strings(&["ls", "git log --oneline", "# a note"]));
    }

    #[test]
    fn fish_commands_are_the_cmd_lines() {
        let file = b"- cmd: git status\n  when: 1700000000\n- cmd: echo a\\\\b\n  when: 1700000001\n  paths:\n    - a.txt\n- cmd: for x in 1 2\\n echo $x\\nend\n  when: 3\n- cmd: ls\n";
        assert_eq!(parse(Kind::Fish, file), strings(&["git status", "echo a\\b", "ls"]));
    }

    #[test]
    fn what_is_nothing_to_look_for_is_left_out() {
        let long = "x".repeat(LONGEST + 1);
        let file = format!("\n   \nexit\nclear\nlogout\n{long}\n  ls  \n");
        assert_eq!(parse(Kind::Bash, file.as_bytes()), strings(&["ls"]));
    }

    #[test]
    fn the_latest_comes_first_and_each_is_there_once() {
        let all = strings(&["a", "b", "a", "c", "b"]);
        assert_eq!(latest_first(all), strings(&["b", "c", "a"]));
        let many: Vec<String> = (0..KEEP + 50).map(|n| format!("command {n}")).collect();
        let kept = latest_first(many);
        assert_eq!(kept.len(), KEEP);
        assert_eq!(kept[0], format!("command {}", KEEP + 49));
    }

    #[test]
    fn a_file_is_read_from_its_end_and_a_missing_one_is_told() {
        let dir = std::env::temp_dir().join(format!("cursio-history-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join(".bash_history");
        std::fs::write(&path, "one\ntwo\nthree\n").unwrap();
        assert_eq!(load(Kind::Bash, &path).unwrap(), strings(&["three", "two", "one"]));
        // A file longer than what is read: the end of it is, from a whole line.
        let line = "a".repeat(99);
        let count = (TAIL as usize) / 100 + 10;
        let mut big = String::new();
        for n in 0..count {
            big.push_str(&format!("{n}{line}\n"));
        }
        assert!(big.len() as u64 > TAIL);
        std::fs::write(&path, &big).unwrap();
        let commands = load(Kind::Bash, &path).unwrap();
        assert_eq!(commands[0], format!("{}{line}", count - 1));
        assert_eq!(commands.len(), KEEP);
        assert!(commands.iter().all(|command| command.ends_with(&line)));
        assert!(load(Kind::Bash, &dir.join("missing")).is_err());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("cursio-history-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn a_path_has_its_home_and_the_variables_that_are_known_put_in_and_nothing_else() {
        let env = Env {
            home: Some("/Users/me".into()),
            cache_home: Some("/c".into()),
            ..Env::default()
        };
        let said = |text: &str| expand(text, &env);
        assert_eq!(said("~/x").as_deref(), Some("/Users/me/x"));
        assert_eq!(said("~").as_deref(), Some("/Users/me"));
        assert_eq!(said("~root/x"), None, "somebody else's home is not guessed at");
        assert_eq!(said("$HOME/a").as_deref(), Some("/Users/me/a"));
        assert_eq!(said("${HOME}/a").as_deref(), Some("/Users/me/a"));
        assert_eq!(said("${XDG_CACHE_HOME:-$HOME/.cache}/z").as_deref(), Some("/c/z"));
        assert_eq!(said("${XDG_STATE_HOME:-$HOME/.local/state}/z").as_deref(), Some("/Users/me/.local/state/z"));
        assert_eq!(said("${ZDOTDIR:-$HOME}/h").as_deref(), Some("/Users/me/h"));
        assert_eq!(said("/plain/path").as_deref(), Some("/plain/path"));
        assert_eq!(said("$UNKNOWN/a"), None);
        assert_eq!(said("$HOMEX/a"), None, "a longer name is another variable");
        assert_eq!(said("a$"), None);
        assert_eq!(expand("~/x", &Env::default()), None, "without a home it cannot be told");
    }

    #[test]
    fn the_value_of_an_assignment_is_its_first_word() {
        assert_eq!(word_of("\"a b\" more").as_deref(), Some("a b"));
        assert_eq!(word_of("'x y'").as_deref(), Some("x y"));
        assert_eq!(word_of("a;b").as_deref(), Some("a"));
        assert_eq!(word_of("a # a note").as_deref(), Some("a"));
        assert_eq!(word_of("").as_deref(), None);
        assert_eq!(word_of("\"never closed").as_deref(), None);
        assert_eq!(word_of(";x").as_deref(), None);
    }

    #[test]
    fn a_startup_file_that_says_where_the_history_is_is_believed_when_it_is_plain() {
        let dir = folder("declared");
        let env = Env {
            home: Some(dir.clone()),
            state_home: Some(dir.join("state")),
            ..Env::default()
        };
        assert_eq!(declared(Kind::Zsh, &env), None, "nothing says");
        std::fs::write(
            dir.join(".zshrc"),
            "# HISTFILE=~/never\nHISTSIZE=1000\n   export HISTFILE=\"$XDG_STATE_HOME/zsh/history\"\nexport HISTSIZE=5\n",
        )
        .unwrap();
        assert_eq!(declared(Kind::Zsh, &env), Some((dir.join("state/zsh/history"), dir.join(".zshrc"))));
        // The file that is read last wins, as it does in the shell.
        std::fs::write(dir.join(".zlogin"), "typeset -x HISTFILE=~/.later\n").unwrap();
        assert_eq!(declared(Kind::Zsh, &env).unwrap().0, dir.join(".later"));
        // What has to be run to be told, what is not whole, and what is not
        // known, leaves the line before standing.
        std::fs::write(
            dir.join(".zlogin"),
            "HISTFILE=$(mktemp)\nHISTFILE=`mktemp`\nHISTFILE=relative/h\nHISTFILE=$NOT_KNOWN/h\nHISTFILE=\n",
        )
        .unwrap();
        assert_eq!(declared(Kind::Zsh, &env).unwrap().0, dir.join("state/zsh/history"));
        // bash reads others, and fish has no such thing.
        std::fs::write(dir.join(".bashrc"), "export HISTFILE=~/.my_bash_history # mine\n").unwrap();
        assert_eq!(declared(Kind::Bash, &env), Some((dir.join(".my_bash_history"), dir.join(".bashrc"))));
        assert_eq!(declared(Kind::Fish, &env), None);
        assert_eq!(declared(Kind::Zsh, &Env::default()), None);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn zsh_looks_in_zdotdir_and_in_the_zshenv_of_home() {
        let dir = folder("zdotdir");
        let zsh = dir.join("zsh");
        std::fs::create_dir_all(&zsh).unwrap();
        let env = Env {
            home: Some(dir.clone()),
            zdotdir: Some(zsh.clone()),
            ..Env::default()
        };
        std::fs::write(dir.join(".zshenv"), "export ZDOTDIR=~/zsh\nHISTFILE=~/.from_zshenv\n").unwrap();
        assert_eq!(declared(Kind::Zsh, &env), Some((dir.join(".from_zshenv"), dir.join(".zshenv"))));
        std::fs::write(zsh.join(".zshrc"), "HISTFILE=$ZDOTDIR/history\n").unwrap();
        assert_eq!(declared(Kind::Zsh, &env), Some((zsh.join("history"), zsh.join(".zshrc"))));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn the_file_is_the_one_that_was_named_else_the_one_that_was_declared_else_the_usual() {
        let dir = folder("locate");
        let env = Env { home: Some(dir.clone()), ..Env::default() };
        assert_eq!(locate(Kind::Zsh, &env, ""), Some((dir.join(".zsh_history"), Origin::Usual)));
        std::fs::write(dir.join(".zshrc"), "HISTFILE=~/.zhist\n").unwrap();
        let declared_in = dir.join(".zshrc");
        assert_eq!(locate(Kind::Zsh, &env, "  "), Some((dir.join(".zhist"), Origin::Startup(declared_in.clone()))));
        assert_eq!(locate(Kind::Zsh, &env, "~/named"), Some((dir.join("named"), Origin::Named)));
        // A whole path of the system that runs the test: on Windows a path with no drive is not whole, and starts at home like one that is not.
        let abs = crate::testkit::whole("/abs/h");
        assert_eq!(locate(Kind::Zsh, &env, &format!("  {abs}  ")), Some((PathBuf::from(&abs), Origin::Named)));
        assert_eq!(
            locate(Kind::Zsh, &env, "in/home"),
            Some((dir.join("in/home"), Origin::Named)),
            "a path that is not whole starts at home"
        );
        assert_eq!(
            locate(Kind::Zsh, &env, "$NOWHERE/h"),
            Some((dir.join(".zhist"), Origin::Startup(declared_in))),
            "what cannot be told is not taken for what was meant"
        );
        // bash has its own place.
        assert_eq!(locate(Kind::Bash, &env, ""), Some((dir.join(".bash_history"), Origin::Usual)));
        assert_eq!(locate(Kind::Bash, &Env::default(), ""), None);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Waits for what a thread of the cache is to do.
    fn until(mut done: impl FnMut() -> bool) -> bool {
        for _ in 0..300 * crate::testkit::slack() {
            if done() {
                return true;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        done()
    }

    #[test]
    fn the_cache_has_nothing_at_first_then_what_was_read_and_what_it_is_changed_to() {
        let dir = folder("cache");
        let path = dir.join("history");
        std::fs::write(&path, "one\ntwo\n").unwrap();
        let place = Place::Here(path.to_str().unwrap().to_string());
        let cache = Cache::checking_every(place, Duration::ZERO);
        assert!(!cache.is_there());
        // The first look does not wait for the file.
        let _ = cache.commands(Kind::Bash);
        assert!(until(|| !cache.commands(Kind::Bash).is_empty()), "the file is read on a thread");
        assert_eq!(*cache.commands(Kind::Bash), strings(&["two", "one"]));
        // The file grows and it is read again.
        std::fs::write(&path, "one\ntwo\nthree\n").unwrap();
        assert!(until(|| cache.commands(Kind::Bash).len() == 3));
        assert_eq!(cache.commands(Kind::Bash)[0], "three");
        // Another file, and what was read is not what is shown.
        let other = dir.join("other");
        std::fs::write(&other, "x\n").unwrap();
        cache.set_place(Place::Here(other.to_str().unwrap().to_string()));
        assert!(cache.commands(Kind::Bash).is_empty() || cache.commands(Kind::Bash).len() == 1);
        assert!(until(|| *cache.commands(Kind::Bash) == strings(&["x"])));
        // A computer that is not known has no commands.
        cache.set_place(Place::Nowhere);
        assert!(cache.commands(Kind::Bash).is_empty());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn the_cache_that_is_asked_again_before_it_is_time_does_not_look_at_the_file() {
        let dir = folder("cache-wait");
        let path = dir.join("history");
        std::fs::write(&path, "one\n").unwrap();
        let cache = Cache::checking_every(Place::Here(path.to_str().unwrap().to_string()), Duration::from_secs(3600));
        let _ = cache.commands(Kind::Bash);
        assert!(until(|| !cache.commands(Kind::Bash).is_empty()));
        std::fs::write(&path, "one\ntwo\n").unwrap();
        std::thread::sleep(Duration::from_millis(60));
        assert_eq!(cache.commands(Kind::Bash).len(), 1, "an hour has not passed");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn the_startup_files_that_say_where_the_history_is_are_opened_on_the_thread_that_reads_and_not_on_the_one_that_asks() {
        let dir = folder("cache-thread");
        let path = dir.join("history");
        std::fs::write(&path, "one\ntwo\n").unwrap();
        // The window asks on every key, so what `find` does (it opens the startup files of the shell) is no work for the thread that asks.
        let found_on = Arc::new(Mutex::new(Vec::new()));
        let noted = Arc::clone(&found_on);
        let find: Find = Box::new(move |_, named| {
            noted.lock().unwrap().push(std::thread::current().id());
            Some(PathBuf::from(named))
        });
        let cache = Cache::finding_with(Place::Here(path.to_str().unwrap().to_string()), Duration::ZERO, find);
        let _ = cache.commands(Kind::Bash);
        assert!(until(|| !cache.commands(Kind::Bash).is_empty()), "the file is read on a thread");
        let found_on = found_on.lock().unwrap().clone();
        assert!(!found_on.is_empty(), "the place of the file was looked for");
        assert!(found_on.iter().all(|thread| *thread != std::thread::current().id()), "the thread that asked is the one that opened the startup files");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_reading_that_dies_does_not_leave_the_list_loading_for_ever() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        let dir = folder("cache-dies");
        let path = dir.join("history");
        std::fs::write(&path, "one\n").unwrap();
        // The first look for the file kills the thread that makes it; the second finds it.
        let looked = Arc::new(AtomicUsize::new(0));
        let counted = Arc::clone(&looked);
        let find: Find = Box::new(move |_, named| {
            assert!(counted.fetch_add(1, Ordering::SeqCst) > 0, "the first look is the one that dies");
            Some(PathBuf::from(named))
        });
        let cache = Cache::finding_with(Place::Here(path.to_str().unwrap().to_string()), Duration::ZERO, find);
        // Asked as the window asks, again and again: a list that stayed `loading` would never be read again.
        assert!(until(|| *cache.commands(Kind::Bash) == strings(&["one"])), "the list was read again after the thread that read it died");
        assert_eq!(looked.load(Ordering::SeqCst), 2);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_reading_that_cannot_be_started_does_not_leave_the_list_loading_for_ever() {
        let dir = folder("cache-refused");
        let path = dir.join("history");
        std::fs::write(&path, "one\n").unwrap();
        let cache = Cache::checking_every(Place::Here(path.to_str().unwrap().to_string()), Duration::ZERO);
        {
            // The system has no thread to give: nothing is read, and the look is over.
            let _refused = threads::refuse("history");
            assert!(cache.commands(Kind::Bash).is_empty());
        }
        assert!(until(|| *cache.commands(Kind::Bash) == strings(&["one"])), "the list was read once a thread could be made again");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_path_is_shown_from_home() {
        let env = Env {
            home: Some("/Users/me".into()),
            ..Env::default()
        };
        assert_eq!(shown(Path::new("/Users/me/.zsh_history"), &env), "~/.zsh_history");
        assert_eq!(shown(Path::new("/etc/zsh_history"), &env), "/etc/zsh_history");
    }
}
