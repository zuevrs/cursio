//! What a Manager's agent is told when a helper of it ends without having said that it finished (`research60` I08): its pane is closed, its program
//! ends, the agent in its shell stops and the shell is back, or the server that held it stopped. A helper that says it is done or has failed
//! reaches its Manager by the report of that state (`propagate_to_parent_with`); these four are what no word of the helper tells, so a Manager
//! that waited for the helper was left waiting, and the Board and the windows were the only ones that knew.
//!
//! Each is ONE line with the cause, through the doors that the other reports of a helper use: a Thread gets a `SubagentWake` that carries the
//! report and a note, a Terminal gets the report in its inbox, which tells it when it is idle and nobody types (`flush_parent_inbox_locked`). The
//! line is a report that does not change the helper's state (`ChildReport::said`), so a merged message never calls a helper that was closed
//! "finished". The helper's own wake mode is kept (`WakeMode::Off` is told nothing), and so is a live `cursio wait` on it, which hears the end
//! itself (the pane is gone, or ended).
//!
//! It is told only for a helper that was AT WORK (`Working` or `Waiting`) at that moment, which is what `PaneInner::at_work` says: one that had
//! finished said so, and one that never spoke has the failed start of its Manager's own `agent start` to say it (that command closes the dead
//! pane, which is no end for the Manager to be told of twice). What is told ends the work (the status goes with the program), so a pane that
//! is closed after its program ended says nothing again. A helper that was lost with the server is told when its Manager comes back, because
//! only then is there an agent to tell (`tell_lost`, once for each helper: `Kin::told`).

use super::*;

/// How long after the shell of a helper is back its Manager is told that the agent in it stopped: the word that ends a turn may still come in that
/// time, and one that has come says it was told.
pub(super) const SHELL_BACK_GRACE: Duration = Duration::from_secs(2);

/// How a helper that was at work ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Ending {
    /// Its pane was closed.
    Closed,
    /// Its program ended with this code (below 0: the code is not known).
    Exited(i32),
    /// The agent that a shell ran stopped and the shell is back: the code of a program that a shell runs is not known to the server.
    Back,
    /// The server that held it stopped.
    Lost,
}

/// What a helper was when it was at work, taken under its lock before anything of it is cleared.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Was {
    /// The name its Manager knows it by.
    pub who: String,
    /// The last thing it said it was doing, in one line (`quiet::last_step`).
    pub last: Option<String>,
}

impl PaneInner {
    /// What the pane's agent was when it was at work: `Working` or `Waiting` by its own last word. None for one that is done, one that failed,
    /// and one that has said nothing: those have been told, or have nothing to tell.
    pub(super) fn at_work(&self) -> Option<Was> {
        let status = self.status.as_ref().filter(|status| matches!(status.state, AgentState::Working | AgentState::Waiting))?;
        let who = self.name.clone().or_else(|| status.agent.clone()).unwrap_or_else(|| self.process.clone());
        Some(Was { who, last: quiet::last_step(status.activity.as_deref()) })
    }
}

fn named(who: &str) -> &str {
    if who.trim().is_empty() { "agent" } else { who.trim() }
}

/// The one line that the Manager's agent is told of an ending, with the cause. Plain words: what happened, that the helper had not finished, and
/// what is left to do (read what it printed while the pane is there, the Board while it is not). The ends of the words are the ones that
/// `acp::transcript::is_subagent_wake_prompt` knows a report by.
pub(super) fn ending_words(who: &str, pane: u32, ending: Ending, last: Option<&str>) -> String {
    let who = named(who);
    let said = match (ending, last) {
        (Ending::Lost, Some(last)) => format!("; its last words were \"{last}\""),
        (_, Some(last)) => format!("; it last said it was doing: \"{last}\""),
        (_, None) => String::new(),
    };
    match ending {
        Ending::Closed => format!("pane {pane} ({who}) was closed before it finished{said}. It is gone: nothing more will come from it."),
        // A program that ends well with no word that it was done is not one that failed: it did not say what it was.
        Ending::Exited(0) => {
            format!("pane {pane} ({who}) exited with code 0 without saying it was done{said} (read what it printed: cursio read {pane})")
        }
        Ending::Exited(code) if code > 0 => {
            format!("pane {pane} ({who}) exited with code {code} before it finished{said} (read what it printed: cursio read {pane})")
        }
        Ending::Exited(_) => {
            format!("pane {pane} ({who}) ended before it finished{said}; its exit code is not known (read what it printed: cursio read {pane})")
        }
        Ending::Back => format!(
            "pane {pane} ({who}) stopped before it finished: the agent is no longer running and its shell is back{said} (read what it printed: cursio read {pane})"
        ),
        Ending::Lost => format!(
            "pane {pane} ({who}) was lost before it finished: the server that held it stopped{said}. It is gone: the user can bring it back from the Board."
        ),
    }
}

/// What the Manager's Thread keeps as the note of the same event: one short line.
pub(super) fn ending_note(who: &str, ending: Ending) -> String {
    let who = named(who);
    match ending {
        Ending::Closed => format!("{who} was closed before it finished"),
        Ending::Exited(0) => format!("{who} exited with code 0 without saying it was done"),
        Ending::Exited(code) if code > 0 => format!("{who} exited with code {code} before it finished"),
        Ending::Exited(_) => format!("{who} ended before it finished"),
        Ending::Back => format!("{who} stopped before it finished: its shell is back"),
        Ending::Lost => format!("{who} was lost: the server that held it stopped"),
    }
}

impl Server {
    /// Tells the Manager of `child` how it ended, in one line. `was` is what the helper was, taken before its status was cleared. A helper that has no
    /// Manager, or whose Manager is gone, has none to tell; one that its Manager asked never to be woken by is told to the windows only.
    pub(super) fn tell_ending(&self, child: &Pane, was: Was, ending: Ending, now: Instant) {
        let Some(parent) = child.parent().filter(|&parent| parent != child.id) else {
            return;
        };
        // A good end is the one that `Stuck` holds back, and this is not one.
        if !child.wake_mode().wakes(AgentState::Error) {
            return;
        }
        let said = ending_words(&was.who, child.id, ending, was.last.as_deref());
        self.hand_ending_to(parent, child.id, was.who.as_str(), said, ending_note(&was.who, ending), now);
    }

    /// The door of an ending: a Thread is woken with the line and a note, a Terminal has the line in its inbox. The helper's lock is not held, as
    /// in `tell_parent`.
    fn hand_ending_to(&self, parent_id: u32, child: u32, who: &str, said: String, note: String, now: Instant) {
        let Some(parent) = self.pane(parent_id) else {
            return;
        };
        // A Manager that is in `cursio wait` on the helper hears the end from the command itself: it is not typed to a second time.
        let waited = self.is_waiting_on(parent_id, child);
        let report = ChildReport {
            child_pane: child,
            child_name: named(who).to_string(),
            state: AgentState::Working,
            duration: Duration::ZERO,
            detail: String::new(),
            at: now,
            folder: None,
            said: Some(said),
            wait: None,
        };
        let parent_inner = lock(&parent.inner);
        if parent.chat.is_some() {
            if parent_inner.chat_over {
                return;
            }
            let wake = wire::SubagentWake {
                parent_pane: parent_id,
                child_pane: child,
                child_name: Some(report.child_name.clone()),
                state: AgentState::Working,
                message: Some(note),
                ask: None,
                report: Some(format_single_child_report(&report, 0)),
                waited,
            };
            parent.write(crate::chat::input_command(&crate::chat::Input::SubagentWake(wake)).into_bytes());
        } else if !waited {
            lock(&self.parent_reports).entry(parent_id).or_default().enqueue(report);
            self.flush_parent_inbox_locked(&parent, &parent_inner, now);
        }
    }

    /// The agent in the shell of `pane` stopped (the shell is in front again, `watch_panes`), with the helper at work: told after `grace`, and
    /// only if no word of the helper came in that time. The agent's last word, a Done, may be on its way after the shell is back; one that has
    /// come says it was told, and this says nothing then.
    pub(super) fn tell_shell_back(self: &Arc<Self>, pane: &Arc<Pane>, was: Was, grace: Duration) {
        let (server, pane) = (self.clone(), pane.clone());
        // With no thread to wait in it is not told: a word that is early could be wrong, and the Board and the windows still say it.
        let _ = std::thread::Builder::new().name("helper ended".into()).spawn(move || {
            std::thread::sleep(grace);
            server.tell_shell_back_now(&pane, was);
        });
    }

    /// The part of `tell_shell_back` that comes after the grace: nothing if the pane has spoken since, or is gone.
    pub(super) fn tell_shell_back_now(&self, pane: &Arc<Pane>, was: Was) {
        if self.pane(pane.id).is_none() {
            return;
        }
        {
            let inner = lock(&pane.inner);
            // Gone, or spoke since, or no longer at its prompt (the person started the agent again in that time): there is nothing to tell.
            if inner.exited.is_some() || inner.status.is_some() || inner.shell_in_front_at.is_none() {
                return;
            }
        }
        self.tell_ending(pane, was, Ending::Back, Instant::now());
    }

    /// A Manager that is back (its agent said its session, which the person marked): the helpers it started that the server LOST while they were at
    /// work are told to it, once each, in one line. They are not told earlier because there was no agent to tell: the old server and its panes are
    /// gone. Called by the watch of the panes for a pane that is a Manager, which costs a Manager one lock of its own and one of the memory.
    pub(super) fn tell_lost(&self, manager: &Pane, now: Instant) {
        for kin in self.lineage_lost_for(manager) {
            let who = if kin.name.is_empty() { kin.agent_name().unwrap_or_default() } else { kin.name.clone() };
            let said = ending_words(&who, kin.pane, Ending::Lost, quiet::last_step(kin.said.as_deref()).as_deref());
            self.hand_ending_to(manager.id, kin.pane, &who, said, ending_note(&who, Ending::Lost), now);
        }
    }
}
