//! Vendor specification for omp (Oh My Pi).

use std::path::{Path, PathBuf};
use std::time::SystemTime;

use serde_json::Value;

use super::{McpConfigShape, SessionFold, VendorId, VendorSessionStore, VendorSpec};
use crate::sessions::{
    ByModel, HEAD, Homes, LIVE, Past, Product, Reach, Usage, add_part, asked, count, head_lines, last_words,
    model_named, parts_of, title_of, within,
};

pub struct OmpSessions;
pub static SESSIONS: OmpSessions = OmpSessions;

pub const SPEC: VendorSpec = VendorSpec {
    id: VendorId::Omp,
    key: "omp",
    display_name: "omp",
    chip_label: "omp",
    tui_binary: "omp",
    binaries: &["omp"],
    aliases: &["oh-my-pi", "oh my pi"],
    default_acp_command: Some("omp acp"),
    starts_as_thread: true,
    requires_base_binary_on_path: false,
    initial_prompt_flag: Some(""),
    config_env_var: Some("PI_CODING_AGENT_DIR"),
    config_env_vars: &["OMP_CODING_AGENT_DIR", "PI_CODING_AGENT_DIR"],
    default_home_rel: ".omp/agent",
    keeps_local_session_files: true,
    link_keeps_address: false,
    elicit_other_suffix: Some("__other"),
    logo: "cursio/logo-omp.svg",
    mcp_config_rel: Some("mcp.json"),
    mcp_config_alt_rels: &[],
    mcp_config_in_home_root: false,
    mcp_shape: Some(McpConfigShape::StandardMcpServers { top_key: "mcpServers" }),
    mcp_entry_has_type: true,
    mcp_remote_url_key: "url",
    mcp_cli_setup: None,
    mcp_project_discovery_rels: &[".omp/mcp.json"],
    mcp_home_discovery_rels: &[".omp/agent/mcp.json", ".omp/mcp.json"],
    mcp_has_embedded_projects_table: false,
    skills_subdir: Some("skills"),
    no_skills_reason: None,
    parent_dir_marks_presence: true,
    can_take_session_start_hint: false,
    prompt_folders: &[],
    hooks: None,
    sessions: Some(&SESSIONS),
};

impl VendorSessionStore for OmpSessions {
    fn home_in<'a>(&self, homes: &'a Homes) -> &'a Path {
        &homes.omp
    }

    fn profile_sessions_dir(&self, dir: &Path) -> PathBuf {
        dir.join("sessions")
    }

    fn session_exists(&self, home: &Path, session_id: &str) -> bool {
        omp_session_exists(home, session_id)
    }

    fn sessions(&self, roots: &[PathBuf], home: &Path, now: SystemTime, going: bool, reach: Reach<'_>) -> Vec<Past> {
        omp_sessions(Product::Omp, roots, home, now, going, reach)
    }

    fn new_fold(&self) -> Box<dyn SessionFold> {
        Box::new(OmpFold::default())
    }

    fn handoff_line(&self, line: &Value, into: &mut crate::handoff::Builder) {
        omp_handoff_line(line, into);
    }
}

/// Where omp keeps its things: in the folder `PI_CODING_AGENT_DIR` names, or
/// `agent` in the one `PI_CONFIG_DIR` names (`.omp`) in the home folder.
pub fn omp_folder() -> PathBuf {
    let given = |variable: &str| std::env::var_os(variable).filter(|path| !path.is_empty());
    omp_folder_in(&crate::procinfo::home().unwrap_or_default(), given("PI_CODING_AGENT_DIR"), given("PI_CONFIG_DIR"))
}

pub fn omp_folder_in(home: &Path, agent_dir: Option<std::ffi::OsString>, config_dir: Option<std::ffi::OsString>) -> PathBuf {
    match agent_dir {
        Some(dir) => PathBuf::from(dir),
        None => home.join(config_dir.map_or_else(|| PathBuf::from(".omp"), PathBuf::from)).join("agent"),
    }
}

/// Whether `session_id` exists under `home/sessions/*/*<session_id>*.jsonl` (returns `true` if `sessions/` is absent or empty).
pub(crate) fn omp_session_exists(home: &Path, session_id: &str) -> bool {
    let base = home.join("sessions");
    if !base.is_dir() {
        return true;
    }
    let Ok(entries) = std::fs::read_dir(&base) else {
        return true;
    };
    let mut any_files = false;
    for entry in entries.flatten() {
        let dir = entry.path();
        if !dir.is_dir() {
            continue;
        }
        let Ok(files) = std::fs::read_dir(&dir) else {
            continue;
        };
        for f in files.flatten() {
            let p = f.path();
            if p.extension().and_then(|e| e.to_str()) == Some("jsonl") {
                any_files = true;
                if p.file_name()
                    .and_then(|n| n.to_str())
                    .is_some_and(|n| n.contains(session_id))
                {
                    return true;
                }
            }
        }
    }
    !any_files
}

/// The name omp and pi give the folder that keeps the sessions of a folder: its path
/// without the slash it begins with, the slashes (and colons) as dashes, and
/// two dashes on each side (verified in a real Pi 0.73.1 run: `--private-tmp-pi-probe-work--`).
pub fn project_folder(root: &Path) -> String {
    let path = root.to_string_lossy();
    let path: String =
        path.trim_start_matches('/').chars().map(|c| if matches!(c, '/' | '\\' | ':') { '-' } else { c }).collect();
    format!("--{path}--")
}

/// The sessions of omp, or of pi, of a project that are not being written to. Both keep
/// each one as `<time>_<id>.jsonl` in `sessions/<project_folder>/` (verified in Pi 0.73.1:
/// `2026-10-18T17-06-02-445Z_01a14ffa-3e4a-75ce-9d6b-8ee87c471914.jsonl`). omp writes its
/// own `title` record on the first line and `session` on the second; pi begins with `session`
/// (`version: 3`, `id`, `timestamp`, `cwd`) on the first line and has no `title` line.
pub(crate) fn omp_sessions(product: Product, roots: &[PathBuf], home: &Path, now: SystemTime, going: bool, reach: Reach<'_>) -> Vec<Past> {
    let Ok(folders) = std::fs::read_dir(home.join("sessions")) else {
        return Vec::new();
    };
    let own: Vec<String> = roots.iter().map(|root| project_folder(root)).collect();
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
            .filter(|entry| entry.path().file_stem().and_then(|stem| stem.to_str()).is_some_and(|stem| reach.names(stem, &['_'])))
            .filter_map(|entry| Some((entry.metadata().ok()?.modified().ok()?, entry.path())))
            .collect();
        files.sort_by_key(|file| std::cmp::Reverse(file.0));
        for (at, path) in files.into_iter().take_while(|(at, _)| reach.takes(*at)).take(reach.files) {
            // Being written to: that session is going on.
            if !going && now.duration_since(at).is_ok_and(|ago| ago < LIVE) {
                continue;
            }
            let Some(head) = omp_head_to(&path, product, reach.head()) else { continue };
            let (Some(id), Some(cwd), Some(title)) = (head.id, head.cwd, head.title) else { continue };
            if !within(roots, &cwd) {
                continue;
            }
            found.push(Past { product, id, title, cwd, at, file: Some(path), archived: false, named: false });
        }
    }
    found
}

/// What the first lines of a session of omp or pi say: its id and where it was, and
/// a title: the name it was given, else the one omp wrote for it, else what was asked first.
pub(crate) struct OmpHead {
    pub(crate) id: Option<String>,
    pub(crate) cwd: Option<PathBuf>,
    pub(crate) title: Option<String>,
}

/// What is verified of pi from a real Pi 0.73.1 session (`src/sessions/pi_0.73.1_real_session.jsonl`) and from
/// `@mariozechner/pi-coding-agent`'s `docs/session.md`: each line is a JSON record with a `type`; the header is the
/// `session` record on line 1 (`version: 3`, `id`, `timestamp`, `cwd`; omp's is on line 2 after its own `title` record);
/// followed by `model_change`, `thinking_level_change`, and `message` records (`message.role` `"user"` or `"assistant"`
/// with `content: [{"type": "text", "text": "..."}]`); pi has no `title` record, so its title comes from the first user
/// `message` unless a `session_info` record (`{"type": "session_info", "id": ..., "name": "..."}`, documented in `session.md`)
/// gives a display name, the last non-empty one winning. Still not seen in a real Pi session file: `thinking` blocks in
/// assistant content, `compaction` / `branch_summary` records, and tree branches (`parentId` forks).
pub(crate) fn omp_head(path: &Path, product: Product) -> Option<OmpHead> {
    omp_head_to(path, product, HEAD)
}

/// The same, reading no more than `limit` bytes of the file.
pub(crate) fn omp_head_to(path: &Path, product: Product, limit: u64) -> Option<OmpHead> {
    let mut head = OmpHead { id: None, cwd: None, title: None };
    let mut asked_first = None;
    let mut named = None;
    for line in head_lines(path, limit)? {
        // What is wanted is known but for a name, which a record of its own can still give later in the file: it is
        // looked for by its word, before a line is read as a record.
        if head.id.is_some() && head.cwd.is_some() && (head.title.is_some() || asked_first.is_some()) {
            if product != Product::Pi {
                break;
            }
            if !line.contains("\"session_info\"") {
                continue;
            }
        }
        let Ok(report) = serde_json::from_str::<Value>(&line) else { continue };
        match report.get("type").and_then(Value::as_str) {
            Some("title") => {
                head.title = report.get("title").and_then(Value::as_str).and_then(title_of);
            }
            Some("session") => {
                head.id = report.get("id").and_then(Value::as_str).map(str::to_string);
                head.cwd = report.get("cwd").and_then(Value::as_str).filter(|cwd| cwd.starts_with('/')).map(PathBuf::from);
            }
            Some("session_info") if product == Product::Pi => {
                named = report.get("name").and_then(Value::as_str).and_then(title_of);
            }
            Some("message") if asked_first.is_none() => {
                let message = report.get("message");
                if message.and_then(|message| message.get("role")).and_then(Value::as_str) == Some("user") {
                    asked_first = message.and_then(|message| message.get("content")).and_then(asked);
                }
            }
            _ => {}
        }
    }
    head.title = named.or(head.title).or(asked_first);
    Some(head)
}

/// omp and pi say what each assistant message used in `message.usage` (`input`, `output`, `cacheRead`, `cacheWrite`;
/// verified in a real Pi 0.73.1 session in `src/sessions/pi_0.73.1_real_session.jsonl`).
#[derive(Default)]
pub(crate) struct OmpFold {
    all: Usage,
    any: bool,
    /// What each model used, by the name the messages say (none: the messages that say none).
    parts: Vec<ByModel>,
    said: Option<String>,
}

impl SessionFold for OmpFold {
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
        let used = Usage {
            fresh: count(usage, "input").saturating_add(count(usage, "cacheWrite")),
            out: count(usage, "output"),
            cached: count(usage, "cacheRead"),
        };
        self.all.add(used);
        let model = message.get("model").and_then(Value::as_str).and_then(model_named).map(str::to_string);
        add_part(&mut self.parts, model, used);
        if let Some(words) = message.get("content").and_then(last_words) {
            self.said = Some(words);
        }
    }

    fn done(self: Box<Self>) -> (Option<Usage>, Vec<ByModel>, Option<String>) {
        let models = parts_of(self.parts.into_iter().map(|part| (part.model, part.usage)));
        (self.any.then_some(self.all), models, self.said)
    }
}

pub(crate) fn omp_handoff_line(line: &Value, into: &mut crate::handoff::Builder) {
    let kind = line.get("type").and_then(Value::as_str).unwrap_or_default();
    if kind != "message" {
        return;
    }
    let message = line.get("message").unwrap_or(&Value::Null);
    match message.get("role").and_then(Value::as_str) {
        Some("user") => {
            let said = crate::handoff::words_of(message.get("content").unwrap_or(&Value::Null));
            if !said.trim().is_empty() && !crate::handoff::is_added(&said) {
                into.asked(&said);
            }
        }
        Some("assistant") => {
            let parts = message.get("content").and_then(Value::as_array).cloned().unwrap_or_default();
            for part in &parts {
                match part.get("type").and_then(Value::as_str) {
                    Some("text") => into.said(part.get("text").and_then(Value::as_str).unwrap_or_default()),
                    Some("toolCall") => {
                        let name = part.get("name").and_then(Value::as_str).unwrap_or_default().to_ascii_lowercase();
                        let arguments = part.get("arguments").unwrap_or(&Value::Null);
                        if matches!(name.as_str(), "edit" | "write" | "ast_edit")
                            && let Some(path) = ["path", "file_path", "file"]
                                .iter()
                                .find_map(|key| arguments.get(*key).and_then(Value::as_str))
                        {
                            into.edited(path);
                        }
                    }
                    _ => {}
                }
            }
        }
        _ => {}
    }
}
