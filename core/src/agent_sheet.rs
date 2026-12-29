//! What the settings sheet of the agents other than omp says, read from each agent's OWN files (`~/.claude/settings.json`,
//! `~/.codex/config.toml` ...) and from nothing else. The window side is the page of the agent in Settings (`settings_ui::agent_page`, which reads the file and the keys of the
//! card and writes the ones the card marks); this file has no window in it, so what it reads is tested with throwaway folders. What the sheet over the Thread once drew of an agent's
//! servers, rules and folder is still read here and said by the tests, and is compiled for them alone, as `dead_rules` asks of an item that only tests call. What is known of each agent (which file, which keys, which rule files, which of them it skips)
//! is on its card (`vendors::settings_sheet`); this is the one reader of all of them.
//!
//! Three rules, because the sheet must never break them:
//! - Reading never writes: not a byte of an agent's file, not a folder, not a mode. A test lists the fixture files before and after. The one
//!   writer is `write`: this file has no call to it, and the page calls it from a person's press on a control, on `Remove` at a rule and on `Undo`, for the keys that a
//!   card marks `Pick` or `Toggle` and for the rules of a permissions list that `rules` lists, and from no other place (`never_tests`). The pages of the agents whose card marks no
//!   key only read. The rules that the page lists are read by `rules`, which holds the text of the two lists and nothing else of the file.
//! - A value that may be a secret is never put into a `Facts`. A key the card does not name is not read; an `env` is counted and not read;
//!   a server is told by its program (and, for a launcher such as `npx`, the package it starts) or by the host of its address, and never
//!   by an option, an environment value, a header or the rest of a URL; a rule of a `permissions` table is told by its plain words (a program, a subcommand, a flag) and never by
//!   what comes after the first word that is not plain (`permissions`); a parse error is told by its line and never by the text.
//! - What it cannot say, it does not say: a file it cannot read is told in words that carry nothing of the file or of the system.

use crate::vendors::settings_sheet::{FileFormat, KeyKind, SettingKey, SettingsFile, SettingsSheet, Word};
#[cfg(any(test, test_support))]
use crate::vendors::settings_sheet::{Rule, RuleBase, Skip};
use crate::library_mcp::{NoSwitch, ServerSwitch};
use crate::vendors::{McpConfigShape, VendorId, VendorSpec};
pub use permissions::Permission;
use serde_json::Value;
use std::path::{Path, PathBuf};

/// The largest file that is read. `~/.claude.json` keeps the history of every project and grows for years; above this the sheet says
/// it did not read the file, and never that the file is empty.
const MAX_BYTES: u64 = 16 * 1024 * 1024;
/// The longest value shown, in letters: a model's name is never longer, and a page must not break on one that is.
const MAX_SHOWN: usize = 80;
/// The most rule files of one folder that are listed.
#[cfg(any(test, test_support))]
const MAX_RULE_FILES: usize = 40;
/// What is said of a key that is there and is not one value (a list, a table): that it is set, and nothing of what is in it.
const SET_NOT_SHOWN: &str = tr_const!("Set, not shown");

/// Where an agent keeps its files on this computer. `here` is what the agent itself would use now (its own environment variables for the
/// folder included); `under` is a home laid out as the agent's card says by default, which a test makes in a throwaway folder.
#[derive(Clone, Debug)]
pub struct Places {
    pub home: PathBuf,
    /// The agent's own folder (`~/.claude`, `~/.codex` ...).
    pub folder: PathBuf,
    /// The file that lists the agent's servers for the person (`~/.claude.json` is not in the agent's folder), when it has one.
    pub user_servers: Option<PathBuf>,
}

impl Places {
    #[cfg(not(any(test, test_support)))]
    pub fn here(vendor: VendorId) -> Places {
        let spec = vendor.spec();
        Places { home: crate::procinfo::home().unwrap_or_default(), folder: spec.current_home(), user_servers: spec.current_mcp_file() }
    }

    /// In a test the home is the one the test made, or one that is not there: no test reads the files of the person who runs it.
    #[cfg(any(test, test_support))]
    pub fn here(vendor: VendorId) -> Places {
        test_home::places(vendor)
    }

    #[cfg(any(test, test_support))]
    pub fn under(vendor: VendorId, home: &Path) -> Places {
        let spec = vendor.spec();
        Places { home: home.to_path_buf(), folder: spec.default_home_in(home), user_servers: spec.mcp_file_under_home(home) }
    }
}

/// What is on disk at the place of an agent's settings file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FileState {
    /// The file is there and reads: its size in bytes and its lines.
    Found { bytes: u64, lines: usize },
    /// No file yet: the agent runs on its own defaults.
    Missing,
    /// There is something there that cannot be read as a settings file, in words that have no text of the file in them.
    Unreadable(String),
}

#[derive(Clone, Debug)]
pub struct FileFact {
    pub path: PathBuf,
    /// The path as a person writes it, with `~` for the home folder.
    pub label: String,
    #[cfg(any(test, test_support))]
    pub format: FileFormat,
    pub state: FileState,
    /// Whether the path was a file when it was read: the page offers `Open file` on what its line says and not on what the disk holds this moment, so a step that writes the file does not
    /// give its line a button (and a second line of words) under the person's pointer before the facts are read again.
    pub is_file: bool,
}

/// What the file holds at a key that the page writes, as far as the page can tell it back. Nothing of the file but one of the card's own
/// words ever enters a `Facts`, so a value that may be a secret is never in one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Held {
    /// The file does not set the key: the agent is on its own default for it.
    Unset,
    /// One of the card's words for a choice, as the card spells it for the file.
    Word(&'static str),
    /// A switch that the file sets.
    Flag(bool),
    /// Something else: a word the card does not list, a number, a list or a table. Nothing of it is kept.
    Other,
}

/// One key of the card, and what the file says of it.
#[derive(Clone, Debug)]
pub struct Setting {
    pub key: SettingKey,
    /// The words the sheet shows for the value, or none when the file does not set the key.
    pub shown: Option<String>,
    /// The same for a key that the page writes: which of the card's words or which side of the switch the file holds.
    pub held: Held,
}

#[derive(Clone, Debug)]
pub struct ServerFact {
    pub name: String,
    /// The program and the package a launcher starts, or the host of an address; see `how_it_runs`.
    pub how: String,
    /// What the entry says of being on by the flag that the agent's file has for it, and whether Cursio may turn it (`library_mcp::switch_server`): nothing for an agent that has no such flag and for Cursio's own tools.
    pub switch: ServerSwitch,
    /// The entry that `cursio mcp install` made.
    pub ours: bool,
    pub scope: &'static str,
}

#[cfg(any(test, test_support))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RuleState {
    Read,
    /// The agent has this file on its list and does not read it here, and why.
    Skipped(&'static str),
}

#[cfg(any(test, test_support))]
#[derive(Clone, Debug)]
pub struct RuleFact {
    /// Where it is, as a person writes it: `CLAUDE.md`, `~/.claude/CLAUDE.md`.
    pub label: String,
    pub lines: usize,
    pub state: RuleState,
}

/// Everything the page says of one agent. It is read when the page opens, and read again by a page that writes, after each write: what the page
/// shows is then the file as it is, and never what the page last asked for.
#[derive(Clone, Debug)]
pub struct Facts {
    pub vendor: VendorId,
    #[cfg(any(test, test_support))]
    pub title: &'static str,
    #[cfg(any(test, test_support))]
    pub folder_label: String,
    pub folder_exists: bool,
    /// The settings file; none for an agent that has none (dsh) or whose file is no format that is read here (Hermes Agent's YAML).
    pub file: Option<FileFact>,
    pub settings: Vec<Setting>,
    /// The rules of the key that the card marks `PermissionRules`, one by one in the words that are safe to show (`permissions::rule_words`): the first `permissions::MOST_RULES` of the table's
    /// allow, ask and deny lists in that order. None where the card has no such key or the file does not hold a table.
    pub permissions: Vec<Permission>,
    /// How many more rules that table has than `permissions` lists.
    pub permissions_more: usize,
    /// What is to be said of the file itself, under its size (how many environment variables it sets).
    pub file_notes: Vec<String>,
    /// Whether the agent has servers at all: dsh has not, and its page has no such part.
    #[cfg(any(test, test_support))]
    pub has_servers: bool,
    pub servers: Vec<ServerFact>,
    /// The files that the servers were read from, as people write them.
    pub servers_from: Vec<String>,
    /// A line for each list of servers that could not be read.
    pub servers_notes: Vec<String>,
    #[cfg(any(test, test_support))]
    pub rules: Vec<RuleFact>,
}

// ---- reading ------------------------------------------------------------------------------------------------------------------------

/// A path as a person writes it: `~` for the home folder.
pub fn tilde_in(home: &Path, path: &Path) -> String {
    if home.as_os_str().is_empty() {
        return path.display().to_string();
    }
    match path.strip_prefix(home) {
        Ok(rest) if rest.as_os_str().is_empty() => "~".to_string(),
        Ok(rest) => crate::os_paths::tilde_form(rest),
        Err(_) => path.display().to_string(),
    }
}

/// Why a file was not read, as a kind that has no text of the file and none of the system's own words in it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Why {
    Missing,
    NotAFile,
    TooBig,
    Denied,
    NotText,
    Other,
}

impl Why {
    fn of(kind: std::io::ErrorKind) -> Why {
        match kind {
            // A file below a path that is no folder is a file that is not there (a Customize view of a window with no project reads the project's files below a path under `/dev/null`).
            std::io::ErrorKind::NotFound | std::io::ErrorKind::NotADirectory => Why::Missing,
            std::io::ErrorKind::PermissionDenied => Why::Denied,
            std::io::ErrorKind::InvalidData => Why::NotText,
            _ => Why::Other,
        }
    }

    fn sentence(self) -> &'static str {
        match self {
            Why::Missing => tr!("There is no file."),
            Why::NotAFile => tr!("It is not a plain file."),
            Why::TooBig => tr!("It is very large, so Cursio did not read it."),
            Why::Denied => tr!("Cursio may not read it."),
            Why::NotText => tr!("It is not text."),
            Why::Other => tr!("Cursio could not read it."),
        }
    }
}

/// The text of a file that is a plain file, of a size that is read. A link is followed, as the agent follows it. It is read as Cursio reads text (`os_fs::read_text`): the mark
/// that a Windows editor puts in front of a file is not part of its JSON, and a file that was whole is not told to be no JSON at its first line.
fn read_text(path: &Path) -> Result<String, Why> {
    let meta = std::fs::metadata(path).map_err(|error| Why::of(error.kind()))?;
    if !meta.is_file() {
        return Err(Why::NotAFile);
    }
    if meta.len() > MAX_BYTES {
        return Err(Why::TooBig);
    }
    crate::os_fs::read_text(path).map_err(|error| Why::of(error.kind()))
}

#[cfg(any(test, test_support))]
fn count_lines(path: &Path) -> Option<usize> {
    read_text(path).ok().map(|text| text.lines().count())
}

/// The line (1-based) of a byte offset.
fn line_at(text: &str, offset: usize) -> usize {
    text[..offset.min(text.len())].bytes().filter(|byte| *byte == b'\n').count() + 1
}

/// A settings file read as one tree of values, whatever it is written in; comments are read past and the file is never changed.
fn parse(text: &str, format: FileFormat) -> Result<Value, String> {
    match format {
        FileFormat::Json | FileFormat::Jsonc => crate::mcp_setup::parse_lenient(text).map(|(value, _)| value).map_err(|error| {
            let line = error.line();
            // The reader of JSON with comments reports the line of the first mistake it met when it read the text as plain JSON: with a
            // comment above, that is the comment's line and not the mistake's. So a line is told only when no comment can be above it.
            let comment_above = text.lines().take(line).any(|above| above.contains("//") || above.contains("/*"));
            if comment_above { tr!("Not valid JSON.").to_string() } else { tr_f!("Not valid JSON at line {line}.", line = line) }
        }),
        FileFormat::Toml => match toml::from_str::<toml::Table>(text) {
            Ok(table) => Ok(serde_json::to_value(table).unwrap_or(Value::Null)),
            Err(error) => match error.span() {
                Some(span) => Err(tr_f!("Not valid TOML at line {}.", line_at(text, span.start))),
                None => Err(tr!("Not valid TOML.").to_string()),
            },
        },
    }
}

fn walk<'a>(root: &'a Value, path: &[&str]) -> Option<&'a Value> {
    path.iter().try_fold(root, |value, key| value.get(*key))
}

/// A value cut to what a page can hold.
fn cut(text: &str) -> String {
    if text.chars().count() <= MAX_SHOWN {
        return text.to_string();
    }
    let mut cut = crate::graphemes::head(text, MAX_SHOWN).to_string();
    cut.push('\u{2026}');
    cut
}

fn as_text(value: &Value) -> Option<String> {
    match value {
        Value::String(text) => Some(text.clone()),
        Value::Bool(flag) => Some(flag.to_string()),
        Value::Number(number) => Some(number.to_string()),
        _ => None,
    }
}

/// The count of what an agent allows, asks about and denies, from a `permissions` table: `4 allowed · 2 denied`; none when it has no rule.
fn rules_sentence(table: &Value) -> Option<String> {
    let count = |key: &str| table.get(key).and_then(Value::as_array).map_or(0, Vec::len);
    let (allow, ask, deny) = (count("allow"), count("ask"), count("deny"));
    let parts: Vec<String> = [
        (allow > 0).then(|| tr_f!("{n} allowed", n = allow)),
        (ask > 0).then(|| tr_f!("{n} ask first", n = ask)),
        (deny > 0).then(|| tr_f!("{n} denied", n = deny)),
    ]
    .into_iter()
    .flatten()
    .collect();
    if parts.is_empty() { None } else { Some(parts.join(" \u{b7} ")) }
}

/// The words of what the file says for one key, when it says anything: the first of the key's places that holds a value.
fn shown_of(key: &SettingKey, root: &Value) -> Option<String> {
    let value = key.paths.iter().find_map(|path| walk(root, path).filter(|value| !value.is_null()))?;
    if key.kind == KeyKind::PermissionRules && value.is_object() {
        return rules_sentence(value);
    }
    Some(match key.kind {
        KeyKind::Switch | KeyKind::Toggle => match value {
            Value::Bool(true) => tr!("On").to_string(),
            Value::Bool(false) => tr!("Off").to_string(),
            other => as_text(other).map_or_else(|| tr!(SET_NOT_SHOWN).to_string(), |text| cut(&text)),
        },
        KeyKind::Choice(_) | KeyKind::Pick(_) => choice_words(&key.kind.words(), value),
        KeyKind::Text | KeyKind::PermissionRules => as_text(value).map_or_else(|| tr!(SET_NOT_SHOWN).to_string(), |text| cut(&text)),
    })
}

/// The word of the card for what a file holds at a choice, or what it holds as the file spells it.
fn choice_words(words: &[Word], value: &Value) -> String {
    match as_text(value) {
        Some(text) => words.iter().find(|word| word.value == text).map_or_else(|| cut(&text), |word| word.shown.to_string()),
        None => tr!(SET_NOT_SHOWN).to_string(),
    }
}

/// What the file holds at a key that the page writes (see `Held`); the same place as `shown_of` reads, the first of the key's paths that has a value.
fn held_of(key: &SettingKey, root: &Value) -> Held {
    let Some(value) = key.paths.iter().find_map(|path| walk(root, path).filter(|value| !value.is_null())) else { return Held::Unset };
    match (key.kind, value) {
        (KeyKind::Pick(pick), Value::String(text)) => pick.words.iter().find(|word| word.value == text).map_or(Held::Other, |word| Held::Word(word.value)),
        (KeyKind::Toggle, Value::Bool(on)) => Held::Flag(*on),
        _ => Held::Other,
    }
}

/// How many entries a list or a table has.
fn entries_of(value: &Value) -> usize {
    match value {
        Value::Object(map) => map.len(),
        Value::Array(list) => list.len(),
        _ => 0,
    }
}

/// The launchers that start a package named right after them, and the flags of theirs that take no value: with one of these the package
/// is the first word that is not a flag, and with any other flag first the package is not told (a flag may take a secret).
const LAUNCHERS: &[&str] = &["npx", "bunx", "pnpx", "uvx"];
const LAUNCHER_FLAGS: &[&str] = &["-y", "--yes", "-q", "--quiet", "--no-install"];

/// The program of a server, and the package when it is a launcher's; or the host of its address. Never an option (`--api-key X`), an
/// environment value, a header, a user name and password in an address, or the rest of a URL: any of those may be a secret.
fn how_it_runs(entry: &Value) -> String {
    let (program, args): (Option<String>, Vec<String>) = match entry.get("command") {
        Some(Value::String(program)) => {
            let args = entry.get("args").and_then(Value::as_array).map(|args| args.iter().filter_map(|arg| arg.as_str().map(str::to_string)).collect());
            (Some(program.clone()), args.unwrap_or_default())
        }
        Some(Value::Array(words)) => {
            let mut words = words.iter().filter_map(|word| word.as_str().map(str::to_string));
            (words.next(), words.collect())
        }
        _ => (None, Vec::new()),
    };
    // A command that was written with its arguments in it (`npx -y pkg --key X`, or `TOKEN=X server`) is told by its first word that is not
    // an assignment: what follows may be a flag that takes a secret.
    let program = program.and_then(|program| program.split_whitespace().find(|word| !word.contains('=')).map(str::to_string));
    if let Some(program) = program {
        let name = Path::new(&program).file_name().map_or_else(|| program.clone(), |name| name.to_string_lossy().into_owned());
        if LAUNCHERS.contains(&name.as_str()) {
            let package = args.iter().find(|arg| !LAUNCHER_FLAGS.contains(&arg.as_str())).filter(|arg| !arg.starts_with('-'));
            if let Some(package) = package {
                return cut(&format!("{name} {package}"));
            }
        }
        return cut(&name);
    }
    let address = ["url", "serverUrl", "httpUrl"].iter().find_map(|key| entry.get(*key).and_then(Value::as_str));
    match address {
        Some(url) => host_of(url),
        None => tr!("No command or address").to_string(),
    }
}

/// What the page says of an address that it will not tell.
const ADDRESS_NOT_TOLD: &str = tr_const!("A web address");

/// The host of an address, and its port: no user name, no password, no path, no query. An address that has an `@` after the end of its host
/// is a path with one in it, or a login whose password has a `/`, `?` or `#` written in it, and what stands before the `@` cannot then be
/// told from a secret, so it is not told at all; and so is a host that is not a plain name (letters, digits, dots and hyphens, then a port).
fn host_of(url: &str) -> String {
    let rest = url.split("://").nth(1).unwrap_or(url);
    let authority = rest.split(['/', '?', '#']).next().unwrap_or(rest);
    if rest[authority.len()..].contains('@') {
        return tr!(ADDRESS_NOT_TOLD).to_string();
    }
    let host = authority.rsplit('@').next().unwrap_or(authority);
    let (name, port) = host.split_once(':').map_or((host, None), |(name, port)| (name, Some(port)));
    let plain = !name.is_empty()
        && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-')
        && port.is_none_or(|port| !port.is_empty() && port.len() <= 5 && port.chars().all(|c| c.is_ascii_digit()));
    if plain { cut(host) } else { tr!(ADDRESS_NOT_TOLD).to_string() }
}

/// The servers of one list, each with its switch: what the entry says by the agent's own flag (`ServerSwitch::of`), unless the server is Cursio's own tools, or is in the project's file (the project's to change), or the file is JSON with comments
/// that writing it again would lose (`commented`), which are told as why there is none.
fn servers_of(root: &Value, spec: &VendorSpec, shape: McpConfigShape, scope: &'static str, commented: bool, out: &mut Vec<ServerFact>) {
    let Some(map) = root.get(shape.top_key()).and_then(Value::as_object) else { return };
    let listed: Vec<String> = root
        .get("disabled_mcp_servers")
        .and_then(Value::as_array)
        .map(|names| names.iter().filter_map(|one| one.as_str().map(str::to_string)).collect())
        .unwrap_or_default();
    for (name, entry) in map {
        let ours = name == crate::mcp_setup::NAME;
        let switch = match ServerSwitch::of(spec, entry, name, &listed) {
            ServerSwitch::None => ServerSwitch::None,
            _ if ours || cut(name) != *name => ServerSwitch::None,
            _ if scope != "you" => ServerSwitch::Cannot(NoSwitch::Project),
            _ if commented => ServerSwitch::Cannot(NoSwitch::Comments),
            found => found,
        };
        out.push(ServerFact { name: cut(name), how: how_it_runs(entry), switch, ours, scope });
    }
}

/// The settings file of an agent: the first of its names that is there, or else the first.
fn file_path(file: &SettingsFile, folder: &Path) -> PathBuf {
    file.names.iter().map(|name| crate::os_paths::below(folder, name)).find(|path| path.exists()).unwrap_or_else(|| crate::os_paths::below(folder, file.names[0]))
}

/// Whether a file that the agent reads before this one is in a folder above the project, up to the home folder (or to the root, for a
/// project that is not under it).
#[cfg(any(test, test_support))]
fn above_has(project: &Path, home: &Path, names: &[&str]) -> bool {
    let to_home = !home.as_os_str().is_empty() && project.starts_with(home);
    for dir in project.ancestors().skip(1) {
        if names.iter().any(|name| crate::os_paths::below(dir, name).is_file()) {
            return true;
        }
        if to_home && dir == home {
            break;
        }
    }
    false
}

/// Why the agent does not read a rule file that is there, when it does not.
#[cfg(any(test, test_support))]
fn skipped(skip: &Skip, dir: &Path, base: RuleBase, project: &Path, home: &Path) -> Option<&'static str> {
    if skip.unless.iter().any(|name| crate::os_paths::below(dir, name).is_file()) {
        return Some(skip.why);
    }
    match skip.above {
        Some(above) if base == RuleBase::Project && above_has(project, home, skip.unless) => Some(above),
        _ => None,
    }
}

/// The rule files that are there, in the order the card lists them, and for each whether the agent reads it.
#[cfg(any(test, test_support))]
fn rules_of(sheet: &SettingsSheet, places: &Places, project: &Path) -> Vec<RuleFact> {
    let mut out = Vec::new();
    for rule in sheet.rules {
        match rule {
            Rule::File { base, name, skip } => {
                let dir = match base {
                    RuleBase::Project => project,
                    RuleBase::AgentFolder => places.folder.as_path(),
                };
                let path = crate::os_paths::below(dir, name);
                let Some(lines) = count_lines(&path) else { continue };
                let label = match base {
                    RuleBase::Project => name.to_string(),
                    RuleBase::AgentFolder => tilde_in(&places.home, &path),
                };
                let state = skip.as_ref().and_then(|skip| skipped(skip, dir, *base, project, &places.home)).map_or(RuleState::Read, RuleState::Skipped);
                out.push(RuleFact { label, lines, state });
            }
            Rule::Folder { dir } => {
                let folder = crate::os_paths::below(project, dir);
                let Ok(entries) = std::fs::read_dir(&folder) else { continue };
                let mut names: Vec<String> = entries
                    .flatten()
                    .filter(|entry| entry.path().is_file())
                    .filter_map(|entry| entry.file_name().into_string().ok())
                    .filter(|name| name.ends_with(".mdc") || name.ends_with(".md"))
                    .collect();
                names.sort();
                names.truncate(MAX_RULE_FILES);
                for name in names {
                    if let Some(lines) = count_lines(&folder.join(&name)) {
                        out.push(RuleFact { label: format!("{dir}/{name}"), lines, state: RuleState::Read });
                    }
                }
            }
        }
    }
    out
}

impl Facts {
    /// Everything the page says of `vendor` from the files of `places`, for a project; none for an agent with no card. It reads and never writes.
    pub fn read_in(vendor: VendorId, places: &Places, project: &Path) -> Option<Facts> {
        let spec = vendor.spec();
        let sheet = spec.settings_sheet?;
        let mut facts = Facts {
            vendor,
            #[cfg(any(test, test_support))]
            title: spec.display_name,
            #[cfg(any(test, test_support))]
            folder_label: tilde_in(&places.home, &places.folder),
            folder_exists: places.folder.is_dir(),
            file: None,
            settings: Vec::new(),
            permissions: Vec::new(),
            permissions_more: 0,
            file_notes: Vec::new(),
            #[cfg(any(test, test_support))]
            has_servers: spec.mcp_shape.is_some(),
            servers: Vec::new(),
            servers_from: Vec::new(),
            servers_notes: Vec::new(),
            #[cfg(any(test, test_support))]
            rules: Vec::new(),
        };
        let mut settings_path = None;
        let mut root: Option<Value> = None;
        if let Some(file) = &sheet.file {
            let path = file_path(file, &places.folder);
            let state = match read_text(&path) {
                Err(Why::Missing) => FileState::Missing,
                Err(why) => FileState::Unreadable(why.sentence().to_string()),
                Ok(text) if text.trim().is_empty() => {
                    root = Some(Value::Object(Default::default()));
                    FileState::Found { bytes: text.len() as u64, lines: text.lines().count() }
                }
                Ok(text) => match parse(&text, file.format) {
                    Ok(value) => {
                        root = Some(value);
                        FileState::Found { bytes: text.len() as u64, lines: text.lines().count() }
                    }
                    Err(words) => FileState::Unreadable(words),
                },
            };
            facts.file = Some(FileFact {
                label: tilde_in(&places.home, &path),
                path: path.clone(),
                #[cfg(any(test, test_support))]
                format: file.format,
                state,
                is_file: path.is_file(),
            });
            settings_path = Some(path);
        }
        // A file that is not there holds no key: each is simply not set. A file that cannot be read says nothing of any.
        let on_defaults = matches!(facts.file.as_ref().map(|file| &file.state), Some(FileState::Missing));
        if root.is_some() || on_defaults {
            let empty = Value::Object(Default::default());
            let tree = root.as_ref().unwrap_or(&empty);
            facts.settings = sheet.keys.iter().map(|key| Setting { key: *key, shown: shown_of(key, tree), held: held_of(key, tree) }).collect();
            // The rules, one by one, of the key that holds them: in plain words only (see the third rule above).
            let table = sheet.keys.iter().find(|key| key.kind == KeyKind::PermissionRules).and_then(|key| key.paths.iter().find_map(|path| walk(tree, path)));
            if let Some(table) = table.filter(|table| table.is_object()) {
                (facts.permissions, facts.permissions_more) = permissions::permissions_of(table);
            }
            for counted in sheet.counted {
                match walk(tree, counted.path).map_or(0, entries_of) {
                    0 => {}
                    n => {
                        let noun = tr!(if n == 1 { counted.one } else { counted.many });
                        facts.file_notes.push(tr_n!(
                            n,
                            "{n} {noun} is set here. Its value is not shown.",
                            "{n} {noun} are set here. Their values are not shown.",
                            noun = noun
                        ));
                    }
                }
            }
        }
        if let Some(shape) = spec.mcp_shape {
            facts.read_servers(shape, places, project, sheet, settings_path.as_deref());
        }
        #[cfg(any(test, test_support))]
        {
            facts.rules = rules_of(sheet, places, project);
        }
        Some(facts)
    }

    /// The agent's servers: each list that is there, and a line for each list that cannot be read.
    fn read_servers(&mut self, shape: McpConfigShape, places: &Places, project: &Path, sheet: &SettingsSheet, settings: Option<&Path>) {
        let spec = self.vendor.spec();
        let mut lists: Vec<(PathBuf, String, &'static str)> = Vec::new();
        if let Some(user) = &places.user_servers {
            lists.push((user.clone(), tilde_in(&places.home, user), "you"));
        }
        for rel in sheet.project_servers {
            lists.push((project.join(rel), (*rel).to_string(), "project"));
        }
        let mut seen: Vec<PathBuf> = Vec::new();
        for (path, label, scope) in lists {
            if seen.contains(&path) {
                continue;
            }
            seen.push(path.clone());
            let text = match read_text(&path) {
                Ok(text) => text,
                Err(Why::Missing) => continue,
                Err(why) => {
                    // The settings file's own trouble is said once, on its own card.
                    if settings != Some(path.as_path()) {
                        self.servers_notes.push(format!("{label}: {}", why.sentence()));
                    }
                    continue;
                }
            };
            if shape == McpConfigShape::YamlMcpServers {
                // Hermes Agent keeps its servers in YAML, which has no reader here: the NAMES under `mcp_servers:` are read by the lines of the file, and a file that does not read cleanly is a line in words and no
                // name, never a file read as JSON (the same words and the same names as the Customize view always gave).
                match crate::vendors::yaml_mcp::names(&text) {
                    Ok(names) => {
                        let before = self.servers.len();
                        for name in names {
                            let ours = name == crate::mcp_setup::NAME;
                            self.servers.push(ServerFact {
                                ours,
                                name: cut(&name),
                                how: String::new(),
                                switch: if ours { ServerSwitch::None } else { ServerSwitch::Cannot(NoSwitch::Yaml) },
                                scope,
                            });
                        }
                        if self.servers.len() > before || scope == "you" {
                            self.servers_from.push(label);
                        }
                    }
                    Err(words) => self.servers_notes.push(format!("{label} {words}")),
                }
                continue;
            }
            let format = if shape == McpConfigShape::CodexToml { FileFormat::Toml } else { FileFormat::Jsonc };
            // A servers file of no bytes is a list of none, as `{}` is: Antigravity's own `agy` leaves its file so (SEEN on 1.5.11) until a server is added, and that is no fault of the person's.
            let text = if format == FileFormat::Jsonc && text.trim().is_empty() { "{}".to_string() } else { text };
            // Whether writing the file again would lose something of the person's: comments in JSON, which a switch refuses (`library_mcp::switch_server`). TOML is edited in place and keeps them.
            let commented = format != FileFormat::Toml && crate::mcp_setup::parse_lenient(&text).is_ok_and(|(_, lossy)| lossy);
            match parse(&text, format) {
                Ok(value) => {
                    let before = self.servers.len();
                    servers_of(&value, spec, shape, scope, commented, &mut self.servers);
                    if spec.mcp_has_embedded_projects_table && scope == "you" {
                        // Claude Code keeps a project's own servers in the person's file, under the project's path.
                        let own = value.get("projects").and_then(|projects| projects.get(project.to_string_lossy().as_ref()));
                        if let Some(own) = own {
                            servers_of(own, spec, shape, "this project (private)", commented, &mut self.servers);
                        }
                    }
                    if self.servers.len() > before || scope == "you" {
                        self.servers_from.push(label);
                    }
                }
                Err(words) => {
                    if settings != Some(path.as_path()) {
                        self.servers_notes.push(format!("{label}: {words}"));
                    }
                }
            }
        }
    }

    /// Whether Cursio can open the settings file: it was there and was a file when the facts were read. A file that is not valid is opened too, to be mended.
    pub fn can_open_file(&self) -> bool {
        self.file.as_ref().is_some_and(|file| file.is_file)
    }

    /// Whether this agent's card has keys that the page writes at all (`Pick`, `Toggle`): Codex's, pi's and Cursor Agent's have, and none of the other ten cards does.
    pub fn writes(&self) -> bool {
        self.vendor.spec().settings_sheet.is_some_and(|sheet| sheet.keys.iter().any(|key| key.kind.is_written()))
    }

    /// Whether the page offers its controls now: the card has keys that are written, and the file reads (or is not there yet and its folder
    /// is, where the first change makes it). A file that cannot be read is not offered, and nothing is made in a folder that is not there.
    pub fn can_change(&self) -> bool {
        self.writes()
            && match self.file.as_ref().map(|file| &file.state) {
                Some(FileState::Found { .. }) => true,
                Some(FileState::Missing) => self.folder_exists,
                _ => false,
            }
    }

    /// What a Thread that is open holds for the keys of this card that its own chips stand against (`Pick::thread`: the Mode chip against approval
    /// and sandbox, the thinking chip against the level): for each such key its id and the name of the chip's value, in the agent's own words. A key
    /// the Thread has no chip for has none. The file is not read and nothing is told to the Thread: this is what it began with or was given, and the
    /// file is what the next one starts with.
    pub fn thread_uses(&self, options: &[crate::chat::Setting]) -> Vec<(&'static str, String)> {
        let Some(sheet) = self.vendor.spec().settings_sheet else { return Vec::new() };
        sheet
            .keys
            .iter()
            .filter_map(|key| {
                let KeyKind::Pick(pick) = key.kind else { return None };
                let category = pick.thread?;
                let option = options.iter().find(|option| option.category == category).or_else(|| options.iter().find(|option| option.id == category))?;
                let name = option.current_name().trim();
                (!name.is_empty()).then(|| (key.id, name.to_string()))
            })
            .collect()
    }
}

mod json;
pub mod rules;
pub mod write;
pub mod permissions;

#[cfg(test)]
mod permissions_tests;
#[cfg(test)]
mod hostile_tests;
#[cfg(test)]
mod json_tests;
#[cfg(test)]
mod hostile_fourth_tests;
#[cfg(any(test, test_support))]
pub mod test_home;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod never_tests;
#[cfg(test)]
mod thread_tests;
#[cfg(test)]
mod mark_tests;
#[cfg(test)]
mod language_tests;
#[cfg(test)]
mod newer_cards_tests;
#[cfg(test)]
mod switch_tests;
