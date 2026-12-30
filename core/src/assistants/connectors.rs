//! Owner settings only. ACP observations never enter these records. A check
//! inspects local metadata or URL syntax, never a service or an account.
use super::{Fault, record::Assistant, store::Store};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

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

impl BotMcpServer {
    fn valid(&self) -> bool {
        label(&self.id) && label(&self.name) && self.env_var_names.len() <= 32
            && self.env_var_names.iter().all(|name| !name.is_empty() && name.len() <= 80
                && !name.as_bytes()[0].is_ascii_digit() && name.bytes().all(|c| c.is_ascii_uppercase() || c == b'_' || c.is_ascii_digit()))
            && match &self.transport {
                Transport::Stdio { command, args } => argument(command) && !command.starts_with(['-', '@'])
                    && !command.replace('\\', "/").starts_with("//") && args.len() <= 32 && args.iter().all(|a| argument(a)),
                Transport::StreamableHttp { url } => endpoint(url),
            }
    }
}

impl Connectors {
    pub fn allows_host(&self, id: &str) -> bool {
        self.inherit_host_mcp_servers && self.host_mcp_allowlist.iter().any(|entry| entry == id)
    }

    pub fn validate(&self) -> Result<(), Fault> {
        if self.servers.len() > 32 || self.host_mcp_allowlist.len() > 64 || !self.host_mcp_allowlist.iter().all(|s| label(s))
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
