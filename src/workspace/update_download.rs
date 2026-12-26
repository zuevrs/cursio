//! The download of a newer Cursio, in the window (`build135_updates_download`, t2 and t3): when the window asks for it, what it says of it, and who is told.
//!
//! `update_check/download.rs` knows HOW (one file, checked, never installed); this file knows WHEN. A download starts when the window of this Mac knows a
//! version that is newer than the one that runs (the daily check found it, a press of `Check for Updates` found it, or the file of the last look names it),
//! the switch `download_updates` is on beside `check_updates`, the file is not whole already, and the last try of that version did not end badly less than a
//! day ago (`download::due`). It waits as the check does while an agent of this window is at work (`update_check::step`: a minute, ten times at the most, and
//! then it leaves the asking to the next start), and then runs in the background: the window never waits for it and `render` never looks at the disk.
//!
//! What the window says of it is one `Standing` (`Nothing`, `Waiting`, `Going`, `Whole`, `Failed`), made of what this window has under way (`Fetching`) and,
//! when it has nothing, of what the record and the folder say (`Notice::standing`). The About page is TOLD it (`WorkspaceEvent::UpdateStanding`), the list
//! and the card say its one word on Cursio's row, and nothing here changes the rows of the notice themselves, so the card does not come again when the
//! file is whole.
//!
//! This file never opens, mounts, installs or replaces anything. A press of `Update` does: on a PC it brings the zip in beside the build that runs, and on a Mac it opens the dmg and copies its app out beside
//! the one that runs, where that app can be replaced from where it stands (`update_window.rs` and `mac_install`), and asks this file for the download at once (`update_download_begin`), whole already or not, and goes
//! on when it stands. A file that is whole is only looked at again, its sum and, where the build holds the release key, its signed list (`download::fetch_trust`), and is taken again if the disk changed it: nothing
//! is opened, and so nothing is put in place, that was not checked at the press. A folder that holds a file nobody needs (the version that runs is the newest, or the look was turned off) is cleared when no window is fetching.

use super::update_notice::Notice;
use super::*;
use crate::update_check::signed::Trust;
use crate::update_check::{self, Step, download};
use download::{Outcome, Standing};

/// Whether this computer may take the file at all: the release carries one file for a Mac with Apple silicon (the dmg) and one for a PC with x64 (the zip), and
/// `download::System` knows which of the two this is, if either.
pub(super) const MAY_DOWNLOAD: bool = download::System::this().is_some();

/// What the row says when a press of `Retry` could not begin the download at all.
const NOT_BEGUN: &str = tr_const!("The download could not be started");

/// A download that this window has under way, or has waiting.
pub(super) struct Fetching {
    /// The version that is fetched (the newest, as the record named it when the download was asked for).
    pub(super) version: String,
    /// Whether it waits for the agents of this window to rest.
    pub(super) waiting: bool,
}

impl Notice {
    /// Cursio's own folder: where `update.json` is kept, and the folder `updates` beside it.
    pub(super) fn root(&self) -> PathBuf {
        self.path.parent().map(Path::to_path_buf).unwrap_or_default()
    }

    /// What is said of the download of this version now: what this window has under way, or else what the record and the folder say.
    pub(super) fn download(&self, newest: &str) -> Standing {
        match &self.fetching {
            Some(fetching) if fetching.version == newest => {
                if fetching.waiting {
                    Standing::Waiting
                } else {
                    Standing::Going
                }
            }
            _ => self.standing.clone(),
        }
    }

    /// Reads what the record and the folder say of the newest version (`learn` does it each time the window takes a record).
    pub(super) fn see_download(&mut self) {
        self.standing = if self.repo.is_some() { download::standing(&self.record, &self.installed, &self.root()) } else { Standing::Nothing };
    }

    /// What the release's signature said of the file of `newest`, as the record keeps it beside the file's tag: `Unchecked` where this build asks for no signature, and for a file of another version.
    pub(super) fn download_trust(&self, newest: &str) -> Trust {
        match download::tag_for(newest) {
            Some(tag) if self.record.downloaded == tag => Trust::from_word(&self.record.download_trust),
            _ => Trust::Unchecked,
        }
    }

    /// What this window says of the download of the newest version it knows of.
    pub(super) fn download_now(&self) -> Standing {
        match self.record.newer_than(&self.installed) {
            Some(newest) => self.download(newest),
            None => Standing::Nothing,
        }
    }
}

impl Workspace {
    /// What the window says of the download: none while the look is off or this is the window of another computer.
    pub fn update_standing(&self) -> Standing {
        if self.machine.is_some() || !self.config.check_updates() { Standing::Nothing } else { self.update.download_now() }
    }

    /// The word that the list and the card say on Cursio's row, when one is to be said (`Standing::word`).
    pub(super) fn update_download_word(&self) -> Option<&'static str> {
        self.update_standing().word()
    }

    /// Tells the settings (About) what the download stands at.
    pub(super) fn update_changed(&mut self, cx: &mut Context<Self>) {
        cx.emit(WorkspaceEvent::UpdateStanding(self.update_standing()));
    }

    /// Starts the download that is wanted, when one is, and none is under way: the one place that asks `download::due`.
    pub(super) fn update_download_start(&mut self, cx: &mut Context<Self>) {
        self.update_download_begin(false, cx);
        // The check of the program that runs asks after the same looks (`update_official.rs`).
        self.update_official_begin(cx);
        // A file that is whole already (an earlier look fetched it) is where the update that goes by itself begins (`install_updates`, `update_window.rs`).
        self.update_auto(cx);
    }

    /// `Retry` on a download that failed (`Act::Download`): the file is asked for again now. A look would not do it, for one made within a minute is answered from memory and `download::due` leaves
    /// a version whose last try ended badly alone for a day, so the row used to say `Retry` and nothing came of the press. It is asked as a press of `Update` asks it, with no wait for the agents and no
    /// pause, and nothing is opened. Where nothing could be begun the row says so, in place of offering the same press as if it had begun.
    pub(super) fn update_download_again(&mut self, cx: &mut Context<Self>) {
        if self.update_download_begin(true, cx) {
            return;
        }
        self.update.standing = Standing::Failed(tr!(NOT_BEGUN).to_string());
        self.update_changed(cx);
        cx.notify();
    }

    /// `update_download_start`, or (`asked`) the download that a press of `Update` asks for on Windows or a Mac (`update_window.rs`): the person has said they want the file now, so it is
    /// fetched whether `download_updates` is on or not, with no wait for the agents to rest and no day's pause after a try that ended badly, and a file that is whole already is looked at again
    /// (`download::fetch_trust` asks the network for nothing then, unless the signed list has to be fetched). Says whether a download is under way when it returns, which is no more than the one
    /// that was already.
    pub(super) fn update_download_begin(&mut self, asked: bool, cx: &mut Context<Self>) -> bool {
        if self.machine.is_some() || !self.config.check_updates() {
            return false;
        }
        let Some(repo) = self.update.repo.clone() else { return false };
        let root = self.update.root();
        // The version that runs is the newest, or newer: whatever an earlier look fetched is of no use now.
        if self.update.record.newer_than(&self.update.installed).is_none() && self.update.fetch.is_none() {
            cx.background_executor().spawn(async move { download::clear(&root) }).detach();
            return false;
        }
        // A download that waits for the agents of this window to rest is let go of, so that the one the person asked for begins now.
        if asked && self.update.fetching.as_ref().is_some_and(|fetching| fetching.waiting) {
            self.update.fetching = None;
            self.update.fetch = None;
        }
        if self.update.fetch.is_some() {
            return self.update.fetching.as_ref().is_some_and(|fetching| {
                Some(fetching.version.as_str()) == self.update.record.newer_than(&self.update.installed)
            });
        }
        if !MAY_DOWNLOAD || !(asked || self.config.downloads()) {
            return false;
        }
        let Some(program) = self.update.program.clone() else { return false };
        let wanted = if asked {
            // The newest version, whole already or not: a press opens nothing that was not checked just now, so a whole file is looked at again here, and taken again if it no longer stands.
            self.update.record.newer_than(&self.update.installed).map(str::to_string)
        } else {
            download::due(&self.update.record, &self.update.installed, &root, update_check::now())
        };
        let Some(version) = wanted else { return false };
        if asked {
            // A press of `Update` reads the way to GitHub again, as a press of `Check for Updates` does.
            update_check::transport::forget();
        }
        self.update.fetching = Some(Fetching { version: version.clone(), waiting: !asked });
        self.update_changed(cx);
        cx.notify();
        self.update.fetch = Some(cx.spawn(async move |this, cx| {
            // The rule of the check: while an agent of this window is at work nothing is asked; the look is made again after a minute, ten times at
            // the most, and a download that has to give up leaves no trace (the next start makes it again). A download that a person asked for does not wait.
            let mut waited = 0;
            if !asked {
                loop {
                    let Ok((on, working)) = this.update(cx, |this, cx| (this.config.check_updates() && this.config.downloads(), this.any_agent_working(cx))) else {
                        return;
                    };
                    if !on {
                        let _ = this.update(cx, |this, cx| this.update_download_over(None, cx));
                        return;
                    }
                    match update_check::step(working, waited) {
                        Step::Ask => break,
                        Step::Wait => {
                            waited += 1;
                            cx.background_executor().timer(update_check::WAIT).await;
                        }
                        Step::GiveUp => {
                            let _ = this.update(cx, |this, cx| this.update_download_over(None, cx));
                            return;
                        }
                    }
                }
            }
            let begun = this.update(cx, |this, cx| {
                if let Some(fetching) = this.update.fetching.as_mut() {
                    fetching.waiting = false;
                }
                this.update_changed(cx);
                cx.notify();
            });
            if begun.is_err() {
                return;
            }
            let wanted = version.clone();
            let outcome = cx
                .background_executor()
                .spawn(async move {
                    let tools = download::Tools::new(&program);
                    download::fetch_trust(&tools, &repo, &wanted, &root)
                })
                .await;
            let _ = this.update(cx, |this, cx| this.update_download_over(Some(outcome), cx));
        }));
        true
    }

    /// A download is over: it ended (`outcome`, with what the release's signature said of the file) or never began (none: the switch went off, or an agent kept the window busy for good).
    /// What it came to is kept in the record (`download::learn_trust`), which the window learns as it learns every answer, and the settings are told. The update from the window, when a
    /// press of `Update` is waiting for the file, goes on from here.
    fn update_download_over(&mut self, outcome: Option<(Outcome, Trust)>, cx: &mut Context<Self>) {
        let Some(fetching) = self.update.fetching.take() else { return };
        self.update.fetch = None;
        // Another window held the folder, or the signed checksums could not be asked for: the file was not looked at again, and a file that stands whole is not taken for one that was.
        let unlooked = match &outcome {
            Some((Outcome::Busy, _)) => Some(tr!(update_window::ANOTHER_WINDOW_WORDS)),
            Some((Outcome::Failed(_), _)) => Some(tr!(update_window::UNCHECKED_AGAIN_WORDS)),
            _ => None,
        };
        if Some(fetching.version.as_str()) != self.update.record.newer_than(&self.update.installed) {
            self.update.see_download();
            self.update_changed(cx);
            self.update_download_start(cx);
            cx.notify();
            return;
        }
        if let (Some((outcome, trust)), Some(tag)) = (outcome, download::tag_for(&fetching.version)) {
            let record = download::learn_trust(self.update.record.clone(), &tag, &outcome, trust, update_check::now());
            self.update_learn(record, true, cx);
        }
        self.update.see_download();
        self.update_changed(cx);
        self.update_inside_file(unlooked, cx);
        self.update_auto(cx);
        cx.notify();
    }

    /// The switch `download_updates` changed. On: what is wanted starts now. Off: a download that waits is let go of; one that is under way ends (a half
    /// file is worse than a whole one), and nothing new starts.
    pub(super) fn update_download_switched(&mut self, on: bool, cx: &mut Context<Self>) {
        if on {
            self.update_download_start(cx);
        } else if self.update.fetching.as_ref().is_some_and(|fetching| fetching.waiting) {
            self.update.fetching = None;
            self.update.fetch = None;
            self.update.see_download();
            self.update_changed(cx);
            cx.notify();
        }
    }

    /// The channel was changed (`update_channel`): what the look found on the other one is let go (the mark, the row, the file of a version that the new
    /// channel may not name), and the next look (`Check now`, or the next start) asks the new one. The agents' part of the record stays as it is.
    pub(super) fn update_channel_switched(&mut self, cx: &mut Context<Self>) {
        if !self.config.check_updates() {
            return;
        }
        self.update_download_forget(cx);
        let mut record = self.update.record.clone();
        record.answered = 0;
        record.newest.clear();
        record.failed.clear();
        record.downloaded.clear();
        record.download_failed.clear();
        record.download_failed_at = 0;
        record.download_words.clear();
        record.download_trust.clear();
        self.update_learn(record, true, cx);
        self.update_changed(cx);
    }

    /// The look was turned off: what it downloaded is let go with what it found, unless a download is under way (the next start clears it then).
    pub(super) fn update_download_forget(&mut self, cx: &mut Context<Self>) {
        let root = self.update.root();
        let busy = self.update.fetching.as_ref().is_some_and(|fetching| !fetching.waiting);
        self.update.fetching = None;
        self.update.fetch = None;
        self.update.standing = Standing::Nothing;
        if !busy && self.update.repo.is_some() {
            cx.background_executor().spawn(async move { download::clear(&root) }).detach();
        }
        self.update_changed(cx);
    }
}
