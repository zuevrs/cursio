//! The catalogue of the agents that Cursio can chat with over the Agent Client Protocol: each one's name, how it is run, how to
//! get it, what it needs to be signed in, and how it stands on this Mac (not found, found, needs sign-in, ready).
//!
//! It is data and decisions, with no window. The agents are the ones `agents` knows by name (its table is the one place that
//! says what `cursio acp` runs for each), with what is known of getting each; the user adds their own as `[[acp_agent]]` in the
//! config, which is checked word by word, because what is in it is typed into a shell: a program and a list of arguments, never a
//! line, and the names of the variables an agent reads, never their values.
//!
//! Whether an agent is here is a few `stat` calls. Whether it is ready is learned only by asking it, and that is the person's to
//! start (the Check button): `check` runs the agent's program, says `initialize` (and, where the agent says it can, `auth/status`,
//! which is only a question), and ends it, with a time limit. It never sends a prompt, never opens a session, and nothing here
//! installs anything: the lines that install an agent are text to show and to copy.

use crate::agents::{self, Agent, Form};
use crate::config::{AcpAgentConfig, Config};
use crate::firstrun;
use crate::welcome;
use serde_json::{Value, json};
use std::collections::HashSet;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};

// ---- what an entry is ---------------------------------------------------------------------------------------------------

/// How an agent can be talked with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// It speaks the Agent Client Protocol: Cursio draws the conversation as a chat.
    Acp,
    /// It has a screen of its own and no more: it is run in a pane, as any program of a terminal is.
    TerminalOnly,
}

/// A line that gets an agent, as text to show and to copy: Cursio never runs it for the person.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InstallHint {
    /// What it goes through: `npm`, `curl`, `brew`.
    pub label: String,
    pub command: String,
}

/// What an agent needs to be signed in, as far as is known of it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AuthHint {
    /// It asks for nothing.
    None,
    /// A variable of the environment that holds a key: its name, never its value.
    EnvVar(String),
    /// A sign-in that is gone through at a terminal: the command that starts it.
    Terminal(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    /// What scripts and the config know it by: its name in lower case, in words joined by `-`.
    pub id: String,
    pub name: String,
    pub kind: Kind,
    /// The program and its words: what `cursio acp` runs for a chat; for an agent with only its own screen, what runs there.
    pub command: Vec<String>,
    pub how_to_install: Vec<InstallHint>,
    pub homepage: String,
    pub auth: Vec<AuthHint>,
    pub notes: String,
    /// The folder a chat with it opens in, when the user said one.
    pub cwd: Option<String>,
    /// What has to be installed for it to start: its own program, or `npx` where a chat runs through an adapter.
    pub needs: String,
    /// Written by the user as an `[[acp_agent]]`, and so one that can be removed.
    pub own: bool,
}

/// An id for a name: lower case, the words joined by `-`.
pub fn slug(name: &str) -> String {
    name.split(|ch: char| !ch.is_alphanumeric()).filter(|word| !word.is_empty()).map(str::to_lowercase).collect::<Vec<_>>().join("-")
}

/// The id of an entry that is a card's: the slug of its name, except for a card that was renamed, which keeps the id that its old name made: the id is what a person's saved order and hidden agents
/// of the `+` menu and the agent used last in a folder say, so a new name never makes a new one (Grok became Grok Build, and its key is the id it had; `agents::FORMER_NAMES` has the names).
pub fn id_of_known(name: &str) -> String {
    let renamed = crate::vendors::VendorId::Grok.spec();
    if name.trim().eq_ignore_ascii_case(renamed.display_name) { renamed.key.to_string() } else { slug(name) }
}

/// A word as a shell takes it as it is, or in quotes where it has to be.
fn shell_word(word: &str) -> String {
    shell_word_on(word, cfg!(windows))
}

/// `shell_word` for a system (`windows`: it is a Windows). A path from a drive that is not plain (`C:\Program Files\Git\bin\bash.exe`: a `\` and a space) is put in DOUBLE quotes
/// there: they are the quotes that all three shells of a Windows pane (a Git Bash, PowerShell and `cmd`) read as one word, where the single quotes are a letter to `cmd`, and a `'` inside
/// them is written one way for a POSIX shell and another for PowerShell. What a double quote leaves alone is not the same in the three either (`$`, a backtick, `%` and `!`; PowerShell
/// reads the curly quotes as quotes), and a `\` before the closing one is an escape in a Git Bash: a path that has one of those is put in quotes as any other word is.
fn shell_word_on(word: &str, windows: bool) -> String {
    let plain = !word.is_empty() && word.chars().all(|ch| ch.is_ascii_alphanumeric() || "-_./:=@%+,".contains(ch));
    if plain {
        return word.to_string();
    }
    if windows
        && is_drive_path(word)
        && !word.ends_with('\\')
        && !word.chars().any(|ch| ch.is_control() || matches!(ch, '"' | '`' | '$' | '%' | '!' | '\u{201c}' | '\u{201d}' | '\u{201e}'))
    {
        return format!("\"{word}\"");
    }
    format!("'{}'", word.replace('\'', "'\\''"))
}

/// A folder as a word of a typed line (`shell_word_on`), without the `\` that ends it where it is a path from a drive that has a name after its root: `C:\My Projects\` is the folder `C:\My Projects`.
/// Windows PowerShell 5.1 puts a word with a space in it in `"` itself and reads a `\` before the closing quote as the escape of that quote (`C:\My Projects"`, with the rest of the line in the word); the
/// folder without it arrives whole, in the double quotes that `cmd` and a Git Bash read as well. The root of a drive (`C:\`) keeps its `\`, for `C:` is the folder that the drive was last in. Every other
/// folder, and every other system, is as `shell_word_on` has it.
fn folder_word_on(folder: &str, windows: bool) -> String {
    let trimmed = folder.trim_end_matches('\\');
    shell_word_on(if windows && is_drive_path(folder) && trimmed.len() > 2 { trimmed } else { folder }, windows)
}

/// Whether `word` is a path from a drive as Windows writes one: a letter, a colon, a `\` or a `/`, and something after them (`C:\tools\agent.exe`, `D:/x`). A place of the network
/// (`\\server\share\agent.exe`), a path with no drive (`tools\agent.exe`) and a drive alone (`C:`, `C:\`, `C:x`) are none.
fn is_drive_path(word: &str) -> bool {
    let mut letters = word.chars();
    let from_a_drive = matches!((letters.next(), letters.next(), letters.next()), (Some(drive), Some(':'), Some('\\' | '/')) if drive.is_ascii_alphabetic());
    from_a_drive && letters.next().is_some()
}

/// Whether `word` is a path that only Windows writes and that `check_program_on` takes there: from a drive (`is_drive_path`), with the letters that the name of a folder or of a file has
/// on a PC (spaces, the brackets of `Program Files (x86)`, the apostrophe of a person's name) and a `\` or a `/` between them, and no letter that a shell reads: no second `\`, no `:` but the
/// drive's, no blank at either end (Windows takes it away) and no `$`, backtick, `"`, `%`, `!`, `;`, `&`, `|`, `<`, `>`, `^`, `*`, `?` or `=`.
fn is_windows_path(word: &str) -> bool {
    is_drive_path(word)
        && word.trim() == word
        && !word.ends_with(['\\', '/'])
        && !word.contains("\\\\")
        && !word[2..].contains(':')
        && word.chars().all(|ch| ch.is_alphanumeric() || " -_.+@,~'()/\\:".contains(ch))
}

/// Where the program `word` is, if anywhere: a path as it is, a name in the places programs are looked for (`Entry::program_in`, and what the first screen asks of the program that a
/// person said, `said_program`). Nothing is run: a few `stat` calls.
pub fn program_word_in(word: &str, dirs: &[PathBuf]) -> Option<PathBuf> {
    if crate::os_exec::has_separator(word) {
        let path = crate::os_exec::way_with_ending(&expand_home(word));
        return crate::os_fs::is_executable(&path).then_some(path);
    }
    agents::find(word, dirs)
}

/// `~/x` as a path of the home folder; any other path as it is.
fn expand_home(path: &str) -> PathBuf {
    match (crate::os_paths::tilde_below(path), crate::procinfo::home()) {
        (Some(rest), Some(home)) => crate::os_paths::below(&home, rest),
        (None, Some(home)) if path == "~" => home,
        _ => PathBuf::from(path),
    }
}

impl Entry {
    /// What is typed into a new shell to start it: a chat through `cursio acp` for an agent that speaks ACP (the same line the
    /// palette starts it with), and its own command for one that has a screen only.
    pub fn start_line(&self) -> String {
        self.start_line_on(cfg!(windows))
    }

    /// `start_line` for a system (`windows`: it is a Windows, where a path from a drive is in double quotes: `shell_word_on`).
    pub fn start_line_on(&self, windows: bool) -> String {
        let words: Vec<String> = self.command.iter().map(|word| shell_word_on(word, windows)).collect();
        if self.kind == Kind::TerminalOnly {
            return words.join(" ");
        }
        let cwd = self.cwd.as_deref().map(|cwd| format!(" --cwd {}", folder_word_on(&expand_home(cwd).to_string_lossy(), windows))).unwrap_or_default();
        format!("\"$CURSIO_BIN\" acp --name \"{}\"{cwd} -- {}", self.name, words.join(" "))
    }

    /// The same, signing in first by the way that is the first the agent said it has that is gone through at a terminal, and
    /// else the first that it does itself (`--auth`, see `cursio acp --help`): the route of the chat, run in a pane. Without a
    /// way known, it is the chat itself, which asks the agent for them.
    pub fn sign_in_line(&self, ways: &[Way]) -> String {
        let line = self.start_line();
        let Some(way) = ways.iter().find(|way| way.terminal).or_else(|| ways.first()) else {
            return line;
        };
        match line.find(" -- ") {
            Some(at) => format!("{} --auth {}{}", &line[..at], shell_word(&way.id), &line[at..]),
            None => line,
        }
    }

    /// The same line with the model that a Thread of the agent listed (`--model` of `cursio acp`, which takes it out of the models the agent offers in its session):
    /// the first menu's tab of another agent starts it with the row that was pressed. A screen-only agent has no such flag and gets its line as it is.
    pub fn start_line_with_model(&self, model: &str) -> String {
        let line = self.start_line();
        if self.kind == Kind::TerminalOnly {
            return line;
        }
        match line.find(" -- ") {
            Some(at) => format!("{} --model {}{}", &line[..at], shell_word(model), &line[at..]),
            None => line,
        }
    }

    /// The line that goes back to the session `id` with this entry (`--resume` of `cursio acp`, which asks the agent to load it): `start_line` and the id, for a Thread that is gone back to
    /// with the agent exactly as this entry names it. None for an agent that has a screen only, which has no Thread to go back to, and for an `id` that is not safe to type (`valid_session_id`).
    pub fn resume_line(&self, id: &str) -> Option<String> {
        if self.kind == Kind::TerminalOnly || !crate::sessions::valid_session_id(id) {
            return None;
        }
        let line = self.start_line();
        let at = line.find(" -- ")?;
        let flag = format!(" --resume {id}");
        Some([&line[..at], flag.as_str(), &line[at..]].concat())
    }

    /// `start_line` with what the person said a new Thread of this agent starts with (`[agent_start.KEY]`: the model, the effort and the mode), by the road a profile's start
    /// takes (`profiles::line_with_starts`). It is the line of the doors that start a plain Thread: `Start Thread`, the `+` menu and the default agent. An agent that is none of
    /// the cards, one that is written as an `[[acp_agent]]`, a screen-only one and a table with no word for a start give `start_line` as it is.
    pub fn start_line_with_starts(&self, config: &Config) -> String {
        let line = self.start_line();
        if self.own || self.kind != Kind::Acp {
            return line;
        }
        let Some(card) = crate::vendors::by_name(&self.name) else {
            return line;
        };
        crate::profiles::line_with_starts(agents::StartLine::Thread(line), card, config.agent_start_of(card))
    }

    /// Where its program is, if anywhere: a path as it is, a name in the places programs are looked for. Where programs are run by their ending a path that has none is the file that an ending makes of it
    /// (`os_exec::way_with_ending`), as a name is found: the way that `where` names first for what npm put there is the file with no ending, and `codex.cmd` is beside it.
    pub fn program_in(&self, dirs: &[PathBuf]) -> Option<PathBuf> {
        program_word_in(&self.needs, dirs)
    }

    /// Whether its program is where the window last heard of it (`program_in` for a draw, which asks no disk: `agents::kept_find`). A program that is not known yet is not said to be here.
    pub fn program_kept(&self) -> bool {
        let word = self.needs.as_str();
        if crate::os_exec::has_separator(word) {
            return matches!(agents::kept_way(&expand_home(word).to_string_lossy(), true), agents::Seen::At(_));
        }
        matches!(agents::kept_find(word), agents::Seen::At(_))
    }
}

// ---- first-class ACP presets --------------------------------------------------------------------------------------------

/// A first-class ACP preset for native ACP CLI agents (`Gemini CLI`, `Qwen Code`, `Kimi CLI`, `Goose`) with binary detection,
/// version check, and authentication hints.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Preset {
    pub id: &'static str,
    pub name: &'static str,
    pub binary: &'static str,
    pub command: &'static [&'static str],
    pub version_args: &'static [&'static str],
    pub env: &'static [&'static str],
    pub sign_in: &'static str,
    pub homepage: &'static str,
}

pub const PRESETS: &[Preset] = &[
    Preset {
        id: "gemini-cli",
        name: "Gemini CLI",
        binary: "gemini",
        command: &["gemini", "--acp"],
        version_args: &["--version"],
        env: &["GEMINI_API_KEY", "GOOGLE_API_KEY"],
        sign_in: "gemini",
        homepage: "https://github.com/google-gemini/gemini-cli",
    },
    Preset {
        id: "qwen-code",
        name: "Qwen Code",
        binary: "qwen",
        command: &["qwen", "--acp"],
        version_args: &["--version"],
        env: &["DASHSCOPE_API_KEY", "OPENAI_API_KEY"],
        sign_in: "qwen",
        homepage: "https://github.com/QwenLM/qwen-code",
    },
    Preset {
        id: "kimi-cli",
        name: "Kimi CLI",
        binary: "kimi",
        command: &["kimi", "acp"],
        version_args: &["--version"],
        env: &["KIMI_API_KEY", "MOONSHOT_API_KEY"],
        sign_in: "kimi login",
        homepage: "https://github.com/MoonshotAI/kimi-cli",
    },
    Preset {
        id: "goose",
        name: "Goose",
        binary: "goose",
        command: &["goose", "acp"],
        version_args: &["--version"],
        env: &["OPENAI_API_KEY", "ANTHROPIC_API_KEY"],
        sign_in: "goose configure",
        homepage: "https://block.github.io/goose",
    },
];

/// Returns all first-class ACP presets.
pub fn presets() -> &'static [Preset] {
    PRESETS
}

/// Finds a first-class ACP preset by its agent name or slug id.
pub fn preset_for(name_or_id: &str) -> Option<&'static Preset> {
    let key = slug(name_or_id);
    presets().iter().find(|preset| preset.id == key || preset.name.eq_ignore_ascii_case(name_or_id.trim()))
}

impl Preset {
    /// Structured authentication hints (environment variables and terminal login command) for this preset.
    pub fn auth_hints(&self) -> Vec<AuthHint> {
        let mut hints: Vec<AuthHint> = self.env.iter().map(|var| AuthHint::EnvVar((*var).to_string())).collect();
        if !self.sign_in.is_empty() {
            hints.push(AuthHint::Terminal(self.sign_in.to_string()));
        }
        hints
    }

    /// Detects the preset's binary path in `dirs`.
    pub fn detect_binary(&self, dirs: &[PathBuf]) -> Option<PathBuf> {
        agents::find(self.binary, dirs)
    }

    /// Whether the preset's binary is installed in `dirs` or known to the user's shell.
    pub fn is_installed(&self, dirs: &[PathBuf], by_shell: &HashSet<String>) -> bool {
        self.detect_binary(dirs).is_some() || by_shell.contains(self.binary)
    }

    /// Runs `<binary> --version` (from `dirs`) and returns the tidied version string when the binary exits cleanly.
    pub fn check_version(&self, dirs: &[PathBuf]) -> Option<String> {
        let program = self.detect_binary(dirs)?;
        version_of_binary(&program, self.version_args)
    }
}

/// Maximum time `<binary> --version` may run before being terminated.
pub const VERSION_WITHIN: Duration = Duration::from_secs(3);

/// What a script shim on Windows is given for the same, where that is longer than what a plain program is given (`version_within_for`).
pub const SHIM_VERSION_WITHIN: Duration = Duration::from_secs(10);

/// The time that `program` is given to say its version (and whether it is signed in), when a plain program is given `plain`. What npm and an agent's own
/// installer put on a Windows PATH is a script (`.cmd`, `.bat`, `.ps1`) that starts a shell, often PowerShell, and only then the agent: Cursor Agent's takes
/// over two seconds to say `--version` when it is warm, so a cold or busy start runs past `VERSION_WITHIN` and the list showed its version as unknown (fix341).
/// Such a script is given `SHIM_VERSION_WITHIN` where that is longer than `plain`; every other program keeps `plain`. So does every program on a Mac or a
/// Linux, where those endings mean nothing and a script is run by its own first line at the cost of any program. `windows` is the system, given and not read,
/// so that a test on any system asks for both.
pub fn version_within_for(program: &Path, windows: bool, plain: Duration) -> Duration {
    let script = program
        .extension()
        .and_then(|kind| kind.to_str())
        .is_some_and(|kind| ["cmd", "bat", "ps1"].iter().any(|ending| kind.eq_ignore_ascii_case(ending)));
    if windows && script { plain.max(SHIM_VERSION_WITHIN) } else { plain }
}

/// What `version_of_binary_within` waits for `program` when it is asked for `within`: the time of `version_within_for` for a script shim on Windows, `within`
/// for every other program and on every other system. It is the first line of that reader, which the Agents page, the first look of the update pass and
/// the look at the known bad versions all share, so each of them has the time and none has to remember (fix358). `windows` is the system, given and not
/// read, so that a test asks for both.
fn bound_for(program: &Path, windows: bool, within: Duration) -> Duration {
    version_within_for(program, windows, within)
}

/// Runs `program` with `args` (typically `["--version"]`) and returns the first non-empty output line.
pub fn version_of_binary(program: &Path, args: &[&str]) -> Option<String> {
    version_of_binary_within(program, args, VERSION_WITHIN)
}

/// Whether a `spawn()` failure is a transient contention error (`ETXTBSY`, `EMFILE`, `ENFILE`, `EAGAIN`, `ENOMEM`, `EINTR`) that can
/// clear once a concurrent `fork` or test finishes.
pub fn spawn_is_transient(error: &std::io::Error) -> bool {
    matches!(
        error.raw_os_error(),
        Some(libc::ETXTBSY | libc::EMFILE | libc::ENFILE | libc::EAGAIN | libc::ENOMEM | libc::EINTR)
    )
}

#[cfg(all(any(test, test_support), feature = "offscreen"))]
thread_local! {
    /// How many starts this thread has refused since a test asked it to (`refuse_programs`); None while it refuses nothing.
    static REFUSED: std::cell::Cell<Option<usize>> = const { std::cell::Cell::new(None) };
}

/// A test that must start no program (the walk over the window's model, whose background tasks ask git, `gh` and the agents things) turns
/// this on for its own thread: the window's tasks run on it, each start of the helpers that go through `spawn_until` (and `asked::run_list`)
/// is then refused as if the program were not installed, and counted. A thread that did not ask is not touched.
#[cfg(all(any(test, test_support), feature = "offscreen"))]
#[cfg(unix)]
pub fn refuse_programs(on: bool) {
    REFUSED.set(on.then_some(0));
    REFUSED_AS.set(None);
}

/// How many starts this thread has refused since `refuse_programs(true)`.
#[cfg(all(any(test, test_support), feature = "offscreen"))]
#[cfg(unix)]
pub fn programs_refused() -> usize {
    REFUSED.get().unwrap_or(0)
}

#[cfg(all(any(test, test_support), feature = "offscreen"))]
thread_local! {
    /// The number of the system's failure that a refused start is told with, where a test asked for one (`refuse_programs_as`): None is the one of a program that is not installed.
    static REFUSED_AS: std::cell::Cell<Option<i32>> = const { std::cell::Cell::new(None) };
}

/// `refuse_programs(true)` where the start fails as the system fails it when it has no room for one more program (`libc::EAGAIN`: the limit of programs that a person may run is spent) or
/// the like, and not as for a program that is not there. `refuse_programs(false)` ends both.
#[cfg(all(any(test, test_support), feature = "offscreen"))]
#[cfg(unix)]
pub fn refuse_programs_as(code: i32) {
    REFUSED.set(Some(0));
    REFUSED_AS.set(Some(code));
}

/// Whether a start on this thread is refused now; a refused one is counted.
#[cfg(all(any(test, test_support), feature = "offscreen"))]
pub fn refused_here() -> bool {
    REFUSED.with(|count| match count.get() {
        Some(so_far) => {
            count.set(Some(so_far + 1));
            true
        }
        None => false,
    })
}

/// Spawns `command`, retrying transient OS contention errors until `deadline`.
pub fn spawn_until(command: &mut Command, deadline: Instant) -> std::io::Result<std::process::Child> {
    #[cfg(all(any(test, test_support), feature = "offscreen"))]
    if refused_here() {
        return Err(REFUSED_AS.get().map_or_else(|| std::io::ErrorKind::NotFound.into(), std::io::Error::from_raw_os_error));
    }
    loop {
        match command.spawn() {
            Ok(child) => return Ok(child),
            Err(error) if spawn_is_transient(&error) && Instant::now() < deadline => {
                std::thread::sleep(Duration::from_millis(20));
            }
            Err(error) => return Err(error),
        }
    }
}

/// Runs `program` with `args` in its own process group (`setsid`), bounded by `within` (`bound_for`: longer for a script shim on Windows) and 4 KiB of
/// output, killing `-pid` with `SIGKILL` on timeout or before reaping.
pub fn version_of_binary_within(program: &Path, args: &[&str], within: Duration) -> Option<String> {
    let within = bound_for(program, cfg!(windows), within);
    let (ok, stdout_text, stderr_text) = output_of_binary_within(program, args, within)?;
    if !ok {
        return None;
    }
    let line = first_line_of(&stdout_text);
    let chosen = if line.is_empty() { first_line_of(&stderr_text) } else { line };
    (!chosen.is_empty()).then_some(chosen)
}

fn output_of_binary_within(program: &Path, args: &[&str], within: Duration) -> Option<(bool, String, String)> {
    output_of_binary_within_up_to(program, args, within, 4096)
}

/// `output_of_binary_within` with the most that is read of each of the two outputs given: a program whose help is long (omp's is some 17 KB, and the
/// first 4 KB of it do not reach its `--mode` line) is read to the end of what it prints, up to `most` bytes (fix187, `acp::omp_mode`).
pub fn output_of_binary_within_up_to(program: &Path, args: &[&str], within: Duration, most: u64) -> Option<(bool, String, String)> {
    let deadline = Instant::now() + within;
    let mut command = crate::os_exec::command(program);
    command
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .env("TERM", "dumb")
        .env("NO_COLOR", "1")
        .env_remove("CURSIO_PANE");
    if let Some(path) = path_for_agent_at(program) {
        command.env("PATH", path);
    }
    crate::os_process::lead_session(&mut command);
    let mut child = spawn_until(&mut command, deadline).ok()?;
    let pid = child.id() as crate::os_process::Pid;
    let (Some(stdout), Some(stderr)) = (child.stdout.take(), child.stderr.take()) else {
        let _ = crate::os_process::kill_hard_group(pid);
        let _ = child.kill();
        let _ = child.wait();
        return None;
    };
    let (out_tx, out_rx) = mpsc::channel::<String>();
    std::thread::spawn(move || {
        let mut text = String::new();
        let _ = stdout.take(most).read_to_string(&mut text);
        let _ = out_tx.send(text);
    });
    let (err_tx, err_rx) = mpsc::channel::<String>();
    std::thread::spawn(move || {
        let mut text = String::new();
        let _ = stderr.take(most).read_to_string(&mut text);
        let _ = err_tx.send(text);
    });
    let exited = loop {
        if has_exited_unreaped(pid) {
            break true;
        }
        if Instant::now() >= deadline {
            break false;
        }
        std::thread::sleep(Duration::from_millis(10));
    };
    // `child` has not been waited on yet, so `pid` is still the number of its process group.
    let _ = crate::os_process::kill_hard_group(pid);
    if !exited {
        let _ = child.kill();
        let _ = child.wait();
        return None;
    }
    let status = child.wait().ok()?;
    let drain_wait = deadline.saturating_duration_since(Instant::now()).max(Duration::from_secs(2));
    let stdout_text = out_rx.recv_timeout(drain_wait).unwrap_or_default();
    let stderr_text = err_rx.recv_timeout(drain_wait).unwrap_or_default();
    Some((status.success(), stdout_text, stderr_text))
}

// ---- what is known of the agents ----------------------------------------------------------------------------------------

/// What is known of getting an agent and signing in to it, by the name `agents` knows it by. What is not here is left out and
/// is not guessed: an agent with no line has none that is known to be right, and its homepage is where to look. An agent that has a card
/// (`vendors`) has its install lines THERE and none here (`install_tests.rs` pins it): these are for the agents that have no card.
struct Meta {
    name: &'static str,
    homepage: &'static str,
    install: &'static [(&'static str, &'static str)],
    /// The variables that hold a key for it, besides those that the first run knows.
    env: &'static [&'static str],
    notes: &'static str,
}

const META: &[Meta] = &[
    Meta {
        name: "Claude Code",
        homepage: "https://www.anthropic.com/claude-code",
        install: &[],
        env: &[],
        notes: tr_const!("The Thread runs through an adapter that npx fetches, and uses the sign-in Claude Code already has."),
    },
    Meta {
        name: "Codex",
        homepage: "https://github.com/openai/codex",
        install: &[],
        env: &[],
        notes: tr_const!("The Thread runs through an adapter that npx fetches, and uses the sign-in Codex already has."),
    },
    Meta { name: "omp", homepage: "https://github.com/can1357/oh-my-pi", install: &[], env: &[], notes: tr_const!("Runs a Thread by itself, with no adapter.") },
    Meta {
        name: "pi",
        homepage: "https://github.com/badlogic/pi-mono",
        install: &[],
        env: &[],
        notes: tr_const!("The Thread runs through an adapter that npx fetches, around the pi that is installed."),
    },
    Meta { name: "OpenCode", homepage: "https://opencode.ai", install: &[], env: &[], notes: "" },
    Meta { name: "Gemini CLI", homepage: "https://github.com/google-gemini/gemini-cli", install: &[], env: &[], notes: "" },
    // Grok had no row here, so its entry on the Agents page had no page to send a person to; the documentation of Grok Build is the page that its card's facts are read from.
    // The name is the card's own, so that the row and the entry cannot drift apart (and the table of bare English in `words_test.rs` is not given a text that is a name).
    Meta { name: crate::vendors::grok::SPEC.display_name, homepage: "https://docs.x.ai/build", install: &[], env: &[], notes: "" },
    Meta { name: "Cursor Agent", homepage: "https://cursor.com/cli", install: &[], env: &[], notes: "" },
    // A card holds its install line (`vendors/antigravity.rs`): the line is shown, copied or typed, never run by Cursio. The name is the card's own, which is the name
    // of its row in `agents.rs` that this is joined by.
    Meta { name: crate::vendors::antigravity::SPEC.display_name, homepage: "https://antigravity.google", install: &[], env: &[], notes: "" },
    // Devin's name is its card's own and its note stands in `tr_const!`, so that a new card adds no English outside `tr!` (the count in `words_test`).
    Meta {
        name: crate::vendors::devin::SPEC.display_name,
        homepage: "https://docs.devin.ai/cli",
        install: &[],
        env: &[],
        notes: tr_const!("Runs a Thread by itself, with no adapter. On a Computer reached over ssh, where no browser can open, sign in with devin auth login --force-manual-token-flow."),
    },
    Meta {
        name: "GitHub Copilot",
        homepage: "https://github.com/features/copilot/cli",
        install: &[("npm", "npm install -g @github/copilot"), ("brew", "brew install copilot-cli")],
        env: &[],
        notes: "",
    },
    Meta {
        name: "Qwen Code",
        homepage: "https://github.com/QwenLM/qwen-code",
        install: &[("npm", "npm install -g @qwen-code/qwen-code@latest")],
        env: &[],
        notes: "",
    },
    Meta {
        name: "Kimi CLI",
        homepage: "https://github.com/MoonshotAI/kimi-cli",
        install: &[("uv", "uv tool install --python 3.13 kimi-cli")],
        env: &[],
        notes: "",
    },
    Meta { name: "Kilo", homepage: "https://kilo.ai", install: &[("npm", "npm install -g @kilocode/cli")], env: &[], notes: "" },
    Meta { name: "Cline", homepage: "https://cline.bot", install: &[("npm", "npm install -g cline")], env: &[], notes: "" },
    Meta {
        name: "Auggie",
        homepage: "https://www.augmentcode.com",
        install: &[("npm", "npm install -g @augmentcode/auggie")],
        env: &[],
        notes: "",
    },
    Meta {
        name: "Mistral Vibe",
        homepage: "https://github.com/mistralai/mistral-vibe",
        install: &[("uv", "uv tool install mistral-vibe")],
        env: &["MISTRAL_API_KEY"],
        notes: tr_const!("The Thread is run by vibe-acp, which comes with it."),
    },
    Meta { name: "Goose", homepage: "https://block.github.io/goose", install: &[("brew", "brew install block-goose-cli")], env: &[], notes: "" },
    Meta { name: "Amp", homepage: "https://ampcode.com", install: &[("npm", "npm install -g @sourcegraph/amp")], env: &["AMP_API_KEY"], notes: "" },
    // Mended to the new fact (the card of Droid): its install line is the card's now (`VendorSpec::install`), and this table keeps what the card does not hold.
    Meta { name: "Droid", homepage: "https://factory.ai", install: &[], env: &["FACTORY_API_KEY"], notes: "" },
    Meta {
        name: "Crush",
        homepage: "https://github.com/charmbracelet/crush",
        install: &[("brew", "brew install charmbracelet/tap/crush"), ("npm", "npm install -g @charmland/crush")],
        env: &[],
        notes: "",
    },
    Meta {
        name: "Aider",
        homepage: "https://aider.chat",
        install: &[("pip", "python -m pip install aider-install"), ("then", "aider-install")],
        env: &[],
        notes: "",
    },
    // No line to install it: its own page gives none, and the homepage is where a person is sent to look (`vendors/hermes.rs`).
    Meta { name: crate::vendors::hermes::NAME, homepage: "https://hermes-agent.nousresearch.com/docs/", install: &[], env: &[], notes: "" },
];

/// The one sentence that the row of an agent whose Thread goes through an npm adapter says about Node.js (Claude Code, Codex and pi): the adapter is started with
/// `node` (`adapters`), and nothing in the app puts Node.js on a computer.
pub const NODE_NEEDED: &str = tr_const!("The Thread needs Node.js: it is what starts the adapter.");

/// What the first run knows of an agent, by the name it goes by: how to install it, the variables that hold its key and the
/// command that signs in to it. These are the same lines the first run shows, so that the two say one thing.
fn known_to_the_first_run(name: &str) -> Option<welcome::Agent> {
    welcome::Agent::all().iter().copied().find(|agent| agent.title() == name)
}

/// The entry for an agent that `agents` knows.
fn from_known(agent: &Agent) -> Entry {
    // The form that runs through `cursio acp`, whether it is the agent's command or its twin.
    let chat = [Some(agent.command.as_str()), agent.twin.as_deref()]
        .into_iter()
        .flatten()
        .find(|command| agents::form_of(command) == Form::Chat)
        .and_then(agents::acp_command_of);
    let (kind, text) = match chat {
        Some(chat) => (Kind::Acp, chat),
        None => (Kind::TerminalOnly, agent.command.as_str()),
    };
    let command: Vec<String> = text.split_whitespace().map(str::to_string).collect();
    let needs = match kind {
        Kind::Acp => agents::needs_over_acp(&agent.name).map(str::to_string).or_else(|| command.first().cloned()),
        Kind::TerminalOnly => command.first().cloned(),
    }
    .unwrap_or_default();
    let meta = META.iter().find(|meta| meta.name == agent.name);
    let first_run = known_to_the_first_run(&agent.name);
    let mut how_to_install: Vec<InstallHint> = Vec::new();
    let mut push = |command: &str, label: &str| {
        if !command.is_empty() && !how_to_install.iter().any(|hint| hint.command == command) {
            how_to_install.push(InstallHint { label: label.to_string(), command: command.to_string() });
        }
    };
    // The card's lines come first, in the card's order: its first line is the one the first screen and the Thread's band show.
    for way in first_run.map(|agent| crate::vendors::windows::install_here(agent.spec())).unwrap_or_default() {
        push(way.line, way.label);
    }
    for (label, command) in meta.map(|meta| meta.install).unwrap_or_default() {
        push(command, label);
    }
    let mut auth: Vec<AuthHint> = Vec::new();
    if let Some(agent) = first_run {
        auth.extend(firstrun::check_of(agent).vars.iter().take(2).map(|name| AuthHint::EnvVar((*name).to_string())));
    }
    for name in meta.map(|meta| meta.env).unwrap_or_default() {
        if !auth.contains(&AuthHint::EnvVar((*name).to_string())) {
            auth.push(AuthHint::EnvVar((*name).to_string()));
        }
    }
    if let Some(agent) = first_run {
        auth.push(AuthHint::Terminal(firstrun::sign_in_line(agent)));
    }
    if let Some(preset) = preset_for(&agent.name) {
        for hint in preset.auth_hints() {
            if !auth.contains(&hint) {
                auth.push(hint);
            }
        }
    }
    // On Windows an agent whose card says it has no native way there says so first, where the line that installs it would have been (`vendors::windows`).
    let mut notes = meta.map(|meta| tr!(meta.notes)).unwrap_or_default().to_string();
    if let Some(words) = first_run.and_then(|agent| crate::vendors::windows::words_here(agent.spec())) {
        notes = if notes.is_empty() { words.to_string() } else { format!("{words} {notes}") };
    }
    // The Thread of an agent that goes through an npm adapter is started with `node`: one plain sentence says so, last (`NODE_NEEDED`), on every system.
    if first_run.is_some_and(|agent| crate::agents_health::adapter_of(agent.spec()).is_some()) {
        notes = if notes.is_empty() { tr!(NODE_NEEDED).to_string() } else { format!("{notes} {}", tr!(NODE_NEEDED)) };
    }
    Entry {
        id: id_of_known(&agent.name),
        name: agent.name.clone(),
        kind,
        command,
        how_to_install,
        homepage: meta.map(|meta| meta.homepage).unwrap_or_default().to_string(),
        auth,
        notes,
        cwd: None,
        needs,
        own: false,
    }
}

/// The agents Cursio knows by name, as the catalogue lists them: the ones that speak ACP, which is a chat, and then those that
/// have a screen only.
pub fn builtin() -> Vec<Entry> {
    let mut entries: Vec<Entry> = agents::candidates(&Config::default()).iter().map(from_known).collect();
    entries.sort_by_key(|entry| entry.kind == Kind::TerminalOnly);
    entries
}

// ---- what the user adds -------------------------------------------------------------------------------------------------

const MOST_NAME: usize = 40;
const MOST_WORD: usize = 400;
const MOST_ARGS: usize = 40;
const MOST_ENV: usize = 16;

/// Whether a character is one that a shell does something with when it is not quoted.
fn is_shell_syntax(ch: char) -> bool {
    matches!(ch, ';' | '|' | '&' | '<' | '>' | '$' | '`' | '(' | ')' | '\n' | '\r' | '\\' | '*' | '?' | '!' | '#' | '{' | '}' | '[' | ']' | '~')
}

/// A name as the user may give it: what a person would call an agent, and what can be put in quotes with nothing happening.
pub fn check_name(name: &str) -> Result<String, String> {
    if name.chars().any(char::is_control) {
        return Err(tr!("A name has letters, digits, spaces and - _ . ( ) + only").to_string());
    }
    let name = name.split_whitespace().collect::<Vec<_>>().join(" ");
    if name.is_empty() {
        return Err(tr!("It needs a name").to_string());
    }
    if name.chars().count() > MOST_NAME {
        return Err(tr_f!("A name is at most {MOST_NAME} characters", MOST_NAME = MOST_NAME));
    }
    if !name.chars().any(char::is_alphanumeric)
        || !name.chars().all(|ch| ch.is_alphanumeric() || " -_.()+".contains(ch))
        || name.contains("--")
    {
        return Err(tr!("A name has letters, digits, spaces and - _ . ( ) + only").to_string());
    }
    Ok(name)
}

/// The program of a command: one word, a name to look for or a path. Not an option, not an assignment, nothing for a shell. The words of a form, of a config and of a table of programs say
/// which system they read it for (`check_program_on`), so only the tests ask for the system this is.
#[cfg(any(test, test_support))]
pub fn check_program(word: &str) -> Result<(), String> {
    check_program_on(word, cfg!(windows))
}

/// `check_program` for a system (`windows`: it is a Windows). Where it is, a path from a drive is a program too, with the `\` between its names and the spaces in them
/// (`C:\Program Files\Git\bin\bash.exe`): it is one word that is given to the process as one argument and read by no shell (`acp::cli::agent_command`), and where it is typed into a pane it is in
/// double quotes (`shell_word_on`). A place of the network (`\\server\share\agent.exe`), a path that has no drive (`tools\agent.exe`) and a `..` are refused on every system.
pub fn check_program_on(word: &str, windows: bool) -> Result<(), String> {
    if word.is_empty() {
        return Err(tr!("It needs a program to run").to_string());
    }
    if word.chars().count() > MOST_WORD {
        return Err(tr!("The program is too long").to_string());
    }
    if word.starts_with('-') || word.contains('=') {
        return Err(tr!("The program comes first: a name or a path, before its words").to_string());
    }
    let a_name_or_a_path = word.chars().all(|ch| ch.is_alphanumeric() || "-_./+@:,%~".contains(ch)) || (windows && is_windows_path(word));
    if !a_name_or_a_path || word.contains("..") {
        return Err(if windows {
            tr!("The program is a name or a path: letters, digits and - _ . / + @ only, or a path from a drive such as C:\\tools\\agent.exe").to_string()
        } else {
            tr!("The program is a name or a path: letters, digits and - _ . / + @ only").to_string()
        });
    }
    Ok(())
}

/// A word that an agent is run with: anything but control characters.
fn check_word(word: &str) -> Result<(), String> {
    if word.chars().count() > MOST_WORD || word.chars().any(char::is_control) {
        return Err(tr!("A word of the command is too long or has a control character in it").to_string());
    }
    Ok(())
}

/// The name of a variable: capital letters, digits and `_`, not beginning with a digit. What is wrong is said without a word of
/// what follows an `=`, for that is what a key looks like.
pub fn check_env_name(name: &str) -> Result<(), String> {
    if name.contains('=') {
        let before = name.split('=').next().unwrap_or_default();
        return Err(tr_f!("Give only the name of the variable ({before}), never its value: a key is kept where you set it, in your shell", before = before));
    }
    let mut chars = name.chars();
    let ok = chars.next().is_some_and(|first| first.is_ascii_uppercase() || first == '_')
        && chars.all(|ch| ch.is_ascii_uppercase() || ch.is_ascii_digit() || ch == '_')
        && name.len() <= 64;
    if ok { Ok(()) } else { Err(tr_f!("{name} is not the name of a variable: capital letters, digits and _, like MY_AGENT_API_KEY", name = name)) }
}

/// The names in what a person typed, which are separated by spaces or commas.
pub fn env_names(text: &str) -> Result<Vec<String>, String> {
    let mut names: Vec<String> = Vec::new();
    for name in text.split(|ch: char| ch.is_whitespace() || ch == ',').filter(|name| !name.is_empty()) {
        check_env_name(name)?;
        if !names.iter().any(|known| known == name) {
            names.push(name.to_string());
        }
    }
    if names.len() > MOST_ENV {
        return Err(tr_f!("At most {MOST_ENV} variables", MOST_ENV = MOST_ENV));
    }
    Ok(names)
}

/// What a line the person typed comes to as words: split where there is a space that is not in quotes, a quote taking what is in
/// it as it is (a backslash escapes `"` and itself in double quotes only). A line that is for a shell (a pipe, a list, a
/// redirection, a variable, a substitution) is refused, for it is not a program and its words, and is never given to a shell.
pub fn split_command_line(line: &str) -> Result<Vec<String>, String> {
    split_command_line_on(line, cfg!(windows))
}

/// `split_command_line` for a system (`windows`: it is a Windows). Where it is, a `\` in a word that begins with a drive (`C:\tools\agent.exe --acp`) is a letter of the path that
/// Windows writes with it, and not the start of what a shell does with a `\`: the line is still not one for a shell. A `\` anywhere else is as it was (`tools\agent.exe` is refused).
pub fn split_command_line_on(line: &str, windows: bool) -> Result<Vec<String>, String> {
    let mut words: Vec<String> = Vec::new();
    let mut current = String::new();
    let mut started = false;
    let mut quote: Option<char> = None;
    let mut chars = line.chars().peekable();
    while let Some(ch) = chars.next() {
        match quote {
            Some(open) if ch == open => quote = None,
            Some('"') if ch == '\\' && matches!(chars.peek(), Some('"' | '\\')) => current.push(chars.next().unwrap_or_default()),
            Some(_) => current.push(ch),
            None if ch == '"' || ch == '\'' => {
                quote = Some(ch);
                started = true;
            }
            None if ch.is_whitespace() && ch != '\n' && ch != '\r' => {
                if started || !current.is_empty() {
                    words.push(std::mem::take(&mut current));
                    started = false;
                }
            }
            None if ch == '\\' && windows && is_begun_from_a_drive(&current) => current.push(ch),
            None if is_shell_syntax(ch) => {
                return Err(tr_f!("That is a line for a shell ({ch} in it), and not a program and its words: put what has a {ch} in quotes", ch = ch));
            }
            None => current.push(ch),
        }
    }
    if quote.is_some() {
        return Err(tr!("A quote was opened and not closed").to_string());
    }
    if started || !current.is_empty() {
        words.push(current);
    }
    Ok(words)
}

/// Whether the word that is being read (`current`) has begun as a path from a drive and a `\` may follow: a letter and a colon, and then only the path (`C:`, `C:\tools`, `D:/x`).
fn is_begun_from_a_drive(current: &str) -> bool {
    let mut letters = current.chars();
    matches!((letters.next(), letters.next(), letters.next()), (Some(drive), Some(':'), None | Some('\\' | '/')) if drive.is_ascii_alphabetic())
}

/// The words of a launch as one line to read: a word with a space, a quote or a shell character in it is put in double quotes, so
/// that the line reads back (`split_command_line`) as the same words and nobody takes `two words` for two.
pub fn shown_line(words: &[String]) -> String {
    let shown = |word: &String| {
        let plain = !word.is_empty() && !word.chars().any(|ch| ch.is_whitespace() || ch == '"' || ch == '\'' || is_shell_syntax(ch));
        if plain { word.clone() } else { format!("\"{}\"", word.replace('\\', "\\\\").replace('"', "\\\"")) }
    };
    words.iter().map(shown).collect::<Vec<_>>().join(" ")
}

/// What the form of an agent asks: its name, the line that runs it and the variables it reads, checked against the entries
/// that are there. What comes back is what is written to the config; what is wrong is said in a line for the form.
pub fn from_form(name: &str, line: &str, env: &str, existing: &[Entry]) -> Result<AcpAgentConfig, String> {
    from_form_on(cfg!(windows), name, line, env, existing)
}

/// `from_form` for a system (`windows`: it is a Windows, where the program may be a path from a drive: `check_program_on`).
pub fn from_form_on(windows: bool, name: &str, line: &str, env: &str, existing: &[Entry]) -> Result<AcpAgentConfig, String> {
    let name = check_name(name)?;
    let id = slug(&name);
    if existing.iter().any(|entry| entry.own && (entry.id == id || entry.name.eq_ignore_ascii_case(&name))) {
        return Err(tr_f!("An agent called {name} is there already", name = name));
    }
    let words = split_command_line_on(line, windows)?;
    let Some((command, args)) = words.split_first() else {
        return Err(tr!("It needs the program that runs the agent, like my-agent --acp").to_string());
    };
    check_program_on(command, windows)?;
    args.iter().try_for_each(|word| check_word(word))?;
    if args.len() > MOST_ARGS {
        return Err(tr_f!("At most {MOST_ARGS} words after the program", MOST_ARGS = MOST_ARGS));
    }
    Ok(AcpAgentConfig { name, command: command.clone(), args: args.to_vec(), env: env_names(env)?, cwd: None })
}

/// What a line that the person typed for the program of a built-in agent and its flags comes to (`[agent_program]`): its words, the first of them the program, or what is wrong with the
/// line. The rules are the ones of the form of an agent of your own (`from_form`): a program that is a name or a path, words that are anything but a control character, a line that is
/// not for a shell.
pub fn program_words(line: &str) -> Result<Vec<String>, String> {
    program_words_on(cfg!(windows), line)
}

/// `program_words` for a system (`windows`: it is a Windows, where the program may be a path from a drive: `check_program_on`).
pub fn program_words_on(windows: bool, line: &str) -> Result<Vec<String>, String> {
    let words = split_command_line_on(line, windows)?;
    let Some((program, args)) = words.split_first() else {
        return Err(tr!("It needs the program that runs the agent, like my-agent --acp").to_string());
    };
    check_program_on(program, windows)?;
    args.iter().try_for_each(|word| check_word(word))?;
    if args.len() > MOST_ARGS {
        return Err(tr_f!("At most {MOST_ARGS} words after the program", MOST_ARGS = MOST_ARGS));
    }
    Ok(words)
}

/// The entry that an `[[acp_agent]]` is, or what is wrong with it.
pub fn from_config(own: &AcpAgentConfig) -> Result<Entry, String> {
    from_config_on(cfg!(windows), own)
}

/// `from_config` for a system (`windows`: it is a Windows, where the program may be a path from a drive: `check_program_on`).
pub fn from_config_on(windows: bool, own: &AcpAgentConfig) -> Result<Entry, String> {
    let name = check_name(&own.name)?;
    check_program_on(own.command.trim(), windows)?;
    own.args.iter().try_for_each(|word| check_word(word))?;
    if own.args.len() > MOST_ARGS {
        return Err(tr_f!("it has more than {MOST_ARGS} args", MOST_ARGS = MOST_ARGS));
    }
    own.env.iter().try_for_each(|name| check_env_name(name))?;
    if own.env.len() > MOST_ENV {
        return Err(tr_f!("it has more than {MOST_ENV} variables in env", MOST_ENV = MOST_ENV));
    }
    let cwd = own.cwd.as_deref().map(str::trim).filter(|cwd| !cwd.is_empty());
    if let Some(cwd) = cwd
        && (cwd.chars().any(char::is_control) || cwd.contains(" -- ") || cwd.chars().count() > MOST_WORD)
    {
        return Err("its cwd is not a folder's name".to_string());
    }
    let program = own.command.trim().to_string();
    let command: Vec<String> = std::iter::once(program.clone()).chain(own.args.iter().cloned()).collect();
    Ok(Entry {
        id: slug(&name),
        name,
        kind: Kind::Acp,
        command,
        how_to_install: Vec::new(),
        homepage: String::new(),
        auth: if own.env.is_empty() { vec![AuthHint::None] } else { own.env.iter().map(|name| AuthHint::EnvVar(name.clone())).collect() },
        notes: String::new(),
        cwd: cwd.map(str::to_string),
        needs: program,
        own: true,
    })
}

/// The catalogue: the agents that are known, then the user's own, each of which is read by itself, so that one that is wrong is
/// told and left out and the others stay.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Merged {
    pub entries: Vec<Entry>,
    /// What is wrong with the `[[acp_agent]]` that were left out, a line each. Never a variable's value: there is none.
    pub problems: Vec<String>,
}

/// The built-in entries (unless the config hides them: `builtin_agents = false`) with the user's merged over them: an entry of
/// the same name, or the same id, takes the place of a known one.
pub fn merged(config: &Config) -> Merged {
    let mut entries = if config.builtin_agents == Some(false) { Vec::new() } else { builtin() };
    let mut problems: Vec<String> = Vec::new();
    // A built-in agent whose program the person says (`[agent_program]`, by the key of its card): the line is the whole command that starts it, and its program is what has to be here. A line that
    // is not a program and its words is told, and the agent starts as it did.
    if !config.agent_program.is_empty() {
        for entry in entries.iter_mut().filter(|entry| !entry.own) {
            let Some(key) = crate::vendors::by_name(&entry.name).map(|card| card.spec().key) else { continue };
            let Some(line) = config.program_of(key) else { continue };
            match program_words(line) {
                Ok(words) => {
                    entry.needs = words[0].clone();
                    entry.command = words;
                }
                Err(why) => problems.push(format!("agent_program \"{key}\": {why}")),
            }
        }
    }
    let mut mine: HashSet<String> = HashSet::new();
    for (n, own) in config.own_acp.iter().enumerate() {
        let label = if own.name.trim().is_empty() { tr_f!("acp_agent number {number}", number = n + 1) } else { format!("acp_agent \"{}\"", own.name.trim()) };
        match from_config(own) {
            Err(why) => problems.push(format!("{label}: {why}")),
            Ok(entry) if !mine.insert(entry.id.clone()) => problems.push(tr_f!("{label}: is a second agent of that name", label = label)),
            Ok(entry) => {
                entries.retain(|known| known.id != entry.id && !known.name.eq_ignore_ascii_case(&entry.name));
                entries.insert(0, entry);
            }
        }
    }
    // The user's own, in the order they wrote them, before the rest.
    let own = entries.iter().take_while(|entry| entry.own).count();
    entries[..own].sort_by_key(|entry| config.own_acp.iter().position(|one| slug(&one.name) == entry.id));
    Merged { entries, problems }
}

/// Where the program is that a person said for a built-in agent (`[agent_program]`), as `merged` reads the line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SaidProgram {
    /// The person said none, or said a line that is not a program and its words: the agent is as it was, the card's own program.
    Nothing,
    /// The program of the line is this file.
    At(PathBuf),
    /// The program of the line is not there. The agent is not here by any other program: the card's own being on the PATH says nothing of a path that is wrong.
    Gone,
}

/// Where the program is that the person said (`lines`, the table `[agent_program]` of the config) for the built-in agent whose card key is `key`: the first word of the line, read as `merged`
/// reads it, so that what the first screen says of the agent and the program that its first Thread starts are the same file. A few `stat` calls; the line is never run, and never given to a shell.
pub fn said_program(lines: &std::collections::BTreeMap<String, String>, key: &str, dirs: &[PathBuf]) -> SaidProgram {
    let Some(line) = lines.get(key) else { return SaidProgram::Nothing };
    let Ok(words) = program_words(line) else { return SaidProgram::Nothing };
    match words.first().and_then(|program| program_word_in(program, dirs)) {
        Some(file) => SaidProgram::At(file),
        None => SaidProgram::Gone,
    }
}

// ---- how an agent stands ------------------------------------------------------------------------------------------------

/// How an agent stands, in one word.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum State {
    /// Its program is not where programs are looked for.
    NotFound,
    /// Its program is here. Nothing has been asked of it.
    Found,
    /// It was asked, and it says that it wants signing in (or it offers ways to and there is no sign that it is).
    NeedsSignIn,
    /// It was asked, and it wants nothing more.
    Ready,
    /// It was asked and did not answer as an agent of ACP does: why, in a line.
    Failed(String),
}

impl State {
    pub fn word(&self) -> &'static str {
        match self {
            State::NotFound => tr!("not found"),
            State::Found => tr!("found"),
            State::NeedsSignIn => tr!("needs sign-in"),
            State::Ready => tr!("ready"),
            State::Failed(_) => tr!("check failed"),
        }
    }

    /// Where it is in the list: the agents that can be used are first.
    pub fn rank(&self) -> u8 {
        match self {
            State::Ready => 0,
            State::NeedsSignIn => 1,
            State::Found => 2,
            State::Failed(_) => 3,
            State::NotFound => 4,
        }
    }

    /// Whether a chat can be started: its program is here (a chat that fails says why, and signs in where it can).
    pub fn can_start(&self) -> bool {
        !matches!(self, State::NotFound)
    }

    /// The word of a chip in a list of the agents that are here: where the agent stands, in one word with a capital. The chips of the Automation form say it
    /// (`settings_ui::schedule_agents`), and a program that was only found says `Installed`, as the Agents list does (`welcome::stand::Stand::word`). The Thread's list of agents
    /// does not: its row says a word only where there is something to do (`workspace::agent_switch::word_of`, `Sign in` and `Failed`; `Ready` and `Found` told a person nothing to act on).
    pub fn short_word(&self) -> &'static str {
        match self {
            State::Ready => tr!("Ready"),
            State::NeedsSignIn => tr!("Sign in"),
            State::Found => tr!("Installed"),
            State::Failed(_) => tr!("Failed"),
            State::NotFound => tr!("Not installed"),
        }
    }
}

/// The preset of a built-in agent whose program is the preset's own. An agent whose program the person said (`[agent_program]`, `merged`) is here by THAT program and by no other: the
/// preset's binary being on this computer says nothing of a path that is wrong, and nothing of one that is mended.
fn preset_of_its_program(entry: &Entry) -> Option<&'static Preset> {
    if entry.own {
        return None;
    }
    preset_for(&entry.id).filter(|preset| entry.needs == preset.binary)
}

/// The quick look: whether the program is here (a few `stat` calls; and what the person's own shell says it has, which is what
/// version managers make of a PATH). It starts nothing.
pub fn probe(entry: &Entry, dirs: &[PathBuf], by_shell: &HashSet<String>) -> State {
    if let Some(preset) = preset_of_its_program(entry)
        && preset.is_installed(dirs, by_shell)
    {
        return State::Found;
    }
    if entry.program_in(dirs).is_some() || by_shell.contains(&entry.needs) {
        State::Found
    } else {
        State::NotFound
    }
}

/// `probe` as a draw of the window asks it: where the program is comes from what the window last heard of the folders (`agents::kept_find`), which waits for no disk, so that a folder on a share that is
/// gone holds nothing that is drawn. A program that is not known yet is found where the person's shell found it (`by_shell`) and is not found otherwise, as `probe` says of a folder that did not answer;
/// the answer comes in a moment and the window is drawn again with it.
pub fn probe_kept(entry: &Entry, by_shell: &HashSet<String>) -> State {
    if let Some(preset) = preset_of_its_program(entry)
        && (matches!(agents::kept_find(preset.binary), agents::Seen::At(_)) || by_shell.contains(preset.binary))
    {
        return State::Found;
    }
    if entry.program_kept() || by_shell.contains(&entry.needs) {
        State::Found
    } else {
        State::NotFound
    }
}

/// The programs that `probe_kept` reads for these entries, so that the first look of a window can ask for them together with the others and no list says that an agent is not installed for the moment that
/// nobody has looked.
pub fn programs_asked(entries: &[Entry]) -> Vec<String> {
    let mut words: Vec<String> = Vec::new();
    for entry in entries {
        if !entry.own && let Some(preset) = preset_for(&entry.id) {
            words.push(preset.binary.to_string());
        }
        words.push(entry.needs.clone());
    }
    words.sort();
    words.dedup();
    words
}

/// One of the ways that an agent says it can be signed in to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Way {
    pub id: String,
    pub name: String,
    /// Gone through at a terminal, by running the agent's own program (`type: terminal`).
    pub terminal: bool,
}

/// What an agent said to the handshake.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Reply {
    /// It answered `initialize`: what it calls itself, the ways it offers to sign in, and (where it said that it can, and was
    /// asked) whether it is signed in, or needs no sign-in. `not_required` is the second of those said in so many words (`auth/status` answered `not_required`): `signed_in`
    /// is `Some(true)` then too, for there is nothing left to do, and only this says that no sign-in was made either.
    Initialized { who: Option<String>, ways: Vec<Way>, signed_in: Option<bool>, not_required: bool },
    /// It refused, and said that it wants signing in.
    AuthRequired(String),
    /// It refused.
    Refused(String),
    /// It did not answer in time.
    Silent,
    /// It ended without an answer: how, and the first line it printed.
    Ended { code: Option<i32>, printed: String },
    /// It printed something that is not a message of the protocol, and nothing that is: the first line.
    NotAcp(String),
    /// It could not be started.
    Unstarted(String),
}

impl Reply {
    /// Whether the agent said that there is no sign-in for a person to make: it answered `not_required` when it was asked, or it lists no way to sign in and said nothing
    /// of being signed in (`state_after` takes that for ready, with nothing to do). What a person's Agents page says of the agent's sign-in then is that none is needed,
    /// and not that one was found.
    pub fn needs_no_sign_in(&self) -> bool {
        match self {
            Reply::Initialized { not_required, ways, signed_in, .. } => *not_required || (ways.is_empty() && signed_in.is_none()),
            _ => false,
        }
    }
}

/// How an agent stands from what it said. `signed_here` is what is known besides: that the person signed in through Cursio, or a
/// sign of it on this Mac (a file the agent keeps, a variable set). ACP has no question that every agent answers, and most list
/// their ways to sign in whether or not they are: with ways and no sign, it is taken that they need one.
pub fn state_after(reply: &Reply, signed_here: bool) -> State {
    match reply {
        Reply::Initialized { signed_in: Some(true), .. } => State::Ready,
        Reply::Initialized { signed_in: Some(false), .. } => State::NeedsSignIn,
        Reply::Initialized { ways, .. } if ways.is_empty() => State::Ready,
        Reply::Initialized { .. } if signed_here => State::Ready,
        Reply::Initialized { .. } | Reply::AuthRequired(_) => State::NeedsSignIn,
        Reply::Refused(why) | Reply::Unstarted(why) => State::Failed(why.clone()),
        Reply::Silent => State::Failed(tr_f!("it did not answer in {}", crate::elapsed::span(HANDSHAKE_WITHIN.as_secs()))),
        Reply::Ended { code, printed } => {
            let how = match code {
                Some(code) => tr_f!("it ended with exit code {}", crate::acp::exit_words(*code)),
                None => tr!("it ended").to_string(),
            };
            State::Failed(if printed.is_empty() { how } else { tr_f!("{how}; it printed: {printed}", how = how, printed = printed) })
        }
        Reply::NotAcp(first) => State::Failed(tr_f!("it does not seem to speak the Agent Client Protocol; the first it printed was: {first}", first = first)),
    }
}

/// Whether a refusal is the agent wanting to be signed in: by the code ACP has for it, or in words, as some agents do under
/// another code. A word of its own says it: the letters inside another ("author") do not. Not Google's refusal of a personal account on
/// Gemini CLI, which rides on the same code: the person is signed in, and signing in again mends nothing (`Failure::refuses_the_account`).
pub fn wants_signing_in(code: i64, message: &str) -> bool {
    const WORDS: [&str; 12] = [
        "auth", "oauth", "authenticate", "authenticating", "authenticated", "unauthenticated", "authentication", "authorize", "authorized",
        "unauthorized", "authorise", "unauthorised",
    ];
    !crate::vendors::gemini::individuals_refused(message)
        && (code == -32000 || message.split(|ch: char| !ch.is_alphanumeric()).any(|word| WORDS.iter().any(|known| word.eq_ignore_ascii_case(known))))
}

/// What an agent said, made safe to put on a screen: no control characters, one line, cut short.
fn tidy(text: &str, most: usize) -> String {
    text.split_whitespace()
        .map(|word| word.chars().filter(|ch| !ch.is_control()).collect::<String>())
        .filter(|word| !word.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .take(most)
        .collect()
}

/// A way's id is typed in a line that signs in: it has to be a word with nothing in it for a shell.
fn is_plain_id(id: &str) -> bool {
    !id.is_empty() && id.chars().count() <= 64 && id.chars().all(|ch| ch.is_ascii_alphanumeric() || "-_.:/@+".contains(ch))
}

/// The ways of the answer to `initialize`. A way with no id, or an id that is not a plain word, is no way to sign in.
pub fn ways_of(result: &Value) -> Vec<Way> {
    result
        .get("authMethods")
        .and_then(Value::as_array)
        .map(|methods| {
            methods
                .iter()
                .filter_map(|method| {
                    let id = method.get("id")?.as_str()?;
                    is_plain_id(id).then(|| Way {
                        id: id.to_string(),
                        name: method.get("name").and_then(Value::as_str).map(|name| tidy(name, 80)).filter(|name| !name.is_empty()).unwrap_or_else(|| id.to_string()),
                        terminal: method.get("type").and_then(Value::as_str) == Some("terminal"),
                    })
                })
                .take(8)
                .collect()
        })
        .unwrap_or_default()
}

/// Whether the agent says that it answers `auth/status`. The schema's capability is an object (`{}` says that it does, omitted or `null` that it does not say so), so
/// an object is a yes; a bool is the older shape that this was first written for, and is read still.
fn answers_status(result: &Value) -> bool {
    match result.get("agentCapabilities").and_then(|can| can.get("auth")).and_then(|auth| auth.get("status")) {
        Some(Value::Object(_)) => true,
        Some(Value::Bool(said)) => *said,
        _ => false,
    }
}

/// What the answer to `auth/status` says of whether the person has anything left to do. The unstable schema gives the answer as an object with a
/// `state`: `authenticated` and `not_required` (no sign-in is needed, as for a local model) leave nothing to do, `unauthenticated` does not, and
/// `unknown`, or a word of a newer protocol, which the schema says to read as `unknown`, is no verdict. An answer with no `state` is read in the
/// older shape that this was first written for, a bool called `authenticated`. The accounts that come with a `state` are display information, with
/// names and addresses in it, and are not read.
fn signed_in_of(status: &Value) -> Option<bool> {
    match status.get("state").and_then(Value::as_str) {
        Some("authenticated" | "not_required") => Some(true),
        Some("unauthenticated") => Some(false),
        Some(_) => None,
        None => status.get("authenticated").and_then(Value::as_bool),
    }
}

/// Whether the answer to `auth/status` says, by its `state`, that no sign-in is needed (`not_required`): `signed_in_of` reads that as a yes, as it does `authenticated`,
/// and this is what tells the two apart.
fn is_not_required(status: &Value) -> bool {
    status.get("state").and_then(Value::as_str) == Some("not_required")
}

/// What the agent calls itself in the answer to `initialize`.
fn who_of(result: &Value) -> Option<String> {
    let info = result.get("agentInfo")?;
    let name = info.get("title").or_else(|| info.get("name")).and_then(Value::as_str).map(|name| tidy(name, 60)).filter(|name| !name.is_empty())?;
    Some(match info.get("version").and_then(Value::as_str).map(|version| tidy(version, 24)).filter(|version| !version.is_empty()) {
        Some(version) if !name.contains(&version) => format!("{name} {version}"),
        _ => name,
    })
}

// ---- asking: the handshake ----------------------------------------------------------------------------------------------

/// How long an agent has to say hello before it is given up on and ended. An agent that a launcher starts is given longer
/// (`Launch::within`).
pub const HANDSHAKE_WITHIN: Duration = Duration::from_secs(15);

/// What is run to ask an agent: a program, its words, and the folder it is in. Where the program is only on the person's own
/// shell's PATH, it is the shell, which runs it as a terminal would.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Launch {
    pub program: PathBuf,
    pub args: Vec<String>,
    pub cwd: PathBuf,
    /// The program of the agent's command, as the command names it, when it is a launcher (`npx`, `bunx`, `pnpx`, `uvx`, `pipx`:
    /// `asked::fetches`), which is not always `program` (a launcher that only the shell finds is run by the shell). What it runs is
    /// fetched first, so the handshake has longer (`within`) and a silence is worded by it (`check`).
    pub launcher: Option<String>,
    /// How long the card of the agent says that its start takes, where it says (`VendorSpec::initialize_within_secs`: the launcher of Hermes Agent syncs a new data root before it answers): the
    /// wait that a Thread of the same agent gives it, and so the Check's (`within`).
    pub card_within: Option<Duration>,
}

impl Launch {
    /// How long the agent has to answer `initialize`: `HANDSHAKE_WITHIN`, or what the card of the agent says if that is longer (`card_within`), and for an agent that a
    /// launcher starts, which asks the registry and downloads what it runs first, what a Thread gives it (`acp::FETCHING_START_WITHIN`, the one number for it): the
    /// longest of them, as a Thread's wait is.
    pub fn within(&self) -> Duration {
        let own = self.card_within.map_or(HANDSHAKE_WITHIN, |card| card.max(HANDSHAKE_WITHIN));
        if self.launcher.is_some() { crate::acp::FETCHING_START_WITHIN.max(own) } else { own }
    }
}

/// How the agent is to be run for the handshake.
pub fn launch_of(entry: &Entry, dirs: &[PathBuf], by_shell: &HashSet<String>) -> Result<Launch, String> {
    let cwd = crate::procinfo::home().filter(|home| home.is_dir()).unwrap_or_else(crate::os_paths::temp_dir);
    let rest: Vec<String> = entry.command.iter().skip(1).cloned().collect();
    let first = entry.command.first().cloned().unwrap_or_default();
    let launcher = crate::asked::fetches(&first).then(|| first.clone());
    // What the card of the agent says of how long it takes to start, by the same rule that a Thread names its card by (`vendors::acp_vendor`).
    let card_within = crate::vendors::acp_vendor(&entry.command, &entry.name, false).and_then(|card| card.initialize_within_secs).map(Duration::from_secs);
    // The program of the command, which is not always the one that has to be installed (`npx` runs an adapter).
    let own = if crate::os_exec::has_separator(&first) { crate::os_fs::is_executable(&expand_home(&first)).then(|| expand_home(&first)) } else { agents::find(&first, dirs) };
    if let Some(program) = own {
        return Ok(Launch { program, args: rest, cwd, launcher, card_within });
    }
    if by_shell.contains(&first) && let Some(shell) = crate::os_paths::login_shell_path() {
        let posix = shell.file_name().and_then(|name| name.to_str()).is_some_and(|name| matches!(name, "zsh" | "bash" | "sh" | "ksh" | "dash"));
        if posix {
            let args = crate::os_shell::command_line(&shell, &first, &rest);
            return Ok(Launch { program: shell, args, cwd, launcher, card_within });
        }
    }
    Err(tr_f!("{first} was not found where programs are looked for", first = first))
}

/// The two requests of the handshake, as lines.
fn request(id: u64, method: &str, params: Value) -> String {
    crate::host::strict_request(method, &params);
    json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params}).to_string()
}

/// What `initialize` says of this side: that nothing is read or written for the agent, and that a sign-in at a terminal can be
/// gone through (so that the agent offers it, which is what the catalogue wants to learn).
fn initialize_params() -> Value {
    json!({
        "protocolVersion": crate::acp::PROTOCOL,
        "clientCapabilities": {"fs": {"readTextFile": false, "writeTextFile": false}, "terminal": false, "auth": {"terminal": true}},
        "clientInfo": {"name": "cursio", "title": "Cursio", "version": env!("CURSIO_VERSION")},
    })
}

/// What a line of the agent's output is: its answer to request `id`, or something else.
enum Said {
    Answer(Result<Value, (i64, String)>),
    Other,
    Printed(String),
}

fn read_line(line: &str, id: u64) -> Said {
    let Ok(value) = serde_json::from_str::<Value>(line.trim()) else {
        return Said::Printed(tidy(line, 200));
    };
    if !value.is_object() {
        return Said::Printed(tidy(line, 200));
    }
    if value.get("id").and_then(Value::as_u64) != Some(id) || value.get("method").is_some() {
        return Said::Other;
    }
    match value.get("error") {
        Some(error) => Said::Answer(Err((
            error.get("code").and_then(Value::as_i64).unwrap_or(0),
            tidy(error.get("message").and_then(Value::as_str).unwrap_or(tr!("it refused")), 200),
        ))),
        None => Said::Answer(Ok(value.get("result").cloned().unwrap_or(Value::Null))),
    }
}

/// What the program printed at its start, which is how a program that is not an agent of ACP shows: the first line of each.
struct Heard {
    out: mpsc::Receiver<Option<String>>,
    errors: mpsc::Receiver<String>,
}

fn first_line_of(text: &str) -> String {
    text.lines().map(|line| tidy(line, 200)).find(|line| !line.is_empty()).unwrap_or_default()
}

/// Whether `pid` has exited, without reaping it (so its PID and process group `pid` cannot be reused before the group is signalled).
#[cfg(unix)]
pub fn has_exited_unreaped(pid: crate::os_process::Pid) -> bool {
    // SAFETY: `info` is zeroed before `waitid`, and `WNOWAIT | WNOHANG` only inspects the child's state without reaping it.
    unsafe {
        let mut info: libc::siginfo_t = std::mem::zeroed();
        libc::waitid(libc::P_PID, pid as libc::id_t, &mut info, libc::WEXITED | libc::WNOHANG | libc::WNOWAIT) == 0 && info.si_signo != 0
    }
}

/// Whether `pid` has exited, without reaping it. On Windows a program that has ended keeps its number for as long as someone holds it, and `Child` holds
/// it until the program is waited for, so the number can be asked (`os_process::seen`: opened for the least that can be asked, then its exit code) and says
/// that the program is not running. Every caller of this waits for the answer in a loop: when it was always `false` the loop ran out its time for a
/// program that had answered long since, and the list of agents said `unknown` of the version of each. A number that cannot be asked after is told as
/// one that has not ended: the caller waits out its time and ends the child itself.
#[cfg(windows)]
pub fn has_exited_unreaped(pid: crate::os_process::Pid) -> bool {
    crate::os_process::seen(pid) == Some(false)
}

/// The handshake itself: runs the program with no terminal, in a group of its own, says `initialize` and (where the agent says that
/// it answers it) `auth/status`, and ends the program and what it started. Nothing else is said to it: no session is asked for and
/// no prompt is sent. Gives up after `within`.
pub fn talk_within(launch: &Launch, within: Duration) -> Reply {
    talk_in(launch, within, None)
}

/// Use the same profile directory as the selected agent. Never change the
/// window's environment to make a one-off handshake.
pub fn talk_in(launch: &Launch, within: Duration, profile: Option<(&str, &Path)>) -> Reply {
    let deadline = Instant::now() + within;
    let mut command = crate::os_exec::command(&launch.program);
    command
        .args(&launch.args)
        .current_dir(&launch.cwd)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .env("TERM", "dumb")
        .env("NO_COLOR", "1")
        .env("PATH", path_for_agents());
    if let Some((key, folder)) = profile {
        command.env(key, folder);
    }
    // A program with no terminal of its own cannot disturb ours, and its group can be ended whole.
    crate::os_process::lead_session(&mut command);
    let mut child = match spawn_until(&mut command, deadline) {
        Ok(child) => child,
        Err(error) => return Reply::Unstarted(tr_f!("it could not be run: {}", crate::io_words::why(&error))),
    };
    let pid = child.id() as crate::os_process::Pid;
    let (Some(mut stdin), Some(stdout), Some(stderr)) = (child.stdin.take(), child.stdout.take(), child.stderr.take()) else {
        let _ = child.kill();
        let _ = child.wait();
        return Reply::Unstarted("it could not be run".to_string());
    };
    let (tx, rx) = mpsc::channel::<Option<String>>();
    std::thread::spawn(move || {
        for line in BufReader::new(stdout.take(64 * 1024)).lines() {
            let Ok(line) = line else { break };
            if tx.send(Some(line)).is_err() {
                break;
            }
        }
        let _ = tx.send(None);
    });
    let (err_tx, errors) = mpsc::channel::<String>();
    std::thread::spawn(move || {
        let mut text = String::new();
        let _ = stderr.take(16 * 1024).read_to_string(&mut text);
        let _ = err_tx.send(text);
    });
    let heard = Heard { out: rx, errors };
    let mut reaped = false;
    let reply = converse(&mut stdin, &heard, within, &mut child, pid, &mut reaped);
    drop(stdin);
    if !reaped {
        // What the program started is ended with it, and what is left holding a pipe is not waited for.
        // `child` has not been reaped yet, so `pid` is still the number of the group that `lead_session` made of it.
        let _ = crate::os_process::kill_hard_group(pid);
        let _ = child.kill();
        let _ = child.wait();
    }
    reply
}

/// The conversation: what is said to the agent, and what is made of what it says.
fn converse(
    stdin: &mut std::process::ChildStdin,
    heard: &Heard,
    within: Duration,
    child: &mut std::process::Child,
    pid: crate::os_process::Pid,
    reaped: &mut bool,
) -> Reply {
    let deadline = Instant::now() + within;
    let mut printed = String::new();
    if writeln!(stdin, "{}", request(1, "initialize", initialize_params())).and_then(|()| stdin.flush()).is_err() {
        // It has gone, or has shut its input, before it was told anything. It will not answer, but it may have printed what it is
        // (a program that prints its usage and ends needs a few milliseconds, and this thread may not run for as long). So it is
        // ended first, which closes the pipe, and what it printed is read before it is said to have ended without a word.
        let end = ended(heard, child, pid, reaped);
        read_rest(heard, 1, Instant::now() + crate::gitops::GRACE, &mut printed);
        return if printed.is_empty() { end } else { Reply::NotAcp(printed) };
    }
    let answer = match wait_for_answer(heard, 1, deadline, &mut printed, pid) {
        Wait::Answer(answer) => answer,
        Wait::Closed => return if printed.is_empty() { ended(heard, child, pid, reaped) } else { Reply::NotAcp(printed) },
        Wait::Late => return Reply::Silent,
    };
    let result = match answer {
        Ok(result) => result,
        Err((code, message)) if wants_signing_in(code, &message) => return Reply::AuthRequired(message),
        Err((_, message)) => return Reply::Refused(message),
    };
    let ways = ways_of(&result);
    let who = who_of(&result);
    // An agent that says that it can say whether it is signed in is asked, which is a question and changes nothing.
    let mut signed_in = None;
    let mut not_required = false;
    if answers_status(&result)
        && writeln!(stdin, "{}", request(2, "auth/status", json!({}))).and_then(|()| stdin.flush()).is_ok()
        && let Wait::Answer(Ok(status)) = wait_for_answer(heard, 2, deadline, &mut printed, pid)
    {
        signed_in = signed_in_of(&status);
        not_required = is_not_required(&status);
    }
    Reply::Initialized { who, ways, signed_in, not_required }
}

enum Wait {
    Answer(Result<Value, (i64, String)>),
    /// The agent's output ended.
    Closed,
    Late,
}

fn wait_for_answer(heard: &Heard, id: u64, deadline: Instant, printed: &mut String, pid: crate::os_process::Pid) -> Wait {
    let mut saw_exit = false;
    loop {
        let Some(left) = deadline.checked_duration_since(Instant::now()) else {
            return Wait::Late;
        };
        let step = if saw_exit { left.min(Duration::from_millis(50)) } else { left.min(Duration::from_millis(20)) };
        match heard.out.recv_timeout(step) {
            Ok(Some(line)) => match read_line(&line, id) {
                Said::Answer(answer) => return Wait::Answer(answer),
                Said::Printed(text) => {
                    if printed.is_empty() {
                        *printed = text;
                    }
                }
                Said::Other => {}
            },
            Ok(None) | Err(mpsc::RecvTimeoutError::Disconnected) => return Wait::Closed,
            Err(mpsc::RecvTimeoutError::Timeout) => {
                if saw_exit {
                    // The child itself has exited, so any remaining writer on stdout is a background grandchild in its
                    // group; ending the group closes the pipe so the reader thread can flush what the child printed.
                    // `child` has not been reaped yet, so `pid` is still the number of its process group.
                    let _ = crate::os_process::kill_hard_group(pid);
                    return match read_rest(heard, id, deadline.min(Instant::now() + crate::gitops::GRACE), printed) {
                        Some(answer) => Wait::Answer(answer),
                        None => Wait::Closed,
                    };
                }
                if has_exited_unreaped(pid) {
                    saw_exit = true;
                }
            }
        }
    }
}

/// What the thread that reads the program's output still has to give once the program has gone and its group has been ended: every
/// line up to the end of the output, and no longer than `until` in all. The end comes as soon as that thread has run (nothing holds
/// the pipe open any more), so this waits for the thread and not for a clock: a program that prints one line and exits is told by
/// the line however late the thread is, and only what holds the pipe from a session of its own is waited out and given up on.
/// Gives the answer to request `id` when it was among the lines; the first line that is no message is kept in `printed`.
fn read_rest(heard: &Heard, id: u64, until: Instant, printed: &mut String) -> Option<Result<Value, (i64, String)>> {
    while let Some(left) = until.checked_duration_since(Instant::now()) {
        match heard.out.recv_timeout(left) {
            Ok(Some(line)) => match read_line(&line, id) {
                Said::Answer(answer) => return Some(answer),
                Said::Printed(text) if printed.is_empty() => *printed = text,
                _ => {}
            },
            Ok(None) | Err(_) => break,
        }
    }
    None
}

/// The agent ended before it answered: how, and what it printed on its error output (given a moment to arrive).
fn ended(heard: &Heard, child: &mut std::process::Child, pid: crate::os_process::Pid, reaped: &mut bool) -> Reply {
    let until = Instant::now() + Duration::from_millis(1000);
    let exited = loop {
        if has_exited_unreaped(pid) {
            break true;
        }
        if Instant::now() < until {
            std::thread::sleep(Duration::from_millis(10));
        } else {
            break false;
        }
    };
    // Signal the group before reaping `child` so `pid` cannot have been reused by the OS, and so nothing in the group
    // holds the error pipe open while we wait for the reader thread.
    // `child` has not been waited on yet, so `pid` is still the number of its process group.
    let _ = crate::os_process::kill_hard_group(pid);
    let code = if exited {
        child.wait().ok().and_then(|status| status.code())
    } else {
        let _ = child.kill();
        let _ = child.wait();
        None
    };
    *reaped = true;
    let printed = heard
        .errors
        .recv_timeout(Duration::from_secs(2))
        .map(|text| first_line_of(&text))
        .unwrap_or_default();
    Reply::Ended { code, printed }
}

/// The PATH an agent is asked with: this program's, and the places that tools of this kind install to (a window that was opened
/// from the Dock has a bare one).
pub fn path_for_agents() -> std::ffi::OsString {
    std::env::join_paths(agents::search_dirs()).unwrap_or_default()
}

/// The PATH that the program of an agent is asked its version, and whether it is signed in, with: `path_for_agents`, and last the folder that the program stands in, where the Node or Bun that
/// runs it is when a manager keeps one for each version. An agent that npm or bun installed is a script that asks `env` for its interpreter, and an app opened from the Dock has a PATH with
/// none: every such question ended with `env: node: No such file or directory`, and the agent was shown with no version and no word of its sign-in. None where the folders cannot be
/// joined into a PATH (the program then inherits the process's, as it always did).
pub fn path_for_agent_at(program: &Path) -> Option<std::ffi::OsString> {
    let mut dirs = agents::search_dirs();
    if let Some(own) = program.parent().filter(|own| own.is_absolute())
        && !dirs.iter().any(|dir| dir == own)
    {
        dirs.push(own.to_path_buf());
    }
    std::env::join_paths(dirs).ok()
}

/// The handshake with the time that is allowed (`Launch::within`).
pub fn talk(launch: &Launch) -> Reply {
    talk_within(launch, launch.within())
}

/// What a check found: how the agent stands, and what it said (the ways it offers to sign in are what Sign in uses).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Checked {
    pub state: State,
    pub reply: Option<Reply>,
    /// What the agent calls itself, with its version, where it said.
    pub who: Option<String>,
    pub ways: Vec<Way>,
}

/// Asks an agent, when the person pressed Check. An agent that is not here, and one that has a screen only (it has no ACP to
/// ask), is not asked. `talk` is what asks: `talk` above, or a stand-in in a test.
pub fn check(entry: &Entry, dirs: &[PathBuf], by_shell: &HashSet<String>, signed_here: bool, talk: &dyn Fn(&Launch) -> Reply) -> Checked {
    let nothing = |state: State| Checked { state, reply: None, who: None, ways: Vec::new() };
    let here = probe(entry, dirs, by_shell);
    if here == State::NotFound || entry.kind == Kind::TerminalOnly {
        return nothing(here);
    }
    let launch = match launch_of(entry, dirs, by_shell) {
        Ok(launch) => launch,
        Err(why) => return nothing(State::Failed(why)),
    };
    let reply = talk(&launch);
    let (mut who, ways) = match &reply {
        Reply::Initialized { who, ways, .. } => (who.clone(), ways.clone()),
        _ => (None, Vec::new()),
    };
    if matches!(reply, Reply::Initialized { who: None, .. })
        && let Some(preset) = preset_of_its_program(entry)
    {
        who = preset.check_version(dirs);
    }
    let state = match (&reply, &launch.launcher) {
        // It had the whole wait of a launcher and the 15 s of `state_after` would be untrue: it says what usually holds a launcher up,
        // in the words that a Thread ends with (the row has Check to try again, so no button is named).
        (Reply::Silent, Some(launcher)) => State::Failed(crate::acp::launcher_silent_words(launcher, "")),
        // The same for a card that says its start is long: it had that wait, and the line names it.
        (Reply::Silent, None) if launch.within() != HANDSHAKE_WITHIN => {
            State::Failed(tr_f!("it did not answer in {}", crate::elapsed::span(launch.within().as_secs())))
        }
        _ => state_after(&reply, signed_here),
    };
    Checked { state, reply: Some(reply), who, ways }
}

#[derive(Clone, PartialEq, Eq)]
struct LearnedKey {
    id: String,
    command: Vec<String>,
    cwd: Option<String>,
    env: Vec<(String, Option<std::ffi::OsString>)>,
}

fn learned_key(entry: &Entry) -> LearnedKey {
    let env = entry
        .auth
        .iter()
        .filter_map(|hint| match hint {
            AuthHint::EnvVar(name) => Some((name.clone(), std::env::var_os(name))),
            _ => None,
        })
        .collect();
    LearnedKey { id: entry.id.clone(), command: entry.command.clone(), cwd: entry.cwd.clone(), env }
}

/// What Check learned of each agent, kept while Cursio runs: the window of the settings is made new each time it is opened, and
/// the palette lists the agents that are ready first by what was learned. Keyed by the launch that was checked so an agent whose
/// command, arguments, folder or environment variables changed does not keep its old standing.
static LEARNED: std::sync::Mutex<Vec<(LearnedKey, Checked, std::time::Instant)>> = std::sync::Mutex::new(Vec::new());

/// Keeps what a check found, in the place of what was found before for that agent, with the time it was found.
pub fn remember(entry: &Entry, checked: &Checked) {
    let key = learned_key(entry);
    if let Ok(mut learned) = LEARNED.lock() {
        learned.retain(|(known, _, _)| known.id != key.id);
        learned.push((key, checked.clone(), std::time::Instant::now()));
    }
}

/// Login and logout can change readiness without changing the launch key.
pub fn forget_login(entry: &Entry) {
    if let Ok(mut learned) = LEARNED.lock() {
        learned.retain(|(key, _, _)| key.id != entry.id);
    }
}

/// What a check of this run found for `entry`, if its launch has not changed since.
pub fn remembered_for(entry: &Entry) -> Option<Checked> {
    let key = learned_key(entry);
    LEARNED
        .lock()
        .ok()
        .and_then(|learned| learned.iter().find(|(known, _, _)| *known == key).map(|(_, checked, _)| checked.clone()))
}

/// Whether a check that was made after `since` found `entry` ready: the one fact that takes back what a Thread told of its agent before it (`workspace::sign_in_memory`: the card
/// that said it was not signed in is older than a check that says nothing more is wanted).
pub fn found_ready_since(entry: &Entry, since: std::time::Instant) -> bool {
    let key = learned_key(entry);
    LEARNED
        .lock()
        .ok()
        .is_some_and(|learned| learned.iter().any(|(known, checked, at)| *known == key && checked.state == State::Ready && *at > since))
}

/// How an agent stands: not found where its program is not, else what a check learned of it, else that it is found.
pub fn standing(entry: &Entry, dirs: &[PathBuf], by_shell: &HashSet<String>) -> State {
    standing_after(entry, probe(entry, dirs, by_shell))
}

/// `standing` as a draw of the window asks it: by what the window last heard of the folders (`probe_kept`), which waits for no disk.
pub fn standing_kept(entry: &Entry, by_shell: &HashSet<String>) -> State {
    standing_after(entry, probe_kept(entry, by_shell))
}

/// What a check of this run learned of `entry` where its program is `seen` to be here.
fn standing_after(entry: &Entry, seen: State) -> State {
    if seen == State::NotFound {
        return seen;
    }
    remembered_for(entry).map(|checked| checked.state).unwrap_or(seen)
}

/// A sign on this Mac that an agent is signed in: a file it keeps (with more in it than `{}`: `firstrun::sign_in_file_there`) or a
/// variable it reads is there, for the agents that the first run knows how to look for. Nothing is opened or read.
pub fn signed_in_evidence(entry: &Entry, home: Option<&Path>) -> bool {
    let Some(agent) = known_to_the_first_run(&entry.name) else {
        return false;
    };
    let var_set = |name: &str| std::env::var_os(name).is_some_and(|value| !value.is_empty());
    let file_there = firstrun::sign_in_file_of(agent, home);
    firstrun::signed_in_from(&firstrun::check_of(agent), &var_set, &file_there, None) == Some(true)
}

/// Whether `named` (what the settings say is the default chat agent, for the folder asked of: `View::default_chat_agent`) is this entry:
/// by its name, however it is cased, or by its id.
pub fn is_default(entry: &Entry, named: Option<&str>) -> bool {
    let named = named.map(str::trim).unwrap_or_default();
    let named_slug = slug(named);
    !named.is_empty()
        && !entry.id.is_empty()
        && ((!named_slug.is_empty() && named_slug == entry.id) || entry.name.eq_ignore_ascii_case(named))
}

/// The agent that New Chat starts: the one `named` says (by name or id; it is the general setting, or a project's own where the chat
/// starts in its folder), when it is in the catalogue and speaks ACP; else the first that is ready, and else the first that is found.
pub fn default_of<'a>(entries: &'a [Entry], named: Option<&str>, state_of: &dyn Fn(&Entry) -> State) -> Option<&'a Entry> {
    let usable = |entry: &&Entry| entry.kind == Kind::Acp && state_of(entry).can_start();
    entries.iter().filter(usable).find(|entry| is_default(entry, named)).or_else(|| entries.iter().filter(usable).min_by_key(|entry| state_of(entry).rank()))
}

/// The agents a chat can be picked from (New Chat with... in the palette), best first: the default, then the ones that are ready,
/// then those that wait for a sign-in, then those that are only found; what is equally good keeps the order of the catalogue.
/// An agent that is not here, or has no chat, is not offered. Each comes with its state and whether it is the default.
pub fn picking_order<'a>(entries: &'a [Entry], named: Option<&str>, state_of: &dyn Fn(&Entry) -> State) -> Vec<(&'a Entry, State, bool)> {
    let mut rows: Vec<(&Entry, State, bool)> = entries
        .iter()
        .filter(|entry| entry.kind == Kind::Acp)
        .map(|entry| (entry, state_of(entry), is_default(entry, named)))
        .filter(|(_, state, _)| state.can_start())
        .collect();
    rows.sort_by_key(|(_, state, default)| (!*default, state.rank()));
    rows
}

/// Whether the entry is Cursor Agent's and the program it runs is the file that Grok's runs too on this Mac (`kind::is_grok_here`): Cursor is Grok Build since 2026-11-30, so a list that OFFERS an agent
/// shows that one program once, under Grok's entry, and not twice under two names. Only offering lists ask it: the entry stays in the catalogue, so that what names it (a saved profile, a Thread
/// that runs under it, the default agent of a folder) still finds it, and so do the first run's setup, the doctor and `Leave`. Nothing is folded for an entry of the person's own, whatever it runs,
/// and nothing for a window on another computer, whose files this Mac does not see (the caller says so: it is the one that knows the window).
pub fn is_folded(entry: &Entry) -> bool {
    !entry.own && crate::vendors::by_name(&entry.name) == Some(crate::vendors::VendorId::Cursor) && crate::vendors::cursor::kind::is_grok_here()
}

/// One coding agent as `cursio agent list` reports it: one of the cards (the agents Cursio knows), or (b860) an agent that is no card, which the person added in the
/// config or which the table of `agents.rs` knows and which is installed. For a card `command` is its program; for the others it is the command
/// line as the window would start it, which is what `agent start` is given to start it in the same way.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RosterEntry {
    pub id: String,
    pub name: String,
    pub command: String,
    pub installed: bool,
    pub version: Option<String>,
    pub opens: &'static str,
    pub signed_in: &'static str,
    pub models: Option<Vec<String>>,
}

/// The command-line flag a Terminal helper takes for `--model`, where the agent's CLI has one on this computer (OpenCode's has it only where its program is read as the 1 line: its
/// 2 line has none, and a program that is not read yet is not told one).
pub fn terminal_model_flag(vendor: crate::vendors::VendorId) -> Option<&'static str> {
    vendor.spec().terminal_model_flag_read()
}

fn known_models_for(vendor: crate::vendors::VendorId, home: Option<&Path>) -> Option<Vec<String>> {
    if vendor != crate::vendors::VendorId::Omp {
        return None;
    }
    let cfg = match home {
        Some(home) => crate::acp::omp_rpc::OmpModelConfig::load_from_dir(&home.join(".omp").join("agent")),
        None => crate::acp::omp_rpc::OmpModelConfig::load(),
    };
    let mut models: Vec<String> = Vec::new();
    for model in cfg
        .roles
        .values()
        .chain(cfg.presets.iter().flat_map(|preset| preset.roles.values()))
    {
        let trimmed = model.trim();
        if !trimmed.is_empty() && !models.iter().any(|existing| existing == trimmed) {
            models.push(trimmed.to_string());
        }
    }
    (!models.is_empty()).then_some(models)
}

pub fn signed_in_for_roster(
    vendor: crate::vendors::VendorId,
    binary_path: Option<&Path>,
    version_responded: bool,
    home: Option<&Path>,
    within: Duration,
) -> &'static str {
    let agent = welcome::Agent::from(vendor);
    let check = firstrun::check_of(agent);
    let var_set = |name: &str| std::env::var_os(name).is_some_and(|value| !value.is_empty());
    let file_there = firstrun::sign_in_file_of(agent, home);
    if firstrun::signed_in_from(&check, &var_set, &file_there, None) == Some(true) {
        return "yes";
    }
    if version_responded
        && let Some(cmd) = check.command
        && !cmd.is_empty()
        && let Some(path) = binary_path
        && let Some((ok, stdout_text, stderr_text)) = output_of_binary_within(path, cmd, within)
    {
        let combined = if stderr_text.is_empty() {
            stdout_text
        } else {
            format!("{stdout_text}\n{stderr_text}")
        };
        // A card that names how the words of its command are read (it ends 0 whether the person is signed in or not) is read so, and by nothing else.
        if check.reads != crate::vendors::first_hour::Reads::ExitCode {
            return match ok.then(|| check.reads.says(&combined)).flatten() {
                Some(true) => "yes",
                Some(false) => "no",
                None => "unknown",
            };
        }
        let lower = combined.to_ascii_lowercase();
        if combined.contains("\"loggedIn\": false")
            || combined.contains("\"loggedIn\":false")
            || lower.contains("not logged in")
            || lower.contains("not signed in")
            || lower.contains("logged out")
            || lower.contains("unauthenticated")
            || lower.contains("login required")
        {
            return "no";
        }
        if combined.contains("\"loggedIn\": true")
            || combined.contains("\"loggedIn\":true")
            || lower.contains("logged in")
        {
            return "yes";
        }
        let ran = firstrun::Ran::Ended {
            code: Some(if ok { 0 } else { 1 }),
            first_line: first_line_of(&combined),
        };
        return match firstrun::signed_in_from(&check, &var_set, &file_there, Some(&ran)) {
            Some(true) => "yes",
            Some(false) => "no",
            None => "unknown",
        };
    }
    "unknown"
}

#[path = "catalogue_versions.rs"]
mod versions;

/// The words of the first row of `spec`'s `known_bad` that covers the version that the agent's own program says it is, or none (`fix164`, A3). The
/// program is the card's first binary that `dirs` has; its `--version` is asked for within `within`, and kept for the file it was in `kept` (as the
/// list of Agents does, so a person's window starts it at most once for each file). Only a card that has rows is asked about, so no other program is
/// started for this; a program that says no version, or fails, is in no window.
pub fn known_bad_with(spec: &crate::vendors::VendorSpec, dirs: &[PathBuf], within: Duration, kept: Option<&Path>) -> Option<&'static str> {
    // The rows that the card has built in come first, and the file of known bad versions adds to them (`known_bad_file`): an agent that has neither is
    // not asked for its version at all.
    let more = crate::known_bad_file::rows_for(spec);
    if spec.known_bad.is_empty() && more.is_empty() {
        return None;
    }
    let path = crate::agents::find(spec.tui_binary, dirs)?;
    let versions = kept.map(versions::Versions::open);
    let ask = || version_of_binary_within(&path, spec.version_args.unwrap_or(&["--version"]), within);
    let said = match versions.as_ref() {
        Some(versions) => versions.version_of(&path, ask),
        None => ask(),
    };
    if let Some(versions) = versions.as_ref() {
        versions.save();
    }
    let version = crate::update_check::agents::installed_in(&said?)?;
    bad_words_in(spec, &more, &version)
}

/// The words of the first row that covers `version`: the card's own rows first, then the rows of the file (`more`, `known_bad_file::rows_for`).
fn bad_words_in(spec: &crate::vendors::VendorSpec, more: &[crate::known_bad_file::Row], version: &str) -> Option<&'static str> {
    spec.known_bad.iter().find(|row| row.covers(version)).map(|row| row.words).or_else(|| crate::known_bad_file::words_in(more, spec.id, version))
}

/// The words of the first row of `spec`'s `known_bad` (the card's, then the file's) that covers `version`, or none: whether a version that is named, not one that runs here, is one that the card
/// knows not to work. It reads the kept file of rows, so it is asked for off the window's frames.
pub fn known_bad_words_for(spec: &crate::vendors::VendorSpec, version: &str) -> Option<&'static str> {
    if !has_known_bad(spec) {
        return None;
    }
    bad_words_in(spec, &crate::known_bad_file::rows_for(spec), version)
}

/// Whether an update mends the version of `spec` that is known not to work: it does not where the NEWEST version that the check named is itself one that the card knows not to work, for the update
/// fetches that one (Gemini CLI 0.72.1 was the newest and was inside its own window, and the Agents page offered an `Update` that gave the same version back). Where the newest version is not known (the
/// look is off, or has not run, or its feed named nothing) the update is offered as it always was.
pub fn update_mends(spec: &crate::vendors::VendorSpec, newest: Option<&str>) -> bool {
    newest.is_none_or(|newest| known_bad_words_for(spec, newest).is_none())
}

/// What `ask` says of the program at `program`, kept in `file` while the program is the file it was (its path, size and time of change) and for a
/// day at the most, as its `--version` is (`versions`): for a question that costs a start of the program too, and that a NEW process would otherwise
/// put again and again (fix209: whether omp's own `--help` lists a mode, which every Thread of omp asked in its own process before it started omp).
/// An `ask` that finds nothing keeps nothing; a file that cannot be read or written is no error, `ask` is run as it was before the file was thought of.
pub fn said_once(file: &Path, program: &Path, ask: impl FnOnce() -> Option<String>) -> Option<String> {
    let versions = versions::Versions::open(file);
    let said = versions.version_of(program, ask);
    versions.save();
    said
}

/// Drops what the kept file holds of the version of `program`, when an update of it has ended: the answer is kept by the size and the time of change of the file, which an update can leave as they
/// were, and the next list asks the program again. A file that cannot be read or written is no error.
pub fn forget_version_of(program: &Path) {
    #[cfg(any(test, test_support))]
    FORGOTTEN.with_borrow_mut(|forgotten| forgotten.push(program.to_path_buf()));
    let versions = versions::Versions::open(&versions::file());
    versions.forget(program);
    versions.save();
}

#[cfg(any(test, test_support))]
thread_local! {
    static FORGOTTEN: std::cell::RefCell<Vec<PathBuf>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// The programs whose kept version this thread has let go of (`forget_version_of`), in the order it did: what a test of an update asks, where the update runs on the test's own thread.
#[cfg(all(any(test, test_support), unix))]
pub fn forgotten_here() -> Vec<PathBuf> {
    FORGOTTEN.with_borrow(Clone::clone)
}

/// Whether any version of the agent of `spec` is known not to work, in the rows of its card or in the file (`known_bad_file`): only an agent that has
/// a row has its program asked for its version, for the Agents page and for the line of a silent start.
pub fn has_known_bad(spec: &crate::vendors::VendorSpec) -> bool {
    !spec.known_bad.is_empty() || !crate::known_bad_file::rows_for(spec).is_empty()
}

#[cfg(any(test, test_support))]
thread_local! {
    static SEARCH_IN_TESTS: std::cell::RefCell<Option<Vec<PathBuf>>> = const { std::cell::RefCell::new(None) };
}

/// A test that wants `known_bad_in` to read a stand-in gives the folders of its own for its thread; with none given, a test starts no program at
/// all, so no real agent is ever asked for its version.
#[cfg(any(test, test_support))]
#[cfg(unix)]
pub fn search_in_tests(dirs: Option<Vec<PathBuf>>) {
    SEARCH_IN_TESTS.set(dirs);
}

/// `known_bad_with` for the person's own `PATH` and the versions that Cursio keeps (what the window asks, off its own thread).
#[cfg(not(any(test, test_support)))]
pub fn known_bad_in(spec: &crate::vendors::VendorSpec) -> Option<&'static str> {
    known_bad_with(spec, &crate::agents::search_dirs(), VERSION_WITHIN, Some(&versions::file()))
}

/// The same under a test: only the folders that the test gave (`search_in_tests`), nothing kept, and a long time for a stand-in to answer.
#[cfg(any(test, test_support))]
pub fn known_bad_in(spec: &crate::vendors::VendorSpec) -> Option<&'static str> {
    let dirs = SEARCH_IN_TESTS.with_borrow(Clone::clone)?;
    known_bad_with(spec, &dirs, Duration::from_secs(30), None)
}

/// The coding agents Cursio knows, probed on `PATH` and in `HOME`, and then the agents that are no card (`rows_after_the_nine`, a name that the
/// cards have outgrown: it is the rows after every card). What a program
/// said of its version is kept in Cursio's folder (see `versions`), so that the next list does not start it again while it is the same file.
pub fn agent_roster(config: &Config) -> Vec<RosterEntry> {
    let dirs = crate::agents::search_dirs();
    let home = crate::os_paths::home_var().map(PathBuf::from);
    agent_roster_with(config, &dirs, home.as_deref(), VERSION_WITHIN, Some(&versions::file()))
}

/// The coding agents Cursio knows, probed in `dirs` and `home`, each program given `within` to say its version and whether it is
/// signed in (what does not answer in time is shown as unknown). A person's window waits `VERSION_WITHIN`; a test hands a long time,
/// for a program that has never run before is looked at by the system's security software one at a time over the whole Mac, so
/// when many tests start such programs at once the last of them waits for seconds, and a test asks what a program says and not how
/// soon it starts. Only the tests ask for the list with nothing kept: the window and the verb take `agent_roster`.
#[cfg(any(test, test_support))]
pub fn agent_roster_in(config: &Config, dirs: &[PathBuf], home: Option<&Path>, within: Duration) -> Vec<RosterEntry> {
    agent_roster_with(config, dirs, home, within, None)
}

/// `agent_roster_in`, with the file that the answers of `--version` are kept in (`None`: nothing is kept, every program is asked). Each
/// program is asked on a thread of its own with its own `within` (a script shim on Windows has the longer one that `version_within_for` says), so the
/// list takes as long as the slowest program and not the sum of them (a program that does not answer in time says `version unknown`, as it did); a
/// program that is the file it was when it said its version is not asked at all. A file that cannot be read or written is no error.
pub fn agent_roster_with(
    config: &Config,
    dirs: &[PathBuf],
    home: Option<&Path>,
    within: Duration,
    kept: Option<&Path>,
) -> Vec<RosterEntry> {
    let versions = kept.map(versions::Versions::open);
    let versions = versions.as_ref();
    let candidates = crate::agents::candidates(config);
    let mut programs: Vec<&str> = candidates.iter().flat_map(crate::agents::Agent::programs).collect();
    for vendor in crate::vendors::VendorId::ALL {
        programs.push(vendor.spec().tui_binary);
    }
    programs.push("npx");
    programs.sort_unstable();
    programs.dedup();
    let found = crate::agents::installed(&programs, dirs);
    let mut roster: Vec<RosterEntry> = std::thread::scope(|scope| {
        let handles: Vec<_> = crate::vendors::VendorId::ALL
            .iter()
            .copied()
            .map(|vendor| {
                let found = &found;
                scope.spawn(move || {
                    let spec = vendor.spec();
                    let binary_path = crate::agents::find(spec.tui_binary, dirs);
                    let installed = binary_path.is_some();
                    // A script shim on Windows is given longer than a plain program, for its version and for its sign-in alike (`version_within_for`).
                    let within = binary_path.as_deref().map_or(within, |path| version_within_for(path, cfg!(windows), within));
                    let version = binary_path.as_deref().and_then(|path| {
                        let ask = || version_of_binary_within(path, spec.version_args.unwrap_or(&["--version"]), within);
                        match versions {
                            Some(versions) => versions.version_of(path, ask),
                            None => ask(),
                        }
                    });
                    let words = [spec.tui_binary.to_string()];
                    let opens = if installed {
                        match crate::agents::start_line(&words, config, found) {
                            crate::agents::StartLine::Thread(_) => "Thread",
                            crate::agents::StartLine::AsGiven(_) => "Terminal",
                        }
                    } else {
                        let mut hypothetical = found.clone();
                        hypothetical.insert(spec.tui_binary.to_string());
                        hypothetical.insert("npx".to_string());
                        match crate::agents::start_line(&words, config, &hypothetical) {
                            crate::agents::StartLine::Thread(_) => "Thread",
                            crate::agents::StartLine::AsGiven(_) => "Terminal",
                        }
                    };
                    let signed_in = signed_in_for_roster(
                        vendor,
                        binary_path.as_deref(),
                        version.is_some(),
                        home,
                        within,
                    );
                    let models = known_models_for(vendor, home);
                    RosterEntry {
                        id: spec.key.to_string(),
                        name: spec.display_name.to_string(),
                        command: spec.tui_binary.to_string(),
                        installed,
                        version,
                        opens,
                        signed_in,
                        models,
                    }
                })
            })
            .collect();
        handles.into_iter().filter_map(|handle| handle.join().ok()).collect()
    });
    let others = rows_after_the_nine(&candidates, &found, &roster);
    roster.extend(others);
    if let Some(versions) = versions {
        versions.save();
    }
    roster
}

/// The agents that are no card, as the rows that follow the cards' rows (`nine`, a name that the cards have outgrown) (b860): the person's own `[[agents]]` first, in the order of the config and
/// listed whether or not the program is there (the window lists them so), then the agents of the table of `agents.rs` and the programs the person
/// named, which are listed only where the program is found (the window's own list, `agents::available`). A row has the shape of a card's, with
/// what Cursio does not know left as it says nothing: the program of an agent that is no card is NEVER run to ask for its version (it may be
/// anything the person wrote, and `--version` is a question only a known program answers), so the version is not known, and neither are its
/// sign-in and its models. A candidate that is a card is the card's row already: its name is a card's (`Claude Code`, `codex`), or it is no entry of the person's own
/// but a row of the table or a program found on the folders, and its program is one of a card's. An entry of the person's own that has a name of its own and runs
/// a card's program (a wrapper, a profile with flags of its own) is NOT the card: it is listed under its own name with the line that starts it, which names the
/// card's program, as the window lists it (b884, `fix204` t2); it was dropped here, so `agent list` and the tool `agent_list` never said its name. An id that is
/// listed is not listed twice.
fn rows_after_the_nine(candidates: &[Agent], found: &HashSet<String>, nine: &[RosterEntry]) -> Vec<RosterEntry> {
    let is_a_card = |agent: &Agent| {
        crate::vendors::by_key(&agent.name).is_some()
            || (!agent.listed && agent.binaries().into_iter().chain(agent.programs()).any(|program| crate::vendors::by_binary(program).is_some()))
    };
    let mut listed = agents::available(candidates, found, true);
    // A stable sort: the person's own agents come first, each group in the order it already had.
    listed.sort_by_key(|agent| !agent.listed);
    let mut rows: Vec<RosterEntry> = Vec::new();
    for agent in listed {
        if is_a_card(&agent) {
            continue;
        }
        let program = agent.needs().unwrap_or(agent.command.as_str());
        let id = Some(id_of(&agent.name)).filter(|id| !id.is_empty()).or_else(|| Some(id_of(program)).filter(|id| !id.is_empty()));
        let Some(id) = id else { continue };
        if nine.iter().chain(&rows).any(|row| row.id == id) {
            continue;
        }
        rows.push(RosterEntry {
            id,
            name: agents::plain(&agent.name).to_string(),
            command: agent.command.clone(),
            // A program that the entry names by a path is not looked for on the folders (`agents::installed` leaves a name with a slash out): it is there when the file is.
            installed: agent.needs().is_some_and(|program| found.contains(program) || (program.contains('/') && crate::os_fs::is_executable(Path::new(program)))),
            version: None,
            opens: if agents::form_of(&agent.command) == Form::Chat { "Thread" } else { "Terminal" },
            signed_in: "unknown",
            models: None,
        });
    }
    rows
}

/// A name as an id: its letters and digits in lower case, and anything between two runs of them as one `-` (`Zq Helper` is `zq-helper`). A name
/// of other alphabets has none, and the caller takes the program's.
fn id_of(name: &str) -> String {
    let mut id = String::new();
    for ch in name.chars() {
        if ch.is_ascii_alphanumeric() {
            id.push(ch.to_ascii_lowercase());
        } else if !id.is_empty() && !id.ends_with('-') {
            id.push('-');
        }
    }
    id.trim_end_matches('-').to_string()
}

#[cfg(test)]
#[path = "catalogue_roster_tests.rs"]
mod roster_tests;

#[cfg(test)]
#[path = "catalogue_versions_tests.rs"]
mod versions_tests;

#[cfg(test)]
#[path = "catalogue_talk_tests.rs"]
mod talk_tests;

#[cfg(all(test, windows))]
#[path = "catalogue_probe_tests.rs"]
mod probe_tests;

#[cfg(test)]
#[path = "catalogue_launcher_tests.rs"]
mod launcher_tests;

#[cfg(test)]
#[path = "catalogue_install_tests.rs"]
mod install_tests;
#[cfg(test)]
#[path = "catalogue_known_bad_tests.rs"]
mod known_bad_tests;
#[cfg(test)]
#[path = "catalogue_roster_others_tests.rs"]
mod roster_others_tests;

#[cfg(test)]
#[path = "catalogue_roster_own_names_tests.rs"]
mod roster_own_names_tests;

#[cfg(test)]
#[path = "catalogue_status_tests.rs"]
mod status_tests;

#[cfg(test)]
#[path = "catalogue_roster_status_tests.rs"]
mod roster_status_tests;

#[cfg(test)]
mod hostile_tests;

// A built-in agent whose program the person says (`[agent_program]`): the line is the command that starts it, and a line that is not a program is told.
#[cfg(test)]
#[path = "catalogue_program_tests.rs"]
mod program_tests;

// The program of an agent of one's own on a Windows: a path from a drive, with the spaces in it, is a program there.
#[cfg(test)]
#[path = "catalogue_windows_program_tests.rs"]
mod windows_program_tests;

// The Check of an agent whose card says that its start is long waits as long as a Thread does.
#[cfg(test)]
#[path = "catalogue_card_wait_tests.rs"]
mod card_wait_tests;

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(windows)]
    mod on_windows;

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("cursio-catalogue-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// A program of a test's own: a shell script, never an agent. Staged by `testkit::stage`, which says how it is whole under
    /// its name and why no other thread's `fork` holds it open for writing when this returns.
    #[cfg(unix)]
    fn stand_in(dir: &Path, name: &str, body: &str) -> PathBuf {
        crate::testkit::stage::executable(&dir.join(name), format!("#!/bin/sh\n{body}\n"))
    }

    /// `stand_in` for a test that runs on both systems: the script `body` on a Unix (the text that `stand_in` stages, staged as it stages it), and on Windows the lines `windows` of a
    /// batch file `NAME.cmd` (`stage_windows::program`). The path that comes back is the program's: `dir/name` on a Unix, `dir/name.cmd` on Windows.
    fn stand_in_for(dir: &Path, name: &str, body: &str, windows: &str) -> PathBuf {
        crate::testkit::stage_windows::program(dir, name, &format!("#!/bin/sh\n{body}\n"), windows)
    }

    fn own(name: &str, command: &str, args: &[&str], env: &[&str]) -> AcpAgentConfig {
        AcpAgentConfig {
            name: name.into(),
            command: command.into(),
            args: args.iter().map(|word| word.to_string()).collect(),
            env: env.iter().map(|word| word.to_string()).collect(),
            cwd: None,
        }
    }

    fn config_with(own_acp: Vec<AcpAgentConfig>) -> Config {
        Config { own_acp, ..Config::default() }
    }

    #[test]
    fn the_agents_cursio_knows_are_in_the_catalogue_once_each_with_what_runs_a_chat_with_them() {
        let entries = builtin();
        assert!(entries.len() >= 40, "{}", entries.len());
        let mut ids = HashSet::new();
        for entry in &entries {
            assert!(ids.insert(entry.id.clone()), "{} is there twice", entry.id);
            assert!(!entry.command.is_empty() && !entry.needs.is_empty(), "{}", entry.name);
            assert!(!entry.own);
            // Mended to the new fact: the card of Grok is called Grok Build since it is one program with Cursor Agent (`vendors/grok.rs`).
            assert_eq!(entry.id, id_of_known(&entry.name));
        }
        let by = |name: &str| entries.iter().find(|entry| entry.name == name).unwrap_or_else(|| panic!("{name}"));
        assert_eq!((by("Gemini CLI").kind, by("Gemini CLI").command.join(" ")), (Kind::Acp, "gemini --acp".to_string()));
        assert_eq!((by("Cursor Agent").kind, by("Cursor Agent").needs.as_str()), (Kind::Acp, "cursor-agent"));
        // fix153 t1: the card pins the version of the adapter (`PACKAGE@VERSION`), so the line it starts with names it.
        assert_eq!(by("Claude Code").command.join(" "), "npx -y @agentclientprotocol/claude-agent-acp@0.115.1");
        // Mended to the new fact: the adapter is fetched by npx and runs the agent's own program, and it is that program that makes the agent be on a computer (it said `npx` for Claude Code and Codex).
        assert_eq!((by("Claude Code").needs.as_str(), by("Codex").needs.as_str()), ("claude", "codex"));
        assert_eq!(by("pi").needs, "pi", "the adapter of pi is of no use without pi");
        assert_eq!(by("dsh").command.join(" "), "dsh --profile acp");
        // An agent with a screen and no ACP is that, and its command is what runs there.
        assert_eq!((by("Aider").kind, by("Aider").command.join(" ")), (Kind::TerminalOnly, "aider".to_string()));
        // The chats are listed before the screens.
        let first_screen = entries.iter().position(|entry| entry.kind == Kind::TerminalOnly).unwrap();
        assert!(entries[first_screen..].iter().all(|entry| entry.kind == Kind::TerminalOnly));
    }

    #[test]
    fn the_line_that_starts_a_chat_is_the_one_the_palette_starts_it_with() {
        let known = agents::candidates(&Config::default());
        for entry in builtin().iter().filter(|entry| entry.kind == Kind::Acp) {
            let agent = known.iter().find(|agent| agent.name == entry.name).unwrap();
            let chat = [Some(agent.command.as_str()), agent.twin.as_deref()].into_iter().flatten().find(|command| agents::form_of(command) == Form::Chat).unwrap();
            // Only what `--name` says differs for the adapters of the registry, which name the agent and not the form.
            assert_eq!(agents::acp_command_of(&entry.start_line()), agents::acp_command_of(chat), "{}", entry.name);
            assert_eq!(entry.start_line(), chat, "{}", entry.name);
            assert_eq!(agents::form_of(&entry.start_line()), Form::Chat);
        }
        let aider = builtin().into_iter().find(|entry| entry.name == "Aider").unwrap();
        assert_eq!(aider.start_line(), "aider");
    }

    #[test]
    fn what_is_known_of_getting_and_signing_in_is_text_with_the_first_runs_lines_in_it() {
        let entries = builtin();
        let by = |name: &str| entries.iter().find(|entry| entry.name == name).unwrap();
        let claude = by("Claude Code");
        // Mended to the new fact (build264, item 1): the first hint is the first line of the card on this system, `curl ... | bash` on a Mac and its npm line on Windows, where
        // the other is for a Unix shell and is not shown at all.
        let (label, command) = if cfg!(windows) { ("npm", "npm install -g @anthropic-ai/claude-code") } else { ("curl", "curl -fsSL https://claude.ai/install.sh | bash") };
        assert_eq!(claude.how_to_install[0], InstallHint { label: label.into(), command: command.into() });
        assert!(claude.how_to_install.iter().any(|hint| hint.command == "npm install -g @anthropic-ai/claude-code"));
        assert_eq!(claude.how_to_install.len(), if cfg!(windows) { 1 } else { 2 }, "{:?}", claude.how_to_install);
        assert!(claude.auth.contains(&AuthHint::EnvVar("ANTHROPIC_API_KEY".into())));
        assert!(claude.auth.contains(&AuthHint::Terminal("claude auth login".into())));
        assert_eq!(by("Gemini CLI").how_to_install[0].command, "npm install -g @google/gemini-cli");
        // Nothing is made up: an agent with no line that is known has none, and says where to look.
        let junie = by("Junie");
        assert!(junie.how_to_install.is_empty() && junie.homepage.is_empty());
        for entry in &entries {
            let mut commands = HashSet::new();
            for hint in &entry.how_to_install {
                assert!(commands.insert(hint.command.clone()), "{}: {} twice", entry.name, hint.command);
                assert!(!hint.command.contains('\n') && !hint.label.is_empty(), "{}", entry.name);
            }
            assert!(entry.homepage.is_empty() || entry.homepage.starts_with("https://"), "{}", entry.name);
            for hint in &entry.auth {
                if let AuthHint::EnvVar(name) = hint {
                    assert!(check_env_name(name).is_ok(), "{}: {name}", entry.name);
                }
            }
        }
    }

    #[test]
    fn a_name_a_program_and_the_variables_are_checked_word_by_word() {
        assert_eq!(check_name("  My   Agent (work) "), Ok("My Agent (work)".to_string()));
        for bad in ["", "   ", "a;b", "a\"b", "$x", "a--b", "`x`", "a\nb", &"x".repeat(41)] {
            assert!(check_name(bad).is_err(), "{bad:?}");
        }
        for good in ["my-agent", "/opt/bin/my-agent", "~/bin/agent", "agent.py", "a_b"] {
            assert_eq!(check_program(good), Ok(()), "{good}");
        }
        for bad in ["", "-x", "FOO=1", "a b", "a;b", "a|b", "$HOME/x", "`x`", "a&b", "../x", "x\ny", "a'b", "(a)"] {
            assert!(check_program(bad).is_err(), "{bad:?}");
        }
        for good in ["MY_KEY", "_X", "A1", "ANTHROPIC_API_KEY"] {
            assert_eq!(check_env_name(good), Ok(()), "{good}");
        }
        for bad in ["my_key", "1A", "", "A-B", "A B", "A;B", "a1", "A.B"] {
            assert!(check_env_name(bad).is_err(), "{bad:?}");
        }
        assert_eq!(env_names("MY_KEY, OTHER  MY_KEY\tTHIRD"), Ok(vec!["MY_KEY".to_string(), "OTHER".to_string(), "THIRD".to_string()]));
        assert_eq!(env_names("   "), Ok(Vec::new()));
        assert!(env_names("A b").is_err());
    }

    #[test]
    fn a_variable_given_with_a_value_is_refused_and_the_value_is_never_said() {
        let said = check_env_name("MY_KEY=sk-secret-123").unwrap_err();
        assert!(said.contains("MY_KEY") && !said.contains("sk-secret") && !said.contains("123"), "{said}");
        let said = env_names("A_B C=hunter2").unwrap_err();
        assert!(!said.contains("hunter2"), "{said}");
        let said = from_form("Mine", "mine --acp", "KEY=topsecret", &[]).unwrap_err();
        assert!(!said.contains("topsecret"), "{said}");
        let said = from_config(&own("Mine", "mine", &[], &["KEY=topsecret"])).unwrap_err();
        assert!(!said.contains("topsecret"), "{said}");
    }

    #[test]
    fn a_line_is_split_into_words_and_a_line_for_a_shell_is_refused() {
        let go = |line: &str| split_command_line(line);
        assert_eq!(go("my-agent --acp"), Ok(vec!["my-agent".to_string(), "--acp".to_string()]));
        assert_eq!(go("  node  \"/my agents/a.js\"  --x 'y z' "), Ok(vec!["node".into(), "/my agents/a.js".into(), "--x".into(), "y z".into()]));
        assert_eq!(go("a \"say \\\"hi\\\"\" ''"), Ok(vec!["a".into(), "say \"hi\"".into(), String::new()]));
        assert_eq!(go(""), Ok(Vec::new()));
        for shell in ["a; rm x", "a | b", "a && b", "a > out", "a < in", "echo $HOME", "echo `x`", "a (b)", "a\nb", "a * b", "a ~ b", "a #c", "a \\ b", "a ! b"] {
            assert!(go(shell).is_err(), "{shell:?}");
        }
        // What has them in quotes is only a word.
        assert_eq!(go("a 'x; y' \"$HOME\""), Ok(vec!["a".into(), "x; y".into(), "$HOME".into()]));
        assert!(go("a 'unclosed").is_err() && go("a \"unclosed").is_err());
    }

    #[test]
    fn the_form_makes_the_entry_for_the_config_and_says_what_is_wrong_in_a_line() {
        let made = from_form("My Agent", "my-agent --acp --model \"fast one\"", "MY_KEY OTHER", &[]).unwrap();
        assert_eq!(made, own("My Agent", "my-agent", &["--acp", "--model", "fast one"], &["MY_KEY", "OTHER"]));
        let entry = from_config(&made).unwrap();
        assert_eq!(entry.id, "my-agent");
        assert_eq!(entry.start_line(), "\"$CURSIO_BIN\" acp --name \"My Agent\" -- my-agent --acp --model 'fast one'");
        assert_eq!(agents::acp_command_of(&entry.start_line()), Some("my-agent --acp --model 'fast one'"));
        assert_eq!(agents::needs_of(&entry.start_line()), Some("my-agent"));
        assert_eq!(entry.auth, vec![AuthHint::EnvVar("MY_KEY".into()), AuthHint::EnvVar("OTHER".into())]);
        for (name, line, env, wants) in [
            ("", "x", "", "needs a name"),
            ("x;y", "x", "", "letters, digits"),
            ("A", "", "", "needs the program"),
            ("A", "x; y", "", "line for a shell"),
            ("A", "-x", "", "program comes first"),
            ("A", "FOO=1 x", "", "program comes first"),
            ("A", "$HOME/x", "", "line for a shell"),
            ("A", "x", "bad name", "not the name of a variable"),
        ] {
            let said = from_form(name, line, env, &[]).unwrap_err();
            assert!(said.contains(wants), "{name:?} {line:?}: {said}");
        }
        // The same name twice is said, however it is cased and spaced.
        let existing = vec![entry];
        for again in ["My Agent", "my agent", "MY  AGENT", "my-agent"] {
            assert!(from_form(again, "x", "", &existing).unwrap_err().contains("there already"), "{again}");
        }
        assert!(from_form("Another", "x", "", &existing).is_ok());
    }

    #[test]
    fn the_users_agents_are_merged_over_the_known_ones_and_each_is_read_by_itself() {
        let config = config_with(vec![
            own("Mine", "mine", &["--acp"], &["MINE_KEY"]),
            own("gemini cli", "my-gemini", &["--acp"], &[]),
            own("Bad One", "bad;one", &[], &[]),
            own("Worse", "ok", &[], &["lower"]),
            own("mine", "again", &[], &[]),
            own("", "x", &[], &[]),
            own("Last", "last", &[], &[]),
        ]);
        let merged = merged(&config);
        let names: Vec<&str> = merged.entries.iter().map(|entry| entry.name.as_str()).collect();
        // The user's own, in the order they were written, before the rest, and one of the same name takes a known one's place.
        assert_eq!(&names[..3], ["Mine", "gemini cli", "Last"]);
        assert_eq!(names.iter().filter(|name| name.eq_ignore_ascii_case("gemini cli")).count(), 1);
        assert!(merged.entries[..3].iter().all(|entry| entry.own) && merged.entries[3..].iter().all(|entry| !entry.own));
        assert!(names.contains(&"Claude Code"));
        assert_eq!(merged.problems.len(), 4, "{:?}", merged.problems);
        assert!(merged.problems[0].starts_with("acp_agent \"Bad One\": The program is a name or a path"), "{:?}", merged.problems);
        assert!(merged.problems.iter().any(|line| line.contains("\"Worse\"") && line.contains("not the name of a variable")));
        assert!(merged.problems.iter().any(|line| line.contains("\"mine\"") && line.contains("second agent of that name")));
        assert!(merged.problems.iter().any(|line| line.starts_with("acp_agent number 6: It needs a name")));
        // Hidden built-in list: only what the user wrote is left.
        let only = Config { builtin_agents: Some(false), ..config_with(vec![own("Mine", "mine", &[], &[])]) };
        assert_eq!(super::merged(&only).entries.len(), 1);
    }

    #[test]
    fn the_config_reads_acp_agent_tables_and_the_default_chat_agent() {
        let config = Config::parse(
            "default_chat_agent = \"Mine\"\n\n[[acp_agent]]\nname = \"Mine\"\ncommand = \"mine\"\nargs = [\"--acp\", \"-v\"]\nenv = [\"MINE_KEY\"]\ncwd = \"~/work\"\n\n\
             [[acp_agent]]\nname = \"Plain\"\ncommand = \"plain\"\n",
        )
        .unwrap();
        assert_eq!(config.default_chat_agent.as_deref(), Some("Mine"));
        assert_eq!(config.own_acp.len(), 2);
        assert_eq!(config.own_acp[0], AcpAgentConfig { name: "Mine".into(), command: "mine".into(), args: vec!["--acp".into(), "-v".into()], env: vec!["MINE_KEY".into()], cwd: Some("~/work".into()) });
        assert_eq!((config.own_acp[1].args.len(), config.own_acp[1].env.len(), config.own_acp[1].cwd.clone()), (0, 0, None));
        let merged = merged(&config);
        assert!(merged.problems.is_empty(), "{:?}", merged.problems);
        assert_eq!(merged.entries[0].cwd.as_deref(), Some("~/work"));
        assert!(merged.entries[0].start_line().contains(" --cwd "), "{}", merged.entries[0].start_line());
        assert!(Config::parse("[[acp_agent]]\nname = 3\n").is_err(), "a table of the wrong shape is the file's mistake, said where it is");
        assert!(Config::default().own_acp.is_empty() && Config::default().default_chat_agent.is_none());
    }

    #[test]
    fn a_program_is_here_when_a_file_says_so_or_the_persons_shell_does() {
        let dir = temp("probe");
        let program = stand_in_for(&dir, "an-agent", "exit 0", "exit /b 0");
        let dirs = vec![dir.clone()];
        let entry = from_config(&own("A", "an-agent", &["--acp"], &[])).unwrap();
        assert_eq!(probe(&entry, &dirs, &HashSet::new()), State::Found);
        assert_eq!(probe(&entry, &[], &HashSet::new()), State::NotFound);
        assert_eq!(probe(&entry, &[], &HashSet::from(["an-agent".to_string()])), State::Found);
        // A path is said with `/` here, so that the one test is the same on every system (`check_program` takes a `\` only on a Windows: `check_program_on`), and a Windows takes it so too.
        let said = |path: &Path| path.to_string_lossy().replace('\\', "/");
        let by_path = from_config(&own("B", &said(&program), &[], &[])).unwrap();
        assert_eq!(probe(&by_path, &[], &HashSet::new()), State::Found);
        let gone = from_config(&own("C", &said(&dir.join("nope")), &[], &[])).unwrap();
        assert_eq!(probe(&gone, &dirs, &HashSet::new()), State::NotFound);
        let _ = std::fs::remove_dir_all(dir);
    }

    fn init(ways: &[(&str, bool)], signed_in: Option<bool>) -> Reply {
        Reply::Initialized {
            who: None,
            ways: ways.iter().map(|(id, terminal)| Way { id: id.to_string(), name: id.to_string(), terminal: *terminal }).collect(),
            signed_in,
            not_required: false,
        }
    }

    #[test]
    fn what_an_agent_said_to_the_handshake_is_one_of_five_states() {
        let table = [
            // It says whether it is signed in: that is the answer, whatever else it lists.
            (init(&[("login", true)], Some(true)), false, State::Ready),
            (init(&[], Some(false)), true, State::NeedsSignIn),
            // It lists no way: nothing is asked of the person.
            (init(&[], None), false, State::Ready),
            // It lists ways and says nothing of being signed in: it needs one, unless there is a sign that it is.
            (init(&[("login", true)], None), false, State::NeedsSignIn),
            (init(&[("login", true)], None), true, State::Ready),
            (Reply::AuthRequired("authentication required".into()), true, State::NeedsSignIn),
            (Reply::Refused("nope".into()), false, State::Failed("nope".into())),
            (Reply::Unstarted("no".into()), false, State::Failed("no".into())),
        ];
        for (reply, here, state) in table {
            assert_eq!(state_after(&reply, here), state, "{reply:?} {here}");
        }
        let State::Failed(silent) = state_after(&Reply::Silent, false) else { panic!("a failure") };
        assert!(silent.ends_with("in 15s"), "{silent}");
        let State::Failed(ended) = state_after(&Reply::Ended { code: Some(2), printed: "boom".into() }, false) else { panic!("a failure") };
        assert_eq!(ended, "it ended with exit code 2; it printed: boom");
        let State::Failed(plain) = state_after(&Reply::NotAcp("hello".into()), false) else { panic!("a failure") };
        assert!(plain.ends_with("the first it printed was: hello"), "{plain}");
        assert_eq!(
            [State::NotFound, State::Found, State::NeedsSignIn, State::Ready, State::Failed(String::new())].map(|state| state.word()),
            ["not found", "found", "needs sign-in", "ready", "check failed"]
        );
    }

    #[test]
    fn a_refusal_is_a_wish_to_sign_in_by_its_code_or_by_a_word_of_its_own() {
        assert!(wants_signing_in(-32000, "anything"));
        for said in ["Authentication required", "please authenticate", "OAuth token expired", "401 Unauthorized", "not authorized"] {
            assert!(wants_signing_in(-32603, said), "{said}");
        }
        for said in ["author unknown", "authority missing", "internal error", "bad request"] {
            assert!(!wants_signing_in(-32603, said), "{said}");
        }
        // Google's refusal of a personal account on Gemini CLI comes under the same code, and is not a sign-in that is missing.
        assert!(!wants_signing_in(-32000, crate::vendors::gemini::INDIVIDUALS_REFUSED_SAYS));
    }

    #[test]
    fn the_ways_an_agent_offers_are_read_and_one_that_cannot_be_typed_is_left_out() {
        let result = json!({"authMethods": [
            {"id": "login", "name": "Log in", "type": "terminal", "args": ["--login"]},
            {"id": "key", "name": "A key\u{1b}[31m in the environment"},
            {"id": "bad id;touch x", "name": "x"},
            {"id": "$(x)"},
            {"name": "no id"},
            {"id": ""},
            {"id": "plain"},
        ]});
        let ways = ways_of(&result);
        assert_eq!(ways.iter().map(|way| way.id.as_str()).collect::<Vec<_>>(), ["login", "key", "plain"]);
        assert_eq!(ways.iter().map(|way| way.terminal).collect::<Vec<_>>(), [true, false, false]);
        assert_eq!(ways[1].name, "A key[31m in the environment", "control characters are taken out of what an agent says");
        assert_eq!(ways[2].name, "plain");
        assert!(ways_of(&json!({})).is_empty() && ways_of(&json!({"authMethods": 3})).is_empty());
        assert_eq!(who_of(&json!({"agentInfo": {"name": "gem", "title": "Gemini", "version": "1.2"}})).as_deref(), Some("Gemini 1.2"));
        assert_eq!(who_of(&json!({"agentInfo": {"name": "gem 1.2", "version": "1.2"}})).as_deref(), Some("gem 1.2"));
        assert_eq!(who_of(&json!({})), None);
        // MENDED to the new fact: the schema's capability is an object, `agentCapabilities.auth.status`, and `{}` says that the agent answers `auth/status` (omitted or `null` says
        // that it does not advertise it). This line took only the bool of an older draft, so an agent that says it as the schema does was never asked; the bool is read still.
        assert!(answers_status(&json!({"agentCapabilities": {"auth": {"status": {}}}})), "the schema's shape: an empty object");
        assert!(answers_status(&json!({"agentCapabilities": {"auth": {"status": {"_meta": {"by": "an agent"}}}}})), "an object that carries a `_meta` is the same capability");
        assert!(answers_status(&json!({"agentCapabilities": {"auth": {"status": true}}})), "the older shape, a bool");
        for none in [
            json!({"agentCapabilities": {"auth": {}}}),
            json!({"agentCapabilities": {"auth": {"status": null}}}),
            json!({"agentCapabilities": {"auth": {"status": false}}}),
            json!({"agentCapabilities": {"auth": {"status": "yes"}}}),
            json!({"agentCapabilities": {"auth": {"logout": {}}}}),
            json!({}),
        ] {
            assert!(!answers_status(&none), "{none}");
        }
    }

    #[test]
    fn signing_in_is_the_chat_with_the_way_that_is_gone_through_at_a_terminal_first() {
        let entry = from_config(&own("My Agent", "my-agent", &["--acp"], &[])).unwrap();
        let way = |id: &str, terminal: bool| Way { id: id.into(), name: id.into(), terminal };
        let start = entry.start_line();
        assert_eq!(entry.sign_in_line(&[]), start, "no way is known: the chat asks the agent for them");
        assert_eq!(
            entry.sign_in_line(&[way("key", false), way("login", true)]),
            "\"$CURSIO_BIN\" acp --name \"My Agent\" --auth login -- my-agent --acp"
        );
        assert_eq!(entry.sign_in_line(&[way("key", false)]), "\"$CURSIO_BIN\" acp --name \"My Agent\" --auth key -- my-agent --acp");
        // It is still a chat that Cursio knows by what follows the `--`, and what is typed is the same program.
        let line = entry.sign_in_line(&[way("login", true)]);
        assert_eq!(agents::acp_command_of(&line), Some("my-agent --acp"));
        assert_eq!(agents::needs_of(&line), Some("my-agent"));
        assert_eq!(agents::form_of(&line), Form::Chat);
    }

    #[test]
    fn going_back_is_the_chat_of_the_entry_itself_with_the_session_to_load_and_nothing_else() {
        let entry = from_config(&own("My Agent", "my-agent", &["--acp", "-v"], &[])).unwrap();
        let line = entry.resume_line("conv-1").expect("a chat of the entry can go back");
        assert_eq!(line, "\"$CURSIO_BIN\" acp --name \"My Agent\" --resume conv-1 -- my-agent --acp -v", "the entry's own program and words, and the session");
        // It is the line that begins a Thread of the entry with the session put in: a flag of the entry (the folder) stays, and what the agent is run with is unchanged.
        let mut in_a_folder = entry.clone();
        in_a_folder.cwd = Some("/work/app".to_string());
        assert_eq!(in_a_folder.resume_line("conv-1"), Some(in_a_folder.start_line().replacen(" -- ", " --resume conv-1 -- ", 1)));
        assert_eq!(agents::acp_command_of(&line), Some("my-agent --acp -v"));
        // A session that is not safe to type, as a word in a shell, goes nowhere.
        for unsafe_id in ["", "-x", "a b", "a;b", "a'b", "$(id)", "../x"] {
            assert_eq!(entry.resume_line(unsafe_id), None, "{unsafe_id:?}");
        }
        // An agent that has a screen only has no Thread to go back to.
        let screen = builtin().into_iter().find(|entry| entry.kind == Kind::TerminalOnly).unwrap();
        assert_eq!(screen.resume_line("conv-1"), None);
    }

    #[test]
    fn check_asks_only_an_agent_that_is_here_and_speaks_acp_and_says_what_it_learned() {
        let dir = temp("check");
        let program = stand_in_for(&dir, "agent-a", "exit 0", "exit /b 0");
        let dirs = vec![dir.clone()];
        let asked = std::cell::RefCell::new(Vec::<Launch>::new());
        let reply = Reply::Initialized {
            who: Some("Stand-in 1.0".into()),
            ways: vec![Way { id: "login".into(), name: "Log in".into(), terminal: true }],
            signed_in: None,
            not_required: false,
        };
        let talk = |launch: &Launch| {
            asked.borrow_mut().push(launch.clone());
            reply.clone()
        };
        let here = from_config(&own("A", "agent-a", &["--acp", "-v"], &[])).unwrap();
        let checked = check(&here, &dirs, &HashSet::new(), false, &talk);
        assert_eq!(checked.state, State::NeedsSignIn);
        assert_eq!((checked.who.as_deref(), checked.ways.len()), (Some("Stand-in 1.0"), 1));
        let launches = asked.borrow().clone();
        assert_eq!(launches.len(), 1);
        assert_eq!(launches[0].program, program);
        assert_eq!(launches[0].args, ["--acp", "-v"]);
        // The same, once the person has signed in through Cursio.
        assert_eq!(check(&here, &dirs, &HashSet::new(), true, &talk).state, State::Ready);
        // Not here: not asked. A screen only: not asked either.
        let missing = from_config(&own("M", "agent-missing", &[], &[])).unwrap();
        let before = asked.borrow().len();
        assert_eq!(check(&missing, &dirs, &HashSet::new(), false, &talk).state, State::NotFound);
        let screen = builtin().into_iter().find(|entry| entry.kind == Kind::TerminalOnly).unwrap();
        let on_path = vec![dir.clone()];
        stand_in_for(&dir, &screen.needs, "exit 0", "exit /b 0");
        assert_eq!(check(&screen, &on_path, &HashSet::new(), false, &talk).state, State::Found);
        assert_eq!(asked.borrow().len(), before, "nothing was run for either");
        // Found only by the person's shell, which is run to run it (a POSIX one), or not at all.
        let by_shell = HashSet::from(["agent-elsewhere".to_string()]);
        let elsewhere = from_config(&own("E", "agent-elsewhere", &["--acp"], &[])).unwrap();
        match launch_of(&elsewhere, &[], &by_shell) {
            Ok(launch) => {
                assert_eq!(&launch.args[..4], ["-l", "-i", "-c", "exec \"$0\" \"$@\""]);
                assert_eq!(&launch.args[4..], ["agent-elsewhere", "--acp"]);
            }
            Err(why) => assert!(why.contains("was not found"), "{why}"),
        }
        let _ = std::fs::remove_dir_all(dir);
    }

    const INIT: &str = r#"{"jsonrpc":"2.0","id":1,"result":{"protocolVersion":1,"agentInfo":{"name":"Stand-in","version":"1.0"},"authMethods":[{"id":"login","name":"Log in","type":"terminal","args":["--login"]}]}}"#;

    fn launch(program: &Path, args: &[&str]) -> Launch {
        Launch { program: program.to_path_buf(), args: args.iter().map(|word| word.to_string()).collect(), cwd: std::env::temp_dir(), launcher: None, card_within: None }
    }

    #[cfg(unix)]
    #[test]
    fn a_stand_in_that_answers_initialize_is_asked_once_and_ended() {
        let dir = temp("talk");
        let log = dir.join("log");
        // It writes down every line that is said to it, and answers `initialize` as an agent does.
        let agent = stand_in(
            &dir,
            "agent",
            &format!("while read line; do echo \"$line\" >> '{}'; echo '{INIT}'; done", log.display()),
        );
        // The reply is what is under test, and the system holds the first run of a program back, one at a time over the whole Mac (10 s
        // were seen to pass in a queue of them): the stand-in is run once with nothing to read, which it answers by ending and by writing
        // nothing, so that the run that is talked to is not its first.
        crate::testkit::stage::first_run(&agent);
        let reply = talk_within(&launch(&agent, &[]), crate::testkit::slack_for(Duration::from_secs(10)));
        let Reply::Initialized { who, ways, signed_in, not_required } = reply else { panic!("{reply:?}") };
        assert_eq!((who.as_deref(), signed_in, not_required), (Some("Stand-in 1.0"), None, false));
        assert_eq!(ways, vec![Way { id: "login".into(), name: "Log in".into(), terminal: true }]);
        let said = std::fs::read_to_string(&log).unwrap();
        let lines: Vec<Value> = said.lines().map(|line| serde_json::from_str(line).unwrap()).collect();
        assert_eq!(lines.len(), 1, "only `initialize` was said: {said}");
        assert_eq!(lines[0]["method"], "initialize");
        assert_eq!(lines[0]["params"]["clientCapabilities"]["auth"]["terminal"], true);
        for method in ["session/new", "session/prompt", "authenticate"] {
            assert!(!said.contains(method), "{method} was never to be said: {said}");
        }
        let _ = std::fs::remove_dir_all(dir);
    }

    #[cfg(unix)]
    #[test]
    fn an_agent_that_can_say_whether_it_is_signed_in_is_asked_that_and_nothing_else() {
        let dir = temp("status");
        let log = dir.join("log");
        // MENDED to the new fact: the capability and the answer are said as the schema gives them (`status` is `{}`, the answer has a `state`), which is what an agent sends; the
        // older bool shapes of both are pinned where they are read (`answers_status`, `signed_in_of`).
        let init = r#"{"jsonrpc":"2.0","id":1,"result":{"protocolVersion":1,"agentCapabilities":{"auth":{"status":{}}},"authMethods":[{"id":"login","name":"Log in"}]}}"#;
        let status = r#"{"jsonrpc":"2.0","id":2,"result":{"state":"authenticated","accounts":[]}}"#;
        let agent = stand_in(
            &dir,
            "agent",
            &format!("read a; echo \"$a\" >> '{log}'; echo '{init}'; read b; echo \"$b\" >> '{log}'; echo '{status}'; sleep 20", log = log.display()),
        );
        // The reply is what is under test, and the time is only how long a hang takes to show: the first run of a script that was just
        // written is held back by the system, one program at a time over the whole Mac, and 10 s were seen to pass in a queue of them.
        let reply = talk_within(&launch(&agent, &[]), Duration::from_secs(60));
        let Reply::Initialized { signed_in, ways, .. } = &reply else { panic!("{reply:?}") };
        assert_eq!((*signed_in, ways.len()), (Some(true), 1));
        assert_eq!(state_after(&reply, false), State::Ready, "it says so, whatever it lists");
        let said = std::fs::read_to_string(&log).unwrap();
        let methods: Vec<String> = said.lines().map(|line| serde_json::from_str::<Value>(line).unwrap()["method"].as_str().unwrap().to_string()).collect();
        assert_eq!(methods, ["initialize", "auth/status"]);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[cfg(unix)]
    #[test]
    fn an_agent_that_refuses_to_say_hello_for_want_of_a_sign_in_needs_one() {
        let dir = temp("refuse");
        let error = r#"{"jsonrpc":"2.0","id":1,"error":{"code":-32000,"message":"Authentication required"}}"#;
        let agent = stand_in(&dir, "agent", &format!("read a; echo '{error}'"));
        // Run once first with nothing to read (it ends, and its words go nowhere), so that the first run of a program, which the system
        // holds back for seconds in a queue of them, is not the one that the 10 s below wait for.
        crate::testkit::stage::first_run(&agent);
        let reply = talk_within(&launch(&agent, &[]), crate::testkit::slack_for(Duration::from_secs(10)));
        assert_eq!(reply, Reply::AuthRequired("Authentication required".into()));
        assert_eq!(state_after(&reply, false), State::NeedsSignIn);
        let other = r#"{"jsonrpc":"2.0","id":1,"error":{"code":-32603,"message":"it broke"}}"#;
        let agent = stand_in(&dir, "broken", &format!("read a; echo '{other}'"));
        crate::testkit::stage::first_run(&agent);
        assert_eq!(talk_within(&launch(&agent, &[]), crate::testkit::slack_for(Duration::from_secs(10))), Reply::Refused("it broke".into()));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[cfg(unix)]
    #[test]
    fn what_is_not_an_agent_ends_a_check_in_a_failure_that_says_why() {
        let dir = temp("notacp");
        // Prints a line that is no message, and waits.
        let chatty = stand_in(&dir, "chatty", "echo 'hello, I am a shell script'; echo '{\"id\":7}'; sleep 20");
        let started = Instant::now();
        let reply = talk_within(&launch(&chatty, &[]), Duration::from_millis(600));
        assert_eq!(reply, Reply::Silent, "it printed no answer, and was given up on");
        assert!(started.elapsed() < crate::testkit::slack_below(Duration::from_secs(10), Duration::from_secs(20)), "it was ended and not waited for");
        // Ends at once without a word: its exit code, and what it said on its error output.
        let dies = stand_in(&dir, "dies", "echo 'no such thing' >&2; exit 3");
        // The two that end by themselves are run once first, so that the first run of a program, which the system holds back for
        // seconds in a queue of them, is not the one that the 10 s wait for. (`chatty` waits for ever: it is given up on in 600 ms
        // whenever it starts, which is the answer the test wants.)
        crate::testkit::stage::first_run(&dies);
        let reply = talk_within(&launch(&dies, &[]), crate::testkit::slack_for(Duration::from_secs(10)));
        assert_eq!(reply, Reply::Ended { code: Some(3), printed: "no such thing".into() });
        // Prints something that is no message, and ends.
        let says = stand_in(&dir, "says", "echo 'usage: says [options]'");
        crate::testkit::stage::first_run(&says);
        assert_eq!(talk_within(&launch(&says, &[]), crate::testkit::slack_for(Duration::from_secs(10))), Reply::NotAcp("usage: says [options]".into()));
        // Cannot be run at all.
        let reply = talk_within(&launch(&dir.join("not-there"), &[]), Duration::from_secs(2));
        assert!(matches!(reply, Reply::Unstarted(_)), "{reply:?}");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[cfg(unix)]
    #[test]
    fn a_program_that_hangs_leaves_nothing_behind() {
        let dir = temp("hang");
        let (leader, marker) = (dir.join("leader"), dir.join("child-alive"));
        // It says which program it is (it leads the group that `talk_within` makes for it), starts a child that would write a file after a long while, and says nothing:
        // ended with its group, the program and its child are gone. What is waited for is that STATE, with a deadline that a slow machine stretches, and not a time on
        // the wall clock that a stalled test would pass (a child that wrote its file after 2 s was told from a group that was ended in 0.3 s by 2.6 s of sleep).
        let hangs = stand_in(&dir, "hangs", &format!("read question || exit 0\necho $$ > '{}'\n(sleep 30; touch '{}') &\nsleep 30", leader.display(), marker.display()));
        crate::testkit::stage::first_run(&hangs);
        let reply = talk_within(&launch(&hangs, &[]), Duration::from_millis(300));
        assert_eq!(reply, Reply::Silent);
        // A machine so slow that the program did not get as far as saying who it is had nothing to leave behind: it was ended before it began.
        let Some(group) = std::fs::read_to_string(&leader).ok().and_then(|said| said.trim().parse::<crate::os_process::Pid>().ok()) else {
            let _ = std::fs::remove_dir_all(dir);
            return;
        };
        let until = Instant::now() + crate::testkit::slack_for(Duration::from_secs(10));
        while crate::os_process::is_group_alive(group) && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(20));
        }
        assert!(!crate::os_process::is_group_alive(group), "what the agent started was ended with it");
        assert!(!marker.exists(), "the child of the agent ran to its end");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_sign_of_it_on_this_mac_is_looked_for_only_for_the_agents_the_first_run_knows() {
        let home = temp("home");
        std::fs::create_dir_all(home.join(".codex")).unwrap();
        let entries = builtin();
        let by = |name: &str| entries.iter().find(|entry| entry.name == name).unwrap();
        assert!(!signed_in_evidence(by("Codex"), Some(&home)));
        // A file with next to nothing in it (`{}`, as an agent writes it before anyone has signed in) is no sign of it.
        std::fs::write(home.join(".codex/auth.json"), "{}").unwrap();
        assert!(!signed_in_evidence(by("Codex"), Some(&home)));
        std::fs::write(home.join(".codex/auth.json"), r#"{"stand_in":"0123456789012345678901234"}"#).unwrap();
        assert!(signed_in_evidence(by("Codex"), Some(&home)));
        assert!(!signed_in_evidence(by("Claude Code"), Some(&home)));
        assert!(!signed_in_evidence(by("Goose"), Some(&home)), "no way to look is no evidence");
        assert!(!signed_in_evidence(by("Codex"), None));
        let _ = std::fs::remove_dir_all(home);
    }

    #[test]
    fn a_launch_is_shown_so_that_it_reads_back_as_the_same_words() {
        let words: Vec<String> = ["my-agent", "--flag", "two words", "say \"hi\"", "a|b", "", "it's"].iter().map(|word| word.to_string()).collect();
        let line = shown_line(&words);
        assert_eq!(line, "my-agent --flag \"two words\" \"say \\\"hi\\\"\" \"a|b\" \"\" \"it's\"");
        assert_eq!(split_command_line(&line), Ok(words));
        assert_eq!(shown_line(&["gemini".to_string(), "--acp".to_string()]), "gemini --acp");
    }

    #[test]
    fn new_chat_starts_the_agent_that_was_named_else_one_that_is_ready_else_one_that_is_found() {
        let config = config_with(vec![own("Mine", "mine", &[], &[]), own("Other", "other", &[], &[])]);
        let merged = merged(&config);
        let states = |ready: &[&str], found: &[&str]| {
            let (ready, found): (Vec<String>, Vec<String>) =
                (ready.iter().map(|id| id.to_string()).collect(), found.iter().map(|id| id.to_string()).collect());
            move |entry: &Entry| {
                if ready.contains(&entry.id) {
                    State::Ready
                } else if found.contains(&entry.id) {
                    State::Found
                } else {
                    State::NotFound
                }
            }
        };
        let id_of = |config: &Config, state: &dyn Fn(&Entry) -> State| default_of(&merged.entries, config.default_chat_agent.as_deref(), state).map(|entry| entry.id.clone());
        let state = states(&["goose"], &["mine", "gemini-cli"]);
        // None named: the first that is ready.
        assert_eq!(id_of(&config, &state).as_deref(), Some("goose"));
        // Named by its name or its id, however it is cased.
        let named = Config { default_chat_agent: Some("MINE".into()), ..config.clone() };
        assert_eq!(id_of(&named, &state).as_deref(), Some("mine"));
        let by_id = Config { default_chat_agent: Some("gemini-cli".into()), ..config.clone() };
        assert_eq!(id_of(&by_id, &state).as_deref(), Some("gemini-cli"));
        // Named and not here (or not a chat): the first that is ready, as if none were named.
        let gone = Config { default_chat_agent: Some("Other".into()), ..config.clone() };
        assert_eq!(id_of(&gone, &state).as_deref(), Some("goose"));
        let screen = Config { default_chat_agent: Some("Aider".into()), ..config.clone() };
        assert_eq!(id_of(&screen, &states(&["goose", "aider"], &[])).as_deref(), Some("goose"));
        // None ready: one that is found; none at all: none.
        assert_eq!(id_of(&config, &states(&[], &["mine"])).as_deref(), Some("mine"));
        assert_eq!(id_of(&config, &states(&[], &[])), None);
    }

    #[test]
    fn the_agents_to_pick_a_chat_from_are_the_default_then_the_ready_then_the_rest_and_never_what_is_not_here() {
        let config = config_with(vec![own("Mine", "mine", &[], &[]), own("Late", "late", &[], &[]), own("Gone", "gone", &[], &[])]);
        let merged = merged(&config);
        let state = |entry: &Entry| match entry.id.as_str() {
            "late" => State::NeedsSignIn,
            "mine" | "goose" => State::Ready,
            "gemini-cli" | "aider" => State::Found,
            _ => State::NotFound,
        };
        let ids = |config: &Config| picking_order(&merged.entries, config.default_chat_agent.as_deref(), &state).iter().map(|(entry, _, _)| entry.id.clone()).collect::<Vec<_>>();
        // Nothing named: the ready ones (the person's own before the known ones, as the catalogue has them), then the one that wants
        // a sign-in, then the one that is only found; a screen of its own (aider has no chat) and what is not here are not offered.
        assert_eq!(ids(&config), ["mine", "goose", "late", "gemini-cli"]);
        // Named: that one first, whatever it is, and the rest as before.
        let named = Config { default_chat_agent: Some("Gemini CLI".into()), ..config.clone() };
        assert_eq!(ids(&named), ["gemini-cli", "mine", "goose", "late"]);
        let rows = picking_order(&merged.entries, named.default_chat_agent.as_deref(), &state);
        assert_eq!(rows.iter().filter(|(_, _, default)| *default).count(), 1);
        assert_eq!((rows[0].1.clone(), rows[0].2), (State::Found, true));
        // Named and not here: as if none were named.
        let gone = Config { default_chat_agent: Some("Gone".into()), ..config.clone() };
        assert_eq!(ids(&gone), ids(&config));
        assert!(is_default(merged.entries.iter().find(|entry| entry.id == "mine").unwrap(), Some(" MINE ")));
    }

    #[test]
    fn an_edited_agent_does_not_keep_the_checked_state_of_its_old_launch() {
        let dir = temp("learned-edit");
        stand_in_for(&dir, "agent-one", "exit 0", "exit /b 0");
        stand_in_for(&dir, "agent-two", "exit 0", "exit /b 0");
        let dirs = vec![dir.clone()];
        let first = from_config(&own("Custom", "agent-one", &["--acp"], &["CUSTOM_KEY_A"])).unwrap();
        let checked = Checked { state: State::Ready, reply: None, who: Some("One 1.0".into()), ways: Vec::new() };
        remember(&first, &checked);
        assert_eq!(standing(&first, &dirs, &HashSet::new()), State::Ready);

        let changed_command = from_config(&own("Custom", "agent-two", &["--acp"], &["CUSTOM_KEY_A"])).unwrap();
        assert_eq!(standing(&changed_command, &dirs, &HashSet::new()), State::Found);
        let changed_args = from_config(&own("Custom", "agent-one", &["--acp", "--v2"], &["CUSTOM_KEY_A"])).unwrap();
        assert_eq!(standing(&changed_args, &dirs, &HashSet::new()), State::Found);
        let changed_env = from_config(&own("Custom", "agent-one", &["--acp"], &["CUSTOM_KEY_B"])).unwrap();
        assert_eq!(standing(&changed_env, &dirs, &HashSet::new()), State::Found);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[cfg(unix)]
    #[test]
    fn a_grandchild_that_outlives_an_agent_is_ended_before_reap() {
        let dir = temp("grandchild");
        let pid_file = dir.join("sleep.pid");
        let script = stand_in(&dir, "leaves-child", &format!("sleep 30 & echo $! > '{}'; exit 0", pid_file.display()));
        let reply = talk_within(&launch(&script, &[]), crate::testkit::slack_for(Duration::from_secs(30)));
        assert!(matches!(reply, Reply::Ended { code: Some(0), .. }), "{reply:?}");
        let pid: libc::pid_t = std::fs::read_to_string(&pid_file).unwrap().trim().parse().unwrap();
        let until = Instant::now() + crate::testkit::slack_for(Duration::from_secs(10));
        let gone = loop {
            if unsafe { libc::kill(pid, 0) } != 0 {
                break true;
            }
            if Instant::now() >= until {
                break false;
            }
            std::thread::sleep(Duration::from_millis(20));
        };
        unsafe {
            libc::kill(pid, libc::SIGKILL);
        }
        let _ = std::fs::remove_dir_all(dir);
        assert!(gone, "grandchild {pid} outlived talk_within");
    }

    #[test]
    fn first_class_acp_presets_for_gemini_qwen_kimi_and_goose_have_commands_auth_hints_binary_detection_and_version_check() {
        let entries = builtin();
        let by = |name: &str| entries.iter().find(|entry| entry.name == name).unwrap_or_else(|| panic!("{name}"));

        let expected = [
            ("Gemini CLI", "gemini-cli", "gemini", &["gemini", "--acp"][..], "GEMINI_API_KEY", "gemini"),
            ("Qwen Code", "qwen-code", "qwen", &["qwen", "--acp"][..], "DASHSCOPE_API_KEY", "qwen"),
            ("Kimi CLI", "kimi-cli", "kimi", &["kimi", "acp"][..], "KIMI_API_KEY", "kimi login"),
            ("Goose", "goose", "goose", &["goose", "acp"][..], "OPENAI_API_KEY", "goose configure"),
        ];

        let dir = temp("presets");
        let empty_dirs: Vec<PathBuf> = Vec::new();
        let search_dirs = vec![dir.clone()];

        for (name, id, binary, command, env_var, sign_in) in expected {
            let preset = preset_for(name).unwrap_or_else(|| panic!("missing preset for {name}"));
            assert_eq!(preset_for(id), Some(preset));
            assert_eq!(preset.id, id);
            assert_eq!(preset.binary, binary);
            assert_eq!(preset.command, command);
            assert_eq!(preset.version_args, ["--version"]);
            assert!(preset.auth_hints().contains(&AuthHint::EnvVar(env_var.to_string())));
            assert!(preset.auth_hints().contains(&AuthHint::Terminal(sign_in.to_string())));

            let entry = by(name);
            assert_eq!(entry.kind, Kind::Acp);
            assert_eq!(entry.command, command);
            assert_eq!(entry.needs, binary);
            assert!(entry.auth.contains(&AuthHint::EnvVar(env_var.to_string())), "{name}: {:?}", entry.auth);
            assert!(entry.auth.contains(&AuthHint::Terminal(sign_in.to_string())), "{name}: {:?}", entry.auth);

            // Binary detection before and after placing stand-in executable.
            assert_eq!(preset.detect_binary(&empty_dirs), None);
            assert!(!preset.is_installed(&empty_dirs, &HashSet::new()));
            assert!(preset.is_installed(&empty_dirs, &HashSet::from([binary.to_string()])));
            assert_eq!(probe(entry, &empty_dirs, &HashSet::new()), State::NotFound);

            let program = stand_in_for(
                &dir,
                binary,
                &format!("if [ \"$1\" = \"--version\" ]; then echo '{binary} 1.2.3'; exit 0; fi; exit 1"),
                &format!("if \"%~1\"==\"--version\" goto version\nexit /b 1\n:version\necho {binary} 1.2.3\nexit /b 0"),
            );
            assert_eq!(preset.detect_binary(&search_dirs), Some(program.clone()));
            assert!(preset.is_installed(&search_dirs, &HashSet::new()));
            assert_eq!(probe(entry, &search_dirs, &HashSet::new()), State::Found);
            assert_eq!(version_of_binary_within(&program, preset.version_args, Duration::from_secs(30)).as_deref(), Some(&*format!("{binary} 1.2.3")));
        }

        let _ = std::fs::remove_dir_all(dir);
    }

    // Stays on Unix: the errors of a Unix are numbers of `errno` (`ETXTBSY`, `EMFILE`, `EAGAIN`, ...), which the test builds an error from; the raw errors of a Windows are codes of its own.
    #[cfg(unix)]
    #[test]
    fn version_of_binary_within_waits_out_a_transient_spawn_error() {
        for errno in [libc::ETXTBSY, libc::EMFILE, libc::ENFILE, libc::EAGAIN, libc::ENOMEM, libc::EINTR] {
            assert!(spawn_is_transient(&std::io::Error::from_raw_os_error(errno)), "errno {errno} should be retried");
        }
        assert!(!spawn_is_transient(&std::io::Error::from_raw_os_error(libc::ENOENT)));
        assert!(!spawn_is_transient(&std::io::Error::from_raw_os_error(libc::EACCES)));
    }

    #[cfg(unix)]
    #[test]
    fn punctuation_only_names_are_rejected_and_version_check_times_out_and_skips_failed_handshake() {
        for bad in [".", "...", "()", "+++", "_._", " - . + "] {
            assert!(check_name(bad).is_err(), "punctuation-only name {bad:?} must be rejected");
        }
        let mut empty_id_entry = from_config(&own("Mine", "mine", &[], &[])).unwrap();
        empty_id_entry.id = String::new();
        assert!(!is_default(&empty_id_entry, Some("...")));

        let dir = temp("version-timeout");
        let pid_file = dir.join("hang.pid");
        let hanging = stand_in(
            &dir,
            "gemini",
            &format!("sleep 30 & echo $! > '{}'; sleep 30", pid_file.display()),
        );
        // Given up on in 80 ms and not waited for. A process that was not run for a while (held still, or starved) makes one call take long
        // and never short, and a call that waits for what it gave up on takes long every time: so when the first call took the bound, the
        // better of two is what the bound is for.
        // The bound tells it from a wait for the 30 s of the program: stretched by the slack, but never up to them.
        let bound = crate::testkit::slack_below(Duration::from_secs(2), Duration::from_secs(30));
        let mut took = Duration::MAX;
        for _ in 0..2 {
            let started = Instant::now();
            assert_eq!(version_of_binary_within(&hanging, &["--version"], Duration::from_millis(80)), None);
            took = took.min(started.elapsed());
            if took < bound {
                break;
            }
        }
        assert!(took < bound, "it was given up on and not waited for, and the better of two calls took {took:?}");
        if let Ok(pid_str) = std::fs::read_to_string(&pid_file)
            && let Ok(pid) = pid_str.trim().parse::<libc::pid_t>()
        {
            let until = Instant::now() + crate::testkit::slack_for(Duration::from_millis(500));
            while Instant::now() < until && unsafe { libc::kill(pid, 0) } == 0 {
                std::thread::sleep(Duration::from_millis(10));
            }
            assert_ne!(unsafe { libc::kill(pid, 0) }, 0, "grandchild {pid} should be killed on timeout");
        }

        // When talk returns Reply::Silent or Reply::Ended, check() does not invoke preset.check_version().
        let gemini_entry = builtin().into_iter().find(|e| e.id == "gemini-cli").unwrap();
        let search_dirs = vec![dir.clone()];
        let checked_silent = check(&gemini_entry, &search_dirs, &HashSet::new(), false, &|_| Reply::Silent);
        assert_eq!(checked_silent.who, None);

        let _ = std::fs::remove_dir_all(dir);
    }
}
