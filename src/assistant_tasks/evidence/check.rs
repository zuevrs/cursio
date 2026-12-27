//! The checks that were seen to end, and the five things each can have come to.
//!
//! A check here is never what an assistant says it ran. It is a command of the task's Thread that Cursio saw finish, a check of a pull request that GitHub reported, or a record of a run that Cursio
//! itself made and kept. Whether a check PASSED is not read from the absence of an error: a command that ended with no code told
//! has come to `unknown`, and only a zero that was told (or a service that said it passed) is a pass.

mod summary;

use super::*;
use crate::chat::{Detail, Item, ToolState};
use crate::gitops::CheckState;
use std::collections::BTreeMap;

/// The most lines of a command's output that a result keeps (the last ones: what went wrong is printed at the end), and the most characters of each.
pub const MOST_TAIL: usize = 6;
pub const MOST_TAIL_WIDTH: usize = 160;
/// The most characters of the name of a check.
pub const MOST_NAME: usize = 200;

/// What a check came to. The five are counted apart and never merged: a check that was skipped has not passed, and one that is not known has not failed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Outcome {
    Passed,
    Failed,
    /// A runner or a service left it out.
    Skipped,
    /// It did not run to its end: it was stopped or cancelled.
    NotRun,
    /// Nothing that was seen says how it came out.
    Unknown,
}

/// How it ended, as far as anything told.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "ended", content = "code", rename_all = "snake_case")]
pub enum Ended {
    /// The code zero was told.
    Zero,
    /// A code that is not zero was told.
    Code(i32),
    /// The tool said it failed without a nonzero exit code.
    Failed,
    /// A person stopped it, or it was cancelled, before it ended.
    Stopped,
    /// It has not ended.
    Running,
    /// It ended without a reported code. That is not proof of a pass.
    NoCode,
    /// A runner left it out.
    Skipped,
    /// A service said that it passed.
    Green,
    /// A service said it is not done yet.
    Waiting,
    /// A service said something that is not known.
    Unsaid,
}

impl Ended {
    pub fn outcome(self) -> Outcome {
        match self {
            Ended::Zero | Ended::Green => Outcome::Passed,
            Ended::Code(_) | Ended::Failed => Outcome::Failed,
            Ended::Skipped => Outcome::Skipped,
            Ended::Stopped => Outcome::NotRun,
            Ended::Running | Ended::NoCode | Ended::Waiting | Ended::Unsaid => Outcome::Unknown,
        }
    }
}

/// Where a check was seen.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "source", rename_all = "snake_case")]
pub enum Source {
    /// A command of the task's Thread, by the id of its call.
    Thread { call: String },
    /// A check of a pull request, and the commit that GitHub had the branch at when it said so (none where it did not say).
    Pull { number: u64, head: Option<String> },
    /// A run that Cursio made and kept: the commit and the fingerprint of the files it ran against.
    Run { revision: String, state: String },
}

impl Source {
    /// The thing that a later check of the same name replaces.
    fn kind(&self) -> u8 {
        match self {
            Source::Thread { .. } => 0,
            Source::Pull { .. } => 1,
            Source::Run { .. } => 2,
        }
    }
}

/// What a command printed that can be shown: its last lines, taken through the same privacy rules as a report (`report::redact`), and how many lines it printed in all as far as the Thread says.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Visible {
    pub tail: Vec<String>,
    pub lines: usize,
}

/// One check as it was seen to end (or not), before anything is said of whether it still stands.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Observed {
    /// What it is told again by: the id of the call, or the name of the check. The same key is the same check, however often it is told.
    pub key: String,
    /// The command, or the name that a service gave it: one line.
    pub name: String,
    pub source: Source,
    pub ended: Ended,
    /// Where it stands among the rows of its Thread (0 for what is not of a Thread): what came after it is known by this.
    pub order: usize,
    pub visible: Visible,
    /// Where a service says that more can be read of it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub page: Option<String>,
}

/// Whether a check still says anything of the files as they are.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "currency", rename_all = "snake_case")]
pub enum Currency {
    /// Nothing seen since says that it does not.
    Current,
    /// The same check was seen again later: that one is what counts.
    Superseded,
    /// A file was edited in the Thread after it ended.
    AfterEdit,
    /// It was of another commit.
    OtherRevision { was: String },
    /// It ran against other files than these (what was kept of its run says which).
    Changed,
    /// It cannot be tied to these files: it does not say which commit it is of, or the Worktree could not be looked at.
    Unplaced,
}

/// A check with what it came to, and whether that still stands.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Check {
    pub seen: Observed,
    pub outcome: Outcome,
    pub currency: Currency,
}

/// The checks that count, by what they came to; and how many that were seen do not count because they are older than the files.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Tally {
    pub passed: usize,
    pub failed: usize,
    pub skipped: usize,
    pub not_run: usize,
    pub unknown: usize,
    /// Not counted above: they ended before a later edit, or are of another commit or other files, or are of none that is known. A later check of the same name is not counted here either.
    pub stale: usize,
}

impl Tally {
    pub(crate) fn for_files(self, same_files: bool) -> Self {
        if same_files {
            self
        } else {
            Tally { stale: self.stale + self.counted(), ..Tally::default() }
        }
    }

    /// All that count, and none that do not.
    pub fn counted(&self) -> usize {
        self.passed + self.failed + self.skipped + self.not_run + self.unknown
    }
}

/// The checks in `checks`, added up.
pub fn tally(checks: &[Check]) -> Tally {
    let mut tally = Tally::default();
    for check in checks {
        match (&check.currency, check.outcome) {
            (Currency::Superseded, _) => {}
            (Currency::Current, Outcome::Passed) => tally.passed += 1,
            (Currency::Current, Outcome::Failed) => tally.failed += 1,
            (Currency::Current, Outcome::Skipped) => tally.skipped += 1,
            (Currency::Current, Outcome::NotRun) => tally.not_run += 1,
            (Currency::Current, Outcome::Unknown) => tally.unknown += 1,
            _ => tally.stale += 1,
        }
    }
    tally
}

// ---- which commands are checks -------------------------------------------------------------------

/// The words that stand before a program and are not it.
const WRAPPERS: &[&str] = &["time", "env", "sudo", "nice", "exec", "command", "npx", "bunx", "pnpx", "uv", "poetry", "pipenv", "bundle", "xcrun", "caffeinate", "stdbuf"];

/// Programs that only check or test, whatever they are given.
const CHECKERS: &[&str] = &[
    "pytest", "py.test", "tox", "nox", "ruff", "mypy", "pyright", "flake8", "pylint", "jest", "vitest", "mocha", "ava", "tsc", "eslint", "stylelint", "rspec", "phpunit", "ctest", "golangci-lint", "shellcheck",
    "clippy-driver", "ktlint", "detekt", "swiftlint", "rubocop", "hlint", "credo", "dialyzer",
];

/// Programs that check or test when they are given one of these words first.
const WITH_WORD: &[(&str, &[&str])] = &[
    ("cargo", &["test", "nextest", "check", "clippy", "build", "doc", "miri"]),
    ("go", &["test", "vet", "build"]),
    ("npm", &["test", "t", "tst", "run-script"]),
    ("pnpm", &["test", "t", "run"]),
    ("yarn", &["test", "run"]),
    ("bun", &["test", "run"]),
    ("deno", &["test", "lint", "check"]),
    ("make", &["test", "tests", "check", "lint", "build", "ci", "verify", "all"]),
    ("just", &["test", "tests", "check", "lint", "build", "ci", "verify"]),
    ("mvn", &["test", "verify", "package"]),
    ("mvnw", &["test", "verify", "package"]),
    ("gradle", &["test", "check", "build"]),
    ("gradlew", &["test", "check", "build"]),
    ("dotnet", &["test", "build"]),
    ("swift", &["test", "build"]),
    ("xcodebuild", &["test", "build"]),
    ("flutter", &["test", "analyze"]),
    ("dart", &["test", "analyze"]),
    ("zig", &["test", "build"]),
    ("rake", &["test", "spec"]),
    ("mix", &["test"]),
    ("sbt", &["test"]),
];

/// Words that turn a formatter into a check: it says what is wrong and changes nothing.
const CHECKING: &[&str] = &["--check", "--verify", "--diff", "--dry-run", "--lint", "--check-only"];

/// What an `npm run` and its like may be given as the name of a script that checks.
fn script_checks(script: &str) -> bool {
    let name = script.split(':').next().unwrap_or(script);
    matches!(name, "test" | "tests" | "lint" | "check" | "typecheck" | "types" | "build" | "ci" | "verify" | "unit" | "e2e" | "spec")
}

fn program_of(word: &str) -> String {
    let base = word.rsplit(['/', '\\']).next().unwrap_or(word).to_ascii_lowercase();
    base.strip_suffix(".exe").or_else(|| base.strip_suffix(".cmd")).or_else(|| base.strip_suffix(".bat")).map(str::to_string).unwrap_or(base)
}

/// Whether one part of a command line (no `&&`, no `;`, no pipe in it) runs a check or a test.
fn segment_checks(segment: &str) -> bool {
    let words: Vec<&str> = segment.split_whitespace().collect();
    let mut at = 0;
    // What stands before the program: `NAME=value`, and the words that only wrap another program.
    while let Some(word) = words.get(at) {
        let program = program_of(word);
        let assignment = word.contains('=') && !word.starts_with('-') && !word.starts_with('/') && !word.starts_with("./");
        if assignment || WRAPPERS.contains(&program.as_str()) || (word.starts_with('-') && at > 0) {
            at += 1;
        } else {
            break;
        }
    }
    let Some(first) = words.get(at) else { return false };
    let program = program_of(first);
    let rest = &words[at + 1..];
    if CHECKERS.contains(&program.as_str()) {
        return true;
    }
    // A formatter checks when it is told to only say what is wrong.
    if matches!(program.as_str(), "prettier" | "black" | "isort" | "gofmt" | "rustfmt" | "clang-format" | "terraform" | "swiftformat" | "ktfmt") {
        return rest.iter().any(|word| CHECKING.contains(word) || *word == "-l" || *word == "validate");
    }
    if program == "python" || program == "python3" || program == "py" {
        return rest.windows(2).any(|pair| pair[0] == "-m" && matches!(pair[1], "pytest" | "unittest" | "mypy" | "ruff" | "pyright" | "tox" | "nox" | "flake8" | "pylint" | "doctest"));
    }
    if program == "cargo" && rest.first() == Some(&"fmt") {
        return rest.iter().any(|word| CHECKING.contains(word));
    }
    let Some((_, words)) = WITH_WORD.iter().find(|(name, _)| *name == program) else { return false };
    // Options may stand between the program and its word (`cargo +nightly test`, `go -C dir test`): the first word that is no option is the one.
    let Some(word) = rest.iter().find(|word| !word.starts_with('-') && !word.starts_with('+')) else { return false };
    if matches!(program.as_str(), "npm" | "pnpm" | "yarn" | "bun") && matches!(*word, "run" | "run-script") {
        let script = rest.iter().skip_while(|word| **word != "run" && **word != "run-script").nth(1).copied().unwrap_or("");
        return script_checks(script);
    }
    words.contains(word)
}

/// Shell separators inside examples, patterns and comments do not start
/// commands. Only read the outer shell. Adapters unwrap a shell in check_command.
fn segments(command: &str, mut visit: impl FnMut(&str)) {
    let mut quote = None;
    let mut start = 0;
    let mut chars = command.char_indices().peekable();
    while let Some((at, ch)) = chars.next() {
        if ch == '\\' && quote != Some('\'') {
            chars.next();
        } else if quote == Some(ch) {
            quote = None;
        } else if quote.is_none() {
            match ch {
                '"' | '\'' | '`' => quote = Some(ch),
                '#' if at == start || command[..at].ends_with(char::is_whitespace) => {
                    visit(command[start..at].trim());
                    start = command[at..].find('\n').map_or(command.len(), |offset| at + offset + 1);
                    while chars.next_if(|(pos, _)| *pos < start).is_some() {}
                }
                '\n' | ';' | '|' | '&' => {
                    visit(command[start..at].trim());
                    start = at + 1;
                }
                _ => {}
            }
        }
    }
    visit(command[start..].trim());
}

pub fn is_check(command: &str) -> bool {
    let mut check = false;
    segments(command, |part| check |= segment_checks(part));
    check
}

/// The exit status of a wrapper, an alternative or a listing alone
/// cannot establish that the check completed.
fn uncertain(command: &str) -> bool {
    let mut last = false;
    segments(command, |part| {
        if !part.is_empty() {
            last = segment_checks(part);
        }
    });
    !last || command.contains(['|', ';', '\n']) || command.trim_end().ends_with('&')
        || command.split_whitespace().any(|arg| matches!(arg, "--no-run" | "--collect-only" | "--list" | "--help" | "--version" | "--dry-run" | "--show-config"))
}

// ---- what a Thread saw ---------------------------------------------------------------------------

/// The checks of a Thread, in the order of its rows, and where in them a file was edited.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Told {
    pub checks: Vec<Observed>,
    /// The rows at which a tool that edits files ended.
    pub edits: Vec<usize>,
    /// Directory changes by call row. None means the destination is unbound.
    pub(super) folders: BTreeMap<usize, Option<String>>,
}

/// Whether a tool of this kind writes to files.
fn edits_files(kind: &str) -> bool {
    matches!(kind, "edit" | "write" | "delete" | "move")
}

/// The words that an adapter may put before a command in the title of a call.
const COMMAND_VERBS: &[&str] = &["run", "running", "ran", "bash", "shell", "execute", "terminal", "$"];

/// The lines of a call of the `execute` kind that may be its command: the title without the verb that may stand before it and without the backticks that an adapter puts round it, and the
/// command that some agents give beside a title that says only what the call is for. The Thread reads the same title where an engine may not look, so this is a small copy of that reading.
pub fn check_command<'a>(title: &'a str, args: Option<&'a str>) -> Option<&'a str> {
    invocation(title, args).map(|(_, words)| words)
}

fn invocation<'a>(title: &'a str, args: Option<&'a str>) -> Option<(&'a str, &'a str)> {
    let title = title.trim();
    let lead = title.split_whitespace().next().map(|word| word.trim_end_matches(':').to_ascii_lowercase());
    let command = match lead {
        Some(word) if COMMAND_VERBS.contains(&word.as_str()) => title[title.find(char::is_whitespace).unwrap_or(title.len())..].trim(),
        _ => title,
    };
    let given = args.unwrap_or("").trim();
    [given, command].into_iter().find_map(|line| {
        let line = crate::activity::without_wrapping_ticks(line).trim();
        let words = crate::activity::command_words(line);
        (is_check(words) || is_check(line)).then_some((line, words))
    })
}

// The activity title removes directory changes. A successful command in a
// sibling checkout must not replace a failed check of the same name here.
fn check_folder(line: &str, words: &str) -> Option<String> {
    let setup = line.rsplit_once(words).map_or("", |(before, _)| before);
    let mut folder = std::path::PathBuf::new();
    for (at, _) in setup.match_indices("cd") {
        let rest = &setup[at + 2..];
        if !rest.starts_with(char::is_whitespace) || (at > 0 && !setup[..at].ends_with([' ', '\t', '\n', ';', '&', '\'', '"'])) {
            continue;
        }
        let arg = rest.split([';', '&', '\n']).next()?.trim();
        let dir = match arg.chars().next()? {
            quote @ ('\'' | '"') => arg[1..].strip_suffix(quote)?,
            _ if arg.contains(char::is_whitespace) => return None,
            _ => arg,
        };
        if dir.is_empty() || dir.starts_with(['-', '~']) || dir.contains(['$', '`', '\\', ':', '*', '?', '[', '{', '\'', '"']) {
            return None;
        }
        for part in std::path::Path::new(dir).components() {
            match part {
                std::path::Component::Normal(name) => folder.push(name),
                std::path::Component::CurDir => {}
                _ => return None,
            }
        }
    }
    Some(folder.to_string_lossy().into_owned())
}

/// What a command printed that can be shown. Lines that a tool left out are counted among the lines it printed, and what is shown is cut to a width and taken through the privacy rules of a report.
fn visible_of(tool: &crate::chat::Tool) -> Visible {
    let details = if tool.whole.is_empty() { &tool.details } else { &tool.whole };
    let mut lines = 0;
    let mut kept: Vec<String> = Vec::new();
    for detail in details {
        match detail {
            Detail::Output(line) => {
                lines += 1;
                if !line.trim().is_empty() {
                    kept.push(line.clone());
                }
            }
            Detail::Left(count) => lines += count,
            _ => {}
        }
    }
    let start = kept.len().saturating_sub(MOST_TAIL);
    let tail = kept[start..].iter().map(|line| super::masked(line.trim_end(), MOST_TAIL_WIDTH)).collect();
    Visible { tail, lines }
}

/// How a tool ended, as its rows tell it.
fn ended_of(tool: &crate::chat::Tool, command: &str) -> Ended {
    match tool.state {
        ToolState::Running => return Ended::Running,
        ToolState::Stopped => return Ended::Stopped,
        ToolState::Done | ToolState::Failed => {}
    }
    // A summary and its full output can both report exit codes. A zero cannot
    // overrule a failure reported by the tool or by another part of the call.
    let mut zero = false;
    let log = if tool.whole.is_empty() { &tool.details } else { &tool.whole };
    let missing = log.iter().any(|detail| matches!(detail, Detail::Left(n) if *n > 0));
    let mut tests = summary::Tests::default();
    for detail in tool.details.iter().chain(&tool.whole) {
        if let Detail::Output(line) = detail {
            tests.read(line);
        }
        if let Detail::Exit(code) = detail {
            if *code != 0 {
                return Ended::Code(*code);
            }
            zero = true;
        }
    }
    if tool.state == ToolState::Failed {
        return Ended::Failed;
    }
    tests.finish(zero, missing || uncertain(command))
}

/// The checks that the rows of a Thread hold, for the Thread `thread`, which must be the one that does the task `binding` is of: the rows of another Thread are another task's and are refused, whole.
/// The same call told twice (a Thread that is told again from its session) is one check, as it was told last.
pub fn from_thread(items: &[Item], thread: &str, binding: &Binding) -> Result<Told, Mismatch> {
    if !binding.owns_thread(thread) {
        return Err(Mismatch::Thread);
    }
    let mut by_call: BTreeMap<String, Observed> = BTreeMap::new();
    let mut folders = BTreeMap::new();
    let mut edits = Vec::new();
    for (row, item) in items.iter().enumerate() {
        let Item::Tool(tool) = item else { continue };
        if edits_files(&tool.kind) && tool.state == ToolState::Done {
            edits.push(row);
            continue;
        }
        if tool.kind != "execute" {
            continue;
        }
        // What the command does stands inside a shell that is started to run it (`bash -lc "cd app && npm test"`): the line is read as it was written and as it is once unwrapped.
        let Some((line, words)) = invocation(&tool.title, tool.args.as_deref()) else {
            continue;
        };
        let folder = check_folder(line, words);
        if folder.as_deref() != Some("") {
            folders.insert(row, folder);
        }
        let name = super::shown(words, MOST_NAME);
        let seen = Observed {
            key: tool.id.clone(),
            name,
            source: Source::Thread { call: tool.id.clone() },
            ended: ended_of(tool, words),
            order: row,
            visible: visible_of(tool),
            page: None,
        };
        by_call.insert(tool.id.clone(), seen);
    }
    let mut checks: Vec<Observed> = by_call.into_values().collect();
    checks.sort_by_key(|check| check.order);
    Ok(Told { checks, edits, folders })
}

// ---- what a pull request said --------------------------------------------------------------------

/// What GitHub's state of a check means as how it ended.
fn ended_by(state: CheckState) -> Ended {
    match state {
        CheckState::Passed => Ended::Green,
        CheckState::Failed => Ended::Failed,
        CheckState::Pending => Ended::Waiting,
        CheckState::Skipped => Ended::Skipped,
        CheckState::Cancelled => Ended::Stopped,
        CheckState::Unknown => Ended::Unsaid,
    }
}

/// A page that a service names, if it is a web page: nothing else is made a link.
fn web_page(url: &str) -> Option<String> {
    let url = url.trim();
    (url.starts_with("https://") && url.len() <= 400 && !url.chars().any(|one| one.is_control() || one.is_whitespace())).then(|| url.to_string())
}

/// The checks that a pull request has, each tied to the commit that GitHub had the branch at.
pub fn from_pull(pull: &crate::gitops::Pr) -> Vec<Observed> {
    let head = (!pull.head_sha.is_empty()).then(|| pull.head_sha.clone());
    pull.checks
        .items
        .iter()
        .map(|check| {
            let name = match &check.workflow {
                Some(workflow) if !workflow.is_empty() => format!("{workflow} / {}", check.name),
                _ => check.name.clone(),
            };
            let name = super::shown(&name, MOST_NAME);
            Observed {
                key: format!("pull:{}:{name}", pull.number),
                name,
                source: Source::Pull { number: pull.number, head: head.clone() },
                ended: ended_by(check.state),
                order: 0,
                visible: Visible::default(),
                page: check.url.as_deref().and_then(web_page),
            }
        })
        .collect()
}

// ---- runs that Cursio kept -----------------------------------------------------------------------

/// A run of a check that Cursio itself made and kept, as the one that made it wrote it down.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RunRecord {
    /// What the run is known by: the same run told twice is one.
    pub key: String,
    pub name: String,
    /// How it ended: the code, or none where a signal ended it.
    pub code: Option<i32>,
    /// The commit and the fingerprint of the files (`Anchor::state`) that it ran against.
    pub revision: String,
    pub state: String,
    /// The last lines that it printed.
    #[serde(default)]
    pub tail: Vec<String>,
}

/// The checks of the runs that were kept.
pub fn from_runs(runs: &[RunRecord]) -> Vec<Observed> {
    runs.iter()
        .map(|run| Observed {
            key: format!("run:{}", run.key),
            name: super::shown(&run.name, MOST_NAME),
            source: Source::Run { revision: run.revision.clone(), state: run.state.clone() },
            ended: match run.code {
                Some(0) => {
                    let mut tests = summary::Tests::default();
                    for line in &run.tail {
                        tests.read(line);
                    }
                    tests.finish(true, is_check(&run.name) && uncertain(&run.name))
                }
                Some(code) => Ended::Code(code),
                None => Ended::Stopped,
            },
            order: 0,
            visible: Visible {
                tail: run.tail.iter().rev().take(MOST_TAIL).rev().map(|line| super::masked(line.trim_end(), MOST_TAIL_WIDTH)).collect(),
                lines: run.tail.len(),
            },
            page: None,
        })
        .collect()
}

// ---- whether a check still stands ----------------------------------------------------------------

/// Says of each check what it came to and whether it still says anything of the files as they are now (`now`): a later check of the same name replaces it; a file edited in the Thread after it ended makes
/// it older than the files; a commit or a set of files other than the present ones makes it another's; a check that does not say which commit it is of cannot be tied to this one. `now` is where the
/// Worktree stands, or none where it could not be looked at: nothing can then be tied to it, and every check that counts is `Unplaced`.
pub fn settle(observed: Vec<Observed>, edits: &[usize], now: Option<&Anchor>) -> Vec<Check> {
    settle_in(observed, edits, now, &Default::default())
}

pub(super) fn settle_in(mut observed: Vec<Observed>, edits: &[usize], now: Option<&Anchor>, folders: &BTreeMap<usize, Option<String>>) -> Vec<Check> {
    let folder = |one: &Observed| match one.source {
        Source::Thread { .. } => folders.get(&one.order).map_or(Some(""), Option::as_deref),
        _ => Some(""),
    };
    // A check that is told twice is one: the last telling is what stays.
    let mut seen_keys = BTreeMap::new();
    for (at, one) in observed.iter().enumerate() {
        seen_keys.insert((one.source.kind(), one.key.clone()), at);
    }
    let mut at = 0;
    observed.retain(|one| {
        let keep = seen_keys.get(&(one.source.kind(), one.key.clone())) == Some(&at);
        at += 1;
        keep
    });
    let mut last = BTreeMap::new();
    for (at, one) in observed.iter().enumerate() {
        let Some(dir) = folder(one) else { continue };
        let slot = last.entry((one.source.kind(), dir, one.name.clone())).or_insert((one.order, at));
        if (one.order, at) >= *slot {
            *slot = (one.order, at);
        }
    }
    observed
        .into_iter()
        .enumerate()
        .map(|(at, seen)| {
            let dir = folder(&seen);
            let latest = dir.and_then(|dir| last.get(&(seen.source.kind(), dir, seen.name.clone()))) == Some(&(seen.order, at));
            let currency = if dir.is_none() {
                Currency::Unplaced
            } else if !latest {
                Currency::Superseded
            } else if let Some(now) = now {
                match &seen.source {
                    Source::Thread { .. } if edits.iter().any(|edit| *edit > seen.order) => Currency::AfterEdit,
                    Source::Thread { .. } => Currency::Current,
                    Source::Pull { .. } if now.dirty.partly || now.revision.is_empty() => Currency::Unplaced,
                    Source::Pull { head: None, .. } => Currency::Unplaced,
                    Source::Pull { head: Some(head), .. } if *head != now.revision => Currency::OtherRevision { was: head.clone() },
                    Source::Pull { .. } if !now.dirty.is_clean() => Currency::Changed,
                    Source::Pull { .. } => Currency::Current,
                    Source::Run { revision, state } if revision.is_empty() || state.is_empty() || now.dirty.partly => Currency::Unplaced,
                    Source::Run { revision, .. } if *revision != now.revision => Currency::OtherRevision { was: revision.clone() },
                    Source::Run { state, .. } if *state != now.state => Currency::Changed,
                    Source::Run { .. } => Currency::Current,
                }
            } else {
                Currency::Unplaced
            };
            let outcome = seen.ended.outcome();
            Check { seen, outcome, currency }
        })
        .collect()
}
