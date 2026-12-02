//! The window's part of cleaning a merged Task's Worktree by itself (b872, the owner's way A of `research_choices`; the setting is
//! `worktree_clean_days`, OFF unless it is turned on, and `worktree::clean` is the rule). It runs only while a window of THIS Mac is open: a first
//! look a minute and a half after the window starts and one every half hour after, each away from the window's thread, and each asks the clock
//! of the window (`sessions::wall_now`, which a scripted run holds still) once and hands it in. A scripted run or a golden never starts the look at
//! all (`CURSIO_SCRIPT`), and a window of another Computer has no folder of its own to clean.
//!
//! What it did is told in ONE line at the foot of the window, and written to the history file, with the reason (`worktree::clean::History`); a
//! Worktree that stays is said once for the same reason, so a Task that is kept for a week is not told at every look.
//!
//! The same look cleans away the Worktree of a Task that nobody has used for `worktree_idle_days` (b1554, OFF at `0`; the rule is `worktree::idle`), and the days of both rules, the one after
//! a merge and the one for a Task left alone, are each PROJECT's own where its table says so (`Config::for_folder`: a project that says `worktree_idle_days = 0` is left alone while the
//! general setting is on, and one that says a number is cleaned while it is off).
//!
//! The same look keeps the caps (b3715: `worktree_max_count`, `worktree_max_gb`, both OFF at `0`; the rule is `worktree::cap`): after the merged and the idle Tasks it takes the Worktree that
//! was used longest ago where a Project has more than the cap allows or all of them take more room than it allows, and only where Archive Task would take it without asking.

use super::*;
use crate::worktree::cap::{self, Caps, Taken};
use crate::worktree::clean::{self, Ask, History, Outcome};
use crate::worktree::idle;
use std::time::Duration;

mod in_use;

/// How long after the window starts the first look comes (the first minute of a window has enough to do), and how long between two looks.
pub(super) const FIRST_LOOK: Duration = Duration::from_secs(90);
pub(super) const EVERY: Duration = Duration::from_secs(30 * 60);

/// What the window keeps of the clean-up: the look that comes round while it is open, and the pass that is out now (one at a time).
#[derive(Default)]
pub(super) struct State {
    timer: Option<Task<()>>,
    pass: Option<Task<()>>,
    /// Where the history is kept when it is not in Cursio's data folder, which is where a test of its own puts it.
    pub(super) file: Option<PathBuf>,
}

impl State {
    /// Whether a pass is out, for a test that waits for it.
    #[cfg(test)]
    pub(super) fn is_out(&self) -> bool {
        self.pass.is_some()
    }

    /// Whether the look that comes round is started.
    #[cfg(test)]
    pub(super) fn is_looking(&self) -> bool {
        self.timer.is_some()
    }
}

/// Whether a window looks by itself at all: a window of this Mac (the folders of a Computer are not here to be cleaned, and its own window does it
/// there) and not a scripted run (its clock is held still and its folders are the script's).
pub(super) fn looks_by_itself(of_a_computer: bool, scripted: bool) -> bool {
    !of_a_computer && !scripted
}

/// The file that the history is kept in, in Cursio's data folder.
fn history_file() -> PathBuf {
    crate::config::data_dir().join(clean::FILE)
}

/// Unix seconds, from the clock that a scripted run holds still.
fn window_now() -> i64 {
    crate::sessions::wall_now().duration_since(std::time::UNIX_EPOCH).map_or(0, |since| since.as_secs() as i64)
}

impl Workspace {
    /// Starts the look that comes round while the window is open, when the window is this Mac's and is not a scripted run. It asks the
    /// setting at each look and not once, so that turning it on or off in Settings is followed at the next one.
    pub(super) fn start_clean_merged(&mut self, cx: &mut Context<Self>) {
        if !looks_by_itself(self.machine.is_some(), std::env::var_os("CURSIO_SCRIPT").is_some()) {
            return;
        }
        self.auto_clean.timer = Some(cx.spawn(async move |this, cx| {
            let mut wait = FIRST_LOOK;
            loop {
                cx.background_executor().timer(wait).await;
                wait = EVERY;
                if this.update(cx, |this, cx| this.clean_merged_now(window_now(), cx)).is_err() {
                    return;
                }
            }
        }));
    }

    /// One pass, at `now` (the clock is handed in), when a setting is on and no pass is out: the projects that the window knows are asked what GitHub merged, and what is safe and due is
    /// cleaned away; then what has lain unused for the days of its project is, by the same rule of what is safe; then what is over a cap is. The days are each project's own (`Config::for_folder`).
    pub(super) fn clean_merged_now(&mut self, now: i64, cx: &mut Context<Self>) {
        let caps = Caps { count: self.config.worktree_max_count, gb: self.config.worktree_max_gb };
        if self.machine.is_some() || self.auto_clean.pass.is_some() {
            return;
        }
        let projects = self.listed_projects();
        let days: Vec<(PathBuf, u32, u32)> = projects
            .iter()
            .map(|root| {
                let view = self.config.for_folder(root);
                (root.clone(), view.worktree_clean_days, view.worktree_idle_days)
            })
            .collect();
        if !caps.any() && days.iter().all(|(_, merged, unused)| *merged == 0 && *unused == 0) {
            return;
        }
        let merged: Vec<(PathBuf, u32)> = days.iter().filter(|rule| rule.1 > 0).map(|rule| (rule.0.clone(), rule.1)).collect();
        let unused: Vec<(PathBuf, u32)> = days.iter().filter(|rule| rule.2 > 0).map(|rule| (rule.0.clone(), rule.2)).collect();
        let file = self.auto_clean.file.clone().unwrap_or_else(history_file);
        // The folders that the panes of this window are in: a Worktree that one is in stays (its tab is open).
        let own: Vec<PathBuf> = self.panes.values().filter_map(|pane| pane.terminal.read(cx).cwd.clone()).collect();
        // What the person gave to run before a Worktree goes (`worktree_removed_command`), as the window's own removal runs it.
        let removed_command = self.config.worktree_removed_command.clone();
        self.auto_clean.pass = Some(cx.spawn(async move |this, cx| {
            let done = cx
                .background_executor()
                .spawn(async move {
                    // A Worktree stays while anything works in it, not only a pane of this window: an agent of another window, of a trial window or of a terminal that is not Cursio's has
                    // no pane here (b4711). What is there now is asked once, here, away from the window's thread, and the three rules are handed the one list.
                    let open = in_use::with_outside(own);
                    let held = cap::Ask { now, caps, open: open.clone(), removed_command: removed_command.clone() };
                    let idle_ask = idle::Ask { now, open: open.clone(), removed_command: removed_command.clone() };
                    let ask = Ask { now, days: 0, open, removed_command };
                    let history = History::at(file);
                    // The Tasks that GitHub merged go first (where a project's setting is on), and the Worktrees left alone and then what is over a cap are looked at after them.
                    let mut report = clean::Report::default();
                    for (project, days) in &merged {
                        let one = clean::pass(std::slice::from_ref(project), &Ask { days: *days, ..ask.clone() });
                        report.outcomes.extend(one.outcomes);
                        report.trouble.extend(one.trouble);
                    }
                    // What the person was told of already, for the same reason, is not said again; what is new is written, and is the line.
                    let new = clean::new_to_tell(&report.outcomes, &history.told());
                    let unused_new = idle::new_to_tell(&idle::pass(&unused, &idle_ask).outcomes, &history.told_idle());
                    let taken = if held.caps.any() { cap::pass(&projects, &held).taken } else { Vec::new() };
                    let wrote = [history.record(ask.now, &new), history.record_idle(ask.now, &unused_new), history.record_capped(ask.now, &taken, held.caps)];
                    let written = wrote.into_iter().find_map(|result| result.err()).map(|error| crate::io_words::why(&error));
                    (new, unused_new, taken, written)
                })
                .await;
            let _ = this.update(cx, |this, cx| this.clean_merged_done(done.0, done.1, done.2, caps, done.3, cx));
        }));
    }

    /// The pass ended: the line at the foot of the window says what was cleaned and what stays, what lay unused and what a cap took away, and nothing when there is nothing new.
    fn clean_merged_done(&mut self, new: Vec<Outcome>, unused: Vec<idle::Outcome>, taken: Vec<Taken>, caps: Caps, not_written: Option<String>, cx: &mut Context<Self>) {
        self.auto_clean.pass = None;
        if let Some(why) = not_written {
            eprintln!("cursio: the history of cleaned Worktrees was not written: {why}");
        }
        let lines: Vec<String> = [clean::line_for(&new), idle::line_for(&unused), cap::line_for(&taken, caps)].into_iter().flatten().collect();
        if !lines.is_empty() {
            self.tell_to_read(lines.join(" "), cx);
        }
    }
}
