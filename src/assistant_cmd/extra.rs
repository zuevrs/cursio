//! Bound requests travel as JSON on stdin. The window alone supplies the live parent and dispatcher.
use super::{Target, tool_press};
use crate::assistant_hand::Scope;
use crate::assistant_memory::{scope::Anchor, store::Memory};
use crate::assistant_tasks::{dispatch::{Dispatcher, Here}, id::OperationId, record::Caller, steer::{Actor, FollowUp, Followed, Stopped}};
use crate::assistants::{id::{AssistantId, ProjectId}, record::Assistant, snapshot::Snapshot};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::io::Read;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub(crate) struct Offer {
    pub offer_id: String,
    pub name: String,
    pub instructions: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub(crate) enum Action {
    Follow { task: OperationId, press: String, message: String },
    Stop { task: OperationId },
    Workspace {},
    Remember { text: String },
    OfferCreate(Offer),
    Roster {},
    AskPeer { peer: Option<String>, path: Option<String>, brief: String, press: String },
}

impl Action {
    pub(crate) fn verb(&self) -> &'static str {
        match self {
            Self::Follow { .. } => "follow",
            Self::Stop { .. } => "stop",
            Self::Workspace {} => "workspace",
            Self::Remember { .. } => "remember",
            Self::OfferCreate(_) => "offer_create",
            Self::Roster {} => "roster",
            Self::AskPeer { .. } => "ask_peer",
        }
    }

    pub(crate) fn validate(&self) -> Result<(), String> {
        fn body(s: &str) -> Result<(), String> {
            if s.trim().is_empty() || s.len() > 8192 || s.chars().any(|c| c.is_control() && !matches!(c, '\t' | '\r' | '\n')) {
                return Err("invalid or oversized assistant text".into());
            }
            Ok(())
        }
        match self {
            Self::Follow { press, message, .. } => {
                crate::assistant_tasks::line(press, "press", false).map_err(|e| e.to_string())?;
                body(message)
            }
            Self::Remember { text } => crate::assistant_memory::words::clean(text).map(drop).map_err(|e| e.to_string()),
            Self::OfferCreate(offer) => {
                if offer.offer_id.is_empty() || offer.offer_id.len() > 128 ||
                    !offer.offer_id.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_')) {
                    return Err("invalid offer id".into());
                }
                crate::assistants::names::clean(&offer.name).map_err(|e| e.to_string())?;
                body(&offer.instructions)
            }
            Self::AskPeer { peer, path, brief, press } => {
                match (peer, path) {
                    (Some(name), None) if !name.trim().is_empty() && name.len() <= 256 => {}
                    (None, Some(file)) if !file.trim().is_empty() && file.len() <= 4096 => {}
                    _ => return Err("supply one peer or Project path".into()),
                }
                crate::assistant_tasks::line(press, "press", false).map_err(|e| e.to_string())?;
                body(brief)
            }
            Self::Roster {} | Self::Stop { .. } | Self::Workspace {} => Ok(()),
        }
    }
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Envelope {
    pub pane: u32,
    pub target: Target,
    pub action: Action,
}

const DENIED: &str = "assistant unavailable in this Thread";

pub(crate) struct PeerRequest {
    pub sender: String,
    pub target: Target,
    pub thread: String,
    pub agent: String,
    pub root: PathBuf,
    pub key: String,
    pub brief: String,
}

fn peers<'a>(people: &'a Snapshot, live: &Scope, root: &Path) -> Vec<&'a Assistant> {
    people.active().filter(|one| one.id != live.assistant && one.host.is_empty()
        && one.allowed.iter().any(|a| a.project == live.project)
        && one.check_use("", root).is_ok_and(|at| at.project == live.project)
        && crate::assistant_availability::check(one.id.as_str()).is_ok()).collect()
}

/// Discovery must neither create skill homes nor open their documents.
fn skill_count(store: &crate::assistants::store::Store, one: &Assistant) -> Option<usize> {
    let dir = store.home_of(&one.id, &one.name).join("skills");
    if !dir.try_exists().ok()? { return Some(0) }
    let base = dir.ancestors().nth(4)?;
    let root = crate::os_fs::canonical(base).ok()?.join(dir.strip_prefix(base).ok()?);
    if crate::os_fs::canonical(&dir).ok()? != root { return None }
    let mut count = 0;
    for entry in std::fs::read_dir(root).ok()? {
        let entry = entry.ok()?;
        if !entry.file_type().ok()?.is_dir() { continue }
        let file = entry.path().join("SKILL.md");
        if file.symlink_metadata().is_ok_and(|meta| meta.is_file()) && crate::os_fs::canonical(&file).ok()? == file {
            count += 1;
        }
    }
    Some(count)
}

/// Store the ancestry in the dispatcher's durable retry key. The model supplies
/// only the retry nonce. Three 96-bit fingerprints leave room for preview revisions.
fn peer_key(parent: Option<&str>, from: &AssistantId, to: &AssistantId, nonce: &str) -> Result<String, String> {
    let fingerprint = |id: &AssistantId| crate::sha256::hex(id.as_str().as_bytes())[..24].to_owned();
    let mut ancestors = match parent {
        None => Vec::new(),
        Some(key) => {
            let (chain, _) = key.strip_prefix("peer:").and_then(|s| s.split_once(':')).ok_or(DENIED)?;
            let ids = chain.split('.').map(str::to_owned).collect::<Vec<_>>();
            if ids.iter().any(|s| s.len() != 24 || !s.bytes().all(|b| b.is_ascii_hexdigit())) { return Err(DENIED.into()) }
            ids
        }
    };
    if ancestors.len() >= 3 { return Err("peer delegation limit reached".into()) }
    ancestors.push(fingerprint(from));
    if ancestors.contains(&fingerprint(to)) { return Err("peer delegation cycle".into()) }
    let digest = crate::sha256::hex(format!("{to}:{nonce}").as_bytes());
    Ok(format!("peer:{}:{}", ancestors.join("."), &digest[..32]))
}

impl Envelope {
    fn check(&self, live: &Scope, people: &Snapshot) -> Result<PathBuf, String> {
        self.action.validate()?;
        if live.assistant != self.target.assistant || live.binding.as_ref() != Some(&self.target.binding)
            || !live.offered.contains(&format!("assistant_{}", self.action.verb())) || !crate::assistants::opening::readable(people) {
            return Err(DENIED.into());
        }
        let owner = people.get(&live.assistant).ok_or(DENIED)?;
        let binding = owner.bindings.iter().find(|b| b.id == self.target.binding).ok_or(DENIED)?;
        if binding.part != crate::assistants::agent::Part::Talks || !binding.who.host.is_empty() || !owner.host.is_empty()
            || binding.who.agent != owner.talks.agent || !binding.who.account.is_empty()
            || people.binding_for_use(&owner.id, &binding.id, &binding.who, &live.project).is_err()
            || !people.sole_holder_of(binding.conversation.as_deref().ok_or(DENIED)?)
                .is_some_and(|(a, b)| a.id == owner.id && b.id == binding.id) {
            return Err(DENIED.into());
        }
        let allowed = owner.allowed.iter().find(|a| a.project == live.project).ok_or(DENIED)?;
        let cleared = people.clear(&owner.id, "", Path::new(&allowed.root)).map_err(|_| DENIED)?;
        if cleared.project != live.project { return Err(DENIED.into()) }
        Ok(cleared.root)
    }

    pub(crate) fn authorize(&self, live: &Scope, caller: &Caller, people: &Snapshot) -> Result<PathBuf, String> {
        let root = self.check(live, people)?;
        if !self.target.matches(live.assistant.as_str(), caller) || !caller.host.is_empty()
            || !people.sole_holder_of(&caller.thread).is_some_and(|(a, b)| a.id == live.assistant && b.id == self.target.binding && b.who.agent == caller.agent) {
            return Err(DENIED.into());
        }
        Ok(root)
    }

    pub(crate) fn ask_peer(&self, live: &Scope, caller: &Caller, dispatcher: &Dispatcher<'_>) -> Result<PeerRequest, String> {
        let Action::AskPeer { peer, path, brief, press } = &self.action else { return Err(DENIED.into()) };
        let people = dispatcher.people.inspect();
        let root = self.authorize(live, caller, &people)?;
        let eligible = peers(&people, live, &root);
        let one = crate::assistants::routing::peer(&eligible, peer.as_deref(), path.as_deref()).ok_or(DENIED)?;
        let binding = people.binding_of(&one.id, crate::assistants::agent::Part::Talks, &live.project).ok_or(DENIED)?;
        let thread = binding.conversation.clone().ok_or(DENIED)?;
        let tasks = dispatcher.tasks.read();
        if tasks.found().forbids_writing().is_some() || !tasks.unread().is_empty() { return Err(DENIED.into()) }
        let mut incoming = tasks.all().iter().filter(|op| op.owner == live.assistant && op.project == live.project
            && !op.is_settled() && op.replaced_by.is_none() && op.press.starts_with("peer:"));
        let parent = incoming.next().map(|op| op.press.as_str());
        if incoming.next().is_some() { return Err("ambiguous peer chain".into()) }
        let key = peer_key(parent, &live.assistant, &one.id, &tool_press(&self.target, press)?)?;
        Ok(PeerRequest {
            sender: crate::report::redact(&people.get(&live.assistant).ok_or(DENIED)?.name),
            target: Target { assistant: one.id.clone(), binding: binding.id.clone() },
            thread, agent: binding.who.agent.clone(), root, key, brief: brief.clone(),
        })
    }

    /// Resolve scope and caller from this envelope's pane immediately before dispatch.
    pub(crate) fn handle(&self, live: &Scope, caller: &Caller, dispatcher: &Dispatcher<'_>, here: &Here<'_>,
        memory: &Memory, present: impl FnOnce(&Target, &ProjectId, &Offer) -> Result<Value, String>) -> Result<Value, String> {
        let people = dispatcher.people.inspect();
        let root = self.authorize(live, caller, &people)?;
        let by = Actor::Parent(caller);
        match &self.action {
            Action::Follow { task, .. } | Action::Stop { task } => {
                let book = dispatcher.tasks.read();
                let op = book.get(task).ok_or(DENIED)?;
                if op.owner != live.assistant || op.project != live.project || &op.caller != caller || op.account != here.account
                    || !op.host.is_empty() || op.replaced_by.is_some() { return Err(DENIED.into()) }
                let state = if let Action::Follow { press, message, .. } = &self.action {
                    let press = tool_press(&self.target, press)?;
                    let ask = FollowUp { id: task, by, press: &press, text: message };
                    match dispatcher.queue_follow_up(&ask, here).map_err(|e| e.to_string())? {
                        Followed::Queued => "queued", Followed::Sent { .. } => "sent", Followed::Already { .. } => "already_sent",
                    }
                } else {
                    match dispatcher.stop(task, by).map_err(|e| e.to_string())? {
                        Stopped::Now => "stopped", Stopped::Already => "already_stopped",
                    }
                };
                Ok(json!({"task":task,"state":state}))
            }
            Action::Remember { text } => {
                let at = Anchor::check(&people, &live.assistant, &live.project).map_err(|_| DENIED)?;
                let id = memory.change(|book, now| book.put_forward(&at, text, None, now)).map_err(|e| e.to_string())?;
                Ok(json!({"proposal":id,"state":"awaiting_user"}))
            }
            Action::Roster {} => {
                let tasks = dispatcher.tasks.read();
                let rows = peers(&people, live, &root).into_iter().map(|one| {
                    let active = tasks.all().iter().any(|op| op.owner == one.id && op.project == live.project && op.is_active());
                    json!({"id":one.id, "name":crate::report::redact(&one.name),
                        "role":crate::graphemes::head(&crate::report::redact(&one.role), 120),
                        "state":if active { "active" } else { "idle" }, "skills_count":skill_count(dispatcher.people, one)})
                }).collect::<Vec<_>>();
                Ok(json!({"assistants":rows}))
            }
            Action::AskPeer { .. } => Err(DENIED.into()),
            Action::OfferCreate(offer) => present(&self.target, &live.project, offer),
            // Git runs in the CLI so the window never blocks on a large index.
            Action::Workspace {} => Err(DENIED.into()),
        }
    }
}

pub(crate) fn command(verb: &str, words: &[String], target: Option<&Target>) -> i32 {
    let run = || -> Result<Value, String> {
        if words != ["--json"] { return Err("expected --json".into()) }
        let target = target.ok_or(DENIED)?.clone();
        let pane = crate::control::current_pane().ok_or(DENIED)?;
        let mut input = Vec::new();
        let limit = crate::open_door::MOST_QUESTION;
        std::io::stdin().take(limit as u64 + 1).read_to_end(&mut input).map_err(|e| crate::io_words::why(&e))?;
        if input.len() > limit { return Err("request too large".into()) }
        let action: Action = serde_json::from_slice(&input).map_err(|_| "invalid assistant request")?;
        if action.verb() != verb { return Err(DENIED.into()) }
        action.validate()?;
        let envelope = Envelope { pane, target, action };
        if matches!(envelope.action, Action::Workspace {}) {
            let live = Scope::here(pane).ok_or(DENIED)?;
            let root = envelope.check(&live, &crate::assistants::store::Store::here().inspect())?;
            return workspace(&root);
        }
        let line = format!("assistant-extra {}", serde_json::to_string(&envelope).map_err(|_| DENIED)?);
        if line.len() >= limit { return Err("request too large".into()) }
        let crate::open_door::Door::Answered(answer) = crate::open_door::ask(&line) else { return Err(DENIED.into()) };
        serde_json::from_str::<Result<Value, String>>(&answer).map_err(|_| DENIED)?
    };
    match run() {
        Ok(value) => { println!("{value}"); 0 }
        Err(why) => { eprintln!("cursio assistant {verb}: {why}"); crate::control::EXIT_REFUSED }
    }
}

/// No upward discovery, redirected gitdir, inherited Git overrides, submodule traversal or patch text.
fn workspace(root: &Path) -> Result<Value, String> {
    let git = root.join(".git");
    if !root.is_absolute() || !git.is_dir() || crate::os_fs::canonical(&git).ok() != Some(git.clone())
        || ["commondir", "objects/info/alternates"].iter().any(|name| git.join(name).try_exists().unwrap_or(true))
        || ["config", "index", "HEAD", "objects", "refs", "info"].iter().any(|name| {
            let path = git.join(name);
            path.try_exists().unwrap_or(true) && crate::os_fs::canonical(&path).ok().as_ref() != Some(&path)
        }) {
        return Err("expected a local repository at the permitted Project root".into());
    }
    let run = |args: &[&str]| -> Result<String, String> {
        let mut cmd = crate::os_exec::command("git");
        cmd.current_dir(root).env_clear();
        for key in ["PATH", "SystemRoot", "WINDIR"] {
            if let Some(value) = std::env::var_os(key) { cmd.env(key, value); }
        }
        cmd.env("GIT_CONFIG_NOSYSTEM", "1").env("GIT_CONFIG_GLOBAL", crate::os_paths::null_device())
            .env("GIT_OPTIONAL_LOCKS", "0").env("GIT_TERMINAL_PROMPT", "0").env("GIT_NO_LAZY_FETCH", "1")
            .arg("--git-dir").arg(&git).arg("--work-tree").arg(root)
            .args(["--no-pager", "-c", "core.fsmonitor=false", "-c", "core.untrackedCache=false", "-c", "core.hooksPath="]);
        let out = cmd.args(args).output().map_err(|e| crate::io_words::why(&e))?;
        if !out.status.success() { return Err("Git inspection failed".into()) }
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    };
    let config = run(&["config", "--local", "--no-includes", "--name-only", "--list"])?;
    if config.lines().any(|key| key.starts_with("filter.") || key.starts_with("include") || key.starts_with("extensions.worktree")) {
        return Err("unsupported repository configuration".into());
    }
    let status = run(&["status", "--porcelain=v1", "--branch", "--ignore-submodules=all", "--untracked-files=normal"])?;
    let (branch, files) = status.split_once('\n').ok_or("missing branch")?;
    let diff = |cached: bool| {
        let mut args = vec!["diff", "--shortstat", "--no-ext-diff", "--no-textconv", "--ignore-submodules=all"];
        if cached { args.push("--cached"); }
        run(&args)
    };
    Ok(json!({"branch":branch.trim_start_matches("## "), "status":crate::graphemes::head(files, 4096),
        "truncated":files.len() > crate::graphemes::head(files, 4096).len(),
        "staged":diff(true)?.trim(), "unstaged":diff(false)?.trim()}))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assistants::{fixtures, routing};

    #[test]
    fn roster_and_selection_share_the_same_project_boundary() {
        let root = crate::os_fs::canonical(crate::testkit::scratch::fresh_project("peer-roster")).unwrap();
        let folder = root.to_str().unwrap();
        let mut people = fixtures::empty();
        let caller = people.create(fixtures::of_project("Caller", folder), 1).unwrap();
        let peer = people.create(fixtures::of_project("Reader", folder), 2).unwrap();
        let other = people.create(fixtures::of_project("Other", root.parent().unwrap().to_str().unwrap()), 3).unwrap();
        let old = people.create(fixtures::of_project("Retired", folder), 4).unwrap();
        people.archive(&old, people.get(&old).unwrap().revision, 5).unwrap();
        let live = Scope { assistant: caller, project: ProjectId::of("", &root), binding: None, offered: vec![] };
        let rows = peers(&people, &live, &root);
        assert_eq!(rows.len(), 1);
        assert_eq!(routing::peer(&rows, Some("reader"), None).unwrap().id, peer);
        assert_eq!(routing::peer(&rows, None, Some("src/main.rs")).unwrap().id, peer);
        assert!(routing::peer(&rows, Some(other.as_str()), None).is_none());
        assert!(routing::peer(&rows, None, Some("../other")).is_none());
    }

    #[test]
    fn peer_chain_survives_preview_changes_and_rejects_cycles_and_fourth_hop() {
        let [a,b,c,d,e] = [1,2,3,4,5].map(|n| AssistantId::parse(&format!("asst-{n:032x}")).unwrap());
        assert!(peer_key(None, &a, &a, "one").is_err());
        let ab = peer_key(None, &a, &b, "one").unwrap();
        let bc = peer_key(Some(&format!("{ab}~2")), &b, &c, "two").unwrap();
        assert!(peer_key(Some(&bc), &c, &a, "three").is_err());
        assert!(peer_key(Some(&bc), &c, &b, "three").is_err());
        let cd = peer_key(Some(&bc), &c, &d, "three").unwrap();
        assert!(crate::assistant_tasks::line(&format!("{cd}~1"), "press", false).is_ok());
        assert!(peer_key(Some(&cd), &d, &e, "four").is_err());
        assert!(serde_json::from_value::<Action>(json!({"ask_peer":{"brief":"read","press":"x","peer":"a","chain":[]}})).is_err());
    }
}
