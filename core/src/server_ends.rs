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
//! finished said so. One that never spoke at all is told on its own (`Unstarted`, `night_manager_helpers_hostile`): its Manager's `agent start`
//! used to say how its start failed, but with a prompt (and since b1634, with none) the call returns as soon as the pane is there, so a program that
//! is not installed or dies at its first word ended for nobody, and a Manager that waited to be woken slept for ever. It is told once the program of the
//! start line is over and after the same short grace as the others, so that a start call that closes the dead pane itself is not told of twice. What
//! is told ends the work (the status goes with the program), so a pane that is closed after its program ended says nothing again. A helper that was lost with the server is told when its Manager comes back, because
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
    /// The program of its start line is over and the agent in it never said anything: it never began, or it began and ended with no word (`Unstarted`).
    Unstarted,
}

/// Whether the Manager of a helper is owed the word that the program of its start line ended before its agent said anything. A pane that was started
/// with a line that names an agent, by a Manager, is `Owed` until that is told, or the agent speaks.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Unstarted {
    /// The pane has no Manager, or its line names no agent (a command in a pane), or what was owed has been told: nothing is owed.
    #[default]
    Not,
    /// The line named an agent and nothing of it was told.
    Owed,
    /// The look of the watch found the line over and the telling is on its way, after the grace (`Server::tell_unstarted_now` tells it once).
    Told,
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

    /// Whether this pane's Manager is owed the word that its agent never began (`Unstarted`): the line that started it named an agent, the agent
    /// has said nothing, ever, and the program of the line is over (the shell is idle at its prompt a grace after the line, `start_line_is_over`, or the
    /// pane's own program ended). True once: the pane is marked told. Asked at each look of `watch_panes` and when a program ends.
    pub(super) fn unstarted_to_tell(&mut self) -> bool {
        if self.unstarted != Unstarted::Owed || self.status.is_some() || self.last_status_at.is_some() {
            return false;
        }
        if self.exited.is_none() && !self.start_line_is_over() {
            return false;
        }
        self.unstarted = Unstarted::Told;
        true
    }

    /// What a helper that never began was, for its Manager's line: the name it is known by, and no last step (it took none).
    fn was_unstarted(&self) -> Was {
        let who = self.name.clone().unwrap_or_else(|| self.process.clone());
        Was { who, last: None }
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
        // A status that Windows ended the program with (a crash, a library that was not found) is known, and is said in the words of every other line of a program's end (`acp::exit_words`).
        Ending::Exited(code) if crate::acp::is_system_status(code) => format!(
            "pane {pane} ({who}) ended before it finished (exit code {}){said} (read what it printed: cursio read {pane})",
            crate::acp::exit_words(code)
        ),
        Ending::Exited(_) => {
            format!("pane {pane} ({who}) ended before it finished{said}; its exit code is not known (read what it printed: cursio read {pane})")
        }
        Ending::Back => format!(
            "pane {pane} ({who}) stopped before it finished: the agent is no longer running and its shell is back{said} (read what it printed: cursio read {pane})"
        ),
        Ending::Lost => format!(
            "pane {pane} ({who}) was lost before it finished: the server that held it stopped{said}. It is gone: the user can bring it back from the Board."
        ),
        // Not "never came up": an agent that has no hooks runs well and says nothing either. What is known is that its program is over, and that it said nothing.
        Ending::Unstarted => format!(
            "pane {pane} ({who}) ended without a word: the program it was started with is over and it never said anything (read what it printed: cursio read {pane})"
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
        Ending::Exited(code) if crate::acp::is_system_status(code) => format!("{who} ended before it finished (exit code {})", crate::acp::exit_words(code)),
        Ending::Exited(_) => format!("{who} ended before it finished"),
        Ending::Back => format!("{who} stopped before it finished: its shell is back"),
        Ending::Lost => format!("{who} was lost: the server that held it stopped"),
        Ending::Unstarted => format!("{who} ended without a word: its program is over and it never said anything"),
    }
}

impl Server {
    /// Tells the Manager of `child` how it ended, in one line. `was` is what the helper was, taken before its status was cleared. A helper that has no
    /// Manager, or whose Manager is gone, has none to tell; one that its Manager asked never to be woken by is told to the windows only.
    pub(super) fn tell_ending(&self, child: &Pane, was: Was, ending: Ending, now: Instant) {
        let Some(parent) = child.parent().filter(|&parent| parent != child.id) else {
            return;
        };
        // What a Manager counts of its helpers (`status.subagents`: the rail's `1 subagent`, and a Manager that has no word of its own is `Working` while one is
        // not done) is told that this one is over, as `close_pane` tells it for a pane that closes: it stayed at work for as long as the Manager stood.
        if matches!(ending, Ending::Back | Ending::Unstarted | Ending::Exited(_)) {
            self.mark_helper_over(parent, child.id);
        }
        // The row of a helper whose program ended with the pane still there (its shell is back) says `Ended` in the bar and the feed of its Manager, as it does for
        // a pane that closed or exited (`pane_exited`, `close_pane`); without this it said `Started` for as long as the pane stood, over a Thread that said it was over.
        if matches!(ending, Ending::Back | Ending::Unstarted) {
            let called = lock(&child.inner).name.clone().unwrap_or_default();
            self.note_feed(parent, child.id, &called, FeedKind::Ended, None, None);
        }
        // A good end is the one that `Stuck` holds back, and this is not one.
        if !child.wake_mode().wakes(AgentState::Error) {
            return;
        }
        let said = ending_words(&was.who, child.id, ending, was.last.as_deref());
        self.hand_ending_to(parent, child.id, was.who.as_str(), said, ending_note(&was.who, ending), now);
    }

    /// The helper `child` of `parent_id` is over: its note among the helpers of the Manager is done (a note that is not there stays out), and a Manager whose
    /// status is only what its helpers make of it is `Done` when none is left at work. The helper's lock is not held.
    fn mark_helper_over(&self, parent_id: u32, child: u32) {
        let Some(parent) = self.pane(parent_id) else {
            return;
        };
        let done = SubagentNote { id: format!("pane-{child}"), name: None, task: None, activity: None, done: true };
        let mut parent_inner = lock(&parent.inner);
        self.apply_helper(&parent, &mut parent_inner, &done);
        self.refresh_parent_subagent_status(&parent, &mut parent_inner);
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
            background: 0,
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
                background: 0,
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

    /// The agent that a helper's start line ran never said a word and its program is over (`PaneInner::unstarted_to_tell`): told after `grace`, and only if
    /// the pane is still there and has said nothing in that time. The start call of the Manager closes a pane that failed to come up when it waits for it,
    /// and that is the Manager's own answer: this says nothing then.
    pub(super) fn tell_unstarted(self: &Arc<Self>, pane: &Arc<Pane>, grace: Duration) {
        let (server, pane) = (self.clone(), pane.clone());
        // With no thread to wait in it is not told, as for `tell_shell_back`: the Board and the windows still say it.
        let _ = std::thread::Builder::new().name("helper never began".into()).spawn(move || {
            std::thread::sleep(grace);
            server.tell_unstarted_now(&pane);
        });
    }

    /// The part of `tell_unstarted` that comes after the grace: nothing if the pane is gone, has spoken since, or has a program in front again. What the
    /// look of the watch found (`Told`) is told here once, and is owed no more after.
    pub(super) fn tell_unstarted_now(&self, pane: &Arc<Pane>) {
        if self.pane(pane.id).is_none() {
            return;
        }
        let was = {
            let mut inner = lock(&pane.inner);
            if inner.unstarted != Unstarted::Told {
                return;
            }
            inner.unstarted = Unstarted::Not;
            if inner.status.is_some() || inner.last_status_at.is_some() || (inner.exited.is_none() && inner.shell_in_front_at.is_none()) {
                return;
            }
            inner.was_unstarted()
        };
        self.tell_ending(pane, was, Ending::Unstarted, Instant::now());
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
