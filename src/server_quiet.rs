//! A helper that has shown nothing for 15 minutes: its parent is told ONCE for the quiet spell, and the windows say how long on its card.
//!
//! A helper that hangs shows `Working` for ever, and a parent is woken only when a helper asks, finishes or fails. A pane that HAS A PARENT
//! (it was started with `agent_start`, `worktree_new` or `spawn` under a Manager), is `Working`, and has printed nothing for `HELPER_QUIET_AFTER`
//! is QUIET. Silence is `PaneInner::silence`, the very measure `explain` gives `cursio wait --state stalled` (whose own default of 120 s stays),
//! so the two never disagree about what silence is.
//!
//! The words say what is known and no more: `NAME has shown nothing for 15 minutes`, and the last thing the helper said it was doing when it
//! said one. Never "hung" or "stuck": a long build is quiet and fine. Cursio does nothing for the helper; it never ends or restarts it.
//!
//! Nothing new runs for it. The watch of the panes already comes by every pane every 0.7 s (`watch_panes`), and `Server::watch_quiet` is one
//! more look there: a pane with no parent costs one lock of its parent's number and no more, and a server with forty panes and no helper does
//! no other new work at rest. A deadline for each helper that a one-shot timer fires would be a thread or a timer for each; the tick is free.
//!
//! The spell ends, and the next one may be told, when the pane prints (its silence is short again) or leaves `Working` (it asks, ends, or is
//! closed). The parent is told through the doors the other reports of a helper use: a Thread as a `SubagentWake` (the engine reads one that
//! carries a report and no change of state, `on_subagent_wake`), a Terminal through its inbox of `[cursio]` reports, which tells it only when
//! it is idle and nobody types (`flush_parent_inbox_locked`), as for a helper that finished. The windows learn how long from `Reply::Info`
//! (`quiet`), once for each whole minute.

use super::*;
use crate::switch_timeline::Stage;
use std::sync::OnceLock;

/// How long a helper must have shown nothing before it is quiet. Fifteen minutes: a build, a test run or a model that thinks for a long
/// time is quiet for less than that and is fine; a helper that says nothing for longer is one its Manager should be told of once. A test does
/// not wait that long (`quiet_after`).
pub(super) const HELPER_QUIET_AFTER: Duration = Duration::from_secs(15 * 60);

/// The limit: `HELPER_QUIET_AFTER`, or what the environment says for a script that cannot wait for it (`CURSIO_HELPER_QUIET_AFTER_MS`, read
/// once, as `server_light::light_after` is).
pub(super) fn quiet_after() -> Duration {
    static AFTER: OnceLock<Duration> = OnceLock::new();
    *AFTER.get_or_init(|| {
        std::env::var("CURSIO_HELPER_QUIET_AFTER_MS")
            .ok()
            .and_then(|ms| ms.trim().parse().ok())
            .map_or(HELPER_QUIET_AFTER, Duration::from_millis)
    })
}

/// What the server keeps of the quiet spell of one pane.
#[derive(Default)]
pub(super) struct Quiet {
    /// The parent was told of the spell the pane is in.
    pub(super) told: bool,
    /// The whole minutes of silence that the windows were last told, none while the pane is not quiet.
    pub(super) shown: Option<u64>,
    /// What the windows were last told of a file that this pane's Worktree shares with another helper's (`server_overlap`).
    pub(super) same_file: Option<wire::SameFile>,
}

/// Whether a pane is quiet, and for how many whole minutes: it works, its program has not ended, and it has printed nothing for `after`.
pub(super) fn minutes_quiet(working: bool, exited: bool, silence: Duration, after: Duration) -> Option<u64> {
    (working && !exited && silence >= after).then_some(silence.as_secs() / 60)
}

/// How long, as the words of a report say it: whole minutes from a minute, seconds before (only a script that shortened the limit sees those).
pub(super) fn silence_words(secs: u64) -> String {
    match secs / 60 {
        0 => format!("{secs} second{}", if secs == 1 { "" } else { "s" }),
        1 => "1 minute".to_string(),
        minutes => format!("{minutes} minutes"),
    }
}

/// The last thing a helper said it was doing, in one line with the secrets taken out: the last line of its activity that has anything in it.
pub(super) fn last_step(activity: Option<&str>) -> Option<String> {
    const MOST: usize = 120;
    let redacted = crate::report::redact(activity?.trim());
    let line = redacted.lines().map(str::trim).rfind(|line| !line.is_empty())?;
    if line.chars().count() <= MOST {
        return Some(line.to_string());
    }
    Some(format!("{}\u{2026}", crate::graphemes::head(line, MOST - 1)))
}

/// The sentence the Manager's Thread keeps as a note: `builder has shown nothing for 15 minutes`, and what it last said it was doing.
pub(super) fn note_words(who: &str, silence_secs: u64, step: Option<&str>) -> String {
    let said = step.map(|step| format!("; it last said it was doing: {step}")).unwrap_or_default();
    format!("{who} has shown nothing for {}{said}", silence_words(silence_secs))
}

/// Whether a Thread that was last heard in `stage` has come up: its agent said it is ready, or went on from that.
pub(super) fn came_up(stage: Stage) -> bool {
    stage >= Stage::Ready
}

/// What a helper that has shown nothing, and whose Thread has not come up, is told to its Manager as: the stage its start reached last and how long ago,
/// so that a start that is slow can be told from one that never began. The words are the note's (`not_up_note`) and the report's (`not_up_clause`).
fn not_up_reason(stage: Stage, ago_secs: u64) -> String {
    format!("its Thread has not come up: it got as far as {} ({} ago)", stage.label(), silence_words(ago_secs))
}

/// The sentence the Manager's Thread keeps as a note for a helper that has shown nothing and whose Thread has not come up.
pub(super) fn not_up_note(who: &str, silence_secs: u64, stage: Stage, ago_secs: u64) -> String {
    format!("{who} has shown nothing for {}; {}", silence_words(silence_secs), not_up_reason(stage, ago_secs))
}

/// The same as the report that a Manager is told, which names the pane as every report does (`format_child_clause`).
pub(super) fn not_up_clause(pane: u32, who: &str, silence_secs: u64, stage: Stage, ago_secs: u64) -> String {
    format!("pane {pane} ({who}) has shown nothing for {}; {} (read it: cursio read {pane})", silence_words(silence_secs), not_up_reason(stage, ago_secs))
}

/// What the server needs of a helper that has just gone quiet, to tell its parent.
struct Spell {
    parent: u32,
    who: String,
    step: Option<String>,
    silence: Duration,
    /// What was heard of the Thread in the pane (`PaneInner::thread_heard`), for a pane that is a Thread that has not ended; none for any other.
    thread: Option<Option<(Stage, Instant)>>,
}

impl Server {
    /// One look at a pane for the watch of the panes: whether it is quiet now, what the windows are told of it (once for each whole minute),
    /// and, the first time for a spell, its parent. A pane with no parent is left alone at once.
    pub(super) fn watch_quiet(&self, pane: &Arc<Pane>, after: Duration) {
        let Some(parent) = pane.parent().filter(|&parent| parent != pane.id) else {
            return;
        };
        let spell = {
            let mut inner = lock(&pane.inner);
            let working = inner.status.as_ref().is_some_and(|status| status.state == AgentState::Working);
            let silence = inner.silence();
            let minutes = minutes_quiet(working, inner.exited.is_some(), silence, after);
            let first = minutes.is_some() && !inner.quiet.told;
            inner.quiet.told = minutes.is_some();
            if inner.quiet.shown != minutes {
                inner.quiet.shown = minutes;
                let reply = pane.info_reply(&inner);
                inner.broadcast_reply(&reply);
            }
            first.then(|| Spell {
                parent,
                who: inner
                    .name
                    .clone()
                    .or_else(|| inner.status.as_ref().and_then(|status| status.agent.clone()))
                    .unwrap_or_else(|| inner.process.clone()),
                step: last_step(inner.status.as_ref().and_then(|status| status.activity.as_deref())),
                silence,
                thread: (pane.chat.is_some() && !inner.chat_over).then_some(inner.thread_heard),
            })
        };
        if let Some(spell) = spell {
            // The notes of the Thread's start are read once the lock is let go (`explain` does the same). A helper that has said what it was doing has
            // come up, whatever the notes say; one whose last stage is not known is not said to have failed to.
            let not_up = spell
                .thread
                .filter(|_| spell.step.is_none())
                .and_then(|heard| stage::of(pane.id, heard, crate::switch_timeline::unix_ms()))
                .filter(|(stage, _)| !came_up(*stage))
                .map(|(stage, ago)| (stage, ago as u64));
            self.tell_parent_quiet(pane.id, spell, not_up, Instant::now());
        }
    }

    /// Tells the parent of a quiet helper, through the door that the reports of a helper that finished use.
    fn tell_parent_quiet(&self, child: u32, spell: Spell, not_up: Option<(Stage, u64)>, now: Instant) {
        // A helper that its Manager asked never to be woken by is not told of even a quarter of an hour of silence (`wire::WakeMode::Off`).
        if self.pane(child).is_some_and(|pane| !pane.wake_mode().wakes(AgentState::Working)) {
            return;
        }
        let who = if spell.who.trim().is_empty() { "agent".to_string() } else { spell.who.trim().to_string() };
        let silence = spell.silence.as_secs();
        let note = match not_up {
            Some((stage, ago)) => not_up_note(&who, silence, stage, ago),
            None => note_words(&who, silence, spell.step.as_deref()),
        };
        let report = ChildReport {
            background: 0,
            child_pane: child,
            said: not_up.map(|(stage, ago)| not_up_clause(child, &who, silence, stage, ago)),
            child_name: who,
            state: AgentState::Working,
            duration: spell.silence,
            detail: spell.step.clone().unwrap_or_default(),
            at: now,
            folder: None,
            wait: None,
        };
        self.tell_parent(spell.parent, report, note, now);
    }

    /// Hands a report about a helper that is at work to its parent, by the door of the parent's kind: a Thread gets a `SubagentWake` that carries the
    /// report and `note` (which the engine keeps as a note and tells the model), a Terminal gets the report in its inbox, which tells it only when
    /// it is idle and nobody types. The child's lock is not held: it is taken first and the parent's second, as `propagate_to_parent_with` does.
    pub(super) fn tell_parent(&self, parent_id: u32, report: ChildReport, note: String, now: Instant) {
        let Some(parent) = self.pane(parent_id) else {
            return;
        };
        let parent_inner = lock(&parent.inner);
        if parent.chat.is_some() {
            if parent_inner.chat_over {
                return;
            }
            let wake = wire::SubagentWake {
                background: 0,
                parent_pane: parent_id,
                child_pane: report.child_pane,
                child_name: Some(report.child_name.clone()),
                state: AgentState::Working,
                message: Some(note),
                ask: None,
                report: Some(format_single_child_report(&report, 0)),
                waited: false,
            };
            parent.write(crate::chat::input_command(&crate::chat::Input::SubagentWake(wake)).into_bytes());
        } else {
            lock(&self.parent_reports).entry(parent_id).or_default().enqueue(report);
            self.flush_parent_inbox_locked(&parent, &parent_inner, now);
        }
    }
}
