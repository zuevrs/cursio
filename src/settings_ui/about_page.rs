//! The About page of the settings: which version of Cursio runs, what holds its panes, the file the settings are kept in, and one line that says where the updates went. It is the last page of
//! the list. The look for a newer Cursio, the download, the install and the channel are the card that opens General (`update_items`). What they say of a newer version is what the window's check
//! found and kept in `update.json` (`update_check.rs`); the page reads that file when the window opens and when General, About or Agents is opened, and never while it is drawn. The Agents page
//! is told what that file says of the agents the same way (`About::agents`).

use super::*;
use super::about_server_log::ServerLog;
use crate::catalogue::Entry;
use crate::remote::Build;
use crate::session::Holder;
use crate::update_check::download::{self, Standing};
use crate::update_check::official::{self, Verdict};
use crate::update_check::signed::{self, Trust};
use crate::update_check::{self, Record};
use std::path::Path;
use crate::welcome::stand::Stand;
use gpui_kit::ClipboardItem;

/// What the switch's row says under its title: what is asked, of whom and when (once a day at the start, and when a person presses `Check now`). The
/// Welcome says the same in a line of its own.
pub(super) const LOOK_DETAIL: &str =
    tr_const!("Asks GitHub, npm and your agents' download pages which versions are newest: once a day when Cursio starts, and when you press Check now");

/// The one quiet line under the version, always there (`fix293_update_by_hand`, his A679: he did not know how to update by hand while no newer version is offered).
/// What Cursio shows of a newer version comes from a page it may not be allowed to read (a repository that is not open answers 404, `update_check.rs`), and then
/// there is no mark, no card and no download, so the line does not wait for one. The steps are in `docs/INSTALL.md`, section 7, `By hand`; a Mac drags the dmg
/// onto the old app, and a PC unpacks the zip over the old folder where the card of the new version does not come or its download was refused (the card does the steps
/// otherwise, `workspace/update_window.rs`).
#[cfg(not(windows))]
pub(super) const UPDATE_BY_HAND: &str = tr_const!("To update by hand, open the new dmg and drag Cursio onto the old one in Applications.");
#[cfg(windows)]
pub(super) const UPDATE_BY_HAND: &str = tr_const!("To update by hand, unpack the new zip into the folder of the old one.");

/// The row `Official build`: whether the program that runs is the one that the release published, by its checksum against the release's signed list (`update_check/official.rs`). The words under the
/// title say what was found and why, and the word at the end of the row (`Verified`, `Not verified`, `Not checked`) says it at a glance.
const OFFICIAL_VERIFIED: &str = tr_const!("This build is the one the release published: its checksum is in the release's signed list");
const OFFICIAL_DIFFERENT: &str = tr_const!("This is not the build the release published: its checksum is not the one in the release's signed list");
const OFFICIAL_REFUSED: &str = tr_const!("The release's signature did not check, so this build was not verified");
const OFFICIAL_UNSIGNED: &str = tr_const!("This release has no signature, so there is nothing to check this build against");
const OFFICIAL_NOT_COVERED: &str = tr_const!("The release's signed list has no line for the program, so this build was not checked");
const OFFICIAL_NO_KEY: &str = tr_const!("This build holds no release key, so it cannot be checked against a release");
const OFFICIAL_OFF: &str = tr_const!("Off while Look for updates is off: nothing is asked of GitHub");
const OFFICIAL_NOT_NEWEST: &str = tr_const!("Only the newest release is checked, so that GitHub is told nothing of the version you run");
const OFFICIAL_WAITING: &str = tr_const!("Checked once after Cursio has looked for updates, when this is the newest version");
const OFFICIAL_TROUBLE: &str = tr_const!("The release's list could not be fetched, so this build was not checked; Cursio asks again tomorrow");
const OFFICIAL_WORDS: &str = "official build verified signed checksum release published sha256 signature key";

/// What the row `Official build` says for a standing: the words under its title, the word at its end, and whether that word is a good state, a bad one or neither.
pub(super) fn official_says(standing: official::Standing) -> (&'static str, &'static str, Tone) {
    use official::Standing as S;
    match standing {
        S::Is(Verdict::Verified) => (tr!(OFFICIAL_VERIFIED), tr!("Verified"), Tone::Good),
        S::Is(Verdict::Different) => (tr!(OFFICIAL_DIFFERENT), tr!("Not verified"), Tone::Bad),
        S::Is(Verdict::Refused) => (tr!(OFFICIAL_REFUSED), tr!("Not verified"), Tone::Bad),
        S::Is(Verdict::Unsigned) => (tr!(OFFICIAL_UNSIGNED), tr!("Not checked"), Tone::Plain),
        S::Is(Verdict::NotCovered) => (tr!(OFFICIAL_NOT_COVERED), tr!("Not checked"), Tone::Plain),
        S::NoKey => (tr!(OFFICIAL_NO_KEY), tr!("Not checked"), Tone::Plain),
        S::Off => (tr!(OFFICIAL_OFF), tr!("Not checked"), Tone::Plain),
        S::NotNewest => (tr!(OFFICIAL_NOT_NEWEST), tr!("Not checked"), Tone::Plain),
        S::Waiting => (tr!(OFFICIAL_WAITING), tr!("Not checked"), Tone::Plain),
        S::Trouble => (tr!(OFFICIAL_TROUBLE), tr!("Not checked"), Tone::Plain),
    }
}

/// How the word at the end of the row `Official build` is coloured: the state that is good, the one that is bad, and the rest.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Tone {
    Good,
    Bad,
    Plain,
}

/// The room that the buttons of the row of a newer version ask for in a narrow window, enough that they go under the words and not beside them
/// (`ROW_WORDS_LEAST` and the gap between them and this come to more than the row has there).
const NEWER_UNDER: f32 = 260.0;
/// What the row `Download updates` says: what is downloaded and when, from where, that it is checked, where it is kept and, for a build that cannot put a new version in place of itself, that Cursio never installs it. On a PC the card
/// of the new version opens the file beside the build that runs when a person presses `Update` on it, and Cursio restarts by itself only through `install_updates` (`workspace/update_window.rs`), which is on unless the file says
/// `false`: the row says that, and that the switch stays on until the person turns it off, so it does not read as if the person had to turn it on.
#[cfg(not(windows))]
pub(super) const DOWNLOAD_DETAIL: &str =
    tr_const!("When a newer Cursio is out, downloads it from GitHub, checks it and keeps it in Cursio's own folder; Cursio never installs or replaces itself");
#[cfg(windows)]
pub(super) const DOWNLOAD_DETAIL: &str =
    tr_const!("When a newer Cursio is out, downloads it from GitHub, checks it and keeps it in Cursio's own folder; Update on its card opens it beside this version, and Cursio restarts by itself only through Install updates automatically, which is on until you turn it off");
/// The same for a Mac that can put the new Cursio in place of itself (`mac_install`): an app that this person can write to, on the disk of Cursio's own folder.
#[cfg(not(windows))]
pub(super) const DOWNLOAD_DETAIL_MAC: &str =
    tr_const!("When a newer Cursio is out, downloads it from GitHub, checks it and keeps it in Cursio's own folder; Update on its card puts it in place of this one and restarts into it, and Cursio restarts by itself only through Install updates automatically, which is on until you turn it off");
/// The same, while `Look for updates` is off: the switch is dimmed and says so.
pub(super) const DOWNLOAD_OFF_DETAIL: &str = tr_const!("Off while Look for updates is off: nothing is asked and nothing is downloaded");
#[cfg(not(windows))]
pub(super) const DOWNLOAD_WORDS: &str =
    "download updates newer version dmg background checksum sha256 file finder installer install automatic keep folder show in finder";
#[cfg(windows)]
pub(super) const DOWNLOAD_WORDS: &str =
    "download updates newer version zip background checksum sha256 file finder explorer installer install automatic keep folder show in finder restart card";

/// What the row `Install updates automatically` says (b3517): when the update that was downloaded and checked goes on by itself, where, and what stays. Only a build that can bring a new version in beside itself
/// and start it has the row: a PC that runs from the folders of its setup, a Mac that runs from an app it can replace (`workspace/update_window.rs`, `Auto`; `installs_itself`).
pub(super) const INSTALL_TITLE: &str = tr_const!("Install updates automatically");

/// Whether this build brings a new version in beside itself and starts it, as the page draws it: a page drawn as Windows draws it, or a Mac whose app can be replaced from where it stands
/// (`mac_install::here`, none in a test: a test binary is no app).
fn installs_itself() -> bool {
    super::mac_only::windows_here() || crate::mac_install::here().app().is_some()
}

/// What the row `Download updates` says for this build.
fn download_detail() -> &'static str {
    #[cfg(not(windows))]
    if crate::mac_install::here().app().is_some() {
        return tr!(DOWNLOAD_DETAIL_MAC);
    }
    tr!(DOWNLOAD_DETAIL)
}
/// What the row says under its title: that it is on unless the person turns it off, and when a start waits (the window cannot be seen, nothing runs or asks, the person has been away a few minutes:
/// `workspace/update_window.rs`, `Busy`).
pub(super) const INSTALL_DETAIL: &str =
    tr_const!("On unless you turn it off: a new version that is downloaded and checked starts once this window cannot be seen, nothing is running or waiting for you, and you have been away a few minutes. Your panes and agents keep running, and a version that would end the panes still asks first");
pub(super) const INSTALL_WORDS: &str =
    "install updates automatically automatic update restart relaunch new version download background hidden minimized visible window panes keep running card windows setup";

/// What the row `Update channel` says under its title: the line of the channel that is chosen, and not of both (Rex Beta's row does the same). No preview exists today, and its line says so.
pub(super) const CHANNEL_STABLE: &str = tr_const!("The newest release; versions marked as pre-release are left out");
pub(super) const CHANNEL_PREVIEW: &str = tr_const!("The newest release, and versions marked as pre-release too; none exists today");
pub(crate) fn channel_detail(channel: crate::config::UpdateChannel) -> &'static str {
    match channel {
        crate::config::UpdateChannel::Stable => tr!(CHANNEL_STABLE),
        crate::config::UpdateChannel::Preview => tr!(CHANNEL_PREVIEW),
    }
}
pub(super) const CHANNEL_WORDS: &str = "update channel stable preview pre-release prerelease beta alpha release feed versions newest releases";

/// What a search for the row `Look for updates` is matched against besides what it says; `Check now` is found by the same words.
pub(super) const LOOK_WORDS: &str =
    "update updates check look now github npm agents agent release version versions newest newer once a day start automatic network ask off on switch";

/// The title of the first row of the card that opens General, which has `Check now`, and what finds it besides its title. It is not `Check for updates`, which is the name of a command of the
/// Keyboard page, because a setting has one title in the whole of Settings (`one_place.rs`).
pub(super) const UPDATE_CARD: &str = tr_const!("Updates");
pub(super) const UPDATE_WORDS: &str = "check for updates update updates now last checked newer version look github release latest up to date software";

/// What finds the row of a newer version, beside its title.
pub(super) const NEWER_WORDS: &str = "update newer new version download release latest available upgrade";

/// The line on About that says where the updates are, and the button that goes there: the rows moved to the card that opens General, and a person who looks for them on About is told.
pub(super) const UPDATES_ON_GENERAL: &str = tr_const!("The daily look for a newer version and the update channel are on the General page");
pub(super) const OPEN_GENERAL: &str = tr_const!("Open General");

/// The version that runs, as ONE word: what comes before the first space, so that a version that is ever written with its build after it (`0.1.0 (4c2f9a1)`) is said without it. About keeps the
/// whole line.
pub(super) fn version_word(version: &str) -> &str {
    version.split_whitespace().next().unwrap_or(version)
}

/// The button of the row `Look for updates`, and what it says while its press is out.
pub(super) const CHECK_LABEL: &str = tr_const!("Check now");
pub(super) const CHECKING_LABEL: &str = tr_const!("Checking\u{2026}");

/// What the row `Config file` says under its title, and what a search for it is matched against (`build132_rex_small_parity` t2, b649). The window says
/// `config file` for its own file everywhere (the foot of the list of pages, the palette, this row); the words of the old name stay in the search.
pub(super) const SETTINGS_FILE_DETAIL: &str = tr_const!("The file these settings are kept in; copy where it is to open it in an editor");
pub(super) const SETTINGS_FILE_WORDS: &str = "config file settings file path copy config toml location where folder cursio editor open find paste clipboard";

/// What the row `Server` says, offers and asks (`build281_about_server_row`, b2275). An update leaves the session server and its panes running, so a new window meets the server of the build
/// before it (`docs/INSTALL.md`, section 7). Where the window KNOWS that the server is not of its own build the row says so in one plain line (`SERVER_OLDER` for a server that names no build,
/// `server_other` for one of another build) and has `SERVER_END`. The press asks first, in the row (`SERVER_ASK`, then `SERVER_YES` or `SERVER_NO`), and ends nothing until the yes: then the window
/// does what `Quit and End All Panes` does, which quits the app too (the app does not start itself again), so the question says it. Under that line, while panes run in a server that outlives the
/// window, the row says what the two Quits do with them (`quit_line`); nothing is asked at `Quit`. The line over the list of pages that says the server is not of this build says the same in a
/// tooltip (`SERVER_APART_TIP` and `SERVER_APART_HINT`, `server_status_line`), so that a person who has just updated reads, where he first sees it, what it means, what is kept and what a new server costs.
pub(super) const SERVER_APART_TIP: &str = tr_const!("Another build holds your panes");
pub(super) const SERVER_APART_HINT: &str =
    tr_const!("An update keeps them running. Press to open About: end all panes there and open Cursio again to start a server of this version");
pub(super) const SERVER_OLDER: &str = tr_const!("This server is older than the window. Panes keep running; new abilities may wait for a new server.");
pub(super) const SERVER_END: &str = tr_const!("End all panes and restart server");
pub(super) const SERVER_ASK: &str = tr_const!("End all panes and quit Cursio? Open it again to start a new server.");
pub(super) const SERVER_YES: &str = tr_const!("Yes, end all panes");
pub(super) const SERVER_NO: &str = tr_const!("No");
pub(super) const SERVER_WORDS: &str = "server session panes end quit restart older build version update window running keep abilities";

/// An agent that has a newer version out, as the Agents page tells it under the agent's row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct AgentNewer {
    pub(super) vendor: crate::vendors::VendorId,
    /// The version that runs, and the newest.
    pub(super) installed: String,
    pub(super) newest: String,
    /// The line that updates it, which the page's `Update` types into a new tab (none: told, with no button).
    pub(super) line: Option<&'static str>,
}

impl AgentNewer {
    /// The card's own way across to a newer MAJOR line where this is such a jump (`Newer::major`): the page says what the agent says that the line does and its button is `Open in Terminal`,
    /// which types that line and never runs it.
    pub(super) fn major(&self) -> Option<crate::vendors::update_feed::Major> {
        update_check::agents::jump_of(self.vendor, &self.installed, &self.newest)
    }

    /// The quiet line after the name: `2.1.9 is out, you have 2.1.2`.
    pub(super) fn sentence(&self) -> String {
        self.and_the_jump(tr_f!("{} is out, you have {}", self.newest, self.installed))
    }

    /// The same words as they are drawn: `you have 2.1.2` is held together by non-breaking spaces, so that a row too narrow for the
    /// whole line breaks it after `out,` and never leaves the version alone on a line of its own.
    pub(super) fn drawn(&self) -> String {
        self.and_the_jump(tr_f!("{} is out, you\u{a0}have\u{a0}{}", self.newest, self.installed))
    }

    /// `out`, and for a jump to a newer major line what the agent says that its own line does.
    fn and_the_jump(&self, out: String) -> String {
        match self.major() {
            Some(major) => tr_f!("{out}. `{line}` will {words}.", out = out, line = major.line, words = major.words),
            None => out,
        }
    }

    /// The agents of `record` whose newest version is one that their card knows not to work (`catalogue::update_mends`), with that version: only a card that has rows is asked, and a look that named no
    /// newest version for an agent says nothing of it.
    pub(super) fn newest_bad_in(record: &Record) -> Vec<(crate::vendors::VendorId, String)> {
        crate::vendors::all()
            .iter()
            .filter_map(|&vendor| {
                let spec = vendor.spec();
                let look = record.agents.iter().find(|look| look.key == spec.key)?;
                (!look.newest.is_empty() && !crate::catalogue::update_mends(spec, Some(&look.newest))).then(|| (vendor, look.newest.clone()))
            })
            .collect()
    }

    /// The agents of `record` that the look found a newer version of, in the order of the Agents page, each with the line that its card updates it by (none: it is told and
    /// has no button). `About::read` takes them from the file of the check, and a test takes them from a record that a look of its own made.
    pub(super) fn found_in(record: &Record) -> Vec<AgentNewer> {
        update_check::agents::newer(record)
            .into_iter()
            .map(|found| {
                let major = found.major();
                AgentNewer { vendor: found.vendor, installed: found.installed, newest: found.newest, line: major.map(|major| major.line).or(found.vendor.spec().update_line) }
            })
            .collect()
    }
}

/// How the build of the server stands against the build of this window, as far as the window KNOWS it (`server_row`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Apart {
    /// The same build, a window that runs its panes itself, or a server that was not read: nothing to say and nothing to offer.
    Not,
    /// The server named no build, as a server from before the word does: it is older than the window, the one thing the window knows of it.
    Older,
    /// The server named another build (b2275): the ids have no order, so the window says that the build is another and never which of the two is the newer.
    Other,
}

/// What the row `Server` shows, as the window knows it (`server_row`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct ServerRow {
    /// What stands at the right of the title: where the panes run, or the build the server named beside this window's own.
    pub(super) value: String,
    /// How the build of the server stands against this window's, where the window KNOWS it: then the row says so in one line and offers to end all panes.
    pub(super) apart: Apart,
}

/// The row `Server` from what the window was told of what holds its panes (`told`: none where it was told nothing, which is a server that could not be read) and the build of this
/// window (`ours`, `crate::BUILD`). A server is older only where it named no build, as a server from before the word does (`Build::Older`): the ids of two builds have no order, so a
/// server of another build is shown with both ids and said to be of another build, never to be older or newer, and a server that could not be read is neither. A person is never told
/// something the window does not know. This is the one place that says it: counting another build as older is one arm and nothing else.
pub(super) fn server_row(told: Option<&Holder>, ours: &str) -> ServerRow {
    let (value, apart) = match told {
        None => (tr!("Unknown").to_string(), Apart::Not),
        Some(Holder::ThisWindow) => (tr!("This window").to_string(), Apart::Not),
        Some(Holder::Server(Build::Same)) => (tr_f!("{ours} \u{b7} this window {ours}", ours = ours), Apart::Not),
        Some(Holder::Server(Build::Other(id))) => (tr_f!("{id} \u{b7} this window {ours}", id = id, ours = ours), Apart::Other),
        Some(Holder::Server(Build::Older)) => (tr_f!("No build named \u{b7} this window {ours}", ours = ours), Apart::Older),
    };
    ServerRow { value, apart }
}

/// What the line over the list of pages says of the server (his A1119: Rex Beta puts the state of its server, a dot and a word, at the head of the list of its pages): one word, and whether the
/// state is one at rest. It is read from the same place as the row `Server` of About (`server_row`), so the two never disagree, and it is none where the window was told nothing: a line says what is
/// known and never guesses (the row of About says `Not known`). Where the panes run in the window itself there is no other server to speak of, and the word is the row's own, `This window`.
/// A server that is not of this build is said in the word of what a person sees after an update, a version: `Another version`, never the id of a build, and never older or newer where the window
/// cannot know which (`server_row`).
pub(super) fn server_status(told: Option<&Holder>) -> Option<(&'static str, bool)> {
    let apart = server_row(told, crate::BUILD).apart;
    match told? {
        Holder::ThisWindow => Some((tr!("This window"), true)),
        Holder::Server(_) => Some(match apart {
            Apart::Not => (tr!("Running"), true),
            Apart::Older => (tr!("Older version"), false),
            Apart::Other => (tr!("Another version"), false),
        }),
    }
}

/// The one line for a server of another build, which is what a person meets right after an update (an update leaves the server and its panes running, `docs/INSTALL.md`, section 7): which version
/// this window is, that the panes keep running in the server that another build started, that what is new in this version may wait for a new server, and what brings one: ending all panes and
/// opening Cursio again. `version` is the version of this window. The ids of two builds have no order, so it says another build started the server and never which of the two is newer.
pub(super) fn server_other(version: &str) -> String {
    tr_f!(
        "This window is Cursio {version}, but your panes run in a server that another build started. They keep running; what is new in this version may wait for a new server, which starts when you end all panes and open Cursio again.",
        version = version
    )
}

/// The words under the title of the row `Server` about its build: the one line that says the server is older or of another build (`version` is this window's), or the question while the row asks;
/// none where there is nothing to say.
pub(super) fn server_line(apart: Apart, asking: bool, version: &str) -> Option<String> {
    match (apart, asking) {
        (Apart::Not, _) => None,
        (_, true) => Some(tr!(SERVER_ASK).to_string()),
        (Apart::Older, false) => Some(tr!(SERVER_OLDER).to_string()),
        (Apart::Other, false) => Some(server_other(version)),
    }
}

/// What the two Quits do with the panes that run, in one line (b2275): `Quit (⌘Q) leaves 3 panes running; Quit and End All Panes (⌥⌘Q) ends them`. `quit` and `end` are the keys
/// that the window binds for the two commands as it shows them (`keymap::live::shown`), and a command with no key is said without its brackets. None where no pane runs.
pub(super) fn quit_line(panes: usize, quit: &str, end: &str) -> Option<String> {
    if panes == 0 {
        return None;
    }
    Some(if quit.is_empty() || end.is_empty() {
        tr_n!(panes, "Quit leaves {n} pane running; Quit and End All Panes ends it", "Quit leaves {n} panes running; Quit and End All Panes ends them")
    } else {
        tr_n!(
            panes,
            "Quit ({quit}) leaves {n} pane running; Quit and End All Panes ({end}) ends it",
            "Quit ({quit}) leaves {n} panes running; Quit and End All Panes ({end}) ends them",
            quit = quit,
            end = end
        )
    })
}

/// What the page knows of the versions.
pub(super) struct About {
    /// The version that runs: the one of this build.
    pub(super) installed: String,
    /// The newest version that the check found, when it is newer than the one that runs, and the address of the page that has it.
    pub(super) newer: Option<(String, String)>,
    /// The agents that the check found a newer version of, in the order of the Agents page (the page's own lines).
    pub(super) agents: Vec<AgentNewer>,
    /// The agents whose NEWEST version, as the check named it, is itself one that their card knows not to work, each with that version: an update would give the same fault back, so the page offers none
    /// and says so (`catalogue::update_mends`, `SettingsView::bad_newest`). It is told whether or not the agent is behind, for the one that runs may be that very version.
    pub(super) newest_bad: Vec<(crate::vendors::VendorId, String)>,
    /// Whether the path of the settings file was copied by the page's button since the page was opened: the button says `Copied` then. `read`
    /// starts it again, and the page is read whenever it is opened, so a page that is opened again says `Copy path` again.
    pub(super) path_copied: bool,
    /// The sentence that the last press of `Check now` came to (`update_check::now::said`), while the settings are open: it stands under the
    /// words of the row `Look for updates`. A press that is still out is `checking`.
    pub(super) checked: Option<String>,
    pub(super) checking: bool,
    /// When the last answer of the look came, in seconds since 1970 (`Record::answered`), read with the page; 0 where none has: the line `Last checked` is said only where it is known.
    pub(super) answered: u64,
    /// What the record and the folder say of the download of the newer version (`download::standing`), read with the page.
    pub(super) standing: Standing,
    /// What the release's signed list said of the file that stands whole (`Record::download_trust`): the line of a whole download says it. Read with the page, and again when the window tells that a download came.
    pub(super) trust: Trust,
    /// What the release's signed list says of the program that runs, as the record holds it (`update_check::official`): the row `Official build` says it. Read with the page.
    pub(super) official: official::Standing,
    /// What the window last told the page of the download (`SettingsView::update_standing`): a download that waits or goes is the window's own to say.
    /// It stands in place of `standing` while it is there, and the page keeps it when it is read again.
    pub(super) told: Option<Standing>,
    /// What the window last told the page of the updates of agents that it follows (`SettingsView::agent_updates`): a row that has one says its words
    /// in place of the versions (b918). The page keeps it when it is read again.
    pub(super) said: Vec<update_check::follow::Said>,
    /// What the window last told the page of what holds its panes (`SettingsView::set_server`): none until it is told, and the row `Server` says it does not know then. The page keeps it
    /// when it is read again.
    pub(super) server: Option<Holder>,
    /// How many panes the window last told the page that run (`SettingsView::set_panes_running`, b2275): the row `Server` says what the two Quits do with them while a server outlives the window.
    /// None until it is told. The page keeps it when it is read again.
    pub(super) panes: usize,
    /// Whether the row `Server` has asked "End all panes and quit Cursio?" and waits for the yes or the no. `read` starts it again, so a page that is opened again does not ask.
    pub(super) ending: bool,
    /// What the window said when the server did not end (`SettingsView::end_failed`): the row `Server` says it first, in its own words, until the next yes. None until the window says it. The page
    /// keeps it when it is read again, for the server is still there.
    pub(super) end_failed: Option<String>,
    /// The card `Server log` under the row `Server` (`about_server_log.rs`): closed whenever the page is read, and it reads nothing until `Show` is pressed. The page keeps what it holds
    /// when it is read again.
    pub(super) log: ServerLog,
}

impl About {
    /// What the file of the check says now. A switch that is off and a file that names no newer version give no newer one. A build that is told no
    /// repository has no newer Cursio to name (that half is the repository's), and still has the agents that the look found newer, in a run that a person's
    /// own window makes (`update_check::agents_half_runs`); a run of a test says nothing at all.
    pub(super) fn read(config: &Config) -> About {
        let installed = env!("CARGO_PKG_VERSION").to_string();
        let on = config.check_updates();
        let repo = if on { update_check::release_repo() } else { None };
        let none = |installed: String| About {
            installed,
            newer: None,
            agents: Vec::new(),
            newest_bad: Vec::new(),
            path_copied: false,
            checked: None,
            checking: false,
            answered: 0,
            standing: Standing::Nothing,
            trust: Trust::Unchecked,
            official: if on { official::Standing::Waiting } else { official::Standing::Off },
            told: None,
            said: Vec::new(),
            server: None,
            panes: 0,
            ending: false,
            end_failed: None,
            log: ServerLog::default(),
        };
        if !on || !update_check::agents_half_runs(repo.is_some(), update_check::own_run()) {
            return none(installed);
        }
        let record = Record::load(&Record::path());
        let newer = repo.as_deref().and_then(|repo| record.newer_than(&installed).map(|newest| (newest.to_string(), update_check::latest_url(repo))));
        let agents = AgentNewer::found_in(&record);
        let newest_bad = AgentNewer::newest_bad_in(&record);
        let standing = match Record::path().parent() {
            Some(root) if repo.is_some() => download::standing(&record, &installed, root),
            _ => Standing::Nothing,
        };
        let trust = Trust::from_word(&record.download_trust);
        let stamp = std::env::current_exe().ok().and_then(|exe| official::stamp(&installed, &exe));
        // A build that is told no repository (a build of the source) has no release to be checked against, as one that holds no key has none.
        let official = official::standing(&record, &installed, stamp.as_deref(), on, repo.is_some() && signed::this_build_key().is_some());
        About { installed, newer, agents, newest_bad, path_copied: false, checked: None, checking: false, answered: record.answered, standing, trust, official, told: None, said: Vec::new(), server: None, panes: 0, ending: false, end_failed: None, log: ServerLog::default() }
    }

    /// `Last checked 5m ago`: how long since the look last had an answer, from the file of the check; none where the file names none (a look that never ran, a switch that is off, a
    /// window of a test) or names a time that no clock reaches (a number that a damaged file holds). The Updates card of General and the row `Look for updates` of About both say it from
    /// here, so that there is one reading of the time and not two.
    pub(super) fn last_checked(&self, now: std::time::SystemTime) -> Option<String> {
        if self.answered == 0 {
            return None;
        }
        let then = std::time::UNIX_EPOCH.checked_add(std::time::Duration::from_secs(self.answered))?;
        Some(tr_f!("Last checked {ago}", ago = crate::elapsed::ago_at(now, then)))
    }

    /// `read` again, as a page that is opened again reads it: what the file says now, and what the page itself was told (the sentence of a
    /// press of `Check now`, and a press that is still out, what the window said of the updates it follows, and what holds its panes) kept.
    pub(super) fn read_again(&self, config: &Config) -> About {
        About {
            checked: self.checked.clone(),
            checking: self.checking,
            told: self.told.clone(),
            said: self.said.clone(),
            server: self.server.clone(),
            panes: self.panes,
            end_failed: self.end_failed.clone(),
            log: self.log.clone(),
            ..About::read(config)
        }
    }

    /// What is said of the download: the window's own word when it told one, else what the record and the folder say.
    pub(super) fn download(&self) -> &Standing {
        self.told.as_ref().unwrap_or(&self.standing)
    }

    /// The words under the title of the row `Server`: the line about the build (or the question, while the row asks) and under it what the two Quits do with the panes that run
    /// (b2275). The second is said only where a server outlives the window (`Holder::Server`: a window that runs its panes itself ends them with it, and has no Quit that leaves
    /// them) and never while the row asks, when the question is the one thing to read. `Quit` itself asks nothing; this line is all that is said of it.
    pub(super) fn server_words(&self) -> String {
        let build = server_line(server_row(self.server.as_ref(), crate::BUILD).apart, self.ending, version_word(&self.installed));
        let quits = match self.server {
            Some(Holder::Server(_)) if !self.ending => quit_line(self.panes, crate::keymap::live::shown("quit"), crate::keymap::live::shown("quit-and-end-sessions")),
            _ => None,
        };
        // A server that did not end when it was asked is said first, and not while the row asks again: the question is then the one thing to read.
        let failed = self.end_failed.clone().filter(|_| !self.ending);
        [failed, build, quits].into_iter().flatten().collect::<Vec<_>>().join("\n")
    }
}

impl SettingsView {
    /// The newer version and its page, while the switch is on (a switch that was just turned off takes the row at once).
    pub(super) fn about_newer(&self) -> Option<&(String, String)> {
        self.about.newer.as_ref().filter(|_| self.config.check_updates())
    }

    /// What the Agents page says under the row of this agent, while the switch is on: the agent is the row's by its name (as the page knows
    /// which of the first screen's agents a row is), never one of the person's own and never one that is not here (a record that the last
    /// look made may still name an agent that was taken off since).
    pub(super) fn agent_newer(&self, entry: &Entry, stand: Stand) -> Option<&AgentNewer> {
        if entry.own || stand == Stand::NotInstalled || !self.config.check_updates() {
            return None;
        }
        let vendor = crate::vendors::VendorId::from(super::agents_page::follows(entry)?);
        self.about.agents.iter().find(|one| one.vendor == vendor)
    }

    /// The newest version of this agent that the check named, when its card knows that one not to work either: then an update does not mend the version that runs, and the Agents page offers none and
    /// says so (`About::newest_bad`). None while the switch is off (a switch that was just turned off takes it away at once, as `about_newer`), for an agent of the person's own, and where nothing is known.
    pub(super) fn bad_newest(&self, entry: &Entry) -> Option<&str> {
        if entry.own || !self.config.check_updates() {
            return None;
        }
        let vendor = crate::vendors::VendorId::from(super::agents_page::follows(entry)?);
        self.about.newest_bad.iter().find(|(one, _)| *one == vendor).map(|(_, newest)| newest.as_str())
    }

    /// The rows of the page, in one card: the version that runs, what holds the panes, the line that points to the updates on General, the agents' own Update and the settings file.
    /// The card `Server log` and the card of links follow it.
    pub(super) fn about_items(&self, cx: &mut Context<Self>) -> Vec<Item> {
        let theme = self.theme;
        let version = named(
            div().text_size(px(13.0)).text_color(theme.text_dim).child(SharedString::from(self.about.installed.clone())),
            || "about-version".to_string(),
        );
        // The words under the title are the line that says how to update by hand, named for the tests and scripts that look for it (`Row::detail_name`).
        let mut items = vec![match self.row(tr!("Version"), tr!(UPDATE_BY_HAND), "about version build number cursio release which", version) {
            Item::Row(row) => Item::Row(Row { detail_name: Some("about-update-by-hand"), ..row }),
            other => other,
        }];
        items.push(self.server_item(cx));
        // The look for a newer Cursio, the download, the install and the channel are in the card that opens General now: one door, not two. This line says so and takes you there; a search
        // does not list it, the rows are found where they are.
        items.push(self.pointer(tr!(UPDATE_CARD), tr!(UPDATES_ON_GENERAL), "link-updates-on-general", tr!(OPEN_GENERAL), Page::General, cx));
        // Whether the program that runs is the one that the release published, in one line (`update_check/official.rs`).
        let (detail, word, tone) = official_says(self.about.official);
        let colour = match tone {
            Tone::Good => theme.ok,
            Tone::Bad => theme.danger,
            Tone::Plain => theme.text_dim,
        };
        let official = named(div().text_size(px(13.0)).text_color(colour).child(SharedString::from(word)), || "about-official".to_string());
        items.push(self.row(tr!("Official build"), detail, OFFICIAL_WORDS, official));
        // The path is not written on the page: it is the person's own folder (and a throwaway one in a script), so a picture of the page would
        // change with the machine. The button puts it on the clipboard.
        let copy = named(
            widgets::button("about-copy-settings-path", if self.about.path_copied { tr!("Copied") } else { tr!("Copy path") }, Kind::Secondary, theme)
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.copy_settings_path(cx))),
            || "about-copy-settings-path".to_string(),
        );
        items.push(self.row(tr!("Config file"), tr!(SETTINGS_FILE_DETAIL), SETTINGS_FILE_WORDS, copy));
        // The way out of the app is the last row of the card that says what the app is: Version, Server and the config file are the facts of this install, and this is what is done with all of it.
        items.push(self.leave_mac_row(cx));
        // The end of the server's log, in a card of its own under those rows; closed until it is asked for (`about_server_log.rs`).
        items.push(self.server_log_item(cx));
        // The card of the guide, the list of the settings, the way to tell what is wrong and the licenses (`about_links.rs`).
        items.extend(self.about_links_items(cx));
        items
    }

    /// The card that opens General (the page of Rex Beta opens with its app card): `Updates` with the version that runs in one word and `Check now`, the row of a newer version when the look found one,
    /// then the daily look, the download, the install (a PC's) and the channel. They were rows of About; what each does, what it is called to a script and what it writes are what they were, and About has
    /// one line that points here. They are rows of the page, so that a search lists each by its own title and the card has the page's own rhythm.
    pub(super) fn update_items(&self, cx: &mut Context<Self>) -> Vec<Item> {
        let theme = self.theme;
        // `Check now` asks the window and keeps its state in `About`, so the sentence that a press comes to stands under the title of the first row. The button is one box under two names: its own, and
        // `about-check-now`, which the scripts of the page that was its first home still press.
        let check = named(
            named(
                widgets::button("general-check-now", if self.about.checking { tr!(CHECKING_LABEL) } else { tr!(CHECK_LABEL) }, Kind::Secondary, theme)
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.check_now(cx))),
                || "general-check-now".to_string(),
            ),
            || "about-check-now".to_string(),
        );
        // The version that runs, in ONE word and with no build number: About keeps the whole line, and the build is the row `Server`'s.
        let version = named(
            div().text_size(px(13.0)).text_color(theme.text_dim).child(SharedString::from(version_word(&self.about.installed).to_string())),
            || "general-version".to_string(),
        );
        let control = div().flex().flex_none().items_center().gap(px(controls::MD)).child(version).child(check);
        let told = self.update_line().map(|line| (SharedString::from(line), theme.text_dim));
        let mut items = vec![match self.row_told(tr!(UPDATE_CARD), told, UPDATE_WORDS, control) {
            Item::Row(row) => Item::Row(Row { detail_name: Some("general-update-line"), ..row }),
            other => other,
        }];
        if let Some((newest, url)) = self.about_newer().cloned() {
            // Where the file is whole the main button shows it in Finder and the page of the release is the quieter one beside it; until then the
            // button is `Update`, which opens the page, as it always did.
            let standing = self.about.download().clone();
            let whole = standing.file().map(Path::to_path_buf);
            // The page has ONE filled button, its own act: `Update` until the file is whole, and then the file's `Show in Finder` (the arms are
            // written one to a line so that `settings_kit_rules::PRIMARY_SITES` counts both).
            let update_kind = match whole {
                Some(_) => Kind::Quiet,
                None => Kind::Primary,
            };
            let update = named(
                widgets::button("about-update", tr!("Update"), update_kind, theme)
                    .on_click(cx.listener(move |_, _: &ClickEvent, _, cx| crate::links::open(&url, cx))),
                || "about-update".to_string(),
            );
            let buttons = match whole {
                Some(path) => {
                    let show = named(
                        widgets::button("about-update-show", tr!(crate::os_words::file_words(tr_const!("Show in Finder"))), Kind::Primary, theme)
                            .on_click(cx.listener(move |_, _: &ClickEvent, _, _| crate::files::open(&path, crate::files::Open::Show))),
                        || "about-update-show".to_string(),
                    );
                    div().flex().flex_none().items_center().gap(px(controls::SM)).child(update).child(show)
                }
                None => div().flex().flex_none().items_center().gap(px(controls::SM)).child(update),
            };
            // In a narrow window the buttons of this row stand under its words in every state of the download (a second button that comes with the
            // file would otherwise push them there only then, and the words beside them would change their lines and the row its height).
            let control = buttons.when(self.rows_wrap.get() && self.config.downloads(), |buttons| buttons.min_w(px(NEWER_UNDER))).into_any_element();
            let told = Some((SharedString::from(self.newer_detail(&newest, &standing)), theme.text_dim));
            items.push(self.row_told(tr!("A newer version is out"), told, NEWER_WORDS, control));
        }
        // The daily look: the switch alone (`Check now` is on the first row of the card). The row is pressed anywhere to flip it, as a row of a switch is.
        let look = self.switch("update-check", self.config.check_updates(), Pick::CheckUpdates, cx);
        let flip = (&look as &dyn Any).downcast_ref::<Switched>().map(|switched| switched.flip.clone());
        let told = Some((SharedString::from(tr!(LOOK_DETAIL)), theme.text_dim));
        items.push(match self.row_told(tr!("Look for updates"), told, LOOK_WORDS, look) {
            Item::Row(row) => Item::Row(Row { flip, ..row }),
            other => other,
        });
        // The download is the look's own: where the look is off the switch is dimmed, says off, and takes no press (nothing is asked, so nothing is
        // downloaded); the file's word is kept for when the look is back.
        // The switch is known by two names for one box (`b904`): `update-download-switch`, which the tests and scripts of the page press, and
        // `about-download`, beside `about-check-now` and `about-channel` as the page's other controls are named.
        if self.config.check_updates() {
            let mut download = self.switch("update-download-switch", self.config.download_updates(), Pick::DownloadUpdates, cx);
            download.el = named(download.el, || "about-download".to_string());
            items.push(self.row(tr!("Download updates"), download_detail(), DOWNLOAD_WORDS, download));
        } else {
            let dim = named(
                named(div().opacity(0.45).child(Switch::new("update-download-dimmed").checked(false)), || "update-download-switch".to_string()),
                || "about-download".to_string(),
            );
            items.push(self.row(tr!("Download updates"), tr!(DOWNLOAD_OFF_DETAIL), DOWNLOAD_WORDS, dim));
        }
        // The update that goes by itself is for a build that can bring a new version in beside itself and start it (`workspace/update_window.rs`): a PC that runs from the folders of its setup, a Mac that runs from an
        // app it can replace. A page drawn as a Mac draws it in a test, or a Mac that runs from no app, has no row for it.
        if installs_itself() {
            let press = self.switch("settings-install-updates", self.config.install_updates, Pick::InstallUpdates, cx);
            items.push(self.row(tr!(INSTALL_TITLE), tr!(INSTALL_DETAIL), INSTALL_WORDS, press));
        }
        let channel = self.segments(
            "about-channel",
            &[(tr!("Stable"), crate::config::UpdateChannel::Stable), (tr!("Preview"), crate::config::UpdateChannel::Preview)],
            self.config.update_channel(),
            Pick::UpdateChannel,
            cx,
        );
        items.push(self.row(tr!("Update channel"), channel_detail(self.config.update_channel()), CHANNEL_WORDS, channel));
        items
    }

    /// The row `Server`, under the version: what holds this Mac's panes, as the builds of the server and of this window stand side by side. Where the window knows that the server is older
    /// than itself, or of another build (b2275), the row has ONE plain line under its title and a button that ends all panes; the button asks first, in the row, and nothing ends before the
    /// yes. Under that line, while panes run in a server that outlives the window, one more says what `Quit` and `Quit and End All Panes` do with them (`About::server_words`).
    fn server_item(&self, cx: &mut Context<Self>) -> Item {
        let theme = self.theme;
        let says = server_row(self.about.server.as_ref(), crate::BUILD);
        let value = named(div().text_size(px(13.0)).text_color(theme.text_dim).child(SharedString::from(says.value)), || "about-server".to_string());
        let words = self.about.server_words();
        let told = (!words.is_empty()).then(|| (SharedString::from(words), theme.text_dim));
        if says.apart == Apart::Not {
            // Nothing to offer: the builds at the right of the title, and under it what the two Quits do, where panes run.
            let quits = told.is_some().then_some("about-server-quit");
            return match self.row_told(tr!("Server"), told, SERVER_WORDS, value) {
                Item::Row(row) => Item::Row(Row { detail_name: quits, ..row }),
                other => other,
            };
        }
        let asking = self.about.ending;
        let buttons = if asking {
            let yes = named(
                controls::destructive_button("about-server-end-yes", tr!(SERVER_YES), true, theme)
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.end_the_panes(cx))),
                || "about-server-end-yes".to_string(),
            );
            let no = named(
                widgets::button("about-server-end-no", tr!(SERVER_NO), Kind::Quiet, theme).on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.keep_the_panes(cx))),
                || "about-server-end-no".to_string(),
            );
            div().flex().flex_none().items_center().gap(px(controls::SM)).child(yes).child(no)
        } else {
            let end = named(
                controls::destructive_button("about-server-end", tr!(SERVER_END), false, theme)
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.ask_to_end_the_panes(cx))),
                || "about-server-end".to_string(),
            );
            div().flex().flex_none().items_center().child(end)
        };
        // The builds over the button, right-aligned; in a narrow window the whole goes under the words (as the buttons of a newer version do), so that the row does not change its shape
        // when the question comes.
        let control = div()
            .flex()
            .flex_col()
            // It may be given less than its builds take (the row's own `max_w_full` is what it is given): the id of a build that was made from a tree with changes in it is eight characters
            // longer than a clean one's, and in the narrowest window the builds are drawn on two lines instead of standing out of the card.
            .flex_initial()
            .min_w_0()
            .items_end()
            .gap(px(controls::SM))
            .when(self.rows_wrap.get(), |control| control.min_w(px(NEWER_UNDER)))
            .child(value)
            .child(buttons);
        // The control is two lines high, and a row with words under its title gives its control one line of the title's height (the control would stand over the row above and over the
        // words), so this row grows with its control instead (`RowFit::Tall`, as `row_tall` makes it).
        let name = match (asking, says.apart) {
            (true, _) => "about-server-ask",
            (false, Apart::Older) => "about-server-older",
            (false, _) => "about-server-other",
        };
        match self.row_told(tr!("Server"), told, SERVER_WORDS, control) {
            Item::Row(row) => Item::Row(Row { fit: RowFit::Tall, detail_name: Some(name), ..row }),
            other => other,
        }
    }

    /// The line over the list of pages: a dot, `Server`, and at the right end the word that says how it stands (`server_status`). The dot is the colour of a state at rest, or the one of a state that
    /// wants a look (a server that is not of this build). None where the window was told nothing, and in the strip of a narrow window, which has no room for a line of its own. A line that wants a
    /// look says in a tooltip, where the person first meets it, where the panes are, that they are kept and what a new server costs (`SERVER_APART_TIP`), and it is a press that opens About, where the
    /// row `Server` says the same in full and has the button: a person who has just updated read the word and had nowhere to go from it. A line at rest is only a word and is no press.
    pub(super) fn server_status_line(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let (word, at_rest) = server_status(self.about.server.as_ref())?;
        let theme = self.theme;
        let dot = if at_rest { theme.done } else { theme.waiting };
        let line = div()
            .id("server-status-line")
            .w_full()
            .h(px(controls::ICON_BUTTON))
            .flex_none()
            .px(px(controls::MD))
            .flex()
            .items_center()
            .gap(px(controls::SM))
            .text_size(px(12.0))
            .text_color(theme.text_dim)
            .child(widgets::dot(dot, controls::card_kit::DOT))
            .child(div().flex_1().min_w_0().truncate().child(tr!("Server")))
            .child(div().flex_none().text_color(theme.text_faint).child(word))
            .when(!at_rest, |line| {
                // The corner and the hover are a page row's, so that the line that opens a page is lit as the rows under it are.
                line.shaped(Form::of_height(controls::ICON_BUTTON))
                    .cursor_pointer()
                    .eased_hover_press_tone(&theme, crate::design::Tone::Panel)
                    .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                        this.go(Page::About, window, cx);
                        window.focus(&this.focus, cx);
                    }))
                    .tooltip(widgets::tip(tr!(SERVER_APART_TIP), Some(tr!(SERVER_APART_HINT)), None, theme))
            });
        Some(named(line, || "settings-server-status".to_string()).into_any_element())
    }

    /// The window tells the page what holds its panes (`Session::holder`): the row `Server` says it, and where the server is older than the window, or of another build, it says that and has its button.
    pub fn set_server(&mut self, holder: Holder, cx: &mut Context<Self>) {
        self.about.server = Some(holder);
        cx.notify();
    }

    /// The window tells the page how many of its panes run (`Workspace::panes_running`, b2275): where a server outlives the window the row `Server` says that `Quit` leaves them and what
    /// `Quit and End All Panes` does. A count that is told again replaces the one before; the page is told when it opens, as it is told what holds the panes.
    pub fn set_panes_running(&mut self, panes: usize, cx: &mut Context<Self>) {
        self.about.panes = panes;
        cx.notify();
    }

    /// `End all panes and restart server` was pressed: the row asks first, where it stands, and ends nothing.
    fn ask_to_end_the_panes(&mut self, cx: &mut Context<Self>) {
        self.about.ending = true;
        cx.notify();
    }

    /// The window tells the page that the server did not end when it was asked (`Shell::quit_and_end`): the row `Server` says it first, with the words that the window said. `None` takes the line away.
    pub fn end_failed(&mut self, words: Option<String>, cx: &mut Context<Self>) {
        self.about.end_failed = words;
        self.about.ending = false;
        cx.notify();
    }

    /// `No`: the question goes away and nothing is ended.
    fn keep_the_panes(&mut self, cx: &mut Context<Self>) {
        self.about.ending = false;
        cx.notify();
    }

    /// `Yes`: the window is asked to do what `Quit and End All Panes` does (`SettingsEvent::QuitAndEnd`), the one way that ends the server and its panes.
    fn end_the_panes(&mut self, cx: &mut Context<Self>) {
        self.about.ending = false;
        // The new try says its own words if it fails again.
        self.about.end_failed = None;
        cx.emit(SettingsEvent::QuitAndEnd);
        cx.notify();
    }

    /// What the first row of the card that opens General says under its title: the sentence of the press that was made while the settings are open, else when the look last had an answer. A newer
    /// version has the row under it, so this line does not say it twice. None where neither is known.
    pub(super) fn update_line(&self) -> Option<String> {
        if let Some(sentence) = &self.about.checked {
            return Some(sentence.clone());
        }
        self.about.last_checked(std::time::SystemTime::now())
    }

    /// `Check now` was pressed: the button says it is looking, and the window asks (`SettingsEvent::CheckForUpdates`). Its sentence comes back
    /// through `update_checked`.
    pub(super) fn check_now(&mut self, cx: &mut Context<Self>) {
        self.about.checking = true;
        cx.emit(SettingsEvent::CheckForUpdates);
        cx.notify();
    }

    /// The look that `Check now` (or the palette, or the menu) asked for ended in this sentence: the page shows it under the words of its row,
    /// and tells what the file says now (a newer version that the look found has its row at once).
    pub fn update_checked(&mut self, sentence: String, cx: &mut Context<Self>) {
        self.about = About { checked: Some(sentence), checking: false, ..self.about.read_again(&self.config) };
        cx.notify();
    }

    /// The window tells what the download stands at (waiting for an agent to rest, going, whole, failed): the row of a newer version says it.
    pub fn update_standing(&mut self, standing: Standing, cx: &mut Context<Self>) {
        // A file that came whole has the word of its signature in the file of the check, which the window wrote just before it told this.
        if matches!(standing, Standing::Whole(_)) {
            self.about.trust = About::read(&self.config).trust;
        }
        self.about.told = Some(standing);
        cx.notify();
    }

    /// The window tells what the updates of agents that it follows say now (b918): a row that has one says its words in place of the versions, the
    /// words of the notice's list, and has its `Update` only where the list has one.
    pub fn agent_updates(&mut self, said: Vec<update_check::follow::Said>, cx: &mut Context<Self>) {
        self.about.said = said;
        cx.notify();
    }

    /// What the window says of the update of the agent that this row is, when it follows one. It does not wait for the check to name a newer version:
    /// an update that took leaves the agent on the newest, and its row still says what it did.
    pub(super) fn agent_said(&self, entry: &Entry) -> Option<&update_check::follow::Said> {
        if entry.own {
            return None;
        }
        let key = crate::vendors::VendorId::from(super::agents_page::follows(entry)?).spec().key;
        self.about.said.iter().find(|said| said.key == key)
    }

    /// What the row of a newer version says under its title: the versions, and under them what the download stands at, when it stands at anything.
    pub(super) fn newer_detail(&self, newest: &str, standing: &Standing) -> String {
        let versions = format!("{} \u{2192} {newest}", self.about.installed);
        match standing.sentence_with(self.about.trust) {
            Some(line) => format!("{versions}\n{line}"),
            None => versions,
        }
    }

    /// The path of the settings file (`config::config_path`) is put on the clipboard, the same line that the palette's `Copy settings path` copies.
    pub(super) fn copy_settings_path(&mut self, cx: &mut Context<Self>) {
        cx.write_to_clipboard(ClipboardItem::new_string(crate::config::config_path_text()));
        self.about.path_copied = true;
        cx.notify();
    }

    /// What a search looks through in the card that opens General: the same rows as `update_items`, without building a control.
    pub(super) fn update_searchable(&self) -> Vec<(&'static str, String, &'static str, Option<&'static str>)> {
        let mut entries = vec![(tr!(UPDATE_CARD), self.update_line().unwrap_or_default(), UPDATE_WORDS, None)];
        if let Some((newest, _)) = self.about_newer() {
            entries.push((tr!("A newer version is out"), self.newer_detail(newest, self.about.download()), NEWER_WORDS, None));
        }
        entries.push((tr!("Look for updates"), tr!(LOOK_DETAIL).to_string(), LOOK_WORDS, None));
        let download = if self.config.check_updates() { download_detail() } else { tr!(DOWNLOAD_OFF_DETAIL) };
        entries.push((tr!("Download updates"), download.to_string(), DOWNLOAD_WORDS, None));
        if installs_itself() {
            entries.push((tr!(INSTALL_TITLE), tr!(INSTALL_DETAIL).to_string(), INSTALL_WORDS, None));
        }
        entries.push((tr!("Update channel"), channel_detail(self.config.update_channel()).to_string(), CHANNEL_WORDS, None));
        entries
    }

    /// What a search looks through on the page: the same rows, without building a control. The line that points to General is no setting and is not listed.
    pub(super) fn about_searchable(&self) -> Vec<(&'static str, String, &'static str, Option<&'static str>)> {
        let mut entries = vec![(tr!("Version"), tr!(UPDATE_BY_HAND).to_string(), "about version build number cursio release which", None)];
        entries.push((tr!("Server"), self.about.server_words(), SERVER_WORDS, None));
        entries.push((tr!("Official build"), official_says(self.about.official).0.to_string(), OFFICIAL_WORDS, None));
        entries.push((tr!("Config file"), tr!(SETTINGS_FILE_DETAIL).to_string(), SETTINGS_FILE_WORDS, None));
        entries.push((tr!(leave::MAC_TITLE), tr!(leave::MAC_ABOUT).to_string(), leave::MAC_WORDS, None));
        // A card is listed by its title alone, as the page's items list it (`searchable`).
        entries.push((tr!(about_server_log::SERVER_LOG_TITLE), String::new(), about_server_log::SERVER_LOG_WORDS, None));
        entries.extend(SettingsView::about_links_searchable());
        entries
    }
}
