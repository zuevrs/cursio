//! The row of an agent's update follows the tab that `Update` typed its line into (build139_agent_update_follows; research31c, I01).
//!
//! `Update` on the row of an agent (`update_notice.rs`, and the Agents page of Settings) types the agent's own update line into a tab of its own, and
//! Cursio never runs an installer that nobody looked at, so the line is left for the person to run: unless the person turned on `Press Return for
//! me when I update an agent` (`agent_update_return`), which presses Return as well, in the tab that was just brought to the front and for a line
//! of plain words only (`follow::is_plain`). What this adds is what comes AFTER: the window remembers the tab (its pane), reads what the pane says,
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
use crate::layout::PaneId;
use crate::terminal::TerminalEvent;
use crate::update_check::follow::{self, Ending, Front, Seen, Stage};

/// One update that the window follows: the agent whose card has this key, the tab that its line was typed into, the version the row showed when
/// `Update` was pressed, how far it has got, and the tasks that are on their way in that stage (dropped with the follow, and replaced when the
/// stage changes), and the poll of the agent's version, which goes through every stage.
pub(super) struct Follow {
    pub(super) key: &'static str,
    pub(super) pane: PaneId,
    /// The line that was typed into the tab: the quiet watch looks for it on the screen (`follow::prompt_is_back`).
    line: &'static str,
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

impl Workspace {
    /// `Update` was pressed on the row of the agent whose card has this key, and whose version was `before`: its update line is typed into a new
    /// tab, in the folder of the tab that is open, and the tab is followed. One update of an agent is followed at a time, so a second press
    /// follows the new tab and the first one is only a tab. Return is pressed with the line only where the person asked for it
    /// (`agent_update_return`), in this Mac's window that is in front (`in_front`: a Computer's window, or a window behind another, shows
    /// no tab to the person), and for a line that is plain words: the tab that runs it is the one that was just opened and selected.
    pub(super) fn agent_update(
        &mut self,
        key: &'static str,
        line: &'static str,
        before: Option<String>,
        in_front: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let folder = self.current_directory(cx).or_else(crate::procinfo::home);
        let press = in_front && self.machine.is_none() && self.config.agent_update_return() && follow::is_plain(line);
        self.open_tab(folder, Some(if press { format!("{line}\r") } else { line.to_string() }), window, cx);
        let Some(pane) = self.tabs.get(self.active).map(|tab| tab.focused) else { return };
        self.update.follows.retain(|follow| follow.key != key);
        let wait = self.agent_update_wait(pane, cx);
        let watch = self.agent_update_watch(pane, cx);
        let poll = if before.is_some() { self.agent_update_poll(pane, key, cx) } else { None };
        self.update.follows.push(Follow { key, pane, line, before, stage: Stage::Typed, seen: false, wait: Some(wait), read: None, watch: Some(watch), poll, looked: false });
        self.agent_update_told(cx);
    }

    /// The Agents page of Settings asks for the same Update as the notice's, by the card's key: the line is the card's (an agent whose card has none
    /// is not updated here, whatever the page said), and the version it ran is the one the check found.
    pub fn agent_update_by_key(&mut self, key: &str, in_front: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(spec) = crate::vendors::by_key(key).map(|vendor| vendor.spec()) else { return };
        let Some(line) = spec.update_line else { return };
        let before = self.update.record.agents.iter().find(|look| look.key == spec.key).map(|look| look.installed.clone());
        self.agent_update(spec.key, line, before, in_front, window, cx);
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
        if !follow::prompt_is_back(&tail, self.update.follows[at].line) {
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

    /// The agent's version is read again where the first check read it, off the window's thread; what it came to is told to the follow.
    fn agent_update_read(&self, pane: PaneId, key: &'static str, cx: &mut Context<Self>) -> Option<Task<()>> {
        let vendor = crate::vendors::by_key(key)?;
        let dirs = self.update.dirs.clone();
        Some(cx.spawn(async move |this, cx| {
            let read = cx.background_executor().spawn(async move { crate::update_check::agents::read_again(vendor, &dirs) }).await;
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
        let ending = follow::ending(self.update.follows[at].before.as_deref(), read);
        if let Ending::Took { now } = &ending {
            self.agent_update_took(self.update.follows[at].key, now);
        }
        self.agent_update_to(at, Stage::Over(ending), cx);
        cx.notify();
    }

    /// The poll of the agent's own version: `follow::POLLS` times, each `follow::POLL_EVERY` (the ten minutes after `Update`), the program is asked for its
    /// version where the first check read it, off the window's thread, and what it said is told to the follow (`agent_update_polled`). One reading at a time:
    /// the next one is waited for only after the last one has come back, so a program is started once in a period and never in a burst. None where no place was
    /// given to look in (a window that was given none reads none) and where the card is not known.
    fn agent_update_poll(&self, pane: PaneId, key: &'static str, cx: &mut Context<Self>) -> Option<Task<()>> {
        let vendor = crate::vendors::by_key(key)?;
        if self.update.dirs.is_empty() {
            return None;
        }
        let dirs = self.update.dirs.clone();
        Some(cx.spawn(async move |this, cx| {
            for _ in 0..follow::POLLS {
                cx.background_executor().timer(follow::POLL_EVERY).await;
                let places = dirs.clone();
                let read = cx.background_executor().spawn(async move { crate::update_check::agents::read_again(vendor, &places) }).await;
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
        self.agent_update_took(self.update.follows[at].key, &now);
        self.agent_update_to(at, Stage::Over(Ending::Took { now }), cx);
        cx.notify();
        false
    }

    /// The agent is on another version than the check found: its look in the record and its row say the new one, and the file is written. The row
    /// stays in the list (with its sentence) until the person has seen it, and the rows are made again from the record after that.
    fn agent_update_took(&mut self, key: &str, now: &str) {
        if let Some(look) = self.update.record.agents.iter_mut().find(|look| look.key == key) {
            look.installed = now.to_string();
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
    pub(super) fn agent_update_pane_gone(&mut self, id: PaneId) {
        let Some(follow) = self.update.follows.iter_mut().find(|follow| follow.pane == id) else { return };
        if !matches!(follow.stage, Stage::Typed | Stage::Running) {
            return;
        }
        follow.stage = Stage::Over(Ending::Closed);
        follow.wait = None;
        follow.watch = None;
        follow.seen = false;
    }

    /// The list of the mark was opened: the rows that are over are seen by it.
    pub(super) fn agent_update_listed(&mut self) {
        for follow in self.update.follows.iter_mut().filter(|follow| follow.stage.is_over()) {
            follow.seen = true;
        }
    }

    /// The list of the mark was shut: what it showed of an update that is over has been seen, and the rows say what they said before. An
    /// agent that is on a new version is gone from the list when it is on the newest.
    pub(super) fn agent_update_unlisted(&mut self) {
        let had = self.update.follows.iter().any(|follow| follow.seen && matches!(follow.stage, Stage::Over(Ending::Took { .. })));
        self.update.follows.retain(|follow| !(follow.seen && follow.stage.is_over()));
        if had {
            let record = self.update.record.clone();
            self.update.learn(record);
        }
    }

    /// What the row of the agent with this key says instead of its versions while its update is followed; none where it says what it always did.
    pub(super) fn agent_update_sentence(&self, key: &str) -> Option<String> {
        self.update.follows.iter().find(|follow| follow.key == key)?.stage.sentence()
    }

    /// Whether the row of the agent with this key has its `Update` button: not while the line runs.
    pub(super) fn agent_update_button(&self, key: &str) -> bool {
        self.update.follows.iter().find(|follow| follow.key == key).is_none_or(|follow| follow.stage.has_button())
    }

    /// What the Agents page of Settings is told of the updates that are followed (b918): for each agent whose follow has something to say, the words of
    /// its row and whether it has its `Update`, from the same `Stage::sentence` and `Stage::has_button` as the list's rows (`agent_update_sentence`,
    /// `agent_update_button`), so that the page and the list say the same.
    pub fn agent_update_said(&self) -> Vec<follow::Said> {
        self.update.follows.iter().filter_map(|follow| follow::Said::of(follow.key, &follow.stage)).collect()
    }

    /// The shell is told what the follows say now, for the Agents page: when an update begins and whenever one goes to another stage. A tab that is
    /// closed and the list's closing change what a row says too and tell nothing until the next change: the page asks again when it is opened.
    fn agent_update_told(&self, cx: &mut Context<Self>) {
        cx.emit(WorkspaceEvent::AgentUpdates(self.agent_update_said()));
    }
}
