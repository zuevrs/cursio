//! Owner settings only. ACP observations never enter these records. A check
//! inspects local metadata or URL syntax, never a service or an account.
use super::{Fault, record::Assistant, store::Store};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

// Policy belongs to the local operator. It does not travel in a bot package.
pub const NO_LAUNCH_TOOLS: &str = "launch:none";
pub const NO_SERVERS: &str = "launch:no-servers";

pub fn valid_block(key: &str) -> bool {
    let part = |s: &str| !s.is_empty() && s.len() <= 128 && s.chars().all(|c| c.is_alphanumeric() || "_.:-".contains(c));
    if matches!(key, NO_LAUNCH_TOOLS | NO_SERVERS) { return true }
    if let Some(name) = key.strip_prefix('/') { return part(name) }
    if let Some((server, name)) = key.split_once(" · ") { return part(server) && part(name) }
    key.strip_prefix("mcp__").is_some_and(|raw| raw.len() <= 257 && !raw.contains("__")
        && raw.match_indices('_').any(|(at, _)| part(&raw[..at]) && part(&raw[at + 1..])))
}

/// Both the window and headless ACP read the same owner-bound policy on every launch.
pub fn read_blocks(root: &Path, id: &str) -> Result<(BTreeSet<String>, u64), ()> {
    if !crate::agents::valid_assistant_id(id) || root.is_symlink() {
        return Err(());
    }
    let file = root.join(format!("{id}.blocked"));
    match std::fs::symlink_metadata(&file) {
        Ok(meta) if meta.is_file() => {}
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Ok((BTreeSet::new(), 0)),
        _ => return Err(()),
    }
    let text = std::fs::read_to_string(file).map_err(|_| ())?;
    let (header, body) = text.split_once('\n').ok_or(())?;
    if !text.ends_with('\n') {
        return Err(());
    }
    let (revision, count) = if header == "v1" {
        (0, None)
    } else {
        let (owner, version) = header.strip_prefix("v2 ").and_then(|line| line.split_once(' ')).ok_or(())?;
        if owner != id {
            return Err(());
        }
        let (version, count) = version.split_once(' ').ok_or(())?;
        (version.parse::<u64>().map_err(|_| ())?, Some(count.parse::<usize>().map_err(|_| ())?))
    };
    let mut keys = BTreeSet::new();
    for key in body.lines() {
        if !valid_block(key) || !keys.insert(key.to_owned()) {
            return Err(());
        }
    }
    if count.is_some_and(|count| count != keys.len() || revision == 0) {
        return Err(());
    }
    Ok((keys, revision))
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Connectors {
    pub inherit_host_mcp_servers: bool,
    pub host_mcp_allowlist: Vec<String>,
    pub servers: Vec<BotMcpServer>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BotMcpServer {
    pub id: String,
    pub name: String,
    pub transport: Transport,
    #[serde(default)]
    pub enabled: bool,
    #[serde(default)]
    pub env_var_names: Vec<String>,
    #[serde(default)]
    pub last_check: Option<McpCheckStatus>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Transport {
    Stdio { command: String, #[serde(default)] args: Vec<String> },
    StreamableHttp { url: String },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum McpCheckStatus { CommandFound, CommandMissing, ValidUrl }

#[derive(Clone)]
pub enum Change {
    Add(BotMcpServer),
    Edit(BotMcpServer),
    Remove(String),
    Enable(String, bool),
    Check(String),
    Inherit(bool),
    Host(String, bool),
}

fn invalid() -> Fault {
    Fault::Text(tr!("Check the server name, command or URL. Use variable names only.").into())
}

fn public_word(word: &str) -> bool {
    !word.is_empty() && word.len() <= 512 && !word.chars().any(|c| c.is_control() || c.is_whitespace())
        && !word.contains(['=', '?', '#', '%', '&', '|', '$', ';', '"', '\'', '<', '>'])
        && crate::assistant_grants::scrub::text(word) == word
        && word.split(['/', '\\', ':', '@']).all(|part| {
            let lower = part.to_ascii_lowercase();
            !["sk-", "ghp_", "github_pat_", "xox", "akia", "bearer", "eyj"].iter().any(|p| lower.starts_with(p))
                && !part.split(['-', '_', '.']).any(|s| s.len() >= 24 && s.bytes().all(|b| b.is_ascii_alphanumeric()))
        })
}

fn label(name: &str) -> bool {
    name.len() <= 80 && public_word(name) && name.chars().all(|c| c.is_alphanumeric() || matches!(c, '-' | '_' | '.'))
}

fn endpoint(url: &str) -> bool {
    let Some(rest) = url.strip_prefix("https://").or_else(|| url.strip_prefix("http://")) else { return false };
    if !public_word(url) || rest.contains(['@', '\\']) { return false }
    let (authority, path) = rest.split_once('/').unwrap_or((rest, ""));
    if !path.bytes().all(|b| b.is_ascii_alphanumeric() || b"/-._~".contains(&b)) { return false }
    if authority.starts_with('[') { return authority.parse::<std::net::SocketAddr>().is_ok()
        || authority.strip_suffix(']').is_some_and(|s| s[1..].parse::<std::net::Ipv6Addr>().is_ok()) }
    let host = match authority.split_once(':') {
        Some((host, port)) if port.parse::<u16>().is_ok_and(|p| p > 0) => host,
        Some(_) => return false,
        None => authority,
    };
    host.len() <= 253 && host.split('.').all(|part| !part.is_empty() && part.len() <= 63
        && !part.starts_with('-') && !part.ends_with('-') && part.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-'))
}

fn argument(arg: &str) -> bool {
    let key = arg.to_ascii_lowercase().replace(['-', '_'], "");
    public_word(arg) && !arg.contains("://") && !matches!(key.as_str(), "key" | "h" | "env" | "pwd" | "bearer" | "user")
        && !["token", "apikey", "password", "secret", "auth", "cookie", "header", "credential", "passwd"]
        .iter().any(|name| key.contains(name))
        && arg.chars().all(|c| c.is_alphanumeric() || "-_./@:\\".contains(c))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source { BuiltIn, Host, Bot }

/// Only validated public names and fixed categories cross into the Thread.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Diagnostic {
    Syntax,
    MissingEnv(String),
    InvalidEnv(String),
    Collision(Source),
    LaunchFailed,
    NeedsAuth,
    PendingRestart,
    Reported,
    Succeeded,
}

impl Diagnostic {
    pub fn words(&self) -> String {
        match self {
            Self::Syntax => tr!("Invalid").into(),
            Self::MissingEnv(key) => format!("{} · {key}", tr!("Missing")),
            Self::InvalidEnv(key) => format!("{} · {key}", tr!("Invalid")),
            Self::Collision(source) => {
                let winner = match source {
                    Source::BuiltIn => tr!("Built-in"),
                    Source::Host => tr!("Library"),
                    Source::Bot => tr!("Assistant"),
                };
                tr_f!("Already used by {commands}", commands = winner)
            }
            Self::LaunchFailed => tr!("The server could not be reached").into(),
            Self::NeedsAuth => tr!("Needs sign-in").into(),
            Self::PendingRestart => tr!("Saved for the next assistant launch").into(),
            Self::Reported => tr!("Reported by Thread").into(),
            Self::Succeeded => tr!("Done").into(),
        }
    }

    pub(crate) fn skip_note(&self, name: &str) -> String {
        let name = if label(name) { name } else { "MCP" };
        format!("{} · {name} · {} · {}", tr!("MCP server"), self.words(), tr!("Skipped"))
    }

    /// The engine also emits a fixed rejection note after an attempted launch.
    /// Ignore arbitrary provider text and never attribute a collision to the winner.
    pub fn from_note(text: &str) -> Option<(&str, Self)> {
        if let Some(name) = text.strip_prefix("MCP server ").and_then(|s| s.strip_suffix(" could not start and was left out.")) {
            return label(name).then_some((name, Self::LaunchFailed))
        }
        let mut parts = text.split(" · ");
        if parts.next()? != tr!("MCP server") { return None }
        let name = parts.next()?;
        if !label(name) { return None }
        let status = parts.next()?;
        let field = parts.next()?;
        let issue = if field == tr!("Skipped") {
            if status == tr!("Invalid") { Self::Syntax }
            else if status == tr!("The server could not be reached") { Self::LaunchFailed }
            else if status == tr!("Needs sign-in") { Self::NeedsAuth }
            else { return None }
        } else if variable(field) && parts.next()? == tr!("Skipped") {
            if status == tr!("Missing") { Self::MissingEnv(field.into()) }
            else if status == tr!("Invalid") { Self::InvalidEnv(field.into()) }
            else { return None }
        } else { return None };
        parts.next().is_none().then_some((name, issue))
    }

    /// Discard provider text immediately, including any echoed credentials.
    pub fn failure(message: &str) -> Self {
        let lower = message.to_ascii_lowercase();
        if ["unauthorized", "authentication required", "invalid token", "invalid_token", "needs sign-in", "http 401", "status: 401"]
            .iter().any(|marker| lower.contains(marker)) {
            Self::NeedsAuth
        } else {
            Self::LaunchFailed
        }
    }
}

fn variable(key: &str) -> bool {
    !key.is_empty() && key.len() <= 80 && !key.as_bytes()[0].is_ascii_digit()
        && key.bytes().all(|c| c.is_ascii_uppercase() || c == b'_' || c.is_ascii_digit())
}

impl BotMcpServer {
    /// References remain strings on disk so legacy same-name entries round-trip.
    fn bindings(&self) -> Result<Vec<(&str, &str)>, Diagnostic> {
        let http = matches!(self.transport, Transport::StreamableHttp { .. });
        let mut names = BTreeSet::new();
        if self.env_var_names.len() > 32 { return Err(Diagnostic::Syntax) }
        self.env_var_names.iter().map(|entry| {
            let (name, key) = match entry.split_once('=') {
                Some(pair) if http => pair,
                Some(_) => return Err(Diagnostic::Syntax),
                None => (entry.as_str(), entry.as_str()),
            };
            // Deliberately limit field names to public identifiers. Never accept a raw header line.
            if !variable(key) || name.is_empty() || name.len() > 80 || (entry.contains('=') && !public_word(name))
                || !name.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
                || !names.insert(name.to_ascii_lowercase()) {
                return Err(Diagnostic::Syntax)
            }
            Ok((name, key))
        }).collect()
    }

    pub(crate) fn resolve(&self, env: &impl Fn(&str) -> Option<String>) -> Result<Vec<(String, String)>, Diagnostic> {
        if let Transport::StreamableHttp { url } = &self.transport
            && (!endpoint(url) || !secure_endpoint(url)) { return Err(Diagnostic::Syntax) }
        self.bindings()?.into_iter().map(|(name, key)| {
            let value = env(key).filter(|v| !v.is_empty()).ok_or_else(|| Diagnostic::MissingEnv(key.into()))?;
            if value.contains('\0') || (matches!(self.transport, Transport::StreamableHttp { .. })
                && (value.trim().is_empty() || !value.bytes().all(|b| (32..=126).contains(&b)))) {
                return Err(Diagnostic::InvalidEnv(key.into()))
            }
            Ok((name.to_owned(), value))
        }).collect()
    }

    pub fn preflight(&self) -> Option<Diagnostic> {
        self.resolve(&|key| std::env::var(key).ok()).err()
    }

    fn valid(&self) -> bool {
        label(&self.id) && label(&self.name) && self.bindings().is_ok()
            && match &self.transport {
                Transport::Stdio { command, args } => argument(command) && !command.starts_with(['-', '@'])
                    && !command.replace('\\', "/").starts_with("//") && args.len() <= 32 && args.iter().all(|a| argument(a)),
                Transport::StreamableHttp { url } => endpoint(url),
            }
    }
}

/// Bot settings have already checked the complete URL for credentials and unsafe components.
/// Only a loopback service may receive headers over cleartext.
fn secure_endpoint(url: &str) -> bool {
    if url.starts_with("https://") {
        return true;
    }
    let Some(rest) = url.strip_prefix("http://") else { return false };
    let authority = rest.split('/').next().unwrap_or_default();
    let host = if let Some(ip) = authority.strip_prefix('[') {
        ip.split(']').next().unwrap_or_default()
    } else {
        authority.split(':').next().unwrap_or_default()
    };
    host.eq_ignore_ascii_case("localhost") || host.parse::<std::net::IpAddr>().is_ok_and(|ip| ip.is_loopback())
}

impl Connectors {
    /// Reserve an allowed host name even during an outage. A different account
    /// must never silently take over its tools. Revoking the permission frees it.
    pub fn winner(&self, name: &str) -> Option<Source> {
        if name.eq_ignore_ascii_case(crate::mcp_setup::NAME) { return Some(Source::BuiltIn) }
        if self.inherit_host_mcp_servers && self.host_mcp_allowlist.iter().any(|s| s.eq_ignore_ascii_case(name)) {
            return Some(Source::Host)
        }
        self.servers.iter().any(|s| s.enabled && s.name.eq_ignore_ascii_case(name)).then_some(Source::Bot)
    }

    pub fn collision(&self, name: &str, source: Source) -> Option<Diagnostic> {
        self.winner(name).filter(|winner| *winner != source && *winner != Source::Bot).map(Diagnostic::Collision)
    }

    /// Local checks are metadata. Only changes to what the agent receives
    /// should mark a running Thread as waiting for its next launch.
    pub fn pending_since(&self, before: &Self) -> BTreeSet<String> {
        let mut pending = BTreeSet::new();
        for server in &self.servers {
            let old = before.servers.iter().find(|old| old.id == server.id);
            if (server.enabled || old.is_some_and(|s| s.enabled))
                && (old.is_none_or(|s| s.name != server.name || s.enabled != server.enabled
                    || s.transport != server.transport || s.env_var_names != server.env_var_names)
                    || self.winner(&server.name) != before.winner(&server.name)) {
                pending.insert(server.name.clone());
            }
        }
        for name in &self.host_mcp_allowlist {
            if self.allows_host(name) && !before.allows_host(name) { pending.insert(name.clone()); }
        }
        pending
    }

    pub fn reported_count(&self, reported: &[String]) -> usize {
        let mut names = BTreeSet::new();
        for name in reported {
            let matches = match self.winner(name) {
                Some(Source::Host) => self.allows_host(name),
                Some(Source::Bot) => self.servers.iter().any(|s| s.enabled && s.name == *name),
                _ => false,
            };
            if matches { names.insert(name.to_ascii_lowercase()); }
        }
        names.len()
    }

    /// Quarantine damaged rows for this launch only. Never repair the saved
    /// settings implicitly or treat an unreadable policy as Library permission.
    pub(crate) fn for_launch(one: &Assistant, notes: &mut Vec<String>) -> Option<Self> {
        if let Ok(settings) = one.bot_settings() { return Some(settings.connectors) }
        let mut checked = one.clone();
        let rows = checked.other.get_mut("connectors")?.get_mut("servers")?.as_array_mut()?;
        if rows.len() > 32 { return None }
        rows.retain(|row| {
            if serde_json::from_value::<BotMcpServer>(row.clone()).is_ok_and(|s| s.valid()) { return true }
            let name = row.get("name").and_then(|v| v.as_str()).filter(|name| label(name)).unwrap_or("MCP");
            notes.push(Diagnostic::Syntax.skip_note(name));
            false
        });
        let mut config = checked.bot_settings().ok()?.connectors;
        // Retain host name reservations while withholding the damaged file's host grants.
        if config.inherit_host_mcp_servers {
            config.servers.retain(|s| !config.host_mcp_allowlist.iter().any(|name| s.name.eq_ignore_ascii_case(name)));
            config.inherit_host_mcp_servers = false;
        }
        Some(config)
    }

    pub fn allows_host(&self, id: &str) -> bool {
        self.inherit_host_mcp_servers && self.host_mcp_allowlist.iter().any(|entry| entry == id)
    }

    pub fn validate(&self) -> Result<(), Fault> {
        if self.servers.len() > 32 || self.host_mcp_allowlist.len() > 64
            || self.host_mcp_allowlist.iter().enumerate().any(|(i, name)| !label(name)
                || self.host_mcp_allowlist[..i].iter().any(|old| old.eq_ignore_ascii_case(name)))
            || self.servers.iter().enumerate().any(|(i, s)| !s.valid() || self.servers[..i].iter()
                .any(|old| old.id == s.id || old.name.eq_ignore_ascii_case(&s.name))) { return Err(invalid()) }
        Ok(())
    }

    fn server(&mut self, id: &str) -> Result<&mut BotMcpServer, Fault> {
        self.servers.iter_mut().find(|s| s.id == id).ok_or_else(invalid)
    }

    pub fn changed(mut self, action: Change, search: &[PathBuf]) -> Result<Self, Fault> {
        self.validate()?;
        match action {
            Change::Inherit(on) => {
                self.inherit_host_mcp_servers = on;
                if !on { self.host_mcp_allowlist.clear(); }
            }
            Change::Host(id, on) => {
                if !self.inherit_host_mcp_servers { return Err(invalid()) }
                self.host_mcp_allowlist.retain(|name| name != &id);
                if on { self.host_mcp_allowlist.push(id); }
            }
            Change::Add(mut server) => {
                server.last_check = None;
                self.servers.push(server);
            }
            Change::Edit(mut server) => {
                let current = self.server(&server.id)?;
                server.last_check = None;
                *current = server;
            }
            Change::Remove(id) => {
                self.server(&id)?;
                self.servers.retain(|s| s.id != id);
            }
            Change::Enable(id, on) => self.server(&id)?.enabled = on,
            Change::Check(id) => {
                let server = self.server(&id)?;
                server.last_check = Some(match &server.transport {
                    Transport::StreamableHttp { .. } => McpCheckStatus::ValidUrl,
                    Transport::Stdio { command, .. } if crate::agents::way_to(command, search)
                        .is_some_and(|path| path.is_absolute() && crate::os_fs::is_executable(&path)) => McpCheckStatus::CommandFound,
                    Transport::Stdio { .. } => McpCheckStatus::CommandMissing,
                });
            }
        }
        self.validate()?;
        Ok(self)
    }
}

pub(super) fn save_setting(store: &Store, opened: &Assistant, key: &str, value: serde_json::Value) -> Result<(), Fault> {
    store.change(|snapshot, now| {
        let one = snapshot.open_for_change(&opened.id, opened.revision)?;
        if one != opened || !one.host.is_empty() { return Err(Fault::Stale { revision: one.revision }) }
        if key == "route_paths" { one.other.remove("paths"); }
        one.other.insert(key.into(), value);
        one.bot_settings()?;
        one.revision += 1;
        one.changed = now;
        Ok(())
    })
}

pub fn apply(store: &Store, opened: &Assistant, change: Change, search: &[PathBuf]) -> Result<(), Fault> {
    let next = opened.bot_settings()?.connectors.changed(change, search)?;
    save_setting(store, opened, "connectors", serde_json::to_value(next).map_err(|_| invalid())?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assistants::fixtures::{personal, place, store_at};

    fn sample() -> BotMcpServer {
        BotMcpServer { id: "local".into(), name: "Local".into(), enabled: false, last_check: None,
            env_var_names: vec!["SERVICE_API_KEY".into()],
            transport: Transport::Stdio { command: "missing-test-server".into(), args: vec!["--stdio".into()] } }
    }

    #[test]
    fn header_references_validate_the_transport_keys_and_case_insensitive_names_before_lookup() {
        let mut row = sample();
        row.env_var_names = vec!["X-Api-Key=API_KEY".into()];
        assert!(!row.valid());
        row.transport = Transport::StreamableHttp { url: "https://example.invalid".into() };
        row.env_var_names.extend(["Authorization=MY_TOKEN".into(), "LEGACY".into()]);
        assert!(row.valid());
        let serialized = serde_json::to_string(&row).unwrap();
        assert_eq!(serde_json::from_str::<BotMcpServer>(&serialized).unwrap(), row);
        for bad in ["=", "=KEY", "X-Api-Key=", "X Api=KEY", "X:Api=KEY", "X\r\nApi=KEY", "X-Api=9BAD",
            "X-Api=bad", "X-Api=Bearer token", "A=B=C", "X-Api-Key", "Authorization=sk-canary"] {
            row.env_var_names = vec![bad.into()];
            assert!(!row.valid());
            assert_eq!(row.resolve(&|_| panic!("lookup before validation")), Err(Diagnostic::Syntax));
        }
        row.env_var_names = vec!["X-Api-Key=A".into(), "x-api-key=B".into()];
        assert!(!row.valid());
        row.env_var_names = vec!["LEGACY".into(), "legacy=OTHER".into()];
        assert!(!row.valid());
    }

    #[test]
    fn preview_reserves_the_builtin_and_host_names_and_counts_only_one_winner() {
        for host_first in [true, false] {
            let mut config = Connectors::default().changed(Change::Inherit(true), &[]).unwrap();
            let allow = |config: Connectors| config.changed(Change::Host("local".into(), true), &[]).unwrap();
            if host_first { config = allow(config) }
            for name in ["Local", "CURSIO"] {
                config = config.changed(Change::Add(BotMcpServer {
                    enabled: true, id: name.into(), name: name.into(), ..sample()
                }), &[]).unwrap();
            }
            if !host_first { config = allow(config) }
            assert_eq!(config.collision("Local", Source::Bot), Some(Diagnostic::Collision(Source::Host)));
            assert_eq!(config.collision("CURSIO", Source::Bot), Some(Diagnostic::Collision(Source::BuiltIn)));
            assert_eq!(config.collision("cursio", Source::Host), Some(Diagnostic::Collision(Source::BuiltIn)));
            assert_eq!(config.reported_count(&["Local".into(), "CURSIO".into()]), 0);
            assert_eq!(config.reported_count(&["local".into(), "local".into(), "cursio".into()]), 1);
            let restored = config.changed(Change::Host("local".into(), false), &[]).unwrap();
            assert_eq!(restored.winner("Local"), Some(Source::Bot));
            assert_eq!(restored.reported_count(&["Local".into(), "Local".into()]), 1);
        }
    }

    #[test]
    fn diagnoses_retain_no_provider_payload_and_recovery_does_not_change_owner_settings() {
        let row = sample();
        let before = serde_json::to_string(&row).unwrap();
        let auth = Diagnostic::failure("HTTP 401 Unauthorized: Bearer canary");
        assert_eq!(auth, Diagnostic::NeedsAuth);
        assert_eq!(Diagnostic::failure("/private/canary could not start"), Diagnostic::LaunchFailed);
        for issue in [auth, Diagnostic::LaunchFailed, Diagnostic::MissingEnv("SERVICE_KEY".into()),
            Diagnostic::InvalidEnv("SERVICE_KEY".into()), Diagnostic::Syntax] {
            let note = issue.skip_note(&row.name);
            assert!(!format!("{issue:?}{note}").contains("canary"));
            assert_eq!(Diagnostic::from_note(&note), Some((row.name.as_str(), issue)));
        }
        assert!(Diagnostic::from_note(&Diagnostic::Collision(Source::Host).skip_note("Local")).is_none());
        assert!(Diagnostic::from_note("MCP server Local failed: canary").is_none());
        assert_eq!(row.resolve(&|_| None), Err(Diagnostic::MissingEnv("SERVICE_API_KEY".into())));
        assert!(row.resolve(&|_| Some("canary".into())).is_ok());
        assert_eq!(serde_json::to_string(&row).unwrap(), before);
        let original = Connectors::default().changed(Change::Add(row), &[]).unwrap();
        let enabled = original.clone().changed(Change::Enable("local".into(), true), &[]).unwrap();
        assert_eq!(enabled.pending_since(&original), BTreeSet::from(["Local".into()]));
        let checked = enabled.clone().changed(Change::Check("local".into()), &[]).unwrap();
        assert!(checked.pending_since(&enabled).is_empty());
    }

    #[test]
    fn host_is_opt_in_and_never_uses_an_observed_roster() {
        let off: Connectors = serde_json::from_str("{}").unwrap();
        assert!(!off.allows_host("observed"));
        assert!(off.clone().changed(Change::Host("observed".into(), true), &[]).is_err());
        let on = off.changed(Change::Inherit(true), &[]).unwrap().changed(Change::Host("chosen".into(), true), &[]).unwrap();
        assert!(!on.allows_host("observed") && on.allows_host("chosen") && on.servers.is_empty());
        assert_eq!(on.changed(Change::Inherit(false), &[]).unwrap(), Connectors::default());
    }

    #[test]
    fn atomic_changes_survive_reopen_and_reject_stale_edits() {
        let path = place("bot-connectors");
        let store = store_at(&path);
        let id = store.create(personal("Coot")).unwrap();
        let read = || store_at(&path).inspect().get(&id).unwrap().clone();
        let original = read();
        assert_eq!(original.bot_settings().unwrap().connectors, Connectors::default());
        let change = |action| apply(&store, &read(), action, &[]).unwrap();
        change(Change::Add(sample()));
        assert!(apply(&store, &original, Change::Inherit(true), &[]).is_err());
        change(Change::Enable("local".into(), true));
        change(Change::Check("local".into()));
        let mut row = read().bot_settings().unwrap().connectors.servers.remove(0);
        assert!(row.enabled);
        assert_eq!(row.last_check, Some(McpCheckStatus::CommandMissing));
        row.transport = Transport::StreamableHttp { url: "https://example.invalid/mcp".into() };
        change(Change::Edit(row));
        assert_eq!(read().bot_settings().unwrap().connectors.servers[0].last_check, None);
        change(Change::Check("local".into()));
        assert_eq!(read().bot_settings().unwrap().connectors.servers[0].last_check, Some(McpCheckStatus::ValidUrl));
        change(Change::Enable("local".into(), false));
        assert!(!read().bot_settings().unwrap().connectors.servers[0].enabled);
        change(Change::Remove("local".into()));
        assert_eq!(read().bot_settings().unwrap().connectors, Connectors::default());
    }

    #[test]
    fn local_check_never_launches_the_program_and_rejects_duplicate_ids() {
        let mut row = sample();
        let executable = std::env::current_exe().unwrap();
        row.transport = Transport::Stdio { command: executable.file_name().unwrap().to_string_lossy().into(), args: vec![] };
        let mut settings = Connectors::default().changed(Change::Add(row.clone()), &[]).unwrap();
        assert!(settings.clone().changed(Change::Add(row), &[]).is_err());
        settings = settings.changed(Change::Check("local".into()), &[executable.parent().unwrap().to_owned()]).unwrap();
        assert_eq!(settings.servers[0].last_check, Some(McpCheckStatus::CommandFound));
    }

    #[test]
    fn secret_inputs_never_reach_the_record() {
        let path = place("bot-unsafe");
        let store = store_at(&path);
        let id = store.create(personal("Curlew")).unwrap();
        let snap = store.inspect();
        let one = snap.get(&id).unwrap();
        let before = std::fs::read(&path).unwrap();
        let refuse = |row| assert!(apply(&store, one, Change::Add(row), &[]).is_err());
        refuse(BotMcpServer { env_var_names: vec!["API_KEY=canary".into()], ..sample() });
        for url in ["file:///tmp", "http://", "https://user:canary@example.org", "https://x/mcp?token=canary", "http://x:bad"] {
            refuse(BotMcpServer { transport: Transport::StreamableHttp { url: url.into() }, ..sample() });
        }
        for arg in ["--key", "--env", "--api-key", "--token=canary", "sk-canary", "Bearer", "--authorization"] {
            refuse(BotMcpServer { transport: Transport::Stdio { command: "server".into(), args: vec![arg.into()] }, ..sample() });
        }
        assert_eq!(std::fs::read(path).unwrap(), before);
    }
}
