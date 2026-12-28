//! The Updates page of the settings: everything that can be brought up to date, in ONE shape. A row is the name of a thing, under it the version that runs and the newest, where that is another,
//! at its end one word that says how the thing stands (`Says`) and the one button that goes with the word. The things are Cursio, the session server where it runs another build than the window, and
//! each agent that the look found on this computer. At the top of the page stands when the look was last made and `Check now` (and `Update all` where two agents are to be updated); behind
//! `More` stand the two settings of the look: how far Cursio goes by itself (`Update automatically`, ONE choice made from the ladder of `workspace/update_levels.rs`, which the palette's
//! `Set update automation...` lists too) and the channel. The ladder was three switches (the look, the download and the install), which were the card that opened General, three rows of About and
//! the words under the agents of the Agents page: the keys that they write are what they were, and every other page now shows at most one word of it and opens this one (`updates_pointer`).
//!
//! The page reads what the check kept (`update_check.rs`, in `About`, read whenever the page opens) and what the window tells it while it is open (the sentence of a press of `Check now`, how the
//! download of Cursio stands, how the update of an agent that the window follows stands, what holds the panes). An agent is updated by its own update line, which the window runs or types
//! (`SettingsEvent::UpdateAgent`); Cursio never asks a vendor's service anything with a person's login.
//!
//! While the look is off the page is one row, the choice that stands at `Off` and turns it on: nothing is asked, so nothing is listed, and the row that depends on it (the channel) is not drawn
//! (never dimmed).

use super::about_page::{
    AgentNewer, Apart, AtStake, CHANNEL_WORDS, CHECKING_LABEL, CHECK_LABEL, DOWNLOAD_WORDS, End, INSTALL_DETAIL, INSTALL_WORDS, LOOK_DETAIL, LOOK_WORDS, SERVER_END, SERVER_END_QUIT, SERVER_ENDING,
    SERVER_NO, SERVER_WORDS, SERVER_YES, UPDATE_WORDS, channel_detail, download_detail, end_question, installs_itself, server_line, server_row, server_turn_line, version_word,
};
use super::*;
use crate::workspace::update_levels::Level;
use crate::workspace::update_told::{Act, Stage};
use crate::session::Turn;
use crate::update_check::download::Standing;
use crate::update_check::follow::{Said, Status};
use gpui_kit::ClipboardItem;
use std::path::Path;

/// The fold of the page: the settings of the look, which are set once and not looked at again. Its name to the scripts is `settings-advanced-updates-more`.
pub(super) const MORE_ID: &str = "updates-more";
/// What the box of the line under the name of Cursio's row and of the session server's is called to the tests and scripts that read how wide it came out.
pub(super) const LINE_CURSIO: &str = "updates-line-cursio";
pub(super) const LINE_SERVER: &str = "updates-line-server";
/// The fold of the agents that are up to date and did not fit the card, and what its line is called: `Up to date (3)`. Its name to the scripts is `settings-advanced-updates-quiet`.
pub(super) const QUIET_ID: &str = "updates-quiet";
const QUIET_TITLE: &str = tr_const!("Up to date");

/// The three cards of the page, each under a small title of its own: Cursio, the agents that run on this computer, and the session server that holds the panes. What each one updates, and what has to
/// start again after it, is its own, so the page does not list them as one.
pub(super) const APP_GROUP: &str = tr_const!("App");
pub(super) const AGENTS_GROUP: &str = tr_const!("Agents");
pub(super) const SERVER_GROUP: &str = tr_const!("Server");

/// What the first row of the page says: when the look was last made, with `Check now` at its end.
const CHECKED_NAME: &str = tr_const!("Last checked");
const CHECKED_NOT_YET: &str = tr_const!("Not yet");
/// Cursio's own row, and the words that find it.
const CURSIO_NAME: &str = tr_const!("Cursio");
const CURSIO_WORDS: &str = "cursio app version newer newest release download install restart github alpha update updates";
/// The row of the session server where it runs another build than this window; the row `Server` of About opens the page at it.
pub(super) const SERVER_NAME: &str = tr_const!("Session server");
/// What the row of the ladder says (the page is this row alone while the look is off): its name, and the line under it while the step is `Off`. The other steps have the line that their own switch had.
const AUTOMATIC_NAME: &str = tr_const!("Update automatically");
const LOOK_OFF: &str = tr_const!("Nothing is checked, so nothing is listed");
/// What finds the row besides its name: the words of the three switches that it took the place of (`LOOK_WORDS`, `DOWNLOAD_WORDS`, `INSTALL_WORDS`).
const AUTOMATIC_WORDS: &str = "update updates automatically automatic auto step level";
const CHANNEL_NAME: &str = tr_const!("Update channel");
/// What the row of Cursio says under its name while the update from the window is at a stage that has no version to say (the stages of the window's own card, `workspace/update_told.rs`).
const READY_HINT: &str = tr_const!("Restart to use the new build; sessions keep running");
const ASKS_HINT: &str = tr_const!("Restart ends your panes, so it asks first");
const STARTING_HINT: &str = tr_const!("Starting the new build");
const NEEDS_RESTART_HINT: &str = tr_const!("Needs a restart; nothing ends without asking");
/// What is said of a restart or an end of the panes besides what the window counted: the windows it does not count, and the count that could not be made.
const OTHERS_NOT_COUNTED: &str = tr_const!("Sessions in other windows are not counted.");
const OTHERS_END_TOO: &str = tr_const!("Sessions in other windows end too, and are not counted.");
const NOT_COUNTED_HERE: &str = tr_const!("Sessions could not be counted here.");
const RESTART_ENDS_PANES: &str = tr_const!("Restart ends the panes of this window.");

/// What a row says under its name while its thing is at a stage that has no version to show.
const WAITING_HINT: &str = tr_const!("Waits until no agent is at work");
/// What an agent's row says besides its versions where an update would not reach what is open or cannot be run from here, or where the last look could not be made.
const SESSIONS_KEEP_HINT: &str = tr_const!("Open sessions keep the old build until restarted");
const NO_LINE_HINT: &str = tr_const!("Update it with the agent itself");
const NOT_LOOKED_HINT: &str = tr_const!("The check for a newer one did not finish");
const VERSION_NOT_KNOWN: &str = tr_const!("Version not known");
const NOT_CHECKED_HINT: &str = tr_const!("Press Check now");

/// Whether a row stays in the card: the first rows always do, and past them only a thing that has something to say (a newer version, a line that changed nothing, an update that goes, or one that took
/// and says so under its name for the moments that the window holds the words, `Updated to 2.1.9`). One that is on the newest with nothing to say is folded into the count under `Up to date`.
pub(super) fn stays_in_the_card(rows_so_far: usize, says: Says, has_words: bool) -> bool {
    rows_so_far < calm::ROWS_BEFORE_MORE || says != Says::UpToDate || has_words
}

/// How one thing stands, in the one word at the end of its row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Says {
    /// The look is off.
    Off,
    /// The look has not had an answer yet, or GitHub refused it in its own words (the line under the name says which).
    NotChecked,
    /// A press of `Check now` is out and has no answer yet.
    Checking,
    /// The last look could not reach GitHub.
    Offline,
    /// What runs is the newest there is.
    UpToDate,
    /// A newer one is out.
    Available,
    /// It waits: for an agent to rest, or for a newest version that works.
    Waiting,
    /// It goes on: the file is coming, or the update line runs.
    Updating,
    /// The file of a newer Cursio is whole and checked.
    Downloaded,
    /// A newer build is in place and waits for the server or the window to start again.
    Ready,
    /// The update stopped where only the person can go on.
    NeedsYou,
    /// It ended badly: the line under the name says why.
    Failed,
}

impl Says {
    /// The word, in the window's language.
    pub(super) fn word(self) -> &'static str {
        match self {
            Says::Off => tr!("Off"),
            Says::NotChecked => tr!("Not checked"),
            Says::Checking => tr!(CHECKING_LABEL),
            Says::Offline => tr!("Offline"),
            Says::UpToDate => tr!("Up to date"),
            Says::Available => tr!("Update available"),
            Says::Waiting => tr!("Waiting"),
            Says::Updating => tr!("Updating\u{2026}"),
            Says::Downloaded => tr!("Downloaded"),
            Says::Ready => tr!("Ready to restart"),
            Says::NeedsYou => tr!("Needs you"),
            Says::Failed => tr!("Failed"),
        }
    }

    /// The ink of the word: what waits for the person is the colour of a state that reads as text, what went wrong is the fault's, and what is at rest is quiet.
    fn ink(self, theme: &Theme) -> Hsla {
        match self {
            Says::Available | Says::Downloaded | Says::Ready | Says::NeedsYou | Says::Offline => theme.warn,
            Says::Failed => theme.danger,
            Says::Off | Says::NotChecked | Says::Checking | Says::UpToDate | Says::Waiting | Says::Updating => theme.text_dim,
        }
    }
}

/// What stands under an agent's name where a newer version is out: the two versions. A jump to a newer major line says what the agent says that its line does, which a person reads before it is typed into a
/// Terminal, and so does a copy that no line of its card reaches (the words of `Give::words`). The page of the agent says the same under its pointer here.
pub(super) fn newer_hint(newer: &AgentNewer) -> String {
    if newer.major().is_some() {
        return newer.sentence();
    }
    let versions = versions_said(&newer.installed, &newer.newest);
    match newer.give.words().filter(|_| newer.line.is_some()) {
        Some(why) => format!("{versions} \u{b7} {why}"),
        None => versions,
    }
}

/// What this page says under an agent's name where a newer version is out: what the page of the agent says (the two versions, and for a copy that the card's line does not simply update, or a jump to a
/// newer major line, what to do), and where no line of the card reaches the copy, that it is updated by the agent itself: there is no button, so the line is the way.
fn available_hint(newer: &AgentNewer) -> String {
    let said = newer_hint(newer);
    if newer.major().is_some() || newer.line.is_some() {
        return said;
    }
    format!("{said} \u{b7} {}", tr!(NO_LINE_HINT))
}

/// What a person who rests on the word of an agent's row is told besides the versions: an update that runs under sessions that are open does not reach them, they keep the build they began with until they
/// are started again. It was said after the versions, which made the line too long to stand beside the word and the button; where the line already says what to do it says no more.
fn available_note(newer: &AgentNewer) -> Option<&'static str> {
    (newer.line.is_some() && newer.major().is_none() && newer.give.words().is_none()).then(|| tr!(SESSIONS_KEEP_HINT))
}

/// The version that runs and the one that is offered, as ONE line that never has a hole in it: both with an arrow between them, or the one that is known, said as what it is.
pub(super) fn versions_said(installed: &str, offered: &str) -> String {
    match (version_word(installed.trim()), version_word(offered.trim())) {
        ("", "") => tr!(VERSION_NOT_KNOWN).to_string(),
        ("", offered) => tr_f!("{version} is out", version = offered),
        (installed, "") => installed.to_string(),
        (installed, offered) => format!("{installed} \u{2192} {offered}"),
    }
}

/// What the window says of an update of an agent that it follows, as the one word of the page, read from how the update stands and never from its words (which are in the language of the window): a line
/// that runs is `Updating`, one that `Update all` has not come to yet is `Waiting`, one that took has nothing left to say (the words say which version it is on), one that stopped where the person must
/// go on is `Needs you`, and one that ended and left its button is `Failed`.
pub(super) fn said_says(said: &Said) -> Says {
    match said.status {
        Status::Going => Says::Updating,
        Status::Waits => Says::Waiting,
        Status::Took => Says::UpToDate,
        Status::NeedsYou => Says::NeedsYou,
        Status::Failed => Says::Failed,
    }
}

/// What the row of Cursio says under its name for a look that could not reach GitHub: the reason alone, with a capital, since the word `Offline` already says that GitHub was not reached; a
/// sentence that has no reason is said whole (so is the one of a computer with no network, whose colon ends its own first words). The sentence is English (`now::said`); the words are those of
/// the window (`now::reason_shown`, `now::shown`).
pub(super) fn offline_reason(sentence: &str) -> String {
    if sentence == crate::update_check::now::NO_NETWORK {
        return crate::update_check::now::shown(sentence);
    }
    match sentence.split_once(": ").map(|(_, why)| why.trim()).filter(|why| !why.is_empty()) {
        Some(why) => {
            let why = crate::update_check::now::reason_shown(why);
            let mut letters = why.chars();
            letters.next().map(|first| first.to_uppercase().chain(letters).collect::<String>()).unwrap_or_default()
        }
        None => crate::update_check::now::shown(sentence),
    }
}

/// How the session server stands, as the one word of its row where the row is drawn: a server that turns into this build by itself is `Updating`, one that did is `Up to date` (the line under the
/// name says that it was updated and that the panes kept running), one that would not has stopped where only the person can go on (`Needs you`; the line says why and the button is the way left), and
/// one that cannot turn waits for the one end and start that is left (`Ready to restart`).
pub(super) fn server_says(apart: Apart, turn: &Turn, turns: bool) -> Says {
    match (apart, turn) {
        (Apart::Not, _) => Says::UpToDate,
        (_, Turn::Refused(_)) => Says::NeedsYou,
        (_, Turn::Rest | Turn::Turning) if turns => Says::Updating,
        _ => Says::Ready,
    }
}

/// What a restart that ends the panes says it ends, before the window asks: the sessions that the window counted as the page was drawn, and what it does not count. A count that is not there is said
/// to be missing, and is never given as none.
pub(super) fn restart_facts(known: Option<AtStake>) -> String {
    let others = tr!(OTHERS_NOT_COUNTED);
    match known {
        None => format!("{} {}", tr!(RESTART_ENDS_PANES), tr!(NOT_COUNTED_HERE)),
        Some(AtStake { sessions, working, panel_program }) => {
            let ends = if sessions == 0 {
                tr!("Restart ends no session here.").to_string()
            } else {
                tr_n!(sessions, "Restart ends {n} session here, {working} working.", "Restart ends {n} sessions here, {working} working.", working = working)
            };
            let panel = panel_program.then(|| tr!("A program in the quick terminal ends too."));
            [Some(ends.as_str()), panel, Some(others)].into_iter().flatten().collect::<Vec<_>>().join(" ")
        }
    }
}

/// What the question that ends the panes does not say: that the sessions of the windows that are not this one end as well and are not counted, or that none could be counted at all.
pub(super) fn end_facts(counted: bool) -> String {
    if counted { tr!(OTHERS_END_TOO).to_string() } else { tr!(NOT_COUNTED_HERE).to_string() }
}

/// What `Update` on the row of Cursio goes to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Go {
    /// The window does it, as the button of its card does: the file, its check, and then `Restart`. Where this build brings a newer one in beside itself.
    InWindow,
    /// The page of the release opens in the browser: the way for a build that cannot put a new one in place.
    Page(String),
}

/// Where `Update` of Cursio's row goes, for a build that does or does not bring a newer one in beside itself (`installs_itself`), with the page of the release for the build that does not. It was
/// the page for every build, so a press here changed nothing on the page while the card of the same update downloaded it.
pub(super) fn update_go(installs_itself: bool, release_page: &str) -> Go {
    if installs_itself { Go::InWindow } else { Go::Page(release_page.to_string()) }
}

/// One thing that can be updated, before it is drawn.
pub(super) struct Thing {
    /// What the names of its controls end in: `cursio`, `server`, or the key of the agent's card.
    pub(super) key: &'static str,
    name: &'static str,
    /// The one line under the name.
    hint: String,
    says: Says,
    /// What a person who rests on the word is told besides the line: what a press does to what is open. It would have made the line too long to stand beside the word and the button.
    note: Option<&'static str>,
    /// Its buttons, in the order they stand at the end of the row.
    buttons: Vec<AnyElement>,
}

/// The one button of an agent's row: its own update line run in place, or the Terminal's way, where the line is typed for the person to run and to read the agent's own words.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Press {
    Update,
    Terminal,
}

/// What the button `Copy details` of the row `row` says, when the words it would copy are `words` and `last` is what it copied last: `Copied` while that is the same row with the same words (they are on the
/// clipboard), and `Copy details` for anything else, so that a fault that reads another way is copied again.
pub(super) fn copy_details_label(last: Option<&(String, String)>, row: &str, words: &str) -> &'static str {
    match last {
        Some((copied_row, copied)) if copied_row == row && copied == words => tr!("Copied"),
        _ => tr!("Copy details"),
    }
}

/// What the row of an agent says and offers, before it is drawn.
pub(super) struct AgentRow {
    pub(super) says: Says,
    /// The one line under the name.
    pub(super) hint: String,
    /// The button at the end of the row: none while the line goes, and none for an agent whose card has no line.
    pub(super) press: Option<Press>,
    /// The line goes: the button that was pressed stays in its place, held, and cannot be pressed again, so that what the person pressed does not leave while what it started is on.
    pub(super) going: bool,
    /// What `Copy details` copies, for a line that failed.
    pub(super) copy: Option<String>,
    /// What a person who rests on the word is told besides the line (`Thing::note`).
    pub(super) note: Option<&'static str>,
}

fn offer_press(newer: &AgentNewer) -> Option<Press> {
    newer.line.is_some().then_some(if newer.major().is_some() || newer.give.is_terminal() { Press::Terminal } else { Press::Update })
}

impl SettingsView {
    /// How many agents have a newer version out, while the look is on: part of the one number that the page counts in the list (and the shut fold over it).
    pub(super) fn updates_wanted_agents(&self) -> usize {
        if self.config.check_updates() { self.about.agents.len() } else { 0 }
    }

    /// One button of the page, named for the scripts that press it: `press` is what it does.
    fn updates_button(
        &self,
        id: impl Into<String>,
        label: &'static str,
        kind: Kind,
        cx: &mut Context<Self>,
        press: impl Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static,
    ) -> AnyElement {
        let id: String = id.into();
        let probe = id.clone();
        named(widgets::button(id, label, kind, self.theme).on_click(cx.listener(move |this, _: &ClickEvent, window, cx| press(this, window, cx))), move || probe).into_any_element()
    }

    /// A button that was pressed and whose press is still going: it stays in its box, held, and does nothing when it is pressed again.
    fn updates_held_button(&self, id: impl Into<String>, label: &'static str) -> AnyElement {
        let id: String = id.into();
        let probe = id.clone();
        named(widgets::button(id, label, Kind::Secondary, self.theme).disabled(true), move || probe).into_any_element()
    }

    /// `Copy details` on a row that failed: the record's own words of the fault go on the clipboard, with the secrets out and the home folder written `~`, for a person who tells it to someone (the line under the name says it in plain words). The button says
    /// `Copied` after the press, as every other copy button of the settings does, for as long as those words are what the row would copy.
    fn updates_copy_button(&self, key: &str, words: String, cx: &mut Context<Self>) -> AnyElement {
        let label = copy_details_label(self.about.details_copied.as_ref(), key, &words);
        let row = key.to_string();
        self.updates_button(format!("updates-copy-{key}"), label, Kind::Quiet, cx, move |this, _, cx| {
            cx.write_to_clipboard(ClipboardItem::new_string(crate::report::shareable(&words)));
            this.about.details_copied = Some((row.clone(), words.clone()));
            cx.notify();
        })
    }

    /// The stage of the update from the window, where the window told one and it is of the newest version that the page names (a stage of another version is news of something else).
    fn inside_stage(&self, newest: &str) -> Option<&Stage> {
        self.about.inside.stage.as_ref().filter(|(version, _)| version == newest).map(|(_, stage)| stage)
    }

    /// The buttons of the row of Cursio at a stage of the update from the window: `Restart` where the new build is in place, with `Later` while the window would start it by itself (which `Later` holds back until
    /// the next launch), `Retry` where it stopped, and none while a step goes on. Each only asks the window (`SettingsEvent::UpdateFromWindow`), which does what the buttons of its card do.
    fn updates_inside_buttons(&self, stage: &Stage, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let mut buttons = Vec::new();
        match stage {
            Stage::Ready | Stage::Asks => {
                // A build that speaks another language is never started by itself, so there `Later` would hold nothing.
                if *stage == Stage::Ready && self.about.inside.by_itself {
                    buttons.push(self.updates_button("updates-later-cursio", tr!("Later"), Kind::Quiet, cx, |_, _, cx| cx.emit(SettingsEvent::UpdateFromWindow(Act::Later))));
                }
                // The card asked about a program that the restart ends: the same press is the person's yes, and the button says so, as the card's does.
                let label = if *stage == Stage::Ready && self.about.inside.held { tr!("Restart anyway") } else { tr!("Restart") };
                buttons.push(self.updates_button("updates-restart-cursio", label, Kind::Secondary, cx, |_, _, cx| cx.emit(SettingsEvent::UpdateFromWindow(Act::Restart))));
            }
            Stage::Stopped(words) => {
                buttons.push(self.updates_button("updates-retry-cursio", tr!("Retry"), Kind::Secondary, cx, |_, _, cx| cx.emit(SettingsEvent::UpdateFromWindow(Act::Update))));
                buttons.push(self.updates_copy_button("cursio", words.clone(), cx));
            }
            Stage::Downloading | Stage::Installing | Stage::Starting => {}
        }
        buttons
    }

    /// How Cursio stands: the word of its row and the one line under its name (the versions, or where the download of the newer one stands). A look that found nothing newer says the version that
    /// runs, and one that could not reach GitHub says so.
    pub(super) fn cursio_state(&self) -> (Says, String) {
        let installed = version_word(&self.about.installed).to_string();
        match self.about_newer() {
            Some((newest, _)) => {
                // The update that this window brings in beside itself, once it was begun, says how far it has got in the stages of the window's own card (`Stage`), in place of what the download says.
                let stage = self.inside_stage(newest).cloned();
                let newest = version_word(newest).to_string();
                if let Some(stage) = stage {
                    return match stage {
                        Stage::Downloading => (Says::Updating, tr_f!("Downloading {version}", version = newest)),
                        Stage::Installing => (Says::Updating, tr_f!("Installing {version}", version = newest)),
                        // Why the restart waits for the person's word is the card's own sentence, without its full stop.
                        Stage::Ready if self.about.inside.held => (Says::Ready, tr!(crate::workspace::update_told::HELD_WORDS).trim_end_matches('.').to_string()),
                        Stage::Ready => (Says::Ready, tr!(READY_HINT).to_string()),
                        Stage::Asks => (Says::Ready, tr!(ASKS_HINT).to_string()),
                        Stage::Starting => (Says::Updating, tr!(STARTING_HINT).to_string()),
                        Stage::Stopped(words) => {
                            // Only the helper can confirm that the previous build was restored.
                            let hint = if words == tr!("the new build did not start, so the old one was put back")
                                || words == tr!("The update failed to start. Cursio reopened the previous version.")
                            {
                                tr_f!("Back on {version}. Retry the update.", version = installed)
                            } else {
                                tr_f!("The update stopped: {why}", why = words)
                            };
                            (Says::Failed, hint)
                        }
                    };
                }
                let standing = self.about.download().clone();
                let said = standing.said(self.about.trust, &newest).unwrap_or_default();
                match &standing {
                    Standing::Nothing => (Says::Available, versions_said(&installed, &newest)),
                    Standing::Waiting => (Says::Waiting, tr!(WAITING_HINT).to_string()),
                    Standing::Going => (Says::Updating, said),
                    // A file that is whole is for the newest, so the row says between which two versions it stands before it says what was checked, as a newer one that was not fetched does.
                    Standing::Whole(_) => (Says::Downloaded, format!("{} \u{b7} {said}", versions_said(&installed, &newest))),
                    Standing::Failed(_) => (Says::Failed, said),
                }
            }
            None => match self.about.checked.as_deref() {
                // A press is out and has no answer yet: the row says that it looks, with the version that runs under its name, where the answer will say it too, so that the row keeps its height.
                _ if self.about.checking => (Says::Checking, installed),
                // GitHub answered with a refusal of its own: the computer is online, so the row does not say that it is not.
                Some(sentence) if crate::update_check::now::github_answered(sentence) => (Says::NotChecked, offline_reason(sentence)),
                Some(sentence) if crate::update_check::now::is_offline(sentence) => (Says::Offline, offline_reason(sentence)),
                _ if self.about.answered == 0 => (Says::NotChecked, tr!(NOT_CHECKED_HINT).to_string()),
                _ => (Says::UpToDate, installed),
            },
        }
    }

    /// What a person who rests on the word of the row of Cursio is told while a newer version is out and nothing was begun, where this build brings the new one in beside itself: that it needs a restart
    /// and that nothing is ended without asking. It was said after the two versions, which made the line too long to stand beside the word and the button; where the page of the release is the way,
    /// the person installs it, and there is nothing to add.
    fn cursio_available_note(&self) -> Option<&'static str> {
        installs_itself().then(|| tr!(NEEDS_RESTART_HINT))
    }

    /// Cursio's own row: what runs, the newest where it is another, how the download of it stands and the one act that goes with that: `Update`, which does what the button of the card does where
    /// this build brings a newer one in beside itself (`update_go`) and opens the page of the release where it does not. A download that failed has `Retry` (the window fetches the file again at once,
    /// whatever the pause after a failure says: `Act::Download`) and `Copy details`. Where the page of the release is the way, the file that came is shown in the folder (`Show in Finder`).
    fn updates_cursio(&self, cx: &mut Context<Self>) -> Thing {
        let (says, hint) = self.cursio_state();
        let note = if says == Says::Available { self.cursio_available_note() } else { None };
        let mut buttons = Vec::new();
        let inside = self.about_newer().and_then(|(newest, _)| self.inside_stage(newest)).cloned();
        if let Some(stage) = inside {
            buttons = self.updates_inside_buttons(&stage, cx);
        } else if let Some((_, url)) = self.about_newer().cloned() {
            let standing = self.about.download().clone();
            let whole = standing.file().map(Path::to_path_buf);
            let go = update_go(installs_itself(), &url);
            // The page has ONE filled button, its own act. Where the window does the update, that is `Update` in every state, and the file is only shown (`Show in Finder` is the quiet one); where the
            // page of the release is the way, it is `Update` until the file is whole and then the file's `Show in Finder`. A download that failed has `Retry` and `Copy details` and no `Update` beside
            // them: both would have been a way to try again, and nothing said which was which. `Update` is back once the download is switched off (the row `Download updates`) or has not failed.
            let failed = matches!(standing, Standing::Failed(_));
            let by_window = go == Go::InWindow;
            let filled = Kind::Primary;
            let update_kind = if whole.is_none() || by_window { filled } else { Kind::Quiet };
            let show_kind = if by_window { Kind::Quiet } else { filled };
            if failed {
                buttons.push(self.updates_button("updates-retry-cursio", tr!("Retry"), Kind::Secondary, cx, |_, _, cx| cx.emit(SettingsEvent::UpdateFromWindow(Act::Download))));
            }
            if !matches!(standing, Standing::Going) && !failed {
                buttons.push(self.updates_button("about-update", tr!("Update"), update_kind, cx, move |_, _, cx| match &go {
                    Go::InWindow => cx.emit(SettingsEvent::UpdateFromWindow(Act::Update)),
                    Go::Page(url) => crate::links::open(url, cx),
                }));
            }
            if let Standing::Failed(words) = &standing {
                buttons.push(self.updates_copy_button("cursio", words.clone(), cx));
            }
            if let Some(path) = whole {
                buttons.push(self.updates_button(
                    "about-update-show",
                    tr!(crate::os_words::file_words(tr_const!("Show in Finder"))),
                    show_kind,
                    cx,
                    move |_, _, _| crate::files::open(&path, crate::files::Open::Show),
                ));
            }
        }
        Thing { key: "cursio", name: tr!(CURSIO_NAME), hint, says, note, buttons }
    }

    /// The line under the name of the row of the session server, which is there where the window knows that the server is not of its own build, and once where the server has turned into it in place
    /// (`SERVER_TURNED`). Where the server is on its way to this build the line says so and that the panes keep running, and where it would not turn it says why (`server_turn_line`); otherwise it is
    /// what is plain of the build, or the question while the row asks (`end_question`), or what is happening once the person said yes (`SERVER_ENDING`). Why the last ending did not take is said first, in the words
    /// of the window; the question comes after the next press. None where no row is drawn.
    pub(super) fn server_hint(&self) -> Option<String> {
        let says = server_row(self.about.server.as_ref(), crate::BUILD);
        if says.apart == Apart::Not && !matches!(self.about.turn, Turn::Done) {
            return None;
        }
        Some(match (&self.about.end, &self.about.end_failed) {
            (End::Going, _) => tr!(SERVER_ENDING).to_string(),
            (End::Asking(stake), _) => end_question(stake, self.about.opens_again),
            (End::Rest, Some(words)) => words.clone(),
            (End::Rest, None) => server_turn_line(says.apart, &self.about.turn, self.about.turns).or_else(|| server_line(says.apart)).unwrap_or_default(),
        })
    }

    /// The row of the session server, drawn where the window knows that the server is not of its own build and once where it has turned into it: the line says that the panes keep running, and the button
    /// ends them all and restarts the server (or quits, where Cursio cannot open again by itself), after a question that the row asks where it stands and that nothing is ended before (`about.end`). A
    /// server that is on its way to this build, or that got there, has no button: nothing is asked of a person then (`About::offers_to_end`). After the yes the row has no button either, so that the
    /// end cannot be asked twice.
    fn updates_server(&self, cx: &mut Context<Self>) -> Option<Thing> {
        let hint = self.server_hint()?;
        let says = server_says(server_row(self.about.server.as_ref(), crate::BUILD).apart, &self.about.turn, self.about.turns);
        // Nothing to press while the server turns into this build or once it did, or while the panes end: the word and the line are the row.
        if !self.about.offers_to_end() || self.about.end == End::Going {
            return Some(Thing { key: "server", name: tr!(SERVER_NAME), hint, says, note: None, buttons: Vec::new() });
        }
        let asking = matches!(self.about.end, End::Asking(_));
        let mut buttons = Vec::new();
        let theme = self.theme;
        if asking {
            let yes = named(
                controls::destructive_button("about-server-end-yes", tr!(SERVER_YES), true, theme).on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.end_the_panes(cx))),
                || "about-server-end-yes".to_string(),
            );
            let no = named(
                widgets::button("about-server-end-no", tr!(SERVER_NO), Kind::Quiet, theme).on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.keep_the_panes(cx))),
                || "about-server-end-no".to_string(),
            );
            buttons.push(yes.into_any_element());
            buttons.push(no.into_any_element());
        } else {
            let label = if self.about.opens_again { SERVER_END } else { SERVER_END_QUIT };
            let end = named(
                controls::destructive_button("about-server-end", tr!(label), false, theme).on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.ask_to_end_the_panes(cx))),
                || "about-server-end".to_string(),
            );
            buttons.push(end.into_any_element());
        }
        Some(Thing { key: "server", name: tr!(SERVER_NAME), hint, says, note: None, buttons })
    }

    /// How the row of one agent stands and what it offers: what runs and, where it is another, the newest; or what the window says of the update it follows; or, for an agent whose update
    /// line ran to its end and left it where it was, that it is still there and the Terminal's way: the same press is never offered again for the version that it could not take, whether the
    /// run that said so is still held by the window or was let go of (the page is told the record, `SettingsView::agent_versions`).
    pub(super) fn agent_row(&self, vendor: crate::vendors::VendorId, newer: Option<&AgentNewer>) -> AgentRow {
        let key = vendor.spec().key;
        let said = self.about.said.iter().find(|said| said.key == key);
        match (said, newer) {
            (Some(said), _) => {
                let says = said_says(said);
                let going = says == Says::Updating;
                // A failed tab still follows the distribution and major-version
                // constraints of the current offer, including after a refresh.
                let stuck = self.about.stuck.iter().any(|(one, _)| *one == vendor);
                let terminal = stuck || (said.status.opens_a_terminal() && newer.is_some());
                let press = if !said.status.has_button() {
                    None
                } else if terminal {
                    vendor.spec().update_line.is_some().then_some(Press::Terminal)
                } else {
                    newer.and_then(offer_press)
                };
                // What the window says of an update that goes or waits is the word of the row again (`Updating…`, `Waiting`), which is no line: the line keeps what it said before the press, the two versions
                // (what runs where nothing newer is known any more), so that the row has the height that it had and what the person pressed does not move.
                let hint = if said.words != says.word() {
                    said.words.clone()
                } else if let Some(newer) = newer {
                    versions_said(version_word(&newer.installed), version_word(&newer.newest))
                } else {
                    let runs = self.about.looks.iter().find(|look| look.key == key).map(|look| version_word(&look.installed)).filter(|version| !version.is_empty());
                    runs.map_or_else(|| said.words.clone(), str::to_string)
                };
                AgentRow { says, hint, press, going, copy: matches!(says, Says::Failed | Says::NeedsYou).then(|| said.words.clone()), note: None }
            }
            (None, Some(newer)) => {
                let press = offer_press(newer);
                AgentRow { says: Says::Available, hint: available_hint(newer), press, going: false, copy: None, note: available_note(newer) }
            }
            (None, None) => {
                if let Some((_, still)) = self.about.stuck.iter().find(|(one, _)| *one == vendor) {
                    let press = vendor.spec().update_line.is_some().then_some(Press::Terminal);
                    return AgentRow { says: Says::NeedsYou, hint: crate::agent_update_run::still_on(version_word(still)), press, going: false, copy: None, note: None };
                }
                if let Some((_, words)) = self.about.held.iter().find(|(one, _)| *one == vendor) {
                    return AgentRow { says: Says::Waiting, hint: words.clone(), press: None, going: false, copy: None, note: None };
                }
                match self.about.newest_bad.iter().find(|(one, _)| *one == vendor) {
                    Some((_, newest)) => AgentRow { says: Says::Waiting, hint: tr_f!("The newest, {newest}, is known not to work yet", newest = version_word(newest)), press: None, going: false, copy: None, note: None },
                    None => {
                        let installed = self.about.looks.iter().find(|look| look.key == key).map(|look| look.installed.clone()).unwrap_or_default();
                        let version = match version_word(&installed) {
                            "" => tr!(VERSION_NOT_KNOWN).to_string(),
                            known => known.to_string(),
                        };
                        // What an agent is said to be on is only as true as the look that read it: while a look is out the row says that it looks, and after one that could not be made it says that, with the
                        // version that runs; it never says `Up to date` for a look that did not happen.
                        let (says, hint) = if self.about.checking {
                            (Says::Checking, version)
                        } else if self.about.checked.as_deref().is_some_and(crate::update_check::now::is_offline) {
                            (Says::Offline, format!("{version} \u{b7} {}", tr!(NOT_LOOKED_HINT)))
                        } else {
                            (Says::UpToDate, version)
                        };
                        AgentRow { says, hint, press: None, going: false, copy: None, note: None }
                    }
                }
            }
        }
    }

    /// The row of one agent as it is drawn (`agent_row`): `Update` runs the agent's own update line in place, `Open in Terminal` types it for the person (an update that needs them, a jump to a newer
    /// major line, a line that changed nothing), and `Copy details` goes with a line that failed.
    fn updates_agent(&self, vendor: crate::vendors::VendorId, newer: Option<&AgentNewer>, cx: &mut Context<Self>) -> Thing {
        let spec = vendor.spec();
        let key = spec.key;
        let row = self.agent_row(vendor, newer);
        let mut buttons = Vec::new();
        if row.going {
            // The press that goes stays where the hand put it, held and named for what it is now, so that it cannot be asked twice and the word beside it does not slide into its place.
            buttons.push(self.updates_held_button(format!("updates-going-{key}"), tr!("Update")));
        } else if let Some(press) = row.press {
            // The same press, said for what it is: after a line that failed it is a second try.
            let label = match (press, row.says) {
                (Press::Terminal, _) => tr!("Open in Terminal"),
                (Press::Update, Says::Failed) => tr!("Retry"),
                (Press::Update, _) => tr!("Update"),
            };
            // The row may have changed between pointer down and release.
            // Never turn a manual remedy into an automatic install on a stale click.
            let shown = newer.map(|offer| (offer.installed.clone(), offer.newest.clone()));
            buttons.push(self.updates_button(format!("updates-update-{key}"), label, Kind::Secondary, cx, move |this, _, cx| {
                let current = this.about.agents.iter().find(|offer| offer.vendor == vendor);
                let versions = current.map(|offer| (&offer.installed, &offer.newest));
                if this.config.check_updates()
                    && shown.as_ref().map(|(old, goal)| (old, goal)) == versions
                    && this.agent_row(vendor, current).press == Some(press)
                {
                    cx.emit(SettingsEvent::UpdateAgent(key));
                }
            }));
        }
        // A second installer can leave the program used by Threads behind.
        // Keep the agent's own setup reachable after the notice is dismissed.
        if self.about.stuck.iter().any(|(one, _)| *one == vendor) && row.press == Some(Press::Terminal) {
            buttons.push(self.updates_button(format!("updates-agent-{key}"), tr!("Open its page"), Kind::Quiet, cx, move |this, window, cx| {
                this.show_agent(vendor, window, cx);
            }));
        }
        if let Some(words) = row.copy {
            buttons.push(self.updates_copy_button(key, words, cx));
        }
        Thing { key, name: spec.display_name, hint: row.hint, says: row.says, note: row.note, buttons }
    }

    /// The agents that the look found on this computer: the ones with something to say first (a newer version, a line that changed nothing, an update that goes or took), each in its place in the
    /// order of the Agents page, so that a row stays where it was when its state changes (it jumped below the others when its line changed nothing); then the ones that are on the newest.
    pub(super) fn updates_agents(&self, cx: &mut Context<Self>) -> Vec<Thing> {
        use crate::vendors::VendorId;
        let mut speaking: Vec<(VendorId, Option<&AgentNewer>)> = self.about.agents.iter().map(|newer| (newer.vendor, Some(newer))).collect();
        let told = self.about.said.iter().filter_map(|said| crate::vendors::by_key(said.key));
        for vendor in self.about.stuck.iter().chain(&self.about.held).map(|(vendor, _)| *vendor).chain(told) {
            if !speaking.iter().any(|(one, _)| *one == vendor) {
                speaking.push((vendor, None));
            }
        }
        let order: Vec<VendorId> = crate::welcome::Agent::all().iter().copied().map(VendorId::from).collect();
        speaking.sort_by_key(|(vendor, _)| order.iter().position(|one| one == vendor).unwrap_or(usize::MAX));
        let mut things: Vec<Thing> = speaking.iter().map(|(vendor, newer)| self.updates_agent(*vendor, *newer, cx)).collect();
        let looked = self.about.looks.iter().filter(|look| !look.installed.is_empty()).filter_map(|look| crate::vendors::by_key(&look.key));
        for vendor in looked {
            if !speaking.iter().any(|(one, _)| *one == vendor) {
                speaking.push((vendor, None));
                things.push(self.updates_agent(vendor, None, cx));
            }
        }
        things
    }

    /// Every row of a thing that can be updated, in the order of the page.
    fn updates_things(&self, cx: &mut Context<Self>) -> Vec<Thing> {
        let mut things = vec![self.updates_cursio(cx)];
        things.extend(self.updates_server(cx));
        things.extend(self.updates_agents(cx));
        things
    }

    /// How wide `text` is set on one line at the size of the words under a name, in design points, as the window draws it: what a line needs is a fact of its letters (Russian runs wider than English,
    /// and a number is wide), not a count of them.
    pub(super) fn line_width(window: &Window, text: &str) -> f32 {
        let run = window.text_style().to_run(text.len());
        crate::scale::design(f32::from(window.text_system().shape_line(SharedString::from(text.to_string()), px(calm::HINT_SIZE), &[run], None).width))
    }

    /// The room that the words under a name ask for before the word and the buttons of their row may stand beside them, where the row does not wrap: the whole line, measured, and no more than the line of
    /// a row. A line that does not fit beside its controls is read whole with the controls under it, as in a narrow window, and is not cut at the room that the controls leave. None where the rows wrap
    /// (a narrow window, or a column that is short): there a line takes a second line and its room is the page's own rule (`calm::hint_room`).
    fn line_room(&self, window: &Window, words: &str) -> Option<f32> {
        if self.rows_wrap.get() || self.rows_in_column.get() {
            return None;
        }
        let row = self.row_room().max(ROW_WORDS_LEAST);
        Some((Self::line_width(window, words).ceil() + 1.0).clamp(ROW_WORDS_LEAST, row))
    }

    /// The row of a thing: its name, the line under it, and at its end the word and the buttons.
    fn updates_thing_row(&self, thing: Thing, window: &Window) -> Item {
        let theme = self.theme;
        let key = thing.key;
        // What a press does to what is open is told to a person who rests on the word, and is no part of the line, which would have been too long to stand beside the buttons.
        let word = div()
            .id(SharedString::from(format!("updates-note-{key}")))
            .flex_none()
            .text_size(px(13.0))
            .text_color(thing.says.ink(&theme))
            .when_some(thing.note, |word, note| word.tooltip(widgets::tip_of(note.to_string(), None, theme)))
            .child(thing.says.word());
        let word = named(word, move || format!("updates-state-{key}"));
        let control = div().flex().flex_none().items_center().gap(px(controls::MD)).child(word).children(thing.buttons);
        let words = if thing.key == "cursio" { CURSIO_WORDS } else if thing.key == "server" { SERVER_WORDS } else { "" };
        // The line under the name is drawn for every state that has one: the reason where the word cannot say why (a failure, a wait, a step that is left) and, where the thing is at rest, the versions
        // (what runs, and the newest where that is another; `Version not known` where they are not known), which are what the page is for and stood only as a tip on the name. A line that only says the
        // word again is no line, and stays where it was.
        let drawn = !thing.hint.is_empty() && thing.hint != thing.says.word();
        let room = if drawn { self.line_room(window, &calm::cut_hint(&thing.hint)) } else { None };
        let row = calm::drawn_if(self.calm_told(thing.name, Some((thing.hint, theme.text_dim)), words, control), drawn);
        let row = match thing.key {
            "cursio" => words_named(row, LINE_CURSIO),
            "server" => words_named(row, LINE_SERVER),
            _ => row,
        };
        // A line keeps the room its own letters need, so that its word and buttons stand beside it while that is left (`calm::hint_room` says the same for a narrow window).
        match room {
            Some(least) => words_room(row, least),
            None => row,
        }
    }

    /// The sentence that a press of `Check now` came to, for the line under `Last checked`: none where it only says what the row of Cursio says in its own word (`Up to date`, `Update available`,
    /// `Offline`), so that nothing stands twice on the page; what no row says (the look was not made, and why) stands here.
    fn updates_checked_told(&self) -> String {
        self.about.checked.as_deref().filter(|sentence| !crate::update_check::now::is_in_the_rows(sentence)).map(crate::update_check::now::shown).unwrap_or_default()
    }

    /// The first row of the page: when the look was last made, `Check now`, and `Update all` where two agents are to be updated. The sentence that a press came to, where no row says it, stands under the name.
    fn updates_checked_row(&self, cx: &mut Context<Self>) -> Item {
        let theme = self.theme;
        let when = self.about.last_checked(std::time::SystemTime::now()).unwrap_or_else(|| tr!(CHECKED_NOT_YET).to_string());
        let when = named(div().flex_none().text_size(px(13.0)).text_color(theme.text_dim).child(SharedString::from(when)), || "updates-checked".to_string());
        // `Check now` asks the window and keeps its state in `About`. The button is one box under two names: its own, and `about-check-now`, which the scripts of the page that was its first home still press.
        let check = named(
            named(
                widgets::button_of("general-check-now", &[tr!(CHECK_LABEL), tr!(CHECKING_LABEL)], usize::from(self.about.checking), Kind::Secondary, theme)
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.check_now(cx))),
                || "general-check-now".to_string(),
            ),
            || "about-check-now".to_string(),
        );
        let all = if self.updates_runnable() >= 2 {
            Some(self.updates_button("update-all", tr!("Update all"), Kind::Secondary, cx, |_, _, cx| cx.emit(SettingsEvent::UpdateAll)))
        } else if self.updates_all_goes() {
            // The run that the press asked for goes: its button stays where the hand put it, held, and the words beside it stay where they were.
            Some(self.updates_held_button("updates-going-all", tr!("Update all")))
        } else {
            None
        };
        let control = div().flex().flex_none().items_center().gap(px(controls::MD)).child(when).children(all).child(check);
        match self.calm_told(CHECKED_NAME, Some((self.updates_checked_told(), theme.text_dim)), UPDATE_WORDS, control) {
            Item::Row(row) => Item::Row(Row { detail_name: Some("general-update-line"), ..row }),
            other => other,
        }
    }

    /// How many agents have an `Update` that the window runs in place, while none goes: where it is two or more, the page offers them all at once (the list of the window does the same).
    pub(super) fn updates_runnable(&self) -> usize {
        let going = self.about.said.iter().any(|said| matches!(said.status, Status::Going | Status::Waits));
        if going {
            return 0;
        }
        let runnable = |newer: &&AgentNewer| {
            offer_press(newer) == Some(Press::Update)
                && self.about.said.iter().find(|said| said.key == newer.vendor.spec().key).is_none_or(|said| said.status == Status::Failed)
        };
        self.about.agents.iter().filter(runnable).count()
    }

    /// Whether a run of `Update all` goes: two agents or more are at work or wait for their turn, which only that run brings about. One agent that is left of it is a single update, and its own row
    /// holds its button.
    pub(super) fn updates_all_goes(&self) -> bool {
        let at_it = |said: &&Said| matches!(said.status, Status::Going | Status::Waits);
        self.about.said.iter().filter(at_it).count() >= 2
    }

    /// The words that find the row `Update automatically`: its own and those of the three switches that it took the place of, so that a search that found one of them finds the row. Kept once, as a
    /// text that is made of others is (`diagnostics_page::kept`).
    fn automation_words() -> &'static str {
        super::diagnostics_page::kept(&format!("{AUTOMATIC_WORDS} {LOOK_WORDS} {DOWNLOAD_WORDS} {INSTALL_WORDS}"))
    }

    /// The line under the row: what the step that is chosen does, in the words that the switch of that step had under it. One line.
    fn automation_detail(level: Level) -> &'static str {
        match level {
            Level::Off => tr!(LOOK_OFF),
            Level::Look => tr!(LOOK_DETAIL),
            Level::Download => download_detail(),
            Level::Install => tr!(INSTALL_DETAIL),
        }
    }

    /// How far Cursio goes by itself, as ONE choice made from the ladder of the palette's `Set update automation...` (`workspace/update_levels.rs`): off, only the look, the look and the download, and
    /// where this build can bring a new version in beside itself and start it (a PC that runs from the folders of its setup, a Mac that runs from an app it can replace) the install too. A press writes
    /// the three keys of the ladder in one pick (`Pick::UpdateAutomation`), and the file's own words are what the chip stands on (`Level::of`). It stands alone, with nothing under it to turn on, while
    /// the look is off.
    fn updates_automation_row(&self, cx: &mut Context<Self>) -> Item {
        let can = installs_itself();
        let now = Level::of(&self.config, can);
        let options: Vec<(SharedString, Level)> = Level::all(can).into_iter().map(|level| (SharedString::from(level.label()), level)).collect();
        // A choice is given a plain function, so the one fact that the pick needs (whether the build has the last step) is told by which of two it is given.
        let pick: fn(Level) -> Pick = if can { |level| level.pick(true) } else { |level| level.pick(false) };
        let choice = self.choices("update-automation", options, now, pick, cx);
        self.calm_told(AUTOMATIC_NAME, Some((Self::automation_detail(now).to_string(), self.theme.text_dim)), Self::automation_words(), choice)
    }

    /// The row of the channel, which is drawn only while the look is on.
    fn updates_channel_row(&self, cx: &mut Context<Self>) -> Item {
        let channel = self.segments(
            "about-channel",
            &[(tr!("Stable"), crate::config::UpdateChannel::Stable), (tr!("Preview"), crate::config::UpdateChannel::Preview)],
            self.config.update_channel(),
            Pick::UpdateChannel,
            cx,
        );
        self.calm_told(CHANNEL_NAME, Some((channel_detail(self.config.update_channel()).to_string(), self.theme.text_dim)), CHANNEL_WORDS, channel)
    }

    /// A quiet line under a card, in the size and ink of the lines that say what a section is for, with words that are made when the page is drawn. A search does not list it.
    fn updates_note(&self, words: String) -> Item {
        let body = div().flex_none().px(px(controls::MD)).text_size(px(12.0)).line_height(px(17.0)).text_color(self.theme.text_dim).child(SharedString::from(words));
        Item::Block { label: "", #[cfg(test)] words: "", body: body.into_any_element() }
    }

    /// What the restart of Cursio ends, as the card of the app says it while the new build is in place and speaks another language than the panes that run (`Stage::Asks`), before the window asks:
    /// what the window counts now (it is read each time the page is drawn, never kept), and what it does not count. Nowhere else does a restart end anything, so there are no words.
    pub(super) fn restart_words(&self, cx: &gpui_kit::App) -> Option<String> {
        let (newest, _) = self.about_newer()?;
        if !matches!(self.inside_stage(newest), Some(Stage::Asks)) {
            return None;
        }
        let known = self.about.counts.clone().map(|read| read(cx));
        Some(restart_facts(known))
    }

    /// What the question of the session server leaves out, while it asks: the window counts its own sessions, and a server holds those of every window.
    pub(super) fn end_words(&self) -> Option<String> {
        matches!(self.about.end, End::Asking(_)).then(|| end_facts(self.about.counts.is_some()))
    }

    /// The items of the page. While the look is on: when it last ran with `Check now`, then each thing that can be updated, and behind `More` the choice of how far Cursio goes by itself and the channel.
    /// While the look is off: the choice alone, which is the one thing there is to do. A card shows seven rows at most (`calm::ROWS_BEFORE_MORE`): a thing that has something to say always stays in it,
    /// and an agent that is up to date, where there are more than fit (the list puts the ones with something to say first), stands under the fold `Up to date (n)`, before `More`, which is the settings.
    pub(super) fn updates_items(&self, window: &Window, cx: &mut Context<Self>) -> Vec<Item> {
        if !self.config.check_updates() {
            return self.calm_group(calm::Group::untitled(), vec![self.updates_automation_row(cx)]);
        }
        // The first card is the look itself. The things that can be updated follow, each kind in a card of its own; the budget of rows that a page shows before its folds is for all of them together.
        let (mut shown, mut app, mut agents, mut server, mut quiet) = (1, Vec::new(), Vec::new(), Vec::new(), Vec::new());
        for thing in self.updates_things(cx) {
            let said = self.about.said.iter().any(|said| said.key == thing.key);
            let stays = stays_in_the_card(shown, thing.says, said);
            let key = thing.key;
            let row = self.updates_thing_row(thing, window);
            if !stays {
                quiet.push(row);
                continue;
            }
            shown += 1;
            match key {
                "cursio" => app.push(row),
                "server" => server.push(row),
                _ => agents.push(row),
            }
        }
        // A note stands right under its card, before the gap that ends it.
        let titled = |title: &'static str, rows: Vec<Item>, note: Option<Item>| {
            if rows.is_empty() {
                return Vec::new();
            }
            let mut group = self.calm_group(calm::Group { title }, rows);
            if let Some(note) = note {
                group.insert(group.len() - 1, note);
            }
            group
        };
        let mut items = self.calm_group(calm::Group::untitled(), vec![self.updates_checked_row(cx)]);
        let restart_note = self.restart_words(cx).map(|words| self.updates_note(words));
        items.extend(titled(APP_GROUP, app, restart_note));
        items.extend(titled(AGENTS_GROUP, agents, None));
        // The agents that are on the newest and did not fit the card stand under a fold of their own, so that `More` holds the settings and nothing else, and a person who opens it for a setting
        // is not looking through agents.
        if !quiet.is_empty() {
            items.push(self.calm_fold(calm::MoreFold { id: QUIET_ID }, QUIET_TITLE, quiet, cx));
        }
        let end_note = self.end_words().map(|words| self.updates_note(words));
        items.extend(titled(SERVER_GROUP, server, end_note));
        let more = vec![self.updates_automation_row(cx), self.updates_channel_row(cx)];
        items.push(self.calm_more(calm::MoreFold { id: MORE_ID }, more, cx));
        items
    }

    /// What a search looks through on the page: the rows that are settings or the way to the look, as the page draws them. The agents are things that the page shows and not settings: a search for
    /// one finds it where it is set up.
    pub(super) fn updates_searchable(&self) -> Vec<(&'static str, String, &'static str, Option<&'static str>)> {
        let said = Self::automation_detail(Level::of(&self.config, installs_itself())).to_string();
        if !self.config.check_updates() {
            return vec![(tr!(AUTOMATIC_NAME), said, Self::automation_words(), None)];
        }
        let more = Some(MORE_ID);
        vec![
            (tr!(CHECKED_NAME), self.updates_checked_told(), UPDATE_WORDS, None),
            (tr!(CURSIO_NAME), self.cursio_state().1, CURSIO_WORDS, None),
            (tr!(AUTOMATIC_NAME), said, Self::automation_words(), more),
            (tr!(CHANNEL_NAME), channel_detail(self.config.update_channel()).to_string(), CHANNEL_WORDS, more),
        ]
    }

    /// The one line of General that points here: `Updates`, how Cursio stands in a word (and the version it can go to) and a button that opens the page. Every other page that has something to say
    /// of an update says it in a word or a dot and opens this page (`updates_pointer_row`).
    pub(super) fn updates_pointer(&self, cx: &mut Context<Self>) -> Item {
        let (says, hint) = match self.about_newer() {
            Some((newest, _)) => (Says::Available, version_word(newest).to_string()),
            None if !self.config.check_updates() => (Says::Off, String::new()),
            None => (Says::UpToDate, version_word(&self.about.installed).to_string()),
        };
        self.updates_pointer_row(says, hint, "general-update-word", "link-updates", None, cx)
    }

    /// A line that points to the page: `Updates`, what there is to say under it in a few words, how it stands in the one word of the page and a button `Open`. General has one for Cursio, and the
    /// page of an agent that has a newer version, or an update that goes, has one for the agent: the page of the updates is the one place that lists and runs them. `word_name` and `open_name` are
    /// what the scripts call the word and the button. `row` is the title of the row there that the line is about (an agent's name): the page opens at that row and lights it for a moment, as a
    /// search does, so that the second step is not a hunt through the list.
    pub(super) fn updates_pointer_row(&self, says: Says, hint: String, word_name: &'static str, open_name: &'static str, row: Option<&'static str>, cx: &mut Context<Self>) -> Item {
        let theme = self.theme;
        let word = named(div().flex_none().text_size(px(13.0)).text_color(says.ink(&theme)).child(says.word()), move || word_name.to_string());
        let open = named(
            widgets::button(open_name, tr!("Open"), Kind::Quiet, theme).on_click(cx.listener(move |this, _: &ClickEvent, window, cx| match row {
                Some(title) => this.show_row(Page::Updates, title, window, cx),
                None => {
                    this.go(Page::Updates, window, cx);
                    window.focus(&this.focus, cx);
                }
            })),
            move || open_name.to_string(),
        );
        let control = div().flex().flex_none().items_center().gap(px(controls::MD)).child(word).child(open);
        let told = (!hint.is_empty()).then(|| (SharedString::from(hint), theme.text_dim));
        // A row is a row; anything else that it might be is given back as it is, and the page is not lost for a line that points.
        match drawn(self.row_told(tr!("Updates"), told, "", control)) {
            Item::Row(row) => Item::Pointer(row),
            other => other,
        }
    }
}

#[cfg(test)]
mod retry_route {
    use super::*;
    use crate::update_check::{Record, agents::AgentLook};

    #[test]
    fn refresh_changes_only_the_route_of_the_copy_that_needs_help() {
        let mut record = Record {
            agents: vec![AgentLook { key: "claude".into(), installed: "2.1.2".into(), newest: "2.1.9".into() }],
            ..Record::default()
        };
        let route = |record: &Record| {
            AgentNewer::found_in(record).iter().find(|offer| offer.vendor.spec().key == "claude").and_then(offer_press)
        };
        assert_eq!(route(&record), Some(Press::Update));
        record.by_hand("codex", "2.1.9");
        assert_eq!(route(&record), Some(Press::Update));
        record.by_hand("claude", "2.1.9");
        assert_eq!(route(&record), Some(Press::Terminal));
        record.agents[0].newest = "2.1.10".into();
        assert_eq!(route(&record), Some(Press::Update));
        record.agents[0].installed = "2.1.10".into();
        assert_eq!(route(&record), None);
    }
}
