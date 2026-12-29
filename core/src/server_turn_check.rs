//! The check of a turn at its end, on the server's side (`b1508`, his A828: «проверка после хода»).
//!
//! A plugin that says `checks_turns = true` in its manifest is asked, when an agent's turn ends, whether the turn may be called Done
//! (`plugin_host::turn_asks`, `turn_check`). It may HOLD it with a reason and may allow nothing else. What the server does with the answer is here:
//!
//! - The Done that an agent says is KEPT for at most two seconds while the plugins are asked (`Phase::Checking`): the pane stays as it was
//!   (at work) and no window is told anything, so a person is never told `Finished` and then `Held`.
//! - All pass, or nobody answers, or no plugin checks: the Done is said as it was, once (`apply_said`). With no plugin that checks, the word never
//!   waits at all: the check costs a turn that ends nothing.
//! - One holds: the pane `Needs you`, the existing waiting state with no new colour, in the words `Held by <plugin>: <reason>` (the second line of
//!   the rail says what the pane says), and every window is told the hold (`Reply::TurnHold`) so that the Thread can say it under its last row.
//!   The Done stays kept (`Phase::Held`). `ask` is a hold that the Thread also asks `Done?` about, with `Done anyway` and `Tell the agent`.
//! - The ONE way a hold goes, besides the agent beginning a new turn, is the person's own `Done anyway` (`Request::TurnRelease`): the kept Done is
//!   said then, and the turn counts done. A plugin has no call that says it (`plugin_proto::HostCall`), cannot answer an agent's ask, and cannot
//!   take back another plugin's hold: the plugins are asked together and the strictest answer is the one that stands (`turn_check::strictest`).
//!
//! What the agent says for itself ends the keeping, as it ends a Done kept for a helper (`server_held`): a new prompt, a tool of its own, a
//! failure. The same Stop told twice (a second reporter), and the notice that an agent is waiting for the person after it stopped (Claude Code says
//! it a minute after a Stop), add nothing to a turn that is being checked or held, and are not applied.

use super::*;
use crate::checkpoint;
use crate::turn_check::{self, Outcome, Verdict};
use std::sync::atomic::AtomicU32;

/// How long a Done may be kept for the plugins before the server stops waiting by itself: the host answers within `turn_check::ASK_WAIT`, and a
/// read of the checkpoints (`READ_WAIT`) comes first. A host that was lost in between is a pass.
const STALE_AFTER: Duration = Duration::from_secs(6);

/// The most that the server waits for the checkpoints to name the files of the turn: a project that takes longer to read has none named.
const READ_WAIT: Duration = Duration::from_millis(700);

/// A turn that ended in a checkpoint this recently is the turn that is checked, when its end was made before the Stop was heard.
const JUST_ENDED: i64 = 60;

/// Where a pane stands in the check of its turn end.
#[derive(Default)]
pub(super) enum Phase {
    /// No check: a turn that ends is Done as it always was.
    #[default]
    Idle,
    /// The Done is kept and the plugins are being asked: `said` is the word that is applied if they pass, and `since` when the ask began.
    Checking { token: u64, said: Said, since: Instant },
    /// A plugin holds the turn: the pane waits for the person, and `said` is the Done that `Done anyway` says.
    Held { said: Said, hold: wire::TurnHold },
}

impl Phase {
    /// Whether the end of a turn is kept (being checked, or held).
    fn keeps(&self) -> bool {
        !matches!(self, Phase::Idle)
    }
}

/// Counts the turn ends that were asked about, so that each has a token of its own.
static ASKS: AtomicU32 = AtomicU32::new(1);

/// The token of a turn end: the pane in the high half, so that the answer finds the pane, and a number that is never given twice in the low half.
fn token_of(pane: u32) -> u64 {
    (u64::from(pane) << 32) | u64::from(ASKS.fetch_add(1, Ordering::Relaxed))
}

fn pane_of(token: u64) -> u32 {
    (token >> 32) as u32
}

impl Server {
    /// Where an agent's word ends up when it is applied: the end of a turn is kept for the plugins that check turns, and every other word is said as
    /// it was (`apply_told`, `release_held`).
    pub(super) fn say_or_check(&self, pane: &Pane, inner: &mut PaneInner, said: Said) {
        if let Some(said) = self.check_gate(pane, inner, said) {
            self.apply_said(pane, inner, said);
        }
    }

    /// The word, when it is to be said now; none when the check took it (kept for the plugins, or a repeat that adds nothing).
    fn check_gate(&self, pane: &Pane, inner: &mut PaneInner, said: Said) -> Option<Said> {
        let ends_turn = said.state == Some(AgentState::Done) && said.task.is_none() && said.subagent.is_none();
        if inner.turn_check.keeps() {
            // A name or a helper's step is not a word of the turn, and a word of it ends the keeping where `apply_said` takes it.
            let of_the_turn = !said.is_a_name() && !(said.state.is_none() && said.subagent.is_some());
            let repeat = ends_turn;
            let idle_notice = matches!(inner.turn_check, Phase::Held { .. }) && said.state == Some(AgentState::Waiting) && said.subagent.is_none();
            if of_the_turn && (repeat || idle_notice) {
                return None;
            }
            return Some(said);
        }
        if !ends_turn || inner.exited.is_some() {
            return Some(said);
        }
        // No plugin checks turns: the word is said at once, as it always was.
        let Some(handle) = lock(&self.plugins).clone().filter(|handle| handle.checkers() > 0) else { return Some(said) };
        let token = token_of(pane.id);
        let agent = said.agent.clone().or_else(|| inner.status.as_ref().and_then(|status| status.agent.clone()));
        let summary = said.message.clone();
        let cwd = inner.cwd.clone();
        inner.turn_check = Phase::Checking { token, said, since: Instant::now() };
        ask(handle, token, pane.id, cwd, agent, summary);
        None
    }

    /// The host's answer for the turn end `token`: the strictest of what the plugins said. An answer that finds no turn that waits for it (the agent
    /// spoke in the meantime, or the server gave up waiting) is for nobody.
    pub(super) fn turn_check_done(&self, token: u64, outcome: Outcome) {
        let Some(pane) = self.pane(pane_of(token)) else { return };
        let mut guard = lock(&pane.inner);
        let inner = &mut *guard;
        if !matches!(&inner.turn_check, Phase::Checking { token: kept, .. } if *kept == token) {
            return;
        }
        let Phase::Checking { said, .. } = std::mem::take(&mut inner.turn_check) else { return };
        self.end_check(&pane, inner, said, outcome);
    }

    /// The end of a check, with the Done that was kept and what the plugins came to.
    fn end_check(&self, pane: &Pane, inner: &mut PaneInner, said: Said, outcome: Outcome) {
        if inner.exited.is_some() {
            return;
        }
        if !outcome.verdict.holds() {
            self.apply_said(pane, inner, said);
            return;
        }
        let line = turn_check::line(&outcome.plugin, &outcome.reason);
        let hold = wire::TurnHold { plugin: outcome.plugin, reason: outcome.reason, ask: outcome.verdict == Verdict::Ask };
        // The pane waits for the person: the existing state, in the words of the hold, typed as a question so that the rail and the cards say it as they say one.
        let waits = Said { state: Some(AgentState::Waiting), message: Some(line.clone()), act: Some(Note::Asks(line)), ..Said::nothing() };
        self.apply_said(pane, inner, waits);
        inner.turn_check = Phase::Held { said, hold: hold.clone() };
        self.tell_turn_hold(pane.id, Some(hold));
    }

    /// The agent spoke for itself (`apply_said`): a Done that was kept for the plugins is not what it says now, and a hold is over.
    pub(super) fn forget_turn_check(&self, pane: &Pane, inner: &mut PaneInner) {
        if matches!(std::mem::take(&mut inner.turn_check), Phase::Held { .. }) {
            self.tell_turn_hold(pane.id, None);
        }
    }

    /// The person said `Done anyway` to the hold on `pane` (`Request::TurnRelease`): the Done that was kept is said now, once, as the agent said it.
    pub(super) fn turn_release(&self, pane_id: u32) -> Result<(), String> {
        let Some(pane) = self.pane(pane_id) else { return Err("no such pane".to_string()) };
        let mut guard = lock(&pane.inner);
        let inner = &mut *guard;
        match std::mem::take(&mut inner.turn_check) {
            Phase::Held { said, .. } => {
                self.tell_turn_hold(pane_id, None);
                self.apply_said(&pane, inner, said);
                Ok(())
            }
            other => {
                inner.turn_check = other;
                Err("the turn of this pane is not held".to_string())
            }
        }
    }

    /// Tells every window that a hold stands on `pane` (`hold`), or is gone (none).
    fn tell_turn_hold(&self, pane: u32, hold: Option<wire::TurnHold>) {
        let frame = Arc::new(wire::control(&Reply::TurnHold { pane, hold }));
        let windows = lock(&self.clients).clone();
        for client in windows {
            if client.outside {
                client.send(frame.clone());
            }
        }
    }

    /// The holds that stand, as the windows are told them when they join.
    pub(super) fn turn_holds(&self) -> Vec<Reply> {
        let panes: Vec<Arc<Pane>> = lock(&self.panes).values().cloned().collect();
        panes
            .iter()
            .filter_map(|pane| match &lock(&pane.inner).turn_check {
                Phase::Held { hold, .. } => Some(Reply::TurnHold { pane: pane.id, hold: Some(hold.clone()) }),
                _ => None,
            })
            .collect()
    }

    /// A Done that has been kept for the plugins longer than the host can have taken (it was lost, or never asked) is said as it was: the check fails
    /// open, and a pane is never kept from its Done by a host that is not there.
    pub(super) fn watch_turn_check(&self, pane: &Pane) {
        let mut guard = lock(&pane.inner);
        let inner = &mut *guard;
        if !matches!(&inner.turn_check, Phase::Checking { since, .. } if since.elapsed() >= STALE_AFTER) {
            return;
        }
        if let Phase::Checking { said, .. } = std::mem::take(&mut inner.turn_check) {
            self.end_check(pane, inner, said, Outcome::pass());
        }
    }
}

/// Asks the plugin host about the turn that ended, off the pane's lock: the files that the turn changed are read from the checkpoints first, and the
/// host answers through `HostBackend::turn_checked`.
fn ask(handle: crate::plugin_host::Handle, token: u64, pane: u32, cwd: Option<String>, agent: Option<String>, summary: Option<String>) {
    let _ = std::thread::Builder::new().name("turn check".into()).spawn(move || {
        let changed = changed_files(cwd.as_deref(), pane);
        let params = turn_check::params_of(pane, crate::plugin_host::now_ms(), agent.as_deref(), cwd.as_deref(), summary.as_deref(), &changed);
        handle.check_turn(token, params);
    });
}

/// The files that the turn changed, as far as the pane's checkpoints know them: the start of its latest turn against its end, or against the files as
/// they are now while the end is not made yet. None where no checkpoint is kept for the pane, and none where reading them takes longer than
/// `READ_WAIT`: the answer to a plugin is never held up by a big project. Nothing is made: a folder that keeps no checkpoints gets no store from this.
fn changed_files(cwd: Option<&str>, pane: u32) -> Vec<String> {
    let Some(root) = cwd.map(std::path::PathBuf::from).filter(|root| root.is_dir()) else { return Vec::new() };
    let (told, heard) = mpsc::channel();
    let _ = std::thread::Builder::new().name("turn files".into()).spawn(move || {
        let _ = told.send(files_of_the_last_turn(&root, &checkpoint::scope_of_pane(pane)));
    });
    heard.recv_timeout(READ_WAIT).ok().flatten().unwrap_or_default()
}

/// Whether the checkpoints of this folder can be read without making a store: it is in a git repository, or an ordinary folder that has its shadow store.
fn is_kept_here(root: &std::path::Path) -> bool {
    checkpoint::Repo::open(root, &checkpoint::Limits::default()).is_ok()
        || crate::os_fs::canonical(root).is_ok_and(|top| checkpoint::shadow_git_dir_in(&checkpoint::shadows_dir(), &top).join("HEAD").is_file())
}

fn files_of_the_last_turn(root: &std::path::Path, scope: &str) -> Option<Vec<String>> {
    if !is_kept_here(root) {
        return None;
    }
    let turns = checkpoint::turns(root, scope).ok()?;
    let last = turns.last()?;
    let start = last.start.as_ref()?;
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |since| since.as_secs() as i64);
    let end_tree = match &last.end {
        None => checkpoint::tree_now(root).ok()?,
        Some(end) if now - end.at <= JUST_ENDED => end.tree.clone(),
        Some(_) => return None,
    };
    // A turn that ended is read without what git brought in meanwhile (a pull, a rebase, a checkout).
    let from = match &last.end {
        Some(end) => checkpoint::turn_base(root, start, end),
        None => start.tree.clone(),
    };
    let changes = checkpoint::turn_diff(root, &from, &end_tree).ok()?;
    Some(changes.into_iter().map(|change| change.path).collect())
}
