//! The window's part of cleaning a merged Task's Worktree by itself (b872, the owner's way A of `research_choices`; the setting is
//! `worktree_clean_days`, OFF unless it is turned on, and `worktree::clean` is the rule). It runs only while a window of THIS Mac is open: a first
//! look a minute and a half after the window starts and one every half hour after, each away from the window's thread, and each asks the clock
//! of the window (`sessions::wall_now`, which a scripted run holds still) once and hands it in. A scripted run or a golden never starts the look at
//! all (`CURSIO_SCRIPT`), and a window of another Computer has no folder of its own to clean.
//!
//! What it did is told in ONE line at the foot of the window, and written to the history file, with the reason (`worktree::clean::History`); a
//! Worktree that stays is said once for the same reason, so a Task that is kept for a week is not told at every look.

use super::*;
use crate::worktree::clean::{self, Ask, History, Outcome};
use std::time::Duration;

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
    #[cfg(unix)]
    pub(super) fn is_out(&self) -> bool {
        self.pass.is_some()
    }

    /// Whether the look that comes round is started.
    #[cfg(test)]
    #[cfg(unix)]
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

    /// One pass, at `now` (the clock is handed in), when the setting is on and no pass is out: the projects that the window knows are asked what
    /// GitHub merged, and what is safe and due is cleaned away.
    pub(super) fn clean_merged_now(&mut self, now: i64, cx: &mut Context<Self>) {
        let days = self.config.worktree_clean_days;
        if days == 0 || self.machine.is_some() || self.auto_clean.pass.is_some() {
            return;
        }
        let file = self.auto_clean.file.clone().unwrap_or_else(history_file);
        let projects = projects::listed(self.projects.recents.list(), &self.projects.scanned);
        // The folders that the panes of this window are in: a Worktree that one is in stays (its tab is open).
        let open: Vec<PathBuf> = self.panes.values().filter_map(|pane| pane.terminal.read(cx).cwd.clone()).collect();
        let ask = Ask { now, days, open };
        self.auto_clean.pass = Some(cx.spawn(async move |this, cx| {
            let done = cx
                .background_executor()
                .spawn(async move {
                    let history = History::at(file);
                    let report = clean::pass(&projects, &ask);
                    // What the person was told of already, for the same reason, is not said again; what is new is written, and is the line.
                    let new = clean::new_to_tell(&report.outcomes, &history.told());
                    let written = history.record(ask.now, &new).err().map(|error| crate::io_words::why(&error));
                    (new, written)
                })
                .await;
            let _ = this.update(cx, |this, cx| this.clean_merged_done(done.0, done.1, cx));
        }));
    }

    /// The pass ended: the line at the foot of the window says what was cleaned and what stays, and nothing when there is nothing new.
    fn clean_merged_done(&mut self, new: Vec<Outcome>, not_written: Option<String>, cx: &mut Context<Self>) {
        self.auto_clean.pass = None;
        if let Some(why) = not_written {
            eprintln!("cursio: the history of cleaned Worktrees was not written: {why}");
        }
        if let Some(line) = clean::line_for(&new) {
            self.tell_to_read(line, cx);
        }
    }
}
