//! `omp config` as a backend: reading, setting and resetting the settings of an `omp`
//! installation, here or on another computer.
//!
//! `omp config list --json` gives the current values, types (`boolean`, `number`, `enum`,
//! `string`, `array`, `record`), descriptions and `redacted: true` for credentials that hold
//! a secret, while `omp config list` gives the `[tab]` headers and the `a|b|c` choices of
//! every `enum`. `parse` joins the two into a single list of settings.

pub mod cli;

use crate::agents;
use crate::config::MachineConfig;
use crate::remote::{self, Ssh as _};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fmt;
use std::io::{self, Read as _};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

pub use cli::command;

/// How long a local `omp config` call may take before it is killed.
pub const DEFAULT_TIMEOUT: Duration = Duration::from_secs(20);

/// The most bytes of `stderr` kept in `Error::Failed`, cut between whole clusters.
const MOST_STDERR: usize = 400;

/// The most bytes read from `omp config` standard output or error pipes.
const MOST_OUTPUT: u64 = 4 << 20;

/// The environment variable that names a stand-in binary for `omp` in tests and scripts.
pub const BIN_ENV: &str = "CURSIO_OMP_CONFIG_BIN";

/// The kind of a setting, with the valid values of an `enum` choice.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "choices", rename_all = "snake_case")]
pub enum Kind {
    Bool,
    Number,
    Choice(Vec<String>),
    Text,
    List,
    Record,
}

/// One setting of `omp`, with its tab, kind, value and description.
///
/// A credential that holds a secret has `redacted: true` and `value: None`: its secret is
/// never kept, shown, logged or written back.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Setting {
    pub id: String,
    pub tab: String,
    pub kind: Kind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value: Option<serde_json::Value>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub redacted: bool,
    pub description: String,
}

/// What `parse` and `list` return: the settings (excluding `internal`) and how many lines
/// of the text output could not be placed.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Parsed {
    pub settings: Vec<Setting>,
    pub skipped: usize,
}

/// What `get` returns for a single setting.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Got {
    pub key: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value: Option<serde_json::Value>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub redacted: bool,
    #[serde(rename = "type")]
    pub kind: String,
    #[serde(default)]
    pub description: String,
}

/// What `set` and `reset` return after `omp config` writes the setting.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Saved {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value: Option<serde_json::Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub overridden_by: Option<String>,
}

/// What can go wrong when talking to `omp config` or reading what it printed.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "message", rename_all = "snake_case")]
pub enum Error {
    Invalid(String),
    Unknown(String),
    Refused(String),
    NoOmp(String),
    Timeout(String),
    Format(String),
    Ssh(String),
    Failed(String),
}

impl Error {
    /// The short machine-readable tag for the CLI and the window.
    pub fn kind(&self) -> &'static str {
        match self {
            Error::Invalid(_) => "invalid",
            Error::Unknown(_) => "unknown",
            Error::Refused(_) => "refused",
            Error::NoOmp(_) => "no_omp",
            Error::Timeout(_) => "timeout",
            Error::Format(_) => "format",
            Error::Ssh(_) => "ssh",
            Error::Failed(_) => "failed",
        }
    }

    /// The human-readable explanation of what went wrong.
    pub fn message(&self) -> &str {
        match self {
            Error::Invalid(text)
            | Error::Unknown(text)
            | Error::Refused(text)
            | Error::NoOmp(text)
            | Error::Timeout(text)
            | Error::Format(text)
            | Error::Ssh(text)
            | Error::Failed(text) => text,
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message())
    }
}

impl std::error::Error for Error {}

/// What a single invocation of `omp` printed and exited with.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Out {
    pub stdout: String,
    pub stderr: String,
    pub status: i32,
}

/// How `omp` is run: locally on this computer, on another computer over `ssh`, or in a test.
pub trait Runner: Sync {
    fn run(&self, args: &[String]) -> Result<Out, Error>;
}

/// Runs `omp` on this computer without a terminal, carrying the thread's environment.
#[derive(Clone, Debug)]
pub struct Local {
    /// omp reads project overrides relative to the directory of the command.
    pub folder: Option<PathBuf>,
    pub program: Option<PathBuf>,
    pub env: Vec<(String, String)>,
    pub timeout: Duration,
}

impl Local {
    /// Creates a runner that resolves `CURSIO_OMP_CONFIG_BIN` or `omp` on the agent search path.
    pub fn new(env: Vec<(String, String)>) -> Self {
        Local {
            folder: None,
            program: None,
            env,
            timeout: DEFAULT_TIMEOUT,
        }
    }

    /// Creates a runner bound to a specific `omp` binary path (a stand-in program in the tests; the window finds `omp` by `new`).
    #[cfg(any(test, test_support))]
    #[cfg(unix)]
    pub fn with_program(program: impl Into<PathBuf>, env: Vec<(String, String)>) -> Self {
        Local {
            folder: None,
            program: Some(program.into()),
            env,
            timeout: DEFAULT_TIMEOUT,
        }
    }

    /// Sets the deadline for each `omp config` process (the tests make it short).
    #[cfg(any(test, test_support))]
    #[cfg(unix)]
    pub fn with_timeout(mut self, timeout: Duration) -> Self {
        self.timeout = timeout;
        self
    }

    fn resolve_program(&self) -> Result<PathBuf, Error> {
        if let Some(program) = &self.program {
            return Ok(program.clone());
        }
        if let Some(found) = self
            .env
            .iter()
            .rev()
            .find(|(k, _)| k == BIN_ENV)
            .map(|(_, v)| v.trim())
            .filter(|v| !v.is_empty())
        {
            return Ok(PathBuf::from(found));
        }
        if let Ok(found) = std::env::var(BIN_ENV) {
            let trimmed = found.trim();
            if !trimmed.is_empty() {
                return Ok(PathBuf::from(trimmed));
            }
        }
        agents::find("omp", &agents::search_dirs()).ok_or_else(|| {
            Error::NoOmp("omp is not installed or was not found on PATH".to_string())
        })
    }
}

fn spawn_is_transient(error: &io::Error) -> bool {
    matches!(
        error.raw_os_error(),
        Some(libc::ETXTBSY | libc::EAGAIN | libc::ENOMEM | libc::EMFILE | libc::ENFILE | libc::EINTR)
    )
}

fn spawn_until(command: &mut Command, deadline: Instant) -> io::Result<Child> {
    let mut pause = Duration::from_millis(2);
    loop {
        match command.spawn() {
            Ok(child) => return Ok(child),
            Err(error) if spawn_is_transient(&error) && Instant::now() < deadline => {
                std::thread::sleep(pause);
                pause = (pause * 2).min(Duration::from_millis(50));
            }
            Err(error) => return Err(error),
        }
    }
}

impl Runner for Local {
    fn run(&self, args: &[String]) -> Result<Out, Error> {
        let program = self.resolve_program()?;
        let mut command = crate::os_exec::command(&program);
        if let Some(folder) = &self.folder {
            command.current_dir(folder);
        }
        command
            .args(args)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .env("TERM", "dumb")
            .env("NO_COLOR", "1");
        if let Ok(path) = std::env::join_paths(agents::search_dirs()) {
            command.env("PATH", path);
        }
        for (key, value) in &self.env {
            command.env(key, value);
        }
        // The child leads a process group of its own, so a timeout can kill its whole group.
        crate::os_process::lead_session(&mut command);

        let deadline = Instant::now() + self.timeout;
        let mut child = spawn_until(&mut command, deadline).map_err(|error| {
            if error.kind() == io::ErrorKind::NotFound {
                Error::NoOmp(format!("omp was not found at {}: {}", program.display(), crate::io_words::why_at(&program, &error)))
            } else {
                Error::Failed(format!("cannot run {}: {}", program.display(), crate::io_words::why_not_run(program.display(), &error)))
            }
        })?;

        let pid = child.id() as crate::os_process::Pid;
        let read_pipe = |pipe: Option<Box<dyn io::Read + Send>>| {
            std::thread::spawn(move || {
                let mut text = String::new();
                if let Some(pipe) = pipe {
                    let _ = pipe.take(MOST_OUTPUT).read_to_string(&mut text);
                }
                text
            })
        };
        let out_handle = read_pipe(child.stdout.take().map(|p| Box::new(p) as Box<dyn io::Read + Send>));
        let err_handle = read_pipe(child.stderr.take().map(|p| Box::new(p) as Box<dyn io::Read + Send>));

        let status = loop {
            match child.try_wait() {
                Ok(Some(status)) => break status.code().unwrap_or(1),
                Ok(None) => {}
                Err(error) => {
                    let _ = (out_handle.join(), err_handle.join());
                    return Err(Error::Failed(format!("waiting for omp failed: {}", crate::io_words::why(&error))));
                }
            }
            if Instant::now() >= deadline {
                // The child was placed in its own process group by `lead_session`.
                let _ = crate::os_process::kill_hard_group(pid);
                #[cfg(windows)]
                let _ = child.kill();
                let _ = child.wait();
                let _ = (out_handle.join(), err_handle.join());
                return Err(Error::Timeout(format!(
                    "omp config did not finish within {} seconds",
                    self.timeout.as_secs().max(1)
                )));
            }
            std::thread::sleep(Duration::from_millis(10));
        };

        let stdout = out_handle.join().unwrap_or_default();
        let stderr = err_handle.join().unwrap_or_default();
        Ok(Out { stdout, stderr, status })
    }
}

/// Runs `omp` on another computer over `ssh`, quoting every environment variable and argument.
#[derive(Clone, Debug)]
pub struct Remote {
    /// The other computer's folder, as the Thread said it. Expand ~ only on that computer.
    pub folder: Option<String>,
    pub machine: MachineConfig,
    pub env: Vec<(String, String)>,
}

const NO_OMP_MARKER: &str = "__CURSIO_OMP_NOT_FOUND__";

fn is_env_name(name: &str) -> bool {
    let mut chars = name.chars();
    chars
        .next()
        .is_some_and(|first| first.is_ascii_alphabetic() || first == '_')
        && chars.all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
}

impl Remote {
    pub fn new(machine: MachineConfig, env: Vec<(String, String)>) -> Self {
        Remote { machine, env, folder: None }
    }

    /// The POSIX `sh` script sent over `ssh` to run `omp` with `args` and `self.env`.
    pub fn script_for(&self, args: &[String]) -> String {
        let mut script = String::from(
            "PATH=\"$HOME/.local/bin:$HOME/.cargo/bin:$HOME/.bun/bin:$HOME/.npm-global/bin:$HOME/bin:/opt/homebrew/bin:/usr/local/bin:$PATH\"; \
             export PATH; TERM='dumb'; NO_COLOR='1'; export TERM NO_COLOR; ",
        );
        for (key, value) in &self.env {
            if is_env_name(key) {
                script.push_str(&format!("{key}={}; export {key}; ", remote::quote(value)));
            }
        }
        script.push_str(&format!(
            "if [ -n \"${{{BIN_ENV}:-}}\" ]; then omp_bin=\"${BIN_ENV}\"; \
             elif command -v omp >/dev/null 2>&1; then omp_bin=omp; \
             else printf '%s\\n' '{NO_OMP_MARKER}' >&2; exit 127; fi; "
        ));
        if let Some(folder) = self.folder.as_deref() {
            let path = if folder == "~" {
                "\"$HOME\"".to_string()
            } else if let Some(rest) = folder.strip_prefix("~/") {
                format!("\"$HOME\"/{}", remote::quote(rest))
            } else if folder.starts_with('/') {
                remote::quote(folder)
            } else {
                return "exit 1".into();
            };
            script.push_str(&format!("cd {path} || exit 1; "));
        }
        script.push_str("exec \"$omp_bin\"");
        for arg in args {
            script.push(' ');
            script.push_str(&remote::quote(arg));
        }
        script
    }
}

impl Runner for Remote {
    fn run(&self, args: &[String]) -> Result<Out, Error> {
        let script = self.script_for(args);
        let executed = remote::over(&self.machine)
            .run(&script)
            .map_err(Error::Ssh)?;
        if executed.code == 127
            && (executed.stderr.contains(NO_OMP_MARKER)
                || executed.stderr.contains("not found")
                || executed.stderr.contains("No such file"))
        {
            return Err(Error::NoOmp(format!(
                "omp is not installed on {}",
                self.machine.name
            )));
        }
        Ok(Out {
            stdout: executed.stdout,
            stderr: executed.stderr,
            status: executed.code,
        })
    }
}

#[derive(Deserialize)]
struct RawEntry {
    #[serde(default)]
    value: Option<serde_json::Value>,
    #[serde(default)]
    redacted: bool,
    #[serde(rename = "type")]
    kind: String,
    #[serde(default)]
    description: String,
}

#[derive(Deserialize)]
struct RawSaved {
    #[serde(default)]
    value: Option<serde_json::Value>,
    #[serde(default)]
    redacted: bool,
    #[serde(default, rename = "overriddenBy")]
    overridden_by: Option<String>,
    #[serde(default, rename = "fallbackEnv")]
    fallback_env: Option<String>,
}

/// Strips the escape sequences of a terminal (`escapes` reads them) so that a line of `omp config list` parses even if `NO_COLOR=1` was ignored.
fn strip_ansi(line: &str) -> String {
    crate::escapes::without_escapes(line).into_owned()
}

fn kind_of(json_type: &str, display_type: &str) -> Option<Kind> {
    if json_type == "enum" || display_type.contains('|') {
        let choices: Vec<String> = display_type
            .split('|')
            .map(str::trim)
            .filter(|choice| !choice.is_empty())
            .map(str::to_string)
            .collect();
        if choices.is_empty() {
            return None;
        }
        return Some(Kind::Choice(choices));
    }
    match json_type {
        "boolean" => Some(Kind::Bool),
        "number" => Some(Kind::Number),
        "string" => Some(Kind::Text),
        "array" => Some(Kind::List),
        "record" => Some(Kind::Record),
        _ => match display_type {
            "boolean" => Some(Kind::Bool),
            "number" => Some(Kind::Number),
            "string" => Some(Kind::Text),
            "array" => Some(Kind::List),
            "record" => Some(Kind::Record),
            _ => None,
        },
    }
}

/// Joins `omp config list --json` and `omp config list` into the settings that `/settings` shows.
///
/// The `[internal]` tab is left out, as omp's own `/settings` screen hides it. Lines that do not
/// match `<id> = <value> (<kind>)` or have no entry in the JSON map are counted in `skipped`; if
/// there is no `[tab]` header at all, or more than one setting line in ten cannot be placed,
/// `Error::Format` is returned so the window can offer to open omp's own terminal screen instead.
pub fn parse(list_json: &str, list_text: &str) -> Result<Parsed, Error> {
    let entries: BTreeMap<String, RawEntry> = serde_json::from_str(list_json)
        .map_err(|error| Error::Format(format!("omp config list --json is not valid JSON: {error}")))?;

    let mut current_tab: Option<String> = None;
    let mut saw_tab = false;
    let mut total_lines = 0usize;
    let mut skipped = 0usize;
    let mut settings = Vec::new();

    for raw_line in list_text.lines() {
        let clean = strip_ansi(raw_line);
        let trimmed = clean.trim();
        if trimmed.is_empty() || trimmed == "Settings:" {
            continue;
        }
        if let Some(tab) = trimmed.strip_prefix('[').and_then(|rest| rest.strip_suffix(']'))
            && !tab.is_empty()
            && !tab.contains(char::is_whitespace)
        {
            current_tab = Some(tab.to_string());
            saw_tab = true;
            continue;
        }

        total_lines += 1;
        let Some(tab) = current_tab.as_deref() else {
            skipped += 1;
            continue;
        };
        let Some((id, rhs)) = trimmed.split_once(" = ") else {
            skipped += 1;
            continue;
        };
        let id = id.trim();
        if id.is_empty() || id.contains(char::is_whitespace) || !rhs.ends_with(')') {
            skipped += 1;
            continue;
        };
        let without_close = &rhs[..rhs.len() - 1];
        let Some((val_str, display_type)) = without_close.rsplit_once(" (") else {
            skipped += 1;
            continue;
        };
        let Some(entry) = entries.get(id) else {
            skipped += 1;
            continue;
        };
        let Some(kind) = kind_of(&entry.kind, display_type.trim()) else {
            skipped += 1;
            continue;
        };

        if tab == "internal" {
            continue;
        }

        let redacted = entry.redacted || val_str.trim() == "********";
        let value = if redacted {
            None
        } else {
            entry.value.clone().filter(|val| !val.is_null())
        };
        settings.push(Setting {
            id: id.to_string(),
            tab: tab.to_string(),
            kind,
            value,
            redacted,
            description: entry.description.clone(),
        });
    }

    if !saw_tab || total_lines == 0 {
        return Err(Error::Format(
            "omp config list did not print any [tab] sections; open omp in Terminal".to_string(),
        ));
    }
    if skipped * 10 > total_lines {
        return Err(Error::Format(format!(
            "omp config list had {skipped} unrecognised lines out of {total_lines}; open omp in Terminal"
        )));
    }

    Ok(Parsed { settings, skipped })
}

/// Checks a candidate text against `setting`'s kind before calling `omp config set`.
///
/// Refuses `List`, `Record` and `redacted` settings with `Error::Refused`, and validates
/// boolean words (`true false yes no on off 1 0`), finite numbers, enum choices and non-empty
/// strings (unless omp's current value for the setting is already `""`).
pub fn check_value(setting: &Setting, text: &str) -> Result<String, Error> {
    if setting.redacted {
        return Err(Error::Refused(format!(
            "{} holds a credential and cannot be edited here; set its environment variable or use omp in a terminal",
            setting.id
        )));
    }
    match &setting.kind {
        Kind::List => Err(Error::Refused(format!(
            "{} is a list and cannot be edited here; open omp in Terminal",
            setting.id
        ))),
        Kind::Record => Err(Error::Refused(format!(
            "{} is a record and cannot be edited here; open omp in Terminal",
            setting.id
        ))),
        Kind::Bool => {
            let word = text.trim().to_ascii_lowercase();
            if matches!(
                word.as_str(),
                "true" | "false" | "yes" | "no" | "on" | "off" | "1" | "0"
            ) {
                Ok(word)
            } else {
                Err(Error::Invalid(format!(
                    "Invalid boolean value: {}. Valid values: true, false, yes, no, on, off, 1, 0",
                    text.trim()
                )))
            }
        }
        Kind::Number => {
            let trimmed = text.trim();
            if !trimmed.is_empty()
                && let Ok(number) = trimmed.parse::<f64>()
                && number.is_finite()
            {
                Ok(trimmed.to_string())
            } else {
                Err(Error::Invalid(format!("Invalid number value: {trimmed}")))
            }
        }
        Kind::Choice(choices) => {
            let trimmed = text.trim();
            if choices.iter().any(|choice| choice == trimmed) {
                Ok(trimmed.to_string())
            } else {
                Err(Error::Invalid(format!(
                    "Invalid value: {trimmed}. Valid values: {}",
                    choices.join(", ")
                )))
            }
        }
        Kind::Text => {
            if !text.is_empty()
                || setting.value == Some(serde_json::Value::String(String::new()))
            {
                Ok(text.to_string())
            } else {
                Err(Error::Invalid(format!(
                    "{} cannot be set to an empty string; use reset to clear it",
                    setting.id
                )))
            }
        }
    }
}

fn tail_stderr(stderr: &str) -> String {
    let trimmed = strip_ansi(stderr).trim().to_string();
    if trimmed.is_empty() {
        return "omp config exited with an error".to_string();
    }
    if trimmed.len() <= MOST_STDERR {
        return trimmed;
    }
    // The last `MOST_STDERR` bytes, begun where a cluster begins; a cluster that goes on to the end cannot be kept whole, and a message with nothing in
    // it says nothing, so it is begun at a char.
    let mut start = trimmed.len() - MOST_STDERR;
    while !crate::graphemes::is_edge(&trimmed, start) {
        start += 1;
    }
    if start == trimmed.len() {
        start = trimmed.ceil_char_boundary(trimmed.len() - MOST_STDERR);
    }
    let slice = &trimmed[start..];
    match slice.find('\n') {
        Some(nl) if nl + 1 < slice.len() => slice[nl + 1..].trim().to_string(),
        _ => slice.trim().to_string(),
    }
}

fn classify_error(out: &Out) -> Error {
    let clean = strip_ansi(&out.stderr);
    for line in clean.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with("Unknown setting:") {
            return Error::Unknown(trimmed.to_string());
        }
        if let Some(rest) = trimmed.strip_prefix("Error:") {
            let msg = rest.trim();
            if msg.starts_with("Unknown setting:") {
                return Error::Unknown(msg.to_string());
            }
            if msg.starts_with("Invalid ") || msg.contains("Valid values:") {
                return Error::Invalid(msg.to_string());
            }
        }
        if trimmed.starts_with("Invalid value:")
            || trimmed.starts_with("Invalid boolean")
            || trimmed.starts_with("Invalid number")
        {
            return Error::Invalid(trimmed.to_string());
        }
    }
    Error::Failed(tail_stderr(&out.stderr))
}

fn args_of(words: &[&str]) -> Vec<String> {
    words.iter().map(|w| (*w).to_string()).collect()
}

/// Reads all visible settings of `omp` by joining `omp config list --json` and `omp config list`.
pub fn list(runner: &dyn Runner) -> Result<Parsed, Error> {
    let (json_res, text_res) = std::thread::scope(|scope| {
        let json_job = scope.spawn(|| runner.run(&args_of(&["config", "list", "--json"])));
        let text_out = runner.run(&args_of(&["config", "list"]));
        let json_out = json_job
            .join()
            .unwrap_or_else(|_| Err(Error::Failed("omp config list --json thread panicked".to_string())));
        (json_out, text_out)
    });
    let json_out = json_res?;
    if json_out.status != 0 {
        return Err(classify_error(&json_out));
    }
    let text_out = text_res?;
    if text_out.status != 0 {
        return Err(classify_error(&text_out));
    }
    parse(&json_out.stdout, &text_out.stdout)
}

/// Reads a single setting from `omp config get ID --json`.
pub fn get(runner: &dyn Runner, id: &str) -> Result<Got, Error> {
    let id = id.trim();
    if id.is_empty() {
        return Err(Error::Unknown("Unknown setting: (empty)".to_string()));
    }
    let out = runner.run(&args_of(&["config", "get", id, "--json"]))?;
    if out.status != 0 {
        return Err(classify_error(&out));
    }
    let mut got: Got = serde_json::from_str(&out.stdout)
        .map_err(|error| Error::Format(format!("omp config get --json is not valid JSON: {error}")))?;
    if got.redacted {
        got.value = None;
    } else {
        got.value = got.value.filter(|v| !v.is_null());
    }
    Ok(got)
}

/// Validates `text` against `setting` and writes it with `omp config set ID VALUE --json`.
pub fn set(runner: &dyn Runner, setting: &Setting, text: &str) -> Result<Saved, Error> {
    let checked = check_value(setting, text)?;
    let out = runner.run(&args_of(&["config", "set", &setting.id, &checked, "--json"]))?;
    if out.status != 0 {
        return Err(classify_error(&out));
    }
    parse_saved(&out.stdout)
}

/// Resets `id` to its default value with `omp config reset ID --json`.
pub fn reset(runner: &dyn Runner, id: &str) -> Result<Saved, Error> {
    let id = id.trim();
    if id.is_empty() {
        return Err(Error::Unknown("Unknown setting: (empty)".to_string()));
    }
    let out = runner.run(&args_of(&["config", "reset", id, "--json"]))?;
    if out.status != 0 {
        return Err(classify_error(&out));
    }
    parse_saved(&out.stdout)
}

fn parse_saved(stdout: &str) -> Result<Saved, Error> {
    let raw: RawSaved = serde_json::from_str(stdout)
        .map_err(|error| Error::Format(format!("omp config response is not valid JSON: {error}")))?;
    let value = if raw.redacted {
        None
    } else {
        raw.value.filter(|v| !v.is_null())
    };
    Ok(Saved {
        value,
        overridden_by: raw.overridden_by.or(raw.fallback_env),
    })
}

#[cfg(test)]
mod hostile_tests;
#[cfg(test)]
mod escapes_tests;
#[cfg(test)]
mod cut_tests;
#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[cfg(unix)]
    use std::fs;
    #[cfg(unix)]
    use std::sync::atomic::{AtomicUsize, Ordering};

    /// A ~30-setting hand-cut fixture from omp's own settings list, covering all ten
    /// visible tabs, every `Kind` (`Bool`, `Number`, `Choice`, `Text`, `List`, `Record`), a
    /// 3-choice enum (`unicode|nerd|ascii`), a redacted credential (`images.urls.credentials`),
    /// an `internal` setting (`compaction.enabled`), and one malformed line.
    pub(super) const SAMPLE_JSON: &str = r#"{
  "colorBlindMode": { "value": false, "type": "boolean", "description": "Use blue instead of green for diff additions" },
  "symbolPreset": { "value": "unicode", "type": "enum", "description": "Icon and symbol style preset" },
  "theme.dark": { "value": "dark", "type": "string", "description": "Dark mode theme name" },
  "statusLine.preset": { "value": "default", "type": "enum", "description": "Status line layout preset" },
  "statusLine.leftSegments": { "value": ["model", "git"], "type": "array", "description": "Segments on the left side" },
  "statusLine.refreshInterval": { "value": 1000, "type": "number", "description": "Interval in ms for status line refresh" },
  "autoCompact": { "value": true, "type": "boolean", "description": "Automatically compact context when threshold is reached" },
  "compactThreshold": { "value": 0.8, "type": "number", "description": "Context usage threshold fraction" },
  "contextFiles": { "value": [], "type": "array", "description": "Additional context file names to load" },
  "contextPromotion.strategy": { "value": "off", "type": "enum", "description": "Context promotion strategy" },
  "disabledExtensions": { "value": [], "type": "array", "description": "Disabled extension IDs" },
  "fuzzy.enabled": { "value": true, "type": "boolean", "description": "Enable fuzzy file path matching" },
  "gitignore.respect": { "value": true, "type": "boolean", "description": "Respect .gitignore files when searching" },
  "doubleEscapeAction": { "value": "tree", "type": "enum", "description": "Action when pressing Escape twice" },
  "steeringMode": { "value": "one-at-a-time", "type": "enum", "description": "How queued steering messages are delivered" },
  "interruptMode": { "value": "immediate", "type": "enum", "description": "When interrupts are processed" },
  "notifications.Sound": { "value": false, "type": "boolean", "description": "Play a sound when agent finishes" },
  "hindsight.enabled": { "value": false, "type": "boolean", "description": "Enable Hindsight memory integration" },
  "hindsight.apiToken": { "value": "", "type": "string", "description": "Bearer token for Hindsight API authentication" },
  "hindsight.port": { "value": 9077, "type": "number", "description": "Local daemon port for Hindsight" },
  "modelRoles": { "value": {}, "type": "record", "description": "Model role assignments (e.g. default, small, commit)" },
  "modelTags": { "value": { "fast": "haiku" }, "type": "record", "description": "User-defined model tags" },
  "commit.model": { "type": "string", "description": "Model override for commit message generation" },
  "thinking.default": { "value": "medium", "type": "enum", "description": "Default thinking effort level" },
  "providers.webSearch": { "value": "auto", "type": "enum", "description": "Preferred web search provider" },
  "shell.customPath": { "type": "string", "description": "Custom shell executable path" },
  "shell.timeout": { "value": 120, "type": "number", "description": "Default shell command timeout in seconds" },
  "todo.enabled": { "value": true, "type": "boolean", "description": "Enable task list tracking" },
  "edit.mode": { "value": "replace", "type": "enum", "description": "Default file editing mode" },
  "images.autoResize": { "value": true, "type": "boolean", "description": "Resize large images automatically" },
  "images.urls.credentials": { "redacted": true, "type": "string", "description": "Basic auth credentials (user:password) for fetching images from URLs" },
  "compaction.enabled": { "value": true, "type": "boolean", "description": "Internal compaction toggle" }
}"#;

    pub(super) const SAMPLE_TEXT: &str = "\
Settings:

[appearance]
  colorBlindMode = false (boolean)
  symbolPreset = unicode (unicode|nerd|ascii)
  theme.dark = dark (string)
  statusLine.preset = default (default|minimal|compact|full|nerd|ascii|custom)
  statusLine.leftSegments = [\"model\",\"git\"] (array)
  statusLine.refreshInterval = 1000 (number)

[context]
  autoCompact = true (boolean)
  compactThreshold = 0.8 (number)
  contextFiles = [] (array)
  contextPromotion.strategy = off (off|aggressive)

[files]
  disabledExtensions = [] (array)
  fuzzy.enabled = true (boolean)
  gitignore.respect = true (boolean)

[interaction]
  doubleEscapeAction = tree (branch|tree|none)
  steeringMode = one-at-a-time (all|one-at-a-time)
  interruptMode = immediate (immediate|wait)
  notifications.Sound = false (boolean)
  this line is broken and has no setting format at all

[memory]
  hindsight.enabled = false (boolean)
  hindsight.apiToken =  (string)
  hindsight.port = 9077 (number)

[model]
  modelRoles = {} (record)
  modelTags = {\"fast\":\"haiku\"} (record)
  commit.model = undefined (string)
  thinking.default = medium (off|minimal|low|medium|high|xhigh)

[providers]
  providers.webSearch = auto (auto|exa|perplexity|tavily|brave|jina|kimi|ddg)

[shell]
  shell.customPath = undefined (string)
  shell.timeout = 120 (number)

[tasks]
  todo.enabled = true (boolean)

[tools]
  edit.mode = replace (replace|patch|hashline)
  images.autoResize = true (boolean)
  images.urls.credentials = ******** (string)

[internal]
  compaction.enabled = true (boolean)
";

    fn sample_setting(id: &str, kind: Kind, value: Option<serde_json::Value>, redacted: bool) -> Setting {
        Setting {
            id: id.to_string(),
            tab: "appearance".to_string(),
            kind,
            value,
            redacted,
            description: "sample".to_string(),
        }
    }

    #[test]
    fn parse_joins_json_and_text_across_all_kinds_and_skips_internal_and_one_broken_line() {
        let parsed = parse(SAMPLE_JSON, SAMPLE_TEXT).expect("sample should parse");
        assert_eq!(parsed.skipped, 1, "one broken line should be counted in skipped");
        assert_eq!(parsed.settings.len(), 31, "31 visible settings, internal left out");
        assert!(
            parsed.settings.iter().all(|s| s.tab != "internal" && s.id != "compaction.enabled"),
            "internal settings must be excluded"
        );

        let by_id = |id: &str| -> &Setting {
            parsed.settings.iter().find(|s| s.id == id).unwrap_or_else(|| panic!("missing {id}"))
        };

        let auto = by_id("autoCompact");
        assert_eq!(auto.tab, "context");
        assert_eq!(auto.kind, Kind::Bool);
        assert_eq!(auto.value, Some(json!(true)));
        assert!(!auto.redacted);

        let threshold = by_id("compactThreshold");
        assert_eq!(threshold.tab, "context");
        assert_eq!(threshold.kind, Kind::Number);
        assert_eq!(threshold.value, Some(json!(0.8)));

        let preset = by_id("symbolPreset");
        assert_eq!(preset.tab, "appearance");
        assert_eq!(
            preset.kind,
            Kind::Choice(vec!["unicode".into(), "nerd".into(), "ascii".into()])
        );
        assert_eq!(preset.value, Some(json!("unicode")));

        let dark = by_id("theme.dark");
        assert_eq!(dark.kind, Kind::Text);
        assert_eq!(dark.value, Some(json!("dark")));
        let commit_model = by_id("commit.model");
        assert_eq!(commit_model.tab, "model");
        assert_eq!(commit_model.kind, Kind::Text);
        assert_eq!(commit_model.value, None);

        let left = by_id("statusLine.leftSegments");
        assert_eq!(left.kind, Kind::List);
        assert_eq!(left.value, Some(json!(["model", "git"])));

        let tags = by_id("modelTags");
        assert_eq!(tags.kind, Kind::Record);
        assert_eq!(tags.value, Some(json!({ "fast": "haiku" })));

        let cred = by_id("images.urls.credentials");
        assert_eq!(cred.tab, "tools");
        assert_eq!(cred.kind, Kind::Text);
        assert!(cred.redacted);
        assert_eq!(cred.value, None);

        let unset_cred = by_id("hindsight.apiToken");
        assert!(!unset_cred.redacted);
        assert_eq!(unset_cred.value, Some(json!("")));
    }

    #[test]
    fn parse_rejects_text_without_tabs_or_with_more_than_a_tenth_unplaceable() {
        let no_tabs = "Settings:\n  colorBlindMode = false (boolean)\n";
        let err = parse(SAMPLE_JSON, no_tabs).unwrap_err();
        assert_eq!(err.kind(), "format");

        let too_many_bad = "\
Settings:

[appearance]
  colorBlindMode = false (boolean)
  symbolPreset = unicode (unicode|nerd|ascii)
  broken line one
  broken line two
";
        let err = parse(SAMPLE_JSON, too_many_bad).unwrap_err();
        assert_eq!(err.kind(), "format");
    }

    #[test]
    fn check_value_validates_scalars_and_refuses_lists_records_and_redacted_credentials() {
        let bool_setting = sample_setting("colorBlindMode", Kind::Bool, Some(json!(false)), false);
        for word in ["true", "false", "YES", "no", "On", "off", "1", "0"] {
            assert!(check_value(&bool_setting, word).is_ok(), "{word}");
        }
        let bad_bool = check_value(&bool_setting, "maybe").unwrap_err();
        assert_eq!(bad_bool.kind(), "invalid");

        let num_setting = sample_setting("compactThreshold", Kind::Number, Some(json!(0.8)), false);
        assert_eq!(check_value(&num_setting, " 0.75 ").unwrap(), "0.75");
        assert_eq!(check_value(&num_setting, "-10").unwrap(), "-10");
        for bad in ["", "abc", "NaN", "inf"] {
            assert_eq!(check_value(&num_setting, bad).unwrap_err().kind(), "invalid", "{bad}");
        }

        let choice_setting = sample_setting(
            "symbolPreset",
            Kind::Choice(vec!["unicode".into(), "nerd".into(), "ascii".into()]),
            Some(json!("unicode")),
            false,
        );
        assert_eq!(check_value(&choice_setting, "nerd").unwrap(), "nerd");
        let bad_choice = check_value(&choice_setting, "nonsense").unwrap_err();
        assert_eq!(bad_choice.kind(), "invalid");
        assert!(bad_choice.message().contains("Valid values: unicode, nerd, ascii"));

        let text_setting = sample_setting("theme.dark", Kind::Text, Some(json!("dark")), false);
        assert_eq!(check_value(&text_setting, "gruvbox").unwrap(), "gruvbox");
        assert_eq!(check_value(&text_setting, "").unwrap_err().kind(), "invalid");

        let empty_ok_text = sample_setting("hindsight.apiToken", Kind::Text, Some(json!("")), false);
        assert_eq!(check_value(&empty_ok_text, "").unwrap(), "");

        let list_setting = sample_setting("contextFiles", Kind::List, Some(json!([])), false);
        assert_eq!(check_value(&list_setting, "a").unwrap_err().kind(), "refused");

        let record_setting = sample_setting("modelRoles", Kind::Record, Some(json!({})), false);
        assert_eq!(check_value(&record_setting, "a").unwrap_err().kind(), "refused");

        let redacted_setting = sample_setting("images.urls.credentials", Kind::Text, None, true);
        let refused = check_value(&redacted_setting, "user:secret").unwrap_err();
        assert_eq!(refused.kind(), "refused");
        assert!(!refused.message().contains("user:secret"));
    }

    #[test]
    fn remote_script_quotes_every_argument_and_environment_value() {
        let machine = MachineConfig {
            name: "devbox".to_string(),
            host: "me@devbox.example.com".to_string(),
            command: None,
            ssh_args: Vec::new(),
            watch: false,
        };
        let remote = Remote::new(
            machine,
            vec![("PI_CODING_AGENT_DIR".to_string(), "/home/me/omp's profile".to_string())],
        );
        let script = remote.script_for(&[
            "config".to_string(),
            "set".to_string(),
            "theme.dark".to_string(),
            "dark 'custom' name".to_string(),
            "--json".to_string(),
        ]);
        assert!(script.contains("PI_CODING_AGENT_DIR='/home/me/omp'\\''s profile'"), "{script}");
        assert!(script.contains("'config' 'set' 'theme.dark' 'dark '\\''custom'\\'' name' '--json'"), "{script}");
    }

    #[cfg(unix)]
    pub(super) struct StandIn {
        pub dir: PathBuf,
        pub bin: PathBuf,
        pub env_file: PathBuf,
    }

    #[cfg(unix)]
    impl StandIn {
        #[cfg(unix)]
        pub fn new(label: &str) -> Self {
            static NEXT: AtomicUsize = AtomicUsize::new(1);
            let n = NEXT.fetch_add(1, Ordering::Relaxed);
            let dir = std::env::temp_dir().join(format!(
                "cursio-omp-config-test-{}-{label}-{n}",
                std::process::id()
            ));
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(&dir).expect("create temp dir");
            let env_file = dir.join("seen_profile_dir.txt");
            let script = format!(
                r#"#!/bin/sh
if [ -n "${{PI_CODING_AGENT_DIR:-}}" ]; then
    printf '%s' "$PI_CODING_AGENT_DIR" > {env_file}
fi
if [ "${{1:-}}" != "config" ]; then
    echo "expected config subcommand" >&2
    exit 1
fi
shift
sub="${{1:-}}"
shift
case "$sub" in
    list)
        if [ "${{1:-}}" = "--json" ]; then
            cat <<'EOF_JSON'
{SAMPLE_JSON}
EOF_JSON
        else
            cat <<'EOF_TEXT'
{SAMPLE_TEXT}
EOF_TEXT
        fi
        ;;
    get)
        key="${{1:-}}"
        if [ "$key" = "symbolPreset" ]; then
            printf '%s\n' '{{"key":"symbolPreset","value":"unicode","type":"enum","description":"Icon and symbol style preset"}}'
        elif [ "$key" = "images.urls.credentials" ]; then
            printf '%s\n' '{{"key":"images.urls.credentials","redacted":true,"type":"string","description":"Basic auth credentials"}}'
        else
            printf "Unknown setting: %s\n\nRun 'omp config list' to see available keys\n" "$key" >&2
            exit 1
        fi
        ;;
    set)
        key="${{1:-}}"
        val="${{2:-}}"
        if [ "$key" = "no.such" ]; then
            printf "Unknown setting: %s\n\nRun 'omp config list' to see available keys\n" "$key" >&2
            exit 1
        elif [ "$key" = "symbolPreset" ] && [ "$val" != "unicode" ] && [ "$val" != "nerd" ] && [ "$val" != "ascii" ]; then
            printf 'Error: Invalid value: %s. Valid values: unicode, nerd, ascii\n' "$val" >&2
            exit 1
        elif [ "$key" = "colorBlindMode" ]; then
            printf '{{"key":"colorBlindMode","value":%s,"overriddenBy":"project"}}\n' "$val"
        else
            printf '{{"key":"%s","value":"%s"}}\n' "$key" "$val"
        fi
        ;;
    reset)
        key="${{1:-}}"
        if [ "$key" = "no.such" ]; then
            printf "Unknown setting: %s\n\nRun 'omp config list' to see available keys\n" "$key" >&2
            exit 1
        elif [ "$key" = "images.urls.credentials" ]; then
            printf '%s\n' '{{"key":"images.urls.credentials","redacted":true}}'
        else
            printf '{{"key":"%s","value":"unicode"}}\n' "$key"
        fi
        ;;
    *)
        echo "unknown subcommand: $sub" >&2
        exit 1
        ;;
esac
"#,
                env_file = remote::quote(&env_file.to_string_lossy()),
            );

            let bin = crate::testkit::stage::executable(&dir.join("fake-omp"), script);
            StandIn { dir, bin, env_file }
        }
    }

    #[cfg(unix)]
    impl Drop for StandIn {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.dir);
        }
    }

    #[cfg(unix)]
    #[test]
    fn stand_in_omp_lists_sets_gets_resets_and_passes_thread_environment() {
        let stand_in = StandIn::new("ops");
        let runner = Local::with_program(
            &stand_in.bin,
            vec![("PI_CODING_AGENT_DIR".to_string(), "/tmp/omp-team-profile".to_string())],
        );

        let parsed = list(&runner).expect("list");
        assert_eq!(parsed.settings.len(), 31);
        assert_eq!(parsed.skipped, 1);
        assert_eq!(
            fs::read_to_string(&stand_in.env_file).expect("env file written"),
            "/tmp/omp-team-profile"
        );

        let color_blind = parsed
            .settings
            .iter()
            .find(|s| s.id == "colorBlindMode")
            .unwrap();
        let saved = set(&runner, color_blind, "true").expect("set boolean");
        assert_eq!(saved.value, Some(json!(true)));
        assert_eq!(saved.overridden_by.as_deref(), Some("project"));

        // Force an invalid choice past client-side check by giving a wider Choice list to verify omp stderr parsing too.
        let wide_choice = sample_setting(
            "symbolPreset",
            Kind::Choice(vec!["unicode".into(), "nonsense".into()]),
            Some(json!("unicode")),
            false,
        );
        let invalid = set(&runner, &wide_choice, "nonsense").unwrap_err();
        assert_eq!(invalid.kind(), "invalid");
        assert!(invalid.message().contains("Valid values: unicode, nerd, ascii"));

        // Unknown setting id
        let unknown_setting = sample_setting("no.such", Kind::Text, Some(json!("x")), false);
        let unknown = set(&runner, &unknown_setting, "val").unwrap_err();
        assert_eq!(unknown.kind(), "unknown");
        assert!(unknown.message().contains("Unknown setting: no.such"));

        // Reset normal and redacted
        let reset_ok = reset(&runner, "symbolPreset").expect("reset");
        assert_eq!(reset_ok.value, Some(json!("unicode")));
        let reset_cred = reset(&runner, "images.urls.credentials").expect("reset cred");
        assert_eq!(reset_cred.value, None);
    }

    #[cfg(unix)]
    #[test]
    fn stand_in_omp_that_hangs_is_stopped_at_the_deadline() {
        let stand_in = StandIn::new("timeout");
        let slow_bin = crate::testkit::stage::executable(&stand_in.dir.join("slow-omp"), "#!/bin/sh\nsleep 5\n");

        let runner = Local::with_program(&slow_bin, Vec::new()).with_timeout(Duration::from_millis(80));
        let err = list(&runner).unwrap_err();
        assert_eq!(err.kind(), "timeout");
    }

    #[test]
    fn list_runs_json_and_text_calls_in_parallel_and_joins_both_outputs() {
        #[derive(Default)]
        struct ParallelRunner {
            arrived: std::sync::Mutex<usize>,
            both_here: std::sync::Condvar,
        }

        impl Runner for ParallelRunner {
            fn run(&self, args: &[String]) -> Result<Out, Error> {
                let mut arrived = self.arrived.lock().expect("lock");
                *arrived += 1;
                if *arrived >= 2 {
                    self.both_here.notify_all();
                } else {
                    let (guard, timeout) = self
                        .both_here
                        .wait_timeout_while(arrived, crate::testkit::slack_for(Duration::from_secs(10)), |count| *count < 2)
                        .expect("wait for parallel call");
                    assert!(
                        !timeout.timed_out() && *guard >= 2,
                        "second omp config list call did not arrive while the first was in flight"
                    );
                }
                let stdout = if args.iter().any(|arg| arg == "--json") {
                    SAMPLE_JSON.to_string()
                } else {
                    SAMPLE_TEXT.to_string()
                };
                Ok(Out { stdout, stderr: String::new(), status: 0 })
            }
        }

        let runner = ParallelRunner::default();
        let parsed = list(&runner).expect("parallel list");
        assert_eq!(*runner.arrived.lock().expect("lock"), 2);
        assert_eq!(parsed, parse(SAMPLE_JSON, SAMPLE_TEXT).expect("parse sample"));
    }
}
