//! The update from the window, on Windows (build238, item 4) and on a Mac (`update_window/mac.rs`): a press of `Update` brings the new build in beside the one that runs, a press of `Restart to update` makes it current,
//! starts it and ends this window. Nothing restarts by itself unless `install_updates` is on (`Auto`, at the end of this file), and the old build stays in its folder for a way back.
//!
//! The steps, each in the background and each said on the card as it goes (`Phase`): the file (`update_download.rs` fetches it and checks its sum; a press asks for it at once, and a file
//! that is whole already is looked at again, its sum and, where the build holds the release key, its signed list, before anything is opened), the zip opened into a folder of its own beside
//! the build that runs, and the new program asked who it is (`win_install::beside`). When it has answered, the card says `Downloaded and checked` (and whether the release is signed, where
//! the build can tell) and has the button. The language of the new build (`wire::VERSION`) is compared with the one that is spoken now, because this window and the session
//! server that holds the panes are one build and speak one language: where it is the same, the panes and the agents in them keep running, and where it is not, the card says so first and
//! asks (`Update and end the panes`, or `Not now`).
//!
//! A restart is: the pointer `current` is written to name the new build, the small program beside the folders is started (it starts what `current` names), and this window ends as
//! `Quit` ends it, so the session server and its panes stay. For another language the panes are ended first, as `Quit and end all panes` ends them, and only then is the new build started,
//! so that it does not meet the old server. The launcher and the small program at the root of the install are never written here: a release that has to change them says to run the
//! setup again, and the card says so too.
//!
//! Only a window that runs from one of the folders of `win_install` (`Notice::install`) or from an app that can be replaced (`Notice::mac`, `mac_install`) has any of this; every other window keeps the button that
//! opens the page of the release. The steps that differ (the file is a zip opened into a folder, or a dmg opened and its app copied out; the pointer is written, or the app is exchanged; the small program of the
//! setup is started, or a helper opens the app once this window has ended) are in `win_install::beside` and `mac_install`; the card, the phases and the language of the panes are one.

mod mac;
#[cfg(test)]
mod mac_tests;

use super::update_notice::{Action, Newer, Notice};
use super::*;
use crate::update_check::download::Standing;
use crate::update_check::signed::Trust;
use crate::win_install::beside::{self, Checked};
use crate::win_install::says::{self, Language};

/// What the card says besides the state of the update, once the new build is there: what an update from a window does not change.
pub(super) const LAUNCHER_NOTE: &str = tr_const!("The launcher and the small program that starts Cursio stay as they are. When a release says so, run the setup again.");

/// The same for a Mac, once the new build is there: where the app that was replaced is kept.
pub(super) const WAY_BACK_NOTE: &str = tr_const!("The old Cursio stays in Cursio's own folder until the next update, for a way back.");

/// What the card adds once the new build is there when the release's list of checksums was signed and names this very download.
pub(super) const SIGNED_WORDS: &str = tr_const!("The download matches the checksums that this release signed.");

/// What the card adds when the release has no signature (an alpha of before signing): that only the download's own checksum was checked.
pub(super) const UNSIGNED_WORDS: &str = tr_const!("This release is not signed, so only its own checksum was checked.");

/// What the update says when another window of Cursio holds the folder of the downloads, so that the file could not be looked at again: nothing is opened that was not.
pub(super) const ANOTHER_WINDOW_WORDS: &str = tr_const!("another window of Cursio is at the download, so try again in a minute");

/// What the update says when the file is there but the release's signed checksums could not be looked at again (they did not come, or could not be kept): nothing is opened that was not.
pub(super) const UNCHECKED_AGAIN_WORDS: &str = tr_const!("the signed checksums could not be looked at again, so try again in a minute");

/// What the card adds of the release's signature once the new build is there, in so many words: nothing where this build asks for no signature (it has no key to check one with).
pub(super) fn trust_words(trust: Trust) -> Option<&'static str> {
    match trust {
        Trust::Signed => Some(tr!(SIGNED_WORDS)),
        Trust::Unsigned => Some(tr!(UNSIGNED_WORDS)),
        Trust::Unchecked => None,
    }
}

/// What the card says, where the panes keep running, of a Thread that is open: its engine is a program that the server started, so it stays the old build's until a new Thread is
/// started. Where the panes are ended instead (another language) the engines end with them, and the card does not say it.
pub(super) const THREAD_KEEPS_ENGINE: &str = tr_const!("A Thread that is open keeps its old engine until you start a new one.");

/// Where the update that a press of `Update` began has got to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Phase {
    /// The file is on its way, or its sum is being looked at again.
    File,
    /// The zip is being opened beside the build that runs.
    Open,
    /// The new program is being asked who it is.
    Check,
    /// The new build is there and has answered: it waits for the person. The language says whether the panes that run now can stay.
    Ready(Language),
    /// The pointer is being written and the new build started.
    Leaving,
    /// It stopped, and why (the words have no full stop).
    Failed(String),
}

/// What the card offers for the update of a row, as the buttons of the card are drawn from it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Choice {
    /// `Update`: nothing was begun, or the last try stopped.
    Update,
    /// `Restart to update`: the new build is there and the panes can stay.
    Restart,
    /// `Update and end the panes`, with `Not now` before it: the new build speaks another language.
    EndPanes,
    /// Nothing to press: a step is under way.
    Nothing,
}

impl Choice {
    /// The words on the second button of the card; none where there is no second button.
    pub(super) fn label(self) -> Option<&'static str> {
        match self {
            Choice::Update => Some(tr!("Update")),
            Choice::Restart => Some(tr!("Restart to update")),
            Choice::EndPanes => Some(tr!("Update and end the panes")),
            Choice::Nothing => None,
        }
    }

    /// The words on the button of the list: the list has no room for a sentence, so a build of another language is asked about on the card, which the button brings back.
    pub(super) fn list_label(self) -> Option<&'static str> {
        match self {
            Choice::EndPanes => Some(tr!("Restart to update")),
            other => other.label(),
        }
    }

    /// The words on the first button of the card, which puts the card away and leaves the mark: where the card asks, it is `Not now`.
    pub(super) fn put_away(self) -> &'static str {
        if self == Choice::EndPanes { tr!("Not now") } else { tr!("Later") }
    }
}

/// What is offered while the update is in `phase` (none: it was not begun).
pub(super) fn choice(phase: Option<&Phase>) -> Choice {
    match phase {
        None | Some(Phase::Failed(_)) => Choice::Update,
        Some(Phase::Ready(Language::Same)) => Choice::Restart,
        Some(Phase::Ready(Language::Another { .. })) => Choice::EndPanes,
        Some(Phase::File | Phase::Open | Phase::Check | Phase::Leaving) => Choice::Nothing,
    }
}

/// What the card says when the update stopped: why, and that its button is `Update` again, which is the way on. A reason that already names its own step
/// (`so try again in a minute`, `so run the setup again`) is not told a second time.
pub(super) fn update_failed_words(why: &str) -> String {
    let why = why.trim().trim_end_matches('.');
    let said = tr_f!("The update stopped: {why}", why = why);
    if why.contains("try again") || why.contains("run the setup") {
        return format!("{said}.");
    }
    format!("{}.", crate::io_words::with_next(&said, tr!("Press Update to try again")))
}

impl Phase {
    /// The sentence of the card in this phase, in the person's words (Pane, Tab and Thread, not the words of the machinery).
    pub(super) fn sentence(&self) -> String {
        match self {
            Phase::File => tr!("Downloading.").to_string(),
            Phase::Open => tr!("Opening the download.").to_string(),
            Phase::Check => tr!("Checking the new build.").to_string(),
            Phase::Ready(Language::Same) => tr_f!("Downloaded and checked. Restart to update opens the new build and closes this window; your panes and agents keep running. {keeps}", keeps = tr!(THREAD_KEEPS_ENGINE)),
            Phase::Ready(Language::Another { .. }) => {
                tr!("Downloaded and checked. This build speaks another language than the server that holds your panes, so they cannot go on in it. Update and end the panes closes them and opens the new build; Not now leaves everything as it is.")
                    .to_string()
            }
            Phase::Leaving => tr!("Starting the new build.").to_string(),
            Phase::Failed(words) => update_failed_words(words),
        }
    }

    /// The one word that the list and a script say of it, in the place of the word of the download.
    pub(super) fn word(&self) -> &'static str {
        match self {
            Phase::File => tr!("downloading"),
            Phase::Open => tr!("opening"),
            Phase::Check => tr!("checking"),
            Phase::Ready(Language::Same) => tr!("ready to restart"),
            Phase::Ready(Language::Another { .. }) => tr!("ready, panes must end"),
            Phase::Leaving => tr!("starting"),
            Phase::Failed(_) => tr!("update stopped"),
        }
    }
}

/// The update that a press of `Update` began: which version, how far it has got, and the work of the step that is under way.
pub(super) struct Inside {
    pub(super) version: String,
    pub(super) phase: Phase,
    /// The step that is in the background: it ends with the window, or when the update is let go of.
    task: Option<Task<()>>,
}

impl Inside {
    pub(super) fn new(version: &str, phase: Phase) -> Inside {
        Inside { version: version.to_string(), phase, task: None }
    }
}

impl Notice {
    /// The update from the window that is about the version of this row: none for any other row, and none for another version.
    pub(super) fn inside_of(&self, row: &Newer) -> Option<&Inside> {
        self.inside.as_ref().filter(|inside| row.action == Action::InWindow && inside.version == row.newest)
    }
}

impl Workspace {
    /// What the card offers for this row: none where the row is not the update from the window.
    pub(super) fn update_choice(&self, row: &Newer) -> Option<Choice> {
        (row.action == Action::InWindow).then(|| choice(self.update.inside_of(row).map(|inside| &inside.phase)))
    }

    /// What the card says under its first line for the update from the window, once it was begun: where it stands, and where it is ready, what the launcher is. None while it
    /// was not (the card says what the button does, as it does for every row).
    pub(super) fn update_inside_detail(&self, row: &Newer) -> Option<String> {
        let inside = self.update.inside_of(row)?;
        Some(match inside.phase {
            Phase::Ready(_) => match trust_words(self.update.download_trust(&inside.version)) {
                Some(more) => format!("{} {more}", inside.phase.sentence()),
                None => inside.phase.sentence(),
            },
            _ => tr_f!("You have {}. {}", row.installed, inside.phase.sentence()),
        })
    }

    /// The second line of the card's text, where there is one: what an update from a window does not change (on a Mac, where the old app is kept), or, on a Mac whose app cannot be replaced from where it
    /// stands, why the button opens the page.
    pub(super) fn update_inside_note(&self, card: &[Newer]) -> Option<&'static str> {
        match card {
            [one] if self.update.inside_of(one).is_some_and(|inside| matches!(inside.phase, Phase::Ready(_))) => {
                Some(if self.update.mac.is_some() { tr!(WAY_BACK_NOTE) } else { tr!(LAUNCHER_NOTE) })
            }
            [one] if matches!(one.action, Action::OpenPage(_)) => self.update.mac_why,
            _ => None,
        }
    }

    /// The word of the update that a list row and a script say after the versions, when one was begun.
    pub(super) fn update_inside_word(&self, row: &Newer) -> Option<&'static str> {
        self.update.inside_of(row).map(|inside| inside.phase.word())
    }

    /// The card is where the answer is told: it comes up (again) for the row of the update, alone.
    fn update_inside_show(&mut self) {
        let rows: Vec<Newer> = self.update_rows().iter().filter(|row| row.action == Action::InWindow).cloned().collect();
        if !rows.is_empty() {
            self.update.card = rows;
        }
    }

    /// The button of the row of the update (the card's second button when it says `Update` or `Restart to update`, and the list's button): what it does depends on how far the
    /// update has got. Nothing begun, or stopped: it begins. Ready for the panes to stay: the build is made current, started, and this window ends. Ready for the panes to end:
    /// the card asks (its own button ends them), so from the list nothing happens but that the card comes back. A step under way has no button.
    pub(super) fn update_inside_press(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(row) = self.update_rows().iter().find(|row| row.action == Action::InWindow).cloned() else { return };
        match self.update.inside_of(&row).map(|inside| inside.phase.clone()) {
            None | Some(Phase::Failed(_)) => self.update_inside_begin(&row, cx),
            Some(Phase::Ready(Language::Same)) => self.update_inside_leave(false, cx),
            Some(Phase::Ready(Language::Another { .. }) | Phase::File | Phase::Open | Phase::Check | Phase::Leaving) => {}
        }
        self.close_update_list(window, cx);
        self.update_inside_show();
        cx.notify();
    }

    /// `Update`: the file first, and always from the download step (`update_download_begin`): where it is whole already (the daily look fetched it) that step only looks at it again, its sum and,
    /// where this build holds the release key, its signed list, and takes it again if the disk changed it, so that nothing is opened, and nothing is put in place, that was not checked at this
    /// press; under way, the end of the download goes on from here (`update_inside_file`); otherwise it is asked for now, whatever the switch for downloads says.
    fn update_inside_begin(&mut self, row: &Newer, cx: &mut Context<Self>) {
        self.update.inside = Some(Inside::new(&row.newest, Phase::File));
        if !self.update_download_begin(true, cx) {
            self.update_inside_failed(tr!("the download could not be started").to_string(), cx);
        }
    }

    /// A download is over (`update_download_over`): where a press is waiting for it, the update goes on with the file or stops with the words of the failure. `unlooked` is what to say when the
    /// file was not looked at again (another window held the folder, or the signed checksums could not be asked for): a file that stands whole then is not one that was checked at this press,
    /// so the update stops and says to try again, and the file stays where it is.
    pub(super) fn update_inside_file(&mut self, unlooked: Option<&'static str>, cx: &mut Context<Self>) {
        if !self.update.inside.as_ref().is_some_and(|inside| inside.phase == Phase::File) {
            return;
        }
        let standing = self.update.standing.clone();
        if let (Standing::Whole(_), Some(words)) = (&standing, unlooked) {
            return self.update_inside_failed(words.to_string(), cx);
        }
        match standing {
            Standing::Whole(zip) => self.update_inside_open(zip, cx),
            Standing::Failed(words) => self.update_inside_failed(words, cx),
            _ => self.update_inside_failed(tr!("the download did not come, so try again in a minute").to_string(), cx),
        }
    }

    /// The zip is opened beside the build that runs, and the new program is asked who it is: two steps in the background, each said on the card when it begins.
    fn update_inside_open(&mut self, zip: PathBuf, cx: &mut Context<Self>) {
        let Some(install) = self.update.install.clone() else { return self.update_inside_open_mac(zip, cx) };
        // The version is the newest that the record names now: the file that is whole is the one of that version.
        let Some(version) = self.update.record.newer_than(&self.update.installed).map(str::to_string) else {
            self.update.inside = None;
            return;
        };
        self.update.inside = Some(Inside::new(&version, Phase::Open));
        let task = cx.spawn(async move |this, cx| {
            let (put, wanted) = (install.clone(), version.clone());
            let opened = cx.background_executor().spawn(async move { beside::put_beside(&put, &wanted, &zip) }).await;
            if let Err(words) = opened {
                let _ = this.update(cx, |this, cx| this.update_inside_failed(words, cx));
                return;
            }
            if this.update(cx, |this, cx| this.update_inside_step(Phase::Check, cx)).is_err() {
                return;
            }
            let checked = cx.background_executor().spawn(async move { beside::check(&install, &version, crate::wire::VERSION, says::ask) }).await;
            let _ = this.update(cx, |this, cx| match checked {
                Ok(checked) => this.update_inside_ready(&checked, cx),
                Err(words) => this.update_inside_failed(words, cx),
            });
        });
        self.update_inside_keep(task);
        cx.notify();
    }

    /// The task of the step that is under way is kept with the update, which lets go of it when it ends or the look is turned off.
    fn update_inside_keep(&mut self, task: Task<()>) {
        if let Some(inside) = self.update.inside.as_mut() {
            inside.task = Some(task);
        }
    }

    /// The update is at another step.
    fn update_inside_step(&mut self, phase: Phase, cx: &mut Context<Self>) {
        if let Some(inside) = self.update.inside.as_mut() {
            inside.phase = phase;
            cx.notify();
        }
    }

    /// The new build is there and has answered: the card comes with `Downloaded and checked` and its button, whether it was put away while the steps went or not.
    fn update_inside_ready(&mut self, checked: &Checked, cx: &mut Context<Self>) {
        if self.update.inside.as_ref().is_none_or(|inside| inside.version != checked.version) {
            return;
        }
        self.update_inside_step(Phase::Ready(checked.language), cx);
        self.update_inside_show();
        // Where the update goes by itself and the window cannot be seen, the new build is started now (`update_auto`).
        self.update_auto(cx);
        cx.notify();
    }

    /// The update stopped: the card says why, and its button is `Update` again.
    fn update_inside_failed(&mut self, words: String, cx: &mut Context<Self>) {
        let Some(inside) = self.update.inside.as_mut() else { return };
        inside.phase = Phase::Failed(words);
        // What `Install update when idle` waited for is over: a stop is the person's to press again.
        self.update.when_idle = None;
        self.update_inside_show();
        cx.notify();
    }

    /// `Restart to update` (and `Update and end the panes`, which is the same with `end_panes`): the build is made current in the background, and then, here, the new build is
    /// started and this window ends. Where the panes are to end they end first, so that the new build does not meet the old server; where they stay, the layout is saved first,
    /// so that the new window reads what this one leaves.
    pub(super) fn update_inside_leave(&mut self, end_panes: bool, cx: &mut Context<Self>) {
        let Some(install) = self.update.install.clone() else { return self.update_inside_leave_mac(end_panes, cx) };
        let Some(inside) = self.update.inside.as_mut().filter(|inside| matches!(inside.phase, Phase::Ready(_))) else { return };
        let version = inside.version.clone();
        inside.phase = Phase::Leaving;
        cx.notify();
        let task = cx.spawn(async move |this, cx| {
            let put = install.clone();
            let switched = cx.background_executor().spawn(async move { beside::switch(&put, &version) }).await;
            let _ = this.update(cx, |this, cx| match switched {
                Ok(applied) => {
                    log::info!("the update is current: builds removed {:?}, builds kept because they run {:?}", applied.removed, applied.kept_in_use);
                    this.update_inside_go(&install, end_panes, cx);
                }
                Err(words) => this.update_inside_failed(words, cx),
            });
        });
        self.update_inside_keep(task);
    }

    /// The build is current: the new one is started, and this window quits, as `Quit` does (the standalone server stays and holds the panes). A small program that is not there is
    /// found out before anything is ended.
    fn update_inside_go(&mut self, install: &crate::win_install::Install, end_panes: bool, cx: &mut Context<Self>) {
        if !install.stub().is_file() {
            self.update_inside_failed(tr_f!("{stub} is not beside the builds, so run the setup again", stub = crate::win_install::STUB), cx);
            return;
        }
        if end_panes {
            // The new build must not meet the old server: where that does not end, the update stops here and says so, and nothing is started.
            if let Err(words) = self.end_panes() {
                self.update_inside_failed(tr_f!("{words}, so the new build was not started", words = words), cx);
                return;
            }
        } else {
            self.save_now(cx);
        }
        // The new build asks the window that runs to come forward before it opens its own (Windows, b1929): this one, going, says no (`open_door::leaving`).
        crate::open_door::leaving(true);
        match beside::start(install) {
            Ok(()) => cx.emit(WorkspaceEvent::Quit),
            Err(words) => {
                crate::open_door::leaving(false);
                self.update_inside_failed(words, cx);
            }
        }
    }
}

/// What the update that goes by itself (`install_updates`, b3517) does next.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Auto {
    /// Nothing: a step is under way, the update stopped (a stop is the person's to press again), the new build speaks another language than the panes that run (the card asks first), the file is not
    /// whole yet, or a person can see the window.
    Wait,
    /// The file is whole and nothing was begun: it is opened beside the build that runs and the new program is asked who it is, as a press of `Update` does.
    Begin,
    /// The new build is there, speaks the language of the panes that run, and the window cannot be seen: it is made current and started and this window ends, as a press of `Restart to update` does.
    Leave,
}

/// What the update that goes by itself does next, from how far the update has got (`phase`: none while nothing was begun), whether the file of the newest version is whole, and whether the window can
/// be seen. Nothing here ends the panes: a build of another language is never taken without the person's press, and neither is an update that stopped.
pub(super) fn auto_step(phase: Option<&Phase>, whole: bool, in_sight: bool) -> Auto {
    match phase {
        None if whole => Auto::Begin,
        Some(Phase::Ready(Language::Same)) if !in_sight => Auto::Leave,
        _ => Auto::Wait,
    }
}

/// Whether the update that goes by itself may start the new build now. The switch for it (`install_updates`) lets it go where the window cannot be seen, and `Install update when idle` (`asked`, b3538)
/// where no agent of the window is at work (`working`), whether the window can be seen or not. Where neither was asked it never goes by itself.
pub(super) fn may_go(switch: bool, in_sight: bool, asked: bool, working: bool) -> bool {
    (switch && !in_sight) || (asked && !working)
}

/// How often the window looks again for the end of the work that `Install update when idle` waits for.
const IDLE_LOOK: Duration = Duration::from_secs(2);

impl Workspace {
    /// Looks at what the update that goes by itself should do now, and does it (`install_updates`, off unless the file says `true`, or `Install update when idle` was pressed and waits). It is called
    /// where something that it waits for may have come: a look that found a file already whole, a download that ended, the new build that answered, the window that went out of sight, the switch
    /// that was turned on and, for the wait of `Install update when idle`, every few seconds (`update_idle_watch`). It does nothing where neither is asked, the look is off, this is the window of
    /// another computer, or the window does not update from folders of its own (the notice has no row for the update from the window).
    pub(super) fn update_auto(&mut self, cx: &mut Context<Self>) {
        // Where the look is off, or this is the window of another computer, nothing is waited for, and what `Install update when idle` waited for is let go of.
        if !self.config.check_updates() || self.machine.is_some() {
            self.update.when_idle = None;
            return;
        }
        let asked = self.update.when_idle.is_some();
        if !self.config.install_updates && !asked {
            return;
        }
        let Some(row) = self.update_rows().iter().find(|row| row.action == Action::InWindow).cloned() else {
            self.update.when_idle = None;
            return;
        };
        let phase = self.update.inside_of(&row).map(|inside| inside.phase.clone());
        let whole = matches!(self.update.standing, Standing::Whole(_));
        // The step is told whether the window can be seen: where the person said to go when no agent is at work, it is taken to be out of sight at that moment.
        let go = may_go(self.config.install_updates, self.update.in_sight, asked, self.any_agent_working(cx));
        match auto_step(phase.as_ref(), whole, !go) {
            Auto::Wait => {}
            Auto::Begin => self.update_inside_begin(&row, cx),
            Auto::Leave => self.update_inside_leave(false, cx),
        }
        // What was asked is done once the new build is on its way, and a step that stopped is the person's to press again: nothing looks any more.
        if matches!(self.update.inside_of(&row).map(|inside| &inside.phase), Some(Phase::Leaving | Phase::Failed(_))) {
            self.update.when_idle = None;
        }
    }

    /// The key `Install update when idle` and the palette's line ask the same thing (`Command::InstallUpdateWhenIdle`).
    pub(super) fn on_install_update_when_idle(&mut self, _: &InstallUpdateWhenIdle, _: &mut Window, cx: &mut Context<Self>) {
        self.install_update_when_idle(cx);
    }

    /// Whether the palette offers `Install update when idle`: the window installs an update itself (`Action::InWindow`), has one that is not yet on its way and whose new build keeps the panes, and
    /// the wait was not begun already.
    pub(super) fn update_idle_offered(&self) -> bool {
        if self.update.when_idle.is_some() {
            return false;
        }
        self.update_rows().iter().find(|row| row.action == Action::InWindow).is_some_and(|row| {
            !matches!(self.update.inside_of(row).map(|inside| &inside.phase), Some(Phase::Ready(Language::Another { .. }) | Phase::Leaving))
        })
    }

    /// `Install update when idle` (b3538; Rex's `client.update.accept_when_idle`): the update that waits goes on by itself as soon as no agent of the window is at work, with the switch for the update
    /// that goes by itself off, and whether the window can be seen or not. What a press of `Update` does comes first (the file is asked for, the zip is opened beside the build that runs) because
    /// none of it ends a pane; the step that starts the new build waits for the end of the work, which the window looks for every few seconds. A line says what it will do, or why it will not.
    pub(super) fn install_update_when_idle(&mut self, cx: &mut Context<Self>) {
        let said = self.update_idle_begin(cx);
        cx.emit(WorkspaceEvent::Tell(said.to_string()));
    }

    fn update_idle_begin(&mut self, cx: &mut Context<Self>) -> &'static str {
        if !self.config.check_updates() {
            return tr!("Updates are off");
        }
        if self.machine.is_some() {
            return tr!("This window cannot install an update by itself");
        }
        let rows = self.update_rows();
        let Some(row) = rows.iter().find(|row| row.action == Action::InWindow).cloned() else {
            // Cursio's own row that opens a page instead is a build that cannot do it (a build that runs from no folder of the setup, or from no app that can be replaced); no row of it is no update.
            return if rows.iter().any(|row| row.action.agent().is_none()) {
                tr!("This build cannot install an update by itself")
            } else {
                tr!("No update of Cursio is waiting")
            };
        };
        match self.update.inside_of(&row).map(|inside| inside.phase.clone()) {
            // The panes would end, which is never done by itself: the card that asks comes back.
            Some(Phase::Ready(Language::Another { .. })) => {
                self.update_inside_show();
                cx.notify();
                return tr!("This update ends the panes, so the card asks first");
            }
            Some(Phase::Leaving) => return tr!("The new build is starting"),
            None | Some(Phase::Failed(_)) => self.update_inside_begin(&row, cx),
            Some(Phase::File | Phase::Open | Phase::Check | Phase::Ready(Language::Same)) => {}
        }
        self.update_idle_watch(cx);
        self.update_auto(cx);
        match self.update.inside_of(&row).map(|inside| inside.phase.clone()) {
            Some(Phase::Leaving) => tr!("No agent is at work, so the new build is starting"),
            Some(Phase::Failed(_)) => {
                self.update_inside_show();
                cx.notify();
                tr!("The update stopped; the card says why")
            }
            _ => tr!("The update installs once no agent is at work"),
        }
    }

    /// Looks again every few seconds for the end of the work that `Install update when idle` waits for. `update_auto` lets go of this task when there is nothing more to wait for.
    fn update_idle_watch(&mut self, cx: &mut Context<Self>) {
        self.update.when_idle = Some(cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(IDLE_LOOK).await;
                if this.update(cx, |this, cx| this.update_auto(cx)).is_err() {
                    break;
                }
            }
        }));
    }

    /// The window can be seen, or cannot (`update_sight`): what waited for it is looked at again.
    pub(super) fn update_auto_seen(&mut self, in_sight: bool, cx: &mut Context<Self>) {
        self.update.in_sight = in_sight;
        self.update_auto(cx);
    }

    /// Called with every frame: the first one makes the look at the window's visibility (hidden, minimized, behind every other window or on a sleeping display is not in sight), which tells the
    /// window whenever that changes; the update that goes by itself waits for it. Until the window has said that it cannot be seen it is taken to be seen.
    pub(super) fn update_sight(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.update.sight.is_some() {
            return;
        }
        self.update.in_sight = window.is_visible();
        let this = cx.entity().downgrade();
        self.update.sight = Some(window.observe_window_visibility(move |visibility, _, cx| {
            this.update(cx, |this, cx| this.update_auto_seen(visibility.is_visible(), cx)).ok();
        }));
    }
}
