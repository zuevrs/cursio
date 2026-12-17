//! The plugins that run in the window now: one VM for each, under the breaker, with an engine behind its calls (b2711).
//!
//! A host is a plain value. It is given a plan (`sync`) and the time (`tick`, `command`) and gives back what the code did to the window, as the effects of the engine that stands behind it
//! (`EngineEffect`); it owns no thread and waits for no clock, so that its tests need neither. What starts a VM waits for its load (`Vm::start`): the thread that owns the host (`half`) is
//! where that is done.
//!
//! A plugin runs until its plan says otherwise: it is stopped when it is off, taken away, or no longer what was approved (the digest of its code or its manifest changed), and what it drew
//! (its chips, its documents) goes with it. A plugin that fails is held by the breaker, which waits and starts it again and gives up after three failures in a minute; the words of each
//! failure are written to its log (`Effect::Log`) once. A plugin that cannot run at all stands `Failed` in `standings`, with the words, and so does one that the plan left out.

use std::collections::{BTreeMap, HashSet};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;

use serde_json::{Value as Json, json};

use super::plan::{LeftOut, Plan, Run};
use crate::luau_host::runner::{Runner, Standing};
use crate::luau_host::told::Told;
use crate::luau_host::{Spec, api};
use super::blocks::{self as block_answer, Answer};
use crate::plugin_host::blocks;
use crate::plugin_host::luau_door::EngineDoor;
use crate::plugin_host::{ApprovalStore, Budgets, Engine, EngineEffect, messages};
use crate::plugin_message::choice::Candidate;
use crate::plugin_proto::{LUAU_ENTRY, PluginBlockSpec, PluginStatus};

/// What a plugin was started from: the digest of its manifest and the digest of the code that was read. Another pair is another plugin, and the one that runs is stopped for it.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Pinned {
    manifest: Option<String>,
    code: String,
}

impl Pinned {
    fn of(run: &Run) -> Pinned {
        Pinned { manifest: run.found.manifest_sha256.clone(), code: run.bundle.digest().to_string() }
    }
}

/// One plugin that runs: its VM's keeper, the engine behind its calls, and what the host has already said of it.
struct Live {
    pinned: Pinned,
    runner: Runner,
    door: Arc<EngineDoor>,
    /// How many VMs the log has been read from, and how many lines of the last one it has been given.
    log_of: (u32, usize),
    /// The start (by the runner's count) and the reason that were last written to the log for the plugin's standing: a start that failed is written once, and so is a failure that came while it ran.
    said: Option<(u32, String)>,
    /// What its manifest lets it draw of the messages of a Thread, when it asked (`plugin_host::messages::grant`): the one that was read with the code it runs, so that a manifest edited later grants nothing until the plugin is started again.
    grant: Option<messages::Grant>,
    /// The blocks of an answer that the plugin draws, as its approved manifest names them, and only when the manifest has the word that lets it (`plugin_host::blocks`): a block of another language is not given to it.
    blocks: Vec<PluginBlockSpec>,
}

/// Every plugin that the window runs.
pub struct Host {
    budgets: Budgets,
    data_dir: PathBuf,
    live: BTreeMap<String, Live>,
    left_out: Vec<LeftOut>,
}

/// A line of a plugin's log that the window writes (not one of the code's own `print`).
fn note(id: &str, words: &str) -> EngineEffect {
    EngineEffect::Log { id: id.to_string(), line: format!("[window] {words}") }
}

impl Host {
    pub fn new(budgets: Budgets) -> Host {
        Host { budgets, data_dir: PathBuf::new(), live: BTreeMap::new(), left_out: Vec::new() }
    }

    /// Brings what runs to what `plan` says: a plugin that is not in it, or is there as other code, is stopped, and one that is in it and does not run is started (which waits for its
    /// load). What the code drew in loading, and what stopping took away, are what is given back.
    pub fn sync(&mut self, plan: Plan, now: Instant) -> Vec<EngineEffect> {
        let mut out = Vec::new();
        self.data_dir = plan.data_dir;
        self.left_out = plan.left_out;
        let stale: Vec<String> = self
            .live
            .iter()
            .filter(|(id, live)| !plan.run.iter().any(|run| run.found.id == **id && Pinned::of(run) == live.pinned))
            .map(|(id, _)| id.clone())
            .collect();
        for id in stale {
            if let Some(mut live) = self.live.remove(&id) {
                live.runner.stop();
                out.extend(live.door.clear());
                out.push(note(&id, "stopped: it was turned off, taken away or changed"));
            }
        }
        for run in plan.run {
            if !self.live.contains_key(&run.found.id) {
                self.start(run, &plan.approvals, now, &mut out);
            }
        }
        out
    }

    fn start(&mut self, run: Run, approvals: &ApprovalStore, now: Instant, out: &mut Vec<EngineEffect>) {
        let id = run.found.id.clone();
        let pinned = Pinned::of(&run);
        let grant = run.found.manifest.as_ref().ok().and_then(messages::grant);
        let blocks = run.found.manifest.as_ref().ok().filter(|manifest| blocks::declares(&manifest.capabilities)).map(|manifest| manifest.blocks.clone()).unwrap_or_default();
        let mut engine = Engine::new(self.budgets.clone(), self.data_dir.clone(), None, false);
        engine.sync(vec![run.found.clone()], &HashSet::from([id.clone()]), approvals, &BTreeMap::new(), now);
        let door = Arc::new(EngineDoor::new(engine, &id, &self.data_dir.join("plugin-pictures")));
        let make = {
            let (door, budgets, dir, bundle, name) = (door.clone(), self.budgets.clone(), run.found.dir.clone(), run.bundle.clone(), format!("window {id}"));
            move || {
                let mut spec = Spec::new(name.clone(), dir.clone());
                spec.bundle = Some(bundle.clone());
                spec.entry = LUAU_ENTRY.strip_suffix(".luau").unwrap_or(LUAU_ENTRY).to_string();
                spec.natives = api::natives(door.clone());
                spec.limits = api::limits(&budgets);
                spec
            }
        };
        let mut runner = Runner::new(self.budgets.clone(), make);
        let _ = runner.enable(now);
        let mut live = Live { pinned, runner, door, log_of: (0, 0), said: None, grant, blocks };
        settle(&id, &mut live, now, out);
        self.live.insert(id, live);
    }

    /// What the time brings: a plugin that waits to be started again is started when it is due, and what the code asked before and held back for its turn is let out.
    pub fn tick(&mut self, now: Instant) -> Vec<EngineEffect> {
        let mut out = Vec::new();
        for (id, live) in &mut self.live {
            live.runner.tick(now);
            settle(id, live, now, &mut out);
        }
        out
    }

    /// When the host next has something to do by itself, so that whoever keeps it sleeps until then: a restart that waits, or a chip or a document that waits for its turn.
    pub fn due(&self, now: Instant) -> Option<Instant> {
        self.live
            .values()
            .flat_map(|live| {
                let restart = match live.runner.standing() {
                    Standing::Waiting { at, .. } => Some(at),
                    _ => None,
                };
                restart.into_iter().chain(live.door.due(now))
            })
            .min()
    }

    /// A command of plugin `plugin` was asked for, for pane `pane` when there is one: its function of the same name (`-` as `_`) is called with `{ pane = N }`. The answer is the function's
    /// own, or the words of why it was not given; the effects are what the code did in it, in the same order as for every other call.
    pub fn command(&mut self, plugin: &str, command: &str, pane: Option<u32>, now: Instant) -> (Result<Json, Told>, Vec<EngineEffect>) {
        self.call(plugin, &command.replace('-', "_"), json!({ "pane": pane }), now)
    }

    /// A file viewer of plugin `plugin` is asked to draw a file: its function `function` is called with `argument`, which is what `viewer_grant` made of the file. The answer is the function's own, a tree of nodes
    /// for the peek, or the words of why it was not given; what the code did meanwhile comes out in the effects, as for a command.
    pub fn view(&mut self, plugin: &str, function: &str, argument: Json, now: Instant) -> (Result<Json, Told>, Vec<EngineEffect>) {
        self.call(plugin, function, argument, now)
    }

    /// Plugin `plugin` is asked for the tree of one message: its function `render_message` is called with `subject` (`plugin_message::subject`). The answer is the function's own, a tree for the Thread to read, or
    /// the words of why it was not given; what the code did meanwhile comes out in the effects, as for a command.
    pub fn render_message(&mut self, plugin: &str, subject: Json, now: Instant) -> (Result<Json, Told>, Vec<EngineEffect>) {
        self.call(plugin, crate::plugin_message::FUNCTION, subject, now)
    }

    /// The plugins that could draw the messages of a Thread, as the choice (`plugin_message::choice`) looks at them: each that asked for it and holds the permission, whether its code runs, and
    /// whether its switch is among `chosen`. A plugin that is not started in this window is not here at all.
    pub fn message_candidates(&self, chosen: &[String]) -> Vec<Candidate> {
        self.live
            .iter()
            .filter_map(|(id, live)| {
                let grant = live.grant.as_ref()?;
                Some(Candidate { id: id.clone(), api: grant.api, roles: grant.roles.clone(), runs: live.runner.standing() == Standing::Running, chosen: chosen.contains(id) })
            })
            .collect()
    }

    /// A line of plugin `plugin` that acts on the words a person chose (`plugin_action`): its function `function` is called with `argument`, the words and nothing else. The answer is the function's own, to be read
    /// as words by whoever asked, or the words of why it was not given; what the code did meanwhile comes out in the effects, as for a command.
    pub fn act(&mut self, plugin: &str, function: &str, argument: Json, now: Instant) -> (Result<Json, Told>, Vec<EngineEffect>) {
        self.call(plugin, function, argument, now)
    }

    /// The function `function` of a plugin that runs, called with `argument`: what a command, a viewer and a line that acts have in common.
    fn call(&mut self, plugin: &str, function: &str, argument: Json, now: Instant) -> (Result<Json, Told>, Vec<EngineEffect>) {
        let mut out = Vec::new();
        let Some(live) = self.live.get_mut(plugin) else {
            return (Err(Told::new("refused", format!("plugin {plugin} is not running in this window"))), out);
        };
        let answer = live.runner.call(function, argument, now);
        settle(plugin, live, now, &mut out);
        (answer, out)
    }

    /// A question of the window to plugin `plugin`: its function `function` is called with `argument`, as a command is, and the answer is the function's own value or the words of why there is none.
    /// What the code drew in answering goes the way of every other call's effects. Nothing here keeps the question: a plugin that is down answers with a refusal, and that is all.
    pub fn ask(&mut self, plugin: &str, function: &str, argument: Json, now: Instant) -> (Result<Json, Told>, Vec<EngineEffect>) {
        let mut out = Vec::new();
        let Some(live) = self.live.get_mut(plugin) else {
            return (Err(Told::new("refused", format!("plugin {plugin} is not running in this window"))), out);
        };
        let answer = live.runner.call(function, argument, now);
        settle(plugin, live, now, &mut out);
        (answer, out)
    }

    /// A block of an answer in the language `lang` is to be drawn by plugin `plugin`: the function that its manifest names for the language is called with `{ lang, source, status }` and nothing else, and what it
    /// returns is the document to draw the block with (`block_answer`). A plugin that is not running, that did not name the language or whose manifest has not the word is not asked, and a source that is longer than
    /// a block may be is given to nobody. What the code did in the call is given back as the effects of every other call; a failure is written to the plugin's log, in words, and costs the plugin what it costs in a
    /// command (`runner::cost`: a script's own error nothing, a call that ran past its deadline a strike).
    pub fn block(&mut self, plugin: &str, lang: &str, source: &str, now: Instant) -> (Answer, Vec<EngineEffect>) {
        let mut out = Vec::new();
        let Some(live) = self.live.get_mut(plugin) else {
            return (Answer::Failed(format!("plugin {plugin} is not running in this window")), out);
        };
        let lang = blocks::lower(lang);
        let Some(call) = live.blocks.iter().find(|spec| spec.lang == lang).map(blocks::call_of) else {
            return (Answer::Failed(format!("plugin {plugin} does not draw `{lang}`")), out);
        };
        let request = match blocks::request_of(&lang, source) {
            Ok(request) => request,
            Err(refusal) => return (Answer::Failed(refusal.words().to_string()), out),
        };
        let answer = block_answer::of_call(live.runner.call(&call, request, now));
        settle(plugin, live, now, &mut out);
        if let Answer::Failed(words) = &answer {
            out.push(note(plugin, &format!("a `{lang}` block was not drawn: {words}")));
        }
        (answer, out)
    }

    /// Stops everything that runs and takes away everything that it drew: the window is going, or its half is.
    pub fn stop_all(&mut self) -> Vec<EngineEffect> {
        let mut out = Vec::new();
        for (id, mut live) in std::mem::take(&mut self.live) {
            live.runner.stop();
            out.extend(live.door.clear());
            out.push(note(&id, "stopped: the window closed"));
        }
        out
    }

    /// How each plugin of this computer that is on stands, as the card of the plugin must say it: running, or failed with the words (the code's own failure, or why the plan left it out).
    pub fn standings(&self) -> BTreeMap<String, PluginStatus> {
        let mut all: BTreeMap<String, PluginStatus> = self.live.iter().map(|(id, live)| (id.clone(), live.runner.status())).collect();
        for left in &self.left_out {
            all.entry(left.id.clone()).or_insert_with(|| PluginStatus::Failed(left.why.clone()));
        }
        all
    }
}

/// What one plugin has done since the host last looked: what it printed (to its log), what it asked of the window (the effects of its engine, with the calls the engine refused written
/// to the log), and how it stands. The code that is down takes with it what it had drawn.
fn settle(id: &str, live: &mut Live, now: Instant, out: &mut Vec<EngineEffect>) {
    if live.runner.starts() != live.log_of.0 {
        live.log_of = (live.runner.starts(), 0);
    }
    let (lines, total) = live.runner.printed_since(live.log_of.1);
    live.log_of.1 = total;
    out.extend(lines.into_iter().map(|line| EngineEffect::Log { id: id.to_string(), line: format!("[luau] {line}") }));
    let heard = live.door.hear_at(now);
    let up = live.runner.standing() == Standing::Running;
    // A chip or a document that the code drew in a load that failed, or that came as it went down, is not shown: it would be gone again the next moment.
    out.extend(heard.effects.into_iter().filter(|effect| up || !draws(effect)));
    out.extend(heard.refused.into_iter().map(|refused| note(id, &format!("{} was refused: {}: {}", refused.call, refused.code, refused.words))));
    if !up {
        out.extend(live.door.clear());
    }
    let reason = match live.runner.standing() {
        Standing::Waiting { reason, .. } | Standing::Failed { reason } => Some((live.runner.starts(), reason)),
        _ => None,
    };
    if reason != live.said {
        if let Some((_, reason)) = &reason {
            out.push(note(id, &format!("stopped: {reason}")));
        }
        live.said = reason;
    }
}

/// Whether `effect` puts something into the window that stays: a chip, or the document of a panel.
fn draws(effect: &EngineEffect) -> bool {
    matches!(effect, EngineEffect::PlaceSet { .. } | EngineEffect::PanelNews { .. } | EngineEffect::PanelClosed { .. })
}
