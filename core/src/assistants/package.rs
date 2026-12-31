//! A portable description of a bot. No accounts, grants, channel bindings,
//! history, installed skill bodies or live server state cross this boundary.
use super::{Fault, boundary, channels, connectors::Connectors, id::AssistantId, names,
    record::{Assistant, Draft, Scope, Seat}, snapshot, soul, store::{self, Store}};
use crate::atomic_file;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::io;

pub const LIMIT: usize = 256 * 1024;
pub const SUFFIX: &str = ".cursio-bot.json";
pub const VERSION: u32 = 1;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SeatHint {
    pub agent: String,
    pub model: Option<String>,
}

impl From<&Seat> for SeatHint {
    fn from(seat: &Seat) -> Self { Self { agent: seat.agent.clone(), model: seat.model.clone() } }
}

impl SeatHint {
    fn seat(&self) -> Result<Seat, Fault> {
        snapshot::seat(Seat { agent: self.agent.clone(), model: self.model.clone() }, "agent")
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LookAround {
    pub cadence: String,
    pub focus: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BotPackage {
    pub version: u32,
    pub name: String,
    pub role: String,
    pub conversation_rules: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub soul_md: Option<String>,
    pub avatar_key: Option<String>,
    pub talks: SeatHint,
    pub works: Option<SeatHint>,
    pub skills: Vec<String>,
    pub connectors: Connectors,
    pub route_paths: Vec<String>,
    pub look_around: LookAround,
}

#[derive(Clone, Debug)]
pub struct ImportPreview { pub package: BotPackage }

fn invalid() -> Fault {
    Fault::Text(tr!("Check the template for missing text, paths or secrets.").into())
}

fn disk(error: io::Error) -> Fault { Fault::Disk(crate::io_words::why(&error)) }

// Scan each decoded string, including escaped JSON and nested connector arguments.
fn clean(value: &Value) -> bool {
    match value {
        Value::Array(values) => values.iter().all(clean),
        Value::Object(map) => map.values().all(clean),
        Value::String(s) => !s.contains('\0') && channels::scrub(s) == *s,
        _ => true,
    }
}

fn route(path: &str) -> bool {
    if path.len() > 512 || path.contains(':') || path.chars().any(char::is_control) { return false }
    let path = path.replace('\\', "/");
    let path = path.strip_suffix('/').unwrap_or(&path);
    path.strip_prefix("./").unwrap_or(path).split('/').all(|part|
        !matches!(part, "" | "." | "..") && (!part.contains("**") || part == "**"))
}

impl BotPackage {
    /// Revalidate typed packages too, including a package edited after preview.
    pub fn encode(&self) -> Result<Vec<u8>, Fault> {
        if self.version != VERSION { return Err(invalid()) }
        if self.soul_md.as_ref().is_some_and(|s| s.len() > soul::LIMIT) { return Err(Fault::TooBig) }
        let bytes = serde_json::to_vec(self).map_err(|_| invalid())?;
        if bytes.len() > LIMIT { return Err(Fault::TooBig) }
        if !clean(&json!(self)) || self.connectors.inherit_host_mcp_servers || !self.connectors.host_mcp_allowlist.is_empty()
            || self.connectors.servers.iter().any(|server| !server.env_var_names.iter().all(|name| channels::variable(name)))
            || self.skills.len() > 64 || self.skills.iter().any(|name| name.is_empty() || name.len() > 64
                || name.starts_with('-') || name.ends_with('-') || name.contains("--")
                || !name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-'))
            || self.route_paths.len() > 64 || !self.route_paths.iter().all(|path| route(path))
            || self.avatar_key.as_deref().is_some_and(|key| key.len() > 80 || !channels::identifier(key))
            || !matches!(self.look_around.cadence.as_str(), "Off" | "TwoHours" | "Weekdays" | "Twice" | "Morning")
            || crate::graphemes::clusters(&self.look_around.focus).count() > 500
        { return Err(invalid()) }
        self.connectors.validate()?;
        names::clean(&self.name).map_err(Fault::Name)?;
        names::line(&self.role, "role", true)?;
        names::conversation_rules(&self.conversation_rules)?;
        self.talks.seat()?;
        self.works.as_ref().map(SeatHint::seat).transpose()?;
        Ok(bytes)
    }

    fn disable_servers(&mut self) {
        for server in &mut self.connectors.servers {
            server.enabled = false;
            server.last_check = None;
        }
    }
}

fn skills(store: &Store, one: &Assistant) -> Result<Vec<String>, Fault> {
    let mut names: Vec<String> = one.other.get("skills").map(|v| serde_json::from_value(v.clone()))
        .transpose().map_err(|_| invalid())?.unwrap_or_default();
    if one.allowed.iter().any(|a| store::is_home(&a.root)) {
        let path = soul::home(store, one).map_err(disk)?.join("skills");
        match path.symlink_metadata() {
            Err(e) if e.kind() == io::ErrorKind::NotFound => {}
            Err(e) => return Err(disk(e)),
            Ok(meta) if meta.is_dir() => {
                for entry in std::fs::read_dir(path).map_err(disk)? {
                    let entry = entry.map_err(disk)?;
                    if !entry.file_type().map_err(disk)?.is_dir() { continue }
                    let name = entry.file_name().into_string().map_err(|_| invalid())?;
                    if !names.contains(&name) { names.push(name); }
                    if names.len() > 64 { return Err(invalid()) }
                }
            }
            _ => return Err(invalid()),
        }
    }
    names.sort();
    Ok(names)
}

pub fn export_package(store: &Store, one: &Assistant, soul_text: Option<&str>, avatar_key: Option<&str>,
    look_cadence: &str, look_focus: &str) -> Result<BotPackage, Fault>
{
    if !one.is_active() || !one.host.is_empty() { return Err(invalid()) }
    let settings = one.bot_settings()?;
    let mut pkg = BotPackage {
        version: VERSION, name: one.name.clone(), role: one.role.clone(), conversation_rules: one.conversation_rules.clone(),
        soul_md: soul_text.map(str::to_owned), avatar_key: avatar_key.map(str::to_owned),
        talks: (&one.talks).into(), works: one.works.as_ref().map(Into::into), skills: skills(store, one)?,
        connectors: Connectors { servers: settings.connectors.servers, ..Default::default() },
        route_paths: settings.route_paths, look_around: LookAround { cadence: look_cadence.into(), focus: look_focus.into() },
    };
    pkg.disable_servers();
    pkg.encode()?;
    Ok(pkg)
}

pub fn preview_import(raw_json: &str) -> Result<ImportPreview, Fault> {
    if raw_json.len() > LIMIT { return Err(Fault::TooBig) }
    let mut package: BotPackage = serde_json::from_str(raw_json).map_err(|_| invalid())?;
    package.encode()?;
    package.disable_servers();
    Ok(ImportPreview { package })
}

pub fn import_package(store: &Store, pkg: &BotPackage, target_name: &str) -> Result<AssistantId, Fault> {
    import_with(store, pkg, target_name, |_| Ok(()))
}

/// Initialize native preferences before publishing the new ID to other windows.
pub fn import_with(store: &Store, pkg: &BotPackage, target_name: &str,
    preferences: impl FnOnce(&AssistantId) -> Result<(), Fault>) -> Result<AssistantId, Fault>
{
    pkg.encode()?;
    let name = names::clean(target_name).map_err(Fault::Name)?;
    if channels::scrub(&name) != name { return Err(invalid()) }
    let mut pkg = pkg.clone();
    pkg.disable_servers();
    store.change(|snapshot, now| {
        if !snapshot.unread().is_empty() { return Err(invalid()) }
        let id = snapshot.create(Draft {
            name: name.clone(), role: pkg.role, scope: Scope::Personal, host: String::new(), allowed: Vec::new(),
            talks: pkg.talks.seat()?, works: pkg.works.as_ref().map(SeatHint::seat).transpose()?,
        }, now)?;
        let one = snapshot.open_for_change(&id, 1)?;
        one.conversation_rules = names::conversation_rules(&pkg.conversation_rules)?;
        one.other.insert("connectors".into(), json!(pkg.connectors));
        one.other.insert("route_paths".into(), json!(pkg.route_paths));
        one.other.insert("skills".into(), json!(pkg.skills));
        one.other.insert("look_around".into(), json!(pkg.look_around));
        if let Some(key) = pkg.avatar_key { one.other.insert("avatar_key".into(), json!(key)); }
        let home = store.home_of(&id, &name);
        let owner = home.parent().ok_or_else(invalid)?;
        atomic_file::private_folder(owner.parent().ok_or_else(invalid)?).map_err(disk)?;
        if !matches!(owner.symlink_metadata(), Err(e) if e.kind() == io::ErrorKind::NotFound) { return Err(Fault::NoId) }
        atomic_file::private_folder(owner).map_err(disk)?;
        atomic_file::private_folder(&home).map_err(disk)?;
        let grant = boundary::grant("", &home, now).map_err(Fault::Place)?;
        snapshot.grant(&id, 1, grant, now)?;
        if let Some(text) = pkg.soul_md {
            let root = soul::home(store, snapshot.get(&id).ok_or_else(invalid)?).map_err(disk)?;
            if !atomic_file::write_new(&root.join(soul::FILE), text.as_bytes(), atomic_file::PRIVATE).map_err(disk)? {
                return Err(invalid());
            }
        }
        preferences(&id)?;
        Ok(id)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assistants::{connectors::{BotMcpServer, Transport}, fixtures::{personal, place, seat, store_at}};

    fn sample() -> (Store, BotPackage) {
        let store = store_at(&place("package"));
        let mut draft = personal("Blue");
        draft.works = Some(seat("codex"));
        let id = store.create(draft).unwrap();
        super::super::sheet::settle_home(&store, &id).unwrap();
        let mut one = store.inspect().get(&id).unwrap().clone();
        crate::assistant_skills::home::Home::new(&store, &id, &one.name).save("review", "private body").unwrap();
        one.other.insert("channels".into(), json!(["private"]));
        one.other.insert("route_paths".into(), json!(["src/**"]));
        one.conversation_rules = "Explain changes".into();
        one.other.insert("connectors".into(), json!(Connectors {
            inherit_host_mcp_servers: true, host_mcp_allowlist: vec!["private".into()],
            servers: vec![BotMcpServer { id: "local".into(), name: "Local".into(), enabled: true, last_check: None,
                env_var_names: vec!["SERVICE_API_KEY".into()], transport: Transport::Stdio { command: "service".into(), args: vec![] } }],
        }));
        let pkg = export_package(&store, &one, Some("Be direct"), Some("bloub:flat:circle"), "Morning", "Review").unwrap();
        (store, pkg)
    }

    #[test]
    fn round_trip_has_only_its_new_home_and_dormant_declarations() {
        let (store, pkg) = sample();
        let raw = String::from_utf8(pkg.encode().unwrap()).unwrap();
        assert!(!raw.contains("private") && !raw.contains("channels") && !raw.contains("assistant-homes"));
        let mut copy = preview_import(&raw).unwrap().package;
        assert_eq!(copy, pkg);
        copy.connectors.servers[0].enabled = true;
        let id = import_package(&store, &copy, "Green").unwrap();
        let snapshot = store.inspect();
        let one = snapshot.get(&id).unwrap();
        assert_eq!(one.allowed.len(), 1);
        assert!(one.host.is_empty() && one.bindings.is_empty() && !one.other.contains_key("channels"));
        assert_eq!(soul::read_for(&store, one).as_deref(), Some("Be direct"));
        assert_eq!(store::owner_of_home(&one.allowed[0].root), Some(id));
        let settings = one.bot_settings().unwrap();
        assert!(!settings.connectors.inherit_host_mcp_servers && settings.connectors.host_mcp_allowlist.is_empty());
        assert!(!settings.connectors.servers[0].enabled);
        assert_eq!(settings.route_paths, ["src/**"]);
        assert_eq!(one.other["skills"], json!(["review"]));
        assert_eq!(one.works.as_ref().unwrap().agent, "codex");
        assert!(matches!(import_package(&store, &pkg, "green"), Err(Fault::NameTaken { .. })));
        assert_eq!(store.inspect().all().len(), 2);
    }

    #[test]
    fn reject_unknown_nested_fields_and_oversized_or_unsafe_packages() {
        let (store, pkg) = sample();
        for pointer in ["", "/talks", "/connectors", "/connectors/servers/0", "/look_around"] {
            let mut raw = json!(pkg);
            raw.pointer_mut(pointer).unwrap()["token"] = json!("value");
            assert!(preview_import(&raw.to_string()).is_err());
        }
        assert!(matches!(preview_import(&" ".repeat(LIMIT + 1)), Err(Fault::TooBig)));
        for (field, value) in [("soul_md", json!("a".repeat(soul::LIMIT + 1))), ("version", json!(2)),
            ("route_paths", json!(["../outside"])), ("skills", json!(["a/b"])), ("role", json!("token=example"))] {
            let mut raw = json!(pkg);
            raw[field] = value;
            assert!(preview_import(&raw.to_string()).is_err());
        }
        let mut tampered = pkg.clone();
        tampered.connectors.inherit_host_mcp_servers = true;
        assert!(import_package(&store, &tampered, "Red").is_err());
        assert_eq!(store.inspect().all().len(), 1);
    }

    #[test]
    fn both_directions_block_embedded_secrets_and_recheck_after_preview() {
        let (store, mut pkg) = sample();
        let snapshot = store.inspect();
        for secret in ["Authorization: Bearer canary", "sk-canary", "123456:abcdefghijklmnop", "password=example"] {
            assert!(export_package(&store, &snapshot.all()[0], Some(secret), None, "Off", "").is_err());
            pkg.look_around.focus = secret.into();
            assert!(preview_import(&json!(pkg).to_string()).is_err());
            assert!(import_package(&store, &pkg, "Red").is_err());
        }
        assert_eq!(store.inspect().all().len(), 1);
    }
}
