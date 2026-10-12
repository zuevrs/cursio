//! The sessions that agents had before, as a project can go back to them.
//!
//! Claude Code, Codex and omp keep each session they had in a file of their own
//! (`~/.claude/projects/<folder>/<id>.jsonl`, `~/.codex/sessions/<day>/rollout-*.jsonl`,
//! `~/.omp/agent/sessions/<folder>/<time>_<id>.jsonl`), and can be told to start again
//! from one: `claude --resume <id>`, `codex resume <id>`, `omp --resume <id>`.
//! This reads those files, and only reads: it lists the ones of a project, the
//! newest first, each with the first thing the user asked, so that one can be
//! picked from the list. What a file has in it is not understood any further, and
//! what is not as expected is skipped: the formats are the agents' to change.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::fs::File;
use std::io::{BufRead, BufReader, Read};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// The most of a file that is read to find what was asked first in it.
const HEAD: u64 = 384 * 1024;

/// The most files of an agent that are looked into for the ones of a project.
const MOST_FILES: usize = 800;

/// How long a title is, in characters.
const TITLE: usize = 90;

/// A file of Codex or omp that was written to this recently belongs to a session
/// that is going on: it is not an earlier one.
const LIVE: Duration = Duration::from_secs(30);

/// The agents that keep sessions that can be gone back to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Product {
    Claude,
    Codex,
    Omp,
}

impl Product {
    /// What the agent is called, as the rail calls it.
    pub fn name(self) -> &'static str {
        match self {
            Product::Claude => "Claude Code",
            Product::Codex => "Codex",
            Product::Omp => "omp",
        }
    }

    /// What the agent is called in what is kept of the user's choices.
    pub fn key(self) -> &'static str {
        match self {
            Product::Claude => "claude",
            Product::Codex => "codex",
            Product::Omp => "omp",
        }
    }

    /// What is typed in a shell to go back to a session. An id is only ever
    /// what the agent wrote as one; anything else is not typed.
    pub fn resume(self, id: &str) -> Option<String> {
        if id.is_empty() || !id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') {
            return None;
        }
        Some(match self {
            Product::Claude => format!("claude --resume {id}"),
            Product::Codex => format!("codex resume {id}"),
            Product::Omp => format!("omp --resume {id}"),
        })
    }
}

impl Product {
    /// The agent that a name or a program is of: `claude`, `Claude Code` and `omp`, as the rail and the shell say them.
    pub fn named(name: &str) -> Option<Product> {
        match name.trim().to_ascii_lowercase().as_str() {
            "claude" | "claude code" | "claude-code" => Some(Product::Claude),
            "codex" => Some(Product::Codex),
            "omp" => Some(Product::Omp),
            _ => None,
        }
    }

    /// The adapter that runs the agent over ACP, and the name it is shown by: omp speaks ACP itself, and
    /// Claude Code and Codex through the adapters of the ACP registry, which tell what was said in a session as
    /// omp does (and which need `npx`).
    fn adapter(self) -> (&'static str, &'static str) {
        match self {
            Product::Omp => ("omp", "omp acp"),
            Product::Claude => ("Claude Code", "npx -y @agentclientprotocol/claude-agent-acp"),
            Product::Codex => ("Codex", "npx -y @agentclientprotocol/codex-acp"),
        }
    }

    /// What is typed in a shell to run the agent in its own screen: going back to a session, when there is one. A
    /// session is only ever what the agent wrote as an id.
    pub fn terminal(self, session: Option<&str>) -> Option<String> {
        match session {
            Some(id) => self.resume(id),
            None => Some(self.key().to_string()),
        }
    }

    /// What is typed in a shell to run the agent as a conversation: `cursio acp` runs it over the Agent Client
    /// Protocol, where it tells what was said, and the window shows it as a chat. Going back to a session of its
    /// own (`loadSession`), when there is one.
    pub fn chat(self, session: Option<&str>) -> Option<String> {
        let (name, agent) = self.adapter();
        let resume = match session {
            Some(id) => {
                self.resume(id)?;
                format!(" --resume {id}")
            }
            None => String::new(),
        };
        Some(format!("\"$CURSIO_BIN\" acp --name \"{name}\"{resume} -- {agent}"))
    }

    /// What is typed in a shell to go back to a session as a conversation.
    pub fn resume_as_chat(self, id: &str) -> Option<String> {
        self.chat(Some(id))
    }
}

/// What a session is kept under among the names the user gave to sessions: the
/// agent, and the id that the agent wrote. Ids of different agents do not
/// meet, but the agent is in the key all the same.
pub fn name_key(product: Product, id: &str) -> String {
    format!("{}:{id}", product.key())
}

/// A session that is over, or at least not being worked in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Past {
    pub product: Product,
    pub id: String,
    /// What was asked first, in a line.
    pub title: String,
    /// The folder it was in: where it is gone back to from.
    pub cwd: PathBuf,
    /// When it was last written to.
    pub at: SystemTime,
    /// The file the agent keeps it in, when it is on this computer: what it used
    /// and how it ended are read from there (see `digest`).
    pub file: Option<PathBuf>,
}

/// A session as one computer tells it to a window on another: how long ago it
/// was last written to, and not when, for two computers do not keep one time.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Told {
    pub product: Product,
    pub id: String,
    pub title: String,
    pub cwd: String,
    pub secs_ago: u64,
}

impl Past {
    /// What a computer says of it, at `now` by its own clock.
    pub fn told(&self, now: SystemTime) -> Told {
        Told {
            product: self.product,
            id: self.id.clone(),
            title: self.title.clone(),
            cwd: self.cwd.to_string_lossy().into_owned(),
            secs_ago: now.duration_since(self.at).unwrap_or_default().as_secs(),
        }
    }
}

impl Told {
    /// The session, as it is when it is heard at `now` by the clock of the one that hears it.
    pub fn past(&self, now: SystemTime) -> Past {
        Past {
            product: self.product,
            id: self.id.clone(),
            title: self.title.clone(),
            cwd: PathBuf::from(&self.cwd),
            at: now.checked_sub(Duration::from_secs(self.secs_ago)).unwrap_or(SystemTime::UNIX_EPOCH),
            file: None,
        }
    }
}

/// The sessions of a project on this computer that are over, as they are told
/// to a window on another one.
pub fn earlier_here(root: &Path, most: usize) -> Vec<Told> {
    let now = SystemTime::now();
    match Homes::here() {
        Some(homes) => earlier(root, &homes, most, now).iter().map(|past| past.told(now)).collect(),
        None => Vec::new(),
    }
}

/// Where the agents keep what they remember.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Homes {
    pub claude: PathBuf,
    pub codex: PathBuf,
    pub omp: PathBuf,
}

impl Homes {
    /// As the agents find theirs: the folder the environment says, else the
    /// one in the home folder.
    pub fn of(home: &Path, claude: Option<PathBuf>, codex: Option<PathBuf>, omp: Option<PathBuf>) -> Homes {
        let named = |dir: Option<PathBuf>, otherwise: &str| match dir {
            Some(dir) if dir.is_absolute() => dir,
            _ => home.join(otherwise),
        };
        Homes { claude: named(claude, ".claude"), codex: named(codex, ".codex"), omp: named(omp, ".omp/agent") }
    }

    /// The ones of this user, from the environment.
    pub fn here() -> Option<Homes> {
        let home = crate::procinfo::home()?;
        let env = |name: &str| std::env::var_os(name).filter(|value| !value.is_empty()).map(PathBuf::from);
        Some(Homes::of(&home, env("CLAUDE_CONFIG_DIR"), env("CODEX_HOME"), env("PI_CODING_AGENT_DIR")))
    }
}

/// The name Claude Code gives the folder that keeps what it remembers of a
/// project: its path, with everything that is not a letter or a digit a dash.
pub fn claude_folder(root: &Path) -> String {
    root.to_string_lossy().chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect()
}

/// The sessions of a project that are not being worked in, the newest first, at
/// most `most` of them. A session in a folder inside the project is the
/// project's.
pub fn earlier(root: &Path, homes: &Homes, most: usize, now: SystemTime) -> Vec<Past> {
    // The agents say where they were as the system tells them (a program's folder never goes through a
    // link), and the shell may say it as it was typed: both are the project.
    let mut roots = vec![root.to_path_buf()];
    if let Ok(real) = root.canonicalize()
        && real != root
    {
        roots.push(real);
    }
    let mut all = claude_sessions(&roots, &homes.claude);
    all.extend(codex_sessions(&roots, &homes.codex, now));
    all.extend(omp_sessions(&roots, &homes.omp, now));
    all.sort_by(|a, b| b.at.cmp(&a.at).then_with(|| a.id.cmp(&b.id)));
    all.truncate(most);
    all
}

// ---- Claude Code -----------------------------------------------------------

/// The ids of the sessions that are going on right now: each of them is in a
/// file of its own in `sessions`, while the program that has it is there.
fn claude_live(home: &Path) -> HashSet<String> {
    let mut live = HashSet::new();
    let Ok(dir) = std::fs::read_dir(home.join("sessions")) else {
        return live;
    };
    for entry in dir.flatten() {
        let path = entry.path();
        if path.extension().and_then(|ext| ext.to_str()) != Some("json") {
            continue;
        }
        let Some(report) = read_small(&path).and_then(|text| serde_json::from_str::<Value>(&text).ok()) else {
            continue;
        };
        let alive = report.get("pid").and_then(Value::as_i64).is_some_and(alive);
        if let (true, Some(id)) = (alive, report.get("sessionId").and_then(Value::as_str)) {
            live.insert(id.to_string());
        }
    }
    live
}

/// Whether a program with that process id is there.
fn alive(pid: i64) -> bool {
    let Ok(pid) = i32::try_from(pid) else {
        return false;
    };
    if pid <= 0 {
        return false;
    }
    // Signal 0 only asks; not being let to send it says the program is there.
    unsafe { libc::kill(pid, 0) == 0 || std::io::Error::last_os_error().raw_os_error() == Some(libc::EPERM) }
}

fn claude_sessions(roots: &[PathBuf], home: &Path) -> Vec<Past> {
    let projects = home.join("projects");
    let own: Vec<String> = roots.iter().map(|root| claude_folder(root)).collect();
    let Ok(folders) = std::fs::read_dir(&projects) else {
        return Vec::new();
    };
    // The folder of the project itself, and the ones of the folders in it: they
    // begin with the same words (and may be those of another project, which
    // the folder a session says it was in tells).
    let mine: Vec<PathBuf> = folders
        .flatten()
        .filter(|entry| {
            let name = entry.file_name().to_string_lossy().into_owned();
            own.iter().any(|own| name == *own || name.starts_with(&format!("{own}-")))
        })
        .map(|entry| entry.path())
        .collect();
    let live = claude_live(home);
    let mut found = Vec::new();
    for folder in mine {
        let Ok(files) = std::fs::read_dir(&folder) else { continue };
        let mut files: Vec<(SystemTime, PathBuf)> = files
            .flatten()
            .filter(|entry| entry.path().extension().and_then(|ext| ext.to_str()) == Some("jsonl"))
            .filter_map(|entry| Some((entry.metadata().ok()?.modified().ok()?, entry.path())))
            .collect();
        files.sort_by_key(|file| std::cmp::Reverse(file.0));
        for (at, path) in files.into_iter().take(MOST_FILES) {
            let Some(id) = path.file_stem().and_then(|stem| stem.to_str()).map(str::to_string) else { continue };
            if live.contains(&id) {
                continue;
            }
            let Some(head) = claude_head(&path) else { continue };
            // The folder that a session says it was in is the project's, or in it.
            let Some(cwd) = head.cwd.filter(|cwd| within(roots, cwd)) else { continue };
            let Some(title) = head.title else { continue };
            found.push(Past { product: Product::Claude, id, title, cwd, at, file: Some(path) });
        }
    }
    found
}

/// What the first lines of a Claude Code session say: where it was, and what
/// was asked first.
struct ClaudeHead {
    cwd: Option<PathBuf>,
    title: Option<String>,
}

fn claude_head(path: &Path) -> Option<ClaudeHead> {
    let mut head = ClaudeHead { cwd: None, title: None };
    for line in head_lines(path)? {
        let Ok(report) = serde_json::from_str::<Value>(&line) else { continue };
        if head.cwd.is_none()
            && let Some(cwd) = report.get("cwd").and_then(Value::as_str).filter(|cwd| cwd.starts_with('/'))
        {
            head.cwd = Some(PathBuf::from(cwd));
        }
        if head.title.is_none()
            && report.get("type").and_then(Value::as_str) == Some("user")
            && report.get("isSidechain").and_then(Value::as_bool) != Some(true)
            && report.get("isMeta").and_then(Value::as_bool) != Some(true)
        {
            head.title = report.get("message").and_then(|message| message.get("content")).and_then(asked);
        }
        if head.cwd.is_some() && head.title.is_some() {
            break;
        }
    }
    Some(head)
}

/// What the user asked, in a message of Claude Code: a text, or a list of
/// parts of which the first that is words is the one.
fn asked(content: &Value) -> Option<String> {
    match content {
        Value::String(text) => title_of(text),
        Value::Array(parts) => parts
            .iter()
            .filter(|part| part.get("type").and_then(Value::as_str) == Some("text"))
            .filter_map(|part| part.get("text").and_then(Value::as_str))
            .find_map(title_of),
        _ => None,
    }
}

// ---- Codex -----------------------------------------------------------------

fn codex_sessions(roots: &[PathBuf], home: &Path, now: SystemTime) -> Vec<Past> {
    let mut rollouts = Vec::new();
    collect_rollouts(&home.join("sessions"), &mut rollouts, 0);
    // The names begin with the day and the time: the last is the newest.
    rollouts.sort();
    rollouts.reverse();
    let mut found = Vec::new();
    for path in rollouts.into_iter().take(MOST_FILES) {
        let Some(at) = std::fs::metadata(&path).and_then(|meta| meta.modified()).ok() else { continue };
        // Being written to: that session is going on.
        if now.duration_since(at).is_ok_and(|ago| ago < LIVE) {
            continue;
        }
        let Some(lines) = head_lines(&path) else { continue };
        let mut lines = lines.into_iter();
        let Some(meta) = lines.next().and_then(|line| serde_json::from_str::<Value>(&line).ok()) else { continue };
        if meta.get("type").and_then(Value::as_str) != Some("session_meta") {
            continue;
        }
        let payload = meta.get("payload");
        let (Some(id), Some(cwd)) = (
            payload.and_then(|payload| payload.get("id")).and_then(Value::as_str),
            payload.and_then(|payload| payload.get("cwd")).and_then(Value::as_str).map(PathBuf::from),
        ) else {
            continue;
        };
        if !cwd.is_absolute() || !within(roots, &cwd) {
            continue;
        }
        let title = lines.find_map(|line| codex_asked(&serde_json::from_str::<Value>(&line).ok()?));
        let Some(title) = title else { continue };
        found.push(Past { product: Product::Codex, id: id.to_string(), title, cwd, at, file: Some(path) });
    }
    found
}

/// Every `rollout-*.jsonl` under the folder of the days, a few folders deep.
fn collect_rollouts(dir: &Path, into: &mut Vec<PathBuf>, depth: usize) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let path = entry.path();
        let Ok(kind) = entry.file_type() else { continue };
        if kind.is_dir() && depth < 3 {
            collect_rollouts(&path, into, depth + 1);
        } else if kind.is_file() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.starts_with("rollout-") && name.ends_with(".jsonl") {
                into.push(path);
            }
        }
    }
}

/// What the user asked, in a line of a session of Codex: it says it as an
/// event, and as a message of the conversation.
fn codex_asked(line: &Value) -> Option<String> {
    let payload = line.get("payload")?;
    match (line.get("type").and_then(Value::as_str)?, payload.get("type").and_then(Value::as_str)) {
        ("event_msg", Some("user_message")) => payload.get("message").and_then(Value::as_str).and_then(title_of),
        ("response_item", Some("message")) if payload.get("role").and_then(Value::as_str) == Some("user") => payload
            .get("content")?
            .as_array()?
            .iter()
            .filter_map(|part| part.get("text").and_then(Value::as_str))
            .find_map(title_of),
        _ => None,
    }
}

// ---- omp -------------------------------------------------------------------

/// The name omp gives the folder that keeps the sessions of a folder: its path
/// without the slash it begins with, the slashes (and colons) as dashes, and
/// two dashes on each side.
pub fn omp_folder(root: &Path) -> String {
    let path = root.to_string_lossy();
    let path: String =
        path.trim_start_matches('/').chars().map(|c| if matches!(c, '/' | '\\' | ':') { '-' } else { c }).collect();
    format!("--{path}--")
}

/// The sessions of omp of a project that are not being written to. omp keeps
/// each one as `<time>_<id>.jsonl` in the folder of the place it was in, with
/// the title it gave it on the first line and where it was on the second.
fn omp_sessions(roots: &[PathBuf], home: &Path, now: SystemTime) -> Vec<Past> {
    let Ok(folders) = std::fs::read_dir(home.join("sessions")) else {
        return Vec::new();
    };
    let own: Vec<String> = roots.iter().map(|root| omp_folder(root)).collect();
    // The folder of the project itself, and the ones of the folders in it (which begin with the same words,
    // and may be those of another project: the folder a session says it was in tells).
    let mine: Vec<PathBuf> = folders
        .flatten()
        .filter(|entry| {
            let name = entry.file_name().to_string_lossy().into_owned();
            own.iter().any(|own| name == *own || name.starts_with(&format!("{}-", own.strip_suffix("--").unwrap_or(own))))
        })
        .map(|entry| entry.path())
        .collect();
    let mut found = Vec::new();
    for folder in mine {
        let Ok(files) = std::fs::read_dir(&folder) else { continue };
        let mut files: Vec<(SystemTime, PathBuf)> = files
            .flatten()
            .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_file()))
            .filter(|entry| entry.path().extension().and_then(|ext| ext.to_str()) == Some("jsonl"))
            .filter_map(|entry| Some((entry.metadata().ok()?.modified().ok()?, entry.path())))
            .collect();
        files.sort_by_key(|file| std::cmp::Reverse(file.0));
        for (at, path) in files.into_iter().take(MOST_FILES) {
            // Being written to: that session is going on.
            if now.duration_since(at).is_ok_and(|ago| ago < LIVE) {
                continue;
            }
            let Some(head) = omp_head(&path) else { continue };
            let (Some(id), Some(cwd), Some(title)) = (head.id, head.cwd, head.title) else { continue };
            if !within(roots, &cwd) {
                continue;
            }
            found.push(Past { product: Product::Omp, id, title, cwd, at, file: Some(path) });
        }
    }
    found
}

/// What the first lines of a session of omp say: its id and where it was, and
/// a title: the one omp wrote for it, else what was asked first.
struct OmpHead {
    id: Option<String>,
    cwd: Option<PathBuf>,
    title: Option<String>,
}

fn omp_head(path: &Path) -> Option<OmpHead> {
    let mut head = OmpHead { id: None, cwd: None, title: None };
    let mut asked_first = None;
    for line in head_lines(path)? {
        let Ok(report) = serde_json::from_str::<Value>(&line) else { continue };
        match report.get("type").and_then(Value::as_str) {
            Some("title") => {
                head.title = report.get("title").and_then(Value::as_str).and_then(title_of);
            }
            Some("session") => {
                head.id = report.get("id").and_then(Value::as_str).map(str::to_string);
                head.cwd = report.get("cwd").and_then(Value::as_str).filter(|cwd| cwd.starts_with('/')).map(PathBuf::from);
            }
            Some("message") if asked_first.is_none() => {
                let message = report.get("message");
                if message.and_then(|message| message.get("role")).and_then(Value::as_str) == Some("user") {
                    asked_first = message.and_then(|message| message.get("content")).and_then(asked);
                }
            }
            _ => {}
        }
        if head.id.is_some() && head.cwd.is_some() && (head.title.is_some() || asked_first.is_some()) {
            break;
        }
    }
    if head.title.is_none() {
        head.title = asked_first;
    }
    Some(head)
}

// ---- what a session used, and how it ended -----------------------------------

/// The tokens a session used, in three kinds. What a model is given that it has
/// not read before (`fresh`, with what is put in its cache) and what it wrote
/// (`out`) are what a session is said to cost; what it read again from its
/// cache (`cached`) is a much larger number, and is told apart so that it does
/// not make the other look small.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Usage {
    pub fresh: u64,
    pub out: u64,
    pub cached: u64,
}

impl Usage {
    /// What a session cost, in tokens.
    pub fn total(self) -> u64 {
        self.fresh.saturating_add(self.out)
    }

    fn add(&mut self, other: Usage) {
        self.fresh = self.fresh.saturating_add(other.fresh);
        self.out = self.out.saturating_add(other.out);
        self.cached = self.cached.saturating_add(other.cached);
    }
}

/// What a session used and how it ended, as one computer tells it to a window on another: how long ago
/// it was last at work (and not when, for two computers do not keep one time), the project it was in,
/// and what its file says of it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct UsedTold {
    pub root: String,
    pub product: Product,
    pub id: String,
    pub secs_ago: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub usage: Option<Usage>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub recap: Option<String>,
}

impl UsedTold {
    /// What was read of the session, as the card holds it.
    pub fn digest(&self) -> Digest {
        Digest { usage: self.usage, recap: self.recap.clone() }
    }

    /// The session as a row of what was used, at `now` by the clock of the one that hears it; none when
    /// it used nothing.
    pub fn used(&self, now: SystemTime) -> Option<Used> {
        Some(Used {
            product: self.product,
            root: PathBuf::from(&self.root),
            at: now.checked_sub(Duration::from_secs(self.secs_ago)).unwrap_or(UNIX_EPOCH),
            usage: self.usage?,
        })
    }
}

/// What the sessions that are over used, in these projects: the newest `most` of each, and only those that
/// were at work within `within` (any, when it is none). For a computer to tell another what its agents did.
pub fn used_in(homes: &Homes, roots: &[PathBuf], most: usize, within: Option<Duration>, now: SystemTime) -> Vec<UsedTold> {
    let mut told = Vec::new();
    for root in roots {
        for past in earlier(root, homes, most, now) {
            let ago = now.duration_since(past.at).unwrap_or_default();
            if within.is_some_and(|within| ago > within) {
                continue;
            }
            let Some(digest) = digest(&past) else { continue };
            if digest.usage.is_none() && digest.recap.is_none() {
                continue;
            }
            told.push(UsedTold {
                root: root.to_string_lossy().into_owned(),
                product: past.product,
                id: past.id,
                secs_ago: ago.as_secs(),
                usage: digest.usage,
                recap: digest.recap,
            });
        }
    }
    told
}

/// The same, for the sessions of this computer's own agents.
pub fn used_here(roots: &[PathBuf], most: usize, within: Option<Duration>) -> Vec<UsedTold> {
    match Homes::here() {
        Some(homes) => used_in(&homes, roots, most, within, SystemTime::now()),
        None => Vec::new(),
    }
}

/// A count of tokens, in as few letters as there can be: `812`, `9.9k`, `123k`, `1.3M`.
pub fn tokens_said(count: u64) -> String {
    match count {
        0..1000 => count.to_string(),
        1000..10_000 => format!("{:.1}k", count as f64 / 1000.0),
        10_000..1_000_000 => format!("{}k", count / 1000),
        1_000_000..10_000_000 => format!("{:.1}M", count as f64 / 1_000_000.0),
        _ => format!("{}M", count / 1_000_000),
    }
}

/// What reading a session's file gave: what it used, and the last thing the
/// agent said (its first sentence).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Digest {
    pub usage: Option<Usage>,
    pub recap: Option<String>,
}

/// The longest a file is that is read through for its digest: past that it is
/// not worth the wait.
const MOST_DIGESTED: u64 = 256 * 1024 * 1024;

/// How long a recap is, in characters.
const RECAP: usize = 110;

/// What a file was like when it was read (its time and its length), and what
/// was read of it.
type Known = (SystemTime, u64, Digest);

/// What was read of the files already, and what they were like then: a file
/// that has not changed is not read again.
fn digests() -> &'static Mutex<HashMap<PathBuf, Known>> {
    static KNOWN: OnceLock<Mutex<HashMap<PathBuf, Known>>> = OnceLock::new();
    KNOWN.get_or_init(Mutex::default)
}

/// What a session used and how it ended, from its file. A file is read through
/// (a long one takes a moment: this is for a thread that is not the window's),
/// once for as long as it is the same.
pub fn digest(past: &Past) -> Option<Digest> {
    let path = past.file.as_ref()?;
    let meta = std::fs::metadata(path).ok()?;
    let (at, len) = (meta.modified().ok()?, meta.len());
    if len > MOST_DIGESTED {
        return None;
    }
    if let Ok(known) = digests().lock()
        && let Some((seen_at, seen_len, digest)) = known.get(path)
        && *seen_at == at
        && *seen_len == len
    {
        return Some(digest.clone());
    }
    let digest = digest_file(past.product, path)?;
    if let Ok(mut known) = digests().lock() {
        if known.len() >= 256 {
            known.clear();
        }
        known.insert(path.clone(), (at, len, digest.clone()));
    }
    Some(digest)
}

/// A file read a line at a time, each handed to what makes a digest of the lines of an agent.
fn digest_file(product: Product, path: &Path) -> Option<Digest> {
    let mut reader = BufReader::with_capacity(256 * 1024, File::open(path).ok()?);
    let mut fold = Fold::of(product);
    let mut line = Vec::new();
    loop {
        line.clear();
        if reader.read_until(b'\n', &mut line).ok()? == 0 {
            break;
        }
        // A line that is cut off by the end of the file is one that is being written.
        if line.last() != Some(&b'\n') {
            break;
        }
        fold.line(&String::from_utf8_lossy(&line));
    }
    Some(fold.done())
}

/// What each agent's lines add up to.
enum Fold {
    Claude(ClaudeFold),
    Codex(CodexFold),
    Omp(OmpFold),
}

impl Fold {
    fn of(product: Product) -> Fold {
        match product {
            Product::Claude => Fold::Claude(ClaudeFold::default()),
            Product::Codex => Fold::Codex(CodexFold::default()),
            Product::Omp => Fold::Omp(OmpFold::default()),
        }
    }

    fn line(&mut self, text: &str) {
        match self {
            Fold::Claude(fold) => fold.line(text),
            Fold::Codex(fold) => fold.line(text),
            Fold::Omp(fold) => fold.line(text),
        }
    }

    fn done(self) -> Digest {
        let (usage, recap) = match self {
            Fold::Claude(fold) => fold.done(),
            Fold::Codex(fold) => fold.done(),
            Fold::Omp(fold) => fold.done(),
        };
        Digest { usage: usage.filter(|usage| usage.total() > 0 || usage.cached > 0), recap: recap.and_then(|said| recap_of(&said)) }
    }
}

/// The number that a key of an object holds.
fn count(object: &Value, key: &str) -> u64 {
    object.get(key).and_then(Value::as_u64).unwrap_or(0)
}

// ---- what the agents used lately ----------------------------------------------

/// What was used, by each agent: so that each can be priced as it is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Kinds {
    pub claude: Usage,
    pub codex: Usage,
    pub omp: Usage,
}

impl Kinds {
    fn add(&mut self, product: Product, usage: Usage) {
        match product {
            Product::Claude => self.claude.add(usage),
            Product::Codex => self.codex.add(usage),
            Product::Omp => self.omp.add(usage),
        }
    }

    /// The tokens that were used, of all of them (what a session is said to cost).
    pub fn total(&self) -> u64 {
        self.claude.total().saturating_add(self.codex.total()).saturating_add(self.omp.total())
    }

    /// What it came to in money, with the prices that were given: for Claude Code, Codex and omp, in that
    /// order. With no price for an agent that was used there is no amount: a part of it would read as all.
    pub fn cost(&self, prices: [Option<crate::config::Price>; 3]) -> Option<f64> {
        let mut sum = 0.0;
        let mut any = false;
        for (usage, price) in [(self.claude, prices[0]), (self.codex, prices[1]), (self.omp, prices[2])] {
            if usage.total() == 0 && usage.cached == 0 {
                continue;
            }
            let price = price?;
            sum += (usage.fresh as f64 * price.fresh + usage.out as f64 * price.out + usage.cached as f64 * price.cached)
                / 1_000_000.0;
            any = true;
        }
        any.then_some(sum)
    }
}

/// A session that was read for what it used, with the project it was in.
#[derive(Clone, Debug)]
pub struct Used {
    pub product: Product,
    pub root: PathBuf,
    /// When it was last at work: the day it is counted on.
    pub at: SystemTime,
    pub usage: Usage,
}

/// What the agents used in each of the last days, and in each project.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Spend {
    /// What day it is on the clock of this computer, counted from the first of January 1970.
    pub today: i64,
    /// Today first.
    pub days: Vec<Kinds>,
    /// Each project that had any, the one that used most first.
    pub projects: Vec<(PathBuf, Kinds)>,
    /// How many sessions it is of.
    pub sessions: usize,
}

impl Spend {
    /// The day of the week of the day `ago` days back, from 0 for Sunday.
    pub fn weekday(&self, ago: usize) -> usize {
        // The first of January 1970 was a Thursday.
        (self.today - ago as i64 + 4).rem_euclid(7) as usize
    }

    pub fn today(&self) -> Kinds {
        self.days.first().copied().unwrap_or_default()
    }

    /// All the days.
    pub fn all(&self) -> Kinds {
        let mut all = Kinds::default();
        for day in &self.days {
            all.claude.add(day.claude);
            all.codex.add(day.codex);
            all.omp.add(day.omp);
        }
        all
    }
}

/// What these sessions used in each of the last `days` days, and in each project. A session is counted
/// on the day it was last at work (a file says when it was written to, not how it was spread over
/// days), and those older than the days are left out. `offset` is how many seconds the clock of this
/// computer is ahead of UTC: a day is one on that clock.
pub fn spend(rows: &[Used], now: SystemTime, offset: i64, days: usize) -> Spend {
    let day_of = |at: SystemTime| -> i64 {
        let secs = match at.duration_since(UNIX_EPOCH) {
            Ok(after) => after.as_secs() as i64,
            Err(before) => -(before.duration().as_secs() as i64),
        };
        (secs + offset).div_euclid(86_400)
    };
    let today = day_of(now);
    let mut out = Spend { today, days: vec![Kinds::default(); days], ..Spend::default() };
    let mut by_project: Vec<(PathBuf, Kinds)> = Vec::new();
    for row in rows {
        // A clock that is a little ahead of this one is today.
        let ago = (today - day_of(row.at)).max(0) as usize;
        if ago >= days {
            continue;
        }
        out.sessions += 1;
        out.days[ago].add(row.product, row.usage);
        match by_project.iter_mut().find(|(root, _)| *root == row.root) {
            Some((_, kinds)) => kinds.add(row.product, row.usage),
            None => {
                let mut kinds = Kinds::default();
                kinds.add(row.product, row.usage);
                by_project.push((row.root.clone(), kinds));
            }
        }
    }
    by_project.retain(|(_, kinds)| kinds.total() > 0);
    by_project.sort_by(|a, b| b.1.total().cmp(&a.1.total()).then_with(|| a.0.cmp(&b.0)));
    out.projects = by_project;
    out
}

/// How many seconds the clock of this computer is ahead of UTC at a moment.
// A `long` is an `i64` where this is built, and the conversion is for the places where it is less.
#[allow(clippy::useless_conversion)]
pub fn utc_offset(at: SystemTime) -> i64 {
    // The type of the call is left to it (`as _`): `time_t` is named by the C library, and on musl its name is one that is going to change.
    let secs = at.duration_since(UNIX_EPOCH).map(|after| after.as_secs()).unwrap_or(0) as _;
    // SAFETY: a plain call of the C library, which writes to memory of ours.
    unsafe {
        let mut local: libc::tm = std::mem::zeroed();
        if libc::localtime_r(&secs, &mut local).is_null() { 0 } else { i64::from(local.tm_gmtoff) }
    }
}

/// The words in the parts of a message that are words, the last of them: the
/// parts are `{"type": "text", "text": …}`, or `output_text` in Codex.
fn last_words(content: &Value) -> Option<String> {
    match content {
        Value::String(text) => Some(text.clone()),
        Value::Array(parts) => parts
            .iter()
            .filter(|part| matches!(part.get("type").and_then(Value::as_str), Some("text" | "output_text")))
            .filter_map(|part| part.get("text").and_then(Value::as_str))
            .rfind(|text| !text.trim().is_empty())
            .map(str::to_string),
        _ => None,
    }
}

/// Claude Code writes a message as one line for each of its parts, each with
/// what the message used so far: the last of a message is what it used, and
/// a message is counted once.
#[derive(Default)]
struct ClaudeFold {
    by_message: HashMap<String, Usage>,
    said: Option<String>,
}

impl ClaudeFold {
    fn line(&mut self, text: &str) {
        // Most lines are not its own, and some are very long: only what can be one is read.
        if !text.contains("\"usage\"") {
            return;
        }
        let Ok(line) = serde_json::from_str::<Value>(text) else { return };
        if line.get("type").and_then(Value::as_str) != Some("assistant") {
            return;
        }
        let Some(message) = line.get("message") else { return };
        let Some(usage) = message.get("usage") else { return };
        let key = [message.get("id"), line.get("requestId"), line.get("uuid")]
            .into_iter()
            .flatten()
            .find_map(Value::as_str)
            .unwrap_or_default()
            .to_string();
        let used = Usage {
            fresh: count(usage, "input_tokens").saturating_add(count(usage, "cache_creation_input_tokens")),
            out: count(usage, "output_tokens"),
            cached: count(usage, "cache_read_input_tokens"),
        };
        if key.is_empty() {
            // Nothing to tell it from another by: it stands for itself.
            self.by_message.insert(format!("line-{}", self.by_message.len()), used);
        } else {
            self.by_message.insert(key, used);
        }
        // What a helper said is not how the session ended.
        if line.get("isSidechain").and_then(Value::as_bool) != Some(true)
            && let Some(words) = message.get("content").and_then(last_words)
        {
            self.said = Some(words);
        }
    }

    fn done(self) -> (Option<Usage>, Option<String>) {
        let mut all = Usage::default();
        for used in self.by_message.values() {
            all.add(*used);
        }
        (Some(all), self.said)
    }
}

/// Codex says how much it used so far, again and again: the last is all of it.
#[derive(Default)]
struct CodexFold {
    last_total: Option<String>,
    said: Option<String>,
}

impl CodexFold {
    fn line(&mut self, text: &str) {
        if text.contains("\"total_token_usage\"") {
            self.last_total = Some(text.to_string());
        } else if text.contains("\"agent_message\"")
            && let Ok(line) = serde_json::from_str::<Value>(text)
            && let Some(payload) = line.get("payload")
            && payload.get("type").and_then(Value::as_str) == Some("agent_message")
            && let Some(words) = payload.get("message").and_then(Value::as_str).filter(|words| !words.trim().is_empty())
        {
            self.said = Some(words.to_string());
        }
    }

    fn done(self) -> (Option<Usage>, Option<String>) {
        let usage = self
            .last_total
            .and_then(|text| serde_json::from_str::<Value>(&text).ok())
            .and_then(|line| line.get("payload")?.get("info")?.get("total_token_usage").cloned())
            .map(|total| {
                let cached = count(&total, "cached_input_tokens");
                Usage { fresh: count(&total, "input_tokens").saturating_sub(cached), out: count(&total, "output_tokens"), cached }
            });
        (usage, self.said)
    }
}

/// omp says what each of its messages used.
#[derive(Default)]
struct OmpFold {
    all: Usage,
    any: bool,
    said: Option<String>,
}

impl OmpFold {
    fn line(&mut self, text: &str) {
        if !text.contains("\"usage\"") {
            return;
        }
        let Ok(line) = serde_json::from_str::<Value>(text) else { return };
        let Some(message) = line.get("message").filter(|_| line.get("type").and_then(Value::as_str) == Some("message")) else {
            return;
        };
        if message.get("role").and_then(Value::as_str) != Some("assistant") {
            return;
        }
        let Some(usage) = message.get("usage") else { return };
        self.any = true;
        self.all.add(Usage {
            fresh: count(usage, "input").saturating_add(count(usage, "cacheWrite")),
            out: count(usage, "output"),
            cached: count(usage, "cacheRead"),
        });
        if let Some(words) = message.get("content").and_then(last_words) {
            self.said = Some(words);
        }
    }

    fn done(self) -> (Option<Usage>, Option<String>) {
        (self.any.then_some(self.all), self.said)
    }
}

/// A line to tell how a session ended by, out of the last thing the agent said:
/// its first sentence. A heading or a bullet or a fence is not words.
pub fn recap_of(said: &str) -> Option<String> {
    let words = |line: &str| line.trim().trim_start_matches(['#', '*', '-', '>', '`', ' ']).trim().to_string();
    let has_words = |line: &String| line.chars().any(char::is_alphanumeric);
    // A heading says what the words under it are about, not what was done: the first words that are not one, if there are any.
    let line = said
        .lines()
        .filter(|line| !line.trim_start().starts_with('#'))
        .map(words)
        .find(has_words)
        .or_else(|| said.lines().map(words).find(has_words))?;
    let line = line.split_whitespace().collect::<Vec<_>>().join(" ");
    // To the end of the first sentence, when it is not too short to be one.
    let mut end = line.len();
    for (at, ch) in line.char_indices() {
        if matches!(ch, '.' | '!' | '?') && at >= 12 && line[at + ch.len_utf8()..].starts_with(' ') {
            end = at + ch.len_utf8();
            break;
        }
    }
    let sentence = line[..end].trim_end_matches([':', ' ']);
    Some(shorten(sentence, RECAP))
}

// ---- what they do alike ----------------------------------------------------

/// Whether a folder that a session says it was in is the project's, or in it.
/// The agents say it as the program saw it: through a link or not, so what the
/// link leads to is the project's as well.
fn within(roots: &[PathBuf], cwd: &Path) -> bool {
    roots.iter().any(|root| cwd.starts_with(root))
        || cwd.canonicalize().is_ok_and(|real| roots.iter().any(|root| real.starts_with(root)))
}

/// The first lines of a file, as many as are in its first part: a line that is
/// cut off by the end of that part is not one.
fn head_lines(path: &Path) -> Option<Vec<String>> {
    let file = File::open(path).ok()?;
    let mut reader = BufReader::new(file.take(HEAD));
    let mut lines = Vec::new();
    loop {
        let mut line = Vec::new();
        let read = reader.read_until(b'\n', &mut line).ok()?;
        if read == 0 || line.last() != Some(&b'\n') {
            break;
        }
        lines.push(String::from_utf8_lossy(&line).into_owned());
    }
    Some(lines)
}

/// A small file, whole; a big one is none.
fn read_small(path: &Path) -> Option<String> {
    let mut text = String::new();
    File::open(path).ok()?.take(64 * 1024).read_to_string(&mut text).ok()?;
    Some(text)
}

/// A line to tell a session by, out of what the user asked first: its first
/// line of words. What the agents put in the place of words (what a command
/// said, what the program of an editor added, a reminder) is not a title.
pub fn title_of(text: &str) -> Option<String> {
    let line = text.lines().map(str::trim).find(|line| !line.is_empty())?;
    let machine_made = line.starts_with('<')
        || line.starts_with("Caveat:")
        || line.starts_with("[Request interrupted")
        || line.starts_with("# AGENTS.md")
        || line.starts_with("AGENTS.md instructions");
    if machine_made {
        return None;
    }
    let squeezed = line.split_whitespace().collect::<Vec<_>>().join(" ");
    Some(shorten(&squeezed, TITLE))
}

fn shorten(text: &str, most: usize) -> String {
    if text.chars().count() <= most {
        return text.to_string();
    }
    let mut cut: String = text.chars().take(most.saturating_sub(1)).collect();
    cut.truncate(cut.trim_end().len());
    cut.push('\u{2026}');
    cut
}

/// How long ago, in as few letters as there can be: it is said where there is little room.
pub fn ago(now: SystemTime, then: SystemTime) -> String {
    let secs = now.duration_since(then).map_or(0, |ago| ago.as_secs());
    let (minute, hour, day) = (60, 3600, 86_400);
    match secs {
        0..60 => "just now".to_string(),
        s if s < hour => format!("{}m ago", s / minute),
        s if s < day => format!("{}h ago", s / hour),
        s if s < 2 * day => "yesterday".to_string(),
        s if s < 14 * day => format!("{}d ago", s / day),
        s if s < 60 * day => format!("{}w ago", s / (7 * day)),
        s => format!("{}mo ago", s / (30 * day)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn a_session_is_named_under_the_agent_and_the_id_it_wrote() {
        assert_eq!(name_key(Product::Claude, "5f2c-1"), "claude:5f2c-1");
        assert_eq!(name_key(Product::Codex, "5f2c-1"), "codex:5f2c-1");
        assert_eq!(name_key(Product::Omp, "x_9"), "omp:x_9");
        // The same id of two agents is two sessions.
        assert_ne!(name_key(Product::Claude, "a"), name_key(Product::Codex, "a"));
    }

    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("cursio-sessions-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn write(path: &Path, lines: &[&str], age: u64, now: SystemTime) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        let mut file = File::create(path).unwrap();
        for line in lines {
            writeln!(file, "{line}").unwrap();
        }
        file.set_modified(now - Duration::from_secs(age)).unwrap();
    }

    #[test]
    fn a_title_is_what_was_asked_in_a_line_and_not_what_a_program_added() {
        assert_eq!(title_of("  fix the   failing test\nand the other one"), Some("fix the failing test".to_string()));
        assert_eq!(title_of("\n\n  second line is the first\n"), Some("second line is the first".to_string()));
        for made in [
            "<command-name>/clear</command-name>",
            "<ide_opened_file>The user opened a.rs</ide_opened_file>",
            "Caveat: The messages below were generated by the user while running local commands.",
            "[Request interrupted by user]",
            "# AGENTS.md instructions for /w",
            "",
            "   \n  ",
        ] {
            assert_eq!(title_of(made), None, "{made}");
        }
        let long = "word ".repeat(60);
        let title = title_of(&long).unwrap();
        assert_eq!(title.chars().count(), TITLE);
        assert!(title.ends_with('\u{2026}') && !title.contains("  "), "{title}");
        // Letters that are more than one byte are not cut through.
        let wide = "\u{44f}".repeat(200);
        assert_eq!(title_of(&wide).unwrap().chars().count(), TITLE);
    }

    #[test]
    fn what_is_typed_to_go_back_is_the_agents_and_an_id_that_is_not_one_is_not_typed() {
        assert_eq!(Product::Claude.resume("0f5c-12ab"), Some("claude --resume 0f5c-12ab".to_string()));
        assert_eq!(Product::Codex.resume("01a116de-20ee-7c10"), Some("codex resume 01a116de-20ee-7c10".to_string()));
        assert_eq!(Product::Omp.resume("01a0fb89-997a-7000"), Some("omp --resume 01a0fb89-997a-7000".to_string()));
        for bad in ["", "a b", "a;rm -rf ~", "$(x)", "a\nb", "`x`", "a'b", "a\"b"] {
            assert_eq!(Product::Claude.resume(bad), None, "{bad:?}");
            assert_eq!(Product::Codex.resume(bad), None, "{bad:?}");
            assert_eq!(Product::Omp.resume(bad), None, "{bad:?}");
        }
    }

    #[test]
    fn claude_names_the_folder_of_a_project_by_its_path() {
        assert_eq!(claude_folder(Path::new("/Users/me/Projects/app")), "-Users-me-Projects-app");
        assert_eq!(claude_folder(Path::new("/Users/me/.bb/dev_1/a b")), "-Users-me--bb-dev-1-a-b");
    }

    #[test]
    fn the_homes_are_where_the_environment_says_and_else_in_the_home_folder() {
        let home = Path::new("/Users/me");
        assert_eq!(
            Homes::of(home, None, None, None),
            Homes { claude: "/Users/me/.claude".into(), codex: "/Users/me/.codex".into(), omp: "/Users/me/.omp/agent".into() }
        );
        assert_eq!(
            Homes::of(home, Some("/x/claude".into()), Some("/y/codex".into()), Some("/z/omp".into())),
            Homes { claude: "/x/claude".into(), codex: "/y/codex".into(), omp: "/z/omp".into() }
        );
        // A folder that is not a whole path is not one the agents would use either.
        assert_eq!(Homes::of(home, Some("rel".into()), None, Some("rel".into())).claude, Path::new("/Users/me/.claude"));
    }

    #[test]
    fn the_sessions_of_claude_that_are_over_are_listed_newest_first_with_what_was_asked() {
        let dir = folder("claude");
        let now = SystemTime::now();
        let root = Path::new("/w/app");
        let homes = Homes { claude: dir.join("claude"), codex: dir.join("codex"), omp: dir.join("omp") };
        let mine = homes.claude.join("projects").join(claude_folder(root));
        let user = |text: &str, extra: &str| {
            format!(r#"{{"type":"user","cwd":"/w/app","sessionId":"x"{extra},"message":{{"role":"user","content":{text}}}}}"#)
        };
        // Written first, asked first.
        write(
            &mine.join("aaaa-1111.jsonl"),
            &[
                r#"{"type":"queue-operation","operation":"enqueue","sessionId":"aaaa-1111"}"#,
                &user(r#""fix the failing test""#, ""),
                &user(r#""and then the other""#, ""),
            ],
            3 * 86_400,
            now,
        );
        // Begins with a command, and what was asked is in a list of parts, after one that is no words.
        write(
            &mine.join("bbbb-2222.jsonl"),
            &[
                &user(r#""<command-name>/clear</command-name>""#, ""),
                &user(r#"[{"type":"tool_result","content":"x"}]"#, ""),
                &user(r#"[{"type":"text","text":"<ide_opened_file>a</ide_opened_file>"},{"type":"text","text":"size of the rail"}]"#, ""),
            ],
            3600,
            now,
        );
        // Only what a helper was asked, and a note that is meant for the agent: nothing the user asked.
        write(&mine.join("cccc-3333.jsonl"), &[&user(r#""helper work""#, r#","isSidechain":true"#)], 100, now);
        write(&mine.join("dddd-4444.jsonl"), &[&user(r#""a reminder""#, r#","isMeta":true"#)], 100, now);
        // Not even lines.
        write(&mine.join("eeee-5555.jsonl"), &["not json", "{"], 100, now);
        // A folder inside the project is the project's; one that only begins with its name is not.
        let inside = homes.claude.join("projects").join(claude_folder(&root.join("sub")));
        write(
            &inside.join("ffff-6666.jsonl"),
            &[r#"{"type":"user","cwd":"/w/app/sub","message":{"content":"in a folder of it"}}"#],
            7200,
            now,
        );
        let other = homes.claude.join("projects").join(format!("{}-two", claude_folder(root)));
        write(&other.join("gggg-7777.jsonl"), &[r#"{"type":"user","cwd":"/w/app-two","message":{"content":"another"}}"#], 10, now);
        // One that is going on: the program that has it is there.
        write(&mine.join("hhhh-8888.jsonl"), &[&user(r#""being worked in""#, "")], 10, now);
        let registry = homes.claude.join("sessions");
        write(
            &registry.join(format!("{}.json", std::process::id())),
            &[&format!(r#"{{"pid":{},"sessionId":"hhhh-8888","cwd":"/w/app"}}"#, std::process::id())],
            10,
            now,
        );
        // One that was, and its program is gone: it is over.
        write(&mine.join("iiii-9999.jsonl"), &[&user(r#""was worked in""#, "")], 5000, now);
        write(&registry.join("999999.json"), &[r#"{"pid":999999,"sessionId":"iiii-9999","cwd":"/w/app"}"#], 5000, now);

        let found = earlier(root, &homes, 20, now);
        let told: Vec<(&str, &str, &str)> =
            found.iter().map(|past| (past.id.as_str(), past.title.as_str(), past.cwd.to_str().unwrap())).collect();
        assert_eq!(
            told,
            [
                ("bbbb-2222", "size of the rail", "/w/app"),
                ("iiii-9999", "was worked in", "/w/app"),
                ("ffff-6666", "in a folder of it", "/w/app/sub"),
                ("aaaa-1111", "fix the failing test", "/w/app"),
            ]
        );
        assert!(found.iter().all(|past| past.product == Product::Claude));
        // As many as were asked for.
        assert_eq!(earlier(root, &homes, 2, now).len(), 2);
        // Nowhere to look, nothing to list.
        assert!(earlier(Path::new("/w/none"), &homes, 20, now).is_empty());
        assert!(earlier(root, &Homes { claude: dir.join("x"), codex: dir.join("y"), omp: dir.join("z") }, 20, now).is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_project_that_is_reached_through_a_link_has_the_sessions_that_were_told_by_its_real_path() {
        let dir = folder("link");
        let now = SystemTime::now();
        let real = dir.join("real").join("app");
        std::fs::create_dir_all(&real).unwrap();
        std::os::unix::fs::symlink(dir.join("real"), dir.join("link")).unwrap();
        let homes = Homes { claude: dir.join("claude"), codex: dir.join("codex"), omp: dir.join("omp") };
        // What the agents were told by the system is the path that has no link in it.
        let real = real.canonicalize().unwrap();
        let line = format!(r#"{{"type":"user","cwd":"{}","message":{{"content":"through a link"}}}}"#, real.display());
        write(&homes.claude.join("projects").join(claude_folder(&real)).join("aaaa-1111.jsonl"), &[&line], 100, now);
        let asked = dir.join("link").join("app");
        let found = earlier(&asked, &homes, 10, now);
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!((found[0].title.as_str(), found[0].cwd.as_path()), ("through a link", real.as_path()));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_sessions_of_codex_are_the_ones_of_the_project_that_are_not_being_written_to() {
        let dir = folder("codex");
        let now = SystemTime::now();
        let root = Path::new("/w/app");
        let homes = Homes { claude: dir.join("claude"), codex: dir.join("codex"), omp: dir.join("omp") };
        let days = homes.codex.join("sessions");
        let meta = |id: &str, cwd: &str| {
            format!(r#"{{"type":"session_meta","payload":{{"id":"{id}","cwd":"{cwd}","base_instructions":"{}"}}}}"#, "x".repeat(40_000))
        };
        let said = |text: &str| format!(r#"{{"type":"event_msg","payload":{{"type":"user_message","message":"{text}"}}}}"#);
        write(
            &days.join("2026/09/20/rollout-2026-09-20T10-00-00-aaaa.jsonl"),
            &[&meta("aaaa", "/w/app"), r#"{"type":"turn_context","payload":{}}"#, &said("add the settings page")],
            5 * 86_400,
            now,
        );
        // What it was asked is only in the conversation, after the text of the instructions it was given.
        write(
            &days.join("2026/09/24/rollout-2026-09-24T10-00-00-bbbb.jsonl"),
            &[
                &meta("bbbb", "/w/app/crate"),
                r##"{"type":"response_item","payload":{"type":"message","role":"user","content":[{"type":"input_text","text":"# AGENTS.md instructions for /w/app"}]}}"##,
                r#"{"type":"response_item","payload":{"type":"message","role":"user","content":[{"type":"input_text","text":"<environment_context>x</environment_context>"}]}}"#,
                r#"{"type":"response_item","payload":{"type":"message","role":"assistant","content":[{"type":"output_text","text":"hello"}]}}"#,
                r#"{"type":"response_item","payload":{"type":"message","role":"user","content":[{"type":"input_text","text":"why is the build slow"}]}}"#,
            ],
            3600,
            now,
        );
        // Another project's, one that asked nothing yet, and one that is being written to.
        write(&days.join("2026/09/24/rollout-2026-09-24T11-00-00-cccc.jsonl"), &[&meta("cccc", "/w/other"), &said("elsewhere")], 3000, now);
        write(&days.join("2026/09/24/rollout-2026-09-24T12-00-00-dddd.jsonl"), &[&meta("dddd", "/w/app")], 2000, now);
        write(&days.join("2026/09/25/rollout-2026-09-25T09-00-00-eeee.jsonl"), &[&meta("eeee", "/w/app"), &said("going on")], 5, now);
        // A file that is not a session, and one that begins with something else.
        write(&days.join("2026/09/25/notes.jsonl"), &[&meta("ffff", "/w/app"), &said("not a rollout")], 100, now);
        write(&days.join("2026/09/25/rollout-2026-09-25T10-00-00-gggg.jsonl"), &[r#"{"type":"other"}"#, &said("no meta")], 100, now);

        let found = earlier(root, &homes, 20, now);
        let told: Vec<(&str, &str)> = found.iter().map(|past| (past.id.as_str(), past.title.as_str())).collect();
        assert_eq!(told, [("bbbb", "why is the build slow"), ("aaaa", "add the settings page")]);
        assert_eq!(found[0].cwd, Path::new("/w/app/crate"));
        assert!(found.iter().all(|past| past.product == Product::Codex));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn omp_names_the_folder_of_a_place_by_its_path() {
        assert_eq!(omp_folder(Path::new("/private/tmp")), "--private-tmp--");
        assert_eq!(omp_folder(Path::new("/private/tmp/cursio-ompgui.1Di3bT/work")), "--private-tmp-cursio-ompgui.1Di3bT-work--");
        assert_eq!(omp_folder(Path::new("/Users/me/.bb/dev_1")), "--Users-me-.bb-dev_1--");
    }

    #[test]
    fn the_sessions_of_omp_are_the_ones_of_the_project_that_are_not_being_written_to() {
        let dir = folder("omp");
        let now = SystemTime::now();
        let root = Path::new("/w/app");
        let homes = Homes { claude: dir.join("claude"), codex: dir.join("codex"), omp: dir.join("omp") };
        let mine = homes.omp.join("sessions").join(omp_folder(root));
        let head = |title: &str| format!(r#"{{"type":"title","v":1,"title":"{title}","source":"auto","updatedAt":"2026-09-20T10:00:00Z","pad":"          "}}"#);
        let session = |id: &str, cwd: &str| format!(r#"{{"type":"session","version":3,"id":"{id}","timestamp":"2026-09-20T10:00:00Z","cwd":"{cwd}"}}"#);
        let asked = |text: &str| {
            format!(r#"{{"type":"message","id":"m1","parentId":null,"message":{{"role":"user","content":[{{"type":"text","text":"{text}"}}]}}}}"#)
        };
        // The title omp wrote for it.
        write(
            &mine.join("2026-09-20T10-00-00-000Z_aaaa-1111.jsonl"),
            &[&head("Speed up the parser"), &session("aaaa-1111", "/w/app"), &asked("a long first question")],
            4 * 86_400,
            now,
        );
        // No title yet (it is written after the first answer): what was asked first.
        write(
            &mine.join("2026-09-24T10-00-00-000Z_bbbb-2222.jsonl"),
            &[&head(""), &session("bbbb-2222", "/w/app"), r#"{"type":"model_change","id":"m0"}"#, &asked("why is the build slow")],
            3600,
            now,
        );
        // A session of a folder in the project is the project's.
        write(
            &homes.omp.join("sessions").join(omp_folder(&root.join("crate"))).join("2026-09-25T10-00-00-000Z_cccc-3333.jsonl"),
            &[&head("In a folder of it"), &session("cccc-3333", "/w/app/crate")],
            7200,
            now,
        );
        // One that is being written to, one of a place that only begins with the name, one that asked nothing and
        // has no title, and one with an id that is not one.
        write(&mine.join("2026-09-26T10-00-00-000Z_dddd-4444.jsonl"), &[&head("Going on"), &session("dddd-4444", "/w/app")], 5, now);
        write(
            &homes.omp.join("sessions").join(omp_folder(Path::new("/w/app-two"))).join("2026-09-26T10-00-00-000Z_eeee-5555.jsonl"),
            &[&head("Another project"), &session("eeee-5555", "/w/app-two")],
            100,
            now,
        );
        write(&mine.join("2026-09-27T10-00-00-000Z_ffff-6666.jsonl"), &[&head(""), &session("ffff-6666", "/w/app")], 100, now);
        write(&mine.join("2026-09-27T11-00-00-000Z_gggg-7777.jsonl"), &[&head("Odd"), &session("gg gg;rm", "/w/app")], 100, now);
        // The folder omp keeps next to a session for what the session made is not a session.
        std::fs::create_dir_all(mine.join("2026-09-20T10-00-00-000Z_aaaa-1111")).unwrap();
        // Not even lines.
        write(&mine.join("2026-09-27T12-00-00-000Z_hhhh-8888.jsonl"), &["not json", "{"], 100, now);

        let found = earlier(root, &homes, 20, now);
        let told: Vec<(&str, &str, &str)> =
            found.iter().map(|past| (past.id.as_str(), past.title.as_str(), past.cwd.to_str().unwrap())).collect();
        // The one with an id that is not one is listed (it is not typed: `resume` says so), the others are not.
        assert_eq!(
            told,
            [
                ("gg gg;rm", "Odd", "/w/app"),
                ("bbbb-2222", "why is the build slow", "/w/app"),
                ("cccc-3333", "In a folder of it", "/w/app/crate"),
                ("aaaa-1111", "Speed up the parser", "/w/app"),
            ]
        );
        assert!(found.iter().all(|past| past.product == Product::Omp));
        assert_eq!(Product::Omp.resume("gg gg;rm"), None);
        // Nowhere to look, nothing to list.
        assert!(earlier(Path::new("/w/none"), &homes, 20, now).is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn omp_says_where_it_was_as_it_saw_it_and_names_the_folder_by_the_real_path() {
        let dir = folder("omplink");
        let now = SystemTime::now();
        let real = dir.join("real").join("app");
        std::fs::create_dir_all(&real).unwrap();
        std::os::unix::fs::symlink(dir.join("real"), dir.join("link")).unwrap();
        let real = real.canonicalize().unwrap();
        let homes = Homes { claude: dir.join("claude"), codex: dir.join("codex"), omp: dir.join("omp") };
        // The folder is named by the real path, and the session says the one with the link in it.
        let through = dir.join("link").join("app");
        let session = format!(r#"{{"type":"session","version":3,"id":"aaaa","timestamp":"x","cwd":"{}"}}"#, through.display());
        write(
            &homes.omp.join("sessions").join(omp_folder(&real)).join("2026-09-20T10-00-00-000Z_aaaa.jsonl"),
            &[r#"{"type":"title","v":1,"title":"through a link","source":"auto","updatedAt":"x","pad":""}"#, &session],
            100,
            now,
        );
        let found = earlier(&real, &homes, 10, now);
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!((found[0].title.as_str(), found[0].product), ("through a link", Product::Omp));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn all_the_agents_are_listed_together_by_when_they_were_last_at_work() {
        let dir = folder("both");
        let now = SystemTime::now();
        let root = Path::new("/w/app");
        let homes = Homes { claude: dir.join("claude"), codex: dir.join("codex"), omp: dir.join("omp") };
        write(
            &homes.claude.join("projects").join(claude_folder(root)).join("c1.jsonl"),
            &[r#"{"type":"user","cwd":"/w/app","message":{"content":"from claude"}}"#],
            9000,
            now,
        );
        write(
            &homes.codex.join("sessions/2026/09/25/rollout-2026-09-25T09-00-00-x1.jsonl"),
            &[
                r#"{"type":"session_meta","payload":{"id":"x1","cwd":"/w/app"}}"#,
                r#"{"type":"event_msg","payload":{"type":"user_message","message":"from codex"}}"#,
            ],
            100_000,
            now,
        );
        write(
            &homes.codex.join("sessions/2026/09/26/rollout-2026-09-26T09-00-00-x2.jsonl"),
            &[
                r#"{"type":"session_meta","payload":{"id":"x2","cwd":"/w/app"}}"#,
                r#"{"type":"event_msg","payload":{"type":"user_message","message":"newer, from codex"}}"#,
            ],
            100,
            now,
        );
        write(
            &homes.omp.join("sessions").join(omp_folder(root)).join("2026-09-26T10-00-00-000Z_o1.jsonl"),
            &[
                r#"{"type":"title","v":1,"title":"from omp","source":"auto","updatedAt":"x","pad":""}"#,
                r#"{"type":"session","version":3,"id":"o1","timestamp":"x","cwd":"/w/app"}"#,
            ],
            5000,
            now,
        );
        let found = earlier(root, &homes, 20, now);
        let order: Vec<(Product, &str)> = found.iter().map(|past| (past.product, past.id.as_str())).collect();
        assert_eq!(order, [(Product::Codex, "x2"), (Product::Omp, "o1"), (Product::Claude, "c1"), (Product::Codex, "x1")]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_file_that_is_cut_off_or_huge_is_read_as_far_as_it_goes() {
        let dir = folder("cut");
        let now = SystemTime::now();
        let path = dir.join("big.jsonl");
        let mut file = File::create(&path).unwrap();
        // A line that is longer than what is read of a file, then a good one that is after it.
        writeln!(file, "{}", "x".repeat(HEAD as usize + 10)).unwrap();
        writeln!(file, r#"{{"type":"user","cwd":"/w/app","message":{{"content":"never read"}}}}"#).unwrap();
        file.set_modified(now).unwrap();
        assert_eq!(head_lines(&path).unwrap().len(), 0);
        // A last line that has no end is one that is being written.
        let path = dir.join("open.jsonl");
        std::fs::write(&path, "{\"a\":1}\n{\"b\":").unwrap();
        assert_eq!(head_lines(&path).unwrap(), ["{\"a\":1}\n"]);
        assert!(head_lines(&dir.join("none.jsonl")).is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_session_is_told_by_how_long_ago_and_heard_by_the_clock_of_the_one_who_hears() {
        let now = SystemTime::now();
        let past = Past {
            product: Product::Claude,
            id: "a1-b2".into(),
            title: "fix the build".into(),
            cwd: PathBuf::from("/work/app"),
            at: now - Duration::from_secs(90),
            file: None,
        };
        let told = past.told(now);
        assert_eq!(told.secs_ago, 90);
        let line = serde_json::to_string(&told).unwrap();
        assert_eq!(line, r#"{"product":"claude","id":"a1-b2","title":"fix the build","cwd":"/work/app","secs_ago":90}"#);
        // Heard by a computer whose clock is far from the other's, it is still 90 seconds ago.
        let there = now + Duration::from_secs(3600);
        let heard = serde_json::from_str::<Told>(&line).unwrap().past(there);
        assert_eq!(heard.at, there - Duration::from_secs(90));
        assert_eq!((heard.product, heard.id.as_str(), heard.cwd.as_path()), (Product::Claude, "a1-b2", Path::new("/work/app")));
        // One that was written to after what the clock says is now is not before the epoch.
        let ahead = Past { at: now + Duration::from_secs(10), ..past };
        assert_eq!(ahead.told(now).secs_ago, 0);
    }

    #[test]
    fn tokens_are_counted_in_a_few_letters() {
        for (count, said) in [
            (0, "0"),
            (812, "812"),
            (999, "999"),
            (1000, "1.0k"),
            (9_940, "9.9k"),
            (12_345, "12k"),
            (999_999, "999k"),
            (1_000_000, "1.0M"),
            (1_340_000, "1.3M"),
            (48_000_000, "48M"),
        ] {
            assert_eq!(tokens_said(count), said, "{count}");
        }
    }

    #[test]
    fn a_recap_is_the_first_sentence_of_the_last_thing_said_and_not_the_markup_round_it() {
        assert_eq!(
            recap_of("I fixed the failing test in the parser. It now passes, and so does the rest."),
            Some("I fixed the failing test in the parser.".to_string())
        );
        // A short start is not a sentence; "e.g." and numbers are not ends of one.
        assert_eq!(recap_of("All set. The tests pass now."), Some("All set. The tests pass now.".to_string()));
        assert_eq!(recap_of("Version 1.2 is out for review"), Some("Version 1.2 is out for review".to_string()));
        // Headings, bullets, fences and blank lines are skipped for the first words.
        assert_eq!(
            recap_of("\n\n## Summary\n- Renamed the module and updated its callers.\n- More"),
            Some("Renamed the module and updated its callers.".to_string())
        );
        // Only a heading: that is what there is.
        assert_eq!(recap_of("## Summary"), Some("Summary".to_string()));
        assert_eq!(recap_of("```\n```\n* Renamed the module and updated its callers. More."), Some("Renamed the module and updated its callers.".to_string()));
        assert_eq!(recap_of(""), None);
        assert_eq!(recap_of("  \n ``` \n--"), None);
        let long = "word ".repeat(80);
        let recap = recap_of(&long).unwrap();
        assert_eq!(recap.chars().count(), RECAP);
        assert!(recap.ends_with('\u{2026}'));
        // A line that asks, and a colon that leads to a list.
        assert_eq!(recap_of("Which of the two do you want to keep? The old one stays."), Some("Which of the two do you want to keep?".to_string()));
        assert_eq!(recap_of("Here is what changed in the build:\n- a\n- b"), Some("Here is what changed in the build".to_string()));
    }

    #[test]
    fn what_a_claude_session_used_is_counted_once_for_each_message_and_it_ended_with_the_last_words() {
        let dir = folder("digest-claude");
        let now = SystemTime::now();
        let assistant = |id: &str, request: &str, tokens: [u64; 4], content: &str, extra: &str| {
            format!(
                r#"{{"type":"assistant","requestId":"{request}"{extra},"message":{{"id":"{id}","role":"assistant","content":{content},"usage":{{"input_tokens":{},"output_tokens":{},"cache_creation_input_tokens":{},"cache_read_input_tokens":{}}}}}}}"#,
                tokens[0], tokens[1], tokens[2], tokens[3]
            )
        };
        let path = dir.join("one.jsonl");
        write(
            &path,
            &[
                r#"{"type":"user","cwd":"/w/app","message":{"role":"user","content":"the word \"usage\" is not a message"}}"#,
                // The first message is written twice: as it began, and as it ended.
                &assistant("m1", "r1", [10, 1, 100, 1000], r#"[{"type":"text","text":"Looking at it."}]"#, ""),
                &assistant("m1", "r1", [10, 120, 100, 1000], r#"[{"type":"tool_use","name":"Read"}]"#, ""),
                &assistant("m2", "r2", [5, 30, 0, 2000], r#"[{"type":"thinking","thinking":"hm"},{"type":"text","text":"I fixed the failing test in the parser. More on that below."}]"#, ""),
                // A helper's message counts for what it used, and is not how it ended.
                &assistant("m3", "r3", [7, 70, 0, 500], r#"[{"type":"text","text":"Helper says something else entirely."}]"#, r#","isSidechain":true"#),
                r#"{"type":"system","note":"no usage here"}"#,
            ],
            3600,
            now,
        );
        let past = Past {
            product: Product::Claude,
            id: "one".into(),
            title: "t".into(),
            cwd: PathBuf::from("/w/app"),
            at: now,
            file: Some(path.clone()),
        };
        let digest = digest(&past).unwrap();
        // fresh: (10 + 100) + (5 + 0) + (7 + 0); out: 120 + 30 + 70; cached: 1000 + 2000 + 500.
        assert_eq!(digest.usage, Some(Usage { fresh: 122, out: 220, cached: 3500 }));
        assert_eq!(digest.usage.unwrap().total(), 342);
        assert_eq!(digest.recap.as_deref(), Some("I fixed the failing test in the parser."));
        // The same file is not read again, and one that grew is.
        let again = std::fs::read_to_string(&path).unwrap();
        std::fs::write(&path, format!("{again}{}\n", assistant("m4", "r4", [1, 2, 0, 0], r#"[{"type":"text","text":"Done for now."}]"#, ""))).unwrap();
        let grown = self::digest(&past).unwrap();
        assert_eq!(grown.usage, Some(Usage { fresh: 123, out: 222, cached: 3500 }));
        assert_eq!(grown.recap.as_deref(), Some("Done for now."));
        // A session that is not on this computer, or is gone, has none.
        assert_eq!(self::digest(&Past { file: None, ..past.clone() }), None);
        assert_eq!(self::digest(&Past { file: Some(dir.join("none.jsonl")), ..past }), None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn what_a_codex_session_used_is_the_last_total_it_gave_and_it_ended_with_its_last_message() {
        let dir = folder("digest-codex");
        let now = SystemTime::now();
        let total = |input: u64, cached: u64, out: u64| {
            format!(
                r#"{{"type":"event_msg","payload":{{"type":"token_count","info":{{"total_token_usage":{{"input_tokens":{input},"cached_input_tokens":{cached},"cache_write_input_tokens":0,"output_tokens":{out},"reasoning_output_tokens":9,"total_tokens":{}}},"last_token_usage":{{"input_tokens":1}}}}}}}}"#,
                input + out
            )
        };
        let said = |words: &str| format!(r#"{{"type":"event_msg","payload":{{"type":"agent_message","message":"{words}"}}}}"#);
        let path = dir.join("rollout-1.jsonl");
        write(
            &path,
            &[
                r#"{"type":"session_meta","payload":{"id":"c1","cwd":"/w/app"}}"#,
                &said("Looking into it."),
                &total(1000, 400, 50),
                &said("Renamed the helper and updated the two callers. Tests pass."),
                r#"{"type":"event_msg","payload":{"type":"token_count","info":null}}"#,
                &total(5000, 3000, 300),
            ],
            3600,
            now,
        );
        let past = Past { product: Product::Codex, id: "c1".into(), title: "t".into(), cwd: "/w/app".into(), at: now, file: Some(path) };
        let digest = digest(&past).unwrap();
        assert_eq!(digest.usage, Some(Usage { fresh: 2000, out: 300, cached: 3000 }));
        assert_eq!(digest.recap.as_deref(), Some("Renamed the helper and updated the two callers."));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn what_an_omp_session_used_is_what_its_messages_added_up_to() {
        let dir = folder("digest-omp");
        let now = SystemTime::now();
        let path = dir.join("1_o1.jsonl");
        write(
            &path,
            &[
                r#"{"type":"session","id":"o1","cwd":"/w/app"}"#,
                r#"{"type":"message","message":{"role":"user","content":[{"type":"text","text":"do it"}]}}"#,
                r#"{"type":"message","message":{"role":"assistant","content":[{"type":"text","text":"Started."}],"usage":{"input":100,"output":10,"cacheRead":500,"cacheWrite":20,"totalTokens":630}}}"#,
                r#"{"type":"message","message":{"role":"assistant","content":[{"type":"text","text":"Finished the rename in all the files."}],"usage":{"input":200,"output":40,"cacheRead":700,"cacheWrite":0,"totalTokens":940}}}"#,
            ],
            3600,
            now,
        );
        let past = Past { product: Product::Omp, id: "o1".into(), title: "t".into(), cwd: "/w/app".into(), at: now, file: Some(path) };
        let digest = digest(&past).unwrap();
        assert_eq!(digest.usage, Some(Usage { fresh: 320, out: 50, cached: 1200 }));
        assert_eq!(digest.recap.as_deref(), Some("Finished the rename in all the files."));
        // A session that said nothing that counts has no usage, and a recap only if it was said.
        let empty = dir.join("2_o2.jsonl");
        write(&empty, &[r#"{"type":"session","id":"o2","cwd":"/w/app"}"#], 3600, now);
        let nothing = self::digest(&Past { file: Some(empty), ..past }).unwrap();
        assert_eq!(nothing, Digest::default());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn what_sessions_used_is_told_to_another_computer_by_how_long_ago_and_heard_by_its_clock() {
        let dir = folder("used-told");
        let now = SystemTime::now();
        let (app, site) = (PathBuf::from("/w/app"), PathBuf::from("/w/site"));
        let homes = Homes { claude: dir.join("claude"), codex: dir.join("codex"), omp: dir.join("omp") };
        let session = |root: &Path, id: &str, age: u64, said: &str, out: u64| {
            let cwd = root.to_str().unwrap();
            let asked = format!(r#"{{"type":"user","cwd":"{cwd}","message":{{"role":"user","content":"do it"}}}}"#);
            let answered = format!(
                r#"{{"type":"assistant","cwd":"{cwd}","requestId":"r-{id}","message":{{"id":"m-{id}","role":"assistant","content":[{{"type":"text","text":"{said}"}}],"usage":{{"input_tokens":300,"output_tokens":{out},"cache_creation_input_tokens":0,"cache_read_input_tokens":5000}}}}}}"#
            );
            let file = homes.claude.join("projects").join(claude_folder(root)).join(format!("{id}.jsonl"));
            write(&file, &[&asked, &answered], age, now);
        };
        session(&app, "aaaa-1", 3600, "Refactored the parser. Added three tests.", 2100);
        session(&app, "bbbb-2", 3 * 86_400, "Renamed the thing everywhere.", 400);
        session(&site, "cccc-3", 7200, "Fixed the build.", 50);
        // A file that has nothing of the kind in it says nothing, and is left out.
        write(
            &homes.claude.join("projects").join(claude_folder(&app)).join("dddd-4.jsonl"),
            &[r#"{"type":"user","cwd":"/w/app","message":{"role":"user","content":"hello"}}"#],
            60,
            now,
        );

        let told = used_in(&homes, &[app.clone(), site.clone()], 10, None, now);
        let by_id = |id: &str| told.iter().find(|row| row.id == id).unwrap_or_else(|| panic!("{id} in {told:?}"));
        assert_eq!(told.len(), 3, "{told:?}");
        let first = by_id("aaaa-1");
        assert_eq!((first.root.as_str(), first.product), ("/w/app", Product::Claude));
        assert_eq!(first.usage, Some(Usage { fresh: 300, out: 2100, cached: 5000 }));
        assert_eq!(first.recap.as_deref(), Some("Refactored the parser."));
        assert!((3599..=3601).contains(&first.secs_ago), "{}", first.secs_ago);
        assert_eq!(by_id("cccc-3").root, "/w/site");
        // Only what was at work within a time.
        let lately = used_in(&homes, &[app.clone(), site.clone()], 10, Some(Duration::from_secs(2 * 86_400)), now);
        let ids: Vec<&str> = lately.iter().map(|row| row.id.as_str()).collect();
        assert_eq!(ids.len(), 2);
        assert!(ids.contains(&"aaaa-1") && ids.contains(&"cccc-3"), "{ids:?}");
        // The newest so many of a project are looked at: the newest of it has nothing in it, and is left out.
        assert!(used_in(&homes, std::slice::from_ref(&app), 1, None, now).is_empty());
        let newest_two: Vec<String> = used_in(&homes, std::slice::from_ref(&app), 2, None, now).into_iter().map(|row| row.id).collect();
        assert_eq!(newest_two, ["aaaa-1"]);

        // It goes over the wire as it is, and a row that says no more than that it is there is still one.
        let line = serde_json::to_string(first).unwrap();
        assert_eq!(serde_json::from_str::<UsedTold>(&line).unwrap(), *first);
        let bare: UsedTold = serde_json::from_str(r#"{"root":"/w/app","product":"codex","id":"x","secs_ago":5}"#).unwrap();
        assert_eq!((bare.usage, bare.recap.clone()), (None, None));
        assert!(bare.used(now).is_none());

        // Heard on another clock: how long ago it was is kept, and it is counted on the day that was.
        let heard = UNIX_EPOCH + Duration::from_secs(20_000 * 86_400 + 12 * 3600);
        let rows: Vec<Used> = told.iter().filter_map(|row| row.used(heard)).collect();
        assert_eq!(rows.len(), 3);
        let spend = spend(&rows, heard, 0, 7);
        assert_eq!(spend.sessions, 3);
        // The two that ended an hour or two ago are today's, and the one of three days ago is not.
        assert_eq!(spend.today().total(), 300 + 2100 + 300 + 50);
        assert_eq!(spend.days[3].total(), 300 + 400);
        assert_eq!(spend.projects[0].0, Path::new("/w/app"));
        // What was read of it is what the card holds of a session.
        assert_eq!(first.digest(), Digest { usage: first.usage, recap: first.recap.clone() });
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn what_was_used_is_counted_by_day_and_by_project() {
        let day = 86_400;
        // Noon UTC on a day, on a clock that is two hours ahead.
        let now = UNIX_EPOCH + Duration::from_secs(20_000 * day + 12 * 3600);
        let ago = |secs: u64| now - Duration::from_secs(secs);
        let used = |product, root: &str, at, fresh, out| Used {
            product,
            root: root.into(),
            at,
            usage: Usage { fresh, out, cached: 5 },
        };
        let rows = [
            used(Product::Claude, "/w/app", ago(60), 1000, 100),
            used(Product::Codex, "/w/app", ago(3600), 200, 50),
            used(Product::Claude, "/w/site", ago(day + 3600), 400, 40),
            used(Product::Omp, "/w/app", ago(3 * day), 10, 1),
            // Too old to count.
            used(Product::Claude, "/w/old", ago(30 * day), 9_999, 9_999),
            // Nothing in it: it is a session, and is no project's use.
            used(Product::Claude, "/w/none", ago(60), 0, 0),
        ];
        let spend = spend(&rows, now, 2 * 3600, 7);
        assert_eq!(spend.days.len(), 7);
        assert_eq!(spend.sessions, 5);
        assert_eq!(spend.today().claude.total(), 1100);
        assert_eq!(spend.today().codex.total(), 250);
        assert_eq!(spend.today().total(), 1350);
        assert_eq!(spend.days[1].total(), 440);
        assert_eq!(spend.days[2].total(), 0);
        assert_eq!(spend.days[3].total(), 11);
        assert_eq!(spend.all().total(), 1350 + 440 + 11);
        // The cache is told apart, and added up too.
        assert_eq!(spend.today().claude.cached, 10);
        // The projects, the one that used most first; one that used nothing is not one.
        let names: Vec<&str> = spend.projects.iter().map(|(root, _)| root.to_str().unwrap()).collect();
        assert_eq!(names, ["/w/app", "/w/site"]);
        assert_eq!(spend.projects[0].1.total(), 1361);
        // A day is one on the clock of the computer: an hour before its midnight is still yesterday on a
        // clock that is behind, and is today on one that is ahead.
        let late = [used(Product::Claude, "/w/app", UNIX_EPOCH + Duration::from_secs(20_000 * day + 23 * 3600 + 1800), 7, 0)];
        let at_midnight_utc = UNIX_EPOCH + Duration::from_secs(20_001 * day + 600);
        assert_eq!(spend_of(&late, at_midnight_utc, 0).days[1].total(), 7);
        assert_eq!(spend_of(&late, at_midnight_utc, 2 * 3600).days[0].total(), 7);
        // A clock a little ahead of this one is today, not a day to come.
        let ahead = [used(Product::Claude, "/w/app", now + Duration::from_secs(600), 3, 0)];
        assert_eq!(spend_of(&ahead, now, 0).today().total(), 3);
        assert!(spend_of(&[], now, 0).projects.is_empty());
        // Day 20,000 was a Friday (4 October 2024), and the day before it a Thursday.
        assert_eq!(spend.weekday(0), 5);
        assert_eq!(spend.weekday(1), 4);
        assert_eq!(spend.weekday(6), 6);
        // The offset of this computer is a whole number of quarters of an hour, whatever it is.
        assert_eq!(utc_offset(SystemTime::now()) % 900, 0);
    }

    fn spend_of(rows: &[Used], now: SystemTime, offset: i64) -> Spend {
        spend(rows, now, offset, 7)
    }

    #[test]
    fn what_it_cost_is_said_only_with_every_price_it_needs() {
        use crate::config::Price;
        let claude = Price { fresh: 3.0, out: 15.0, cached: 0.3 };
        let codex = Price { fresh: 1.0, out: 10.0, cached: 0.1 };
        let mut kinds = Kinds::default();
        kinds.add(Product::Claude, Usage { fresh: 1_000_000, out: 100_000, cached: 2_000_000 });
        // 1M new at 3, 0.1M written at 15, 2M cached at 0.3.
        let cost = kinds.cost([Some(claude), None, None]).unwrap();
        assert!((cost - (3.0 + 1.5 + 0.6)).abs() < 1e-9, "{cost}");
        // Another agent was used, and has no price: no amount, rather than part of one.
        kinds.add(Product::Codex, Usage { fresh: 500_000, out: 0, cached: 0 });
        assert_eq!(kinds.cost([Some(claude), None, None]), None);
        let cost = kinds.cost([Some(claude), Some(codex), None]).unwrap();
        assert!((cost - (5.1 + 0.5)).abs() < 1e-9, "{cost}");
        // Nothing used, nothing to say; no price needed for an agent that was not used.
        assert_eq!(Kinds::default().cost([None, None, None]), None);
        assert_eq!(kinds.total(), 1_600_000);
    }

    #[test]
    fn how_long_ago_is_said_in_a_few_letters() {
        let now = SystemTime::now();
        let at = |secs: u64| ago(now, now - Duration::from_secs(secs));
        assert_eq!(at(5), "just now");
        assert_eq!(at(90), "1m ago");
        assert_eq!(at(59 * 60), "59m ago");
        assert_eq!(at(3 * 3600), "3h ago");
        assert_eq!(at(30 * 3600), "yesterday");
        assert_eq!(at(3 * 86_400), "3d ago");
        assert_eq!(at(15 * 86_400), "2w ago");
        assert_eq!(at(75 * 86_400), "2mo ago");
        // A time to come is now.
        assert_eq!(ago(now, now + Duration::from_secs(500)), "just now");
    }
}
