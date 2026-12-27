//! The row of an agent's update: the line runs where `Update` is pressed, and the tab that `Open in Terminal` types it into is followed
//! (build139_agent_update_follows; research31c, I01).
//!
//! `Update` on the row of an agent (`update_notice.rs`, and the Agents page of Settings) runs the agent's own update line HERE (`agent_update_run.rs`): no tab
//! opens and nothing is typed. The row says `Updating`, then `Updated to 2.1.9` for a moment (`Run`, `agent_update_in_place`); only an update that needs the
//! person (a password, a question, a refusal, a failure) says so in plain words and offers `Open in Terminal`, which is what `Update` was before: the line is
//! typed into a tab of its own (`agent_update`, and a `Follow` below) and is the person's to run. `Update all` runs the rows one after the other
//! (`agent_update_all`). The rest of this file is the tab's way, which stays for that case.
//!
//! The tab's way. `Open in Terminal` types the agent's own update line into a tab of its own, and Cursio never runs an installer in a tab that nobody
//! looked at, so the line is left for the person to run: unless the person turned on `Press Return for me when I update an agent`
//! (`agent_update_return`), which presses Return as well, in the tab that was just brought to the front and for a line of plain words only
//! (`follow::is_plain`). What this adds is what comes AFTER: the window remembers the tab (its pane), reads what the pane says,
//! and the row says what goes on in the words of `update_check/follow.rs`: nothing while the line waits for Return, `Updating...` while a program
//! of it is in front of the tab's shell and while the agent's version is read again, then `Now on 2.1.9` or `Still on 2.1.3: it did not take` or
//! `The version could not be read: ...`; and one sentence if the tab is closed or ten minutes pass with the line not over. The window never reads a
//! clock of its own: the ten minutes are a task that GPUI's own timer ends, and the second reading of the version runs off the window's thread.
//!
//! The tab is heard through the one listening that every pane already has (`panes.rs`), with no listening of its own, and a tab that is
//! closed tells the window itself (`drop_pane`). Only this Mac's window has rows of agents (`update_rows` is empty in a window of a Computer,
//! whose agents are not looked at), so a follow has no computer to keep: the pane is a pane of this window.
//!
//! The Agents page of Settings says the same words on its row (b918): the window tells it what every follow says (`WorkspaceEvent::AgentUpdates`,
//! `agent_update_said`) and a page that is opened asks again. A line that nobody runs in ten minutes is no longer let go in silence: its row says once
//! `The update line was not run` (`Ending::NotRun`, b916).
//!
//! One thing is not heard (b917): a shell that says nothing of its commands (no `OSC 133`) and ran the line in less than the server's look at the
//! front says nothing at all. While the line is only typed, the tab's own silence is looked at once a second (`agent_update_watch`, a cheap
//! reading), and when the tab has printed and been quiet for `follow::QUIET` its screen is read once for the shell's prompt under the line.
//!
//! And the row does not rest on the tab alone. The end of a tab can be missed whichever way it is looked at (a prompt that is not known, a program of the
//! shell's own start taken for the line, a tab closed before the line was over), and then nothing else looks: the agent is on its new version and the row
//! says that it is not, until the next day's check. So for the ten minutes after `Update` the agent's own version is read every `follow::POLL_EVERY`
//! (`agent_update_poll`, off the window's thread, one reading at a time), and a version that is another one ends the follow with `Now on 2.1.9` at once,
//! whatever stage the tab was in and whichever end it had reached.

use super::*;
use crate::agent_update_run as run;
use crate::layout::PaneId;
use crate::terminal::TerminalEvent;
use crate::update_check::follow::{self, Ending, Front, Seen, Stage};

// A window may outlive the Settings sheet that requested an update.
// Keep weak handles only. The installer lock in agent_update_run still
// protects the worker, this prevents queuing a duplicate before it starts.
#[derive(Default)]
struct UpdateWindows(Vec<gpui_kit::WeakEntity<Workspace>>);

impl gpui_kit::Global for UpdateWindows {}

/// A feed refresh may finish while the installer is running. A failure
/// belongs to the offer and the copy that were actually tried.
#[derive(Clone, PartialEq, Eq)]
struct Attempt {
    offered: Option<String>,
    installed: Option<String>,
    file: Option<String>,
}

impl Attempt {
    fn advances(&self, now: &str) -> bool {
        match self.installed.as_deref() {
            Some(old) => crate::update_version::is_newer(old, now),
            None => crate::update_version::is_version(now) || crate::update_version::is_dated_build(now),
        }
    }

    fn completes(&self, now: &str) -> bool {
        self.advances(now) && run::reaches(self.offered.as_deref(), now)
    }

    fn accepts(&self, record: &crate::update_check::Record, key: &str, now: &str) -> bool {
        let current = record.agents.iter().find(|look| look.key == key).map(|look| look.installed.as_str());
        run::accepts(self.installed.as_deref(), current, self.file.as_deref() == record.file_of(key), now)
    }

    fn of(record: &crate::update_check::Record, key: &str) -> Self {
        Self {
            offered: crate::update_check::agents::offered(record, key),
            installed: record.agents.iter().find(|look| look.key == key).map(|look| look.installed.clone()),
            file: record.file_of(key).map(str::to_owned),
        }
    }
}

/// Retire the manual fallback for this card only. The previous stamp
/// describes the old copy, so force a fresh probe after reopening too.
fn remember_verified(record: &mut crate::update_check::Record, key: &str, now: &str) {
    let Some(look) = record.agents.iter_mut().find(|look| look.key == key) else { return };
    look.installed = now.to_owned();
    record.unstick(key);
    let unrelated = |entry: &String| entry.split_once(' ').is_none_or(|(agent, _)| agent != key);
    record.agents_files.retain(unrelated);
    record.agents_by_hand.retain(unrelated);
}

/// One update that the window follows: the agent whose card has this key, the tab that its line was typed into, the version the row showed when
/// `Update` was pressed, how far it has got, and the tasks that are on their way in that stage (dropped with the follow, and replaced when the
/// stage changes), and the poll of the agent's version, which goes through every stage.
pub(super) struct Follow {
    attempt: Attempt,
    launcher: Vec<String>,
    pub(super) key: &'static str,
    pub(super) pane: PaneId,
    /// The line that was typed into the tab: the quiet watch looks for it on the screen (`follow::prompt_is_back`).
    line: String,
    /// The version that ran when `Update` was pressed, as the row showed it; none where the record did not know it.
    pub(super) before: Option<String>,
    pub(super) stage: Stage,
    /// Whether the list of the mark was open while this was over: the row has been seen, and the list's next closing lets it go.
    pub(super) seen: bool,
    /// The ten minutes of the stage (`Typed` and `Running`).
    wait: Option<Task<()>>,
    /// The second reading of the agent's version (`Reading`).
    read: Option<Task<()>>,
    /// The watch of the tab's silence while the line is only typed (`Typed`), for a line that ends before any look at the front or any mark can see it.
    watch: Option<Task<()>>,
    /// The poll of the agent's own version for the ten minutes after `Update` (`follow::POLL_EVERY`), whatever stage the tab is in: only the agent's new version
    /// puts it away, and so does the follow itself. None where the row did not know its version (there is nothing to compare with) and where no place was
    /// given to look in.
    poll: Option<Task<()>>,
    /// Whether the screen was read for the quiet that the tab is in now (`follow::is_to_be_read`).
    looked: bool,
}

/// One update that runs in place (`agent_update_run.rs`): the agent whose card has this key, the version the row showed when `Update` was pressed, and how it stands.
/// The run is a task that is dropped with the entry; what is said of a run that is over lasts until the row is seen (`Failed`, `NeedsTerminal`) or for a few moments (`Done`).
pub(super) struct Run {
    request: std::sync::Arc<()>,
    attempt: Attempt,
    launcher: Vec<String>,
    pub(super) key: &'static str,
    pub(super) state: run::State,
    /// Whether the list of the mark was open when the run came to its end or after it: the row has been seen, and the list's next closing lets it go.
    seen: bool,
    /// The line and the second reading of the agent's version after it, off the window's thread.
    task: Option<Task<()>>,
    /// The moments that `Done` is said for (`run::done_shown`), and then the row is made again from the record.
    settle: Option<Task<()>>,
    /// The Threads that asked for this update with `/upgrade` (`agent_update_from_thread`): each is told in its own line how the run came out, once. Empty for a run that the Agents page or the notice began.
    pub(super) asked_in: Vec<PaneId>,
}

/// Resolve on the worker, using exactly the launch policy of a new local
/// Thread. Never use a path from the cached record as a command.
fn selected_program(vendor: crate::vendors::VendorId, dirs: &[PathBuf], line: &[String]) -> Option<PathBuf> {
    use crate::update_check::{thread_program, thread_tie::Next};
    match thread_program::next_thread(vendor, dirs, line, &thread_program::person_says, crate::codex_bridge::is_cursio_itself()) {
        Next::Found(program) => Some(program),
        Next::Named(program) => {
            // Background checks have no interactive confirmation. An
            // adapter override can name a different tool or a script.
            let name = program.file_name()?.to_str()?;
            let spec = vendor.spec();
            crate::vendors::without_program_extension(name).eq_ignore_ascii_case(spec.tui_binary).then_some(program)
        }
        Next::Unknown => crate::agents::find(vendor.spec().tui_binary, dirs),
    }
}

/// A pinned Thread can keep using an old copy after PATH changes. Do not
/// stamp the PATH shadow or let a failed probe erase the last good reading.
pub(super) fn reread_selected(
    record: &crate::update_check::Record,
    dirs: &[PathBuf],
    skip: &[&str],
    config: &crate::config::Config,
) -> Vec<crate::update_check::reread::Reread> {
    use crate::update_check::{agents, reread::{self, Reread, Stamp}, thread_program};
    let mut snapshot = record.clone();
    let mut skipped = skip.to_vec();
    let mut pinned = Vec::new();
    for look in &record.agents {
        let Some(vendor) = crate::vendors::by_key(&look.key) else { continue };
        if vendor.spec().key != look.key {
            continue;
        }
        let spec = vendor.spec();
        if spec.version_args.is_none() || skipped.contains(&spec.key) {
            continue;
        }
        let line = thread_program::line_of(vendor, config);
        let Some(program) = selected_program(vendor, dirs, &line) else {
            skipped.push(spec.key);
            continue;
        };
        let retry = agents::offered(record, spec.key).is_some_and(|goal| record.is_stuck(spec.key, &goal) || record.is_by_hand(spec.key, &goal));
        if retry {
            // A wrapper can keep its own timestamp across a manual repair.
            snapshot.agents_files.retain(|entry| entry.split_once(' ').is_none_or(|(key, _)| key != spec.key));
        }
        if crate::agents::find(spec.tui_binary, dirs).as_ref() == Some(&program) {
            continue;
        }
        skipped.push(spec.key);
        let Some(stamp) = Stamp::of(&program) else { continue };
        if snapshot.keeps(spec.key, &stamp) {
            continue;
        }
        if !pinned.is_empty() {
            std::thread::sleep(agents::PAUSE);
        }
        let Ok(installed) = agents::read_exactly(vendor, &program) else { continue };
        if selected_program(vendor, dirs, &line).as_ref() != Some(&program) {
            continue;
        }
        pinned.push(Reread { vendor, program, file: stamp.word(), installed, channel_left: false });
    }
    let mut found = reread::reread(&snapshot, dirs, &skipped);
    found.extend(pinned);
    found
}

pub(super) fn selected_candidates(dirs: &[PathBuf], config: &crate::config::Config) -> Vec<crate::update_check::agents::Candidate> {
    crate::update_check::agents::candidates(dirs).into_iter().filter_map(|mut candidate| {
        let line = crate::update_check::thread_program::line_of(candidate.vendor, config);
        candidate.program = selected_program(candidate.vendor, dirs, &line)?;
        Some(candidate)
    }).collect()
}

impl Workspace {
    /// Only local windows sharing this check file can own the same action.
    fn update_peers(&self, cx: &Context<Self>) -> Vec<Entity<Self>> {
        if self.machine.is_some() || !self.update.keeps_file() || !self.config.check_updates() {
            return Vec::new();
        }
        let Some(open) = cx.try_global::<UpdateWindows>() else { return Vec::new() };
        open.0.iter().filter_map(|weak| weak.upgrade()).filter(|peer| {
            if peer.entity_id() == cx.entity_id() {
                return false;
            }
            let other = peer.read(cx);
            other.machine.is_none() && other.update.path == self.update.path && other.config.check_updates()
        }).collect()
    }

    pub(super) fn agent_update_elsewhere(&self, key: &str, cx: &Context<Self>) -> bool {
        self.update_peers(cx).iter().any(|peer| peer.read(cx).agent_update_busy(key))
    }

    // A typed command is already a request for the person's attention.
    // Keep ownership while Return is pending, including in another sheet.
    fn update_page_states(&self) -> Vec<follow::Said> {
        let mut said = self.agent_update_said();
        // A partial upgrade or a later offer still needs an action after
        // Settings is reopened, even if the notice has never been dismissed.
        said.retain(|row| row.status != follow::Status::Took || crate::update_check::agents::offered(&self.update.record, row.key).is_none());
        for follow in self.update.follows.iter().filter(|follow| follow.stage == Stage::Typed) {
            said.retain(|row| row.key != follow.key);
            said.push(follow::Said {
                key: follow.key,
                words: tr!("The update command is ready in Terminal.").to_string(),
                status: follow::Status::Waits,
            });
        }
        said
    }

    fn tell_update_pages(&self, cx: &mut Context<Self>) {
        let mut said = self.update_page_states();
        for peer in self.update_peers(cx) {
            for active in peer.read(cx).update_page_states().into_iter().filter(|row| matches!(row.status, follow::Status::Going | follow::Status::Waits)) {
                said.retain(|row| row.key != active.key);
                said.push(active);
            }
        }
        cx.emit(WorkspaceEvent::AgentUpdates(said));
        cx.emit(WorkspaceEvent::AgentVersions(self.update.record.clone()));
    }

    /// Apply just the completed card. A different launcher, file or newer
    /// local reading in another window must win over the delayed result.
    fn share_agent_result(&self, key: &'static str, attempt: Attempt, cx: &mut Context<Self>) {
        let peers = self.update_peers(cx);
        if peers.is_empty() {
            return;
        }
        let record = &self.update.record;
        let result = Attempt::of(record, key);
        let stuck = result.offered.as_deref().is_some_and(|goal| record.is_stuck(key, goal));
        let manual = result.offered.as_deref().is_some_and(|goal| record.is_by_hand(key, goal));
        let Some(vendor) = crate::vendors::by_key(key) else { return };
        let launcher = self.agent_thread_line(vendor);
        let path = self.update.path.clone();
        cx.defer(move |cx| {
            for peer in peers {
                peer.update(cx, |ws, cx| {
                    if ws.machine.is_some() || ws.update.path != path || !ws.config.check_updates()
                        || !ws.agent_launcher_matches(key, &launcher) || ws.agent_update_busy(key)
                    {
                        return;
                    }
                    let mut record = ws.update.record.clone();
                    if let Some(now) = &result.installed
                        && attempt.completes(now) && attempt.accepts(&record, key, now)
                    {
                        remember_verified(&mut record, key, now);
                        cx.emit(WorkspaceEvent::CommandEnded);
                    } else if attempt == Attempt::of(&record, key) && let Some(goal) = &result.offered {
                        if stuck {
                            record.stick(key, goal);
                        } else if manual {
                            record.by_hand(key, goal);
                        }
                    }
                    if record != ws.update.record {
                        ws.update.record = record.clone();
                        ws.update.learn(record);
                        ws.update_list_ends_with_its_rows(cx);
                        ws.tell_update_pages(cx);
                        cx.notify();
                    }
                });
            }
        });
    }

    /// `Update` was pressed on the row of the agent whose card has this key, and whose version was `before`: its update line is typed into a new
    /// tab, in the folder of the tab that is open, and the tab is followed. One update of an agent is followed at a time, so a second press
    /// can supersede a previous tab after its line ends or before it starts. Return is pressed only where the person asked for it
    /// (`agent_update_return`), in this Mac's window that is in front (`in_front`: a Computer's window, or a window behind another, shows
    /// no tab to the person), and for a line that is plain words: the tab that runs it is the one that was just opened and selected.
    pub(super) fn agent_update(
        &mut self,
        key: &'static str,
        line: impl Into<String>,
        before: Option<String>,
        in_front: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // A fresh tab can supersede a draft or a finished command. Never lose track of a live installer.
        if !run::local_action(self.machine.is_some(), self.agent_update_run_busy(key))
            || self.agent_update_elsewhere(key, cx)
            || self.update.follows.iter().any(|follow| follow.key == key && follow.stage == Stage::Running)
        {
            return;
        }
        let line: String = line.into();
        let folder = self.current_directory(cx).or_else(crate::procinfo::home);
        // The jump to a newer major line (`vendors::update_feed::Major`) is typed and left: Return is never pressed for it, whatever the person allowed for the other lines.
        let jump = crate::vendors::by_key(key).and_then(|vendor| vendor.spec().update_major).is_some_and(|major| major.line == line);
        // A manual remedy may target another installation. Let the person inspect it first.
        let manual = self.agent_update_opens_a_tab(key);
        let press = !manual && in_front && self.machine.is_none() && self.config.agent_update_return() && follow::is_plain(&line) && !jump;
        self.open_tab(folder, Some(if press { format!("{line}\r") } else { line.clone() }), window, cx);
        let Some(pane) = self.tabs.get(self.active).map(|tab| tab.focused) else { return };
        self.update.follows.retain(|follow| follow.key != key);
        self.update.runs.retain(|run| run.key != key);
        let wait = self.agent_update_wait(pane, cx);
        let watch = self.agent_update_watch(pane, cx);
        let poll = before.clone().and_then(|before| self.agent_update_poll(pane, key, before, cx));
        let attempt = Attempt::of(&self.update.record, key);
        let launcher = crate::vendors::by_key(key).map(|vendor| self.agent_thread_line(vendor)).unwrap_or_default();
        self.update.follows.push(Follow {
            attempt, launcher, key, pane, line, before, stage: Stage::Typed, seen: false,
            wait: Some(wait), read: None, watch: Some(watch), poll, looked: false,
        });
        self.agent_update_told(cx);
    }

    /// Settings may still have the button from the frame before a background
    /// check completed. A Thread can separately request an upgrade by key.
    pub fn agent_update_offered(&self, key: &str) -> bool {
        self.machine.is_none()
            && self.config.check_updates()
            && !self.agent_update_busy(key)
            && (self.agent_update_is_stuck(key)
                || crate::update_check::agents::newer(&self.update.record).iter().any(|offer| offer.vendor.spec().key == key))
    }

    /// Revalidate before bringing a window forward for a manual action.
    pub(crate) fn agent_update_available_here(&self, key: &str, cx: &Context<Self>) -> bool {
        self.agent_update_offered(key) && !self.agent_update_elsewhere(key, cx)
    }

    /// The Agents page of Settings asks for the same Update as the notice's, by the card's key: the line is the card's (an agent whose card has none
    /// is not updated here, whatever the page said), and the version it ran is the one the check found. The update runs in place (`agent_update_in_place`);
    /// where the row says that it needs the person, the same button is the Terminal's way (`agent_update`).
    pub fn agent_update_by_key(&mut self, key: &str, in_front: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some((key, line, before)) = self.agent_update_asked(key) else { return };
        if self.agent_update_elsewhere(key, cx) || self.update.follows.iter().any(|follow| follow.key == key && !follow.stage.is_over()) {
            self.agent_update_told(cx);
            return;
        }
        if self.agent_update_opens_a_tab(key) {
            let typed = self.agent_update_typed(key, line);
            return self.agent_update(key, typed, before, in_front, window, cx);
        }
        self.agent_update_in_place(key, line, before, cx);
    }

    /// Whether a press of the Agents page's `Update` for this key opens a tab: where the row says that its update needs the person, and where the newest version is of a later major line
    /// than the one that runs and the card has its own way across (`agent_update_major`): that line is typed and never run.
    pub fn agent_update_opens_a_tab(&self, key: &str) -> bool {
        self.update.runs.iter().any(|run| run.key == key && run.state.needs_the_person())
            || self.agent_update_major(key).is_some()
            || self.agent_update_is_stuck(key)
            || self.agent_update_is_terminal(key)
    }

    /// Whether the update of the agent with this key is the Terminal's from the start: no line of its card reaches the copy that runs, or the line was run here for the newest version and needed the
    /// person (`give::Give::Terminal`, from the record). A press then opens a tab and runs nothing.
    pub fn agent_update_is_terminal(&self, key: &str) -> bool {
        crate::update_check::agents::newer(&self.update.record).iter().any(|found| found.vendor.spec().key == key && found.give.is_terminal())
    }

    /// Whether the update line of the agent with this key ran to its end and left it where it was, while the newest version that it could not take is still the newest and the agent is behind it
    /// (`Record::is_stuck`): the same line run in place again would do what it did, so the press is the Terminal's, where the agent's own words are read.
    pub fn agent_update_is_stuck(&self, key: &str) -> bool {
        crate::update_check::agents::stuck(&self.update.record).iter().any(|found| found.vendor.spec().key == key)
    }

    /// The jump to a newer major line that the row of the agent with this key stands for, where it is one (`Newer::major`): the line to type and what the agent says that it does.
    pub fn agent_update_major(&self, key: &str) -> Option<crate::vendors::update_feed::Major> {
        crate::update_check::agents::newer(&self.update.record).into_iter().find(|found| found.vendor.spec().key == key)?.major()
    }

    /// The card's key, the line a press types or runs and the version the check found for the agent with this key; none where its card has no line. The line is the card's update line,
    /// or the jump to the newer major line where the row is one (`agent_update_major`).
    fn agent_update_asked(&self, key: &str) -> Option<(&'static str, &'static str, Option<String>)> {
        let spec = crate::vendors::by_key(key)?.spec();
        let line = self.agent_update_major(spec.key).map(|major| major.line).or(spec.update_line)?;
        let before = self.update.record.agents.iter().find(|look| look.key == spec.key).map(|look| look.installed.clone());
        Some((spec.key, line, before))
    }

    /// What `Open in Terminal` types for the agent with this key, whose card's line is `asked` (`agent_update_asked`): the jump to a newer major line where the row is one, else the line of the way that the
    /// copy came by where the card has one (`way::typed_for`: what `Update` would have run, so that a Homebrew copy is not sent to npm), else the card's own.
    fn agent_update_typed(&self, key: &str, asked: &'static str) -> String {
        match (self.agent_update_major(key), crate::vendors::by_key(key)) {
            (Some(major), _) => major.line.to_string(),
            (None, Some(vendor)) => crate::update_check::way::typed_for(vendor.spec(), self.update.record.way_of(key).0).unwrap_or_else(|| asked.to_string()),
            (None, None) => asked.to_string(),
        }
    }

    /// `Update` was pressed on the row of the agent with this key, and its version was `before`: its line runs here and the row says how it goes. No tab opens
    /// and nothing is typed. False where a run of the agent goes already (a second press does nothing). A run that came to an end before is replaced by this one,
    /// and so is a tab that was followed.
    pub(super) fn agent_update_in_place(&mut self, key: &'static str, line: &'static str, before: Option<String>, cx: &mut Context<Self>) -> bool {
        let Some(vendor) = crate::vendors::by_key(key) else { return false };
        if !run::local_action(self.machine.is_some(), self.agent_update_busy(key) || self.agent_update_elsewhere(key, cx))
            || self.update.runs.iter().any(|run| run.key == key && matches!(run.state, run::State::Done { .. }))
        {
            return false;
        }
        self.update.follows.retain(|follow| follow.key != key);
        self.update.runs.retain(|run| run.key != key);
        let mut state = run::State::Idle;
        state.begin();
        let (way, dirs, asked) = (self.update.way.clone().with_line(self.agent_thread_line(vendor)), self.update.places(), before);
        let attempt = Attempt::of(&self.update.record, key);
        let way = way.with_measurement(attempt.file.clone());
        let request = std::sync::Arc::new(());
        let reply = request.clone();
        let target = attempt.offered.clone();
        let launcher = way.line().to_vec();
        let task = cx.spawn(async move |this, cx| {
            // The program that the window launches is found, the line is run and the version is read where the program stands, all off the window's thread (`run::in_place`).
            let came = cx.background_executor().spawn(async move {
                match target {
                    Some(goal) => run::for_offer(&way, vendor, line, &dirs, asked.as_deref(), Some(&goal)),
                    None => run::in_place(&way, vendor, line, &dirs, asked.as_deref()),
                }
            }).await;
            let _ = this.update(cx, |this, cx| this.agent_update_ran(key, &reply, came, cx));
        });
        self.update.runs.push(Run { request, attempt, launcher, key, state, seen: false, task: Some(task), settle: None, asked_in: Vec::new() });
        self.agent_update_told(cx);
        cx.notify();
        true
    }

    /// The line ended (or was ended) and the version was read again: the row says what it came to. A version that is another one is also what the window keeps from
    /// now on (the row, and the file of the check, so that a start does not show an update that was made); what the end came to is one of the notices too.
    fn agent_update_ran(&mut self, key: &'static str, request: &std::sync::Arc<()>, came: run::State, cx: &mut Context<Self>) {
        let Some(at) = self.update.runs.iter().position(|run| run.key == key) else { return };
        let run = &self.update.runs[at];
        if !std::sync::Arc::ptr_eq(&run.request, request) || !run.state.is_running() {
            return;
        }
        let came = match came {
            run::State::Done { now } if !run.attempt.completes(&now) => run::unread(crate::update_check::agents::OTHER_COPY),
            other => other,
        };
        if !self.agent_launcher_matches(key, &run.launcher)
            || match &came {
                run::State::Done { now } => !run.attempt.accepts(&self.update.record, key, now),
                _ => run.attempt != Attempt::of(&self.update.record, key),
            }
        {
            let stale = self.update.runs.remove(at);
            for pane in stale.asked_in {
                self.agent_update_says(pane, key, run::unread(crate::update_check::agents::OTHER_COPY).sentence(), cx);
            }
            self.agent_update_batch_went_on(key, cx);
            self.agent_update_told(cx);
            self.update_reread(cx);
            cx.notify();
            return;
        }
        if !self.update.runs[at].state.ended(came.clone()) {
            return;
        }
        self.update.runs[at].task = None;
        self.update.runs[at].seen = self.update.list;
        let asked_in = std::mem::take(&mut self.update.runs[at].asked_in);
        let current = self.update.runs[at].attempt == Attempt::of(&self.update.record, key);
        match came {
            run::State::Stayed { .. } if current => self.agent_update_stuck(key),
            // A line that needed the person, or failed, would do the same when it is run here again for this version: its words go when the list is shut, and the button must stay the Terminal's.
            run::State::Failed { .. } | run::State::NeedsTerminal(_) if current => self.agent_update_by_hand(key),
            _ => {}
        }
        let attempt = self.update.runs[at].attempt.clone();
        match &came {
            run::State::Done { now } => {
                self.agent_update_took(key, now, cx);
                self.agent_update_noted(key, &Ending::Took { now: now.clone() }, cx);
                let request = request.clone();
                let moments = self.update.done_shown;
                self.update.runs[at].settle = Some(cx.spawn(async move |this, cx| {
                    cx.background_executor().timer(moments).await;
                    let _ = this.update(cx, |this, cx| this.agent_update_settled(key, &request, cx));
                }));
            }
            _ => self.agent_update_run_noted(key, &came, cx),
        }
        if matches!(came, run::State::Done { .. }) || (current && came.needs_the_person()) {
            self.share_agent_result(key, attempt, cx);
        }
        // The Thread that asked for the update with `/upgrade` is told how it came out, in its own line.
        for pane in asked_in {
            let mut result = came.sentence();
            if matches!(came, run::State::Done { .. }) && let Some(words) = &mut result {
                words.push(' ');
                words.push_str(tr!("Open sessions keep the old version until they restart."));
            }
            self.agent_update_says(pane, key, result, cx);
        }
        // A failed command may still have replaced the file. Refresh its
        // measurement so Retry cannot keep submitting the old pathname.
        if current && matches!(came, run::State::Failed { .. }) {
            self.update_reread(cx);
        }
        // A refresh can replace an offer without touching an active task.
        // Discard the old failure only after its requesting Threads were told.
        if !current && came.needs_the_person() {
            self.update.runs.remove(at);
        }
        self.agent_update_batch_went_on(key, cx);
        self.agent_update_told(cx);
        cx.notify();
    }

    /// `/upgrade` in the Thread at `pane`, whose agent's card has this key: the same update that `Update` on the Agents page runs (`agent_update_by_key`: in place, or in a tab of its own where the row says that it
    /// needs the person), and the Thread says in one line that it began and, when the run ends, how it came out (`agent_update_ran`). The line is the card's (`agent_update_asked`), never one that a
    /// model wrote. The agent of a Thread on another computer is installed there and its line would run on this Mac, so that Thread is told to update it there.
    pub(super) fn agent_update_from_thread(&mut self, pane: PaneId, key: &'static str, window: &mut Window, cx: &mut Context<Self>) {
        if !self.agent_update_matches(pane, key, cx) {
            return;
        }
        if self.agent_update_asked(key).is_none() {
            return;
        }
        if self.machine.is_some() {
            self.agent_update_says(pane, key, Some(tr!("It is installed on another computer: update it there").to_string()), cx);
            return;
        }
        if self.agent_update_elsewhere(key, cx) || self.update.follows.iter().any(|follow| follow.key == key && !follow.stage.is_over()) {
            self.agent_update_says(pane, key, Some(tr!(follow::UPDATING).to_string()), cx);
            return;
        }
        let tab_way = self.agent_update_opens_a_tab(key);
        self.agent_update_by_key(key, true, window, cx);
        if tab_way {
            let said = tr!("Its update line is typed into a new tab for you to run").to_string();
            self.agent_update_says(pane, key, Some(said), cx);
            return;
        }
        // The run that began, or the one that was going already (a second `/upgrade` while one runs begins nothing): the result comes to this Thread when it ends.
        let said = self.update.runs.iter_mut().find(|run| run.key == key && run.state.is_running()).and_then(|run| {
            if !run.asked_in.contains(&pane) {
                run.asked_in.push(pane);
            }
            run.state.sentence()
        });
        self.agent_update_says(pane, key, said, cx);
    }

    // A pane can switch assistants while the child is running. Check both
    // when accepting the request and when delivering its result.
    fn agent_update_matches(&self, pane: PaneId, key: &str, cx: &gpui_kit::App) -> bool {
        let Some(pane) = self.panes.get(&pane) else { return false };
        let Some(chat) = pane.terminal.read(cx).chat() else { return false };
        crate::vendors::by_name(&chat.who).is_some_and(|agent| agent.spec().key == key)
    }

    /// One line in the Thread at `pane` about the update of the agent with this key, as a plain note: the agent's name and what `said` says. None says nothing.
    fn agent_update_says(&mut self, pane: PaneId, key: &str, said: Option<String>, cx: &mut Context<Self>) {
        let Some(said) = said else { return };
        if !self.agent_update_matches(pane, key, cx) {
            return;
        }
        let name = crate::vendors::by_key(key).map_or(key, |vendor| vendor.spec().display_name);
        let words = tr_f!("{agent}: {said}", agent = name, said = said);
        if let Some(terminal) = self.panes.get(&pane).map(|pane| pane.terminal.clone()) {
            terminal.update(cx, |terminal, cx| terminal.note_plainly(&words, cx));
        }
    }

    /// A line that ended well and left the agent on the version it was on cannot take the newest one: the window keeps that, in the file too, so that the row does not come back for that
    /// version (`Record::stick`). The row stays in the list with its words until it has been seen, and the rows are made again from the record after that (`agent_update_unlisted`).
    fn agent_update_stuck(&mut self, key: &str) {
        let Some(newest) = crate::update_check::agents::offered(&self.update.record, key) else { return };
        self.update.record.stick(key, &newest);
        if self.update.keeps_file() {
            self.update.record.save(&self.update.path);
        }
        // A list that is not open shows nothing that is to be seen: the rows are made again now, without the version that cannot be taken, so that the mark, its count and `Update all` do not offer it
        // (an open list keeps the row, with its words, until it is shut: `agent_update_unlisted`).
        if !self.update.list {
            let record = self.update.record.clone();
            self.update.learn(record);
        }
    }

    /// A line that needed the person (or failed) while the agent's newest version was the one that it is now: the window keeps that, in the file too, so that the button of that version is `Open in
    /// Terminal` from now on (`Record::by_hand`) and not `Update` again once the words of the run are let go of. The row is made again at once where no list is open, as `agent_update_stuck` does.
    fn agent_update_by_hand(&mut self, key: &str) {
        let Some(newest) = crate::update_check::agents::offered(&self.update.record, key) else { return };
        self.update.record.by_hand(key, &newest);
        if self.update.keeps_file() {
            self.update.record.save(&self.update.path);
        }
        if !self.update.list {
            let record = self.update.record.clone();
            self.update.learn(record);
        }
    }

    /// What a run that failed, or needs the person, came to is one of the notices: the row says it while the list is open, and this keeps it.
    fn agent_update_run_noted(&mut self, key: &str, came: &run::State, cx: &mut Context<Self>) {
        let Some(name) = crate::vendors::by_key(key).map(|vendor| vendor.spec().display_name) else { return };
        let (words, details) = match came {
            run::State::Failed { why } => (tr_f!("The update of {name} failed", name = name), why.clone()),
            run::State::Stayed { still, elsewhere: Some(other) } => (tr_f!("The update of {name} went to another copy", name = name), run::elsewhere_details(still, other)),
            run::State::Stayed { still, elsewhere: None } => (tr_f!("The update of {name} failed", name = name), tr_f!("it is still on {}", still)),
            run::State::NeedsTerminal(needs) => (tr_f!("The update of {name} needs you: open it in a Terminal", name = name), needs.words()),
            _ => return,
        };
        let notice = crate::notices::Notice::problem(words).of_agent(name).keyed(format!("update-{key}"));
        self.tell_notice(notice.with_details(details), cx);
    }

    /// The moments that `Done` is said for are over: the row is made again from the record, where an agent that is on the newest is no row, and a list with no row left is put away.
    fn agent_update_settled(&mut self, key: &'static str, request: &std::sync::Arc<()>, cx: &mut Context<Self>) {
        let Some(at) = self.update.runs.iter().position(|run| run.key == key && std::sync::Arc::ptr_eq(&run.request, request) && matches!(run.state, run::State::Done { .. })) else { return };
        self.update.runs.remove(at);
        self.update_reread(cx);
        let record = self.update.record.clone();
        self.update.learn(record);
        if self.update_rows().is_empty() {
            self.update.list = false;
        }
        self.agent_update_told(cx);
        cx.notify();
    }

    /// `Update all` of the list: every row that has its `Update` now goes, one after the other in the order of the list. A failure does not stop the next one, and the
    /// list that is shut does not stop it either. A second press while it goes does nothing.
    pub(super) fn agent_update_all(&mut self, cx: &mut Context<Self>) {
        if self.machine.is_some() || self.update.batch.is_some() || self.update.runs.iter().any(|run| run.state.is_running()) {
            return;
        }
        let keys: Vec<&'static str> = self
            .update_rows()
            .iter()
            .filter_map(|row| match row.action {
                super::update_notice::Action::RunLine { key, .. } if self.agent_update_button(key) && !self.agent_update_opens_a_tab(key) && !self.agent_update_elsewhere(key, cx) => Some(key),
                _ => None,
            })
            .collect();
        let Some(batch) = run::Batch::of(keys) else { return };
        let first = batch.current();
        self.update.batch = Some(batch);
        self.agent_update_batch_start(first, cx);
    }

    /// Starts the agent of the batch with this key; one that cannot be started (its row is gone) is let go and the next one is tried, and the batch ends with the last.
    fn agent_update_batch_start(&mut self, mut key: &'static str, cx: &mut Context<Self>) {
        loop {
            if self.agent_update_row_run(key, cx) {
                return;
            }
            match self.update.batch.as_mut().and_then(run::Batch::next) {
                Some(next) => key = next,
                None => {
                    self.update.batch = None;
                    return;
                }
            }
        }
    }

    /// The run of the agent with this key came to its end: when it was the batch's agent, the next one begins.
    fn agent_update_batch_went_on(&mut self, key: &str, cx: &mut Context<Self>) {
        if self.update.batch.as_ref().is_none_or(|batch| batch.current() != key) {
            return;
        }
        match self.update.batch.as_mut().and_then(run::Batch::next) {
            Some(next) => self.agent_update_batch_start(next, cx),
            None => self.update.batch = None,
        }
    }

    /// Runs the update of the agent with this key as its row says it (the card's line, the version that the row showed): false where the row is gone.
    fn agent_update_row_run(&mut self, key: &'static str, cx: &mut Context<Self>) -> bool {
        let found = self.update_rows().iter().find_map(|row| match row.action {
            super::update_notice::Action::RunLine { key: at, line } if at == key => Some((line, row.installed.clone())),
            _ => None,
        });
        let Some((line, before)) = found else { return false };
        self.agent_update_in_place(key, line, Some(before), cx)
    }

    /// `Open in Terminal` on a row that needs the person: what `Update` was before it ran in place. The line is typed into a tab of its own and the tab is followed.
    pub fn agent_update_open_in_terminal(&mut self, key: &str, in_front: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some((key, line, before)) = self.agent_update_asked(key) else { return };
        // An explicit new draft can supersede an old draft. Replaying a
        // pending confirmation or pressing Return twice must never do so.
        if (self.agent_update_opens_a_tab(key) || self.config.agent_update_return()) && self.agent_update_busy(key) {
            return;
        }
        let typed = self.agent_update_typed(key, line);
        self.agent_update(key, typed, before, in_front, window, cx);
    }

    /// The ten minutes (`follow::BOUND`) of one stage of the pane's update: when they are over the follow is told.
    fn agent_update_wait(&self, pane: PaneId, cx: &mut Context<Self>) -> Task<()> {
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(follow::BOUND).await;
            let _ = this.update(cx, |this, cx| this.agent_update_bound(pane, cx));
        })
    }

    /// The watch of a line that is only typed (`Typed`): each `follow::WATCH_EVERY` the tab's silence is looked at (`agent_update_look`), until the
    /// stage is another, the follow is gone, or the window is. The one listening of the pane hears nothing of a shell that says nothing of its
    /// commands and ran a line in less than the server's look at the front, so for that case alone the pane's own quiet is looked at.
    fn agent_update_watch(&self, pane: PaneId, cx: &mut Context<Self>) -> Task<()> {
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(follow::WATCH_EVERY).await;
                let Ok(more) = this.update(cx, |this, cx| this.agent_update_look(pane, follow::QUIET, cx)) else { break };
                if !more {
                    break;
                }
            }
        })
    }

    /// One look of the watch, which says whether there is more to watch. The tab has printed nothing for `quiet` (`follow::QUIET`; a test gives
    /// less) and its screen was not read for this quiet: it is read once, and when the shell's prompt is on it again under the line that was typed
    /// the line ran and ended unseen (`Seen::PromptBack`), and the version is read again as after any end.
    pub(super) fn agent_update_look(&mut self, pane: PaneId, quiet: Duration, cx: &mut Context<Self>) -> bool {
        let Some(at) = self.update.follows.iter().position(|follow| follow.pane == pane) else { return false };
        if self.update.follows[at].stage != Stage::Typed {
            return false;
        }
        let Some(terminal) = self.panes.get(&pane).map(|pane| pane.terminal.clone()) else { return false };
        let silent = terminal.read(cx).silent_for();
        if !follow::is_to_be_read(silent, quiet, &mut self.update.follows[at].looked) {
            return true;
        }
        let tail = terminal.read(cx).tail_text(follow::READ_ROWS);
        if !follow::prompt_is_back(&tail, &self.update.follows[at].line) {
            return true;
        }
        let stage = Stage::Typed.after(Seen::PromptBack);
        self.agent_update_to(at, stage, cx);
        cx.notify();
        false
    }

    /// Ten minutes went by in a stage. A line that was never run (nobody pressed Return) says so once (`NotRun`, b916: it used to be let go in silence,
    /// and the row was as it was, as though nothing was tried), and the next closing of the list that showed it lets it go; a line that runs says that it
    /// did not end, and a tab that is gone says so. A version that is being read has its own bound (`agents::VERSION_WITHIN`).
    fn agent_update_bound(&mut self, pane: PaneId, cx: &mut Context<Self>) {
        let Some(at) = self.update.follows.iter().position(|follow| follow.pane == pane) else { return };
        let gone = !self.panes.contains_key(&pane);
        let ending = match (&self.update.follows[at].stage, gone) {
            (Stage::Over(_) | Stage::Reading, _) => return,
            (_, true) => Ending::Closed,
            (Stage::Typed, false) => Ending::NotRun,
            (Stage::Running, false) => Ending::NotEnded,
        };
        self.agent_update_to(at, Stage::Over(ending), cx);
        cx.notify();
    }

    /// A pane said something. Only the pane of a follow is looked at, and only three things it says count: the program in front changed, the
    /// shell said that its command is over, and its own program ended.
    pub(super) fn agent_update_heard(&mut self, pane: PaneId, event: &TerminalEvent, cx: &mut Context<Self>) {
        let Some(at) = self.update.follows.iter().position(|follow| follow.pane == pane) else { return };
        let seen = match event {
            TerminalEvent::Title => self
                .panes
                .get(&pane)
                .and_then(|pane| pane.terminal.read(cx).process.as_deref().map(|name| Seen::Front(Front::of(name)))),
            TerminalEvent::CommandEnded => Some(Seen::Command),
            TerminalEvent::Exited(_) => Some(Seen::Ended),
            _ => None,
        };
        let Some(seen) = seen else { return };
        let was = self.update.follows[at].stage.clone();
        let stage = was.clone().after(seen);
        if stage == was {
            return;
        }
        self.agent_update_to(at, stage, cx);
        cx.notify();
    }

    /// The follow at `at` goes to another stage, and what that stage waits for is begun: a program that is seen begins the ten minutes of the line
    /// itself, the end of the line begins the second reading of the version, and the end of the reading is what the row says.
    fn agent_update_to(&mut self, at: usize, stage: Stage, cx: &mut Context<Self>) {
        let (pane, key) = (self.update.follows[at].pane, self.update.follows[at].key);
        let (wait, read) = match &stage {
            Stage::Running => (Some(self.agent_update_wait(pane, cx)), None),
            Stage::Reading => match self.agent_update_read(pane, key, cx) {
                Some(read) => (None, Some(read)),
                // A card that is not known cannot be read (a key comes from a card, so this is not seen): the row says why and nothing waits.
                None => return self.agent_update_to(at, Stage::Over(Ending::Unread { why: crate::update_check::agents::NO_WAY.to_string() }), cx),
            },
            _ => (None, None),
        };
        let listed = self.update.list;
        // What the end of the update came to is one of the notices too (`notices_list.rs`): the row of the list says it while the list is open, and this keeps it.
        if let Stage::Over(ending) = &stage {
            self.agent_update_noted(key, ending, cx);
        }
        let follow = &mut self.update.follows[at];
        follow.seen = stage.is_over() && listed;
        follow.stage = stage;
        follow.wait = wait;
        follow.read = read;
        // The watch of the quiet is for a line that is only typed: any other stage has its own sights.
        follow.watch = None;
        // The poll goes on through every stage, an end that came too early included, and is let go only when the agent is found on its new version.
        if matches!(follow.stage, Stage::Over(Ending::Took { .. })) {
            follow.poll = None;
        }
        self.agent_update_told(cx);
    }

    fn agent_launcher_matches(&self, key: &str, launcher: &[String]) -> bool {
        crate::vendors::by_key(key).is_some_and(|vendor| self.agent_thread_line(vendor) == launcher)
    }

    fn agent_update_drop_read(&mut self, at: usize, cx: &mut Context<Self>) {
        self.update.follows.remove(at);
        self.agent_update_told(cx);
        self.update_reread(cx);
        cx.notify();
    }

    /// The words that start a Thread of this agent where this window's setup has a line of its own for it, empty where the card's starts it (`thread_program::line_of`): an update that took is told for the
    /// program that THAT line runs, so that a line that names another program or another adapter is not told as updated by the copy that Cursio found.
    fn agent_thread_line(&self, vendor: crate::vendors::VendorId) -> Vec<String> {
        crate::update_check::thread_program::line_of(vendor, &self.config)
    }

    /// The agent's version is read again where the first check read it, off the window's thread; what it came to is told to the follow.
    fn agent_update_read(&self, pane: PaneId, key: &'static str, cx: &mut Context<Self>) -> Option<Task<()>> {
        let vendor = crate::vendors::by_key(key)?;
        let dirs = self.update.places();
        let before = self.update.follows.iter().find(|follow| follow.pane == pane).and_then(|follow| follow.before.clone());
        let line = self.agent_thread_line(vendor);
        Some(cx.spawn(async move |this, cx| {
            let read = cx.background_executor().spawn(async move { run::terminal_version(vendor, &dirs, before.as_deref(), &line) }).await;
            let _ = this.update(cx, |this, cx| this.agent_update_read_done(pane, read, cx));
        }))
    }

    /// The second reading of the version came back: the row says what it came to. A version that is another one is also what the window keeps
    /// from now on (the row, and the file of the check, so that a start does not show an update that was made).
    fn agent_update_read_done(&mut self, pane: PaneId, read: Result<String, String>, cx: &mut Context<Self>) {
        let Some(at) = self.update.follows.iter().position(|follow| follow.pane == pane) else { return };
        if self.update.follows[at].stage != Stage::Reading {
            return;
        }
        let follow = &self.update.follows[at];
        if !self.agent_launcher_matches(follow.key, &follow.launcher)
            || read.as_ref().is_ok_and(|now| !follow.attempt.accepts(&self.update.record, follow.key, now))
        {
            self.agent_update_drop_read(at, cx);
            return;
        }
        let attempt = follow.attempt.clone();
        let key = follow.key;
        if read.as_ref().ok().is_none_or(|now| attempt.installed.as_deref() == Some(now.as_str()))
            && attempt != Attempt::of(&self.update.record, key)
        {
            self.agent_update_drop_read(at, cx);
            return;
        }
        let ending = match follow::ending(follow.before.as_deref(), read) {
            Ending::Took { now } if !attempt.completes(&now) => Ending::Unread { why: crate::update_check::agents::OTHER_COPY.into() },
            other => other,
        };
        match &ending {
            Ending::Took { now } => self.agent_update_took(self.update.follows[at].key, now, cx),
            // A line that ended in a tab and left the agent where it was is no more to be offered for this version than one that ended here (`agent_update_stuck`): the pair is kept, and the row is the
            // Terminal's with the words that say so.
            Ending::DidNotTake { .. } => {
                let follow = &self.update.follows[at];
                if follow.attempt == Attempt::of(&self.update.record, follow.key) {
                    self.agent_update_stuck(follow.key);
                }
            }
            _ => {}
        }
        if matches!(ending, Ending::Took { .. } | Ending::DidNotTake { .. }) {
            self.share_agent_result(key, attempt, cx);
        }
        self.agent_update_to(at, Stage::Over(ending), cx);
        cx.notify();
    }

    /// The poll of the agent's own version: `follow::POLLS` times, each `follow::POLL_EVERY` (the ten minutes after `Update`), the program is asked for its
    /// version where the first check read it, off the window's thread, and what it said is told to the follow (`agent_update_polled`). One reading at a time:
    /// the next one is waited for only after the last one has come back, so a program is started once in a period and never in a burst. `before` is the version
    /// that the row showed: a reading of another one lets go of what was kept of the program's version (`read_after_update`). None where no place was
    /// given to look in (a window that was given none reads none) and where the card is not known.
    fn agent_update_poll(&self, pane: PaneId, key: &'static str, before: String, cx: &mut Context<Self>) -> Option<Task<()>> {
        let vendor = crate::vendors::by_key(key)?;
        if self.update.dirs.is_empty() {
            return None;
        }
        let dirs = self.update.places();
        let line = self.agent_thread_line(vendor);
        Some(cx.spawn(async move |this, cx| {
            for _ in 0..follow::POLLS {
                cx.background_executor().timer(follow::POLL_EVERY).await;
                let (places, was, line) = (dirs.clone(), before.clone(), line.clone());
                let read = cx.background_executor().spawn(async move { run::terminal_version(vendor, &places, Some(&was), &line) }).await;
                let Ok(more) = this.update(cx, |this, cx| this.agent_update_polled(pane, read, cx)) else { break };
                if !more {
                    break;
                }
            }
        }))
    }

    /// One reading of the poll came back. A version that is another one than the row showed is what the agent is on now, and the follow ends with it at once,
    /// by the road of the tab's own reading (`agent_update_read_done`): whatever stage the tab was in and whichever end it had reached, so that a `DidNotTake`,
    /// `NotRun`, `NotEnded` or `Closed` that came too early is put right. Any other reading says nothing and the poll goes on. Says whether it goes on: not when
    /// the follow is gone, and not when the agent was found on its new version.
    fn agent_update_polled(&mut self, pane: PaneId, read: Result<String, String>, cx: &mut Context<Self>) -> bool {
        let Some(at) = self.update.follows.iter().position(|follow| follow.pane == pane) else { return false };
        let Some(now) = follow::poll_took(self.update.follows[at].before.as_deref(), read) else { return true };
        let follow = &self.update.follows[at];
        if !self.agent_launcher_matches(follow.key, &follow.launcher) || !follow.attempt.accepts(&self.update.record, follow.key, &now) {
            self.agent_update_drop_read(at, cx);
            return false;
        }
        if !follow.attempt.completes(&now) {
            return true;
        }
        let (key, attempt) = (follow.key, follow.attempt.clone());
        self.agent_update_took(key, &now, cx);
        self.share_agent_result(key, attempt, cx);
        self.agent_update_to(at, Stage::Over(Ending::Took { now }), cx);
        cx.notify();
        false
    }

    /// The agent is on another version than the check found: its look in the record and its row say the new one, and the file is written. The row
    /// stays in the list (with its sentence) until the person has seen it, and the rows are made again from the record after that.
    fn agent_update_took(&mut self, key: &str, now: &str, cx: &mut Context<Self>) {
        // The installer can change which copy the shell finds. Use the same
        // catalogue refresh as a completed command in a visible Terminal.
        cx.emit(WorkspaceEvent::CommandEnded);
        remember_verified(&mut self.update.record, key, now);
        if !self.update.list {
            let record = self.update.record.clone();
            self.update.learn(record);
        }
        for row in self.update.rows.iter_mut().filter(|row| row.action.agent() == Some(key)) {
            row.installed = now.to_string();
        }
        if self.update.keeps_file() {
            self.update.record.save(&self.update.path);
        }
    }

    /// A pane was closed: the follow of its tab says that the tab was closed, unless the line was over already. The closers of a pane draw the
    /// window again, so this needs no frame of its own.
    pub(super) fn agent_update_pane_gone(&mut self, id: PaneId, cx: &mut Context<Self>) {
        let Some(follow) = self.update.follows.iter_mut().find(|follow| follow.pane == id) else { return };
        if !matches!(follow.stage, Stage::Typed | Stage::Running) {
            return;
        }
        follow.stage = Stage::Over(Ending::Closed);
        follow.wait = None;
        follow.watch = None;
        follow.seen = self.update.list;
        self.agent_update_told(cx);
    }

    /// The list of the mark was opened: the rows that are over are seen by it.
    pub(super) fn agent_update_listed(&mut self) {
        for follow in self.update.follows.iter_mut().filter(|follow| follow.stage.is_over()) {
            follow.seen = true;
        }
        for run in self.update.runs.iter_mut().filter(|run| run.state.is_over()) {
            run.seen = true;
        }
    }

    /// The list of the mark was shut: what it showed of an update that is over has been seen, and the rows say what they said before. An
    /// agent that is on a new version is gone from the list when it is on the newest. A run that failed, or needs the person, is let go of once it was seen: its row has its
    /// button again (the notice that it left stays); a run that took has its own moments (`agent_update_settled`), and a run that goes on is not touched by a list that is shut.
    pub(super) fn agent_update_unlisted(&mut self, cx: &mut Context<Self>) {
        let followed = self.update.follows.len();
        let had = self.update.follows.iter().any(|follow| follow.seen && matches!(follow.stage, Stage::Over(Ending::Took { .. } | Ending::DidNotTake { .. })));
        self.update.follows.retain(|follow| !(follow.seen && follow.stage.is_over()));
        // A line that left the agent where it was is let go of with its row, and the rows are made again without the version that it could not take (`Record::is_stuck`).
        let stuck = self.update.runs.iter().any(|run| run.seen && run.state.needs_the_person());
        let held = self.update.runs.len();
        self.update.runs.retain(|run| !(run.seen && run.state.needs_the_person()));
        if had || stuck {
            let record = self.update.record.clone();
            self.update.learn(record);
        }
        // What the Settings window says of the runs that were let go of is said no more, and what it lists is what the record says now.
        if held != self.update.runs.len() || followed != self.update.follows.len() {
            self.agent_update_told(cx);
        }
    }

    /// What the row of the agent with this key says of its update, wherever it comes from: the words of a tab that is followed, or of a run (`Updating…`, `Updated to 2.1.9`, why it
    /// failed); none where it says what it always did. This is what a script reads, and what the Agents page of Settings says.
    pub(super) fn agent_update_sentence(&self, key: &str) -> Option<String> {
        if let Some(follow) = self.update.follows.iter().find(|follow| follow.key == key) {
            return follow.stage.sentence();
        }
        self.update.runs.iter().find(|run| run.key == key)?.state.sentence()
    }

    /// What the row of the agent with this key says in the place of its versions: the same as `agent_update_sentence`, except while a run goes: the row keeps its versions then
    /// and the word at its right end (`Updating`) says that it goes.
    pub(super) fn agent_update_row_says(&self, key: &str) -> Option<String> {
        if self.update.runs.iter().any(|run| run.key == key && run.state.is_running()) {
            return None;
        }
        self.agent_update_sentence(key)
    }

    /// The ink that an update that ran here says its words in: `ok` for one that took, `warn` for one that needs the person and `danger` for one that failed (these are the pair and
    /// the one that read as text); none for a tab that is followed, whose words are the quiet ones of the row.
    pub(super) fn agent_update_ink(&self, key: &str, theme: &Theme) -> Option<gpui_kit::Hsla> {
        match &self.update.runs.iter().find(|run| run.key == key)?.state {
            run::State::Done { .. } => Some(theme.ok),
            run::State::NeedsTerminal(_) => Some(theme.warn),
            run::State::Failed { .. } | run::State::Stayed { .. } => Some(theme.danger),
            run::State::Idle | run::State::Running => None,
        }
    }

    /// The dim line under a row whose update took, where a local pane runs the agent: it was started before the update and keeps its old version until it restarts. A Thread
    /// of the agent counts even where its pane has moved into an agent window.
    pub(super) fn agent_update_sessions_line(&self, key: &str, cx: &gpui_kit::App) -> Option<String> {
        let terminal_done = self.update.follows.iter().any(|follow| follow.key == key && matches!(follow.stage, Stage::Over(Ending::Took { .. })));
        let done = self.update.runs.iter().any(|run| run.key == key && matches!(run.state, run::State::Done { .. }));
        if self.machine.is_some() || !(terminal_done || done) {
            return None;
        }
        let name = crate::vendors::by_key(key)?.spec().display_name;
        let running_here = |ws: &Workspace| ws.machine.is_none() && ws.agents(cx).iter().any(|agent| {
            agent.name == name && agent.outside.is_none() && agent.gone.is_none()
        });
        let running = running_here(self) || self.agent_window_workspaces().iter().any(|peer| running_here(peer.read(cx)));
        running.then(|| tr!("Open sessions keep the old version until they restart.").to_string())
    }

    fn agent_update_run_busy(&self, key: &str) -> bool {
        self.agent_update_waits(key) || self.update.runs.iter().any(|run| run.key == key && run.state.is_running())
    }

    fn agent_update_busy(&self, key: &str) -> bool {
        self.agent_update_run_busy(key) || self.update.follows.iter().any(|follow| follow.key == key && !follow.stage.is_over())
    }

    /// Whether the row of the agent with this key is one that `Update all` has not come to yet.
    pub(super) fn agent_update_waits(&self, key: &str) -> bool {
        self.update.batch.as_ref().is_some_and(|batch| batch.is_waiting(key))
    }

    /// Whether the row of the agent with this key has its `Update` button: not while the line runs, and not while a run of it has come to an end (its row has its own words and its
    /// own button then).
    pub(super) fn agent_update_button(&self, key: &str) -> bool {
        if self.update.runs.iter().any(|run| run.key == key) {
            return false;
        }
        self.update.follows.iter().find(|follow| follow.key == key).is_none_or(|follow| follow.stage.has_button())
    }

    /// What the Agents page of Settings is told of the updates that are followed (b918): for each agent whose follow, or run, has something to say, the words of
    /// its row and how it stands (`follow::Status`, which says whether it has its `Update`), from the same `Stage` as the list's rows (`agent_update_sentence`,
    /// `agent_update_button`), so that the page and the list say the same. A run that needs the person has the button too: it opens a Terminal.
    pub fn agent_update_said(&self) -> Vec<follow::Said> {
        let mut said: Vec<follow::Said> = self.update.follows.iter().filter_map(|follow| follow::Said::of(follow.key, &follow.stage)).collect();
        said.extend(self.update.runs.iter().filter_map(|run| Some(follow::Said { key: run.key, words: run.state.sentence()?, status: run.state.status()? })));
        // A row that `Update all` has not come to yet says what the list says of it, `Waiting`, and has no `Update`: the page offered the press that the list does not, beside the same row.
        if let Some(batch) = &self.update.batch {
            let queued: Vec<&'static str> = batch.waiting().filter(|key| !said.iter().any(|said| said.key == *key)).collect();
            said.extend(queued.into_iter().map(|key| follow::Said { key, words: tr!(follow::WAITS).to_string(), status: follow::Status::Waits }));
        }
        said
    }

    /// Keep an open Settings window in sync on every transition, including pane closure and dismissal.
    pub(super) fn agent_update_told(&self, cx: &mut Context<Self>) {
        if self.machine.is_none() && self.update.keeps_file() && self.config.check_updates() {
            let here = cx.weak_entity();
            let open = &mut cx.default_global::<UpdateWindows>().0;
            if !open.contains(&here) {
                open.push(here.clone());
                cx.on_release(move |_, cx| {
                    let open = &mut cx.default_global::<UpdateWindows>().0;
                    open.retain(|peer| peer != &here);
                    for other in open.clone() {
                        cx.defer(move |cx| {
                            let _ = other.update(cx, |ws, cx| {
                                if ws.machine.is_none() && ws.config.check_updates() {
                                    ws.tell_update_pages(cx);
                                    cx.notify();
                                }
                            });
                        });
                    }
                }).detach();
            }
            for peer in self.update_peers(cx) {
                let weak = peer.downgrade();
                cx.defer(move |cx| {
                    let _ = weak.update(cx, |ws, cx| {
                        ws.tell_update_pages(cx);
                        cx.notify();
                    });
                });
            }
        }
        self.tell_update_pages(cx);
    }
}

#[cfg(test)]
mod attempt_tests {
    use super::{Attempt, remember_verified};
    use crate::update_check::{Record, agents::AgentLook};

    #[test]
    fn manual_recovery_releases_only_the_verified_card_and_invalidates_its_old_stamp() {
        let mut record = Record::default();
        for key in ["claude", "codex"] {
            record.agents.push(AgentLook { key: key.into(), installed: "3.4.1".into(), newest: "3.4.8".into() });
            record.keep_file(key, format!("57 833 /chosen/{key}"));
            record.by_hand(key, "3.4.8");
        }
        let other = Attempt::of(&record, "codex");
        remember_verified(&mut record, "claude", "3.4.6");
        assert!(record.file_of("claude").is_none());
        assert!(!record.is_by_hand("claude", "3.4.8"));
        assert!(record.is_by_hand("codex", "3.4.8"));
        assert!(Attempt::of(&record, "codex") == other);
        assert_eq!(Attempt::of(&record, "claude").installed.as_deref(), Some("3.4.6"));
    }

    #[test]
    fn only_a_forward_read_of_the_same_installation_can_retire_the_offer() {
        let mut record = Record {
            agents: vec![AgentLook { key: "codex".into(), installed: "0.91.7".into(), newest: "0.93.1".into() }],
            ..Record::default()
        };
        record.keep_file("codex", "54 771 /bin with spaces/codex".into());
        let attempt = Attempt::of(&record, "codex");
        for bad in ["0.89.0", "0.91.7+other", "0.91.7", "99..0", "2.0.0; exit", ""] {
            assert!(!attempt.advances(bad));
        }
        assert!(attempt.advances("0.92.0"));
        assert!(attempt.accepts(&record, "codex", "0.92.0"));
        record.keep_file("codex", "54 772 /other/codex".into());
        assert!(!attempt.accepts(&record, "codex", "0.93.1"));
        record.keep_file("codex", "54 771 /bin with spaces/codex".into());
        record.agents[0].installed = "0.94.0".into();
        assert!(!attempt.accepts(&record, "codex", "0.93.1"));
    }

    #[test]
    fn failure_is_scoped_to_the_offer_and_the_selected_file() {
        let mut record = Record {
            agents: vec![AgentLook { key: "claude".into(), installed: "2.1.2".into(), newest: "2.1.9".into() }],
            ..Record::default()
        };
        record.keep_file("claude", "1 5 user/cli".into());
        let started = Attempt::of(&record, "claude");
        record.keep_file("codex", "1 5 user/other".into());
        assert!(started == Attempt::of(&record, "claude"));
        record.keep_file("claude", "1 5 system/cli".into());
        assert!(started != Attempt::of(&record, "claude"));
        record.keep_file("claude", "1 5 user/cli".into());
        record.agents[0].newest = "2.1.10".into();
        assert!(started != Attempt::of(&record, "claude"));
    }
}
