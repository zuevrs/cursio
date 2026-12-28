//! Bound requests travel as JSON on stdin. The window alone supplies the live parent and dispatcher.
use super::{Target, tool_press};
use crate::assistant_hand::Scope;
use crate::assistant_memory::{scope::Anchor, store::Memory};
use crate::assistant_tasks::{dispatch::{Dispatcher, Here}, id::OperationId, record::Caller, steer::{Actor, FollowUp, Followed, Stopped}};
use crate::assistants::{id::ProjectId, snapshot::Snapshot};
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

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub(crate) enum Action {
    Follow { task: OperationId, press: String, message: String },
    Stop { task: OperationId },
    Workspace {},
    Remember { text: String },
    OfferCreate(Offer),
}

impl Action {
    pub(crate) fn verb(&self) -> &'static str {
        match self {
            Self::Follow { .. } => "follow",
            Self::Stop { .. } => "stop",
            Self::Workspace {} => "workspace",
            Self::Remember { .. } => "remember",
            Self::OfferCreate(_) => "offer_create",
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
            Self::Stop { .. } | Self::Workspace {} => Ok(()),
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

    /// Resolve scope and caller from this envelope's pane immediately before dispatch.
    pub(crate) fn handle(&self, live: &Scope, caller: &Caller, dispatcher: &Dispatcher<'_>, here: &Here<'_>,
        memory: &Memory, present: impl FnOnce(&Target, &ProjectId, &Offer) -> Result<Value, String>) -> Result<Value, String> {
        let people = dispatcher.people.inspect();
        self.check(live, &people)?;
        if !self.target.matches(live.assistant.as_str(), caller) || !caller.host.is_empty()
            || !people.sole_holder_of(&caller.thread).is_some_and(|(a, b)| a.id == live.assistant && b.id == self.target.binding && b.who.agent == caller.agent) {
            return Err(DENIED.into());
        }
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
