//! mock (design10_agent_settings_sheet; never merged): what the in-window settings sheet of the agents other than omp could say, read
//! from each agent's OWN files, and what writing one of its settings back costs.
//!
//! The window side is `chat_ui::agent_sheet`; this file has no window in it, so that what it reads and what it writes are tested
//! with throwaway folders. `CURSIO_MOCK_SHEET=a|b` is the switch of the mock: `a` is the read-and-open sheet (nothing is written), `b`
//! is the same sheet with controls that write the agent's file. Unset, nothing in the app changes.
//!
//! Rules this file keeps, because the sheet must never break them: a value that may be a secret (an `env` variable, a header, a
//! provider's options, an argument that looks like a flag) is never put into a `Facts`; a parse error is told by its line, never by the
//! text of the line; a file is written whole or not at all, through a symlink and not over it, with the mode it had.

use crate::vendors::{McpConfigShape, VendorId};
use serde_json::Value;
use std::path::{Path, PathBuf};

/// The two ways that are drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    /// A: reads the files and opens them; Cursio writes nothing.
    Read,
    /// B: the same sheet, and the few settings that the agent's file really takes are controls that write it back.
    Write,
}

/// The mock's switch.
pub fn mock_way() -> Option<Way> {
    match std::env::var("CURSIO_MOCK_SHEET").ok().as_deref() {
        Some("a") => Some(Way::Read),
        Some("b") => Some(Way::Write),
        _ => None,
    }
}

/// The label of the door (the pane menu's row, the offer of `/settings`, the footer's gear) for an agent that has a sheet in the mock.
pub fn door_label(vendor: VendorId) -> Option<&'static str> {
    mock_way()?;
    Some(match vendor {
        VendorId::Claude => "Claude Code settings",
        VendorId::Codex => "Codex settings",
        VendorId::Cursor => "Cursor Agent settings",
        VendorId::OpenCode => "OpenCode settings",
        VendorId::Pi => "pi settings",
        VendorId::Gemini => "Gemini CLI settings",
        VendorId::Dsh => "dsh settings",
        VendorId::Omp | VendorId::Grok => return None,
    })
}

/// How a settings file is written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    Json,
    /// JSON that its agent also reads with comments and trailing commas in it (OpenCode's `opencode.jsonc`).
    Jsonc,
    Toml,
}

impl Format {
    pub fn name(self) -> &'static str {
        match self {
            Format::Json => "JSON",
            Format::Jsonc => "JSONC",
            Format::Toml => "TOML",
        }
    }
}

/// What is on disk at the place of an agent's settings file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FileState {
    Found { bytes: u64, lines: usize, comments: bool },
    /// No file yet: the agent runs on its own defaults.
    Missing,
    /// There is something there that cannot be read as a settings file, in words with no text of the file in them.
    Unreadable(String),
}

#[derive(Clone, Debug)]
pub struct FileFact {
    pub path: PathBuf,
    pub format: Format,
    pub state: FileState,
    pub folder_exists: bool,
}

/// One choice of a setting: the value as the file writes it, the words it is shown as, and, when it asks for a second press, what
/// it means.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Choice {
    pub value: &'static str,
    pub label: &'static str,
    pub risk: Option<&'static str>,
}

const fn pick(value: &'static str, label: &'static str) -> Choice {
    Choice { value, label, risk: None }
}

const fn risky(value: &'static str, label: &'static str, risk: &'static str) -> Choice {
    Choice { value, label, risk: Some(risk) }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Choice(&'static [Choice]),
    Switch,
    Text,
    /// A sentence about the file that is not one value (how many rules are allowed): said, never a control.
    Fact,
}

/// A setting that a sheet could show, and in B change: where it is in the file and what it is made of.
#[derive(Clone, Copy, Debug)]
pub struct Def {
    pub id: &'static str,
    pub label: &'static str,
    pub about: &'static str,
    pub path: &'static [&'static str],
    pub kind: Kind,
}

#[derive(Clone, Debug)]
pub struct Setting {
    pub def: Def,
    /// What the file says, as text (`true` and `false` for a switch); none when the key is not there.
    pub value: Option<String>,
    /// For `Kind::Fact`: the sentence.
    pub said: Option<String>,
}

impl Setting {
    /// The words of the value in the sheet of A.
    pub fn shown(&self) -> String {
        if let Some(said) = &self.said {
            return said.clone();
        }
        let Some(value) = &self.value else { return "Not set".to_string() };
        match self.def.kind {
            Kind::Choice(choices) => choices.iter().find(|choice| choice.value == value).map_or_else(|| value.clone(), |choice| choice.label.to_string()),
            Kind::Switch => if value == "true" { "On" } else { "Off" }.to_string(),
            Kind::Text | Kind::Fact => value.clone(),
        }
    }
}

#[derive(Clone, Debug)]
pub struct ServerFact {
    pub name: String,
    /// The program and what it runs, or the host of a URL: never an environment value, a header, a path of a URL or an option.
    pub how: String,
    pub on: Option<bool>,
    /// It is Cursio's own entry (`cursio mcp install`).
    pub ours: bool,
    pub scope: &'static str,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RuleState {
    Read,
    /// The agent has the file in its list and does not read it here, and why.
    Skipped(&'static str),
}

#[derive(Clone, Debug)]
pub struct RuleFact {
    /// Where it is, as a person writes it: `CLAUDE.md`, `~/.claude/CLAUDE.md`.
    pub label: String,
    pub lines: usize,
    pub state: RuleState,
}

#[derive(Clone, Debug)]
pub struct Facts {
    pub vendor: VendorId,
    pub title: &'static str,
    pub folder: PathBuf,
    pub file: Option<FileFact>,
    pub settings: Vec<Setting>,
    pub servers: Vec<ServerFact>,
    /// The files that the servers were read from, as people write them.
    pub servers_from: Vec<String>,
    pub servers_note: Option<String>,
    pub rules: Vec<RuleFact>,
    /// What the agent reads for rules when nothing is there.
    pub rules_hint: &'static str,
    pub notes: Vec<String>,
    /// What is to be said of the file itself, under its size.
    pub file_notes: Vec<String>,
    /// The agent rewrites this file itself while it runs: B draws its rows as words.
    pub rewritten_by_agent: bool,
}

// ---- what each agent's file takes ---------------------------------------------------------------------------------------------------

const CLAUDE_MODES: &[Choice] = &[pick("default", "Ask"), pick("acceptEdits", "Accept edits"), pick("plan", "Plan")];
const CLAUDE: &[Def] = &[
    Def { id: "mode", label: "Permission mode", about: "How a new Thread starts: ask first, accept edits, or plan only", path: &["permissions", "defaultMode"], kind: Kind::Choice(CLAUDE_MODES) },
    Def { id: "think", label: "Always think", about: "Extended thinking on in every new Thread", path: &["alwaysThinkingEnabled"], kind: Kind::Switch },
    Def { id: "model", label: "Model", about: "What a new Thread starts with", path: &["model"], kind: Kind::Text },
    Def { id: "rules", label: "Permission rules", about: "The commands and files Claude Code may or may not use", path: &["permissions"], kind: Kind::Fact },
];

const CODEX_APPROVALS: &[Choice] = &[
    pick("untrusted", "Untrusted"),
    pick("on-request", "On request"),
    pick("on-failure", "On failure"),
    risky("never", "Never", "Codex will run every command without asking you."),
];
const CODEX_SANDBOXES: &[Choice] = &[
    pick("read-only", "Read only"),
    pick("workspace-write", "Workspace"),
    risky("danger-full-access", "Full access", "Codex may change any file on this computer, with no limit."),
];
const CODEX_EFFORTS: &[Choice] =
    &[pick("minimal", "Minimal"), pick("low", "Low"), pick("medium", "Medium"), pick("high", "High"), pick("xhigh", "Extra high")];
const CODEX: &[Def] = &[
    Def { id: "approval", label: "Approval", about: "When a new Thread asks before it runs a command", path: &["approval_policy"], kind: Kind::Choice(CODEX_APPROVALS) },
    Def { id: "sandbox", label: "Sandbox", about: "What a new Thread may change", path: &["sandbox_mode"], kind: Kind::Choice(CODEX_SANDBOXES) },
    Def { id: "network", label: "Network in the workspace sandbox", about: "Whether commands may reach the network", path: &["sandbox_workspace_write", "network_access"], kind: Kind::Switch },
    Def { id: "effort", label: "Reasoning", about: "How long a new Thread thinks", path: &["model_reasoning_effort"], kind: Kind::Choice(CODEX_EFFORTS) },
    Def { id: "model", label: "Model", about: "What a new Thread starts with", path: &["model"], kind: Kind::Text },
];

const PI_LEVELS: &[Choice] =
    &[pick("off", "Off"), pick("minimal", "Minimal"), pick("low", "Low"), pick("medium", "Medium"), pick("high", "High"), pick("xhigh", "Max")];
const PI_THEMES: &[Choice] = &[pick("dark", "Dark"), pick("light", "Light")];
const PI: &[Def] = &[
    Def { id: "level", label: "Thinking", about: "How much a new Thread reasons", path: &["defaultThinkingLevel"], kind: Kind::Choice(PI_LEVELS) },
    Def { id: "theme", label: "Theme", about: "The colours of pi's own screen", path: &["theme"], kind: Kind::Choice(PI_THEMES) },
    Def { id: "model", label: "Model", about: "What a new Thread starts with", path: &["defaultModel"], kind: Kind::Text },
];

const CURSOR_APPROVALS: &[Choice] = &[pick("allowlist", "Allow list"), risky("unrestricted", "Run everything", "Cursor Agent will run every command without asking you.")];
const CURSOR: &[Def] = &[
    Def { id: "approval", label: "Approval", about: "Which commands run without asking", path: &["approvalMode"], kind: Kind::Choice(CURSOR_APPROVALS) },
    Def { id: "vim", label: "Vim keys", about: "In Cursor Agent's own screen", path: &["editor", "vimMode"], kind: Kind::Switch },
    Def { id: "rules", label: "Permission rules", about: "The commands and files Cursor Agent may or may not use", path: &["permissions"], kind: Kind::Fact },
];

const OPENCODE_SHARES: &[Choice] = &[pick("manual", "Manual"), pick("auto", "Auto"), pick("disabled", "Off")];
const OPENCODE: &[Def] = &[
    Def { id: "model", label: "Model", about: "What a new Thread starts with", path: &["model"], kind: Kind::Text },
    Def { id: "small", label: "Small model", about: "For titles and other small jobs", path: &["small_model"], kind: Kind::Text },
    Def { id: "share", label: "Sharing", about: "Whether a conversation gets a public link", path: &["share"], kind: Kind::Choice(OPENCODE_SHARES) },
];

const GEMINI: &[Def] = &[Def { id: "theme", label: "Theme", about: "The colours of Gemini CLI's own screen", path: &["theme"], kind: Kind::Text }];

fn defs_of(vendor: VendorId) -> &'static [Def] {
    match vendor {
        VendorId::Claude => CLAUDE,
        VendorId::Codex => CODEX,
        VendorId::Pi => PI,
        VendorId::Cursor => CURSOR,
        VendorId::OpenCode => OPENCODE,
        VendorId::Gemini => GEMINI,
        VendorId::Omp | VendorId::Grok | VendorId::Dsh => &[],
    }
}

/// Where the agent's settings file is, and how it is written. OpenCode's is the `.jsonc` when there is one.
fn settings_file(vendor: VendorId, folder: &Path) -> Option<(PathBuf, Format)> {
    let json = |name: &str| Some((folder.join(name), Format::Json));
    match vendor {
        VendorId::Claude | VendorId::Pi | VendorId::Gemini => json("settings.json"),
        VendorId::Cursor => json("cli-config.json"),
        VendorId::Codex => Some((folder.join("config.toml"), Format::Toml)),
        VendorId::OpenCode => {
            let jsonc = folder.join("opencode.jsonc");
            Some((if jsonc.exists() { jsonc } else { folder.join("opencode.json") }, Format::Jsonc))
        }
        VendorId::Omp | VendorId::Grok | VendorId::Dsh => None,
    }
}

// ---- reading ------------------------------------------------------------------------------------------------------------------------

/// A path as a person writes it: `~` for the home folder.
pub fn tilde(path: &Path) -> String {
    match crate::procinfo::home().and_then(|home| path.strip_prefix(&home).ok().map(|rest| rest.to_path_buf())) {
        Some(rest) if rest.as_os_str().is_empty() => "~".to_string(),
        Some(rest) => format!("~/{}", rest.display()),
        None => path.display().to_string(),
    }
}

fn read_text(path: &Path) -> Result<String, std::io::ErrorKind> {
    match std::fs::metadata(path) {
        Ok(meta) if meta.is_file() && meta.len() <= 4 * 1024 * 1024 => std::fs::read_to_string(path).map_err(|error| error.kind()),
        Ok(_) => Err(std::io::ErrorKind::InvalidInput),
        Err(error) => Err(error.kind()),
    }
}

/// The line (1-based) of a byte offset.
fn line_at(text: &str, offset: usize) -> usize {
    text[..offset.min(text.len())].bytes().filter(|byte| *byte == b'\n').count() + 1
}

/// A settings file read as one JSON tree, whatever it is written in; and whether it has comments or trailing commas.
fn parse(text: &str, format: Format) -> Result<(Value, bool), String> {
    match format {
        Format::Json | Format::Jsonc => crate::mcp_setup::parse_lenient(text)
            .map(|(value, comments)| (value, comments))
            .map_err(|error| format!("Not valid JSON at line {}.", error.line())),
        Format::Toml => match toml::from_str::<toml::Table>(text) {
            Ok(table) => {
                let comments = text.lines().any(|line| line.contains('#'));
                Ok((serde_json::to_value(table).unwrap_or(Value::Null), comments))
            }
            Err(error) => {
                let line = error.span().map_or(1, |span| line_at(text, span.start));
                Err(format!("Not valid TOML at line {line}."))
            }
        },
    }
}

fn walk<'a>(root: &'a Value, path: &[&str]) -> Option<&'a Value> {
    path.iter().try_fold(root, |value, key| value.get(*key))
}

fn as_text(value: &Value) -> Option<String> {
    match value {
        Value::String(text) => Some(text.clone()),
        Value::Bool(flag) => Some(flag.to_string()),
        Value::Number(number) => Some(number.to_string()),
        _ => None,
    }
}

/// The program of a server and what it runs, or the host of its address. Never an option (`--api-key X`), an environment value, a
/// header or the rest of a URL: any of those may be a secret.
fn how_it_runs(entry: &Value) -> String {
    let base = |program: &str| Path::new(program).file_name().map_or_else(|| program.to_string(), |name| name.to_string_lossy().into_owned());
    let (program, args): (Option<String>, Vec<String>) = match entry.get("command") {
        Some(Value::String(program)) => (
            Some(program.clone()),
            entry.get("args").and_then(Value::as_array).map(|args| args.iter().filter_map(|arg| arg.as_str().map(str::to_string)).collect()).unwrap_or_default(),
        ),
        Some(Value::Array(words)) => {
            let mut words = words.iter().filter_map(|word| word.as_str().map(str::to_string));
            (words.next(), words.collect())
        }
        _ => (None, Vec::new()),
    };
    if let Some(program) = program {
        let package = args.iter().find(|arg| !arg.starts_with('-') && !arg.contains('=') && !arg.contains(' '));
        return match package {
            Some(package) => format!("{} {}", base(&program), package),
            None => base(&program),
        };
    }
    let address = entry.get("url").or_else(|| entry.get("serverUrl")).or_else(|| entry.get("httpUrl")).and_then(Value::as_str);
    match address {
        Some(url) => {
            let rest = url.split("://").nth(1).unwrap_or(url);
            rest.split(['/', '?', '#']).next().unwrap_or(rest).split('@').next_back().unwrap_or(rest).to_string()
        }
        None => "No command or address".to_string(),
    }
}

fn servers_of(root: &Value, shape: McpConfigShape, scope: &'static str, out: &mut Vec<ServerFact>) {
    let map = match shape {
        McpConfigShape::StandardMcpServers { top_key } => root.get(top_key),
        McpConfigShape::OpenCodeMcp | McpConfigShape::CodexToml => root.get(shape.top_key()),
    };
    let Some(map) = map.and_then(Value::as_object) else { return };
    for (name, entry) in map {
        out.push(ServerFact {
            name: name.clone(),
            how: how_it_runs(entry),
            on: entry.get("enabled").and_then(Value::as_bool),
            ours: name == "cursio",
            scope,
        });
    }
}

fn count_lines(path: &Path) -> Option<usize> {
    read_text(path).ok().map(|text| text.lines().count())
}

/// What an agent reads for rules in this folder, and in its own folder. Only what is there is listed.
fn rules_of(vendor: VendorId, folder: &Path, project: &Path) -> (Vec<RuleFact>, &'static str) {
    let mut out = Vec::new();
    let mut add = |label: String, path: &Path, state: RuleState| {
        if let Some(lines) = count_lines(path) {
            out.push(RuleFact { label, lines, state });
        }
    };
    let there = |rel: &str| project.join(rel).is_file();
    match vendor {
        VendorId::Claude => {
            let claude_here = there("CLAUDE.md") || there(".claude/CLAUDE.md") || there("CLAUDE.local.md");
            for rel in ["CLAUDE.md", ".claude/CLAUDE.md", "CLAUDE.local.md"] {
                add(rel.to_string(), &project.join(rel), RuleState::Read);
            }
            let state = if claude_here { RuleState::Skipped("Not read: a CLAUDE.md is here") } else { RuleState::Read };
            add("AGENTS.md".to_string(), &project.join("AGENTS.md"), state);
            add(tilde(&folder.join("CLAUDE.md")), &folder.join("CLAUDE.md"), RuleState::Read);
            (out, "No CLAUDE.md here. Claude Code reads CLAUDE.md, and AGENTS.md when there is no CLAUDE.md.")
        }
        VendorId::Codex => {
            for (base, label) in [(folder.to_path_buf(), true), (project.to_path_buf(), false)] {
                let name = |file: &str| if label { tilde(&base.join(file)) } else { file.to_string() };
                let over = base.join("AGENTS.override.md").is_file();
                add(name("AGENTS.override.md"), &base.join("AGENTS.override.md"), RuleState::Read);
                let state = if over { RuleState::Skipped("Not read: AGENTS.override.md comes first") } else { RuleState::Read };
                add(name("AGENTS.md"), &base.join("AGENTS.md"), state);
            }
            (out, "No AGENTS.md here. Codex reads AGENTS.md from your folder and from the project.")
        }
        VendorId::Cursor => {
            if let Ok(entries) = std::fs::read_dir(project.join(".cursor/rules")) {
                let mut files: Vec<_> = entries.flatten().map(|entry| entry.path()).filter(|path| path.extension().is_some_and(|ext| ext == "mdc" || ext == "md")).collect();
                files.sort();
                for path in files {
                    let name = path.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
                    add(format!(".cursor/rules/{name}"), &path, RuleState::Read);
                }
            }
            add("AGENTS.md".to_string(), &project.join("AGENTS.md"), RuleState::Read);
            (out, "No rules here. Cursor Agent reads .cursor/rules and AGENTS.md.")
        }
        VendorId::OpenCode => {
            let agents_here = there("AGENTS.md");
            add("AGENTS.md".to_string(), &project.join("AGENTS.md"), RuleState::Read);
            let state = if agents_here { RuleState::Skipped("Not read: AGENTS.md comes first") } else { RuleState::Read };
            add("CLAUDE.md".to_string(), &project.join("CLAUDE.md"), state);
            add(tilde(&folder.join("AGENTS.md")), &folder.join("AGENTS.md"), RuleState::Read);
            (out, "No AGENTS.md here. OpenCode reads AGENTS.md, and CLAUDE.md when there is none.")
        }
        VendorId::Pi => {
            add("AGENTS.md".to_string(), &project.join("AGENTS.md"), RuleState::Read);
            add("CLAUDE.md".to_string(), &project.join("CLAUDE.md"), RuleState::Read);
            add(".pi/SYSTEM.md".to_string(), &project.join(".pi/SYSTEM.md"), RuleState::Read);
            add(tilde(&folder.join("AGENTS.md")), &folder.join("AGENTS.md"), RuleState::Read);
            (out, "No AGENTS.md here. pi reads AGENTS.md or CLAUDE.md from the project and from its folder.")
        }
        VendorId::Gemini => {
            add("GEMINI.md".to_string(), &project.join("GEMINI.md"), RuleState::Read);
            add(tilde(&folder.join("GEMINI.md")), &folder.join("GEMINI.md"), RuleState::Read);
            (out, "No GEMINI.md here. Gemini CLI reads GEMINI.md from the project and from its folder.")
        }
        VendorId::Omp | VendorId::Grok | VendorId::Dsh => (out, "Cursio does not know which files dsh reads for rules."),
    }
}

/// Where an agent's MCP servers are listed, with the scope each list has.
fn server_files(vendor: VendorId, folder: &Path, home: &Path, project: &Path) -> Vec<(PathBuf, &'static str, McpConfigShape)> {
    let spec = vendor.spec();
    let Some(shape) = spec.mcp_shape else { return Vec::new() };
    let mut out = Vec::new();
    match vendor {
        VendorId::Claude => {
            out.push((home.join(".claude.json"), "you", shape));
            out.push((project.join(".mcp.json"), "project", shape));
        }
        VendorId::Codex => {
            out.push((folder.join("config.toml"), "you", shape));
            out.push((project.join(".codex/config.toml"), "project", shape));
        }
        VendorId::Cursor => {
            out.push((folder.join("mcp.json"), "you", shape));
            out.push((project.join(".cursor/mcp.json"), "project", shape));
        }
        VendorId::OpenCode => {
            if let Some((file, _)) = settings_file(vendor, folder) {
                out.push((file, "you", shape));
            }
            out.push((project.join("opencode.json"), "project", shape));
        }
        VendorId::Pi => out.push((folder.join("mcp.json"), "you", shape)),
        VendorId::Gemini => {
            out.push((folder.join("settings.json"), "you", shape));
            out.push((project.join(".gemini/settings.json"), "project", shape));
        }
        VendorId::Omp | VendorId::Grok | VendorId::Dsh => {}
    }
    out
}

impl Facts {
    /// Everything the sheet says, from the files of `vendor` in this folder. It reads and never writes.
    pub fn read(vendor: VendorId, project: &Path) -> Facts {
        let spec = vendor.spec();
        let home = crate::procinfo::home().unwrap_or_default();
        let folder = spec.current_home();
        let mut facts = Facts {
            vendor,
            title: spec.display_name,
            folder: folder.clone(),
            file: None,
            settings: Vec::new(),
            servers: Vec::new(),
            servers_from: Vec::new(),
            servers_note: None,
            rules: Vec::new(),
            rules_hint: "",
            notes: Vec::new(),
            file_notes: Vec::new(),
            rewritten_by_agent: vendor == VendorId::Cursor,
        };
        let mut root: Option<Value> = None;
        if let Some((path, format)) = settings_file(vendor, &folder) {
            let state = match read_text(&path) {
                Err(std::io::ErrorKind::NotFound) => FileState::Missing,
                Err(std::io::ErrorKind::InvalidInput) => FileState::Unreadable("It is not a plain file, or it is very large.".to_string()),
                Err(_) => FileState::Unreadable("Cursio may not read it.".to_string()),
                Ok(text) if text.trim().is_empty() => {
                    root = Some(Value::Object(Default::default()));
                    FileState::Found { bytes: text.len() as u64, lines: text.lines().count(), comments: false }
                }
                Ok(text) => match parse(&text, format) {
                    Ok((value, comments)) => {
                        root = Some(value);
                        FileState::Found { bytes: text.len() as u64, lines: text.lines().count(), comments }
                    }
                    Err(why) => FileState::Unreadable(why),
                },
            };
            facts.file = Some(FileFact { folder_exists: folder.is_dir(), path, format, state });
        } else {
            facts.file = None;
        }
        let empty = Value::Object(Default::default());
        let root_ref = root.as_ref().unwrap_or(&empty);
        for def in defs_of(vendor) {
            let readable = root.is_some() || matches!(facts.file.as_ref().map(|file| &file.state), Some(FileState::Missing));
            if !readable {
                continue;
            }
            let value = walk(root_ref, def.path).and_then(as_text);
            let said = match (def.kind, def.id) {
                (Kind::Fact, "rules") => {
                    let count = |key: &str| walk(root_ref, &["permissions", key]).and_then(Value::as_array).map_or(0, Vec::len);
                    let (allow, deny) = (count("allow"), count("deny"));
                    Some(if allow + deny == 0 { "None".to_string() } else { format!("{allow} allowed \u{b7} {deny} denied") })
                }
                _ => None,
            };
            facts.settings.push(Setting { def: *def, value, said });
        }
        if vendor == VendorId::Claude
            && let Some(env) = root_ref.get("env").and_then(Value::as_object)
            && !env.is_empty()
        {
            facts.file_notes.push(format!("{} environment variables are set here. Their values are not shown.", env.len()));
        }
        if vendor == VendorId::Pi {
            facts.notes.push("pi has no approval step: it runs a tool call without asking, so there is no setting for it here.".to_string());
        }
        // The servers: each list that is there, and a line for each that cannot be read.
        for (path, scope, shape) in server_files(vendor, &folder, &home, project) {
            let Ok(text) = read_text(&path) else { continue };
            let format = if shape == McpConfigShape::CodexToml { Format::Toml } else { Format::Jsonc };
            match parse(&text, format) {
                Ok((value, _)) => {
                    let before = facts.servers.len();
                    servers_of(&value, shape, scope, &mut facts.servers);
                    if vendor == VendorId::Claude && scope == "you" {
                        // Claude Code keeps a project's own servers in the same file, under the project's path.
                        if let Some(own) = value.get("projects").and_then(|projects| projects.get(project.to_string_lossy().as_ref())) {
                            servers_of(own, shape, "this project (private)", &mut facts.servers);
                        }
                    }
                    if facts.servers.len() > before || scope == "you" {
                        facts.servers_from.push(tilde(&path));
                    }
                }
                Err(why) => facts.servers_note = Some(format!("{}: {}", tilde(&path), why.to_lowercase())),
            }
        }
        let (rules, hint) = rules_of(vendor, &folder, project);
        facts.rules = rules;
        facts.rules_hint = hint;
        facts
    }

    /// Whether B may write this agent's settings, and if not, why.
    pub fn why_not_written(&self) -> Option<String> {
        let file = self.file.as_ref()?;
        if !file.folder_exists {
            return Some(format!("{} has no folder on this computer yet. Start it once and it makes one; Cursio does not.", self.title));
        }
        if self.rewritten_by_agent {
            return Some(format!("{} rewrites this file itself while it runs, with its caches and account details beside the settings. Cursio only reads it.", self.title));
        }
        match &file.state {
            FileState::Unreadable(_) => Some("The file cannot be read, so Cursio will not write to it.".to_string()),
            FileState::Found { comments: true, .. } if file.format != Format::Toml => {
                Some("This file has comments. Writing it from here would lose them, so Cursio leaves it to your editor.".to_string())
            }
            _ => None,
        }
    }
}

// ---- writing (B) --------------------------------------------------------------------------------------------------------------------

/// The indentation a JSON file is written with, so that a write changes the line it means to and no other.
fn indent_of(text: &str) -> Vec<u8> {
    text.lines()
        .find(|line| line.starts_with(' ') || line.starts_with('\t'))
        .map(|line| line.chars().take_while(|ch| *ch == ' ' || *ch == '\t').collect::<String>().into_bytes())
        .unwrap_or_else(|| b"  ".to_vec())
}

fn set_json(root: &mut Value, path: &[&str], value: Option<Value>) {
    let Some((last, parents)) = path.split_last() else { return };
    let mut at = root;
    for key in parents {
        if !at.is_object() {
            return;
        }
        if value.is_none() && at.get(*key).is_none() {
            return;
        }
        at = at.as_object_mut().unwrap().entry(key.to_string()).or_insert_with(|| Value::Object(Default::default()));
    }
    if let Some(map) = at.as_object_mut() {
        match value {
            Some(value) => {
                map.insert(last.to_string(), value);
            }
            None => {
                map.shift_remove(*last);
            }
        }
    }
}

fn set_toml(text: &str, path: &[&str], value: Option<&Value>) -> Result<String, String> {
    use toml_edit::{DocumentMut, Item, Table};
    let mut doc: DocumentMut = text.parse().map_err(|_| "The file is not valid TOML.".to_string())?;
    let Some((last, parents)) = path.split_last() else { return Ok(text.to_string()) };
    let mut table: &mut Table = doc.as_table_mut();
    for key in parents {
        if value.is_none() && !table.contains_key(key) {
            return Ok(text.to_string());
        }
        let item = table.entry(key).or_insert(Item::Table(Table::new()));
        let Some(next) = item.as_table_mut() else { return Err(format!("`{key}` is not a table in this file.")) };
        table = next;
    }
    match value {
        None => {
            table.remove(last);
        }
        Some(value) => {
            let new: toml_edit::Value = match value {
                Value::Bool(flag) => (*flag).into(),
                Value::String(text) => text.as_str().into(),
                Value::Number(number) => number.as_i64().unwrap_or(0).into(),
                _ => return Err("That value cannot be written to TOML.".to_string()),
            };
            // A value that is replaced keeps what stood before and after it on its line, the comment included.
            match table.get_mut(last).and_then(Item::as_value_mut) {
                Some(old) => {
                    let decor = old.decor().clone();
                    let mut new = new;
                    *new.decor_mut() = decor;
                    *old = new;
                }
                None => {
                    table.insert(last, Item::Value(new));
                }
            }
        }
    }
    Ok(doc.to_string())
}

/// What a write of one key came to: the file's new text, or why it was not written.
pub fn rewritten(text: &str, format: Format, path: &[&str], value: Option<&Value>) -> Result<String, String> {
    match format {
        Format::Toml => set_toml(text, path, value),
        Format::Json | Format::Jsonc => {
            let (mut root, comments) = if text.trim().is_empty() {
                (Value::Object(Default::default()), false)
            } else {
                crate::mcp_setup::parse_lenient(text).map_err(|error| format!("Not valid JSON at line {}.", error.line()))?
            };
            if comments {
                return Err("This file has comments. Cursio will not rewrite it.".to_string());
            }
            set_json(&mut root, path, value.cloned());
            let indent = indent_of(text);
            let mut out = Vec::new();
            let formatter = serde_json::ser::PrettyFormatter::with_indent(&indent);
            let mut serializer = serde_json::Serializer::with_formatter(&mut out, formatter);
            serde::Serialize::serialize(&root, &mut serializer).map_err(|error| error.to_string())?;
            let mut text_out = String::from_utf8(out).map_err(|error| error.to_string())?;
            if text.is_empty() || text.ends_with('\n') {
                text_out.push('\n');
            }
            Ok(text_out)
        }
    }
}

/// Writes one key of an agent's settings file and nothing else: whole or not at all, through a link and not over it, with the mode the
/// file had. `value` None takes the key out, so that the agent is on its own default for it again.
pub fn write_setting(file: &FileFact, path: &[&str], value: Option<&Value>) -> Result<(), String> {
    if !file.folder_exists {
        return Err("The agent's folder is not there yet, and Cursio does not make it.".to_string());
    }
    let target = std::fs::canonicalize(&file.path).unwrap_or_else(|_| file.path.clone());
    let text = match std::fs::read_to_string(&target) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(_) => return Err("The file cannot be read.".to_string()),
    };
    let next = rewritten(&text, file.format, path, value)?;
    if next == text {
        return Ok(());
    }
    let private = std::fs::metadata(&target).map(|meta| std::os::unix::fs::PermissionsExt::mode(&meta.permissions()) & 0o077 == 0).unwrap_or(false);
    crate::library::write_atomic(&target, next.as_bytes(), private)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> PathBuf {
        let path = std::env::temp_dir().join(format!("cursio-agent-sheet-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).unwrap();
        path
    }

    const CODEX_FILE: &str = "# My Codex settings\nmodel = \"gpt-5-codex\"\napproval_policy = \"on-request\"   # untrusted | on-failure | on-request | never\n\n[sandbox_workspace_write]\nnetwork_access = false\n\n[mcp_servers.docs]\ncommand = \"npx\"\nargs = [\"-y\", \"@acme/docs-mcp\", \"--token=abc\"]\n";

    #[test]
    fn a_toml_write_changes_the_one_value_and_keeps_every_comment_and_the_order() {
        let next = rewritten(CODEX_FILE, Format::Toml, &["approval_policy"], Some(&Value::String("never".into()))).unwrap();
        assert!(next.contains("approval_policy = \"never\"   # untrusted | on-failure | on-request | never"), "{next}");
        assert!(next.starts_with("# My Codex settings\n"), "{next}");
        let changed = CODEX_FILE.lines().zip(next.lines()).filter(|(a, b)| a != b).count();
        assert_eq!((changed, CODEX_FILE.lines().count(), next.lines().count()), (1, 10, 10), "{next}");
    }

    #[test]
    fn a_toml_key_that_is_new_goes_into_its_table_and_a_reset_takes_it_out_again() {
        let on = rewritten(CODEX_FILE, Format::Toml, &["sandbox_workspace_write", "network_access"], Some(&Value::Bool(true))).unwrap();
        assert!(on.contains("network_access = true"), "{on}");
        let new_table = rewritten("model = \"x\"\n", Format::Toml, &["sandbox_workspace_write", "network_access"], Some(&Value::Bool(true))).unwrap();
        assert!(new_table.contains("[sandbox_workspace_write]") && new_table.contains("network_access = true"), "{new_table}");
        let off = rewritten(&on, Format::Toml, &["approval_policy"], None).unwrap();
        assert!(!off.contains("approval_policy") && off.contains("# My Codex settings"), "{off}");
    }

    #[test]
    fn a_json_write_keeps_the_order_the_indent_and_the_keys_it_does_not_know() {
        let before = "{\n    \"env\": {\n        \"A\": \"1\"\n    },\n    \"model\": \"opus\",\n    \"hooks\": {\"x\": [1, 2]}\n}\n";
        let next = rewritten(before, Format::Json, &["permissions", "defaultMode"], Some(&Value::String("plan".into()))).unwrap();
        let root: Value = serde_json::from_str(&next).unwrap();
        assert_eq!(root["permissions"]["defaultMode"], "plan");
        assert_eq!(root["hooks"]["x"][1], 2);
        let keys: Vec<_> = root.as_object().unwrap().keys().cloned().collect();
        assert_eq!(keys, ["env", "model", "hooks", "permissions"], "an old key stays where it was and the new one comes last");
        assert!(next.contains("\n    \"model\": \"opus\""), "four spaces stay four spaces: {next}");
        assert!(next.ends_with("}\n"));
    }

    #[test]
    fn a_json_file_with_comments_or_a_trailing_comma_is_never_rewritten() {
        let jsonc = "{\n  // my model\n  \"model\": \"a/b\",\n}\n";
        let error = rewritten(jsonc, Format::Jsonc, &["model"], Some(&Value::String("c/d".into()))).unwrap_err();
        assert!(error.contains("comments"), "{error}");
    }

    #[test]
    fn a_file_that_cannot_be_parsed_is_told_by_its_line_and_never_by_its_text() {
        let home = folder("broken");
        let path = home.join("settings.json");
        std::fs::write(&path, "{\n  \"model\": \"opus\",\n  \"env\": { \"TOKEN\": sk-live-1234 }\n}\n").unwrap();
        let why = match parse(&std::fs::read_to_string(&path).unwrap(), Format::Json) {
            Err(why) => why,
            Ok(_) => panic!("it is not JSON"),
        };
        assert_eq!(why, "Not valid JSON at line 3.");
        assert!(!why.contains("sk-live"), "{why}");
        let toml = parse("model = \"x\"\napproval_policy = on request token=sk-live-9\n", Format::Toml).unwrap_err();
        assert_eq!(toml, "Not valid TOML at line 2.");
    }

    #[test]
    fn a_server_is_said_by_its_program_and_its_package_or_its_host_and_no_secret_gets_in() {
        let entries = serde_json::json!({
            "docs": {"command": "/usr/local/bin/npx", "args": ["-y", "@acme/docs-mcp", "--api-key", "sk-secret-1"], "env": {"TOKEN": "sk-secret-2"}},
            "web": {"type": "http", "url": "https://user:pw@mcp.example.com:8443/v1/mcp?key=sk-secret-3", "headers": {"Authorization": "Bearer sk-secret-4"}},
            "cursio": {"command": "/w/cursio", "args": ["mcp"]},
            "local": {"type": "local", "command": ["bun", "run", "x.ts"], "enabled": false},
        });
        let mut out = Vec::new();
        servers_of(&serde_json::json!({ "mcpServers": entries }), McpConfigShape::StandardMcpServers { top_key: "mcpServers" }, "you", &mut out);
        let said: Vec<(String, String)> = out.iter().map(|server| (server.name.clone(), server.how.clone())).collect();
        assert_eq!(
            said,
            [("docs".into(), "npx @acme/docs-mcp".into()), ("web".into(), "mcp.example.com:8443".into()), ("cursio".into(), "cursio mcp".into()), ("local".into(), "bun run".into())]
        );
        assert!(out[2].ours && out[3].on == Some(false));
        assert!(!format!("{out:?}").contains("sk-secret"), "{out:?}");
    }

    #[test]
    fn claude_reads_agents_md_only_where_there_is_no_claude_md() {
        let project = folder("claude-rules");
        let agent = folder("claude-home");
        std::fs::write(project.join("AGENTS.md"), "one\ntwo\n").unwrap();
        let (rules, _) = rules_of(VendorId::Claude, &agent, &project);
        assert_eq!(rules.len(), 1);
        assert_eq!((rules[0].label.as_str(), rules[0].lines, &rules[0].state), ("AGENTS.md", 2, &RuleState::Read));
        std::fs::write(project.join("CLAUDE.md"), "x\n").unwrap();
        let (rules, _) = rules_of(VendorId::Claude, &agent, &project);
        let agents = rules.iter().find(|rule| rule.label == "AGENTS.md").unwrap();
        assert!(matches!(agents.state, RuleState::Skipped(_)), "{rules:?}");
    }

    #[test]
    fn a_write_goes_through_a_link_and_keeps_the_mode_of_the_file() {
        use std::os::unix::fs::{PermissionsExt, symlink};
        let home = folder("link");
        let real = home.join("dotfiles-config.toml");
        std::fs::write(&real, CODEX_FILE).unwrap();
        std::fs::set_permissions(&real, std::fs::Permissions::from_mode(0o600)).unwrap();
        let link = home.join("config.toml");
        symlink(&real, &link).unwrap();
        let file = FileFact { path: link.clone(), format: Format::Toml, state: FileState::Missing, folder_exists: true };
        write_setting(&file, &["sandbox_mode"], Some(&Value::String("read-only".into()))).unwrap();
        assert!(std::fs::symlink_metadata(&link).unwrap().file_type().is_symlink(), "the link is still a link");
        assert!(std::fs::read_to_string(&real).unwrap().contains("sandbox_mode = \"read-only\""));
        assert_eq!(std::fs::metadata(&real).unwrap().permissions().mode() & 0o777, 0o600);
    }

    #[test]
    fn a_folder_that_the_agent_has_not_made_is_never_made_by_a_write() {
        let home = folder("nofolder");
        let missing = home.join(".codex");
        let file = FileFact { path: missing.join("config.toml"), format: Format::Toml, state: FileState::Missing, folder_exists: false };
        let error = write_setting(&file, &["sandbox_mode"], Some(&Value::String("read-only".into()))).unwrap_err();
        assert!(error.contains("not there yet"), "{error}");
        assert!(!missing.exists(), "no folder, no file");
        // and the same file in a folder that is there is made by the first change
        std::fs::create_dir_all(&missing).unwrap();
        let file = FileFact { folder_exists: true, ..file };
        write_setting(&file, &["sandbox_mode"], Some(&Value::String("read-only".into()))).unwrap();
        assert_eq!(std::fs::read_to_string(missing.join("config.toml")).unwrap(), "sandbox_mode = \"read-only\"\n");
    }
}
