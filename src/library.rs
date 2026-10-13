//! One library of prompts, skills and MCP servers that every agent can use.
//!
//! Each agent keeps its own: Claude Code its skills and `~/.claude.json`, Codex its `config.toml`, Cursor its
//! `mcp.json`, and so on, so that a person who uses three of them looks after three copies. The library is the one
//! copy: a folder in Cursio's own state (`library/`), which this file reads and writes, and which `library_skills`
//! and `library_mcp` then offer to each agent on request, never behind the person's back.
//!
//! * `prompts/NAME.md`: a front-matter with `name`, `description` and `variables`, then the text, which may hold
//!   `{{variable}}` places that are filled in when it is used (`render`). Nothing is run: it is text.
//! * `skills/NAME/SKILL.md` (and any files beside it): an Agent Skill, a front-matter with `name` and `description`,
//!   then the instructions. A copy that Cursio made says so with a `.cursio-managed` file in it.
//! * `mcp.toml`: the list of MCP servers, `[[server]]`. It may hold tokens in its `env` and `headers`, so it is
//!   private to the person (mode 0600), and what is in those is never shown, logged or printed: only its names.
//!
//! No window code, so a computer with no screen has the library too. Every function that touches a disk takes the
//! folder it is to work in, so that a test works in a throwaway one and never in a real agent's.

use std::collections::BTreeMap;
use std::fmt;
use std::os::unix::fs::OpenOptionsExt as _;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// The most a prompt may be, front-matter and all.
pub const MAX_PROMPT: usize = 64 * 1024;
/// The most a skill's folder may hold, and in how many files.
pub const MAX_SKILL_BYTES: u64 = 5 * 1024 * 1024;
pub const MAX_SKILL_FILES: usize = 200;
/// How many servers the list may have.
pub const MAX_SERVERS: usize = 200;
/// How many prompts, and how many skills: a runaway import must not fill a disk.
pub const MAX_ITEMS: usize = 2000;
/// What a library copy of a skill has in it to say that Cursio made it.
pub const MARKER: &str = ".cursio-managed";
/// What is shown in the place of a secret.
pub const MASK: &str = "********";

// ---- the agents ---------------------------------------------------------------------------

/// The agents that the library can give things to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Agent {
    Claude,
    Codex,
    Cursor,
    Gemini,
    OpenCode,
    Omp,
    Pi,
}

impl Agent {
    pub const ALL: [Agent; 7] =
        [Agent::Claude, Agent::Codex, Agent::Cursor, Agent::Gemini, Agent::OpenCode, Agent::Omp, Agent::Pi];

    /// What is typed for it after `--agent`.
    pub fn word(self) -> &'static str {
        match self {
            Agent::Claude => "claude",
            Agent::Codex => "codex",
            Agent::Cursor => "cursor",
            Agent::Gemini => "gemini",
            Agent::OpenCode => "opencode",
            Agent::Omp => "omp",
            Agent::Pi => "pi",
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Agent::Claude => "Claude Code",
            Agent::Codex => "Codex",
            Agent::Cursor => "Cursor Agent",
            Agent::Gemini => "Gemini CLI",
            Agent::OpenCode => "OpenCode",
            Agent::Omp => "omp",
            Agent::Pi => "pi",
        }
    }

    pub fn parse(word: &str) -> Option<Agent> {
        let word = if word == "cursor-agent" { "cursor" } else { word };
        Agent::ALL.into_iter().find(|agent| agent.word() == word.to_ascii_lowercase())
    }

    /// Whether the agent has a folder of skills to be linked into: Claude Code, Codex and Cursor name it in their
    /// documents (`skills/NAME/SKILL.md` in their own folder), and pi and omp, which Cursio already knows the
    /// folders of, read the same layout. Gemini CLI keeps skills behind an experimental flag and OpenCode has
    /// renamed its folder between versions, so neither is offered: a link in a folder that is not read is noise.
    pub fn has_skills(self) -> bool {
        matches!(self, Agent::Claude | Agent::Codex | Agent::Cursor | Agent::Omp | Agent::Pi)
    }

    /// Why an agent is not offered skills, for the places that list what is supported.
    pub fn no_skills_because(self) -> Option<&'static str> {
        match self {
            Agent::Gemini => Some("its skills are behind an experimental flag and have no settled folder"),
            Agent::OpenCode => Some("it has renamed its skills folder between versions, and also reads Claude Code's"),
            _ => None,
        }
    }
}

/// Where each agent keeps its things. `under` is the usual layout in a home folder, and looks at nothing else: it is
/// what a test is given. `current` is where this person's agents are, which the environment may move (the
/// `CLAUDE_CONFIG_DIR`, `CODEX_HOME` and the like that the agents themselves obey).
#[derive(Clone, Debug)]
pub struct Folders {
    pub claude: PathBuf,
    pub claude_json: PathBuf,
    pub codex: PathBuf,
    pub cursor: PathBuf,
    pub gemini: PathBuf,
    pub opencode: PathBuf,
    pub omp: PathBuf,
    pub pi: PathBuf,
}

impl Folders {
    #[cfg(test)]
    pub fn under(home: &Path) -> Folders {
        Folders {
            claude: home.join(".claude"),
            claude_json: home.join(".claude.json"),
            codex: home.join(".codex"),
            cursor: home.join(".cursor"),
            gemini: home.join(".gemini"),
            opencode: home.join(".config").join("opencode"),
            omp: home.join(".omp").join("agent"),
            pi: home.join(".pi").join("agent"),
        }
    }

    pub fn current() -> Folders {
        use crate::{install, mcp_setup, plugins};
        Folders {
            claude: install::claude_folder(),
            claude_json: mcp_setup::list_of(mcp_setup::Agent::Claude),
            codex: install::codex_folder(),
            cursor: install::cursor_folder(),
            gemini: install::gemini_folder(),
            opencode: plugins::Which::OpenCode.folder(),
            omp: mcp_setup::omp_folder(),
            pi: plugins::Which::Pi.folder(),
        }
    }

    /// The agent's own folder.
    pub fn folder(&self, agent: Agent) -> &Path {
        match agent {
            Agent::Claude => &self.claude,
            Agent::Codex => &self.codex,
            Agent::Cursor => &self.cursor,
            Agent::Gemini => &self.gemini,
            Agent::OpenCode => &self.opencode,
            Agent::Omp => &self.omp,
            Agent::Pi => &self.pi,
        }
    }

    /// Whether the agent has been here: its folder is (Claude Code's list of servers is a file beside its folder).
    /// Nothing is made for an agent that is not, for a folder of its own would only make it look as if it were.
    pub fn here(&self, agent: Agent) -> bool {
        self.folder(agent).is_dir() || (agent == Agent::Claude && self.claude_json.is_file())
    }

    /// Where the agent looks for skills, when it has such a folder.
    pub fn skills_dir(&self, agent: Agent) -> Option<PathBuf> {
        agent.has_skills().then(|| self.folder(agent).join("skills"))
    }

    /// The file in which the agent keeps its list of MCP servers.
    pub fn mcp_file(&self, agent: Agent) -> PathBuf {
        match agent {
            Agent::Claude => self.claude_json.clone(),
            Agent::Codex => self.codex.join("config.toml"),
            Agent::Cursor => self.cursor.join("mcp.json"),
            Agent::Gemini => self.gemini.join("settings.json"),
            Agent::OpenCode => crate::mcp_setup::opencode_file(&self.opencode),
            Agent::Omp => self.omp.join("mcp.json"),
            Agent::Pi => self.pi.join("mcp.json"),
        }
    }
}

/// The three kinds of thing the library keeps.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Kind {
    Prompt,
    Skill,
    Server,
}

impl Kind {
    pub fn word(self) -> &'static str {
        match self {
            Kind::Prompt => "prompt",
            Kind::Skill => "skill",
            Kind::Server => "server",
        }
    }

    pub fn parse(word: &str) -> Option<Kind> {
        match word {
            "prompt" | "prompts" => Some(Kind::Prompt),
            "skill" | "skills" => Some(Kind::Skill),
            "server" | "servers" | "mcp" => Some(Kind::Server),
            _ => None,
        }
    }
}

/// How a skill, or a server, stands with an agent.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum State {
    /// What the library has is there, as the library has it.
    Installed,
    /// Nothing of that name is there.
    Not,
    /// Something is there that is not that, and why it is not.
    Different(String),
}

impl State {
    /// The word of the chip.
    pub fn word(&self) -> &'static str {
        match self {
            State::Installed => "installed",
            State::Not => "not installed",
            State::Different(_) => "different",
        }
    }
}

/// One thing said of what was done, and whether it is a failure.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Line {
    pub text: String,
    pub bad: bool,
}

impl Line {
    pub fn said(text: impl Into<String>) -> Line {
        Line { text: text.into(), bad: false }
    }

    pub fn failed(text: impl Into<String>) -> Line {
        Line { text: text.into(), bad: true }
    }
}

// ---- names and words ------------------------------------------------------------------------

/// Whether a name is one the library keeps things under: lowercase letters, digits and hyphens, up to 64, with no
/// hyphen at either end or two in a row (the Agent Skills rule, and a name that can never be taken for a flag).
pub fn check_name(name: &str) -> Result<(), String> {
    if name.is_empty() {
        return Err("a name is needed".to_string());
    }
    if name.chars().count() > 64 {
        return Err(format!("`{name}` is longer than 64 characters"));
    }
    if !name.bytes().all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-') {
        return Err(format!("`{name}` must be lowercase letters, digits and hyphens (a-z, 0-9, -)"));
    }
    if name.starts_with('-') || name.ends_with('-') || name.contains("--") {
        return Err(format!("`{name}` must not begin or end with a hyphen, or have two in a row"));
    }
    Ok(())
}

/// A name made of what an agent calls a thing: `My_Server.v2` becomes `my-server-v2`. Empty when nothing is left.
pub fn sanitize_name(raw: &str) -> String {
    let mut out = String::new();
    for ch in raw.trim().chars() {
        let ch = ch.to_ascii_lowercase();
        if ch.is_ascii_lowercase() || ch.is_ascii_digit() {
            out.push(ch);
        } else if !out.ends_with('-') {
            out.push('-');
        }
    }
    let out = out.trim_matches('-');
    out.chars().take(64).collect::<String>().trim_matches('-').to_string()
}

/// Whether a word can stand between `{{` and `}}`.
fn is_var_name(word: &str) -> bool {
    !word.is_empty()
        && word.len() <= 40
        && word.bytes().all(|byte| byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'-')
}

/// What a line of text is, to put on a line of its own in a front-matter: as it is when that is plain, else in
/// double quotes with the escapes that `unquote` takes back.
fn quoted(text: &str) -> String {
    // A colon or a `#` is what another reader of the file (an agent reads a SKILL.md) takes for YAML's own.
    let plain = !text.is_empty()
        && !text.starts_with([' ', '-', '[', '{', '"', '\'', '#', '&', '*', '!', '|', '>', '%', '@', '`', '?'])
        && !text.ends_with(' ')
        && !text.chars().any(|ch| ch.is_control() || matches!(ch, ':' | '#' | '"' | '\\'));
    if plain {
        return text.to_string();
    }
    let mut out = String::from("\"");
    for ch in text.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\t' => out.push_str("\\t"),
            '\r' => {}
            ch => out.push(ch),
        }
    }
    out.push('"');
    out
}

fn unquote(value: &str) -> String {
    let value = value.trim();
    if value.len() >= 2 && value.starts_with('"') && value.ends_with('"') {
        let mut out = String::new();
        let mut chars = value[1..value.len() - 1].chars();
        while let Some(ch) = chars.next() {
            if ch != '\\' {
                out.push(ch);
                continue;
            }
            match chars.next() {
                Some('n') => out.push('\n'),
                Some('t') => out.push('\t'),
                Some(other) => out.push(other),
                None => out.push('\\'),
            }
        }
        out
    } else if value.len() >= 2 && value.starts_with('\'') && value.ends_with('\'') {
        value[1..value.len() - 1].replace("''", "'")
    } else {
        value.to_string()
    }
}

/// A text cut into its front-matter and what follows it; none when it does not begin with one.
pub fn split_matter(text: &str) -> Option<(&str, &str)> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let rest = text.strip_prefix("---\n").or_else(|| text.strip_prefix("---\r\n"))?;
    let mut at = 0;
    for line in rest.split_inclusive('\n') {
        if line.trim_end_matches(['\r', '\n']) == "---" {
            return Some((&rest[..at], &rest[at + line.len()..]));
        }
        at += line.len();
    }
    None
}

/// The `key: value` lines of a front-matter, in order. A value may be quoted, may go on over indented lines, or be a
/// `>` (folded) or `|` (literal) block: what a skill's description often is. Anything else on a line is let be.
pub fn matter_fields(head: &str) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = Vec::new();
    let mut lines = head.lines().peekable();
    while let Some(line) = lines.next() {
        let line = line.trim_end_matches('\r');
        if line.trim().is_empty() || line.trim_start().starts_with('#') || line.starts_with([' ', '\t']) {
            continue;
        }
        let Some((key, value)) = line.split_once(':') else { continue };
        let (key, value) = (key.trim().to_string(), value.trim());
        let text = if matches!(value, ">" | "|" | ">-" | "|-" | ">+" | "|+") {
            let mut parts: Vec<String> = Vec::new();
            while let Some(next) = lines.peek() {
                if next.trim().is_empty() || next.starts_with([' ', '\t']) {
                    parts.push(lines.next().unwrap_or_default().trim().to_string());
                } else {
                    break;
                }
            }
            if value.starts_with('>') { parts.join(" ") } else { parts.join("\n") }
        } else {
            let mut value = value.to_string();
            while let Some(next) = lines.peek() {
                if next.starts_with([' ', '\t']) && !next.trim().is_empty() {
                    value.push(' ');
                    value.push_str(next.trim());
                    lines.next();
                } else {
                    break;
                }
            }
            unquote(&value)
        };
        out.push((key, text.trim().to_string()));
    }
    out
}

fn field<'a>(fields: &'a [(String, String)], key: &str) -> Option<&'a str> {
    fields.iter().find(|(name, _)| name == key).map(|(_, value)| value.as_str())
}

/// The words of a list as a front-matter writes it: `[a, b]`, or `a, b`.
fn word_list(value: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let value = value.trim().trim_start_matches('[').trim_end_matches(']');
    for word in value.split([',', ' ']) {
        let word = word.trim().trim_matches(['"', '\'']);
        if is_var_name(word) && !out.iter().any(|known| known == word) {
            out.push(word.to_string());
        }
    }
    out
}

// ---- prompts -----------------------------------------------------------------------------

/// A prompt: text for an agent, or a terminal, with places in it to fill.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Prompt {
    pub name: String,
    pub description: String,
    /// The variables it says it has, in the order they are asked for. Others may be used in the text: `asks` has both.
    pub variables: Vec<String>,
    pub body: String,
}

impl Prompt {
    pub fn new(name: &str, description: &str, body: &str) -> Prompt {
        let mut prompt = Prompt {
            name: name.to_string(),
            description: description.trim().to_string(),
            variables: Vec::new(),
            body: body.trim_end_matches(['\n', '\r']).to_string(),
        };
        prompt.variables = placeholders(&prompt.body);
        prompt
    }

    /// The file it is kept as.
    pub fn to_text(&self) -> String {
        let mut text = format!("---\nname: {}\ndescription: {}\n", self.name, quoted(&self.description));
        if !self.variables.is_empty() {
            text.push_str(&format!("variables: [{}]\n", self.variables.join(", ")));
        }
        text.push_str("---\n");
        text.push_str(&self.body);
        text.push('\n');
        text
    }

    /// A prompt from a file. `stem` is what the file is called: a file with no front-matter (an agent's own command, a
    /// note) is a prompt called that, described by its first line.
    pub fn parse(stem: &str, text: &str) -> Result<Prompt, String> {
        let (fields, body) = match split_matter(text) {
            Some((head, body)) => (matter_fields(head), body),
            None => (Vec::new(), text.strip_prefix('\u{feff}').unwrap_or(text)),
        };
        let name = field(&fields, "name").filter(|name| !name.is_empty()).map_or_else(|| stem.to_string(), str::to_string);
        check_name(&name)?;
        let body = body.trim_matches(['\n', '\r']).to_string();
        let description = match field(&fields, "description").filter(|text| !text.is_empty()) {
            Some(description) => description.to_string(),
            None => first_line(&body),
        };
        let mut variables = field(&fields, "variables").map(word_list).unwrap_or_default();
        for used in placeholders(&body) {
            if !variables.contains(&used) {
                variables.push(used);
            }
        }
        Ok(Prompt { name, description, variables, body })
    }

    /// What the person is asked for before it is used: every variable, declared or only used.
    pub fn asks(&self) -> Vec<String> {
        let mut all = self.variables.clone();
        for used in placeholders(&self.body) {
            if !all.contains(&used) {
                all.push(used);
            }
        }
        all
    }

    pub fn check(&self) -> Result<(), String> {
        check_name(&self.name)?;
        if self.body.trim().is_empty() {
            return Err("a prompt needs some text".to_string());
        }
        if self.description.chars().count() > 300 {
            return Err("the description is longer than 300 characters".to_string());
        }
        if self.to_text().len() > MAX_PROMPT {
            return Err(format!("`{}` is longer than {} KB", self.name, MAX_PROMPT / 1024));
        }
        Ok(())
    }
}

/// The first line of a text that says something, cut short: what a thing with no description is described by.
pub fn first_line(text: &str) -> String {
    let line = text
        .lines()
        .map(|line| line.trim().trim_start_matches('#').trim())
        .find(|line| !line.is_empty())
        .unwrap_or_default();
    let line: String = line.chars().take(100).collect();
    line
}

/// The variables a text uses, in the order they first appear, once each. A `\{{` is not one.
pub fn placeholders(text: &str) -> Vec<String> {
    let mut found: Vec<String> = Vec::new();
    walk(text, |name| {
        if !found.iter().any(|known| known == name) {
            found.push(name.to_string());
        }
        None
    });
    found
}

/// A text with its `{{variable}}` places filled in from `vars`. A variable that has no value stays as it is, plain to
/// see; `\{{` is a `{{` that is not a place; what is put in is not looked into again (a value that says `{{other}}`
/// stays that), and nothing is run, expanded or interpreted: it is text from end to end.
pub fn render(text: &str, vars: &BTreeMap<String, String>) -> String {
    walk(text, |name| vars.get(name).cloned())
}

fn walk(text: &str, mut value_of: impl FnMut(&str) -> Option<String>) -> String {
    let mut out = String::with_capacity(text.len());
    let mut at = 0;
    while at < text.len() {
        let rest = &text[at..];
        if rest.starts_with("\\{{") {
            out.push_str("{{");
            at += 3;
            continue;
        }
        if rest.starts_with("{{")
            && let Some(end) = rest.find("}}")
            && is_var_name(rest[2..end].trim())
        {
            match value_of(rest[2..end].trim()) {
                Some(value) => out.push_str(&value),
                None => out.push_str(&rest[..end + 2]),
            }
            at += end + 2;
            continue;
        }
        let Some(ch) = rest.chars().next() else { break };
        out.push(ch);
        at += ch.len_utf8();
    }
    out
}

// ---- skills --------------------------------------------------------------------------------

/// A skill of the library: a folder with a `SKILL.md`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Skill {
    pub name: String,
    pub description: String,
    pub files: usize,
    pub bytes: u64,
}

/// A `SKILL.md` with `name` as the one it says it has: its front-matter has the line, or is made. What else it says
/// is not touched.
pub fn skill_text_named(text: &str, name: &str, description: &str) -> String {
    let Some((head, body)) = split_matter(text) else {
        let description = if description.is_empty() { first_line(text) } else { description.to_string() };
        return format!("---\nname: {name}\ndescription: {}\n---\n{}", quoted(&description), text.trim_start_matches('\u{feff}'));
    };
    let mut lines: Vec<String> = Vec::new();
    let mut replaced = false;
    let mut skipping = false;
    for line in head.lines() {
        let top = !line.starts_with([' ', '\t']);
        if top && line.split_once(':').is_some_and(|(key, _)| key.trim() == "name") {
            if !replaced {
                lines.push(format!("name: {name}"));
                replaced = true;
            }
            skipping = true;
            continue;
        }
        if skipping && !top {
            continue;
        }
        skipping = false;
        lines.push(line.to_string());
    }
    if !replaced {
        lines.insert(0, format!("name: {name}"));
    }
    format!("---\n{}\n---\n{body}", lines.join("\n"))
}

/// What a folder of a skill holds, counted: files, and bytes. Links and what is not a plain file are left out of it
/// and out of a copy, and so is a `.git` folder. `Err` when it is over what the library keeps.
pub fn measure_tree(root: &Path) -> Result<(usize, u64, Vec<PathBuf>), String> {
    let (mut files, mut bytes) = (0usize, 0u64);
    let mut skipped: Vec<PathBuf> = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(folder) = stack.pop() {
        let read = std::fs::read_dir(&folder).map_err(|error| format!("cannot read {}: {error}", folder.display()))?;
        for entry in read.flatten() {
            let path = entry.path();
            let Ok(kind) = entry.file_type() else { continue };
            let name = entry.file_name();
            if kind.is_symlink() {
                skipped.push(path);
            } else if kind.is_dir() {
                if name != ".git" {
                    stack.push(path);
                }
            } else if kind.is_file() {
                if name == ".DS_Store" {
                    continue;
                }
                files += 1;
                bytes += entry.metadata().map(|meta| meta.len()).unwrap_or(0);
                if files > MAX_SKILL_FILES {
                    return Err(format!("has more than {MAX_SKILL_FILES} files"));
                }
                if bytes > MAX_SKILL_BYTES {
                    return Err(format!("is over {} MB", MAX_SKILL_BYTES / 1024 / 1024));
                }
            } else {
                skipped.push(path);
            }
        }
    }
    Ok((files, bytes, skipped))
}

fn copy_tree(from: &Path, to: &Path) -> Result<(), String> {
    std::fs::create_dir_all(to).map_err(|error| format!("cannot make {}: {error}", to.display()))?;
    let read = std::fs::read_dir(from).map_err(|error| format!("cannot read {}: {error}", from.display()))?;
    for entry in read.flatten() {
        let Ok(kind) = entry.file_type() else { continue };
        let name = entry.file_name();
        let target = to.join(&name);
        if kind.is_dir() && name != ".git" {
            copy_tree(&entry.path(), &target)?;
        } else if kind.is_file() && name != ".DS_Store" {
            std::fs::copy(entry.path(), &target).map_err(|error| format!("cannot copy {}: {error}", entry.path().display()))?;
        }
    }
    Ok(())
}

// ---- servers -------------------------------------------------------------------------------

/// An MCP server: a program an agent starts (`command`), or one it reaches (`url`).
#[derive(Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Server {
    pub name: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub command: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub args: Vec<String>,
    /// What the program is given in its environment: stored as the person gave it, which may be a token.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub env: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub url: String,
    /// What is sent to a `url`: the values may be tokens.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub headers: BTreeMap<String, String>,
    /// A server that is off is kept and is given to no agent.
    #[serde(default = "yes")]
    pub enabled: bool,
}

fn yes() -> bool {
    true
}

/// Never says what is in `env` or `headers`: only their names, so that a log line or a `{:?}` cannot leak a token.
impl fmt::Debug for Server {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Server")
            .field("name", &self.name)
            .field("command", &self.command)
            .field("args", &self.args.len())
            .field("env", &self.env.keys().collect::<Vec<_>>())
            .field("url", &self.url)
            .field("headers", &self.headers.keys().collect::<Vec<_>>())
            .field("enabled", &self.enabled)
            .finish()
    }
}

impl Server {
    /// A server that starts a program.
    pub fn stdio(name: &str, command: &str, args: &[&str]) -> Server {
        Server {
            name: name.to_string(),
            command: command.to_string(),
            args: args.iter().map(|arg| arg.to_string()).collect(),
            enabled: true,
            ..Server::default()
        }
    }

    /// A server that is reached at an address.
    pub fn remote(name: &str, url: &str) -> Server {
        Server { name: name.to_string(), url: url.to_string(), enabled: true, ..Server::default() }
    }

    /// The same, with every value of `env` and `headers` taken out and the mask put in: what may be shown.
    pub fn masked(&self) -> Server {
        let mask = |map: &BTreeMap<String, String>| map.keys().map(|key| (key.clone(), MASK.to_string())).collect();
        Server { env: mask(&self.env), headers: mask(&self.headers), ..self.clone() }
    }

    /// What it is, in a line, with nothing secret in it.
    pub fn summary(&self) -> String {
        let mut out = if self.url.is_empty() {
            let mut line = self.command.clone();
            for arg in &self.args {
                line.push(' ');
                line.push_str(arg);
            }
            line
        } else {
            self.url.clone()
        };
        if !self.env.is_empty() {
            out.push_str(&format!("  [env: {}]", self.env.keys().cloned().collect::<Vec<_>>().join(", ")));
        }
        if !self.headers.is_empty() {
            out.push_str(&format!("  [headers: {}]", self.headers.keys().cloned().collect::<Vec<_>>().join(", ")));
        }
        if !self.enabled {
            out.push_str("  (off)");
        }
        out
    }

    pub fn check(&self) -> Result<(), String> {
        check_name(&self.name)?;
        let (has_command, has_url) = (!self.command.trim().is_empty(), !self.url.trim().is_empty());
        match (has_command, has_url) {
            (false, false) => return Err("a server needs a command to start, or a url to reach".to_string()),
            (true, true) => return Err("a server has a command or a url, not both".to_string()),
            _ => {}
        }
        let plain = |text: &str, what: &str, most: usize| {
            if text.chars().count() > most {
                return Err(format!("{what} is longer than {most} characters"));
            }
            if text.chars().any(|ch| ch == '\n' || ch == '\r' || ch == '\0') {
                return Err(format!("{what} has a line break in it"));
            }
            Ok(())
        };
        plain(&self.command, "the command", 1024)?;
        if has_url {
            plain(&self.url, "the url", 2048)?;
            if !(self.url.starts_with("https://") || self.url.starts_with("http://")) {
                return Err("the url must begin with https:// or http://".to_string());
            }
            if !self.args.is_empty() || !self.env.is_empty() {
                return Err("a server that is reached has no args or env: they are for a program that is started".to_string());
            }
        } else if !self.headers.is_empty() {
            return Err("a server that is started has no headers: they are for one that is reached".to_string());
        }
        if self.args.len() > 64 {
            return Err("there are more than 64 args".to_string());
        }
        for arg in &self.args {
            plain(arg, "an arg", 4096)?;
        }
        if self.env.len() > 64 || self.headers.len() > 64 {
            return Err("there are more than 64 env or header entries".to_string());
        }
        for (key, value) in &self.env {
            let mut chars = key.chars();
            let ok = chars.next().is_some_and(|first| first.is_ascii_alphabetic() || first == '_')
                && chars.all(|ch| ch.is_ascii_alphanumeric() || ch == '_');
            if !ok {
                return Err(format!("`{key}` is not a name an environment can have (letters, digits and _)"));
            }
            plain(value, &format!("the value of {key}"), 8192)?;
        }
        for (key, value) in &self.headers {
            if key.is_empty() || !key.chars().all(|ch| ch.is_ascii_alphanumeric() || ch == '-') {
                return Err(format!("`{key}` is not a name a header can have (letters, digits and -)"));
            }
            plain(value, &format!("the value of {key}"), 8192)?;
        }
        Ok(())
    }
}

/// What the file of servers is, as it is read and written.
#[derive(Default, Serialize, Deserialize)]
struct ServerFile {
    #[serde(default, rename = "server")]
    servers: Vec<Server>,
}

/// A command line cut into words the way a person writes it, with quotes, and nothing else: no variable, glob or
/// escape is expanded (`\` is taken as it stands, except inside double quotes before a quote or another `\`).
/// Used by the form that takes `npx -y some-server` as one line.
pub fn split_words(line: &str) -> Result<Vec<String>, String> {
    let mut words: Vec<String> = Vec::new();
    let mut current = String::new();
    let mut started = false;
    let mut quote: Option<char> = None;
    let mut chars = line.chars().peekable();
    while let Some(ch) = chars.next() {
        match quote {
            Some(open) if ch == open => quote = None,
            Some('"') if ch == '\\' && matches!(chars.peek(), Some('"' | '\\')) => {
                current.push(chars.next().unwrap_or_default());
            }
            Some(_) => current.push(ch),
            None if ch == '"' || ch == '\'' => {
                quote = Some(ch);
                started = true;
            }
            None if ch.is_whitespace() => {
                if started || !current.is_empty() {
                    words.push(std::mem::take(&mut current));
                    started = false;
                }
            }
            None => current.push(ch),
        }
    }
    if quote.is_some() {
        return Err("a quote was opened and not closed".to_string());
    }
    if started || !current.is_empty() {
        words.push(current);
    }
    Ok(words)
}

// ---- the files -------------------------------------------------------------------------------

/// Writes a file whole or not at all: to a name beside it, then renamed over it. `private` makes it the person's
/// alone (0600) from the first byte. The folder is made if need be.
pub fn write_atomic(path: &Path, bytes: &[u8], private: bool) -> Result<(), String> {
    use std::io::Write as _;
    let io = |error: std::io::Error| format!("cannot write {}: {error}", path.display());
    let folder = path.parent().ok_or_else(|| format!("{} has no folder", path.display()))?;
    std::fs::create_dir_all(folder).map_err(io)?;
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(format!(".cursio-new-{}", std::process::id()));
    let staging = folder.join(name);
    let _ = std::fs::remove_file(&staging);
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    if private {
        options.mode(0o600);
    }
    let written = options.open(&staging).and_then(|mut file| file.write_all(bytes).and_then(|_| file.sync_all()));
    if let Err(error) = written {
        let _ = std::fs::remove_file(&staging);
        return Err(io(error));
    }
    if let Err(error) = std::fs::rename(&staging, path) {
        let _ = std::fs::remove_file(&staging);
        return Err(io(error));
    }
    Ok(())
}

/// What a file says, if it is not too big to be read here.
fn read_capped(path: &Path, most: u64) -> Result<String, String> {
    let meta = std::fs::metadata(path).map_err(|error| format!("cannot read {}: {error}", path.display()))?;
    if meta.len() > most {
        return Err(format!("{} is bigger than {} KB", path.display(), most / 1024));
    }
    std::fs::read_to_string(path).map_err(|error| format!("cannot read {}: {error}", path.display()))
}

/// What is read of a folder: the good ones, and a line for each that was not.
#[derive(Debug)]
pub struct Listing<T> {
    pub items: Vec<T>,
    pub problems: Vec<String>,
}

/// The library: a folder.
#[derive(Clone, Debug)]
pub struct Library {
    root: PathBuf,
}

impl Library {
    pub fn at(root: impl Into<PathBuf>) -> Library {
        Library { root: root.into() }
    }

    /// Cursio's own: `library/` in its state folder (`CURSIO_HOME` moves it, which is how a script stays away from
    /// the real one).
    pub fn current() -> Library {
        Library::at(crate::config::data_dir().join("library"))
    }

    #[cfg(test)]
    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn prompts_dir(&self) -> PathBuf {
        self.root.join("prompts")
    }

    pub fn skills_dir(&self) -> PathBuf {
        self.root.join("skills")
    }

    pub fn servers_file(&self) -> PathBuf {
        self.root.join("mcp.toml")
    }

    /// Where the library keeps what it has done to the agents' files (see `library_mcp`).
    pub fn ledger_file(&self) -> PathBuf {
        self.root.join("installed.toml")
    }

    // -- prompts

    pub fn prompt_file(&self, name: &str) -> PathBuf {
        self.prompts_dir().join(format!("{name}.md"))
    }

    pub fn prompts(&self) -> Listing<Prompt> {
        let mut listing = Listing { items: Vec::new(), problems: Vec::new() };
        let Ok(read) = std::fs::read_dir(self.prompts_dir()) else { return listing };
        for entry in read.flatten() {
            let path = entry.path();
            let Some(stem) = path.file_name().and_then(|name| name.to_str()).and_then(|name| name.strip_suffix(".md")) else {
                continue;
            };
            if stem.starts_with('.') || !path.is_file() {
                continue;
            }
            match read_capped(&path, MAX_PROMPT as u64 * 2).and_then(|text| Prompt::parse(stem, &text)) {
                Ok(prompt) if prompt.name == stem => listing.items.push(prompt),
                Ok(prompt) => listing.problems.push(format!("{}: is called {} inside, and {stem} outside", path.display(), prompt.name)),
                Err(why) => listing.problems.push(format!("{}: {why}", path.display())),
            }
            if listing.items.len() >= MAX_ITEMS {
                break;
            }
        }
        listing.items.sort_by(|a, b| a.name.cmp(&b.name));
        listing
    }

    pub fn prompt(&self, name: &str) -> Result<Prompt, String> {
        check_name(name)?;
        let path = self.prompt_file(name);
        if !path.is_file() {
            return Err(format!("there is no prompt called {name}"));
        }
        Prompt::parse(name, &read_capped(&path, MAX_PROMPT as u64 * 2)?)
    }

    /// Adds a prompt; `replace` lets it take the place of one of that name.
    pub fn add_prompt(&self, prompt: &Prompt, replace: bool) -> Result<(), String> {
        prompt.check()?;
        let path = self.prompt_file(&prompt.name);
        if path.exists() && !replace {
            return Err(format!("there is a prompt called {} already", prompt.name));
        }
        if !path.exists() && self.prompts().items.len() >= MAX_ITEMS {
            return Err(format!("the library has {MAX_ITEMS} prompts: take some away first"));
        }
        write_atomic(&path, prompt.to_text().as_bytes(), false)
    }

    pub fn remove_prompt(&self, name: &str) -> Result<(), String> {
        check_name(name)?;
        std::fs::remove_file(self.prompt_file(name)).map_err(|error| format!("cannot take away {name}: {error}"))
    }

    /// The text of a prompt with its variables filled in from `vars`. No line end stays at the end of it: it is typed
    /// where a person is, and a line end would send it. Each value is kept to the size of a prompt.
    pub fn render_prompt(&self, name: &str, vars: &BTreeMap<String, String>) -> Result<String, String> {
        if let Some((key, _)) = vars.iter().find(|(_, value)| value.len() > MAX_PROMPT) {
            return Err(format!("the value of {key} is longer than {} KB", MAX_PROMPT / 1024));
        }
        let prompt = self.prompt(name)?;
        Ok(render(&prompt.body, vars).trim_end_matches(['\n', '\r']).to_string())
    }

    // -- skills

    pub fn skill_dir(&self, name: &str) -> PathBuf {
        self.skills_dir().join(name)
    }

    pub fn skills(&self) -> Listing<Skill> {
        let mut listing = Listing { items: Vec::new(), problems: Vec::new() };
        let Ok(read) = std::fs::read_dir(self.skills_dir()) else { return listing };
        for entry in read.flatten() {
            let path = entry.path();
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.starts_with('.') || !path.is_dir() {
                continue;
            }
            match self.read_skill(&name) {
                Ok(skill) => listing.items.push(skill),
                Err(why) => listing.problems.push(format!("{}: {why}", path.display())),
            }
            if listing.items.len() >= MAX_ITEMS {
                break;
            }
        }
        listing.items.sort_by(|a, b| a.name.cmp(&b.name));
        listing
    }

    fn read_skill(&self, name: &str) -> Result<Skill, String> {
        check_name(name)?;
        let folder = self.skill_dir(name);
        let text = read_capped(&folder.join("SKILL.md"), 256 * 1024).map_err(|_| "has no SKILL.md".to_string())?;
        let description = split_matter(&text)
            .and_then(|(head, _)| field(&matter_fields(head), "description").map(str::to_string))
            .filter(|text| !text.is_empty())
            .unwrap_or_else(|| first_line(&text));
        let (files, bytes, _) = measure_tree(&folder)?;
        Ok(Skill { name: name.to_string(), description, files, bytes })
    }

    pub fn skill(&self, name: &str) -> Result<Skill, String> {
        check_name(name)?;
        if !self.skill_dir(name).is_dir() {
            return Err(format!("there is no skill called {name}"));
        }
        self.read_skill(name)
    }

    /// Whether the library's copy of a skill is one that Cursio made.
    #[cfg(test)]
    pub fn skill_is_managed(&self, name: &str) -> bool {
        self.skill_dir(name).join(MARKER).is_file()
    }

    /// Puts a finished folder in as the skill `name`: beside the others under a temporary name first, so that what is
    /// there is whole or not changed.
    fn place_skill(&self, name: &str, staged: &Path, replace: bool) -> Result<(), String> {
        let target = self.skill_dir(name);
        let io = |error: std::io::Error| format!("cannot put {name} in the library: {error}");
        if target.exists() {
            if !replace {
                let _ = std::fs::remove_dir_all(staged);
                return Err(format!("there is a skill called {name} already"));
            }
            let old = self.skills_dir().join(format!(".old-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&old);
            std::fs::rename(&target, &old).map_err(io)?;
            if let Err(error) = std::fs::rename(staged, &target) {
                let _ = std::fs::rename(&old, &target);
                return Err(io(error));
            }
            let _ = std::fs::remove_dir_all(&old);
        } else {
            if self.skills().items.len() >= MAX_ITEMS {
                return Err(format!("the library has {MAX_ITEMS} skills: take some away first"));
            }
            std::fs::rename(staged, &target).map_err(io)?;
        }
        Ok(())
    }

    fn stage_skill(&self, name: &str) -> Result<PathBuf, String> {
        let staged = self.skills_dir().join(format!(".new-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&staged);
        std::fs::create_dir_all(&staged).map_err(|error| format!("cannot make {}: {error}", staged.display()))?;
        Ok(staged)
    }

    /// A skill written here: its instructions, under a front-matter of `name` and `description`.
    pub fn add_skill(&self, name: &str, description: &str, instructions: &str, replace: bool) -> Result<(), String> {
        check_name(name)?;
        if instructions.trim().is_empty() {
            return Err("a skill needs instructions".to_string());
        }
        let text = format!("---\nname: {name}\ndescription: {}\n---\n{}\n", quoted(description.trim()), instructions.trim_end());
        if text.len() as u64 > MAX_SKILL_BYTES {
            return Err(format!("the skill is over {} MB", MAX_SKILL_BYTES / 1024 / 1024));
        }
        let staged = self.stage_skill(name)?;
        let made = write_atomic(&staged.join("SKILL.md"), text.as_bytes(), false)
            .and_then(|_| write_atomic(&staged.join(MARKER), format!("cursio library skill: {name}\n").as_bytes(), false));
        if let Err(why) = made {
            let _ = std::fs::remove_dir_all(&staged);
            return Err(why);
        }
        self.place_skill(name, &staged, replace)
    }

    /// A skill taken from a folder that has a `SKILL.md`, as `name` (the folder's own name, made into one the library
    /// keeps, when none is given). Links in it are not followed: they are left out, as the second part says.
    pub fn adopt_skill(&self, from: &Path, name: Option<&str>, replace: bool) -> Result<(String, Vec<PathBuf>), String> {
        let stem = from.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
        let name = name.map_or_else(|| sanitize_name(&stem), str::to_string);
        check_name(&name)?;
        let skill_md = from.join("SKILL.md");
        let text = read_capped(&skill_md, 256 * 1024).map_err(|_| format!("{} has no SKILL.md", from.display()))?;
        let (_, _, skipped) = measure_tree(from).map_err(|why| format!("{} {why}", from.display()))?;
        let staged = self.stage_skill(&name)?;
        let copied = copy_tree(from, &staged)
            .and_then(|_| write_atomic(&staged.join("SKILL.md"), skill_text_named(&text, &name, "").as_bytes(), false))
            .and_then(|_| write_atomic(&staged.join(MARKER), format!("cursio library skill: {name}\n").as_bytes(), false));
        if let Err(why) = copied {
            let _ = std::fs::remove_dir_all(&staged);
            return Err(why);
        }
        self.place_skill(&name, &staged, replace)?;
        Ok((name, skipped))
    }

    /// Whether a path is a link that points into this library's skills: what a skill that Cursio put in an agent's
    /// folder is. A real folder, and a link that points anywhere else, is not (it is the person's). It is told by
    /// where the link goes, also when what it goes to is gone, so that a link left by a skill that was taken away
    /// is still known for ours.
    pub fn is_our_link(&self, link: &Path) -> bool {
        let Ok(meta) = std::fs::symlink_metadata(link) else { return false };
        if !meta.file_type().is_symlink() {
            return false;
        }
        let Ok(target) = std::fs::read_link(link) else { return false };
        let target = if target.is_absolute() { target } else { link.parent().unwrap_or(Path::new("")).join(target) };
        let root = std::fs::canonicalize(self.skills_dir()).unwrap_or_else(|_| self.skills_dir());
        let found = std::fs::canonicalize(&target).unwrap_or_else(|_| {
            match (target.parent().and_then(|folder| std::fs::canonicalize(folder).ok()), target.file_name()) {
                (Some(folder), Some(name)) => folder.join(name),
                _ => target.clone(),
            }
        });
        found.starts_with(&root)
    }

    pub fn remove_skill(&self, name: &str) -> Result<(), String> {
        check_name(name)?;
        let folder = self.skill_dir(name);
        if !folder.is_dir() {
            return Err(format!("there is no skill called {name}"));
        }
        std::fs::remove_dir_all(&folder).map_err(|error| format!("cannot take away {name}: {error}"))
    }

    // -- servers

    pub fn servers(&self) -> Result<Vec<Server>, String> {
        let path = self.servers_file();
        let text = match std::fs::read_to_string(&path) {
            Ok(text) => text,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(error) => return Err(format!("cannot read {}: {error}", path.display())),
        };
        let mut file: ServerFile = toml::from_str(&text).map_err(|error| format!("{} is not valid ({})", path.display(), error.message()))?;
        file.servers.truncate(MAX_SERVERS);
        Ok(file.servers)
    }

    fn save_servers(&self, servers: &[Server]) -> Result<(), String> {
        let file = ServerFile { servers: servers.to_vec() };
        let body = toml::to_string(&file).map_err(|error| format!("cannot write the servers: {error}"))?;
        let text = format!(
            "# The MCP servers of the Cursio library. Cursio writes this file. What is in `env` and `headers` may be a token,\n\
             # so it is yours alone (mode 0600): it is never shown, logged or printed.\n\n{body}"
        );
        write_atomic(&self.servers_file(), text.as_bytes(), true)
    }

    pub fn server(&self, name: &str) -> Result<Server, String> {
        self.servers()?.into_iter().find(|server| server.name == name).ok_or_else(|| format!("there is no server called {name}"))
    }

    /// Adds a server; `replace` lets it take the place of one of that name (an edit).
    pub fn add_server(&self, server: Server, replace: bool) -> Result<(), String> {
        server.check()?;
        let mut servers = self.servers()?;
        match servers.iter().position(|known| known.name == server.name) {
            Some(_) if !replace => return Err(format!("there is a server called {} already", server.name)),
            Some(at) => servers[at] = server,
            None => {
                if servers.len() >= MAX_SERVERS {
                    return Err(format!("the library has {MAX_SERVERS} servers: take some away first"));
                }
                servers.push(server);
            }
        }
        self.save_servers(&servers)
    }

    pub fn remove_server(&self, name: &str) -> Result<(), String> {
        let mut servers = self.servers()?;
        let before = servers.len();
        servers.retain(|server| server.name != name);
        if servers.len() == before {
            return Err(format!("there is no server called {name}"));
        }
        self.save_servers(&servers)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt as _;

    fn folder(name: &str) -> PathBuf {
        let path = std::env::temp_dir().join(format!("cursio-library-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).unwrap();
        path
    }

    fn vars(items: &[(&str, &str)]) -> BTreeMap<String, String> {
        items.iter().map(|(key, value)| (key.to_string(), value.to_string())).collect()
    }

    #[test]
    fn a_name_is_lowercase_letters_digits_and_hyphens_and_nothing_that_could_be_a_flag() {
        for good in ["a", "review-pr", "x1", "a-b-c", &"a".repeat(64)] {
            assert_eq!(check_name(good), Ok(()), "{good}");
        }
        for bad in ["", "Review", "has space", "a_b", "-a", "a-", "a--b", "../x", "a/b", "é", &"a".repeat(65)] {
            assert!(check_name(bad).is_err(), "{bad:?}");
        }
        // What an agent calls a thing is made into a name, or into nothing.
        assert_eq!(sanitize_name("My_Server.v2"), "my-server-v2");
        assert_eq!(sanitize_name("  --Context7--  "), "context7");
        assert_eq!(sanitize_name("***"), "");
        assert!(check_name(&sanitize_name("github.com/x")).is_ok());
    }

    #[test]
    fn a_front_matter_is_read_as_a_person_writes_it() {
        let text = "---\nname: pdf\ndescription: >\n  Make a PDF\n  from notes.\nvariables: [a, b-c]\nquoted: \"say \\\"hi\\\": ok\"\nsingle: 'it''s'\n# note\nlong: one\n  two\n---\nBody\n";
        let (head, body) = split_matter(text).unwrap();
        assert_eq!(body, "Body\n");
        let fields = matter_fields(head);
        assert_eq!(field(&fields, "name"), Some("pdf"));
        assert_eq!(field(&fields, "description"), Some("Make a PDF from notes."));
        assert_eq!(word_list(field(&fields, "variables").unwrap()), ["a", "b-c"]);
        assert_eq!(field(&fields, "quoted"), Some("say \"hi\": ok"));
        assert_eq!(field(&fields, "single"), Some("it's"));
        assert_eq!(field(&fields, "long"), Some("one two"));
        // None, or no end to it, is no front-matter.
        assert!(split_matter("Just text\n").is_none());
        assert!(split_matter("---\nname: x\nno end\n").is_none());
        // Windows line ends and a byte order mark are let through.
        assert!(split_matter("\u{feff}---\r\nname: x\r\n---\r\nbody").is_some());
    }

    #[test]
    fn a_prompt_goes_to_its_file_and_back_as_it_was() {
        let prompt = Prompt::new("review-pr", "Review: a pull request, \"carefully\"", "Review {{pr}} for {{focus}}.\n\nBe brief.\n");
        assert_eq!(prompt.variables, ["pr", "focus"]);
        assert_eq!(prompt.body, "Review {{pr}} for {{focus}}.\n\nBe brief.");
        let text = prompt.to_text();
        assert!(text.starts_with("---\nname: review-pr\ndescription: \"Review: a pull request, \\\"carefully\\\"\"\nvariables: [pr, focus]\n---\n"));
        assert_eq!(Prompt::parse("review-pr", &text), Ok(prompt));
        // A file with nothing before it is a prompt called as the file is, described by its first line.
        let plain = Prompt::parse("notes", "# Plan\n\nDo {{x}}.\n").unwrap();
        assert_eq!((plain.name.as_str(), plain.description.as_str(), plain.variables.as_slice()), ("notes", "Plan", ["x".to_string()].as_slice()));
        // A name that is not one is refused, where it is written and where it is read.
        assert!(Prompt::parse("Bad Name", "x").is_err());
        assert!(Prompt::new("ok", "", "   ").check().is_err());
    }

    #[test]
    fn variables_are_filled_in_and_nothing_else_is_done_with_the_text() {
        let v = vars(&[("who", "World"), ("n", "3")]);
        assert_eq!(render("Hello {{who}}, {{ n }} times", &v), "Hello World, 3 times");
        // What has no value stays as it is, to be seen.
        assert_eq!(render("{{who}} and {{missing}}", &v), "World and {{missing}}");
        // An escaped one is not a place, and loses only its backslash.
        assert_eq!(render(r"say \{{who}} not {{who}}", &v), "say {{who}} not World");
        // What was put in is not looked into again.
        assert_eq!(render("{{who}}", &vars(&[("who", "{{n}}"), ("n", "3")])), "{{n}}");
        // What is not a name is left, and so is what is not closed; text is text (no shell, no command).
        assert_eq!(render("{{ }} {{a b}} {{who", &v), "{{ }} {{a b}} {{who");
        assert_eq!(render("$(rm -rf /) `x` $HOME {{who}}", &v), "$(rm -rf /) `x` $HOME World");
        assert_eq!(render("{{{who}}}", &v), "{World}");
        assert_eq!(render("Привет, {{who}} \u{1f600}", &v), "Привет, World \u{1f600}");
        // They are listed once each, in order, not the escaped ones.
        assert_eq!(placeholders(r"{{b}} {{a}} {{b}} \{{c}} {{ d }}"), ["b", "a", "d"]);
    }

    #[test]
    fn prompts_are_kept_listed_changed_and_taken_away() {
        let dir = folder("prompts");
        let library = Library::at(&dir);
        assert!(library.prompts().items.is_empty());
        library.add_prompt(&Prompt::new("b-two", "Second", "two {{x}}"), false).unwrap();
        library.add_prompt(&Prompt::new("a-one", "First", "one"), false).unwrap();
        let listed = library.prompts();
        assert_eq!(listed.items.iter().map(|prompt| prompt.name.as_str()).collect::<Vec<_>>(), ["a-one", "b-two"]);
        // Not over another by accident; over it when asked.
        assert!(library.add_prompt(&Prompt::new("a-one", "Again", "x"), false).unwrap_err().contains("already"));
        library.add_prompt(&Prompt::new("a-one", "Again", "x"), true).unwrap();
        assert_eq!(library.prompt("a-one").unwrap().description, "Again");
        // Filled in on the way out, with no line end left to send it.
        assert_eq!(library.render_prompt("b-two", &vars(&[("x", "2")])).unwrap(), "two 2");
        assert_eq!(library.render_prompt("b-two", &vars(&[])).unwrap(), "two {{x}}");
        // No temporary file is left behind.
        let names: Vec<String> = std::fs::read_dir(library.prompts_dir()).unwrap().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
        assert!(names.iter().all(|name| name.ends_with(".md")), "{names:?}");
        library.remove_prompt("a-one").unwrap();
        assert!(library.prompt("a-one").is_err());
        assert!(library.remove_prompt("a-one").is_err());
        // A name that would leave the folder is no name.
        assert!(library.prompt("../x").is_err() && library.remove_prompt("../x").is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_prompt_is_kept_to_64_kb_and_a_hand_made_file_that_is_wrong_is_said_so() {
        let dir = folder("prompt-caps");
        let library = Library::at(&dir);
        let big = Prompt::new("big", "", &"x".repeat(MAX_PROMPT));
        assert!(library.add_prompt(&big, false).unwrap_err().contains("64 KB"));
        let just = Prompt::new("just", "", &"x".repeat(MAX_PROMPT - 100));
        assert!(library.add_prompt(&just, false).is_ok());
        // A value for a variable is kept to the same size.
        assert!(library.render_prompt("just", &vars(&[("v", &"y".repeat(MAX_PROMPT + 1))])).is_err());
        // Files of the person's: one that is not a prompt is listed as a problem and the rest are still there.
        std::fs::write(library.prompts_dir().join("Bad Name.md"), "x").unwrap();
        std::fs::write(library.prompts_dir().join("mismatch.md"), "---\nname: other\n---\ntext").unwrap();
        std::fs::write(library.prompts_dir().join("notes.txt"), "ignored").unwrap();
        let listed = library.prompts();
        assert_eq!(listed.items.len(), 1);
        assert_eq!(listed.problems.len(), 2, "{:?}", listed.problems);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_skill_is_written_here_or_taken_from_a_folder_and_marked_as_cursios() {
        let dir = folder("skills");
        let library = Library::at(dir.join("lib"));
        library.add_skill("pdf-notes", "Make a PDF: from notes", "Use the tool.\nStep one.", false).unwrap();
        let skill = library.skill("pdf-notes").unwrap();
        assert_eq!((skill.description.as_str(), skill.files), ("Make a PDF: from notes", 2));
        assert!(library.skill_is_managed("pdf-notes"));
        assert!(library.add_skill("pdf-notes", "x", "y", false).unwrap_err().contains("already"));

        // A folder of somebody's: copied whole; its links are not followed; its name is made the library's.
        let source = dir.join("My Skill");
        std::fs::create_dir_all(source.join("scripts")).unwrap();
        std::fs::write(source.join("SKILL.md"), "---\nname: My Skill\ndescription: Does things\nextra: kept\n---\nBody\n").unwrap();
        std::fs::write(source.join("scripts").join("run.sh"), "echo hi\n").unwrap();
        std::fs::create_dir_all(source.join(".git")).unwrap();
        std::fs::write(source.join(".git").join("HEAD"), "ref").unwrap();
        std::os::unix::fs::symlink("/etc/passwd", source.join("passwd")).unwrap();
        let (name, skipped) = library.adopt_skill(&source, None, false).unwrap();
        assert_eq!(name, "my-skill");
        assert_eq!(skipped, [source.join("passwd")]);
        let copy = library.skill_dir("my-skill");
        assert!(copy.join("scripts").join("run.sh").is_file() && !copy.join(".git").exists() && !copy.join("passwd").exists());
        let text = std::fs::read_to_string(copy.join("SKILL.md")).unwrap();
        assert!(text.starts_with("---\nname: my-skill\ndescription: Does things\nextra: kept\n---\nBody"), "{text}");
        assert!(library.skill_is_managed("my-skill"));
        assert_eq!(library.skills().items.len(), 2);
        // The source is as it was, and the same name is not taken over without being asked.
        assert!(std::fs::read_to_string(source.join("SKILL.md")).unwrap().contains("name: My Skill"));
        assert!(library.adopt_skill(&source, None, false).unwrap_err().contains("already"));
        assert!(library.adopt_skill(&source, None, true).is_ok());
        library.remove_skill("my-skill").unwrap();
        assert!(library.skill("my-skill").is_err());
        // No staging folder is left.
        assert!(std::fs::read_dir(library.skills_dir()).unwrap().flatten().all(|e| !e.file_name().to_string_lossy().starts_with('.')));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_skill_folder_is_kept_to_200_files_and_5_mb() {
        let dir = folder("skill-caps");
        let library = Library::at(dir.join("lib"));
        let many = dir.join("many");
        std::fs::create_dir_all(&many).unwrap();
        std::fs::write(many.join("SKILL.md"), "---\nname: many\ndescription: x\n---\nb").unwrap();
        for ix in 0..MAX_SKILL_FILES {
            std::fs::write(many.join(format!("f{ix}")), "x").unwrap();
        }
        // 201 files with the SKILL.md.
        let why = library.adopt_skill(&many, None, false).unwrap_err();
        assert!(why.contains("200 files"), "{why}");
        assert!(library.skill("many").is_err(), "nothing of it was kept");
        std::fs::remove_file(many.join("f0")).unwrap();
        assert!(library.adopt_skill(&many, None, false).is_ok());
        // Bytes.
        let heavy = dir.join("heavy");
        std::fs::create_dir_all(&heavy).unwrap();
        std::fs::write(heavy.join("SKILL.md"), "---\nname: heavy\ndescription: x\n---\nb").unwrap();
        std::fs::write(heavy.join("big.bin"), vec![0u8; MAX_SKILL_BYTES as usize]).unwrap();
        let why = library.adopt_skill(&heavy, None, false).unwrap_err();
        assert!(why.contains("5 MB"), "{why}");
        // A folder with no SKILL.md is no skill.
        let empty = dir.join("empty");
        std::fs::create_dir_all(&empty).unwrap();
        assert!(library.adopt_skill(&empty, None, false).unwrap_err().contains("SKILL.md"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_skill_says_the_name_it_is_kept_under() {
        assert_eq!(skill_text_named("---\nname: Old\ndescription: d\n---\nb\n", "new", ""), "---\nname: new\ndescription: d\n---\nb\n");
        assert_eq!(skill_text_named("---\ndescription: d\n---\nb\n", "new", ""), "---\nname: new\ndescription: d\n---\nb\n");
        assert_eq!(skill_text_named("---\nname: >\n  Old\n  name\ndescription: d\n---\nb\n", "new", ""), "---\nname: new\ndescription: d\n---\nb\n");
        assert_eq!(skill_text_named("# Title\nDo it\n", "new", ""), "---\nname: new\ndescription: Title\n---\n# Title\nDo it\n");
    }

    #[test]
    fn servers_are_kept_in_a_private_file_and_never_shown_with_what_is_secret() {
        let dir = folder("servers");
        let library = Library::at(&dir);
        assert_eq!(library.servers(), Ok(Vec::new()));
        let mut docs = Server::stdio("docs", "npx", &["-y", "docs-server"]);
        docs.env.insert("API_TOKEN".into(), "sk-secret-123".into());
        library.add_server(docs.clone(), false).unwrap();
        let mut remote = Server::remote("web", "https://example.com/mcp");
        remote.headers.insert("Authorization".into(), "Bearer hunter2".into());
        library.add_server(remote.clone(), false).unwrap();
        assert_eq!(library.servers().unwrap(), [docs.clone(), remote.clone()]);
        // Private from the first byte, and no temporary file is left.
        let mode = std::fs::metadata(library.servers_file()).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o600);
        assert!(std::fs::read_dir(&dir).unwrap().flatten().all(|e| !e.file_name().to_string_lossy().contains("cursio-new")));
        // What it says of itself has the names and not the values.
        for text in [format!("{docs:?}"), format!("{remote:?}"), docs.summary(), remote.summary(), format!("{:?}", docs.masked())] {
            assert!(!text.contains("sk-secret-123") && !text.contains("hunter2"), "{text}");
        }
        assert!(docs.summary().contains("API_TOKEN") && remote.summary().contains("Authorization"));
        assert_eq!(docs.masked().env["API_TOKEN"], MASK);
        // The same name is not added twice, and an edit takes its place.
        assert!(library.add_server(docs.clone(), false).unwrap_err().contains("already"));
        let mut edited = docs.clone();
        edited.enabled = false;
        library.add_server(edited, true).unwrap();
        assert!(!library.server("docs").unwrap().enabled);
        library.remove_server("web").unwrap();
        assert!(library.remove_server("web").is_err());
        assert_eq!(library.servers().unwrap().len(), 1);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_server_is_checked_before_it_is_kept() {
        let ok = |server: &Server| server.check().is_ok();
        assert!(ok(&Server::stdio("a", "npx", &["-y", "x"])) && ok(&Server::remote("b", "https://x.io/mcp")));
        assert!(!ok(&Server::stdio("A", "npx", &[])), "name");
        assert!(!ok(&Server::default()), "neither");
        let mut both = Server::stdio("a", "npx", &[]);
        both.url = "https://x".into();
        assert!(!ok(&both), "both");
        assert!(!ok(&Server::remote("a", "ftp://x")), "scheme");
        assert!(!ok(&Server::stdio("a", "npx\nrm", &[])), "line break");
        let mut bad_env = Server::stdio("a", "npx", &[]);
        bad_env.env.insert("1BAD".into(), "x".into());
        assert!(!ok(&bad_env));
        let mut bad_header = Server::remote("a", "https://x");
        bad_header.headers.insert("Bad Header".into(), "x".into());
        assert!(!ok(&bad_header));
        let mut headers_on_stdio = Server::stdio("a", "npx", &[]);
        headers_on_stdio.headers.insert("X".into(), "y".into());
        assert!(!ok(&headers_on_stdio));
        assert!(!ok(&Server::stdio("a", "npx", &vec!["x"; 65])), "too many args");
        // The list is kept to 200.
        let dir = folder("server-cap");
        let library = Library::at(&dir);
        let all: Vec<Server> = (0..MAX_SERVERS).map(|ix| Server::stdio(&format!("s{ix}"), "x", &[])).collect();
        library.save_servers(&all).unwrap();
        assert!(library.add_server(Server::stdio("one-more", "x", &[]), false).unwrap_err().contains("200"));
        assert!(library.add_server(Server::stdio("s1", "y", &[]), true).is_ok(), "an edit is not one more");
        // A hand-made file that is not right is said so, and is not written over.
        std::fs::write(library.servers_file(), "[[server]\nname = ").unwrap();
        assert!(library.servers().unwrap_err().contains("not valid"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_line_is_cut_into_words_as_a_person_writes_it_and_nothing_is_expanded() {
        assert_eq!(split_words("npx -y  @scope/server").unwrap(), ["npx", "-y", "@scope/server"]);
        assert_eq!(split_words(r#"run "a b" 'c d' e"f g"h"#).unwrap(), ["run", "a b", "c d", "ef gh"]);
        assert_eq!(split_words(r#"x "" y"#).unwrap(), ["x", "", "y"]);
        assert_eq!(split_words("echo $HOME `x` *").unwrap(), ["echo", "$HOME", "`x`", "*"]);
        assert_eq!(split_words(r#"say "he said \"hi\"""#).unwrap(), ["say", "he said \"hi\""]);
        assert!(split_words("a 'b").is_err());
        assert!(split_words("   ").unwrap().is_empty());
    }

    #[test]
    fn where_each_agent_keeps_things_is_told_for_a_home_that_is_given() {
        let folders = Folders::under(Path::new("/h"));
        assert_eq!(folders.skills_dir(Agent::Claude), Some(PathBuf::from("/h/.claude/skills")));
        assert_eq!(folders.skills_dir(Agent::Codex), Some(PathBuf::from("/h/.codex/skills")));
        assert_eq!(folders.skills_dir(Agent::Cursor), Some(PathBuf::from("/h/.cursor/skills")));
        assert_eq!(folders.skills_dir(Agent::Omp), Some(PathBuf::from("/h/.omp/agent/skills")));
        assert_eq!(folders.skills_dir(Agent::Pi), Some(PathBuf::from("/h/.pi/agent/skills")));
        // The two that are not offered say why.
        for agent in [Agent::Gemini, Agent::OpenCode] {
            assert_eq!(folders.skills_dir(agent), None);
            assert!(agent.no_skills_because().is_some());
        }
        assert_eq!(folders.mcp_file(Agent::Claude), PathBuf::from("/h/.claude.json"));
        assert_eq!(folders.mcp_file(Agent::Codex), PathBuf::from("/h/.codex/config.toml"));
        assert_eq!(folders.mcp_file(Agent::Cursor), PathBuf::from("/h/.cursor/mcp.json"));
        assert_eq!(folders.mcp_file(Agent::Gemini), PathBuf::from("/h/.gemini/settings.json"));
        assert_eq!(folders.mcp_file(Agent::OpenCode), PathBuf::from("/h/.config/opencode/opencode.json"));
        assert_eq!(folders.mcp_file(Agent::Omp), PathBuf::from("/h/.omp/agent/mcp.json"));
        assert_eq!(folders.mcp_file(Agent::Pi), PathBuf::from("/h/.pi/agent/mcp.json"));
        assert_eq!(Agent::parse("cursor-agent"), Some(Agent::Cursor));
        assert_eq!(Agent::parse("Codex"), Some(Agent::Codex));
        assert_eq!(Agent::parse("nope"), None);
        // An agent that has not been here is not here.
        let dir = folder("here");
        let folders = Folders::under(&dir);
        assert!(Agent::ALL.iter().all(|agent| !folders.here(*agent)));
        std::fs::create_dir_all(dir.join(".codex")).unwrap();
        std::fs::write(dir.join(".claude.json"), "{}").unwrap();
        assert!(folders.here(Agent::Codex) && folders.here(Agent::Claude) && !folders.here(Agent::Cursor));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
