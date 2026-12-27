//! The versions of the agents' programs read again where the file under a kept version is not the file that runs now (`update_check/reread.rs`).
//!
//! A version that the pass read yesterday is the card's, the list's and the Updates page's word for an agent until the next pass; a copy that was put in front of it, or an update that the person ran by
//! another road, makes that word one of a file that is no more the one that runs. So the window looks at the files again, and reads the version of the ones that moved, in the background and one at a time,
//! when a record that was kept or found is learnt (the card and the rows are made from it), when the Updates page is opened, and when the window comes back to the front after a minute away. An update that runs
//! here, or in a Terminal tab that is followed, reads its agent's version at its own end (`agent_update.rs`), by the rule that names the copy. The feed is not asked, and nothing is said of it: `Checked ...`
//! is when the feed was looked at.

use super::*;
use crate::update_check::reread;

/// How long the window has to be away from the front for its return to read the versions again.
const AWAY: Duration = Duration::from_secs(60);

impl Workspace {
    /// Reads, in the background, the versions of the agents whose program is another file than the one that their kept version was read from (`reread::reread`), and puts what it read into the record and the
    /// rows. One read at a time is on its way; a window that was given no places reads none, and the switch of the look off reads none.
    pub(super) fn update_reread(&mut self, cx: &mut Context<Self>) {
        if self.machine.is_some() || !self.config.check_updates() || self.update.dirs.is_empty() || self.update.record.agents.is_empty() {
            return;
        }
        if self.update.reread.is_some() {
            // The first pass may already have looked at the agent that just changed. Keep one more pass, however many events arrive together.
            self.update.reread_pending = true;
            return;
        }
        let (record, dirs, busy) = (self.update.record.clone(), self.update.places(), self.update_going());
        let refresh = std::mem::take(&mut self.update.refresh_offers);
        let config = self.config.clone();
        let omp_line = crate::update_check::thread_program::line_of(crate::vendors::VendorId::Omp, &config);
        self.update.reread = Some(cx.spawn(async move |this, cx| {
            let (snapshot, setup, selection) = (record.clone(), config.clone(), crate::agents::copies::generation());
            let found = cx.background_executor().spawn(async move {
                crate::update_check::thread_program::repair_reread(&record, &dirs, &busy, &omp_line);
                let mut record = record;
                if refresh {
                    record.recheck_offers();
                }
                super::agent_update::reread_selected(&record, &dirs, &busy, &config)
            }).await;
            let _ = this.update(cx, |this, cx| {
                if this.machine.is_some() {
                    this.update.reread = None;
                    this.update.reread_pending = false;
                    this.update.refresh_offers = false;
                    return;
                }
                let mut found = found;
                found.retain(|read| {
                    let key = read.vendor.spec().key;
                    let current = &this.update.record;
                    let same = crate::update_check::thread_program::line_of(read.vendor, &setup) == crate::update_check::thread_program::line_of(read.vendor, &this.config);
                    let installed = |record: &crate::update_check::Record| record.agents.iter().find(|look| look.key == key).map(|look| look.installed.clone());
                    let keep = selection == crate::agents::copies::generation() && same && snapshot.file_of(key) == current.file_of(key) && installed(&snapshot) == installed(current);
                    this.update.reread_pending |= !keep;
                    keep
                });
                this.update_reread_finished(found, cx);
            });
        }));
    }

    pub(super) fn update_reread_finished(&mut self, found: Vec<reread::Reread>, cx: &mut Context<Self>) {
        self.update.reread = None;
        self.update_reread_done(found, cx);
        if std::mem::take(&mut self.update.reread_pending) {
            self.update_reread(cx);
        }
    }

    /// An ended failure must not block a new reading after a manual repair.
    fn update_going(&self) -> Vec<&'static str> {
        self.update.runs.iter().filter(|run| run.state.is_running()).map(|run| run.key)
            .chain(self.update.follows.iter().filter(|follow| !follow.stage.is_over()).map(|follow| follow.key))
            .collect()
    }

    /// What the read came to: for each agent that was read, the version and the file in the record (`reread::apply`), and the rows made again from it. An agent whose update began while the read went on is
    /// left to its own road. Where only the files are new, they are kept and nothing is told or drawn.
    fn update_reread_done(&mut self, mut found: Vec<reread::Reread>, cx: &mut Context<Self>) {
        let busy = self.update_going();
        found.retain(|read| !busy.contains(&read.vendor.spec().key));
        if found.is_empty() || !self.config.check_updates() {
            return;
        }
        let record = reread::apply(self.update.record.clone(), &found);
        if record == self.update.record {
            return;
        }
        let mut facts = record.clone();
        facts.agents_files = self.update.record.agents_files.clone();
        let told = facts != self.update.record;
        // What the window holds as its own (the pair that stuck, what was tried by hand) is mended in the record that it has first, so that `learn` takes the mended lists and not the old ones.
        self.update.record = record.clone();
        if told {
            self.update.learn(record);
            self.update_list_ends_with_its_rows(cx);
        }
        if self.update.keeps_file() {
            self.update.record.save(&self.update.path);
        }
        if told {
            self.agent_update_told(cx);
            cx.notify();
        }
    }

    /// The Updates page was opened (`SettingsEvent::ReadVersionsAgain`).
    pub fn read_versions_again(&mut self, cx: &mut Context<Self>) {
        // Settings just reloaded the file. Even an unchanged scan must restore
        // the live record when its last save failed or the window is still open.
        if self.machine.is_none() && self.config.check_updates() {
            self.agent_update_told(cx);
            self.update.refresh_offers = true;
        }
        self.update_reread(cx);
    }

    /// The window was brought to the front or left it: one that comes back after a minute away has the files that were changed meanwhile read again.
    pub fn window_front(&mut self, active: bool, cx: &mut Context<Self>) {
        if !active {
            self.update.left_at.get_or_insert_with(Instant::now);
        } else if self.update.left_at.take().is_some_and(|at| at.elapsed() >= AWAY) {
            self.update_reread(cx);
        }
    }
}
