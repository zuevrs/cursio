//! The update from the window, on Windows (build238, item 4) and on a Mac (`update_window/mac.rs`): a press of `Update` brings the new build in beside the one that runs, a press of `Restart to update` makes it current,
//! starts it and ends this window. Nothing restarts by itself unless `install_updates` is on, which it is unless the file says `false` (`Auto`, at the end of this file), and then only at a quiet moment
//! (`Busy`: no turn, no question, no command and no key or click of the person for a few minutes). The old build stays in its folder for a way back.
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
//! Where a program of the quick terminal would end with the restart (its shell is the app's own, where the panes stay in the session server), the card asks first and moves nothing: its line
//! (`HELD_WORDS`) takes the place of its sentence, the card stays at its button, and the press after the time to read it goes on (`leave_step`). The question comes before the new build is put in
//! place and its helper started, which a quit that is refused afterwards could not take back. The start that goes by itself waits for such a program, as it waits for a command of an agent (`Busy`).
//! Review comments that no prompt has taken are kept by the window alone: the start that goes by itself waits for them too (`Busy::unsent`), and a press on the button asks about them as a quit does.
//!
//! Only a window that runs from one of the folders of `win_install` (`Notice::install`) or from an app that can be replaced (`Notice::mac`, `mac_install`) has any of this; every other window keeps the button that
//! opens the page of the release. The steps that differ (the file is a zip opened into a folder, or a dmg opened and its app copied out; the pointer is written, or the app is exchanged; the small program of the
//! setup is started, or a helper opens the app once this window has ended) are in `win_install::beside` and `mac_install`; the card, the phases and the language of the panes are one.

mod drafts;
mod checkpoint;
mod storage;
#[cfg(all(test, feature = "offscreen"))]
mod drafts_tests;
#[cfg(all(test, feature = "offscreen"))]
mod wait_tests;
#[cfg(all(test, feature = "offscreen"))]
mod idle_card_tests;
#[cfg(all(test, feature = "offscreen"))]
mod replaced_tests;
#[cfg(all(test, feature = "offscreen"))]
mod comments_yes_tests;
mod impact;
#[cfg(test)]
mod impact_tests;
mod mac;
#[cfg(test)]
mod mac_tests;
#[cfg(test)]
mod leave_tests;
#[cfg(test)]
mod hold_tests;

use super::asleep_watch::{FromLog, from_log};
// How long after the card asked a press is taken for the answer: the time to read the line, which every question that the same press answers has (`confirm.rs`).
use super::confirm::READ_FOR;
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

use super::update_told::HELD_WORDS;

/// What the card adds of the release's signature once the new build is there, in so many words: nothing where this build asks for no signature (it has no key to check one with).
pub(super) fn trust_words(trust: Trust) -> Option<&'static str> {
    match trust {
        Trust::Signed => Some(tr!(SIGNED_WORDS)),
        Trust::Unsigned => Some(tr!(UNSIGNED_WORDS)),
        Trust::Unchecked => None,
    }
}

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
    /// `Retry`: the last try stopped, and the same press goes again.
    Retry,
    /// `Restart anyway`: the card asked about a program of the quick terminal that the restart ends, and the next press is the person's yes.
    Anyway,
}

impl Choice {
    /// The words on the second button of the card; none where there is no second button.
    pub(super) fn label(self) -> Option<&'static str> {
        match self {
            Choice::Update => Some(tr!("Update")),
            Choice::Restart => Some(tr!("Restart to update")),
            Choice::EndPanes => Some(tr!("Update and end the panes")),
            Choice::Nothing => None,
            Choice::Retry => Some(tr!("Retry")),
            Choice::Anyway => Some(tr!("Restart anyway")),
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
        None => Choice::Update,
        Some(Phase::Failed(_)) => Choice::Retry,
        Some(Phase::Ready(Language::Same)) => Choice::Restart,
        Some(Phase::Ready(Language::Another { .. })) => Choice::EndPanes,
        Some(Phase::File | Phase::Open | Phase::Check | Phase::Leaving) => Choice::Nothing,
    }
}

/// What the card says when the update stopped: why, and that its button is `Retry`, which is the way on (the page's button says the same word). A reason that already names its own step
/// (`so try again in a minute`, `so run the setup again`: found by those words in the language of the window, which the reason is in) is not told a second time.
pub(super) fn update_failed_words(why: &str) -> String {
    let why = why.trim().trim_end_matches('.');
    let said = tr_f!("The update stopped: {why}", why = why);
    if why.contains(tr!("try again")) || why.contains(tr!("run the setup")) {
        return format!("{said}.");
    }
    // A certificate that was not accepted is mended at the clock of this Mac, so that is the step: pressing `Retry` first would stop in the same place.
    let next = crate::update_check::now::clock_step(why).unwrap_or(tr!("Press Retry to try again"));
    format!("{}.", crate::io_words::with_next(&said, next))
}

impl Phase {
    /// The sentence of the card in this phase, in the person's words (Pane, Tab and Thread, not the words of the machinery).
    pub(super) fn sentence(&self) -> String {
        match self {
            Phase::File => tr!("Downloading").to_string(),
            Phase::Open => tr!("Opening the download").to_string(),
            Phase::Check => tr!("Checking the new build").to_string(),
            Phase::Ready(Language::Same) => tr!("Downloaded and checked. Your panes and agents keep running while the new build opens.").to_string(),
            Phase::Ready(Language::Another { .. }) => tr!("Downloaded and checked. Your panes cannot go on in this build, so the restart ends them.").to_string(),
            Phase::Leaving => tr!("Starting the new build").to_string(),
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
    /// The next look for a quiet moment, while the switch waits for one (`update_auto_look_again`): it ends with the update, which is let go of when it starts or stops.
    look: Option<Task<()>>,
    /// The stop was a failure of the way to the file that the page of the release is a way round (`Failure::by_hand_helps`): the card offers that page beside `Update`. It is read only while the update has stopped.
    by_hand: bool,
    /// When the card asked whether a program that the restart ends may end (`Leave::Ask`), on the window's clock (`widgets::clock_elapsed`): none while nothing asks. The press after `READ_FOR` answers it.
    pub(super) asked: Option<Duration>,
    /// What the restart ended, as the person was last shown it (`impact`): by the question that the card asked, or, for a restart that ends the panes, by the sentence of the card itself. A press goes on
    /// only while what would end now is all in it, and is asked again where it is not.
    pub(super) shown: Option<crate::restart_impact::Impact>,
    /// The words that only the windows hold, as they stood when the person had said yes to every question that the press asked about them (`drafts`): the last look before the app exits compares what
    /// stands then with them, draft by draft. None while no press has been answered.
    pub(super) confirmed: Option<crate::restart_drafts::Drafts>,
    /// The review comments that the person said yes to, and when the yes last stood, while the questions of the press went one after another (`restart_comments_answered`): it stands for the comments that stand as
    /// they were, for as long as a question does, so that the question about words that comes after it, and replaces it as the one that is open, does not bring it back. None while no yes was said.
    pub(super) comments_yes: Option<(crate::restart_drafts::Drafts, std::time::Instant)>,
    /// The quiet moment that `Update when idle` was waiting for when the start began by itself (`update_auto`): where the last look stops that start, the wait goes on for it (`update_asks_again`).
    /// None for a start that a press began, which a last look that stops it asks the person about again.
    waited: Option<Quiet>,
    /// The language of the new build, once it is there: where a restart that was stopped at its last look goes back to.
    readied: Option<Language>,
    verified_mac: Option<crate::mac_install::Verified>,
    verified_win: Option<crate::update_check::lineage::Origin>,
}

impl Inside {
    pub(super) fn new(version: &str, phase: Phase) -> Inside {
        Inside { version: version.to_string(), phase, task: None, look: None, by_hand: false, asked: None, shown: None, confirmed: None, comments_yes: None, waited: None, readied: None, verified_mac: None, verified_win: None }
    }

    /// Whether the card offers the page of the release as a second way: the update has stopped, and on a failure that a download by hand can help.
    pub(super) fn offers_by_hand(&self) -> bool {
        self.by_hand && matches!(self.phase, Phase::Failed(_))
    }
}

const RELEASE_CHANGED: &str = tr_const!("The available update changed. Check the version and try again.");

impl Notice {
    /// The update from the window that is about the version of this row: none for any other row, and none for another version.
    pub(super) fn inside_of(&self, row: &Newer) -> Option<&Inside> {
        self.inside.as_ref().filter(|inside| row.action == Action::InWindow && inside.version == row.newest)
    }

    /// Whether the version that waits is the one that a restart was begun into and whose build has not had a working window since (`update_tried`): the switch leaves it to a press.
    pub(super) fn tried_holds(&self) -> bool {
        self.record.newer_than(&self.installed).is_some_and(|newest| crate::update_tried::blocks(self.tried.as_deref(), newest))
    }

    /// The restart into `version` is about to begin: it is written down first, so that a build that does not come up is not started again by itself.
    pub(super) fn tried_mark(&mut self, version: &str) {
        crate::update_tried::mark(version);
        self.tried = crate::update_tried::read();
    }

    /// The restart did not begin after all.
    pub(super) fn tried_clear(&mut self, version: &str) {
        crate::update_tried::cancel(version);
        self.tried = crate::update_tried::read();
    }
}

impl Workspace {
    /// What the card offers for this row: none where the row is not the update from the window.
    pub(super) fn update_choice(&self, row: &Newer) -> Option<Choice> {
        (row.action == Action::InWindow).then(|| {
            let inside = self.update.inside_of(row);
            match choice(inside.map(|inside| &inside.phase)) {
                // The card has asked about a program that the restart ends: the same press is the person's yes now, and says so.
                Choice::Restart if inside.is_some_and(|inside| inside.asked.is_some()) => Choice::Anyway,
                other => other,
            }
        })
    }

    /// What the card says first for the update from the window: where it goes, the step it is at (`Updating Cursio to 0.1.0-alpha.3`, and the line under it says which), and once the new build is there that
    /// it is ready. Where nothing was begun, or the update stopped, the version is still out and the card says so, as it does for every other row. It said `is out` at every step.
    pub(super) fn update_card_headline(&self, card: &[Newer]) -> String {
        if let [one] = card
            && let Some(inside) = self.update.inside_of(one)
        {
            match inside.phase {
                Phase::File | Phase::Open | Phase::Check | Phase::Leaving => return tr_f!("Updating {name} to {version}", name = one.name, version = one.newest),
                Phase::Ready(_) => return tr_f!("{name} {version} is ready", name = one.name, version = one.newest),
                Phase::Failed(_) => {}
            }
        }
        super::update_notice::headline(card)
    }

    /// What the card says under its first line for the update from the window, once it was begun: where it stands, and where it is ready, what the launcher is. None while it
    /// was not (the card says what the button does, as it does for every row).
    pub(super) fn update_inside_detail(&self, row: &Newer) -> Option<String> {
        let inside = self.update.inside_of(row)?;
        Some(match inside.phase {
            // The one line that says why the restart waits takes the place of the sentence of the step.
            Phase::Ready(_) if inside.asked.is_some() => impact::held_words(inside.shown.as_ref()),
            Phase::Ready(language) => {
                // A restart that ends the panes says what it ends in the sentence that says that it does.
                let step = match (language, inside.shown.as_ref().and_then(crate::restart_impact::Impact::words)) {
                    (Language::Another { .. }, Some(ends)) => format!("{} {ends}", inside.phase.sentence()),
                    _ => inside.phase.sentence(),
                };
                match trust_words(self.update.download_trust(&inside.version)) {
                    Some(more) => format!("{step} {more}"),
                    None => step,
                }
            }
            _ => inside.phase.sentence(),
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
            Some(Phase::Ready(Language::Same)) => {
                // A press is the person's own word: no wait is carried on behind it, and a last look that stops it asks them again.
                if let Some(inside) = self.update.inside.as_mut() {
                    inside.waited = None;
                }
                self.update_inside_leave(false, cx);
            }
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
        if self.update_is_leaving() {
            return;
        }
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
        let wanted = self.update.record.newer_than(&self.update.installed);
        if self.update.inside.as_ref().map(|inside| inside.version.as_str()) != wanted {
            return self.update_inside_failed(tr!(RELEASE_CHANGED).to_string(), cx);
        }
        let standing = self.update.standing.clone();
        if let (Standing::Whole(_), Some(words)) = (&standing, unlooked) {
            return self.update_inside_failed(words.to_string(), cx);
        }
        match standing {
            Standing::Whole(zip) => self.update_inside_open(zip, cx),
            Standing::Failed(words) => {
                self.update_inside_failed(crate::update_check::download::stopped_shown(&words), cx);
                self.update_inside_by_hand(crate::update_check::download::words_by_hand_helps(&words));
            }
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
            let checked = cx.background_executor().spawn(async move { beside::check_restart(&install, &version, crate::wire::VERSION, says::ask) }).await;
            let _ = this.update(cx, |this, cx| match checked {
                Ok((checked, origin)) => {
                    let Some(inside) = this.update.inside.as_mut().filter(|inside| inside.version == checked.version) else { return };
                    inside.verified_win = Some(origin);
                    this.update_inside_ready(&checked, cx);
                }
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
            if let Phase::Ready(language) = &phase {
                inside.readied = Some(*language);
            }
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
        // A restart that ends the panes says what it ends in the sentence of the card, so what the person is shown is what a press is judged against (`update_question_refresh`).
        if matches!(checked.language, Language::Another { .. }) {
            let impact = self.restart_impact(true, cx);
            if let Some(inside) = self.update.inside.as_mut() {
                inside.shown = Some(impact);
            }
        }
        self.update_inside_show();
        // Where the update goes by itself and the window cannot be seen, the new build is started now (`update_auto`).
        self.update_auto(cx);
        cx.notify();
    }

    /// The stop that was just told is one that the page of the release is a way round (or is not): the card offers it (or does not) beside `Update`.
    fn update_inside_by_hand(&mut self, helps: bool) {
        if let Some(inside) = self.update.inside.as_mut() {
            inside.by_hand = helps;
        }
    }

    /// `Open download page` on the card of an update that stopped: the page of the release opens in the browser, where the file is taken by hand. Nothing opens for an update that did not stop on such a
    /// failure, or for a version that no tag can be made of.
    pub(super) fn update_by_hand(&mut self, cx: &mut Context<Self>) {
        let Some(inside) = self.update.inside.as_ref().filter(|inside| inside.offers_by_hand()) else { return };
        let Some(page) = self.update.repo.as_deref().and_then(|repo| crate::update_check::download::by_hand_page(repo, &inside.version)) else { return };
        crate::links::open(&page, cx);
    }

    /// The update stopped: the card says why, and its button is `Update` again.
    fn update_inside_failed(&mut self, words: String, cx: &mut Context<Self>) {
        let Some(inside) = self.update.inside.as_mut() else { return };
        inside.phase = Phase::Failed(words);
        inside.by_hand = false;
        // What `Update when idle` waited for is over: a stop is the person's to press again.
        self.update.when_idle = None;
        self.update_inside_show();
        cx.notify();
    }

    /// The shell of the quick terminal's panel, as the shell tells it when it makes one: what the restart asks about before it moves anything (`update_ends_a_program`).
    pub fn set_panel_shell(&mut self, panel: gpui_kit::WeakEntity<Terminal>) {
        self.update.panel = Some(panel);
    }

    /// Whether the restart is on its way: the new build is being put in place and this window quits to let it start. The card put the question about a program of the quick terminal before that
    /// (`update_inside_may_leave`), so the shell does not put it a second time with the quit that comes of this.
    pub fn update_is_leaving(&self) -> bool {
        self.update.inside.as_ref().is_some_and(|inside| inside.phase == Phase::Leaving)
    }

    /// Whether a program still runs where the restart ends it. The shell of the quick terminal is the app's own and hangs up with it, where the panes of the window stay in the session server and go on
    /// (`Shell::quick_terminal_runs_a_program` asks the same of a quit that a person made).
    pub(super) fn update_ends_a_program(&self, cx: &gpui_kit::App) -> bool {
        self.panel_with_program(cx).is_some()
    }

    fn panel_with_program<'a>(&self, cx: &'a gpui_kit::App) -> Option<&'a Terminal> {
        let terminal = self.update.panel.as_ref()?.upgrade()?.read(cx);
        (terminal.exited.is_none() && !terminal.lost && terminal.running_for().is_some()).then_some(terminal)
    }

    /// Whether the restart may begin now (`leave_step`, and `impact::press_step` for what the person was shown). Where something would end with it that the person was not shown (a program of the quick terminal; with
    /// the panes ended, or held by this window alone, the Threads and programs that run in them) the card asks (what ends is its line, `impact::held_words`, in place of its sentence) and the update waits for
    /// the next press, which answers it; a restart that ends the panes shows what it ends in the card's own sentence, so its press is the answer. What ends is read again at each press and compared item by item
    /// with what was shown, so a Thread that began since, or a program that took the place of another in its pane, asks again whatever the count. This comes before anything is moved: the new app is put in place of this one and the helper that opens it is started in
    /// ways that a quit that is refused afterwards cannot take back. Review comments that no prompt has taken are asked about after that, in the window's own words for them
    /// (`ask_before_dropping_comments`), as a quit asks, and the yes stands for those comments while the questions after it are asked (`restart_comments_answered`); the words of a spoken call that were not
    /// sent come after them (`restart_waits_for_call`), and the words that a dictation kept for the person to put in come last (`restart_waits_for_kept`). Once all of them are answered, the words that stand are
    /// written down as what the person confirmed (`Inside::confirmed`).
    fn update_inside_may_leave(&mut self, end_panes: bool, cx: &mut Context<Self>) -> bool {
        let impact = self.restart_impact(end_panes, cx);
        let now = crate::widgets::clock_elapsed();
        let Some(inside) = self.update.inside.as_mut() else { return false };
        let step = impact::press_step(Some(&inside.phase), end_panes, inside.shown.as_ref(), inside.asked, now, impact);
        // What the question held before the press: it stands while the comments are asked about, unless what would end is new (`press_step` asks anew then).
        let yes_to_the_program = if step.leave == Leave::Go { step.kept } else { None };
        inside.asked = step.asked;
        inside.shown = step.shown;
        // What an earlier press confirmed was for that press: a press that is not answered yet confirms nothing.
        inside.confirmed = None;
        match step.leave {
            Leave::Go => {
                // The comments are kept by this window alone, and the quit that comes of this restart is told nothing (`update_is_leaving`), so the press that begins it is where they are asked about. The yes
                // to a program stands while they are, so that the card does not put its own question a second time.
                // Text that was changed in a file and not saved is kept by this window alone too, and goes with the quit: it is asked about before the comments. The words that a spoken conversation has not
                // sent come after them (`restart_waits_for_call`): the yes to the text lets it go, and the yes to the comments is remembered for the comments that stand as they were (`restart_comments_answered`),
                // so neither comes back, and a press that leaves this one unanswered drops nothing of the call.
                // The words that a dictation kept for the person to put in come last (`restart_waits_for_kept`): they are held by the panes alone, and a press that leaves their question unanswered lets none go.
                // Both are counted in every window that the quit ends (the windows of the agents that were taken out of this one too), as a quit that a person made counts them.
                let (texts, waiting) = (self.unsaved_texts_everywhere(cx), self.comments_waiting_everywhere(cx));
                if (texts == 0 || self.ask_before_dropping_texts(texts, None, cx))
                    && (waiting == 0 || self.restart_comments_answered(waiting, cx))
                    && !self.restart_waits_for_call(cx)
                    && !self.restart_waits_for_kept(cx)
                {
                    // Every question is answered: the words that stand now are what the person said yes to, and the last look before the app exits compares what stands then with them (`update_boundary_holds`).
                    self.update_drafts_confirmed(cx);
                    return true;
                }
                if let Some(inside) = self.update.inside.as_mut() {
                    inside.asked = yes_to_the_program;
                }
                false
            }
            Leave::Ask => {
                // What `Update when idle` waited for is over: the person's own press is what goes on from here.
                self.update.when_idle = None;
                self.update_inside_show();
                cx.notify();
                false
            }
            Leave::Keep | Leave::Nothing => false,
        }
    }

    /// The question of the card goes when what it was about has ended: the card says its sentence of the step again, and the next press goes on. A restart that ends the panes shows what it ends, so what
    /// it shows is read again as the card is drawn. Called as the card is drawn, which is where the person sees it.
    pub(super) fn update_question_refresh(&mut self, cx: &gpui_kit::App) {
        let Some(inside) = self.update.inside.as_ref() else { return };
        let ends_panes = matches!(inside.phase, Phase::Ready(Language::Another { .. }));
        if inside.asked.is_some() && self.restart_impact(false, cx).is_nothing() {
            if let Some(inside) = self.update.inside.as_mut() {
                inside.asked = None;
                inside.shown = None;
            }
        } else if ends_panes {
            let impact = self.restart_impact(true, cx);
            if let Some(inside) = self.update.inside.as_mut() {
                impact::refresh_shown(&mut inside.shown, impact);
            }
        }
    }

    /// `Restart to update` (and `Update and end the panes`, which is the same with `end_panes`): the build is made current in the background, and then, here, the new build is
    /// started and this window ends. Where the panes are to end they end first, so that the new build does not meet the old server; where they stay, the layout is saved first,
    /// so that the new window reads what this one leaves.
    pub(super) fn update_inside_leave(&mut self, end_panes: bool, cx: &mut Context<Self>) {
        let wanted = self.update.record.newer_than(&self.update.installed);
        if self.update.inside.as_ref().is_none_or(|inside| Some(inside.version.as_str()) != wanted) {
            return;
        }
        if !self.update_inside_may_leave(end_panes, cx) {
            return;
        }
        let Some(install) = self.update.install.clone() else { return self.update_inside_leave_mac(end_panes, cx) };
        let Some(inside) = self.update.inside.as_mut().filter(|inside| matches!(inside.phase, Phase::Ready(_))) else { return };
        let version = inside.version.clone();
        let origin = inside.verified_win.clone();
        inside.phase = Phase::Leaving;
        cx.notify();
        let task = cx.spawn(async move |this, cx| {
            let (put, wanted) = (install.clone(), version.clone());
            // The pointers are read before they are moved: where the last look before the restart refuses it, they are given back as they were (`update_inside_go`).
            let switched = cx.background_executor().spawn(async move { beside::begin_checked(&put, &wanted, origin.as_ref()) }).await;
            let (restart, applied) = match switched {
                Ok(pair) => pair,
                Err(words) => {
                    let _ = this.update(cx, |this, cx| this.update_inside_failed(words, cx));
                    return;
                }
            };
            log::info!("the update is current: builds removed {:?}, builds kept because they run {:?}", applied.removed, applied.kept_in_use);
            let ready = this.update(cx, |this, cx| this.update_inside_go(&install, &restart, end_panes, cx));
            let Ok(ready) = ready else {
                let _ = restart.give_back();
                return;
            };
            if !ready {
                return;
            }
            // The launcher may display a Windows error before it exits. Keep the window responsive.
            let started = cx.background_executor().spawn(async move { restart.launch() }).await;
            let _ = this.update(cx, |this, cx| match started {
                Ok(()) => cx.emit(WorkspaceEvent::Quit),
                Err(words) => {
                    this.update.tried_clear(&version);
                    crate::open_door::leaving(false);
                    this.update_inside_failed(words, cx);
                }
            });
        });
        self.update_inside_keep(task);
    }

    /// The build is current: the new one is started, and this window quits, as `Quit` does (the standalone server stays and holds the panes). A small program that is not there is
    /// found out before anything is ended.
    fn update_inside_go(&mut self, install: &crate::win_install::Install, restart: &beside::Restart, end_panes: bool, cx: &mut Context<Self>) -> bool {
        let failed = |words| restart.failed_restart(words);
        let offered = self.update.record.newer_than(&self.update.installed);
        if self.update.inside.as_ref().is_none_or(|inside| Some(inside.version.as_str()) != offered) {
            self.update_inside_failed(failed(tr!(RELEASE_CHANGED).to_string()), cx);
            return false;
        }
        if !install.stub().symlink_metadata().is_ok_and(|meta| meta.is_file()) {
            let words = tr_f!("{stub} is not beside the builds, so run the setup again", stub = crate::win_install::STUB);
            self.update_inside_failed(failed(words), cx);
            return false;
        }
        // The last look before anything is ended or started: what the restart would end now is all that the person was shown, or the pointers are given back as they were
        // (the next start is the build that ran, with the way back that it had: `Restart::give_back`) and the card asks again.
        if !self.update_boundary_holds(end_panes, cx) {
            match restart.give_back() {
                Ok(()) => self.update_asks_again(end_panes, cx),
                Err(stuck) => self.update_inside_failed(stuck, cx),
            }
            return false;
        }
        if let Err(words) = self.save_for_update(end_panes, cx) {
            self.update_inside_failed(failed(words), cx);
            return false;
        }
        if end_panes {
            // The new build must not meet the old server: where that does not end, the update stops here and says so, and nothing is started.
            if let Err(words) = self.end_panes() {
                self.update_inside_failed(failed(tr_f!("{words}, so the new build was not started", words = words)), cx);
                return false;
            }
        }
        // The new build asks the window that runs to come forward before it opens its own (Windows, b1929): this one, going, says no (`open_door::leaving`).
        crate::open_door::leaving(true);
        // The version is written down before the new build is started, and taken out again where it does not start (`update_tried`).
        if let Some(version) = self.update.inside.as_ref().map(|inside| inside.version.clone()) {
            self.update.tried_mark(&version);
        }
        true
    }
}

/// What a press that begins the restart does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Leave {
    /// The restart begins.
    Go,
    /// A program runs where the restart ends it and the person was not asked: the card says so, stays at its button, and the update waits for the next press.
    Ask,
    /// The card asked a moment ago and the line has not had the time to be read: a double press answers nothing.
    Keep,
    /// The update is not at the step that restarts (one is under way, it stopped, or it is leaving already): the press does nothing here.
    Nothing,
}

/// What a press that begins the restart does, and what the card holds of the question after it. It comes from how far the update has got (`phase`), when the card asked about a program that the restart
/// ends (`asked`: none while it has not), the window's clock now, and whether one runs now (`runs`). A program that ended since the card asked is no question: the press goes on. The quit that comes of
/// `Go` is not asked about a second time (`Workspace::update_is_leaving`), and nothing here changes the phase: a restart that is on its way stays as the card says it.
pub(super) fn leave_step(phase: Option<&Phase>, asked: Option<Duration>, now: Duration, runs: bool) -> (Leave, Option<Duration>) {
    if !matches!(phase, Some(Phase::Ready(_))) {
        return (Leave::Nothing, asked);
    }
    match (runs, asked) {
        (false, _) => (Leave::Go, None),
        (true, None) => (Leave::Ask, Some(now)),
        (true, Some(at)) if now.saturating_sub(at) < READ_FOR => (Leave::Keep, asked),
        (true, Some(_)) => (Leave::Go, None),
    }
}

/// What the update that goes by itself (`install_updates`, b3517) does next.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Auto {
    /// Nothing: a step is under way, the update stopped (a stop is the person's to press again), the new build speaks another language than the panes that run (the card asks first), the file is not
    /// whole yet, or a person can see the window or something holds the start back (`Busy`).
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

/// Whether the update that goes by itself may start the new build now. The switch for it (`install_updates`) lets it go where the window cannot be seen, and `Update when idle` (`asked`, b3538)
/// whether the window can be seen or not; either only while nothing holds it back (`busy`: a turn, a question, a command, a key or a click, see `Busy`), so that a start never cuts something in half.
/// Where neither was asked it never goes by itself.
pub(super) fn may_go(switch: bool, in_sight: bool, asked: bool, busy: bool) -> bool {
    !busy && ((switch && !in_sight) || asked)
}

/// How often the window looks again for a quiet moment, where something waits for one: the work that `Update when idle` waits for, and the work of a window that the switch let go of.
const IDLE_LOOK: Duration = Duration::from_secs(2);

/// How much longer than `IDLE_LOOK` the wall clock must say a wait took for the computer to have been away meanwhile (asleep, or the window frozen): a look is two seconds, so twenty is a sleep.
const WAKE_GAP: Duration = Duration::from_secs(20);

/// Whether the computer was away between `began` and `now`, by the wall clock, which goes on while it sleeps where the clock that the wait is made on does not. A clock put back says no.
pub(super) fn woke_between(began: std::time::SystemTime, now: std::time::SystemTime) -> bool {
    now.duration_since(began).is_ok_and(|gap| gap >= WAKE_GAP)
}

/// A look's wait that began at `began` has ended: where the computer was away meanwhile, the person is just back at it, which counts as a key pressed (`touch`), so that the new build waits out
/// `AWAY_AFTER` again before it is started, and what holds it back is looked at anew by the look that follows.
fn note_wake(began: std::time::SystemTime) {
    if woke_between(began, std::time::SystemTime::now()) {
        touch();
    }
}

/// How long the person must have left the keys and the mouse alone before the new build is started: a person who pressed a key or clicked in the last minutes is at work in Cursio, even where this
/// window cannot be seen (another window of Cursio, or a quick terminal over it). `Config::install_updates` and the template say it in words, and `update_busy_tests` holds the two together.
pub(super) const AWAY_AFTER: Duration = Duration::from_secs(3 * 60);

thread_local! {
    /// When the person last pressed a key or a button of the mouse in a window of Cursio, on the window's own clock (`widgets::clock_elapsed`): none until the first. The windows of Cursio are drawn from
    /// one thread, so what one of them hears all of them know.
    static LAST_TOUCH: std::cell::Cell<Option<Duration>> = const { std::cell::Cell::new(None) };
}

/// The person pressed a key or a button of the mouse in a window of Cursio (a key is heard by `hear_the_keys`, a click by `hear_the_clicks`, before anything in the window hears either).
pub(super) fn touch() {
    LAST_TOUCH.with(|last| last.set(Some(crate::widgets::clock_elapsed())));
}

/// An element that draws nothing, takes no room and has no box of its own for the mouse, put in the root of a window: it hears every press of a mouse button in that window, wherever the pointer is. A
/// listener on the window itself is used and not one on the root's own box, because that one hears nothing where a control above it blocks the mouse (a menu, a card, a button that takes the press).
/// It only notes the time and never stops a press.
pub(super) fn hear_the_clicks() -> impl IntoElement {
    gpui_kit::canvas(
        |_, _, _| {},
        |_, (), window, _| {
            window.on_mouse_event(|_: &gpui_kit::MouseDownEvent, phase, _, _| {
                if phase.capture() {
                    touch();
                }
            });
        },
    )
    .absolute()
    .size_full()
}

/// The subscription that hears the keys; kept for as long as the app runs.
struct Hearing {
    _keys: gpui_kit::Subscription,
}

impl gpui_kit::Global for Hearing {}

/// Starts hearing the keys of every window of the app, once. GPUI tells an interceptor of each key before the window acts on it, in whichever window it is typed, whatever has the keyboard and even
/// where a shortcut takes the key, so a person who only moves between tabs by the keyboard is at the keys too. This one only notes the time and never stops a key.
fn hear_the_keys(cx: &mut gpui_kit::App) {
    if cx.has_global::<Hearing>() {
        return;
    }
    let keys = cx.intercept_keystrokes(|_, _, _| touch());
    cx.set_global(Hearing { _keys: keys });
}

/// How long ago the person last pressed a key or clicked in a window of Cursio: none where they have not since it began.
pub(super) fn since_touch() -> Option<Duration> {
    LAST_TOUCH.with(std::cell::Cell::get).map(|at| crate::widgets::clock_elapsed().saturating_sub(at))
}

/// Whether a key or a click of `ago` is recent enough to count as the person being at work (`AWAY_AFTER`): none counts for nothing.
pub(super) fn touched_lately(ago: Option<Duration>) -> bool {
    ago.is_some_and(|ago| ago < AWAY_AFTER)
}

/// What holds the update that goes by itself back at one moment. Each is a reason that starting the new build now could cut something in half; `idle` is the moment when none is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Busy {
    /// An agent's turn runs (a Thread with a turn, or a goal that goes on, or a terminal whose agent says it works), or a message waits in the queue of a Thread for the turn to end.
    pub(super) working: bool,
    /// An agent waits for the person's answer: a permission, a question or a plan to accept in a Thread, or a terminal whose agent says it waits.
    pub(super) asking: bool,
    /// A command of an agent runs: a tool call of a Thread that has not ended, a helper at work, or a program that the agent started in its pane (a server, a build).
    pub(super) running: bool,
    /// The person pressed a key or clicked in the last minutes (`AWAY_AFTER`).
    pub(super) touched: bool,
    /// Review comments wait that no prompt has taken: the window holds them and nothing else does, so the restart would put them away with nobody there to be asked (`Workspace::comments_waiting`).
    /// It is the window's own, not a pane's, so it is set once for the window and never by `pane_busy`.
    pub(super) unsent: bool,
    /// A spoken conversation holds words that it has not sent: the window holds them and nothing else does, so the restart would drop them with nobody there to be asked (`Workspace::call_unsent`). Set once
    /// for the window and never by `pane_busy`, as `unsent` is.
    pub(super) call: bool,
}

impl Busy {
    /// Nothing holds the update back.
    pub(super) fn idle(self) -> bool {
        self == Busy::default()
    }

    /// What this and `other` hold back together.
    fn with(self, other: Busy) -> Busy {
        Busy {
            working: self.working || other.working,
            asking: self.asking || other.asking,
            running: self.running || other.running,
            touched: self.touched || other.touched,
            unsent: self.unsent || other.unsent,
            call: self.call || other.call,
        }
    }

    /// What the agents hold back and nothing else: a turn, and a question that waits for the person.
    pub(super) fn agents_only(self) -> Busy {
        Busy { working: self.working, asking: self.asking, ..Busy::default() }
    }
}

/// What a wait for a quiet moment waits for (`Notice::idle_for`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Quiet {
    /// Everything that could cut something in half (`Busy`), the person's own keys and clicks too: what `Update when idle` of the palette waits for.
    #[default]
    Everything,
    /// The agents alone: no turn at work and no question that waits for the person, in any pane. `Update when idle` of the card waits for this: the person pressed it at the window, so their own keys
    /// and clicks and a server that an agent left running do not hold the start back, as they do not cut a turn in half (the agents and the panes stay where they are: `Language::Same`).
    Agents,
}

/// What the card says while `Update when idle` waits and a question of an agent is what holds it.
pub(super) const WAIT_ASKED: &str = tr_const!("Cursio restarts when you have answered your agents\u{2019} questions.");
/// The same while a turn is what holds it.
pub(super) const WAIT_WORKS: &str = tr_const!("Cursio restarts when the agents at work have stopped.");
/// The same while review comments that no prompt has taken are what holds it: they are kept by the window alone, and the person is the one who adds them to a prompt or puts them away.
pub(super) const WAIT_COMMENTS: &str = tr_const!("Cursio restarts when your review comments are added to a prompt or put away.");
/// The same while the words of a spoken conversation that it has not sent are what holds it: the window holds them alone, and the person is the one who sends them or puts them away.
pub(super) const WAIT_CALL: &str = tr_const!("Cursio restarts when the message of your voice call is sent or put away.");
/// The same while text that was changed in a file and not saved is what holds it: only the windows hold it, and the person is the one who saves it or lets it go.
pub(super) const WAIT_TEXTS: &str = tr_const!("Cursio restarts when your changed files are saved or discarded.");
/// The same while the words that a dictation kept are what holds it: the person is the one who puts them in or puts them away.
pub(super) const WAIT_KEPT: &str = tr_const!("Cursio restarts when the words you dictated are put in or put away.");
/// The same while a program that runs in a Terminal is what holds it: the window holds its panes itself, so the restart would end the program, and the person is the one who lets it finish.
pub(super) const WAIT_PROGRAMS: &str = tr_const!("Cursio restarts when the programs in your Terminals have finished.");
/// The same where no agent holds it but something else of the window does (the palette's wait, which also waits for the person to be away).
pub(super) const WAIT_QUIET: &str = tr_const!("Cursio restarts when nothing is running and you have been away for a few minutes.");
/// The same for the instant between the last agent stopping and the next look.
pub(super) const WAIT_NEXT: &str = tr_const!("Cursio restarts in a moment.");

/// What the card says it waits for, from what the agents hold back now. A question comes before a turn: it is the one wait that only the person can end. Review comments come after the agents, and the
/// words of a call that were not sent after them.
pub(super) fn wait_words(agents: Busy, quiet: Quiet) -> &'static str {
    if agents.asking {
        tr!(WAIT_ASKED)
    } else if agents.working {
        tr!(WAIT_WORKS)
    } else if agents.unsent {
        tr!(WAIT_COMMENTS)
    } else if agents.call {
        tr!(WAIT_CALL)
    } else if quiet == Quiet::Everything {
        tr!(WAIT_QUIET)
    } else {
        tr!(WAIT_NEXT)
    }
}

/// What the windows hold, besides what `Busy` counts, that a start nobody pressed for waits for (`update_auto`): text that was changed in a file and not saved, the words that a dictation kept, and, in a
/// window that holds its panes itself, a program that runs in a Terminal. None is any agent's, so they are looked at apart from `Busy`: they say what the card waits for, and where no agent holds the
/// start they are what makes the card offer `Update when idle` (`update_notice.rs`), so that the person who is asked about them may wait for them instead.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Held {
    pub(super) texts: bool,
    pub(super) kept: bool,
    pub(super) programs: bool,
}

impl Held {
    /// Whether anything of the windows holds the start.
    pub(super) fn any(self) -> bool {
        self.texts || self.kept || self.programs
    }
}

/// What the card says it waits for where the windows hold something too (`Held`): what the agents, the review comments and a call hold is said as `wait_words` says it; where none of that holds, text that
/// is not saved, then words that a dictation kept, then a program of a Terminal, and then the quiet.
pub(super) fn wait_words_held(agents: Busy, held: Held, quiet: Quiet) -> &'static str {
    if agents.asking || agents.working || agents.unsent || agents.call {
        wait_words(agents, quiet)
    } else if held.texts {
        tr!(WAIT_TEXTS)
    } else if held.kept {
        tr!(WAIT_KEPT)
    } else if held.programs {
        tr!(WAIT_PROGRAMS)
    } else {
        wait_words(agents, quiet)
    }
}

/// What one pane that is not over holds back, from what the pane says of itself without a look at its processes: the facts of a Thread's log (`asleep_watch::from_log`: the turn, the question, the
/// queue, a tool or a helper that runs) and the word that a terminal's agent said (`AgentState`: working is a turn, waiting is a question). The same words that let a Thread sleep are the ones that
/// hold an update back, so the two never disagree about what is at work.
pub(super) fn pane_busy(thread: Option<&FromLog>, said: Option<AgentState>) -> Busy {
    let mut busy = Busy::default();
    if let Some(thread) = thread {
        busy.working = thread.working || thread.queued > 0;
        busy.asking = thread.asking;
        busy.running = thread.runs_something;
    }
    match said {
        Some(AgentState::Working) => busy.working = true,
        Some(AgentState::Waiting) => busy.asking = true,
        _ => {}
    }
    busy
}

impl Workspace {
    /// Looks at what the update that goes by itself should do now, and does it (`install_updates`, on unless the file says `false`, or `Update when idle` was pressed and waits). It is called
    /// where something that it waits for may have come: a look that found a file already whole, a download that ended, the new build that answered, the window that went out of sight, the switch
    /// that was turned on and, for a wait for a quiet moment, every few seconds (`update_idle_watch`, `update_auto_look_again`). It does nothing where neither is asked, the look is off, this is the
    /// window of another computer, or the window does not update from folders of its own (the notice has no row for the update from the window).
    pub(super) fn update_auto(&mut self, cx: &mut Context<Self>) {
        // Where the look is off, or this is the window of another computer, nothing is waited for, and what `Update when idle` waited for is let go of.
        if !self.config.check_updates() || self.machine.is_some() {
            self.update.when_idle = None;
            return;
        }
        let asked = self.update.when_idle.is_some();
        // The switch, unless `Later` held the start back for this launch (`update_goes_by_itself`): what `Update when idle` asked is the person's own word and is not held.
        let switch = self.update_goes_by_itself();
        if !switch && !asked {
            return;
        }
        let Some(row) = self.update_rows().iter().find(|row| row.action == Action::InWindow).cloned() else {
            self.update.when_idle = None;
            return;
        };
        let phase = self.update.inside_of(&row).map(|inside| inside.phase.clone());
        let whole = matches!(self.update.standing, Standing::Whole(_));
        // Only the start of the new build is held back (`Busy`): opening the file beside the build that runs ends no turn and no pane, so it is looked at only where the start is the next step.
        let ready = matches!(phase, Some(Phase::Ready(Language::Same)));
        let busy = if ready { self.update_busy(cx) } else { Busy::default() };
        // The step is told whether the window can be seen: where the person said to go at a quiet moment, it is taken to be out of sight at that moment. What the card's `Update when idle` asked
        // waits for the agents alone (`Quiet::Agents`); what the switch asks is held back by everything, as it was.
        let go = if asked && self.update.idle_for == Quiet::Agents {
            let agents = if ready { self.update_agents_busy(cx) } else { Busy::default() };
            may_go(switch, self.update.in_sight, false, !busy.idle()) || may_go(false, self.update.in_sight, true, !agents.idle())
        } else {
            may_go(switch, self.update.in_sight, asked, !busy.idle())
        };
        // Words that a dictation kept for the person to put in are held by their pane alone, and the quit that this start ends in asks nothing (`update_is_leaving`): a start that nobody pressed for
        // waits for them, as it waits for review comments, and does not go on a look that comes while their question stands (`kept_words_hold_the_start`). Text that was changed in a file and not
        // saved is held by the windows alone as well, and its question ("do it again to confirm") takes the next look at the same moment for the person's second press: the start waits for it to be saved
        // or let go, and never asks. A program that runs in a Terminal of a window that holds its panes itself ends with the restart and no agent says so (`Busy` never counts it): it is waited for in
        // the same way, so that the restart does not ask a question that nobody is there to answer.
        let held = ready && self.update_held(cx).any();
        let go = go && !held;
        let step = auto_step(phase.as_ref(), whole, !go);
        match step {
            Auto::Wait => {}
            Auto::Begin => self.update_inside_begin(&row, cx),
            Auto::Leave => {
                // The yes of a question that the card asked is the person's press and nobody else's (`update_start_unasked`).
                self.update_start_unasked();
                self.update_inside_leave(false, cx);
                // The wait that the person asked for (`Update when idle`) goes on where the last look stops this start (`update_asks_again`); a start that the switch began asks for no wait.
                let waited = asked.then_some(self.update.idle_for);
                if let Some(inside) = self.update.inside.as_mut() {
                    inside.waited = waited;
                }
            }
        }
        // The switch alone, with the window out of sight, waits for work to end that nothing tells it of: it looks again soon. What `Update when idle` waits for has its own watch.
        if step == Auto::Wait && ready && !asked && !self.update.in_sight && (!busy.idle() || held) {
            self.update_auto_look_again(cx);
        }
        // What was asked is done once the new build is on its way, and a step that stopped is the person's to press again: nothing looks any more.
        if matches!(self.update.inside_of(&row).map(|inside| &inside.phase), Some(Phase::Leaving | Phase::Failed(_))) {
            self.update.when_idle = None;
        }
    }

    /// What holds the update back now (`Busy`): the person's last key or click, and every pane that is not over (a Thread through its log, a terminal through what its agent said). What runs in a Thread's
    /// processes is looked at last, and only where nothing cheaper has held the update back already, because that look costs; it is the one that sees a server or a build that an agent left running.
    pub(super) fn update_busy(&self, cx: &gpui_kit::App) -> Busy {
        // A program of the quick terminal ends with the restart, as a command of an agent does: the start that goes by itself waits for it, and never asks.
        // Review comments that no prompt has taken are kept by the window that holds them alone: a restart that nobody is at would put them away unasked, so it waits for them too (`unsent`).
        // The words that a conversation has not sent are kept by the window alone as well, and a restart that nobody is at would drop them unasked: it waits for them too (`call`).
        let mut busy = Busy {
            touched: touched_lately(since_touch()),
            running: self.update_ends_a_program(cx),
            unsent: self.comments_waiting_everywhere(cx) > 0,
            call: self.call_unsent.is_some(),
            ..Busy::default()
        };
        busy = self.update_busy_in_panes(busy, cx);
        // An agent in a window of its own ends with the restart as one in a tab does.
        for window in self.agent_window_workspaces() {
            busy = window.read(cx).update_busy_in_panes(busy, cx);
        }
        busy
    }

    /// What the panes of this window alone add to `busy`.
    fn update_busy_in_panes(&self, mut busy: Busy, cx: &gpui_kit::App) -> Busy {
        for (id, pane) in &self.panes {
            let terminal = pane.terminal.read(cx);
            if terminal.exited.is_some() || terminal.lost {
                continue;
            }
            let thread = terminal.chat().map(from_log);
            busy = busy.with(pane_busy(thread.as_ref(), terminal.status.as_ref().map(|status| status.state)));
            if thread.is_some() && busy.idle() && self.runs_for(*id, cx) {
                busy.running = true;
            }
        }
        busy
    }

    /// What the agents of the window hold back now: `update_busy` without the person's last key or click and without the look at what runs in a Thread's processes, so it is cheap enough for the card to
    /// ask at every frame it is drawn. The review comments that no prompt has taken are kept, and the words that a conversation has not sent: even a start that the person asked for waits for the agents alone must not put away what only the window holds.
    pub(super) fn update_agents_busy(&self, cx: &gpui_kit::App) -> Busy {
        let mut busy = Busy { unsent: self.comments_waiting_everywhere(cx) > 0, call: self.call_unsent.is_some(), ..Busy::default() };
        busy = self.update_agents_busy_in_panes(busy, cx);
        for window in self.agent_window_workspaces() {
            busy = window.read(cx).update_agents_busy_in_panes(busy, cx);
        }
        busy
    }

    /// What the windows hold that a start nobody pressed for waits for besides `Busy` (`Held`), as `update_auto` looks at it: cheap enough for the card to ask at every frame it is drawn while it waits.
    pub(super) fn update_held(&self, cx: &gpui_kit::App) -> Held {
        Held {
            texts: self.unsaved_texts_everywhere(cx) > 0,
            kept: self.kept_words_hold_the_start(cx),
            programs: self.update_ends_a_terminal_program(cx),
        }
    }

    /// What the card says it waits for while `Update when idle` waits, given what the agents hold back now (`agents`): the one place that joins what the agents and the windows hold.
    pub(super) fn update_wait_words(&self, agents: Busy, cx: &gpui_kit::App) -> &'static str {
        wait_words_held(agents, self.update_held(cx), self.update.idle_for)
    }

    /// What the agents in the panes of this window alone add to `busy`.
    fn update_agents_busy_in_panes(&self, mut busy: Busy, cx: &gpui_kit::App) -> Busy {
        for pane in self.panes.values() {
            let terminal = pane.terminal.read(cx);
            if terminal.exited.is_some() || terminal.lost {
                continue;
            }
            let thread = terminal.chat().map(from_log);
            busy = busy.with(pane_busy(thread.as_ref(), terminal.status.as_ref().map(|status| status.state)).agents_only());
        }
        busy
    }

    /// The switch waits for a quiet moment and nothing says when one comes: the window looks again in a few seconds. The task is kept with the update, which lets go of it when the update starts or stops.
    fn update_auto_look_again(&mut self, cx: &mut Context<Self>) {
        let task = cx.spawn(async move |this, cx| {
            let began = std::time::SystemTime::now();
            cx.background_executor().timer(IDLE_LOOK).await;
            note_wake(began);
            let _ = this.update(cx, |this, cx| this.update_auto(cx));
        });
        if let Some(inside) = self.update.inside.as_mut() {
            inside.look = Some(task);
        }
    }

    /// The key `Update when idle` and the palette's line ask the same thing (`Command::InstallUpdateWhenIdle`).
    pub(super) fn on_install_update_when_idle(&mut self, _: &InstallUpdateWhenIdle, _: &mut Window, cx: &mut Context<Self>) {
        self.install_update_when_idle(cx);
    }

    /// Whether the palette offers `Update when idle`: the window installs an update itself (`Action::InWindow`), has one that is not yet on its way and whose new build keeps the panes, and
    /// the wait was not begun already.
    pub(super) fn update_idle_offered(&self) -> bool {
        if self.update.when_idle.is_some() {
            return false;
        }
        self.update_rows().iter().find(|row| row.action == Action::InWindow).is_some_and(|row| {
            !matches!(self.update.inside_of(row).map(|inside| &inside.phase), Some(Phase::Ready(Language::Another { .. }) | Phase::Leaving))
        })
    }

    /// `Update when idle` (b3538; Rex's `client.update.accept_when_idle`): the update that waits goes on by itself at the first quiet moment (nothing runs or asks in any pane of the window, and
    /// the person has not pressed a key or clicked for a few minutes: `Busy`), whatever the switch for the update that goes by itself says, and whether the window can be seen or not. What a press of
    /// `Update` does comes first (the file is asked for, the zip is opened beside the build that runs) because none of it ends a pane; the step that starts the new build waits for the quiet, which the
    /// window looks for every few seconds. A line says what it will do, or why it will not.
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
        self.update.idle_for = Quiet::Everything;
        self.update_idle_watch(cx);
        self.update_auto(cx);
        match self.update.inside_of(&row).map(|inside| inside.phase.clone()) {
            Some(Phase::Leaving) => tr!("Nothing is running, so the new build is starting"),
            Some(Phase::Failed(_)) => {
                self.update_inside_show();
                cx.notify();
                tr!("The update stopped; the card says why")
            }
            _ => tr!("The update installs once nothing is running and you have been away a few minutes"),
        }
    }

    /// `Update when idle` on the card of a build that is ready: it is started as soon as no agent of the window is at work or asks the person something, and the card says what it waits for
    /// (`wait_words`) and has `Cancel`. The wait is held by the window, so a window that is closed ends it.
    pub(super) fn update_restart_when_idle(&mut self, cx: &mut Context<Self>) {
        self.update.idle_for = Quiet::Agents;
        self.update_idle_watch(cx);
        self.update_auto(cx);
        cx.notify();
    }

    /// `Cancel` on the card while it waits: the look stops, and the card has its buttons again.
    pub(super) fn update_idle_cancel(&mut self, cx: &mut Context<Self>) {
        // A wait that the person ends is not carried on behind their back by the switch: the start is held back for this launch, as `Later` holds it.
        if self.update.when_idle.is_some() {
            self.update.later = true;
        }
        self.update.when_idle = None;
        self.update.idle_for = Quiet::Everything;
        cx.notify();
    }

    /// Looks again every few seconds for the end of the work that `Update when idle` waits for. `update_auto` lets go of this task when there is nothing more to wait for.
    fn update_idle_watch(&mut self, cx: &mut Context<Self>) {
        self.update.when_idle = Some(cx.spawn(async move |this, cx| {
            loop {
                let began = std::time::SystemTime::now();
                cx.background_executor().timer(IDLE_LOOK).await;
                note_wake(began);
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
        hear_the_keys(cx);
        self.update.in_sight = window.is_visible();
        let this = cx.entity().downgrade();
        self.update.sight = Some(window.observe_window_visibility(move |visibility, _, cx| {
            this.update(cx, |this, cx| this.update_auto_seen(visibility.is_visible(), cx)).ok();
        }));
    }
}
