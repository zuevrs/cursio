//! The About page of the settings: which version of Cursio runs and which build, whether it is the one that the release published, and the way to the guide, the feedback page and the licenses. It is
//! the last page of the list and is short on purpose: at most six rows, and behind `Advanced` the list of the settings and the way to take Cursio off this Mac. What can be brought up to date is the page
//! `Updates` (`updates_page.rs`); the settings file, the logs and the resets are `Diagnostics`. What the page says of a newer version is what the window's check found and kept in `update.json`
//! (`update_check.rs`); the page reads that file when the window opens and when General, About, Agents or Updates is opened, and never while it is drawn. The Agents page is told what that file says of
//! the agents the same way (`About::agents`). What the window's session says of the server that holds the panes is in memory and is read as the page is drawn (`About::read_server_again`): a wait for a
//! server that said nothing runs out while the page is open, and one timer draws the page again when it does (`SettingsView::watch_the_server_wait`).

use super::*;
use super::about_server_log::ServerLog;
use crate::catalogue::Entry;
use crate::remote::Build;
use crate::session::{Holder, Turn};
use crate::update_check::download::{self, Standing};
use crate::update_check::give::Give;
use crate::update_check::official::{self, Verdict};
use crate::update_check::signed::{self, Trust};
use crate::update_check::{self, Record};
use crate::welcome::stand::Stand;
use crate::workspace::update_told::Told;
use gpui_kit::ClipboardItem;
use std::time::Duration;

/// What the row `Update automatically` says under its title while its step is `Look for updates`: what is asked, of whom and when (once a day at the start, and when a person presses `Check now`). The
/// Welcome says the same in a line of its own.
pub(super) const LOOK_DETAIL: &str =
    tr_const!("Asks GitHub, npm and your agents' download pages once a day");

/// The one quiet line under the version, always there (`fix293_update_by_hand`, his A679: he did not know how to update by hand while no newer version is offered).
/// What Cursio shows of a newer version comes from a page it may not be allowed to read (a repository that is not open answers 404, `update_check.rs`), and then
/// there is no mark, no card and no download, so the line does not wait for one. The steps are in `docs/INSTALL.md`, section 7, `By hand`; a Mac drags the dmg
/// onto the old app, and a PC unpacks the zip over the old folder where the card of the new version does not come or its download was refused (the card does the steps
/// otherwise, `workspace/update_window.rs`).
#[cfg(not(windows))]
pub(super) const UPDATE_BY_HAND: &str = tr_const!("Update by hand: drag the new Cursio onto the old");
#[cfg(windows)]
pub(super) const UPDATE_BY_HAND: &str = tr_const!("Update by hand: unpack the new zip over the old");

/// The row `Official build`: whether the program that runs is the one that the release published, by its checksum against the release's signed list (`update_check/official.rs`). The words under the
/// title say what was found and why, and the word at the end of the row (`Verified`, `Not verified`, `Not checked`) says it at a glance.
const OFFICIAL_VERIFIED: &str = tr_const!("Matches the release's signed list");
const OFFICIAL_DIFFERENT: &str = tr_const!("Does not match the release's signed list");
const OFFICIAL_REFUSED: &str = tr_const!("The release's signature is not valid");
const OFFICIAL_UNSIGNED: &str = tr_const!("This release is not signed");
const OFFICIAL_NOT_COVERED: &str = tr_const!("The signed list does not name this program");
const OFFICIAL_NO_KEY: &str = tr_const!("This build has no release key");
const OFFICIAL_OFF: &str = tr_const!("Needs update checks, which are off");
const OFFICIAL_NOT_NEWEST: &str = tr_const!("Only the newest release is checked");
const OFFICIAL_WAITING: &str = tr_const!("Checked after the next look for updates");
const OFFICIAL_TROUBLE: &str = tr_const!("The release's list could not be fetched; Cursio asks again tomorrow");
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

/// What the row `Update automatically` says while its step is `Download updates`: that a newer Cursio is fetched and checked, and what an `Update` does with it. A build that cannot put a new version in place of itself says that Cursio never
/// replaces itself; on a PC the card of the new version opens the file beside the build that runs, and Cursio restarts by itself only through `install_updates` (`workspace/update_window.rs`). One line.
#[cfg(not(windows))]
pub(super) const DOWNLOAD_DETAIL: &str = tr_const!("Fetches and checks a newer Cursio; Cursio never installs or replaces itself");
#[cfg(windows)]
pub(super) const DOWNLOAD_DETAIL: &str = tr_const!("Fetches and checks a newer Cursio; Update opens it beside this version");
/// The same for a Mac that can put the new Cursio in place of itself (`mac_install`): an app that this person can write to, on the disk of Cursio's own folder.
#[cfg(not(windows))]
pub(super) const DOWNLOAD_DETAIL_MAC: &str = tr_const!("Fetches and checks a newer Cursio; Update puts it in place of this one");
#[cfg(not(windows))]
pub(super) const DOWNLOAD_WORDS: &str =
    "download updates newer version dmg background checksum sha256 file finder installer install automatic keep folder show in finder";
#[cfg(windows)]
pub(super) const DOWNLOAD_WORDS: &str =
    "download updates newer version zip background checksum sha256 file finder explorer installer install automatic keep folder show in finder restart card";

/// Whether this build brings a new version in beside itself and starts it, as the page draws it: a page drawn as Windows draws it, or a Mac whose app can be replaced from where it stands
/// (`mac_install::here`, none in a test: a test binary is no app). Only such a build has the last step of the row `Update automatically`, `Install updates` (b3517): the update that was downloaded and
/// checked goes on by itself, when the window cannot be seen and nothing runs (`workspace/update_window.rs`, `Auto`).
pub(super) fn installs_itself() -> bool {
    super::mac_only::windows_here() || crate::mac_install::here().app().is_some()
}

/// What the row `Update automatically` says at its step `Download updates` for this build.
pub(super) fn download_detail() -> &'static str {
    #[cfg(not(windows))]
    if crate::mac_install::here().app().is_some() {
        return tr!(DOWNLOAD_DETAIL_MAC);
    }
    tr!(DOWNLOAD_DETAIL)
}
/// What the row says under its title while its step is `Install updates`: that it is on unless the person turns it off, and when a start waits (the window cannot be seen, nothing runs or asks, the person
/// has been away a few minutes: `workspace/update_window.rs`, `Busy`).
pub(super) const INSTALL_DETAIL: &str = tr_const!("When you are away and nothing runs; a version that ends the panes asks first");
pub(super) const INSTALL_WORDS: &str =
    "install updates automatically automatic update restart relaunch new version download background hidden minimized visible window panes keep running card windows setup";

/// What the row `Update channel` says under its title: the line of the channel that is chosen, and not of both (Rex Beta's row does the same). No preview exists today, and its line says so.
pub(super) const CHANNEL_STABLE: &str = tr_const!("The newest release, without pre-releases");
pub(super) const CHANNEL_PREVIEW: &str = tr_const!("Pre-releases too; none exists today");
pub(crate) fn channel_detail(channel: crate::config::UpdateChannel) -> &'static str {
    match channel {
        crate::config::UpdateChannel::Stable => tr!(CHANNEL_STABLE),
        crate::config::UpdateChannel::Preview => tr!(CHANNEL_PREVIEW),
    }
}
pub(super) const CHANNEL_WORDS: &str = "update channel stable preview pre-release prerelease beta alpha release feed versions newest releases";

/// What a search for the row `Update automatically` is matched against besides what it says (its step `Look for updates`); `Check now` is found by the same words.
pub(super) const LOOK_WORDS: &str =
    "update updates check look now github npm agents agent release version versions newest newer once a day start automatic network ask off on switch";

/// What finds the first row of the page `Updates`, `Last checked` with `Check now`, besides its title. `Check for updates` is the name of a command of the Keyboard page, so a setting never takes it as its
/// own title (`one_place.rs`).
pub(super) const UPDATE_WORDS: &str = "check for updates update updates now last checked newer version look github release latest up to date software";

/// The fold of the page, and the names and words of its first rows. `Official build` is the name of the row that says whether the program is the release's (`OFFICIAL_WORDS`).
pub(super) const MORE_ID: &str = "about-more";
/// The two cards of the page, each under a small title, and the title of the fold that holds the way out of the app.
const BUILD_GROUP: &str = tr_const!("Build");
const HELP_GROUP: &str = tr_const!("Help");
const REMOVE_FOLD: &str = tr_const!("Remove Cursio");
const VERSION_NAME: &str = tr_const!("Version");
const VERSION_WORDS: &str = "about version number cursio release which copy build id commit revision hash which exact";
const OFFICIAL_NAME: &str = tr_const!("Official build");
/// The row that says how the session server stands (`about_server_row`), where the window was told what holds its panes. Its words are the ones of the row of the page `Updates`, where the server's own
/// row is.
const SERVER_ABOUT_NAME: &str = tr_const!("Server");

/// The version that runs, as ONE word: what comes before the first space, so that a version that is ever written with its build after it (`0.1.0 (4c2f9a1)`) is said without it. About keeps the
/// whole line.
pub(super) fn version_word(version: &str) -> &str {
    version.split_whitespace().next().unwrap_or(version)
}

/// The button of the row `Look for updates`, and what it says while its press is out.
pub(super) const CHECK_LABEL: &str = tr_const!("Check now");
pub(super) const CHECKING_LABEL: &str = tr_const!("Checking\u{2026}");

/// What the row `Session server` of the page `Updates` says, offers and asks (`build281_about_server_row`, b2275). An update leaves the session server and its panes running, and a new window meets the
/// server of the build before it (`docs/INSTALL.md`, section 7): the window asks that server to turn into its own build in place, with every pane running, and the row says that it is doing so
/// (`SERVER_TURNING`), that it did (`SERVER_TURNED`) or why it would not (`server_not_turned`), and has no button while it is doing so. Where the window KNOWS that the server is not of its own build
/// and cannot turn (a server from before the turn in place says nothing of it) the row says so in one plain line (`SERVER_OLDER` for a server that names no build, `server_other` for one of another
/// build) and has `SERVER_END`: one end and one start of the server, the last that an update will ask. The press asks first, in the row (`end_question`, then `SERVER_YES` or `SERVER_NO`), and ends
/// nothing until the yes. The question names what the yes ends (the sessions, and how many of them work, counted as the question opens) and what comes after: where the window can open Cursio again it
/// does (`opens_again`, and the button says `restart`), and where it cannot the question says that the person does and the button says `quit`. The yes is the answer: the window does what `Quit and End All
/// Panes` does (`SettingsEvent::EndAndOpenAgain`) and asks nothing more, and the row says `SERVER_ENDING` with no button until the window goes or the end did not take. What the two Quits do
/// with panes that run is said in Diagnostics (`quit_line`); nothing is asked at `Quit`. The row `Server` of About says how the server stands in one word and, where it is not of this build, has
/// `Open`, which comes to this row (`about_server_row`): a person who has just updated reads the word where the page says what runs, and has somewhere to go from it.
pub(super) const SERVER_TURNING: &str = tr_const!("Updating the server to this version");
pub(super) const SERVER_TURNED: &str = tr_const!("The server was updated to this version");
pub(super) const SERVER_OLDER: &str = tr_const!("This server is older than the window");
pub(super) const SERVER_END: &str = tr_const!("End all panes and restart server");
/// The button where the window cannot open Cursio again once the panes ended: it quits, and the question says that the person opens Cursio.
pub(super) const SERVER_END_QUIT: &str = tr_const!("End all panes and quit");
pub(super) const SERVER_YES: &str = tr_const!("Yes, end all panes");
pub(super) const SERVER_NO: &str = tr_const!("No");
/// What the row says after the yes, while the window ends the panes (nothing else is on the row until the window goes or the end did not take): what is happening, with no button to press twice.
pub(super) const SERVER_ENDING: &str = tr_const!("Ending the panes\u{2026}");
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
    /// What can be given to the copy that runs (`update_check::give::can_give`): `Update` where a line of its card reaches it, and the Terminal's where none does or where the line needed the person.
    pub(super) give: Give,
}

impl AgentNewer {
    /// The card's own way across to a newer MAJOR line where this is such a jump (`Newer::major`): the page says what the agent says that the line does and its button is `Open in Terminal`,
    /// which types that line and never runs it.
    pub(super) fn major(&self) -> Option<crate::vendors::update_feed::Major> {
        update_check::agents::jump_of(self.vendor, &self.installed, &self.newest)
    }

    /// The quiet line after the name: `2.1.9 is out, you have 2.1.2`.
    pub(super) fn sentence(&self) -> String {
        // A copy whose version could not be read has no `you have` to say.
        if version_word(&self.installed).is_empty() {
            return self.and_the_jump(tr_f!("{version} is out", version = self.newest));
        }
        self.and_the_jump(tr_f!("{} is out, you have {}", self.newest, self.installed))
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

    /// The agents of `record` that are behind and whose update line left them where they were (`update_check::agents::stuck`), each with the version that runs.
    pub(super) fn stuck_in(record: &Record) -> Vec<(crate::vendors::VendorId, String)> {
        update_check::agents::stuck(record).into_iter().map(|found| (found.vendor, found.installed)).collect()
    }

    /// The agents of `record` that are out of reach of a newer version that is out: the way that their copy came by is known to have no newer one than it has (`Give::Quiet`), each with the words that say
    /// where it stands (`Homebrew has 1.2.3; 1.2.4 is out`). The page says them in the place of an `Update` that would change nothing.
    pub(super) fn held_in(record: &Record) -> Vec<(crate::vendors::VendorId, String)> {
        update_check::agents::held(record).into_iter().filter_map(|found| found.give.words().map(|words| (found.vendor, words))).collect()
    }

    /// The agents of `record` that the look found a newer version of, in the order of the Agents page, each with the line that its card updates it by (none: it is told and
    /// has no button). `About::read` takes them from the file of the check, and a test takes them from a record that a look of its own made.
    pub(super) fn found_in(record: &Record) -> Vec<AgentNewer> {
        update_check::agents::newer(record)
            .into_iter()
            .map(|found| {
                let major = found.major();
                AgentNewer { vendor: found.vendor, installed: found.installed, newest: found.newest, line: major.map(|major| major.line).or(found.vendor.spec().update_line), give: found.give }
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

/// What the row `Server` of About says of the server: one word, and whether the state is one at rest. It is read from the same place as the row of the page `Updates` (`server_row`), so the two never
/// disagree, and it is none where the window was told nothing: a row says what is known and never guesses. Where the panes run in the window itself there is no other server to speak of, and the word is
/// `This window`. A server that is not of this build is said in the word of what a person sees after an update, a version: `Another version`, never the id of a build, and never older or newer where
/// the window cannot know which (`server_row`).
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

/// The one line for a server of another build that cannot turn into this one by itself (one that started before that was possible says nothing of it, so it is what a person meets right after the update
/// that brings it, `docs/INSTALL.md`, section 7): that the panes keep running in the server that another build started, that it cannot update itself, and what brings a server of this version: ending
/// all panes and opening Cursio again, after which updates keep the panes. The ids of two builds have no order, so it says another build started the server and never which of the two is newer; the
/// version of this window is the row of Cursio above it on the page `Updates`.
pub(super) fn server_other() -> String {
    tr!("The server is of another build and cannot update itself; one restart fixes that").to_string()
}

/// What the row says of a server that turns into this build in place, or did, or would not (`Session::turn`): where it has something to say, and none where the row has nothing to add to the plain
/// facts (a server of this build that never turned, or one that cannot, which `server_line` words). `turns` is whether the server says that it can turn.
pub(super) fn server_turn_line(apart: Apart, turn: &Turn, turns: bool) -> Option<String> {
    match (apart, turn) {
        (Apart::Not, Turn::Done) => Some(tr!(SERVER_TURNED).to_string()),
        (Apart::Not, _) => None,
        (_, Turn::Refused(why)) => Some(server_not_turned(why)),
        (_, Turn::Rest | Turn::Turning) if turns => Some(tr!(SERVER_TURNING).to_string()),
        _ => None,
    }
}

/// What the row says when the server would not turn into this build: its own words of why, in one line, and that the panes run on.
pub(super) fn server_not_turned(why: &str) -> String {
    tr_f!("The server could not update itself: {why}", why = why.trim().trim_end_matches('.'))
}

/// The words under the title of the row `Session server` about its build: the one line that says the server is older or of another build; none where there is nothing to say. The question and what
/// is said while the panes end are the row's own (`SettingsView::server_hint`).
pub(super) fn server_line(apart: Apart) -> Option<String> {
    match apart {
        Apart::Not => None,
        Apart::Older => Some(tr!(SERVER_OLDER).to_string()),
        Apart::Other => Some(server_other()),
    }
}

/// What ending all panes would end, as the window counts it at the moment the question of the row `Session server` opens (`Workspace::at_stake_in_ending`): the same count that `Quit and End All Panes`
/// asks about at its own doors, so the two questions never name different things.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AtStake {
    /// The sessions that hold something that ending them would stop.
    pub sessions: usize,
    /// How many of them have an agent working.
    pub working: usize,
    /// Whether a program runs in the shell of the quick terminal, which ends with the app.
    pub panel_program: bool,
}

/// Where the page reads what ending the panes would end, each time the question opens (`SettingsView::count_what_ends`).
pub(super) type StakeRead = Rc<dyn Fn(&gpui_kit::App) -> AtStake>;

/// How the row `Session server` stands with ending the panes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum End {
    /// Nothing is asked.
    #[default]
    Rest,
    /// The row asks and waits for the yes or the no. What the question names was counted as it opened and stays what it said for as long as it is open, so the yes answers the question that was read.
    Asking(AtStake),
    /// The yes was pressed and the window is ending the panes: the row says so and has no button until the window goes or the end did not take (`SettingsView::end_failed`).
    Going,
}

/// What the row `Session server` asks while it waits for the yes: what would end, as it was counted when the question opened (the sessions, how many of them work, and a program of the quick terminal), and
/// what comes after the end: where the window opens Cursio again by itself (`opens_again`) the question says that, and where it cannot it says that the person opens Cursio. The yes is the answer to this
/// question alone, and the window asks nothing more after it.
pub(super) fn end_question(stake: &AtStake, opens_again: bool) -> String {
    let AtStake { sessions: n, working: w, panel_program } = *stake;
    let head = match (opens_again, n, w) {
        (true, 0, _) => tr!("End all panes and restart Cursio?").to_string(),
        (false, 0, _) => tr!("End all panes and quit?").to_string(),
        (true, _, 0) => tr_n!(n, "End {n} session and restart Cursio?", "End {n} sessions and restart Cursio?"),
        (false, _, 0) => tr_n!(n, "End {n} session and quit?", "End {n} sessions and quit?"),
        (true, _, _) if w >= n => tr_n!(n, "End {n} working session and restart Cursio?", "End {n} working sessions and restart Cursio?"),
        (false, _, _) if w >= n => tr_n!(n, "End {n} working session and quit?", "End {n} working sessions and quit?"),
        (true, _, _) => tr_n!(
            n,
            "End {n} session, {working} of them working, and restart Cursio?",
            "End {n} sessions, {working} of them working, and restart Cursio?",
            working = w
        ),
        (false, _, _) => tr_n!(
            n,
            "End {n} session, {working} of them working, and quit?",
            "End {n} sessions, {working} of them working, and quit?",
            working = w
        ),
    };
    let panel = panel_program.then(|| tr!("A program in the quick terminal ends too."));
    let tail = if opens_again { tr!("Cursio opens again with a new server.") } else { tr!("Open Cursio again for a new server.") };
    [Some(head.as_str()), panel, Some(tail)].into_iter().flatten().collect::<Vec<_>>().join(" ")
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

/// What the page reads of the server that holds the window's panes, whenever it is asked (`Workspace::server_reader`): what holds them, how that server stands with turning into this build in place, whether
/// it says that it can, and what is left of the wait for a server that said nothing (none where nothing is waited for).
pub(super) type ServerRead = Rc<dyn Fn() -> (Holder, Turn, bool, Option<Duration>)>;

/// What the page knows of the versions.
pub(super) struct About {
    /// The version that runs: the one of this build.
    pub(super) installed: String,
    /// The newest version that the check found, when it is newer than the one that runs, and the address of the page that has it.
    pub(super) newer: Option<(String, String)>,
    /// The agents that the check found a newer version of, in the order of the Agents page (the page's own lines).
    pub(super) agents: Vec<AgentNewer>,
    /// What the last look found of every agent it looked at, behind or not (`Record::agents`): the page `Updates` lists an agent that is on the newest too, with the version that runs.
    pub(super) looks: Vec<update_check::agents::AgentLook>,
    /// The agents whose NEWEST version, as the check named it, is itself one that their card knows not to work, each with that version: an update would give the same fault back, so the page offers none
    /// and says so (`catalogue::update_mends`, `SettingsView::bad_newest`). It is told whether or not the agent is behind, for the one that runs may be that very version.
    pub(super) newest_bad: Vec<(crate::vendors::VendorId, String)>,
    /// The agents that are behind and whose update line ran to its end and left them where they were (`update_check::agents::stuck`), each with the version that runs: the page does not offer the same
    /// press again, it says so and sends the person to a Terminal. The window tells the page this too (`SettingsView::agent_versions`), so that the page is as true as the window is.
    pub(super) stuck: Vec<(crate::vendors::VendorId, String)>,
    /// The agents that are behind and that nothing the page could press brings the newest to: the way their copy came by is known to have no newer version than it has, each with the words that say so
    /// (`update_check::give::Give::words`). The page says them in the place of an `Update` that would change nothing.
    pub(super) held: Vec<(crate::vendors::VendorId, String)>,
    /// Whether the path of the settings file was copied by the page's button since the page was opened: the button says `Copied` then. `read`
    /// starts it again, and the page is read whenever it is opened, so a page that is opened again says `Copy path` again.
    pub(super) path_copied: bool,
    /// The same for `Copy version` on the row `Version`.
    pub(super) version_copied: bool,
    /// The row and the words of the last `Copy details` on a row of the Updates page that failed: that button says `Copied` while the words it would copy are these words, and offers the copy again
    /// where the fault reads another way. Kept when the page is read again, for what is copied stays on the clipboard.
    pub(super) details_copied: Option<(String, String)>,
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
    /// What the window last told the page of the server turning into this build in place (`SettingsView::set_server_turn`), and whether the server says that it can. The page keeps both when it is read again.
    pub(super) turn: Turn,
    pub(super) turns: bool,
    /// How many panes the window last told the page that run (`SettingsView::set_panes_running`, b2275): the row `Server` says what the two Quits do with them while a server outlives the window.
    /// None until it is told. The page keeps it when it is read again.
    pub(super) panes: usize,
    /// How the row `Session server` stands with ending the panes: at rest, asking and waiting for the yes or the no (`read` starts it again, so a page that is opened again does not ask), or ending after the yes.
    pub(super) end: End,
    /// Where the page counts what ending the panes would end, each time the question opens (`SettingsView::count_what_ends`): a count that the window told once would be old by the time it is asked. None where
    /// the window counts nothing (a page that was only told): the question is then asked without a count. The page keeps it when it is read again.
    pub(super) counts: Option<StakeRead>,
    /// Whether the window can open Cursio again once the panes ended (`SettingsView::set_opens_again`): the row says `restart` and the question says that Cursio opens again where it can, and says that the person
    /// opens it again where it cannot. The page keeps it when it is read again.
    pub(super) opens_again: bool,
    /// What the window said when the server did not end (`SettingsView::end_failed`): the row `Server` says it first, in its own words, until the next yes. None until the window says it. The page
    /// keeps it when it is read again, for the server is still there.
    pub(super) end_failed: Option<String>,
    /// The card `Server log` under the row `Server` (`about_server_log.rs`): closed whenever the page is read, and it reads nothing until `Show` is pressed. The page keeps what it holds
    /// when it is read again.
    pub(super) log: ServerLog,
    /// What the window last told the page of the update that it brings in beside itself (`SettingsView::update_inside`): the stage of it and whether a start by itself waits, so that the row of Cursio says
    /// what the card of the window says and carries `Restart` and `Later` where the new build is in place. The page keeps it when it is read again.
    pub(super) inside: Told,
    /// Where the page reads `server`, `turn` and `turns` again each time it is drawn (`SettingsView::follow_server`). A server that was asked to turn and said nothing is waited for a while and no longer, and
    /// what a window told the page once would say `turning` for as long as the window lives. None where nothing follows the server (a page that was only told). The page keeps it when it is read again.
    pub(super) follows: Option<ServerRead>,
    /// The one timer that draws the page again when the wait for a server that said nothing runs out (`SettingsView::watch_the_server_wait`): there while a wait is on, and let go when it ends. A page that
    /// is read again has none, and the next draw starts it where it is needed.
    pub(super) wait_timer: Option<Task<()>>,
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
            looks: Vec::new(),
            newest_bad: Vec::new(),
            stuck: Vec::new(),
            held: Vec::new(),
            path_copied: false,
            version_copied: false,
            details_copied: None,
            checked: None,
            checking: false,
            answered: 0,
            standing: Standing::Nothing,
            trust: Trust::Unchecked,
            official: if on { official::Standing::Waiting } else { official::Standing::Off },
            told: None,
            said: Vec::new(),
            server: None,
            turn: Turn::Rest,
            turns: false,
            panes: 0,
            end: End::Rest,
            counts: None,
            opens_again: false,
            end_failed: None,
            log: ServerLog::default(),
            inside: Told::default(),
            follows: None,
            wait_timer: None,
        };
        if !on || !update_check::agents_half_runs(repo.is_some(), update_check::own_run()) {
            return none(installed);
        }
        let record = Record::load(&Record::path());
        let newer = repo.as_deref().and_then(|repo| record.newer_than(&installed).map(|newest| (newest.to_string(), update_check::latest_url(repo))));
        let agents = AgentNewer::found_in(&record);
        let looks = record.agents.clone();
        let newest_bad = AgentNewer::newest_bad_in(&record);
        let stuck = AgentNewer::stuck_in(&record);
        let held = AgentNewer::held_in(&record);
        let standing = match Record::path().parent() {
            Some(root) if repo.is_some() => download::standing(&record, &installed, root),
            _ => Standing::Nothing,
        };
        let trust = Trust::from_word(&record.download_trust);
        let stamp = std::env::current_exe().ok().and_then(|exe| official::stamp(&installed, &exe));
        // A build that is told no repository (a build of the source) has no release to be checked against, as one that holds no key has none.
        let official = official::standing(&record, &installed, stamp.as_deref(), on, repo.is_some() && signed::this_build_key().is_some());
        About { installed, newer, agents, looks, newest_bad, stuck, held, path_copied: false, version_copied: false, details_copied: None, checked: None, checking: false, answered: record.answered, standing, trust, official, told: None, said: Vec::new(), server: None, turn: Turn::Rest, turns: false, panes: 0, end: End::Rest, counts: None, opens_again: false, end_failed: None, log: ServerLog::default(), inside: Told::default(), follows: None, wait_timer: None }
    }

    /// `5 minutes ago`: how long since the look last had an answer, from the file of the check; none where the file names none (a look that never ran, a switch that is off, a
    /// window of a test) or names a time that no clock reaches (a number that a damaged file holds). The row `Last checked` of the page `Updates` says it, so that there is one reading of
    /// the time.
    pub(super) fn last_checked(&self, now: std::time::SystemTime) -> Option<String> {
        if self.answered == 0 {
            return None;
        }
        let then = std::time::UNIX_EPOCH.checked_add(std::time::Duration::from_secs(self.answered))?;
        Some(crate::elapsed::ago_at(now, then))
    }

    /// `read` again, as a page that is opened again reads it: what the file says now, and what the page itself was told (the sentence of a
    /// press of `Check now`, and a press that is still out, what the window said of the updates it follows, and what holds its panes) kept.
    pub(super) fn read_again(&self, config: &Config) -> About {
        About {
            checked: self.checked.clone(),
            checking: self.checking,
            details_copied: self.details_copied.clone(),
            told: self.told.clone(),
            said: self.said.clone(),
            server: self.server.clone(),
            turn: self.turn.clone(),
            turns: self.turns,
            panes: self.panes,
            // A page that is opened again does not ask, but the panes that are being ended are still being ended.
            end: if self.end == End::Going { End::Going } else { End::Rest },
            counts: self.counts.clone(),
            opens_again: self.opens_again,
            end_failed: self.end_failed.clone(),
            log: self.log.clone(),
            inside: self.inside.clone(),
            follows: self.follows.clone(),
            ..About::read(config)
        }
    }

    /// What is said of the download: the window's own word when it told one, else what the record and the folder say.
    pub(super) fn download(&self) -> &Standing {
        self.told.as_ref().unwrap_or(&self.standing)
    }
}

impl About {
    /// Whether the page, when it is opened, has the window look again by itself: a repository is told (the look is the app's own, and a build that has none has nothing to look for), no press is out, and the page has no
    /// answer to show: the look that was made got none (`Offline`), or none was ever made that had one (`Last checked: Not yet`).
    pub(super) fn wants_a_look(&self, repo_told: bool) -> bool {
        repo_told && !self.checking && (self.answered == 0 || self.checked.as_deref().is_some_and(crate::update_check::now::is_offline))
    }

    /// Whether the row `Session server` of the page `Updates` has its button: the server is not of this build, and it is not one that is turning into it (the panes run on and nothing is asked of a person then). A server that would not turn, or
    /// that cannot, has it: ending all panes and opening Cursio again is the way left.
    pub(super) fn offers_to_end(&self) -> bool {
        let apart = server_row(self.server.as_ref(), crate::BUILD).apart;
        apart != Apart::Not && !(self.turns && matches!(self.turn, Turn::Rest | Turn::Turning))
    }

    /// Reads what holds the panes and how that server stands with turning into this build where the page follows it (`follows`), as the window's session says it now. Made as the page is drawn, and no
    /// more than a few locks of the session: where the window told the page once, what it told stands. What is left of the wait for a server that said nothing comes back, none where nothing is waited for.
    pub(super) fn read_server_again(&mut self) -> Option<Duration> {
        let read = self.follows.clone()?;
        let (holder, turn, turns, wait_left) = read();
        self.server = Some(holder);
        self.turn = turn;
        self.turns = turns;
        wait_left
    }
}

/// What the page does about the timer that draws it again when the wait for a server that said nothing runs out, each time it is drawn.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Watch {
    /// A wait is on and no timer is for it: one is started that ends with the wait.
    Arm(Duration),
    /// A timer is there and nothing is waited for any more (the server answered, or the wait ran out): it is let go.
    Disarm,
    /// A timer is there for the wait that is on, or there is neither: nothing to do.
    Leave,
}

/// The decision of the timer, from whether one is there and what is left of the wait: a timer for each wait and none where nothing waits.
pub(super) fn watch_the_wait(armed: bool, left: Option<Duration>) -> Watch {
    match (armed, left) {
        (false, Some(left)) => Watch::Arm(left),
        (true, None) => Watch::Disarm,
        _ => Watch::Leave,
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

    /// The rows of the page, in two cards: the build (the version that runs with its build, the system and the chip that `Copy version` copies too, whether it is the one that the release published,
    /// and the server once the window has told what holds its panes), then the help (the guide, the feedback page, the licenses and the list of the settings, each with one `Open`). Apart from both,
    /// in a fold of its own, stands the way to take Cursio off this computer.
    pub(super) fn about_items(&self, cx: &mut Context<Self>) -> Vec<Item> {
        let theme = self.theme;
        let said = |text: String, probe: &'static str| {
            named(div().flex_none().text_size(px(13.0)).text_color(theme.text_dim).child(SharedString::from(text)), move || probe.to_string())
        };
        // The version, and the button that puts the line that a person tells someone ("Cursio 0.1.0, build 4c2f9a1") on the clipboard. The words under the name are the line that says how to update
        // by hand, named for the tests and scripts that look for it (`Row::detail_name`).
        let copy = named(
            widgets::button_of("about-copy-version", &[tr!("Copy version"), tr!("Copied")], usize::from(self.about.version_copied), Kind::Secondary, theme)
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.copy_version(cx))),
            || "about-copy-version".to_string(),
        );
        // The build stands beside the version, in the one row: which Cursio it is is one fact, and `Copy version` copies both.
        let version = div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(controls::MD))
            .child(said(self.about.installed.clone(), "about-version"))
            .child(said(crate::BUILD.to_string(), "about-build"))
            .child(copy);
        // Under the name: the system and the chip, which the copy has as well (so that nothing is copied that is not on the page), and how to update by hand.
        let facts = format!("{} \u{b7} {}", crate::version_info::platform_line(), tr!(UPDATE_BY_HAND));
        let mut rows = vec![match self.calm_told(tr!(VERSION_NAME), Some((facts, theme.text_dim)), VERSION_WORDS, version) {
            Item::Row(row) => Item::Row(Row { detail_name: Some("about-update-by-hand"), ..row }),
            other => other,
        }];
        // Whether the program that runs is the one that the release published, in one line (`update_check/official.rs`).
        let (detail, word, tone) = official_says(self.about.official);
        let colour = match tone {
            Tone::Good => theme.ok,
            Tone::Bad => theme.danger,
            Tone::Plain => theme.text_dim,
        };
        let official = named(div().text_size(px(13.0)).text_color(colour).child(SharedString::from(word)), || "about-official".to_string());
        // `Not checked` is six different things (off, waiting, not the newest, no key, no signature, a list that did not come) and `Not verified` two: the line says which, so it is drawn; `Verified` says it whole.
        rows.push(calm::drawn_if(self.calm_told(tr!(OFFICIAL_NAME), Some((detail.to_string(), theme.text_dim)), OFFICIAL_WORDS, official), tone != Tone::Good));
        rows.extend(self.about_server_row(cx));
        // The build, then the help and the licenses; the way out of the app is apart from both, in a fold of its own that is shut at rest.
        let mut items = self.calm_group(calm::Group { title: BUILD_GROUP }, rows);
        items.extend(self.calm_group(calm::Group { title: HELP_GROUP }, self.about_door_rows(&about_links::Door::ALL, cx)));
        items.push(self.calm_fold(calm::MoreFold { id: MORE_ID }, REMOVE_FOLD, vec![self.leave_mac_row(cx)], cx));
        items
    }

    /// The row `Server`: how the server stands, in the one word of `server_status`, for what the window was told and nothing before (it never guesses). It was a line over the list of pages, on every
    /// page (his A1119); it is a fact about what runs Cursio, and so it stands on the page that says what Cursio is (Diagnostics has the row of how the server fares). The word is quiet while the state is
    /// at rest and takes the colour of a state that wants a look where the server is not of this build; there the row has `Open`, which goes to the row `Session server` of the page `Updates`, where
    /// the plain line says what it means for the panes and the button is.
    fn about_server_row(&self, cx: &mut Context<Self>) -> Option<Item> {
        let (word, at_rest) = server_status(self.about.server.as_ref())?;
        let theme = self.theme;
        let ink = if at_rest { theme.text_dim } else { theme.warn };
        let word = named(div().flex_none().text_size(px(13.0)).text_color(ink).child(word), || "about-server".to_string());
        let open = (!at_rest).then(|| {
            named(
                widgets::button("about-server-open", tr!("Open"), Kind::Quiet, theme)
                    .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.show_row(Page::Updates, tr!(updates_page::SERVER_NAME), window, cx))),
                || "about-server-open".to_string(),
            )
        });
        let control = div().flex().flex_none().items_center().gap(px(controls::MD)).child(word).children(open);
        Some(self.calm_told(tr!(SERVER_ABOUT_NAME), None, SERVER_WORDS, control))
    }

    /// The window tells the page what holds its panes (`Session::holder`): the row `Server` of About says it in a word, and where the server is older than the window, or of another build, the row `Session
    /// server` of the page `Updates` says that and has its button.
    pub fn set_server(&mut self, holder: Holder, cx: &mut Context<Self>) {
        self.about.server = Some(holder);
        cx.notify();
    }

    /// The window tells the page how the server stands with turning into this build in place (`Session::turn`) and whether it says that it can (`Session::server_turns`): the row `Session server` of the page `Updates` says it, and a server that
    /// is on its way to this build has no button.
    pub fn set_server_turn(&mut self, turn: Turn, turns: bool, cx: &mut Context<Self>) {
        self.about.turn = turn;
        self.about.turns = turns;
        cx.notify();
    }

    /// The window gives the page the way to read what holds its panes and how that server stands with turning into this build in place (`Workspace::server_reader`): the page reads it now, and again each time
    /// it is drawn, so that a wait that runs out while the page is open is said (the rows `Server` and `Session server`). It stands in place of `set_server` and `set_server_turn`, which tell it once.
    pub fn follow_server(&mut self, read: impl Fn() -> (Holder, Turn, bool, Option<Duration>) + 'static, cx: &mut Context<Self>) {
        let read: ServerRead = Rc::new(read);
        let (holder, turn, turns, _) = read();
        self.about.follows = Some(read);
        self.set_server(holder, cx);
        self.set_server_turn(turn, turns, cx);
    }

    /// Where a server was asked to turn and has said nothing, the page says `turning` for the wait and then what it says of a server that did not answer; nothing draws the page again when the wait runs out
    /// (it is read as it is drawn), so one timer does, once, and is let go when nothing waits (`watch_the_wait`). It is the window's own clock for one moment and no loop: when it ends it asks for a draw, which
    /// reads the session again and starts another only where a wait is still on.
    pub(super) fn watch_the_server_wait(&mut self, left: Option<Duration>, cx: &mut Context<Self>) {
        match watch_the_wait(self.about.wait_timer.is_some(), left) {
            Watch::Arm(after) => {
                self.about.wait_timer = Some(cx.spawn(async move |this, cx| {
                    cx.background_executor().timer(after).await;
                    this.update(cx, |this, cx| {
                        this.about.wait_timer = None;
                        cx.notify();
                    })
                    .ok();
                }));
            }
            Watch::Disarm => self.about.wait_timer = None,
            Watch::Leave => {}
        }
    }

    /// The window tells the page how many of its panes run (`Workspace::panes_running`, b2275): where a server outlives the window the row `Server` says that `Quit` leaves them and what
    /// `Quit and End All Panes` does. A count that is told again replaces the one before; the page is told when it opens, as it is told what holds the panes.
    pub fn set_panes_running(&mut self, panes: usize, cx: &mut Context<Self>) {
        self.about.panes = panes;
        cx.notify();
    }

    /// The window gives the page the way to count what ending the panes would end (`Workspace::at_stake_in_ending`): the page reads it each time the question opens, so what the question names is what is
    /// there at that moment and never what the page was told when it was made.
    pub fn count_what_ends(&mut self, read: impl Fn(&gpui_kit::App) -> AtStake + 'static) {
        self.about.counts = Some(Rc::new(read));
    }

    /// The window tells the page whether it can open Cursio again once the panes ended (`Shell::reopen`): the button says `restart` and the question says that Cursio opens again where it
    /// can, and `quit` and that the person opens Cursio where it cannot.
    pub fn set_opens_again(&mut self, opens_again: bool, cx: &mut Context<Self>) {
        if self.about.opens_again != opens_again {
            self.about.opens_again = opens_again;
            cx.notify();
        }
    }

    /// What the page was told of the way back, for the tests of the window that tells it (`Shell::make_settings`).
    #[cfg(all(test, feature = "offscreen"))]
    pub(crate) fn opens_again_for_test(&self) -> bool {
        self.about.opens_again
    }

    /// `End all panes and restart server` was pressed: the row asks first, where it stands, and ends nothing. What the question names is counted now.
    pub(super) fn ask_to_end_the_panes(&mut self, cx: &mut Context<Self>) {
        let stake = self.about.counts.clone().map(|count| count(&*cx)).unwrap_or_default();
        self.about.end = End::Asking(stake);
        cx.notify();
    }

    /// The window tells the page that the server did not end when it was asked (`Shell::quit_and_end`): the row `Server` says it first, with the words that the window said. `None` takes the line away.
    /// The row has its button again, so that the person can try once more.
    pub fn end_failed(&mut self, words: Option<String>, cx: &mut Context<Self>) {
        self.about.end_failed = words;
        self.about.end = End::Rest;
        cx.notify();
    }

    /// `No`: the question goes away and nothing is ended.
    pub(super) fn keep_the_panes(&mut self, cx: &mut Context<Self>) {
        self.about.end = End::Rest;
        cx.notify();
    }

    /// `Yes`: the window is asked to do what `Quit and End All Panes` does (`SettingsEvent::EndAndOpenAgain`), the one way that ends the server and its panes, and to open Cursio again where it can. The yes
    /// answers the question of this row, so the window asks nothing more; the row says what is happening and has no button until the window goes or the end did not take (`end_failed`).
    pub(super) fn end_the_panes(&mut self, cx: &mut Context<Self>) {
        self.about.end = End::Going;
        // The new try says its own words if it fails again.
        self.about.end_failed = None;
        cx.emit(SettingsEvent::EndAndOpenAgain);
        cx.notify();
    }

    /// The page of the updates was opened: where it has no answer to show (`About::wants_a_look`) and the switch is on, the window is asked to look again, by itself and with no note. The row follows what comes
    /// of it (`update_checked`).
    pub(super) fn look_again_on_open(&mut self, repo_told: bool, cx: &mut Context<Self>) {
        if self.config.check_updates() && self.about.wants_a_look(repo_told) {
            cx.emit(SettingsEvent::LookAgain);
        }
        // The versions that the page lists are those of the files as they are now, whatever it says of the last look at the feed.
        if self.config.check_updates() {
            cx.emit(SettingsEvent::ReadVersionsAgain);
        }
    }

    /// The window was opened on the page it was left on, or came back to the front, where no click went to the page: on the page of the updates the look is asked for as a click on it would.
    pub fn look_again_if_here(&mut self, cx: &mut Context<Self>) {
        if self.page == Page::Updates {
            self.look_again_on_open(update_check::release_repo().is_some(), cx);
        } else if self.config.check_updates() {
            // The number that the list of pages says on `Updates` is made of the versions of the files as they are now, on whichever page the window comes back to.
            cx.emit(SettingsEvent::ReadVersionsAgain);
        }
    }

    /// `Check now` was pressed: the button says it is looking, and the window asks (`SettingsEvent::CheckForUpdates`). Its sentence comes back
    /// through `update_checked`.
    pub(super) fn check_now(&mut self, cx: &mut Context<Self>) {
        self.about.checking = true;
        cx.emit(SettingsEvent::CheckForUpdates);
        cx.notify();
    }

    /// A look is out and has no answer yet: the button and the row say that it looks, and what the row said before stays until the answer comes.
    pub fn update_looking(&mut self, cx: &mut Context<Self>) {
        self.about.checking = true;
        cx.notify();
    }

    /// The look that `Check now` (or the palette, or the menu) asked for ended in this sentence: the page shows it under the words of its row,
    /// and tells what the file says now (a newer version that the look found has its row at once).
    pub fn update_checked(&mut self, sentence: String, cx: &mut Context<Self>) {
        // A press on `Check now` while a look is out is told as `now::CHECKING`: the same look still, with no answer yet, which the page drew as the answer of the look before and so fell back to
        // `Not checked / Press Check now`.
        if sentence == update_check::now::CHECKING {
            self.update_looking(cx);
            return;
        }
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

    /// The window tells how the update that it brings in beside itself stands (`workspace/update_told.rs`), whenever that changes: the row of Cursio says the stage of the window's card and carries its buttons.
    /// A page that is told what it knows already changes nothing, so the window may tell it as often as it likes.
    pub(crate) fn update_inside(&mut self, told: Told, cx: &mut Context<Self>) {
        if self.about.inside != told {
            self.about.inside = told;
            cx.notify();
        }
    }

    /// The window tells what the updates of agents that it follows say now (b918): a row that has one says its words in place of the versions, the
    /// words of the notice's list, and has its `Update` only where the list has one.
    pub fn agent_updates(&mut self, said: Vec<update_check::follow::Said>, cx: &mut Context<Self>) {
        self.about.said = said;
        cx.notify();
    }

    /// The window tells what it knows of the agents' versions now: told whenever an update of an agent begins, ends or is let go of, so that the page is as true as the window is. The page read the file of
    /// the check once, when it was opened, and an update that took left the agent on the newest while the row went back to `Update` for the version it had before the line ran (and one that changed
    /// nothing was offered again for the version that it could not take). Where the look is off the page has no agent to list, as it has none when it is read.
    pub fn agent_versions(&mut self, record: &Record, cx: &mut Context<Self>) {
        if self.config.check_updates() {
            self.about.agents = AgentNewer::found_in(record);
            self.about.looks = record.agents.clone();
            self.about.newest_bad = AgentNewer::newest_bad_in(record);
            self.about.stuck = AgentNewer::stuck_in(record);
            self.about.held = AgentNewer::held_in(record);
        }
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

    /// The path of the settings file (`config::config_path`) is put on the clipboard, the same line that the palette's `Copy settings path` copies.
    pub(super) fn copy_settings_path(&mut self, cx: &mut Context<Self>) {
        cx.write_to_clipboard(ClipboardItem::new_string(crate::config::config_path_text()));
        self.about.path_copied = true;
        cx.notify();
    }

    /// `Copy version`: the line that tells which Cursio this is, to put in a message to someone, goes on the clipboard and the button says `Copied` until the page is read again.
    pub(super) fn copy_version(&mut self, cx: &mut Context<Self>) {
        // The line of the Help menu's `Copy Version Info` (`version_info`): the same words everywhere a person copies which Cursio this is.
        cx.write_to_clipboard(ClipboardItem::new_string(crate::version_info::copy_line()));
        self.about.version_copied = true;
        cx.notify();
    }

    /// What a search looks through on the page: the same rows, without building a control; what stands behind `More` names the fold, so that a search opens it.
    pub(super) fn about_searchable(&self) -> Vec<(&'static str, String, &'static str, Option<&'static str>)> {
        let mut entries = vec![
            (tr!(VERSION_NAME), format!("{} \u{b7} {}", crate::version_info::platform_line(), tr!(UPDATE_BY_HAND)), VERSION_WORDS, None),
            (tr!(OFFICIAL_NAME), official_says(self.about.official).0.to_string(), OFFICIAL_WORDS, None),
        ];
        // The row of the server is found where it is drawn: once the window has told what holds its panes.
        if server_status(self.about.server.as_ref()).is_some() {
            entries.push((tr!(SERVER_ABOUT_NAME), String::new(), SERVER_WORDS, None));
        }
        entries.extend(SettingsView::about_links_searchable());
        let (about, words) = leave::mac_row();
        entries.push((leave::mac_title(), tr!(about).to_string(), words, Some(MORE_ID)));
        entries
    }
}
